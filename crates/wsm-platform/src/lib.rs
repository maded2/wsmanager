pub mod apps;
pub mod finder;
pub mod inspect;
pub mod media;

pub use apps::{
    discover_installed_apps, empty_trash, launch_app, refresh_dock_states, trash_item_count,
};
pub use finder::{search_filesystem, FinderFilter, FinderHit, FinderQuery};
pub use inspect::{
    kill_process, list_processes, load_content_preview, open_with_app, read_acl_summary,
    set_unix_permissions,
};
pub use media::{eject_volume, list_mounted_volumes, VolumeInfo};

use chrono::{DateTime, Local};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use thiserror::Error;
use wsm_core::{FsNode, NodeKind};

#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Command failed: {0}")]
    Command(String),
}

pub type Result<T> = std::result::Result<T, PlatformError>;

/// Reads a directory and returns entries sorted NeXTSTEP-style (folders first, case-insensitive).
pub fn read_dir_sorted(dir: &Path, show_hidden: bool) -> Result<Vec<FsNode>> {
    let mut nodes = Vec::new();
    for entry_res in fs::read_dir(dir)? {
        let entry = match entry_res {
            Ok(e) => e,
            Err(_) => continue,
        };
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_hidden = name.starts_with('.');
        if !show_hidden && is_hidden {
            continue;
        }

        let sym_meta = fs::symlink_metadata(&path);
        let Ok(sym_meta) = sym_meta else {
            continue;
        };

        let is_symlink = sym_meta.file_type().is_symlink();
        let symlink_target = if is_symlink {
            fs::read_link(&path).ok()
        } else {
            None
        };

        let meta = fs::metadata(&path).unwrap_or(sym_meta);
        let kind = classify_node(&path, &meta, is_symlink);
        let modified = meta.modified().ok().map(DateTime::<Local>::from);
        let mode = meta.permissions().mode() & 0o7777;

        nodes.push(FsNode {
            name,
            path,
            kind,
            size: meta.len(),
            modified,
            mode,
            is_hidden,
            symlink_target,
        });
    }

    nodes.sort_by(|a, b| {
        let a_dir = a.kind.is_container();
        let b_dir = b.kind.is_container();
        b_dir
            .cmp(&a_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(nodes)
}

fn classify_node(path: &Path, meta: &fs::Metadata, is_symlink: bool) -> NodeKind {
    if is_symlink {
        return NodeKind::Symlink;
    }
    if meta.is_dir() {
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if ext.eq_ignore_ascii_case("app") {
                return NodeKind::BundleApp;
            }
            if ext.eq_ignore_ascii_case("rtfd") {
                return NodeKind::BundleRtfd;
            }
        }
        return NodeKind::Directory;
    }
    NodeKind::File
}

/// Launches an application bundle or opens a document using the host OS handler.
pub fn open_path(path: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    let status = Command::new("open").arg(path).status()?;

    #[cfg(target_os = "linux")]
    let status = Command::new("xdg-open").arg(path).status()?;

    if status.success() {
        Ok(())
    } else {
        Err(PlatformError::Command(format!(
            "Failed to open {}",
            path.display()
        )))
    }
}

/// Creates a new `Untitled` folder (or `Untitled N` if it already exists) in `parent`.
pub fn create_untitled_folder(parent: &Path) -> Result<PathBuf> {
    let mut candidate = parent.join("Untitled");
    let mut index = 2;
    while candidate.exists() {
        candidate = parent.join(format!("Untitled {index}"));
        index += 1;
    }
    fs::create_dir(&candidate)?;
    Ok(candidate)
}

/// Duplicates a file or directory in the same parent directory (`Cmd/Ctrl + D`).
pub fn duplicate_item(source: &Path) -> Result<PathBuf> {
    let parent = source.parent().unwrap_or_else(|| Path::new("/"));
    let stem = source
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Copy".to_string());
    let ext = source
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();

    let mut target = parent.join(format!("{stem} copy{ext}"));
    let mut index = 2;
    while target.exists() {
        target = parent.join(format!("{stem} copy {index}{ext}"));
        index += 1;
    }

    if source.is_dir() {
        copy_dir_recursive(source, &target)?;
    } else {
        fs::copy(source, &target)?;
    }
    Ok(target)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}

/// Moves an item to the OS Trash / Recycler (`~/.Trash` on macOS, XDG Trash on Linux).
pub fn move_to_trash(path: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        let trash_dir = dirs_home().join(".Trash");
        fs::create_dir_all(&trash_dir)?;
        let target = unique_dest(&trash_dir, path);
        fs::rename(path, target)?;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    {
        let data_home = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| dirs_home().join(".local/share"));
        let files_dir = data_home.join("Trash/files");
        let info_dir = data_home.join("Trash/info");
        fs::create_dir_all(&files_dir)?;
        fs::create_dir_all(&info_dir)?;

        let dest = unique_dest(&files_dir, path);
        let file_name = dest
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "item".to_string());
        let info_path = info_dir.join(format!("{file_name}.trashinfo"));
        let deletion_date = Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
        let info_body = format!(
            "[Trash Info]\nPath={}\nDeletionDate={deletion_date}\n",
            path.display()
        );
        fs::write(info_path, info_body)?;
        fs::rename(path, dest)?;
        Ok(())
    }
}

/// Immediately unlinks a file or directory (`Cmd/Ctrl + R`, Destroy).
pub fn destroy_item(path: &Path) -> Result<()> {
    if path.is_dir() {
        fs::remove_dir_all(path)?;
    } else {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn dirs_home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn unique_dest(dir: &Path, source: &Path) -> PathBuf {
    let name = source
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "item".to_string());
    let mut candidate = dir.join(&name);
    let mut idx = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{name}_{idx}"));
        idx += 1;
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_and_duplicates_folders_in_temp() {
        let base = std::env::temp_dir().join(format!("wsm_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();

        let created = create_untitled_folder(&base).unwrap();
        assert!(created.ends_with("Untitled"));
        assert!(created.is_dir());

        let dup = duplicate_item(&created).unwrap();
        assert!(dup.ends_with("Untitled copy"));
        assert!(dup.is_dir());

        let entries = read_dir_sorted(&base, false).unwrap();
        assert_eq!(entries.len(), 2);

        destroy_item(&base).unwrap();
    }
}
