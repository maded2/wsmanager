use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FinderFilter {
    #[default]
    All,
    FoldersOnly,
    FilesOnly,
}

#[derive(Debug, Clone)]
pub struct FinderQuery {
    pub root: PathBuf,
    pub name_contains: String,
    pub content_contains: String,
    pub filter: FinderFilter,
    pub max_results: usize,
}

#[derive(Debug, Clone)]
pub struct FinderHit {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
}

/// Searches `query.root` recursively for matching filenames and optional UTF-8 content.
pub fn search_filesystem(query: &FinderQuery) -> Vec<FinderHit> {
    let mut hits = Vec::new();
    let name_needle = query.name_contains.trim().to_lowercase();
    let content_needle = query.content_contains.trim().to_lowercase();
    walk_recursive(&query.root, &name_needle, &content_needle, query, &mut hits);
    hits
}

fn walk_recursive(
    dir: &Path,
    name_needle: &str,
    content_needle: &str,
    query: &FinderQuery,
    hits: &mut Vec<FinderHit>,
) {
    if hits.len() >= query.max_results {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        if hits.len() >= query.max_results {
            return;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }

        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        let is_dir = meta.is_dir();

        let type_ok = match query.filter {
            FinderFilter::All => true,
            FinderFilter::FoldersOnly => is_dir,
            FinderFilter::FilesOnly => !is_dir,
        };
        let name_ok = name_needle.is_empty() || name.to_lowercase().contains(name_needle);

        if type_ok && name_ok {
            let content_ok = if content_needle.is_empty() {
                true
            } else if is_dir {
                false
            } else {
                file_contains_ci(&path, content_needle)
            };
            if content_ok {
                hits.push(FinderHit {
                    name,
                    path: path.clone(),
                    is_dir,
                    size: meta.len(),
                });
            }
        }

        if is_dir && !meta.file_type().is_symlink() {
            walk_recursive(&path, name_needle, content_needle, query, hits);
        }
    }
}

fn file_contains_ci(path: &Path, needle_lower: &str) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut buf = vec![0u8; 128 * 1024];
    let Ok(n) = file.read(&mut buf) else {
        return false;
    };
    buf.truncate(n);
    std::str::from_utf8(&buf)
        .map(|s| s.to_lowercase().contains(needle_lower))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finder_matches_name_and_content() {
        let base = std::env::temp_dir().join(format!("wsm_finder_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        fs::write(base.join("readme.txt"), "Hello NeXTSTEP").unwrap();
        fs::write(base.join("other.txt"), "Unrelated").unwrap();

        let hits = search_filesystem(&FinderQuery {
            root: base.clone(),
            name_contains: "read".into(),
            content_contains: "nextstep".into(),
            filter: FinderFilter::FilesOnly,
            max_results: 50,
        });
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].name, "readme.txt");

        let _ = fs::remove_dir_all(&base);
    }
}
