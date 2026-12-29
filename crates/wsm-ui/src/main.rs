mod icons;
mod native_menu;
mod panels;
mod theme;

use icons::{kind_svg_icon, multi_svg_icon, toolbar_svg_icon, IconCache, ToolbarIcon};
use iced::event::{self, Event};
use iced::keyboard::{self, key::Named, Key, Modifiers};
use iced::mouse;
use iced::widget::{
    button, column, container, horizontal_rule, mouse_area, row, scrollable, stack, text,
    text_input, tooltip, vertical_rule, Space,
};
use iced::{window, Alignment, Element, Length, Size, Subscription, Task, Theme};
use native_menu::MenuAction;
#[cfg(target_os = "macos")]
use native_menu::{set_macos_app_icon, NativeMenuBar};

const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/wsmanager_icon.png");

fn app_window_icon() -> Option<window::Icon> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    window::icon::from_rgba(img.into_raw(), w, h).ok()
}
use std::collections::BTreeMap;
use std::path::PathBuf;
use theme::NextPalette;
use wsm_core::{
    format_permissions, format_size, AppEntry, BackgroundJob, FsNode, InspectorState,
    InspectorTab, JobStatus, MillerColumn, NodeKind, ProcessEntry, ProcessesTab, ShelfItem,
    ViewMode, ViewerState, WorkspaceConfig,
};
use wsm_platform::{
    create_untitled_folder, discover_installed_apps, duplicate_item, eject_volume, empty_trash,
    kill_process, launch_app, list_mounted_volumes, list_processes, load_content_preview,
    move_to_trash, open_path, open_with_app, read_acl_summary, read_dir_sorted,
    search_filesystem, set_unix_permissions, FinderFilter, FinderHit, FinderQuery,
};
use wsm_plugin::{discover_plugins, InspectorPlugin};

fn main() -> iced::Result {
    iced::daemon(WsDaemon::title, WsDaemon::update, WsDaemon::view)
        .theme(WsDaemon::theme)
        .subscription(WsDaemon::subscription)
        .run_with(WsDaemon::new)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowKind {
    Viewer,
    AppLauncher,
    Inspector,
    Processes,
    Finder,
}

#[derive(Debug, Clone)]
enum DragPayload {
    Nodes(Vec<FsNode>),
    ShelfSlot {
        col: usize,
        row: usize,
        item: ShelfItem,
    },
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    WindowClosed(window::Id),
    WindowEvent(window::Id, window::Event),
    OpenNewViewer(Option<PathBuf>),
    OpenAppLauncher,
    NavigateTo { win: window::Id, path: PathBuf },
    RevealShelfItem { win: window::Id, col: usize, row: usize },
    SelectInColumn { win: window::Id, col_idx: usize, row_idx: usize },
    OpenSelected(window::Id),
    OpenAsFolder { win: window::Id, path: PathBuf },
    SwitchViewMode { win: window::Id, mode: ViewMode },
    PinSelectedToShelf(window::Id),
    ShelfDropAt { win: window::Id, col: usize, row: usize },
    AdjustShelf { win: window::Id, delta: f32 },
    StartResizeShelf(window::Id),
    StartDragFromColumn { win: window::Id, col_idx: usize, row_idx: usize },
    StartDragFromPath { win: window::Id, path: PathBuf },
    StartDragFromPathGroup(window::Id),
    ClickPathCrumb { win: window::Id, path: PathBuf, is_selected_file: bool },
    StartDragFromShelf { col: usize, row: usize, item: ShelfItem },
    DropOnShelfCell { win: window::Id, col: usize, row: usize },
    ClearDrag,
    ModifiersChanged(Modifiers),
    CursorLeft,
    CursorMoved(window::Id, f32, f32),
    MouseReleased,
    CreateFolder(window::Id),
    DuplicateSelected(window::Id),
    TrashSelected(window::Id),
    ToggleHidden(window::Id),
    RefreshViewer(window::Id),
    EmptyTrash,
    OpenTrash,
    LauncherFilterChanged(String),
    LauncherLaunchApp(AppEntry),
    OpenInspector(InspectorTab),
    InspectorTogglePerm(u32),
    InspectorApplyPerms,
    InspectorOpenWith { file: PathBuf, app: PathBuf },
    InspectorSetDefault { ext: String, app: PathBuf },
    OpenProcesses,
    SwitchProcessesTab(ProcessesTab),
    RefreshProcesses,
    KillProcess { pid: u32, force: bool },
    OpenFinder,
    FinderNameChanged(String),
    FinderContentChanged(String),
    FinderFilterChanged(FinderFilter),
    RunFinder,
    FinderOpenHit(PathBuf),
    EjectSelectedVolume,
    InitNativeMenu,
    PollNativeMenu,
    RefreshPlugins,
    SyncOsTheme,
    KeyPressed(Key, Modifiers),
}

pub(crate) struct WsDaemon {
    pub(crate) config: WorkspaceConfig,
    windows: BTreeMap<window::Id, WindowKind>,
    pub(crate) viewers: BTreeMap<window::Id, ViewerState>,
    viewer_scroll_ids: BTreeMap<window::Id, scrollable::Id>,
    viewer_sizes: BTreeMap<window::Id, Size>,
    pub(crate) focused_viewer: Option<window::Id>,
    pub(crate) installed_apps: Vec<AppEntry>,
    launcher_filter: String,
    pub(crate) inspector: InspectorState,
    pub(crate) processes_tab: ProcessesTab,
    pub(crate) processes: Vec<ProcessEntry>,
    pub(crate) background_jobs: Vec<BackgroundJob>,
    next_job_id: u64,
    pub(crate) finder_root: PathBuf,
    pub(crate) finder_name: String,
    pub(crate) finder_content: String,
    pub(crate) finder_filter: FinderFilter,
    pub(crate) finder_hits: Vec<FinderHit>,
    pub(crate) plugins: Vec<InspectorPlugin>,
    pub(crate) is_dark: bool,
    pub(crate) icons: IconCache,
    resizing_shelf: Option<(window::Id, f32, Option<f32>)>,
    shelf_moving: Option<PathBuf>,
    dragging: Option<DragPayload>,
    drag_cursor: Option<(window::Id, f32, f32)>,
    drag_origin: Option<(f32, f32)>,
    drag_moved: bool,
    modifiers: Modifiers,
    #[cfg(target_os = "macos")]
    native_menu: Option<NativeMenuBar>,
}

impl WsDaemon {
    fn new() -> (Self, Task<Message>) {
        let config = WorkspaceConfig::load();
        let start_path = config
            .last_directory
            .clone()
            .filter(|p| p.is_dir())
            .or_else(|| directories::UserDirs::new().map(|u| u.home_dir().to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("/"));

        let (viewer_id, open_viewer) = window::open(window::Settings {
            size: Size::new(1020.0, 700.0),
            position: window::Position::Centered,
            icon: app_window_icon(),
            ..Default::default()
        });

        let mut daemon = Self {
            windows: BTreeMap::from([(viewer_id, WindowKind::Viewer)]),
            viewers: BTreeMap::new(),
            viewer_scroll_ids: BTreeMap::new(),
            viewer_sizes: BTreeMap::new(),
            focused_viewer: Some(viewer_id),
            installed_apps: Vec::new(),
            launcher_filter: String::new(),
            inspector: InspectorState::default(),
            processes_tab: ProcessesTab::default(),
            processes: Vec::new(),
            background_jobs: Vec::new(),
            next_job_id: 1,
            finder_root: start_path.clone(),
            finder_name: String::new(),
            finder_content: String::new(),
            finder_filter: FinderFilter::default(),
            finder_hits: Vec::new(),
            plugins: discover_plugins(),
            is_dark: detect_os_dark(),
            icons: IconCache::default(),
            resizing_shelf: None,
            shelf_moving: None,
            dragging: None,
            drag_cursor: None,
            drag_origin: None,
            drag_moved: false,
            modifiers: Modifiers::empty(),
            #[cfg(target_os = "macos")]
            native_menu: None,
            config,
        };

        daemon.init_viewer(viewer_id, start_path);
        daemon.sync_volumes_to_shelf();
        if let Some(v) = daemon.viewers.get(&viewer_id) {
            for col in &v.columns {
                daemon.icons.ensure_app_icons(&col.entries);
            }
            for item in &v.shelf {
                daemon.icons.ensure_app_icon_for_path(&item.path);
            }
        }

        let snap_task = daemon.snap_columns_right(viewer_id);
        (
            daemon,
            Task::batch([
                open_viewer.discard(),
                Task::done(Message::InitNativeMenu),
                snap_task,
            ]),
        )
    }

    fn theme(&self, _id: window::Id) -> Theme {
        if self.is_dark {
            Theme::Dark
        } else {
            Theme::Light
        }
    }

    pub(crate) fn palette(&self) -> NextPalette {
        if self.is_dark {
            NextPalette::dark()
        } else {
            NextPalette::light()
        }
    }

    fn title(&self, id: window::Id) -> String {
        match self.windows.get(&id) {
            Some(WindowKind::Viewer) => {
                if let Some(v) = self.viewers.get(&id) {
                    format!("Workspace — {}", v.current_path.display())
                } else {
                    "Workspace — File Viewer".into()
                }
            }
            Some(WindowKind::AppLauncher) => "Applications".into(),
            Some(WindowKind::Inspector) => {
                format!("Inspector — {}", self.inspector.tab.title())
            }
            Some(WindowKind::Processes) => "Processes".into(),
            Some(WindowKind::Finder) => "Finder".into(),
            None => "wsmanager".into(),
        }
    }

    fn init_viewer(&mut self, id: window::Id, start_path: PathBuf) {
        let mut viewer = ViewerState::new(
            start_path.clone(),
            self.config.shelf_items.clone(),
            self.config.show_hidden,
        );
        viewer.shelf_height = self.config.shelf_height.clamp(72.0, 280.0);
        Self::populate_viewer(&mut viewer, start_path);
        for item in &viewer.shelf {
            self.icons.ensure_app_icon_for_path(&item.path);
        }
        self.viewers.insert(id, viewer);
        self.viewer_scroll_ids
            .insert(id, scrollable::Id::unique());
        self.viewer_sizes.insert(id, Size::new(1020.0, 700.0));
        self.sync_volumes_to_shelf();
    }

    fn sync_volumes_to_shelf(&mut self) {
        let volumes = list_mounted_volumes();
        let volume_paths: Vec<PathBuf> = volumes.iter().map(|v| v.mount_point.clone()).collect();
        let mut changed = false;

        // Remove volumes from config shelf that are no longer mounted.
        let before = self.config.shelf_items.len();
        self.config
            .shelf_items
            .retain(|item| !item.is_volume || volume_paths.contains(&item.path));
        if self.config.shelf_items.len() != before {
            changed = true;
        }

        // Add newly mounted volumes to the first free shelf slot.
        for vol in volumes {
            if !self
                .config
                .shelf_items
                .iter()
                .any(|item| item.path == vol.mount_point)
            {
                let mut col = 0;
                let mut row = 0;
                'outer: for r in 0..8 {
                    for c in 0..8 {
                        if !self
                            .config
                            .shelf_items
                            .iter()
                            .any(|i| i.col == c && i.row == r)
                        {
                            col = c;
                            row = r;
                            break 'outer;
                        }
                    }
                }
                self.config.shelf_items.push(ShelfItem {
                    name: vol.name,
                    path: vol.mount_point,
                    is_dir: true,
                    col,
                    row,
                    paths: Vec::new(),
                    is_volume: true,
                });
                changed = true;
            }
        }

        // Mirror volume additions/removals into all open viewers without clobbering manual layout.
        for viewer in self.viewers.values_mut() {
            viewer
                .shelf
                .retain(|item| !item.is_volume || volume_paths.contains(&item.path));
            for cfg_item in &self.config.shelf_items {
                if cfg_item.is_volume && !viewer.shelf.iter().any(|i| i.path == cfg_item.path) {
                    let (col, row) = viewer.first_free_shelf_slot(8);
                    let mut v_item = cfg_item.clone();
                    v_item.col = col;
                    v_item.row = row;
                    viewer.shelf.push(v_item);
                }
            }
        }

        if changed {
            let _ = self.config.save();
        }
    }

    fn populate_viewer(viewer: &mut ViewerState, target: PathBuf) {
        viewer.current_path = target.clone();
        viewer.columns.clear();
        viewer.selected_node = None;
        viewer.selected_nodes.clear();

        let mut chain: Vec<PathBuf> = Vec::new();
        let mut cur = target.as_path();
        chain.push(cur.to_path_buf());
        while let Some(parent) = cur.parent() {
            chain.push(parent.to_path_buf());
            cur = parent;
        }
        chain.reverse();

        for i in 0..chain.len() {
            let dir = &chain[i];
            let entries = match read_dir_sorted(dir, viewer.show_hidden) {
                Ok(list) => list,
                Err(err) => {
                    viewer.status_message = Some(format!("Cannot read {}: {err}", dir.display()));
                    Vec::new()
                }
            };
            let selected_index = if i + 1 < chain.len() {
                let next = &chain[i + 1];
                entries.iter().position(|n| &n.path == next)
            } else {
                None
            };
            let selected_indices = selected_index.into_iter().collect();
            viewer.columns.push(MillerColumn {
                directory: dir.clone(),
                entries,
                selected_index,
                selected_indices,
            });
        }

        viewer.active_column = viewer.columns.len().saturating_sub(1);
        viewer.status_message = Some(format!(
            "{} items in {}",
            viewer.columns.last().map(|c| c.entries.len()).unwrap_or(0),
            target.display()
        ));
    }

    fn shelf_cols_for_viewer(&self, win: window::Id) -> usize {
        let width = self
            .viewer_sizes
            .get(&win)
            .map(|s| s.width)
            .unwrap_or(1020.0);
        ((width - 20.0) / 100.0).floor().max(1.0) as usize
    }

    fn snap_columns_right(&self, win: window::Id) -> Task<Message> {
        if let Some(scroll_id) = self.viewer_scroll_ids.get(&win).cloned() {
            scrollable::snap_to(scroll_id, scrollable::RelativeOffset::END)
        } else {
            Task::none()
        }
    }

    fn load_path_in_viewer(&mut self, win: window::Id, target: PathBuf) {
        if let Some(viewer) = self.viewers.get_mut(&win) {
            Self::populate_viewer(viewer, target.clone());
            for col in &viewer.columns {
                self.icons.ensure_app_icons(&col.entries);
            }
            self.config.last_directory = Some(target);
            let _ = self.config.save();
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowClosed(id) => {
                self.windows.remove(&id);
                self.viewers.remove(&id);
                self.viewer_scroll_ids.remove(&id);
                self.viewer_sizes.remove(&id);
                if self.focused_viewer == Some(id) {
                    self.focused_viewer = self.viewers.keys().next().copied();
                }
                if self.windows.is_empty() {
                    return iced::exit();
                }
            }
            Message::WindowEvent(id, event) => match event {
                window::Event::Focused => {
                    self.is_dark = detect_os_dark();
                    if self.viewers.contains_key(&id) {
                        self.focused_viewer = Some(id);
                    }
                }
                window::Event::Resized(size) => {
                    if self.viewers.contains_key(&id) {
                        self.viewer_sizes.insert(id, size);
                    }
                }
                _ => {}
            },
            Message::OpenNewViewer(path_opt) => {
                let start = path_opt
                    .filter(|p| p.is_dir())
                    .or_else(|| self.config.last_directory.clone().filter(|p| p.is_dir()))
                    .or_else(|| directories::UserDirs::new().map(|u| u.home_dir().to_path_buf()))
                    .unwrap_or_else(|| PathBuf::from("/"));
                let (id, task) = window::open(window::Settings {
                    size: Size::new(1020.0, 700.0),
                    position: window::Position::Centered,
                    icon: app_window_icon(),
                    ..Default::default()
                });
                self.windows.insert(id, WindowKind::Viewer);
                self.focused_viewer = Some(id);
                self.init_viewer(id, start);
                return Task::batch([task.discard(), self.snap_columns_right(id)]);
            }
            Message::OpenAppLauncher => {
                if let Some((&existing, _)) = self
                    .windows
                    .iter()
                    .find(|(_, kind)| **kind == WindowKind::AppLauncher)
                {
                    return window::gain_focus(existing);
                }
                self.installed_apps = discover_installed_apps();
                let (id, task) = window::open(window::Settings {
                    size: Size::new(460.0, 560.0),
                    position: window::Position::Centered,
                    ..Default::default()
                });
                self.windows.insert(id, WindowKind::AppLauncher);
                return task.discard();
            }
            Message::RevealShelfItem { win, col, row } => {
                if self.drag_moved {
                    return Task::none();
                }
                self.dragging = None;
                self.drag_cursor = None;
                self.drag_origin = None;
                let item_opt = self
                    .viewers
                    .get(&win)
                    .and_then(|v| v.shelf.iter().find(|i| i.col == col && i.row == row))
                    .cloned();
                let Some(item) = item_opt else {
                    return Task::none();
                };
                if item.is_group() {
                    if item.path.is_dir() {
                        self.load_path_in_viewer(win, item.path.clone());
                        if let Some(v) = self.viewers.get_mut(&win) {
                            if let Some(last) = v.columns.last_mut() {
                                let indices: Vec<usize> = last
                                    .entries
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, n)| item.paths.contains(&n.path))
                                    .map(|(idx, _)| idx)
                                    .collect();
                                last.selected_index = indices.first().copied();
                                last.selected_indices = indices;
                                v.selected_nodes =
                                    last.selected_nodes().into_iter().cloned().collect();
                                v.selected_node = v.selected_nodes.first().cloned();
                            }
                        }
                    }
                } else {
                    let path = item.path;
                    let is_bundle = matches!(
                        shelf_item_kind(&path, path.is_dir()),
                        NodeKind::BundleApp | NodeKind::BundleRtfd
                    );
                    if path.is_dir() && !is_bundle {
                        self.load_path_in_viewer(win, path);
                    } else if let Some(parent) = path.parent().map(PathBuf::from) {
                        self.load_path_in_viewer(win, parent);
                        if let Some((col_idx, row_idx)) = self.viewers.get(&win).and_then(|v| {
                            let col_idx = v.columns.len().checked_sub(1)?;
                            let row_idx = v.columns[col_idx]
                                .entries
                                .iter()
                                .position(|n| n.path == path)?;
                            Some((col_idx, row_idx))
                        }) {
                            self.select_in_column(win, col_idx, row_idx);
                        }
                    }
                }
                return self.snap_columns_right(win);
            }
            Message::NavigateTo { win, path } => {
                if path.is_dir() {
                    self.load_path_in_viewer(win, path);
                    return self.snap_columns_right(win);
                } else {
                    let _ = open_path(&path);
                }
            }
            Message::SelectInColumn {
                win,
                col_idx,
                row_idx,
            } => {
                self.select_in_column(win, col_idx, row_idx);
                return self.snap_columns_right(win);
            }
            Message::OpenSelected(win) => {
                if let Some(node) = self
                    .viewers
                    .get(&win)
                    .and_then(|v| v.selected_node.clone())
                {
                    if node.kind == NodeKind::Directory {
                        self.load_path_in_viewer(win, node.path);
                        return self.snap_columns_right(win);
                    } else if let Err(err) = open_path(&node.path) {
                        if let Some(v) = self.viewers.get_mut(&win) {
                            v.status_message = Some(err.to_string());
                        }
                    }
                }
            }
            Message::OpenAsFolder { win, path } => {
                if path.is_dir() {
                    self.load_path_in_viewer(win, path);
                    return self.snap_columns_right(win);
                }
            }
            Message::SwitchViewMode { win, mode } => {
                if let Some(v) = self.viewers.get_mut(&win) {
                    v.view_mode = mode;
                }
            }
            Message::PinSelectedToShelf(win) => {
                let cols = self.shelf_cols_for_viewer(win);
                if let Some(v) = self.viewers.get_mut(&win) {
                    if v.selected_nodes.len() > 1 {
                        let nodes = v.selected_nodes.clone();
                        for n in &nodes {
                            self.icons.ensure_app_icon_for_path(&n.path);
                        }
                        let (c, r) = v.first_free_shelf_slot(cols);
                        v.pin_group_to_shelf_at(&nodes, c, r);
                        self.config.shelf_items = v.shelf.clone();
                        let _ = self.config.save();
                    } else if let Some(node) = v.selected_node.clone() {
                        self.icons.ensure_app_icon_for_path(&node.path);
                        let (c, r) = v.first_free_shelf_slot(cols);
                        v.pin_to_shelf_at(&node, c, r);
                        self.config.shelf_items = v.shelf.clone();
                        let _ = self.config.save();
                    }
                }
            }
            Message::ShelfDropAt { win, col, row } => {
                if let Some(moving_path) = self.shelf_moving.take() {
                    if let Some(v) = self.viewers.get_mut(&win) {
                        v.move_shelf_item(&moving_path, col, row);
                        self.config.shelf_items = v.shelf.clone();
                        let _ = self.config.save();
                    }
                }
            }
            Message::AdjustShelf { win, delta } => {
                if let Some(v) = self.viewers.get_mut(&win) {
                    v.adjust_shelf_height(delta);
                    self.config.shelf_height = v.shelf_height;
                    let _ = self.config.save();
                }
            }
            Message::StartResizeShelf(win) => {
                if let Some(v) = self.viewers.get(&win) {
                    self.resizing_shelf = Some((win, v.shelf_height, None));
                }
            }
            Message::StartDragFromColumn {
                win,
                col_idx,
                row_idx,
            } => {
                let cmd = self.modifiers.command();
                let shift = self.modifiers.shift();
                if cmd || shift {
                    self.select_in_column_with_modifiers(win, col_idx, row_idx, cmd, shift);
                    self.sync_inspector();
                    return Task::none();
                }

                let already_in_multi = self
                    .viewers
                    .get(&win)
                    .and_then(|v| v.columns.get(col_idx))
                    .map(|c| c.selected_indices.len() > 1 && c.selected_indices.contains(&row_idx))
                    .unwrap_or(false);

                if !already_in_multi {
                    self.select_in_column(win, col_idx, row_idx);
                }

                if let Some(nodes) = self.viewers.get(&win).map(|v| {
                    if !v.selected_nodes.is_empty() {
                        v.selected_nodes.clone()
                    } else {
                        v.selected_node.clone().into_iter().collect()
                    }
                }) {
                    if !nodes.is_empty() {
                        self.dragging = Some(DragPayload::Nodes(nodes));
                        self.drag_origin = None;
                        self.drag_moved = false;
                    }
                }
                return self.snap_columns_right(win);
            }
            Message::StartDragFromPath { win, path } => {
                let is_dir = path.is_dir();
                let kind = shelf_item_kind(&path, is_dir);
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "/".to_string());
                let meta = std::fs::metadata(&path).ok();
                let node = FsNode {
                    name,
                    path: path.clone(),
                    kind,
                    size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                    modified: meta
                        .as_ref()
                        .and_then(|m| m.modified().ok())
                        .map(chrono::DateTime::<chrono::Local>::from),
                    mode: 0o755,
                    is_hidden: false,
                    symlink_target: None,
                };
                self.icons.ensure_app_icon_for_path(&path);
                self.dragging = Some(DragPayload::Nodes(vec![node]));
                self.drag_origin = None;
                self.drag_moved = false;
                let _ = win;
            }
            Message::StartDragFromPathGroup(win) => {
                if let Some(v) = self.viewers.get(&win) {
                    if !v.selected_nodes.is_empty() {
                        self.dragging = Some(DragPayload::Nodes(v.selected_nodes.clone()));
                        self.drag_origin = None;
                        self.drag_moved = false;
                    }
                }
            }
            Message::ClickPathCrumb {
                win,
                path,
                is_selected_file,
            } => {
                if self.drag_moved {
                    return Task::none();
                }
                self.dragging = None;
                self.drag_cursor = None;
                self.drag_origin = None;
                if is_selected_file {
                    return self.update(Message::OpenSelected(win));
                } else {
                    return self.update(Message::NavigateTo { win, path });
                }
            }
            Message::StartDragFromShelf { col, row, item } => {
                self.dragging = Some(DragPayload::ShelfSlot { col, row, item });
                self.drag_origin = None;
                self.drag_moved = false;
            }
            Message::DropOnShelfCell { win, col, row } => {
                if let Some(payload) = self.dragging.take() {
                    if let Some(v) = self.viewers.get_mut(&win) {
                        match payload {
                            DragPayload::Nodes(nodes) => {
                                for n in &nodes {
                                    self.icons.ensure_app_icon_for_path(&n.path);
                                }
                                if nodes.len() > 1 {
                                    v.pin_group_to_shelf_at(&nodes, col, row);
                                    v.status_message =
                                        Some(format!("Pinned {} items to Shelf", nodes.len()));
                                } else if let Some(node) = nodes.first() {
                                    v.pin_to_shelf_at(node, col, row);
                                    v.status_message =
                                        Some(format!("Pinned {} to Shelf", node.name));
                                }
                            }
                            DragPayload::ShelfSlot {
                                col: from_col,
                                row: from_row,
                                ..
                            } => {
                                v.move_shelf_at(from_col, from_row, col, row);
                            }
                        }
                        self.config.shelf_items = v.shelf.clone();
                        let _ = self.config.save();
                    }
                    self.shelf_moving = None;
                    self.drag_cursor = None;
                    self.drag_origin = None;
                    self.drag_moved = false;
                }
            }
            Message::ModifiersChanged(m) => {
                self.modifiers = m;
            }
            Message::CursorLeft => {
                if matches!(self.dragging, Some(DragPayload::ShelfSlot { .. })) {
                    self.drag_moved = true;
                }
            }
            Message::ClearDrag => {
                if let Some(DragPayload::ShelfSlot { col, row, item }) = self.dragging.take() {
                    if self.drag_moved {
                        if let Some(win) = self.focused_viewer {
                            if let Some(v) = self.viewers.get_mut(&win) {
                                v.remove_shelf_at(col, row);
                                v.status_message = Some(format!("Removed {} from Shelf", item.name));
                                self.config.shelf_items = v.shelf.clone();
                                let _ = self.config.save();
                            }
                        }
                    }
                }
                self.drag_cursor = None;
                self.drag_origin = None;
                self.drag_moved = false;
            }
            Message::CursorMoved(win, x, y) => {
                if self.dragging.is_some() {
                    self.drag_cursor = Some((win, x, y));
                    match self.drag_origin {
                        None => self.drag_origin = Some((x, y)),
                        Some((ox, oy)) => {
                            if (x - ox).abs() > 8.0 || (y - oy).abs() > 8.0 {
                                self.drag_moved = true;
                            }
                        }
                    }
                }
                if let Some((target_win, start_h, ref mut start_y)) = self.resizing_shelf {
                    if win == target_win {
                        let base_y = match *start_y {
                            Some(sy) => sy,
                            None => {
                                *start_y = Some(y);
                                y
                            }
                        };
                        if let Some(v) = self.viewers.get_mut(&target_win) {
                            v.shelf_height = (start_h + (y - base_y)).clamp(72.0, 280.0);
                        }
                    }
                }
            }
            Message::MouseReleased => {
                if let Some((target_win, _, _)) = self.resizing_shelf.take() {
                    if let Some(v) = self.viewers.get(&target_win) {
                        self.config.shelf_height = v.shelf_height;
                        let _ = self.config.save();
                    }
                }
                if self.dragging.is_some() {
                    return Task::done(Message::ClearDrag);
                }
            }
            Message::CreateFolder(win) => {
                let target_dir = self.active_directory(win);
                match create_untitled_folder(&target_dir) {
                    Ok(created) => {
                        self.record_job(
                            format!("Create folder {}", created.display()),
                            JobStatus::Completed,
                        );
                        self.load_path_in_viewer(win, target_dir);
                        if let Some(v) = self.viewers.get_mut(&win) {
                            v.status_message = Some(format!("Created {}", created.display()));
                        }
                        return self.snap_columns_right(win);
                    }
                    Err(err) => {
                        self.record_job(
                            format!("Create folder in {}", target_dir.display()),
                            JobStatus::Failed(err.to_string()),
                        );
                        if let Some(v) = self.viewers.get_mut(&win) {
                            v.status_message = Some(err.to_string());
                        }
                    }
                }
            }
            Message::DuplicateSelected(win) => {
                if let Some(node) = self
                    .viewers
                    .get(&win)
                    .and_then(|v| v.selected_node.clone())
                {
                    match duplicate_item(&node.path) {
                        Ok(dup) => {
                            self.record_job(
                                format!("Duplicate {} -> {}", node.name, dup.display()),
                                JobStatus::Completed,
                            );
                            let dir = self.active_directory(win);
                            self.load_path_in_viewer(win, dir);
                            if let Some(v) = self.viewers.get_mut(&win) {
                                v.status_message = Some(format!("Duplicated to {}", dup.display()));
                            }
                            return self.snap_columns_right(win);
                        }
                        Err(err) => {
                            self.record_job(
                                format!("Duplicate {}", node.name),
                                JobStatus::Failed(err.to_string()),
                            );
                            if let Some(v) = self.viewers.get_mut(&win) {
                                v.status_message = Some(err.to_string());
                            }
                        }
                    }
                }
            }
            Message::TrashSelected(win) => {
                let nodes = self
                    .viewers
                    .get(&win)
                    .map(|v| {
                        if !v.selected_nodes.is_empty() {
                            v.selected_nodes.clone()
                        } else {
                            v.selected_node.clone().into_iter().collect()
                        }
                    })
                    .unwrap_or_default();
                if !nodes.is_empty() {
                    let mut moved = 0usize;
                    let mut last_err = None;
                    for node in &nodes {
                        match move_to_trash(&node.path) {
                            Ok(()) => {
                                moved += 1;
                                self.record_job(
                                    format!("Move {} to Trash", node.name),
                                    JobStatus::Completed,
                                );
                            }
                            Err(err) => {
                                self.record_job(
                                    format!("Trash {}", node.name),
                                    JobStatus::Failed(err.to_string()),
                                );
                                last_err = Some(err.to_string());
                            }
                        }
                    }
                    let dir = self.active_directory(win);
                    self.load_path_in_viewer(win, dir);
                    if let Some(v) = self.viewers.get_mut(&win) {
                        v.status_message = Some(
                            last_err.unwrap_or_else(|| format!("Moved {moved} item(s) to Trash")),
                        );
                    }
                    return self.snap_columns_right(win);
                }
            }
            Message::ToggleHidden(win) => {
                if let Some(v) = self.viewers.get_mut(&win) {
                    v.show_hidden = !v.show_hidden;
                    self.config.show_hidden = v.show_hidden;
                    let _ = self.config.save();
                    let dir = v.current_path.clone();
                    self.load_path_in_viewer(win, dir);
                    return self.snap_columns_right(win);
                }
            }
            Message::RefreshViewer(win) => {
                self.sync_volumes_to_shelf();
                if let Some(dir) = self.viewers.get(&win).map(|v| v.current_path.clone()) {
                    self.load_path_in_viewer(win, dir);
                    return self.snap_columns_right(win);
                }
            }
            Message::EmptyTrash => {
                let _ = empty_trash();
                self.record_job("Empty Trash".into(), JobStatus::Completed);
            }
            Message::OpenTrash => {
                let trash = trash_dir_path();
                if let Some(win) = self.focused_viewer {
                    self.load_path_in_viewer(win, trash);
                    return window::gain_focus(win);
                } else {
                    return self.update(Message::OpenNewViewer(Some(trash)));
                }
            }
            Message::LauncherFilterChanged(val) => {
                self.launcher_filter = val;
            }
            Message::LauncherLaunchApp(app) => {
                let _ = launch_app(&app.path);
            }
            Message::OpenInspector(tab) => {
                self.inspector.tab = tab;
                if self.installed_apps.is_empty() {
                    self.installed_apps = discover_installed_apps();
                }
                self.sync_inspector();
                if let Some((&existing, _)) = self
                    .windows
                    .iter()
                    .find(|(_, kind)| **kind == WindowKind::Inspector)
                {
                    return window::gain_focus(existing);
                }
                let (id, task) = window::open(window::Settings {
                    size: Size::new(420.0, 500.0),
                    position: window::Position::Centered,
                    ..Default::default()
                });
                self.windows.insert(id, WindowKind::Inspector);
                return task.discard();
            }
            Message::InspectorTogglePerm(bit) => {
                self.inspector.toggle_mode_bit(bit);
            }
            Message::InspectorApplyPerms => {
                if let Some(path) = self.inspector.target_path.clone() {
                    match set_unix_permissions(&path, self.inspector.edited_mode) {
                        Ok(()) => {
                            self.inspector.status = Some(format!(
                                "Updated permissions to 0o{:03o}",
                                self.inspector.edited_mode & 0o777
                            ));
                            self.record_job(
                                format!("chmod 0o{:03o} {}", self.inspector.edited_mode & 0o777, path.display()),
                                JobStatus::Completed,
                            );
                            if let Some(win) = self.focused_viewer {
                                if let Some(dir) = self.viewers.get(&win).map(|v| v.current_path.clone()) {
                                    self.load_path_in_viewer(win, dir);
                                }
                            }
                        }
                        Err(err) => {
                            self.inspector.status = Some(err.to_string());
                        }
                    }
                }
            }
            Message::InspectorOpenWith { file, app } => {
                if let Err(err) = open_with_app(&file, &app) {
                    self.inspector.status = Some(err.to_string());
                }
            }
            Message::InspectorSetDefault { ext, app } => {
                if !ext.is_empty() {
                    self.config.extension_handlers.defaults.insert(ext.clone(), app);
                    let _ = self.config.save();
                    self.inspector.status = Some(format!("Saved default handler for .{ext}"));
                }
            }
            Message::OpenProcesses => {
                self.processes = list_processes();
                if let Some((&existing, _)) = self
                    .windows
                    .iter()
                    .find(|(_, kind)| **kind == WindowKind::Processes)
                {
                    return window::gain_focus(existing);
                }
                let (id, task) = window::open(window::Settings {
                    size: Size::new(500.0, 480.0),
                    position: window::Position::Centered,
                    ..Default::default()
                });
                self.windows.insert(id, WindowKind::Processes);
                return task.discard();
            }
            Message::SwitchProcessesTab(tab) => {
                self.processes_tab = tab;
                if tab == ProcessesTab::Applications {
                    self.processes = list_processes();
                }
            }
            Message::RefreshProcesses => {
                self.processes = list_processes();
            }
            Message::KillProcess { pid, force } => {
                let _ = kill_process(pid, force);
                self.processes = list_processes();
            }
            Message::OpenFinder => {
                if let Some(win) = self.focused_viewer {
                    self.finder_root = self.active_directory(win);
                }
                if let Some((&existing, _)) = self
                    .windows
                    .iter()
                    .find(|(_, kind)| **kind == WindowKind::Finder)
                {
                    return window::gain_focus(existing);
                }
                let (id, task) = window::open(window::Settings {
                    size: Size::new(560.0, 480.0),
                    position: window::Position::Centered,
                    ..Default::default()
                });
                self.windows.insert(id, WindowKind::Finder);
                return task.discard();
            }
            Message::FinderNameChanged(v) => self.finder_name = v,
            Message::FinderContentChanged(v) => self.finder_content = v,
            Message::FinderFilterChanged(f) => self.finder_filter = f,
            Message::RunFinder => {
                self.finder_hits = search_filesystem(&FinderQuery {
                    root: self.finder_root.clone(),
                    name_contains: self.finder_name.clone(),
                    content_contains: self.finder_content.clone(),
                    filter: self.finder_filter,
                    max_results: 200,
                });
            }
            Message::FinderOpenHit(path) => {
                if path.is_dir() {
                    if let Some(win) = self.focused_viewer {
                        self.load_path_in_viewer(win, path);
                        return Task::batch([
                            window::gain_focus(win),
                            self.snap_columns_right(win),
                        ]);
                    }
                    return self.update(Message::OpenNewViewer(Some(path)));
                } else {
                    let _ = open_path(&path);
                }
            }
            Message::EjectSelectedVolume => {
                if let Some(win) = self.focused_viewer {
                    let candidate = self
                        .viewers
                        .get(&win)
                        .and_then(|v| {
                            v.selected_node
                                .as_ref()
                                .map(|n| n.path.clone())
                                .or_else(|| Some(v.current_path.clone()))
                        });
                    if let Some(path) = candidate {
                        let volumes = list_mounted_volumes();
                        if let Some(vol) = volumes
                            .into_iter()
                            .find(|v| v.removable && path.starts_with(&v.mount_point))
                        {
                            let status = match eject_volume(&vol.mount_point) {
                                Ok(()) => JobStatus::Completed,
                                Err(e) => JobStatus::Failed(e.to_string()),
                            };
                            self.record_job(
                                format!("Eject {}", vol.mount_point.display()),
                                status,
                            );
                            self.sync_volumes_to_shelf();
                        }
                    }
                }
            }
            Message::InitNativeMenu => {
                #[cfg(target_os = "macos")]
                if self.native_menu.is_none() {
                    self.native_menu = Some(NativeMenuBar::init());
                    set_macos_app_icon(APP_ICON_PNG);
                }
            }
            Message::PollNativeMenu => {
                #[cfg(target_os = "macos")]
                if let Some(menu) = &self.native_menu {
                    let actions = menu.poll_actions();
                    for action in actions {
                        let task = self.dispatch_menu_action(action);
                        if !matches!(action, MenuAction::Quit) {
                            let _ = task;
                        } else {
                            return task;
                        }
                    }
                }
            }
            Message::RefreshPlugins => {
                self.plugins = discover_plugins();
                self.record_job(
                    format!("Discovered {} inspector plugin(s)", self.plugins.len()),
                    JobStatus::Completed,
                );
            }
            Message::SyncOsTheme => {
                self.is_dark = detect_os_dark();
                self.sync_volumes_to_shelf();
            }
            Message::KeyPressed(key, modifiers) => {
                if let Some(win) = self.focused_viewer {
                    return self.handle_key(win, key, modifiers);
                }
            }
        }
        Task::none()
    }

    fn dispatch_menu_action(&mut self, action: MenuAction) -> Task<Message> {
        let win = self.focused_viewer;
        match action {
            MenuAction::NewViewer => self.update(Message::OpenNewViewer(None)),
            MenuAction::NewFolder => {
                if let Some(w) = win {
                    self.update(Message::CreateFolder(w))
                } else {
                    Task::none()
                }
            }
            MenuAction::OpenSelected => {
                if let Some(w) = win {
                    self.update(Message::OpenSelected(w))
                } else {
                    Task::none()
                }
            }
            MenuAction::DuplicateSelected => {
                if let Some(w) = win {
                    self.update(Message::DuplicateSelected(w))
                } else {
                    Task::none()
                }
            }
            MenuAction::TrashSelected => {
                if let Some(w) = win {
                    self.update(Message::TrashSelected(w))
                } else {
                    Task::none()
                }
            }
            MenuAction::SwitchView(mode) => {
                if let Some(w) = win {
                    self.update(Message::SwitchViewMode { win: w, mode })
                } else {
                    Task::none()
                }
            }
            MenuAction::ToggleHidden => {
                if let Some(w) = win {
                    self.update(Message::ToggleHidden(w))
                } else {
                    Task::none()
                }
            }
            MenuAction::OpenInspector(tab) => self.update(Message::OpenInspector(tab)),
            MenuAction::OpenFinder => self.update(Message::OpenFinder),
            MenuAction::OpenProcesses => self.update(Message::OpenProcesses),
            MenuAction::OpenAppLauncher => self.update(Message::OpenAppLauncher),
            MenuAction::RefreshPlugins => self.update(Message::RefreshPlugins),
            MenuAction::EjectVolume => self.update(Message::EjectSelectedVolume),
            MenuAction::OpenTrash => self.update(Message::OpenTrash),
            MenuAction::EmptyTrash => self.update(Message::EmptyTrash),
            MenuAction::Quit => iced::exit(),
        }
    }

    fn select_in_column(&mut self, win: window::Id, col_idx: usize, row_idx: usize) {
        self.select_in_column_inner(win, col_idx, row_idx);
        self.sync_inspector();
    }

    fn select_in_column_inner(&mut self, win: window::Id, col_idx: usize, row_idx: usize) {
        self.select_in_column_with_modifiers(win, col_idx, row_idx, false, false);
    }

    fn select_in_column_with_modifiers(
        &mut self,
        win: window::Id,
        col_idx: usize,
        row_idx: usize,
        cmd: bool,
        shift: bool,
    ) {
        let Some(viewer) = self.viewers.get_mut(&win) else {
            return;
        };
        if col_idx >= viewer.columns.len() {
            return;
        }
        let Some(node) = viewer.columns[col_idx].entries.get(row_idx).cloned() else {
            return;
        };

        if cmd {
            let indices = &mut viewer.columns[col_idx].selected_indices;
            if let Some(pos) = indices.iter().position(|&i| i == row_idx) {
                indices.remove(pos);
            } else {
                indices.push(row_idx);
            }
            viewer.columns[col_idx].selected_index = indices.last().copied();
        } else if shift {
            let anchor = viewer.columns[col_idx]
                .selected_index
                .unwrap_or(row_idx);
            let (start, end) = if anchor <= row_idx {
                (anchor, row_idx)
            } else {
                (row_idx, anchor)
            };
            viewer.columns[col_idx].selected_indices = (start..=end).collect();
            viewer.columns[col_idx].selected_index = Some(row_idx);
        } else {
            viewer.columns[col_idx].selected_index = Some(row_idx);
            viewer.columns[col_idx].selected_indices = vec![row_idx];
        }

        viewer.columns.truncate(col_idx + 1);
        viewer.active_column = col_idx;
        let selected_nodes: Vec<FsNode> = viewer.columns[col_idx]
            .selected_nodes()
            .into_iter()
            .cloned()
            .collect();
        viewer.selected_nodes = selected_nodes;
        viewer.selected_node = viewer.selected_nodes.first().cloned();

        if viewer.selected_nodes.len() > 1 {
            viewer.current_path = viewer.columns[col_idx].directory.clone();
            let total: u64 = viewer.selected_nodes.iter().map(|n| n.size).sum();
            viewer.status_message = Some(format!(
                "{} items selected ({})",
                viewer.selected_nodes.len(),
                format_size(total)
            ));
        } else if viewer.selected_nodes.len() == 1 && node.kind.is_container() {
            viewer.current_path = node.path.clone();
            match read_dir_sorted(&node.path, viewer.show_hidden) {
                Ok(entries) => {
                    viewer.status_message =
                        Some(format!("{} items in {}", entries.len(), node.path.display()));
                    self.icons.ensure_app_icons(&entries);
                    viewer.columns.push(MillerColumn {
                        directory: node.path,
                        entries,
                        selected_index: None,
                        selected_indices: Vec::new(),
                    });
                }
                Err(err) => {
                    viewer.status_message = Some(err.to_string());
                }
            }
        } else if let Some(single) = viewer.selected_node.clone() {
            viewer.current_path = viewer.columns[col_idx].directory.clone();
            viewer.status_message = Some(format!(
                "{} — {} ({})",
                single.name,
                format_size(single.size),
                single.kind.label()
            ));
        } else {
            viewer.current_path = viewer.columns[col_idx].directory.clone();
            viewer.status_message = Some("No selection".into());
        }
    }

    fn sync_inspector(&mut self) {
        let selected = self
            .focused_viewer
            .and_then(|id| self.viewers.get(&id))
            .and_then(|v| v.selected_node.clone());

        if let Some(node) = selected {
            self.inspector.target_path = Some(node.path.clone());
            self.inspector.edited_mode = node.mode;
            self.inspector.preview = load_content_preview(&node.path);
            self.inspector.acl_summary = read_acl_summary(&node.path);
            self.inspector.status = None;
        } else {
            self.inspector.target_path = None;
            self.inspector.preview = wsm_core::ContentPreview::None;
            self.inspector.acl_summary.clear();
        }
    }

    fn record_job(&mut self, description: String, status: JobStatus) {
        let id = self.next_job_id;
        self.next_job_id += 1;
        self.background_jobs.push(BackgroundJob {
            id,
            description,
            status,
        });
    }

    fn active_directory(&self, win: window::Id) -> PathBuf {
        self.viewers
            .get(&win)
            .and_then(|v| v.columns.get(v.active_column).map(|c| c.directory.clone()))
            .unwrap_or_else(|| PathBuf::from("/"))
    }

    fn handle_key(&mut self, win: window::Id, key: Key, modifiers: Modifiers) -> Task<Message> {
        let cmd = modifiers.command();
        match key.as_ref() {
            Key::Character("o") if cmd => {
                let _ = self.update(Message::OpenSelected(win));
            }
            Key::Character("n") if cmd => {
                let _ = self.update(Message::CreateFolder(win));
            }
            Key::Character("d") if cmd => {
                let _ = self.update(Message::DuplicateSelected(win));
            }
            Key::Character("1") if cmd => {
                let _ = self.update(Message::OpenInspector(InspectorTab::Attributes));
            }
            Key::Character("2") if cmd => {
                let _ = self.update(Message::OpenInspector(InspectorTab::Contents));
            }
            Key::Character("3") if cmd => {
                let _ = self.update(Message::OpenInspector(InspectorTab::Tools));
            }
            Key::Character("4") if cmd => {
                let _ = self.update(Message::OpenInspector(InspectorTab::AccessControl));
            }
            Key::Character("f") if cmd => {
                let _ = self.update(Message::OpenFinder);
            }
            Key::Character("e") if cmd => {
                let _ = self.update(Message::EjectSelectedVolume);
            }
            Key::Character(".") if cmd && modifiers.shift() => {
                let _ = self.update(Message::ToggleHidden(win));
            }
            Key::Named(Named::Enter) => {
                let _ = self.update(Message::OpenSelected(win));
            }
            Key::Named(Named::ArrowDown) => {
                if let Some(v) = self.viewers.get(&win) {
                    let col_idx = v.active_column;
                    if let Some(col) = v.columns.get(col_idx) {
                        if !col.entries.is_empty() {
                            let next = col
                                .selected_index
                                .map(|i| (i + 1).min(col.entries.len() - 1))
                                .unwrap_or(0);
                            self.select_in_column(win, col_idx, next);
                            return self.snap_columns_right(win);
                        }
                    }
                }
            }
            Key::Named(Named::ArrowUp) => {
                if let Some(v) = self.viewers.get(&win) {
                    let col_idx = v.active_column;
                    if let Some(col) = v.columns.get(col_idx) {
                        if !col.entries.is_empty() {
                            let prev = col
                                .selected_index
                                .map(|i| i.saturating_sub(1))
                                .unwrap_or(0);
                            self.select_in_column(win, col_idx, prev);
                            return self.snap_columns_right(win);
                        }
                    }
                }
            }
            Key::Named(Named::ArrowRight) => {
                if let Some(v) = self.viewers.get(&win) {
                    let next_col = v.active_column + 1;
                    if let Some(col) = v.columns.get(next_col) {
                        if !col.entries.is_empty() {
                            return self.update(Message::SelectInColumn {
                                win,
                                col_idx: next_col,
                                row_idx: 0,
                            });
                        }
                    }
                }
            }
            Key::Named(Named::ArrowLeft) => {
                if let Some(v) = self.viewers.get_mut(&win) {
                    if v.active_column > 0 {
                        let prev_col = v.active_column - 1;
                        let dir = v.columns[prev_col].directory.clone();
                        v.columns.truncate(prev_col + 1);
                        v.columns[prev_col].selected_index = None;
                        v.columns[prev_col].selected_indices.clear();
                        v.active_column = prev_col;
                        v.selected_node = None;
                        v.selected_nodes.clear();
                        v.current_path = dir;
                        return self.snap_columns_right(win);
                    }
                }
            }
            _ => {}
        }
        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            window::close_events().map(Message::WindowClosed),
            window::events().map(|(id, event)| Message::WindowEvent(id, event)),
            event::listen_with(|ev, _status, id| match ev {
                Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    Some(Message::CursorMoved(id, position.x, position.y))
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    Some(Message::MouseReleased)
                }
                Event::Mouse(mouse::Event::CursorLeft) => Some(Message::CursorLeft),
                Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                    Some(Message::ModifiersChanged(m))
                }
                _ => None,
            }),
            keyboard::on_key_press(|key, modifiers| Some(Message::KeyPressed(key, modifiers))),
            iced::time::every(std::time::Duration::from_millis(100)).map(|_| Message::PollNativeMenu),
            iced::time::every(std::time::Duration::from_secs(2)).map(|_| Message::SyncOsTheme),
        ])
    }

    fn view(&self, id: window::Id) -> Element<'_, Message> {
        match self.windows.get(&id) {
            Some(WindowKind::Viewer) => self.view_file_viewer(id),
            Some(WindowKind::AppLauncher) => self.view_app_launcher(),
            Some(WindowKind::Inspector) => self.view_inspector(),
            Some(WindowKind::Processes) => self.view_processes(),
            Some(WindowKind::Finder) => self.view_finder(),
            None => container(Space::with_height(Length::Fill)).into(),
        }
    }

    fn view_file_viewer(&self, win: window::Id) -> Element<'_, Message> {
        let Some(viewer) = self.viewers.get(&win) else {
            return container(Space::with_height(Length::Fill)).into();
        };

        let toolbar = self.view_toolbar(win, viewer);
        let path_bar = self.view_path_bar(win, viewer);
        let shelf = self.view_shelf(win, viewer);
        let divider = self.view_shelf_divider(win);
        let lower = match viewer.view_mode {
            ViewMode::Browser => self.view_miller_columns(win, viewer),
            ViewMode::Icon => self.view_icon_grid(win, viewer),
            ViewMode::Listing => self.view_listing_table(win, viewer),
        };
        let status_bar = self.view_status_bar(viewer);

        let content = column![
            toolbar,
            horizontal_rule(1),
            shelf,
            divider,
            path_bar,
            horizontal_rule(1),
            lower,
            horizontal_rule(1),
            status_bar,
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        let base = container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::window_surface);

        if let (Some(payload), Some((drag_win, x, y))) = (&self.dragging, self.drag_cursor) {
            if drag_win == win {
                let p = self.palette();
                let ghost_ink = iced::Color { a: 0.72, ..p.ink };
                let (icon_el, label) = match payload {
                    DragPayload::Nodes(nodes) if nodes.len() > 1 => (
                        multi_svg_icon(24.0, ghost_ink),
                        format!("{} items", nodes.len()),
                    ),
                    DragPayload::Nodes(nodes) => {
                        if let Some(node) = nodes.first() {
                            (
                                self.icons
                                    .path_icon_opacity(&node.path, node.kind, 24.0, p.ink, 0.72),
                                node.name.clone(),
                            )
                        } else {
                            (multi_svg_icon(24.0, ghost_ink), "Item".into())
                        }
                    }
                    DragPayload::ShelfSlot { item, .. } => {
                        if item.is_group() {
                            (multi_svg_icon(24.0, ghost_ink), item.name.clone())
                        } else if item.is_volume {
                            (
                                toolbar_svg_icon(ToolbarIcon::Disks, 24.0, ghost_ink),
                                item.name.clone(),
                            )
                        } else {
                            let kind = shelf_item_kind(&item.path, item.is_dir);
                            (
                                self.icons
                                    .path_icon_opacity(&item.path, kind, 24.0, p.ink, 0.72),
                                item.name.clone(),
                            )
                        }
                    }
                };

                let ghost_card = container(
                    column![icon_el, text(label).size(11).color(ghost_ink)]
                        .spacing(3)
                        .align_x(Alignment::Center),
                )
                .width(Length::Fixed(94.0))
                .height(Length::Fixed(52.0))
                .padding([4, 4])
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(move |t| {
                    let pt = theme::NextPalette::for_theme(t);
                    iced::widget::container::Style {
                        background: None,
                        text_color: Some(iced::Color { a: 0.72, ..pt.ink }),
                        ..Default::default()
                    }
                });

                let offset_x = (x - 47.0).max(0.0);
                let offset_y = (y - 26.0).max(0.0);
                let overlay = column![
                    Space::with_height(Length::Fixed(offset_y)),
                    row![Space::with_width(Length::Fixed(offset_x)), ghost_card],
                ]
                .width(Length::Fill)
                .height(Length::Fill);

                return stack![base, overlay].into();
            }
        }

        base.into()
    }

    fn view_toolbar<'a>(&self, win: window::Id, viewer: &'a ViewerState) -> Element<'a, Message> {
        let p = self.palette();
        let tb_btn = |icon: ToolbarIcon,
                      label: &'static str,
                      desc: &'static str,
                      active: bool,
                      msg: Message| {
            let tint = if active { p.selection_fg } else { p.ink };
            let btn = button(
                column![
                    toolbar_svg_icon(icon, 15.0, tint),
                    text(label).size(10),
                ]
                .spacing(2)
                .align_x(Alignment::Center),
            )
            .padding([4, 8])
            .style(if active {
                theme::active_tab_button
            } else {
                theme::next_button
            })
            .on_press(msg);

            tooltip(
                btn,
                container(text(desc).size(11))
                    .padding([4, 8])
                    .style(theme::chiseled_bar),
                tooltip::Position::Bottom,
            )
        };

        let bar = row![
            tb_btn(
                ToolbarIcon::ViewBrowser,
                "Browser",
                "Miller Columns View",
                viewer.view_mode == ViewMode::Browser,
                Message::SwitchViewMode {
                    win,
                    mode: ViewMode::Browser,
                },
            ),
            tb_btn(
                ToolbarIcon::ViewIcons,
                "Icons",
                "2D Icon Grid View",
                viewer.view_mode == ViewMode::Icon,
                Message::SwitchViewMode {
                    win,
                    mode: ViewMode::Icon,
                },
            ),
            tb_btn(
                ToolbarIcon::ViewListing,
                "Listing",
                "Detailed Table Listing View",
                viewer.view_mode == ViewMode::Listing,
                Message::SwitchViewMode {
                    win,
                    mode: ViewMode::Listing,
                },
            ),
            container(vertical_rule(1)).height(Length::Fixed(30.0)),
            tb_btn(
                ToolbarIcon::NewViewer,
                "Viewer",
                "Open New File Viewer Window (Cmd+T)",
                false,
                Message::OpenNewViewer(None),
            ),
            tb_btn(
                ToolbarIcon::NewFolder,
                "Folder",
                "Create New Untitled Folder (Cmd+N)",
                false,
                Message::CreateFolder(win),
            ),
            tb_btn(
                ToolbarIcon::PinShelf,
                "Shelf",
                "Pin Selected Item(s) to Shelf",
                false,
                Message::PinSelectedToShelf(win),
            ),
            tb_btn(
                ToolbarIcon::Duplicate,
                "Copy",
                "Duplicate Selected Item (Cmd+D)",
                false,
                Message::DuplicateSelected(win),
            ),
            tb_btn(
                ToolbarIcon::Trash,
                "Trash",
                "Move Selected Item(s) to Trash",
                false,
                Message::TrashSelected(win),
            ),
            container(vertical_rule(1)).height(Length::Fixed(30.0)),
            tb_btn(
                ToolbarIcon::Inspector,
                "Inspect",
                "Open Inspector Panel (Cmd+1..4)",
                false,
                Message::OpenInspector(self.inspector.tab),
            ),
            tb_btn(
                ToolbarIcon::Processes,
                "Procs",
                "Open Processes & Background Jobs",
                false,
                Message::OpenProcesses,
            ),
            tb_btn(
                ToolbarIcon::Finder,
                "Finder",
                "Search Files & Content (Cmd+F)",
                false,
                Message::OpenFinder,
            ),
            Space::with_width(Length::Fill),
            tb_btn(
                ToolbarIcon::Hidden,
                if viewer.show_hidden { "Hidden" } else { "Hidden" },
                if viewer.show_hidden {
                    "Hide Dotfiles (Cmd+Shift+.)"
                } else {
                    "Show Dotfiles (Cmd+Shift+.)"
                },
                viewer.show_hidden,
                Message::ToggleHidden(win),
            ),
            tb_btn(
                ToolbarIcon::Refresh,
                "Refresh",
                "Reload Current Directory",
                false,
                Message::RefreshViewer(win),
            ),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        container(bar)
            .padding([5, 10])
            .width(Length::Fill)
            .style(theme::chiseled_bar)
            .into()
    }

    fn view_path_bar<'a>(&self, win: window::Id, viewer: &'a ViewerState) -> Element<'a, Message> {
        let p = self.palette();
        let crumbs = viewer.path_crumbs();
        let trailing_multi = viewer.selected_nodes.len() > 1;
        let trailing_file = if !trailing_multi {
            viewer
                .selected_node
                .as_ref()
                .filter(|n| !n.kind.is_container())
        } else {
            None
        };
        let mut trail = row![].spacing(6).align_y(Alignment::Center);

        for (idx, crumb) in crumbs.into_iter().enumerate() {
            if idx > 0 {
                trail = trail.push(text("›").size(14).color(p.ink_muted));
            }
            let icon = if crumb.label == "/" {
                toolbar_svg_icon(ToolbarIcon::Disks, 24.0, p.ink)
            } else {
                kind_svg_icon(NodeKind::Directory, 24.0, p.ink)
            };
            let display_name = if crumb.label == "/" {
                "Root".to_string()
            } else {
                crumb.label
            };
            let desc = format!("Open {}", crumb.path.display());

            let crumb_tile = container(
                column![icon, text(display_name).size(11)]
                    .spacing(3)
                    .align_x(Alignment::Center),
            )
            .width(Length::Fixed(82.0))
            .height(Length::Fixed(50.0))
            .padding([4, 4])
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(move |t| {
                let pt = theme::NextPalette::for_theme(t);
                iced::widget::container::Style {
                    background: None,
                    text_color: Some(pt.ink),
                    ..Default::default()
                }
            });

            let clickable = mouse_area(crumb_tile)
                .on_press(Message::StartDragFromPath {
                    win,
                    path: crumb.path.clone(),
                })
                .on_release(Message::ClickPathCrumb {
                    win,
                    path: crumb.path,
                    is_selected_file: false,
                });

            trail = trail.push(tooltip(
                clickable,
                container(text(desc).size(11))
                    .padding([4, 8])
                    .style(theme::chiseled_bar),
                tooltip::Position::Bottom,
            ));
        }

        if trailing_multi {
            trail = trail.push(text("›").size(14).color(p.ink_muted));
            let count = viewer.selected_nodes.len();
            let tip = viewer
                .selected_nodes
                .iter()
                .map(|n| n.path.display().to_string())
                .collect::<Vec<_>>()
                .join("\n");
            let tile = container(
                column![
                    multi_svg_icon(24.0, p.ink),
                    text(format!("{count} items")).size(11),
                ]
                .spacing(3)
                .align_x(Alignment::Center),
            )
            .width(Length::Fixed(82.0))
            .height(Length::Fixed(50.0))
            .padding([4, 4])
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(move |t| {
                let pt = theme::NextPalette::for_theme(t);
                iced::widget::container::Style {
                    background: None,
                    text_color: Some(pt.ink),
                    ..Default::default()
                }
            });
            let draggable_group =
                mouse_area(tile).on_press(Message::StartDragFromPathGroup(win));
            trail = trail.push(tooltip(
                draggable_group,
                container(text(tip).size(11))
                    .padding([4, 8])
                    .style(theme::chiseled_bar),
                tooltip::Position::Bottom,
            ));
        } else if let Some(node) = trailing_file {
            trail = trail.push(text("›").size(14).color(p.ink_muted));
            let tile = container(
                column![
                    self.icons.node_icon(node, 24.0, p.ink),
                    text(node.name.clone()).size(11),
                ]
                .spacing(3)
                .align_x(Alignment::Center),
            )
            .width(Length::Fixed(82.0))
            .height(Length::Fixed(50.0))
            .padding([4, 4])
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(move |t| {
                let pt = theme::NextPalette::for_theme(t);
                iced::widget::container::Style {
                    background: None,
                    text_color: Some(pt.ink),
                    ..Default::default()
                }
            });
            let clickable = mouse_area(tile)
                .on_press(Message::StartDragFromPath {
                    win,
                    path: node.path.clone(),
                })
                .on_release(Message::ClickPathCrumb {
                    win,
                    path: node.path.clone(),
                    is_selected_file: true,
                });
            trail = trail.push(tooltip(
                clickable,
                container(text(format!("Open {}", node.path.display())).size(11))
                    .padding([4, 8])
                    .style(theme::chiseled_bar),
                tooltip::Position::Bottom,
            ));
        }

        container(scrollable::Scrollable::with_direction(
            trail,
            scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(4).scroller_width(4),
            ),
        ))
        .padding([6, 10])
        .width(Length::Fill)
        .style(theme::recessed_well)
        .into()
    }

    fn view_shelf<'a>(&self, win: window::Id, viewer: &'a ViewerState) -> Element<'a, Message> {
        let p = self.palette();

        let visible_cols = self.shelf_cols_for_viewer(win);
        let max_col = viewer
            .shelf
            .iter()
            .map(|i| i.col)
            .max()
            .unwrap_or(0)
            .max(visible_cols.saturating_sub(1));
        let visible_rows = ((viewer.shelf_height - 12.0) / 56.0).floor().max(1.0) as usize;
        let max_row = viewer
            .shelf
            .iter()
            .map(|i| i.row)
            .max()
            .unwrap_or(0)
            .max(visible_rows.saturating_sub(1));

        let mut grid = column![].spacing(4);
        for r in 0..=max_row {
            let mut row_cells = row![].spacing(6).align_y(Alignment::Center);
            for c in 0..=max_col {
                if let Some(item) = viewer.shelf.iter().find(|i| i.col == c && i.row == r) {
                    let is_moving = self.shelf_moving.as_ref() == Some(&item.path);
                    let is_being_dragged = matches!(
                        &self.dragging,
                        Some(DragPayload::ShelfSlot { col, row, .. }) if *col == c && *row == r
                    );
                    let opacity = if is_being_dragged { 0.35 } else { 1.0 };
                    let base_tint = if is_moving { p.selection_fg } else { p.ink };
                    let icon_tint = iced::Color {
                        a: base_tint.a * opacity,
                        ..base_tint
                    };
                    let icon_el = if item.is_group() {
                        multi_svg_icon(24.0, icon_tint)
                    } else if item.is_volume {
                        toolbar_svg_icon(ToolbarIcon::Disks, 24.0, icon_tint)
                    } else {
                        let kind = shelf_item_kind(&item.path, item.is_dir);
                        self.icons
                            .path_icon_opacity(&item.path, kind, 24.0, base_tint, opacity)
                    };
                    let main_tile = container(
                        column![
                            icon_el,
                            text(item.name.clone()).size(11).color(icon_tint),
                        ]
                        .spacing(3)
                        .align_x(Alignment::Center),
                    )
                    .width(Length::Fixed(94.0))
                    .height(Length::Fixed(52.0))
                    .padding([4, 4])
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(move |t| {
                        let pt = theme::NextPalette::for_theme(t);
                        if is_moving {
                            iced::widget::container::Style {
                                background: Some(pt.selection_bg.into()),
                                text_color: Some(pt.selection_fg),
                                ..Default::default()
                            }
                        } else {
                            iced::widget::container::Style {
                                background: None,
                                text_color: Some(pt.ink),
                                ..Default::default()
                            }
                        }
                    });

                    let draggable_tile = mouse_area(main_tile)
                        .on_press(Message::StartDragFromShelf {
                            col: c,
                            row: r,
                            item: item.clone(),
                        })
                        .on_release(Message::RevealShelfItem {
                            win,
                            col: c,
                            row: r,
                        });

                    let tip_text = if item.is_group() {
                        item.paths
                            .iter()
                            .map(|p| p.display().to_string())
                            .collect::<Vec<_>>()
                            .join("\n")
                    } else {
                        item.path.display().to_string()
                    };

                    let tile_with_tip = tooltip(
                        draggable_tile,
                        container(text(tip_text).size(11))
                            .padding([4, 8])
                            .style(theme::chiseled_bar),
                        tooltip::Position::Bottom,
                    );

                    row_cells = row_cells.push(tile_with_tip);
                } else {
                    let is_target = self.shelf_moving.is_some() || self.dragging.is_some();
                    let slot_label = if is_target { "+" } else { "" };
                    let empty_slot = container(text(slot_label).size(12).color(p.ink_muted))
                        .width(Length::Fixed(94.0))
                        .height(Length::Fixed(52.0))
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center);

                    row_cells = row_cells.push(
                        mouse_area(empty_slot)
                            .on_press(Message::ShelfDropAt {
                                win,
                                col: c,
                                row: r,
                            })
                            .on_release(Message::DropOnShelfCell {
                                win,
                                col: c,
                                row: r,
                            }),
                    );
                }
            }
            grid = grid.push(row_cells);
        }

        let grid_scroll = scrollable::Scrollable::with_direction(
            grid,
            scrollable::Direction::Both {
                vertical: scrollable::Scrollbar::new().width(5).scroller_width(5),
                horizontal: scrollable::Scrollbar::new().width(5).scroller_width(5),
            },
        )
        .width(Length::Fill)
        .height(Length::Fill);

        container(grid_scroll)
            .padding([6, 10])
            .height(Length::Fixed(viewer.shelf_height))
            .width(Length::Fill)
            .style(theme::recessed_well)
            .into()
    }

    fn view_shelf_divider(&self, win: window::Id) -> Element<'_, Message> {
        let hint = if let Some(payload) = &self.dragging {
            match payload {
                DragPayload::Nodes(nodes) if nodes.len() > 1 => {
                    format!("Dragging {} items — drop on any Shelf cell", nodes.len())
                }
                DragPayload::Nodes(nodes) => {
                    let name = nodes.first().map(|n| n.name.as_str()).unwrap_or("item");
                    format!("Dragging '{name}' — drop on any Shelf cell")
                }
                DragPayload::ShelfSlot { .. } => {
                    "Dragging Shelf icon — drop on a grid cell, or drag outside to remove".into()
                }
            }
        } else if self.shelf_moving.is_some() {
            "SHELF — Click any grid cell to place icon".into()
        } else {
            "SHELF (drag to resize)".into()
        };
        let controls = row![
            text(hint).size(10).color(self.palette().ink_muted),
            Space::with_width(Length::Fill),
            button(text("−").size(11))
                .padding([1, 6])
                .style(theme::next_button)
                .on_press(Message::AdjustShelf { win, delta: -24.0 }),
            button(text("+").size(11))
                .padding([1, 6])
                .style(theme::next_button)
                .on_press(Message::AdjustShelf { win, delta: 24.0 }),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        let bar = container(controls)
            .padding([2, 10])
            .width(Length::Fill)
            .style(theme::chiseled_bar);

        mouse_area(bar)
            .on_press(Message::StartResizeShelf(win))
            .interaction(mouse::Interaction::ResizingVertically)
            .into()
    }

    fn view_miller_columns<'a>(
        &self,
        win: window::Id,
        viewer: &'a ViewerState,
    ) -> Element<'a, Message> {
        let mut cols = row![].spacing(4).height(Length::Fill);

        let p = self.palette();
        for (col_idx, col) in viewer.columns.iter().enumerate() {
            let mut list = column![].spacing(1).width(Length::Fill);
            for (row_idx, node) in col.entries.iter().enumerate() {
                let selected = col.selected_indices.contains(&row_idx);
                let tint = if selected { p.selection_fg } else { p.ink };
                let marker = if node.kind.is_container() { "›" } else { "" };
                let label_row = row![
                    self.icons.node_icon(node, 16.0, tint),
                    text(node.name.clone()).size(13),
                    Space::with_width(Length::Fill),
                    text(marker).size(13),
                ]
                .spacing(6)
                .align_y(Alignment::Center);

                let row_box = container(label_row)
                    .width(Length::Fill)
                    .padding([4, 8])
                    .style(move |t| {
                        let pt = theme::NextPalette::for_theme(t);
                        if selected {
                            iced::widget::container::Style {
                                background: Some(pt.selection_bg.into()),
                                text_color: Some(pt.selection_fg),
                                ..Default::default()
                            }
                        } else {
                            iced::widget::container::Style {
                                background: None,
                                text_color: Some(pt.ink),
                                ..Default::default()
                            }
                        }
                    });

                list = list.push(mouse_area(row_box).on_press(
                    Message::StartDragFromColumn {
                        win,
                        col_idx,
                        row_idx,
                    },
                ));
            }

            let col_box = container(scrollable(list).height(Length::Fill))
                .width(Length::Fixed(225.0))
                .height(Length::Fill)
                .style(theme::column_panel);

            cols = cols.push(col_box);
        }

        if viewer.selected_nodes.len() > 1 {
            cols = cols.push(self.view_multi_selection_preview(win, &viewer.selected_nodes));
        } else if let Some(node) = &viewer.selected_node {
            if !node.kind.is_container() {
                cols = cols.push(self.view_terminal_preview(win, node));
            }
        }

        let mut scroller = scrollable::Scrollable::with_direction(
            cols,
            scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(8).scroller_width(8),
            ),
        );
        if let Some(scroll_id) = self.viewer_scroll_ids.get(&win).cloned() {
            scroller = scroller.id(scroll_id);
        }

        container(scroller)
            .padding(8)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::window_surface)
            .into()
    }

    fn view_multi_selection_preview<'a>(
        &self,
        win: window::Id,
        nodes: &'a [FsNode],
    ) -> Element<'a, Message> {
        let p = self.palette();
        let total: u64 = nodes.iter().map(|n| n.size).sum();
        let info = column![
            multi_svg_icon(36.0, p.ink),
            text(format!("{} items selected", nodes.len())).size(16),
            horizontal_rule(1),
            text(format!("Total Size: {}", format_size(total))).size(12),
            Space::with_height(8),
            row![
                button(text("Pin Group to Shelf").size(12))
                    .padding([5, 10])
                    .style(theme::next_button)
                    .on_press(Message::PinSelectedToShelf(win)),
                button(text("Trash All").size(12))
                    .padding([5, 10])
                    .style(theme::next_button)
                    .on_press(Message::TrashSelected(win)),
            ]
            .spacing(6),
        ]
        .spacing(6);

        container(info)
            .padding(14)
            .width(Length::Fixed(270.0))
            .height(Length::Fill)
            .style(theme::column_panel)
            .into()
    }

    fn view_terminal_preview<'a>(&self, win: window::Id, node: &'a FsNode) -> Element<'a, Message> {
        let modified = node
            .modified
            .map(|dt| dt.format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_else(|| "Unknown".to_string());

        let tint = self.palette().ink;
        let mut info = column![
            self.icons.node_icon(node, 36.0, tint),
            text(node.name.clone()).size(16),
            horizontal_rule(1),
            text(format!("Kind: {}", node.kind.label())).size(12),
            text(format!("Size: {}", format_size(node.size))).size(12),
            text(format!("Mode: {}", format_permissions(node.mode))).size(12),
            text(format!("Modified: {modified}")).size(12),
        ]
        .spacing(6);

        if let Some(target) = &node.symlink_target {
            info = info.push(text(format!("Target: {}", target.display())).size(12));
        }

        let mut actions = row![button(text("Open").size(13))
            .padding([5, 12])
            .style(theme::next_button)
            .on_press(Message::OpenSelected(win))]
        .spacing(6);

        if matches!(node.kind, NodeKind::BundleApp | NodeKind::BundleRtfd) {
            actions = actions.push(
                button(text("Open as Folder").size(13))
                    .padding([5, 12])
                    .style(theme::next_button)
                    .on_press(Message::OpenAsFolder {
                        win,
                        path: node.path.clone(),
                    }),
            );
        }

        info = info.push(Space::with_height(8)).push(actions);

        container(info)
            .padding(14)
            .width(Length::Fixed(270.0))
            .height(Length::Fill)
            .style(theme::column_panel)
            .into()
    }

    fn view_icon_grid<'a>(&self, win: window::Id, viewer: &'a ViewerState) -> Element<'a, Message> {
        let Some(col) = viewer.columns.last() else {
            return container(Space::with_height(Length::Fill)).into();
        };
        let col_idx = viewer.columns.len().saturating_sub(1);
        let mut grid = column![].spacing(8);
        let mut current_row = row![].spacing(8);
        let p = self.palette();
        for (row_idx, node) in col.entries.iter().enumerate() {
            let selected = col.selected_index == Some(row_idx);
            let tint = if selected { p.selection_fg } else { p.ink };
            let tile = button(
                column![
                    self.icons.node_icon(node, 26.0, tint),
                    text(node.name.clone()).size(12),
                ]
                .spacing(4)
                .align_x(Alignment::Center),
            )
            .width(Length::Fixed(130.0))
            .height(Length::Fixed(72.0))
            .padding(8)
            .style(if selected {
                theme::active_tab_button
            } else {
                theme::next_button
            })
            .on_press(Message::SelectInColumn {
                win,
                col_idx,
                row_idx,
            });

            current_row = current_row.push(tile);
            if (row_idx + 1) % 6 == 0 {
                grid = grid.push(current_row);
                current_row = row![].spacing(8);
            }
        }
        grid = grid.push(current_row);

        container(scrollable(grid).height(Length::Fill))
            .padding(12)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::recessed_well)
            .into()
    }

    fn view_listing_table<'a>(
        &self,
        win: window::Id,
        viewer: &'a ViewerState,
    ) -> Element<'a, Message> {
        let Some(col) = viewer.columns.last() else {
            return container(Space::with_height(Length::Fill)).into();
        };
        let col_idx = viewer.columns.len().saturating_sub(1);
        let header = row![
            text("Name").size(12).width(Length::FillPortion(4)),
            vertical_rule(1),
            text("Kind").size(12).width(Length::FillPortion(2)),
            vertical_rule(1),
            text("Size").size(12).width(Length::FillPortion(1)),
            vertical_rule(1),
            text("Mode").size(12).width(Length::FillPortion(2)),
        ]
        .spacing(8)
        .padding([4, 8])
        .height(Length::Fixed(24.0));

        let mut rows = column![header, horizontal_rule(1)].spacing(2);
        for (row_idx, node) in col.entries.iter().enumerate() {
            let selected = col.selected_index == Some(row_idx);
            let line = row![
                text(node.name.clone())
                    .size(13)
                    .width(Length::FillPortion(4)),
                text(node.kind.label())
                    .size(12)
                    .width(Length::FillPortion(2)),
                text(format_size(node.size))
                    .size(12)
                    .width(Length::FillPortion(1)),
                text(format_permissions(node.mode))
                    .size(12)
                    .width(Length::FillPortion(2)),
            ]
            .spacing(8);
            rows = rows.push(
                button(line)
                    .width(Length::Fill)
                    .padding([4, 8])
                    .style(theme::list_row_button(selected))
                    .on_press(Message::SelectInColumn {
                        win,
                        col_idx,
                        row_idx,
                    }),
            );
        }

        container(scrollable(rows).height(Length::Fill))
            .padding(8)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::column_panel)
            .into()
    }

    fn view_status_bar<'a>(&self, viewer: &'a ViewerState) -> Element<'a, Message> {
        let msg = viewer.status_message.as_deref().unwrap_or("Ready");
        container(text(msg).size(12).color(self.palette().ink))
            .padding([4, 10])
            .width(Length::Fill)
            .style(theme::chiseled_bar)
            .into()
    }

    fn view_app_launcher(&self) -> Element<'_, Message> {
        let query = self.launcher_filter.to_lowercase();
        let search = text_input("Filter applications...", &self.launcher_filter)
            .on_input(Message::LauncherFilterChanged)
            .padding(6);

        let mut list = column![].spacing(4);
        for app in &self.installed_apps {
            if !query.is_empty() && !app.name.to_lowercase().contains(&query) {
                continue;
            }
            let item = row![
                text(app.name.clone()).size(13).width(Length::Fill),
                button(text("Launch").size(11))
                    .padding([3, 8])
                    .style(theme::next_button)
                    .on_press(Message::LauncherLaunchApp(app.clone())),
            ]
            .spacing(6)
            .align_y(Alignment::Center);

            list = list.push(
                container(item)
                    .padding([4, 8])
                    .width(Length::Fill)
                    .style(theme::column_panel),
            );
        }

        let body = column![
            text("Installed Applications").size(15),
            search,
            scrollable(list).height(Length::Fill),
        ]
        .spacing(8)
        .padding(10);

        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::window_surface)
            .into()
    }
}

fn shelf_item_kind(path: &std::path::Path, is_dir: bool) -> NodeKind {
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        if ext.eq_ignore_ascii_case("app") {
            return NodeKind::BundleApp;
        }
        if ext.eq_ignore_ascii_case("rtfd") {
            return NodeKind::BundleRtfd;
        }
    }
    if is_dir {
        NodeKind::Directory
    } else {
        NodeKind::File
    }
}

fn detect_os_dark() -> bool {
    matches!(dark_light::detect(), dark_light::Mode::Dark)
}

fn trash_dir_path() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        directories::UserDirs::new()
            .map(|u| u.home_dir().join(".Trash"))
            .unwrap_or_else(|| PathBuf::from("/"))
    }
    #[cfg(target_os = "linux")]
    {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                directories::UserDirs::new()
                    .map(|u| u.home_dir().join(".local/share"))
                    .unwrap_or_else(|| PathBuf::from("/"))
            })
            .join("Trash/files")
    }
}
