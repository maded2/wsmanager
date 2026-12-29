use crate::{PlatformError, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A mounted volume or removable medium visible in Workspace Manager.
#[derive(Debug, Clone)]
pub struct VolumeInfo {
    pub name: String,
    pub mount_point: PathBuf,
    pub removable: bool,
}

/// Lists mounted volumes (`/Volumes` on macOS, `/media` & `/run/media` on Linux).
pub fn list_mounted_volumes() -> Vec<VolumeInfo> {
    let mut volumes = Vec::new();

    #[cfg(target_os = "macos")]
    {
        if let Ok(entries) = fs::read_dir("/Volumes") {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().into_owned();
                let is_root = fs::symlink_metadata(&path)
                    .map(|m| m.file_type().is_symlink())
                    .unwrap_or(false);
                volumes.push(VolumeInfo {
                    name,
                    mount_point: path,
                    removable: !is_root,
                });
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        let user = std::env::var("USER").unwrap_or_default();
        let candidates = [
            PathBuf::from("/media"),
            PathBuf::from(format!("/media/{user}")),
            PathBuf::from(format!("/run/media/{user}")),
        ];
        for base in candidates {
            if let Ok(entries) = fs::read_dir(base) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        volumes.push(VolumeInfo {
                            name: entry.file_name().to_string_lossy().into_owned(),
                            mount_point: path,
                            removable: true,
                        });
                    }
                }
            }
        }
    }

    volumes.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    volumes
}

/// Unmounts and ejects removable media (`Cmd/Ctrl + E`).
pub fn eject_volume(mount_point: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        let status = Command::new("diskutil")
            .arg("eject")
            .arg(mount_point)
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::Command(format!(
                "Failed to eject {}",
                mount_point.display()
            )))
        }
    }

    #[cfg(target_os = "linux")]
    {
        let status = Command::new("umount").arg(mount_point).status()?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::Command(format!(
                "Failed to unmount {}",
                mount_point.display()
            )))
        }
    }
}
