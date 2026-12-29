use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PluginError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Plugin returned error: {0}")]
    Remote(String),
}

pub type Result<T> = std::result::Result<T, PluginError>;

/// Declarative `manifest.toml` for an out-of-process `WMInspector` plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InspectorManifest {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub extensions: Vec<String>,
}

/// Discovered plugin bundle on disk.
#[derive(Debug, Clone)]
pub struct InspectorPlugin {
    pub dir: PathBuf,
    pub manifest: InspectorManifest,
}

/// Declarative UI payload returned by a plugin's `revert` method.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InspectorPayload {
    pub title: String,
    #[serde(default)]
    pub fields: BTreeMap<String, String>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize)]
struct RpcRequest<'a> {
    method: &'a str,
    path: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    fields: Option<&'a BTreeMap<String, String>>,
}

#[derive(Debug, Deserialize)]
struct RpcResponse {
    ok: bool,
    payload: Option<InspectorPayload>,
    error: Option<String>,
}

/// Returns the user Inspectors plugin directory.
pub fn inspectors_dir() -> Option<PathBuf> {
    ProjectDirs::from("org", "wsmanager", "wsmanager")
        .map(|dirs| dirs.data_local_dir().join("Inspectors"))
}

/// Discovers all valid `manifest.toml` inspector plugins.
pub fn discover_plugins() -> Vec<InspectorPlugin> {
    let Some(root) = inspectors_dir() else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };

    let mut plugins = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let manifest_path = dir.join("manifest.toml");
        if let Ok(raw) = fs::read_to_string(&manifest_path) {
            if let Ok(manifest) = toml::from_str::<InspectorManifest>(&raw) {
                plugins.push(InspectorPlugin { dir, manifest });
            }
        }
    }
    plugins
}

impl InspectorPlugin {
    pub fn matches_extension(&self, path: &Path) -> bool {
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            return false;
        };
        self.manifest
            .extensions
            .iter()
            .any(|e| e.eq_ignore_ascii_case(ext))
    }

    /// Invokes `revert` on the out-of-process plugin (mirrors NeXTSTEP `WMInspector -revert:`).
    pub fn revert(&self, target: &Path) -> Result<InspectorPayload> {
        let req = RpcRequest {
            method: "revert",
            path: &target.to_string_lossy(),
            fields: None,
        };
        let resp = self.call_rpc(&req)?;
        Ok(resp.payload.unwrap_or_default())
    }

    /// Invokes `ok` on the out-of-process plugin (mirrors NeXTSTEP `WMInspector -ok:`).
    pub fn ok(&self, target: &Path, fields: &BTreeMap<String, String>) -> Result<()> {
        let req = RpcRequest {
            method: "ok",
            path: &target.to_string_lossy(),
            fields: Some(fields),
        };
        let _ = self.call_rpc(&req)?;
        Ok(())
    }

    fn call_rpc(&self, req: &RpcRequest<'_>) -> Result<RpcResponse> {
        let cmd_path = if Path::new(&self.manifest.command).is_relative() {
            self.dir.join(&self.manifest.command)
        } else {
            PathBuf::from(&self.manifest.command)
        };

        let mut child = Command::new(cmd_path)
            .args(&self.manifest.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;

        if let Some(mut stdin) = child.stdin.take() {
            let line = serde_json::to_string(req)?;
            writeln!(stdin, "{line}")?;
        }

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| PluginError::Remote("Plugin stdout unavailable".into()))?;
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let _ = child.wait();

        let resp: RpcResponse = serde_json::from_str(line.trim())?;
        if resp.ok {
            Ok(resp)
        } else {
            Err(PluginError::Remote(
                resp.error.unwrap_or_else(|| "Unknown plugin error".into()),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_declared_extensions_case_insensitively() {
        let plugin = InspectorPlugin {
            dir: PathBuf::from("/tmp"),
            manifest: InspectorManifest {
                name: "Test".into(),
                command: "echo".into(),
                args: vec![],
                extensions: vec!["gltf".into(), "glb".into()],
            },
        };
        assert!(plugin.matches_extension(Path::new("model.GLB")));
        assert!(!plugin.matches_extension(Path::new("notes.txt")));
    }
}
