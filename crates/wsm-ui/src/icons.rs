use iced::widget::{image, svg};
use iced::{Color, Element, Length};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use wsm_core::{FsNode, NodeKind};

const SVG_FOLDER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M2 5a2 2 0 0 1 2-2h5l2 2h9a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5z"/></svg>"#;
const SVG_FILE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M6 2a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8l-6-6H6zm7 1.5L18.5 9H13V3.5z"/></svg>"#;
const SVG_SYMLINK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M10 6H6a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-4h-2v4H6V8h4V6zm4-2v2h3.59l-7.3 7.29 1.42 1.42L19 7.41V11h2V4h-7z"/></svg>"#;
const SVG_APP: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zm0 4v10h16V8H4z"/></svg>"#;
const SVG_RTFD: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M6 2h9l5 5v13a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2zm2 9v2h8v-2H8zm0 4v2h6v-2H8z"/></svg>"#;
const SVG_MULTI: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M4 6H2v14c0 1.1.9 2 2 2h14v-2H4V6zm16-4H8c-1.1 0-2 .9-2 2v12c0 1.1.9 2 2 2h12c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2zm-1 9H9V9h10v2zm-4 4H9v-2h6v2zm4-8H9V5h10v2z"/></svg>"#;

// MIME-type category icons
const SVG_IMAGE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M4 3h16a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zm4.5 5a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3zM5 18h14l-4.5-6-3.5 4.5-2.5-3L5 18z"/></svg>"#;
const SVG_AUDIO: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M12 3v10.55A4 4 0 1 0 14 17V7h4V3h-6z"/></svg>"#;
const SVG_VIDEO: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zm6 4v8l7-4-7-4z"/></svg>"#;
const SVG_ARCHIVE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M4 3h16a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zm1 6h14v11a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V9zm5 3v2h4v-2h-4z"/></svg>"#;
const SVG_CODE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M8.7 15.9L4.8 12l3.9-3.9L7.3 6.7 2 12l5.3 5.3 1.4-1.4zm6.6 0l3.9-3.9-3.9-3.9 1.4-1.4L22 12l-5.3 5.3-1.4-1.4z"/></svg>"#;
const SVG_DATA: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M8 3a2 2 0 0 0-2 2v4a2 2 0 0 1-2 2H3v2h1a2 2 0 0 1 2 2v4a2 2 0 0 0 2 2h2v-2H8v-5a2 2 0 0 0-2-2 2 2 0 0 0 2-2V5h2V3H8zm8 0h-2v2h2v4a2 2 0 0 0 2 2 2 2 0 0 0-2 2v5h-2v2h2a2 2 0 0 0 2-2v-4a2 2 0 0 1 2-2h1v-2h-1a2 2 0 0 1-2-2V5a2 2 0 0 0-2-2z"/></svg>"#;
const SVG_TEXT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M6 2h8l6 6v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2zm7 1.5V9h5.5L13 3.5zM8 12v2h8v-2H8zm0 4v2h6v-2H8z"/></svg>"#;
const SVG_TABLE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M4 3h16a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zm0 6v4h7V9H4zm9 0v4h7V9h-7zm-9 6v4h7v-4H4zm9 0v4h7v-4h-7z"/></svg>"#;
const SVG_BINARY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M9 2h6v2h2v2h2v12h-2v2h-2v2H9v-2H7v-2H5V6h2V4h2V2zm0 6v8h6V8H9z"/></svg>"#;
const SVG_FONT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M10.9 4L5.5 19h2.3l1.3-3.8h5.8l1.3 3.8h2.3L13.1 4h-2.2zm-.9 9.2L12 7.4l2 5.8h-4z"/></svg>"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MimeCategory {
    Image,
    Audio,
    Video,
    Archive,
    Code,
    Data,
    Text,
    Table,
    Binary,
    Font,
    Generic,
}

pub fn classify_mime(path: &Path) -> MimeCategory {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return MimeCategory::Generic;
    };
    match ext.to_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tiff" | "tif" | "svg" | "ico"
        | "heic" | "raw" => MimeCategory::Image,
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "aiff" | "opus" => MimeCategory::Audio,
        "mp4" | "mov" | "mkv" | "avi" | "webm" | "m4v" => MimeCategory::Video,
        "zip" | "tar" | "gz" | "bz2" | "xz" | "7z" | "rar" | "dmg" | "iso" | "pkg" | "deb"
        | "rpm" => MimeCategory::Archive,
        "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "c" | "cpp" | "cc" | "h" | "hpp" | "go"
        | "java" | "swift" | "rb" | "sh" | "zsh" | "bash" | "html" | "css" | "sql" | "php" => {
            MimeCategory::Code
        }
        "json" | "toml" | "yaml" | "yml" | "xml" | "ini" | "env" | "lock" | "plist" => {
            MimeCategory::Data
        }
        "txt" | "md" | "markdown" | "log" | "rst" | "pdf" | "doc" | "docx" | "rtf" | "odt"
        | "pages" => MimeCategory::Text,
        "csv" | "tsv" | "xls" | "xlsx" | "ods" | "numbers" => MimeCategory::Table,
        "exe" | "bin" | "so" | "dylib" | "dll" | "wasm" | "o" | "a" => MimeCategory::Binary,
        "ttf" | "otf" | "woff" | "woff2" => MimeCategory::Font,
        _ => MimeCategory::Generic,
    }
}

#[derive(Default)]
pub struct IconCache {
    app_icons: HashMap<PathBuf, Option<image::Handle>>,
}

impl IconCache {
    /// Ensures cached raster icons exist for any `.app` bundles in `nodes`.
    pub fn ensure_app_icons(&mut self, nodes: &[FsNode]) {
        for node in nodes {
            if node.kind == NodeKind::BundleApp {
                self.ensure_app_icon_for_path(&node.path);
            }
        }
    }

    pub fn ensure_app_icon_for_path(&mut self, path: &Path) {
        if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("app"))
            .unwrap_or(false)
            && !self.app_icons.contains_key(path)
        {
            let handle = extract_app_icon_handle(path);
            self.app_icons.insert(path.to_path_buf(), handle);
        }
    }

    pub fn node_icon<'a, M: 'a>(
        &self,
        node: &FsNode,
        size: f32,
        tint: Color,
    ) -> Element<'a, M> {
        self.path_icon(&node.path, node.kind, size, tint)
    }

    pub fn path_icon<'a, M: 'a>(
        &self,
        path: &Path,
        kind: NodeKind,
        size: f32,
        tint: Color,
    ) -> Element<'a, M> {
        self.path_icon_opacity(path, kind, size, tint, 1.0)
    }

    pub fn path_icon_opacity<'a, M: 'a>(
        &self,
        path: &Path,
        kind: NodeKind,
        size: f32,
        tint: Color,
        opacity: f32,
    ) -> Element<'a, M> {
        if kind == NodeKind::BundleApp {
            if let Some(Some(handle)) = self.app_icons.get(path) {
                return image(handle.clone())
                    .width(Length::Fixed(size))
                    .height(Length::Fixed(size))
                    .opacity(opacity)
                    .into();
            }
        }
        let faded = Color {
            a: tint.a * opacity,
            ..tint
        };
        if kind == NodeKind::File {
            return mime_svg_icon(path, size, faded);
        }
        kind_svg_icon(kind, size, faded)
    }
}

pub fn mime_svg_icon<'a, M: 'a>(path: &Path, size: f32, tint: Color) -> Element<'a, M> {
    let bytes = match classify_mime(path) {
        MimeCategory::Image => SVG_IMAGE,
        MimeCategory::Audio => SVG_AUDIO,
        MimeCategory::Video => SVG_VIDEO,
        MimeCategory::Archive => SVG_ARCHIVE,
        MimeCategory::Code => SVG_CODE,
        MimeCategory::Data => SVG_DATA,
        MimeCategory::Text => SVG_TEXT,
        MimeCategory::Table => SVG_TABLE,
        MimeCategory::Binary => SVG_BINARY,
        MimeCategory::Font => SVG_FONT,
        MimeCategory::Generic => SVG_FILE,
    };
    svg(svg::Handle::from_memory(bytes))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(tint) })
        .into()
}

pub fn kind_svg_icon<'a, M: 'a>(kind: NodeKind, size: f32, tint: Color) -> Element<'a, M> {
    let bytes = match kind {
        NodeKind::Directory => SVG_FOLDER,
        NodeKind::File => SVG_FILE,
        NodeKind::Symlink => SVG_SYMLINK,
        NodeKind::BundleApp => SVG_APP,
        NodeKind::BundleRtfd => SVG_RTFD,
    };
    svg(svg::Handle::from_memory(bytes))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(tint) })
        .into()
}

pub fn multi_svg_icon<'a, M: 'a>(size: f32, tint: Color) -> Element<'a, M> {
    svg(svg::Handle::from_memory(SVG_MULTI))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(tint) })
        .into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolbarIcon {
    ViewBrowser,
    ViewIcons,
    ViewListing,
    NewViewer,
    NewFolder,
    PinShelf,
    Duplicate,
    Trash,
    Inspector,
    Processes,
    Finder,
    Disks,
    Hidden,
    Refresh,
}

const SVG_TB_BROWSER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M3 4h5v16H3V4zm6.5 0h5v16h-5V4zM16 4h5v16h-5V4z"/></svg>"#;
const SVG_TB_ICONS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M3 3h8v8H3V3zm10 0h8v8h-8V3zM3 13h8v8H3v-8zm10 0h8v8h-8v-8z"/></svg>"#;
const SVG_TB_LISTING: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M4 6h16v2H4V6zm0 5h16v2H4v-2zm0 5h16v2H4v-2z"/></svg>"#;
const SVG_TB_NEW_WIN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M3 4h18a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1zm1 4v10h16V8H4zm7 2h2v2h2v2h-2v2h-2v-2H9v-2h2v-2z"/></svg>"#;
const SVG_TB_NEW_FOLDER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M2 5a2 2 0 0 1 2-2h5l2 2h9a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5zm9 4v3H8v2h3v3h2v-3h3v-2h-3V9h-2z"/></svg>"#;
const SVG_TB_PIN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M16 3v2h-1v5l2 2v2h-4v7l-1 1-1-1v-7H7v-2l2-2V5H8V3h8z"/></svg>"#;
const SVG_TB_DUPLICATE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M16 1H4a2 2 0 0 0-2 2v14h2V3h12V1zm3 4H8a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2zm0 16H8V7h11v14z"/></svg>"#;
const SVG_TB_TRASH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M9 3h6l1 2h4v2H4V5h4l1-2zm1 6h2v9h-2V9zm4 0h2v9h-2V9zM6 9h12l-1 11a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2L6 9z"/></svg>"#;
const SVG_TB_INSPECTOR: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm1 15h-2v-6h2v6zm0-8h-2V7h2v2z"/></svg>"#;
const SVG_TB_PROCESSES: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M3 13h4l2.5-6 4 10 2.5-4H21v-2h-4l-1.5 2.5-4-10L8.5 11H3v2z"/></svg>"#;
const SVG_TB_FINDER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M10 3a7 7 0 1 0 4.39 12.45l4.58 4.58 1.41-1.41-4.58-4.58A7 7 0 0 0 10 3zm0 2a5 5 0 1 1 0 10 5 5 0 0 1 0-10z"/></svg>"#;
const SVG_TB_DISKS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M4 5a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V5zm2 9v5h12v-5H6zm9 2h2v2h-2v-2z"/></svg>"#;
const SVG_TB_HIDDEN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M12 5C7 5 2.7 8.1 1 12.5 2.7 16.9 7 20 12 20s9.3-3.1 11-7.5C21.3 8.1 17 5 12 5zm0 12a4.5 4.5 0 1 1 0-9 4.5 4.5 0 0 1 0 9zm0-7a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5z"/></svg>"#;
const SVG_TB_REFRESH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M17.65 6.35A7.95 7.95 0 0 0 12 4a8 8 0 1 0 7.75 10h-2.1A6 6 0 1 1 12 6c1.66 0 3.14.69 4.22 1.78L13 11h7V4l-2.35 2.35z"/></svg>"#;

pub fn toolbar_svg_icon<'a, M: 'a>(icon: ToolbarIcon, size: f32, tint: Color) -> Element<'a, M> {
    let bytes = match icon {
        ToolbarIcon::ViewBrowser => SVG_TB_BROWSER,
        ToolbarIcon::ViewIcons => SVG_TB_ICONS,
        ToolbarIcon::ViewListing => SVG_TB_LISTING,
        ToolbarIcon::NewViewer => SVG_TB_NEW_WIN,
        ToolbarIcon::NewFolder => SVG_TB_NEW_FOLDER,
        ToolbarIcon::PinShelf => SVG_TB_PIN,
        ToolbarIcon::Duplicate => SVG_TB_DUPLICATE,
        ToolbarIcon::Trash => SVG_TB_TRASH,
        ToolbarIcon::Inspector => SVG_TB_INSPECTOR,
        ToolbarIcon::Processes => SVG_TB_PROCESSES,
        ToolbarIcon::Finder => SVG_TB_FINDER,
        ToolbarIcon::Disks => SVG_TB_DISKS,
        ToolbarIcon::Hidden => SVG_TB_HIDDEN,
        ToolbarIcon::Refresh => SVG_TB_REFRESH,
    };
    svg(svg::Handle::from_memory(bytes))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(tint) })
        .into()
}

fn extract_app_icon_handle(app_path: &Path) -> Option<image::Handle> {
    #[cfg(target_os = "macos")]
    {
        let cache_dir = std::env::temp_dir().join("wsm_icon_cache");
        let _ = fs::create_dir_all(&cache_dir);

        let mut hasher = DefaultHasher::new();
        app_path.hash(&mut hasher);
        let key = hasher.finish();
        let out_png = cache_dir.join(format!("{key}.png"));

        if out_png.exists() {
            return Some(image::Handle::from_path(out_png));
        }

        let icns = find_macos_icns(app_path)?;
        let status = Command::new("sips")
            .args(["-s", "format", "png", "-z", "64", "64"])
            .arg(&icns)
            .arg("--out")
            .arg(&out_png)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .ok()?;

        if status.success() && out_png.exists() {
            Some(image::Handle::from_path(out_png))
        } else {
            None
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = app_path;
        None
    }
}

#[cfg(target_os = "macos")]
fn find_macos_icns(app_path: &Path) -> Option<PathBuf> {
    let resources = app_path.join("Contents/Resources");
    if !resources.is_dir() {
        return None;
    }

    let plist = app_path.join("Contents/Info.plist");
    if plist.is_file() {
        if let Ok(output) = Command::new("defaults")
            .args(["read"])
            .arg(&plist)
            .arg("CFBundleIconFile")
            .output()
        {
            if output.status.success() {
                let mut name = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if !name.is_empty() {
                    if !name.ends_with(".icns") {
                        name.push_str(".icns");
                    }
                    let candidate = resources.join(&name);
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
    }

    // Fallback: first .icns in Contents/Resources
    if let Ok(entries) = fs::read_dir(&resources) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("icns") {
                return Some(p);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_mime_extensions() {
        assert_eq!(classify_mime(Path::new("photo.PNG")), MimeCategory::Image);
        assert_eq!(classify_mime(Path::new("main.rs")), MimeCategory::Code);
        assert_eq!(classify_mime(Path::new("Cargo.toml")), MimeCategory::Data);
        assert_eq!(classify_mime(Path::new("archive.zip")), MimeCategory::Archive);
        assert_eq!(classify_mime(Path::new("track.mp3")), MimeCategory::Audio);
        assert_eq!(classify_mime(Path::new("clip.mp4")), MimeCategory::Video);
        assert_eq!(classify_mime(Path::new("sheet.xlsx")), MimeCategory::Table);
        assert_eq!(classify_mime(Path::new("notes.md")), MimeCategory::Text);
        assert_eq!(classify_mime(Path::new("README")), MimeCategory::Generic);
    }
}
