use wsm_core::{InspectorTab, ViewMode};

/// Actions triggered from the native OS menu bar (or in-window menu bar on Linux).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    NewViewer,
    NewFolder,
    OpenSelected,
    DuplicateSelected,
    TrashSelected,
    SwitchView(ViewMode),
    ToggleHidden,
    OpenInspector(InspectorTab),
    OpenFinder,
    OpenProcesses,
    OpenAppLauncher,
    RefreshPlugins,
    EjectVolume,
    OpenTrash,
    EmptyTrash,
    Quit,
}

#[cfg(target_os = "macos")]
mod macos {
    use super::MenuAction;
    use muda::accelerator::{Accelerator, Code, Modifiers};
    use muda::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};
    use std::collections::HashMap;
    use wsm_core::{InspectorTab, ViewMode};

    pub struct NativeMenuBar {
        _menu: Menu,
        actions: HashMap<MenuId, MenuAction>,
    }

    impl NativeMenuBar {
        pub fn init() -> Self {
            let menu = Menu::new();
            let mut actions = HashMap::new();

            let mut add = |submenu: &Submenu,
                           label: &str,
                           accel: Option<Accelerator>,
                           action: MenuAction| {
                let item = MenuItem::new(label, true, accel);
                actions.insert(item.id().clone(), action);
                let _ = submenu.append(&item);
            };

            // Application menu ("Workspace")
            let app_menu = Submenu::new("Workspace", true);
            let _ = app_menu.append(&PredefinedMenuItem::about(
                Some("About Workspace Manager"),
                None,
            ));
            let _ = app_menu.append(&PredefinedMenuItem::separator());
            add(
                &app_menu,
                "Applications...",
                None,
                MenuAction::OpenAppLauncher,
            );
            add(&app_menu, "Processes...", None, MenuAction::OpenProcesses);
            let _ = app_menu.append(&PredefinedMenuItem::separator());
            let _ = app_menu.append(&PredefinedMenuItem::hide(Some("Hide Workspace")));
            let _ = app_menu.append(&PredefinedMenuItem::hide_others(Some("Hide Others")));
            let _ = app_menu.append(&PredefinedMenuItem::show_all(Some("Show All")));
            let _ = app_menu.append(&PredefinedMenuItem::separator());
            add(
                &app_menu,
                "Quit Workspace",
                Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyQ)),
                MenuAction::Quit,
            );

            // File menu
            let file_menu = Submenu::new("File", true);
            add(
                &file_menu,
                "New Viewer",
                Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyT)),
                MenuAction::NewViewer,
            );
            add(
                &file_menu,
                "New Folder",
                Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyN)),
                MenuAction::NewFolder,
            );
            add(
                &file_menu,
                "Open",
                Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyO)),
                MenuAction::OpenSelected,
            );
            add(
                &file_menu,
                "Duplicate",
                Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyD)),
                MenuAction::DuplicateSelected,
            );
            let _ = file_menu.append(&PredefinedMenuItem::separator());
            add(&file_menu, "Move to Trash", None, MenuAction::TrashSelected);
            let _ = file_menu.append(&PredefinedMenuItem::close_window(Some("Close Window")));

            // View menu
            let view_menu = Submenu::new("View", true);
            add(
                &view_menu,
                "as Browser (Miller Columns)",
                None,
                MenuAction::SwitchView(ViewMode::Browser),
            );
            add(
                &view_menu,
                "as Icons",
                None,
                MenuAction::SwitchView(ViewMode::Icon),
            );
            add(
                &view_menu,
                "as Listing",
                None,
                MenuAction::SwitchView(ViewMode::Listing),
            );
            let _ = view_menu.append(&PredefinedMenuItem::separator());
            add(
                &view_menu,
                "Toggle Hidden Files",
                Some(Accelerator::new(
                    Some(Modifiers::SUPER | Modifiers::SHIFT),
                    Code::Period,
                )),
                MenuAction::ToggleHidden,
            );

            // Tools menu
            let tools_menu = Submenu::new("Tools", true);
            add(
                &tools_menu,
                "Inspector — Attributes",
                Some(Accelerator::new(Some(Modifiers::SUPER), Code::Digit1)),
                MenuAction::OpenInspector(InspectorTab::Attributes),
            );
            add(
                &tools_menu,
                "Inspector — Contents",
                Some(Accelerator::new(Some(Modifiers::SUPER), Code::Digit2)),
                MenuAction::OpenInspector(InspectorTab::Contents),
            );
            add(
                &tools_menu,
                "Inspector — Tools",
                Some(Accelerator::new(Some(Modifiers::SUPER), Code::Digit3)),
                MenuAction::OpenInspector(InspectorTab::Tools),
            );
            add(
                &tools_menu,
                "Inspector — Access",
                Some(Accelerator::new(Some(Modifiers::SUPER), Code::Digit4)),
                MenuAction::OpenInspector(InspectorTab::AccessControl),
            );
            let _ = tools_menu.append(&PredefinedMenuItem::separator());
            add(
                &tools_menu,
                "Finder...",
                Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyF)),
                MenuAction::OpenFinder,
            );
            add(&tools_menu, "Processes...", None, MenuAction::OpenProcesses);
            add(
                &tools_menu,
                "Refresh Inspector Plugins",
                None,
                MenuAction::RefreshPlugins,
            );

            // Disk menu
            let disk_menu = Submenu::new("Disk", true);
            add(
                &disk_menu,
                "Eject Selected Volume",
                Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyE)),
                MenuAction::EjectVolume,
            );
            let _ = disk_menu.append(&PredefinedMenuItem::separator());
            add(&disk_menu, "Open Recycler", None, MenuAction::OpenTrash);
            add(&disk_menu, "Empty Recycler", None, MenuAction::EmptyTrash);

            let _ = menu.append_items(&[
                &app_menu,
                &file_menu,
                &view_menu,
                &tools_menu,
                &disk_menu,
            ]);
            menu.init_for_nsapp();

            Self {
                _menu: menu,
                actions,
            }
        }

        pub fn poll_actions(&self) -> Vec<MenuAction> {
            let mut out = Vec::new();
            while let Ok(event) = MenuEvent::receiver().try_recv() {
                if let Some(&action) = self.actions.get(&event.id) {
                    out.push(action);
                }
            }
            out
        }
    }

    pub fn set_macos_app_icon(png_bytes: &[u8]) {
        use objc2::ClassType;
        use objc2_app_kit::{NSApplication, NSImage};
        use objc2_foundation::{MainThreadMarker, NSData};

        if let Some(mtm) = MainThreadMarker::new() {
            let data = NSData::with_bytes(png_bytes);
            if let Some(ns_image) = NSImage::initWithData(NSImage::alloc(), &data) {
                let app = NSApplication::sharedApplication(mtm);
                unsafe {
                    app.setApplicationIconImage(Some(&ns_image));
                }
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub use macos::{set_macos_app_icon, NativeMenuBar};
