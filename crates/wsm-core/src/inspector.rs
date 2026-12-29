use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The four classic NeXTSTEP Inspector tabs (`Cmd/Ctrl + 1..4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InspectorTab {
    #[default]
    Attributes,
    Contents,
    Tools,
    AccessControl,
}

impl InspectorTab {
    pub fn title(&self) -> &'static str {
        match self {
            Self::Attributes => "Attributes",
            Self::Contents => "Contents",
            Self::Tools => "Tools",
            Self::AccessControl => "Access",
        }
    }
}

/// Content preview payload generated for the Contents Inspector.
#[derive(Debug, Clone)]
pub enum ContentPreview {
    None,
    Text(String),
    Image(PathBuf),
    DirectorySummary { item_count: usize, total_bytes: u64 },
    Binary { size: u64 },
}

/// State for the floating Inspector Panel.
#[derive(Debug, Clone, Default)]
pub struct InspectorState {
    pub tab: InspectorTab,
    pub target_path: Option<PathBuf>,
    pub edited_mode: u32,
    pub preview: ContentPreview,
    pub acl_summary: String,
    pub status: Option<String>,
}

impl Default for ContentPreview {
    fn default() -> Self {
        Self::None
    }
}

impl InspectorState {
    pub fn toggle_mode_bit(&mut self, bit: u32) {
        self.edited_mode ^= bit;
    }
}

/// The two tabs of the NeXTSTEP Processes Panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProcessesTab {
    #[default]
    Applications,
    Background,
}

/// A running process entry displayed in the Processes Panel.
#[derive(Debug, Clone)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub memory_kb: u64,
}

/// Status of a background workspace operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobStatus {
    Running,
    Completed,
    Failed(String),
}

/// A background file operation tracked by the Processes Panel.
#[derive(Debug, Clone)]
pub struct BackgroundJob {
    pub id: u64,
    pub description: String,
    pub status: JobStatus,
}

/// User-configured default application overrides by lowercase file extension.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExtensionHandlers {
    pub defaults: BTreeMap<String, PathBuf>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspector_toggles_unix_permission_bits() {
        let mut insp = InspectorState {
            edited_mode: 0o644,
            ..Default::default()
        };
        insp.toggle_mode_bit(0o100);
        assert_eq!(insp.edited_mode, 0o744);
        insp.toggle_mode_bit(0o004);
        assert_eq!(insp.edited_mode, 0o740);
    }
}
