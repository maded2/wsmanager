use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Semantic kind of a filesystem object presented in the Workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeKind {
    Directory,
    File,
    Symlink,
    BundleApp,
    BundleRtfd,
}

impl NodeKind {
    pub fn is_container(&self) -> bool {
        matches!(self, Self::Directory)
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Directory => "Folder",
            Self::File => "Document",
            Self::Symlink => "Symbolic Link",
            Self::BundleApp => "Application",
            Self::BundleRtfd => "RTFD Package",
        }
    }
}

/// Metadata for a single file, folder, or bundle displayed in File Viewer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FsNode {
    pub name: String,
    pub path: PathBuf,
    pub kind: NodeKind,
    pub size: u64,
    pub modified: Option<DateTime<Local>>,
    pub mode: u32,
    pub is_hidden: bool,
    pub symlink_target: Option<PathBuf>,
}

impl FsNode {
    pub fn display_badge(&self) -> &'static str {
        match self.kind {
            NodeKind::Directory => "[DIR]",
            NodeKind::BundleApp => "[APP]",
            NodeKind::BundleRtfd => "[RTFD]",
            NodeKind::Symlink => "[LNK]",
            NodeKind::File => "[DOC]",
        }
    }
}

/// Formats a byte count into a compact human-readable string.
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut idx = 0;
    while value >= 1024.0 && idx < UNITS.len() - 1 {
        value /= 1024.0;
        idx += 1;
    }
    format!("{value:.1} {}", UNITS[idx])
}

/// Formats a UNIX mode into `rwxrwxrwx`.
pub fn format_permissions(mode: u32) -> String {
    let mut out = String::with_capacity(9);
    let flags = [
        (0o400, 'r'),
        (0o200, 'w'),
        (0o100, 'x'),
        (0o040, 'r'),
        (0o020, 'w'),
        (0o010, 'x'),
        (0o004, 'r'),
        (0o002, 'w'),
        (0o001, 'x'),
    ];
    for (mask, ch) in flags {
        out.push(if mode & mask != 0 { ch } else { '-' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_sizes_and_permissions() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(2048), "2.0 KB");
        assert_eq!(format_permissions(0o755), "rwxr-xr-x");
        assert_eq!(format_permissions(0o644), "rw-r--r--");
    }
}
