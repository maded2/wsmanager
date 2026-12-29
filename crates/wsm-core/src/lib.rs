pub mod config;
pub mod dock;
pub mod fs_node;
pub mod inspector;
pub mod viewer;

pub use config::WorkspaceConfig;
pub use dock::{AppEntry, AppRunState, DockState, DockTile};
pub use fs_node::{format_permissions, format_size, FsNode, NodeKind};
pub use inspector::{
    BackgroundJob, ContentPreview, ExtensionHandlers, InspectorState, InspectorTab, JobStatus,
    ProcessEntry, ProcessesTab,
};
pub use viewer::{MillerColumn, ShelfItem, ViewMode, ViewerState};
