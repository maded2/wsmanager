use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Runtime state of a docked application (NeXTSTEP Dock state indicators).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppRunState {
    /// Three dots (...) in lower-left: not currently running.
    #[default]
    NotRunning,
    /// Dimmed/grayed tile: currently launching.
    Launching,
    /// No dots: active in memory.
    Running,
}

/// Discovered application metadata from `.app` (macOS) or `.desktop` (Linux).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppEntry {
    pub name: String,
    pub path: PathBuf,
    pub exec: Option<String>,
    pub process_hint: String,
}

/// A tile pinned to the Application Dock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DockTile {
    pub name: String,
    pub path: PathBuf,
    pub process_hint: String,
    #[serde(skip)]
    pub state: AppRunState,
}

impl DockTile {
    pub fn new(name: String, path: PathBuf, process_hint: String) -> Self {
        Self {
            name,
            path,
            process_hint,
            state: AppRunState::NotRunning,
        }
    }
}

/// State of the vertical Application Dock & Recycler.
#[derive(Debug, Clone, Default)]
pub struct DockState {
    pub tiles: Vec<DockTile>,
    pub trash_count: usize,
}

impl DockState {
    pub fn new(tiles: Vec<DockTile>) -> Self {
        Self {
            tiles,
            trash_count: 0,
        }
    }

    pub fn pin(&mut self, tile: DockTile) {
        if self.tiles.iter().any(|t| t.path == tile.path) {
            return;
        }
        self.tiles.push(tile);
    }

    pub fn unpin(&mut self, path: &std::path::Path) {
        self.tiles.retain(|t| t.path != path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_pins_and_unpins_without_duplicates() {
        let mut dock = DockState::default();
        let tile = DockTile::new(
            "Terminal".into(),
            PathBuf::from("/System/Applications/Utilities/Terminal.app"),
            "Terminal".into(),
        );
        dock.pin(tile.clone());
        dock.pin(tile);
        assert_eq!(dock.tiles.len(), 1);
        dock.unpin(&PathBuf::from(
            "/System/Applications/Utilities/Terminal.app",
        ));
        assert!(dock.tiles.is_empty());
    }
}
