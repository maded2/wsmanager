use crate::fs_node::FsNode;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Supported File Viewer presentation modes from the NeXTSTEP specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ViewMode {
    #[default]
    Browser,
    Icon,
    Listing,
}

/// A persistent item (or multi-item group) pinned to the File Viewer's Shelf, placed on a 2D grid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShelfItem {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    #[serde(default)]
    pub col: usize,
    #[serde(default)]
    pub row: usize,
    #[serde(default)]
    pub paths: Vec<PathBuf>,
    #[serde(default)]
    pub is_volume: bool,
}

impl ShelfItem {
    pub fn is_group(&self) -> bool {
        self.paths.len() > 1
    }
}

/// One column in the Miller Columns Browser View.
#[derive(Debug, Clone)]
pub struct MillerColumn {
    pub directory: PathBuf,
    pub entries: Vec<FsNode>,
    pub selected_index: Option<usize>,
    pub selected_indices: Vec<usize>,
}

impl MillerColumn {
    pub fn selected_node(&self) -> Option<&FsNode> {
        self.selected_index.and_then(|idx| self.entries.get(idx))
    }

    pub fn selected_nodes(&self) -> Vec<&FsNode> {
        self.selected_indices
            .iter()
            .filter_map(|&idx| self.entries.get(idx))
            .collect()
    }
}

/// Path segment for the top Path Bar trail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathCrumb {
    pub label: String,
    pub path: PathBuf,
}

/// State of a single File Viewer window.
#[derive(Debug, Clone)]
pub struct ViewerState {
    pub root_path: PathBuf,
    pub current_path: PathBuf,
    pub view_mode: ViewMode,
    pub show_hidden: bool,
    pub shelf_height: f32,
    pub shelf: Vec<ShelfItem>,
    pub columns: Vec<MillerColumn>,
    pub active_column: usize,
    pub selected_node: Option<FsNode>,
    pub selected_nodes: Vec<FsNode>,
    pub status_message: Option<String>,
}

impl ViewerState {
    pub fn new(root_path: PathBuf, mut shelf: Vec<ShelfItem>, show_hidden: bool) -> Self {
        // Ensure legacy shelf items without grid coordinates don't overlap at (0, 0).
        let mut occupied: Vec<(usize, usize)> = Vec::new();
        for item in &mut shelf {
            if occupied.contains(&(item.col, item.row)) {
                let mut placed = false;
                for r in 0..8 {
                    for c in 0..8 {
                        if !occupied.contains(&(c, r)) {
                            item.col = c;
                            item.row = r;
                            placed = true;
                            break;
                        }
                    }
                    if placed {
                        break;
                    }
                }
            }
            occupied.push((item.col, item.row));
        }

        let current_path = root_path.clone();
        Self {
            root_path,
            current_path,
            view_mode: ViewMode::Browser,
            show_hidden,
            shelf_height: 86.0,
            shelf,
            columns: Vec::new(),
            active_column: 0,
            selected_node: None,
            selected_nodes: Vec::new(),
            status_message: None,
        }
    }

    /// Computes clickable Path Bar segments from `/` (or `~` if inside home) to `current_path`.
    pub fn path_crumbs(&self) -> Vec<PathCrumb> {
        let mut crumbs = Vec::new();
        let mut accum = PathBuf::new();
        for comp in self.current_path.components() {
            accum.push(comp.as_os_str());
            let label = match comp {
                std::path::Component::RootDir => "/".to_string(),
                _ => comp.as_os_str().to_string_lossy().into_owned(),
            };
            crumbs.push(PathCrumb {
                label,
                path: accum.clone(),
            });
        }
        if crumbs.is_empty() {
            crumbs.push(PathCrumb {
                label: "/".to_string(),
                path: PathBuf::from("/"),
            });
        }
        crumbs
    }

    pub fn add_to_shelf(&mut self, node: &FsNode) {
        if self.shelf.iter().any(|item| item.path == node.path && !item.is_group()) {
            return;
        }
        let (col, row) = self.first_free_shelf_slot(8);
        self.shelf.push(ShelfItem {
            name: node.name.clone(),
            path: node.path.clone(),
            is_dir: node.kind.is_container(),
            col,
            row,
            paths: Vec::new(),
            is_volume: false,
        });
    }

    pub fn pin_to_shelf_at(&mut self, node: &FsNode, col: usize, row: usize) {
        if let Some(existing) = self
            .shelf
            .iter()
            .find(|item| item.path == node.path && !item.is_group())
        {
            let path = existing.path.clone();
            self.move_shelf_item(&path, col, row);
            return;
        }
        let (target_col, target_row) =
            if self.shelf.iter().any(|i| i.col == col && i.row == row) {
                self.first_free_shelf_slot(8)
            } else {
                (col, row)
            };
        self.shelf.push(ShelfItem {
            name: node.name.clone(),
            path: node.path.clone(),
            is_dir: node.kind.is_container(),
            col: target_col,
            row: target_row,
            paths: Vec::new(),
            is_volume: false,
        });
    }

    pub fn pin_group_to_shelf_at(&mut self, nodes: &[FsNode], col: usize, row: usize) {
        if nodes.len() <= 1 {
            if let Some(first) = nodes.first() {
                self.pin_to_shelf_at(first, col, row);
            }
            return;
        }
        let (target_col, target_row) =
            if self.shelf.iter().any(|i| i.col == col && i.row == row) {
                self.first_free_shelf_slot(8)
            } else {
                (col, row)
            };
        let parent = nodes[0]
            .path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| self.current_path.clone());
        let paths: Vec<PathBuf> = nodes.iter().map(|n| n.path.clone()).collect();
        let name = format!("{} items", paths.len());
        // Unique key path for group identity if needed: parent + count
        self.shelf.push(ShelfItem {
            name,
            path: parent,
            is_dir: true,
            col: target_col,
            row: target_row,
            paths,
            is_volume: false,
        });
    }

    pub fn first_free_shelf_slot(&self, max_cols: usize) -> (usize, usize) {
        for r in 0..8 {
            for c in 0..max_cols {
                if !self.shelf.iter().any(|i| i.col == c && i.row == r) {
                    return (c, r);
                }
            }
        }
        (self.shelf.len(), 0)
    }

    pub fn move_shelf_item(&mut self, path: &Path, col: usize, row: usize) {
        if self.shelf.iter().any(|i| i.col == col && i.row == row && i.path != path) {
            return;
        }
        if let Some(item) = self.shelf.iter_mut().find(|i| i.path == path) {
            item.col = col;
            item.row = row;
        }
    }

    pub fn remove_from_shelf(&mut self, path: &Path) {
        self.shelf.retain(|item| item.path != path);
    }

    pub fn remove_shelf_at(&mut self, col: usize, row: usize) {
        self.shelf
            .retain(|item| !(item.col == col && item.row == row));
    }

    pub fn move_shelf_at(
        &mut self,
        from_col: usize,
        from_row: usize,
        to_col: usize,
        to_row: usize,
    ) {
        if self
            .shelf
            .iter()
            .any(|i| i.col == to_col && i.row == to_row)
        {
            return;
        }
        if let Some(item) = self
            .shelf
            .iter_mut()
            .find(|i| i.col == from_col && i.row == from_row)
        {
            item.col = to_col;
            item.row = to_row;
        }
    }

    pub fn adjust_shelf_height(&mut self, delta: f32) {
        self.shelf_height = (self.shelf_height + delta).clamp(72.0, 280.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs_node::NodeKind;

    #[test]
    fn path_crumbs_split_cleanly() {
        let viewer = ViewerState::new(PathBuf::from("/Users/eddie/work"), vec![], false);
        let crumbs = viewer.path_crumbs();
        let labels: Vec<&str> = crumbs.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, vec!["/", "Users", "eddie", "work"]);
    }

    #[test]
    fn shelf_deduplicates_items() {
        let mut viewer = ViewerState::new(PathBuf::from("/tmp"), vec![], false);
        let node = FsNode {
            name: "docs".into(),
            path: PathBuf::from("/tmp/docs"),
            kind: NodeKind::Directory,
            size: 0,
            modified: None,
            mode: 0o755,
            is_hidden: false,
            symlink_target: None,
        };
        viewer.add_to_shelf(&node);
        viewer.add_to_shelf(&node);
        assert_eq!(viewer.shelf.len(), 1);
        viewer.remove_from_shelf(&node.path);
        assert!(viewer.shelf.is_empty());
    }
}
