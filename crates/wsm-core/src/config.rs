use crate::dock::DockTile;
use crate::inspector::ExtensionHandlers;
use crate::viewer::ShelfItem;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

fn default_shelf_height() -> f32 {
    86.0
}

/// Persistent user preferences for `wsmanager` (modern replacement for NeXTSTEP defaults).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceConfig {
    pub show_hidden: bool,
    pub shelf_items: Vec<ShelfItem>,
    #[serde(default = "default_shelf_height")]
    pub shelf_height: f32,
    #[serde(default)]
    pub dock_tiles: Vec<DockTile>,
    #[serde(default)]
    pub extension_handlers: ExtensionHandlers,
    pub last_directory: Option<PathBuf>,
}

impl Default for WorkspaceConfig {
    fn default() -> Self {
        let mut default_shelf = Vec::new();
        if let Some(home) = directories::UserDirs::new() {
            default_shelf.push(ShelfItem {
                name: "Home".into(),
                path: home.home_dir().to_path_buf(),
                is_dir: true,
                col: 0,
                row: 0,
                paths: Vec::new(),
                is_volume: false,
            });
            if let Some(desktop) = home.desktop_dir() {
                default_shelf.push(ShelfItem {
                    name: "Desktop".into(),
                    path: desktop.to_path_buf(),
                    is_dir: true,
                    col: 1,
                    row: 0,
                    paths: Vec::new(),
                    is_volume: false,
                });
            }
            if let Some(docs) = home.document_dir() {
                default_shelf.push(ShelfItem {
                    name: "Documents".into(),
                    path: docs.to_path_buf(),
                    is_dir: true,
                    col: 2,
                    row: 0,
                    paths: Vec::new(),
                    is_volume: false,
                });
            }
        }
        Self {
            show_hidden: false,
            shelf_items: default_shelf,
            shelf_height: default_shelf_height(),
            dock_tiles: default_dock_tiles(),
            extension_handlers: ExtensionHandlers::default(),
            last_directory: None,
        }
    }
}

fn default_dock_tiles() -> Vec<DockTile> {
    #[cfg(target_os = "macos")]
    {
        let candidates = [
            (
                "Terminal",
                "/System/Applications/Utilities/Terminal.app",
                "Terminal",
            ),
            ("TextEdit", "/System/Applications/TextEdit.app", "TextEdit"),
            ("Preview", "/System/Applications/Preview.app", "Preview"),
        ];
        candidates
            .into_iter()
            .filter(|(_, p, _)| PathBuf::from(p).exists())
            .map(|(n, p, h)| DockTile::new(n.into(), PathBuf::from(p), h.into()))
            .collect()
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

impl WorkspaceConfig {
    pub fn config_path() -> Option<PathBuf> {
        ProjectDirs::from("org", "wsmanager", "wsmanager")
            .map(|dirs| dirs.config_dir().join("workspace.toml"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        match fs::read_to_string(&path) {
            Ok(raw) => toml::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let Some(path) = Self::config_path() else {
            return Err("Could not determine configuration directory".into());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let body = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, body).map_err(|e| e.to_string())
    }
}
