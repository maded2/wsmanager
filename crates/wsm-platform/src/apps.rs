use crate::{PlatformError, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use sysinfo::System;
use wsm_core::{AppEntry, AppRunState, DockTile};

/// Discovers installed GUI applications on macOS (`.app`) or Linux (`.desktop`).
pub fn discover_installed_apps() -> Vec<AppEntry> {
    let mut apps = Vec::new();

    #[cfg(target_os = "macos")]
    {
        let home_apps = super::dirs_home().join("Applications");
        let roots = [
            PathBuf::from("/Applications"),
            PathBuf::from("/System/Applications"),
            PathBuf::from("/System/Applications/Utilities"),
            home_apps,
        ];
        for root in roots {
            if let Ok(entries) = fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) == Some("app") {
                        let name = path
                            .file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "App".into());
                        apps.push(AppEntry {
                            process_hint: name.clone(),
                            name,
                            path,
                            exec: None,
                        });
                    }
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        let local_apps = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| super::dirs_home().join(".local/share"))
            .join("applications");
        let roots = [PathBuf::from("/usr/share/applications"), local_apps];
        for root in roots {
            if let Ok(entries) = fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) == Some("desktop") {
                        if let Some(parsed) = parse_desktop_entry(&path) {
                            apps.push(parsed);
                        }
                    }
                }
            }
        }
    }

    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps.dedup_by(|a, b| a.path == b.path);
    apps
}

#[cfg(target_os = "linux")]
fn parse_desktop_entry(path: &Path) -> Option<AppEntry> {
    let raw = fs::read_to_string(path).ok()?;
    let mut in_entry = false;
    let mut name = None;
    let mut exec = None;
    let mut no_display = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_entry = trimmed == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some(val) = trimmed.strip_prefix("Name=") {
            if name.is_none() {
                name = Some(val.trim().to_string());
            }
        } else if let Some(val) = trimmed.strip_prefix("Exec=") {
            exec = Some(val.trim().to_string());
        } else if trimmed == "NoDisplay=true" || trimmed == "Hidden=true" {
            no_display = true;
        }
    }

    if no_display {
        return None;
    }
    let name = name?;
    let exec_cmd = exec?;
    let process_hint = exec_cmd
        .split_whitespace()
        .next()
        .and_then(|cmd| Path::new(cmd).file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| name.clone());

    Some(AppEntry {
        name,
        path: path.to_path_buf(),
        exec: Some(exec_cmd),
        process_hint,
    })
}

/// Launches an application tile from the Dock.
pub fn launch_app(path: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        let status = Command::new("open").arg(path).status()?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::Command(format!(
                "Failed to launch {}",
                path.display()
            )))
        }
    }

    #[cfg(target_os = "linux")]
    {
        if path.extension().and_then(|e| e.to_str()) == Some("desktop") {
            let status = Command::new("gio").args(["launch"]).arg(path).status();
            if let Ok(s) = status {
                if s.success() {
                    return Ok(());
                }
            }
        }
        super::open_path(path)
    }
}

/// Updates Dock tile running indicators (`...` vs active) using `sysinfo`.
pub fn refresh_dock_states(tiles: &mut [DockTile]) {
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    let running_names: Vec<String> = sys
        .processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_lowercase())
        .collect();

    for tile in tiles {
        let hint = tile.process_hint.to_lowercase();
        let is_running = !hint.is_empty()
            && running_names
                .iter()
                .any(|proc_name| proc_name.contains(&hint));
        if is_running {
            tile.state = AppRunState::Running;
        } else if tile.state != AppRunState::Launching {
            tile.state = AppRunState::NotRunning;
        }
    }
}

/// Returns the number of top-level items currently in the Recycler / Trash.
pub fn trash_item_count() -> usize {
    let dir = trash_files_dir();
    fs::read_dir(dir).map(|iter| iter.count()).unwrap_or(0)
}

/// Empties the OS Trash / Recycler.
pub fn empty_trash() -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        let dir = trash_files_dir();
        if dir.exists() {
            for entry in fs::read_dir(&dir)? {
                let entry = entry?;
                let p = entry.path();
                if p.is_dir() {
                    fs::remove_dir_all(p)?;
                } else {
                    fs::remove_file(p)?;
                }
            }
        }
        Ok(())
    }

    #[cfg(target_os = "linux")]
    {
        let data_home = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| super::dirs_home().join(".local/share"));
        for sub in ["Trash/files", "Trash/info"] {
            let dir = data_home.join(sub);
            if dir.exists() {
                for entry in fs::read_dir(&dir)? {
                    let entry = entry?;
                    let p = entry.path();
                    if p.is_dir() {
                        fs::remove_dir_all(p)?;
                    } else {
                        fs::remove_file(p)?;
                    }
                }
            }
        }
        Ok(())
    }
}

fn trash_files_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        super::dirs_home().join(".Trash")
    }
    #[cfg(target_os = "linux")]
    {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| super::dirs_home().join(".local/share"))
            .join("Trash/files")
    }
}
