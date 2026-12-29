use crate::{PlatformError, Result};
use std::fs::{self, File};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use sysinfo::{Pid, Signal, System};
use wsm_core::{ContentPreview, ProcessEntry};

/// Applies UNIX permission bits (`chmod`) to a file or directory.
pub fn set_unix_permissions(path: &Path, mode: u32) -> Result<()> {
    let perms = fs::Permissions::from_mode(mode & 0o7777);
    fs::set_permissions(path, perms)?;
    Ok(())
}

/// Generates an inline preview for the Contents Inspector.
pub fn load_content_preview(path: &Path) -> ContentPreview {
    let Ok(meta) = fs::metadata(path) else {
        return ContentPreview::None;
    };

    if meta.is_dir() {
        let mut item_count = 0usize;
        let mut total_bytes = 0u64;
        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                item_count += 1;
                if let Ok(m) = entry.metadata() {
                    total_bytes += m.len();
                }
            }
        }
        return ContentPreview::DirectorySummary {
            item_count,
            total_bytes,
        };
    }

    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        let lower = ext.to_lowercase();
        if matches!(
            lower.as_str(),
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tiff" | "tif"
        ) {
            return ContentPreview::Image(path.to_path_buf());
        }
    }

    let Ok(mut file) = File::open(path) else {
        return ContentPreview::Binary { size: meta.len() };
    };
    let mut buf = vec![0u8; 32 * 1024];
    let Ok(n) = file.read(&mut buf) else {
        return ContentPreview::Binary { size: meta.len() };
    };
    buf.truncate(n);

    if let Ok(text) = std::str::from_utf8(&buf) {
        if !text.contains('\0') {
            return ContentPreview::Text(text.to_string());
        }
    }

    ContentPreview::Binary { size: meta.len() }
}

/// Reads extended ACL / attribute summary for the Access Control Inspector.
pub fn read_acl_summary(path: &Path) -> String {
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("ls").args(["-lde"]).arg(path).output();
        match out {
            Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_string(),
            Err(e) => format!("Unable to query ACLs: {e}"),
        }
    }

    #[cfg(target_os = "linux")]
    {
        let out = Command::new("getfacl").args(["-p"]).arg(path).output();
        match out {
            Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
            Ok(o) => String::from_utf8_lossy(&o.stderr).trim().to_string(),
            Err(_) => "getfacl not installed; standard POSIX mode applies.".to_string(),
        }
    }
}

/// Opens `file` using a specific application (`open -a` on macOS, `gio` / `Exec` on Linux).
pub fn open_with_app(file: &Path, app: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        let status = Command::new("open").arg("-a").arg(app).arg(file).status()?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::Command(format!(
                "Failed to open {} with {}",
                file.display(),
                app.display()
            )))
        }
    }

    #[cfg(target_os = "linux")]
    {
        let status = Command::new("gio")
            .args(["launch"])
            .arg(app)
            .arg(file)
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::Command(format!(
                "Failed to open {} with {}",
                file.display(),
                app.display()
            )))
        }
    }
}

/// Lists active processes sorted by memory usage descending.
pub fn list_processes() -> Vec<ProcessEntry> {
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut list: Vec<ProcessEntry> = sys
        .processes()
        .values()
        .map(|p| ProcessEntry {
            pid: p.pid().as_u32(),
            name: p.name().to_string_lossy().into_owned(),
            memory_kb: p.memory() / 1024,
        })
        .collect();
    list.sort_by(|a, b| b.memory_kb.cmp(&a.memory_kb));
    list.truncate(150);
    list
}

/// Sends SIGTERM (or SIGKILL if `force` is true) to a process.
pub fn kill_process(pid: u32, force: bool) -> Result<()> {
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let Some(proc) = sys.process(Pid::from_u32(pid)) else {
        return Err(PlatformError::Command(format!("Process {pid} not found")));
    };
    let sig = if force { Signal::Kill } else { Signal::Term };
    if proc.kill_with(sig).unwrap_or(false) {
        Ok(())
    } else {
        Err(PlatformError::Command(format!(
            "Could not signal process {pid}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_text_and_updates_permissions() {
        let path = std::env::temp_dir().join(format!("wsm_insp_{}.txt", std::process::id()));
        fs::write(&path, "NeXTSTEP Workspace").unwrap();
        match load_content_preview(&path) {
            ContentPreview::Text(t) => assert_eq!(t, "NeXTSTEP Workspace"),
            other => panic!("Expected text preview, got {other:?}"),
        }
        set_unix_permissions(&path, 0o640).unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o640);
        let _ = fs::remove_file(path);
    }
}
