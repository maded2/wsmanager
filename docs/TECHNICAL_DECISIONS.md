# wsmanager — Technical Decisions & Architecture Specification

**Status:** Implemented (v0.1.0)  
**Target Platforms:** macOS (`aarch64-apple-darwin`) and Linux (`aarch64-unknown-linux-gnu`, `x86_64-unknown-linux-gnu` / X11 & Wayland)  
**Toolchain:** Pure Rust (`rustc 1.92.0`), Cargo workspace (`wsm-core`, `wsm-platform`, `wsm-plugin`, `wsm-ui`)

This document records the concrete architectural, UI/UX, platform, and build decisions made during the implementation of `wsmanager`.

---

## 1. Core Stack & Crate Layout

- **GUI Framework (`iced` 0.13 in `daemon` mode):** Chosen over `egui` for Elm/TEA state isolation across multiple independent windows (`File Viewer`, `Inspector`, `Processes`, `Finder`, `Applications`) and native Tokio async integration. Enabled features: `tokio`, `advanced`, `image`, `svg`.
- **Workspace Crates:**
  - `crates/wsm-core`: Pure domain state (`ViewerState`, `MillerColumn`, `ShelfItem`, `FsNode`, `InspectorState`, `WorkspaceConfig` TOML persistence via `directories`).
  - `crates/wsm-platform`: OS abstractions for directory sorting, `.app`/`.rtfd` bundle classification, `open`/`xdg-open`, Trash (`~/.Trash` vs. XDG Trash), `chmod`, content previews, `sysinfo` process supervision, Finder search, and `diskutil`/`umount` volume management.
  - `crates/wsm-plugin`: Sandboxed out-of-process JSON-RPC replacement for NeXTSTEP's `WMInspector` (`manifest.toml`, `revert`, `ok`).
  - `crates/wsm-ui`: `iced::daemon` application (`wsmanager`), adaptive theme, SVG/PNG icon cache, native menu integration, and multi-window views.

---

## 2. Visual System & Adaptive OS Theme

- **Live Light/Dark Appearance (`dark-light` 1.x):** Instead of a fixed light grayscale palette, `wsmanager` detects the active OS appearance on startup, window focus, and every 2 seconds (`SyncOsTheme`), switching `iced::Theme` and `NextPalette` dynamically:
  - **Light Palette:** `#B0B0B0` surface, `#CCCCCC` chiseled bars, `#F2F2F2` recessed wells, `#FFFFFF` column panels, `#141414` ink.
  - **Dark Palette:** `#262629` surface, `#363638` chiseled bars, `#1E1E21` recessed wells, `#1A1A1C` column panels, `#EBEBEB` ink.
- **Application Icon:** The classic `/` computer tile (`assets/wsmanager_icon.png`, `assets/wsmanager.icns`) is embedded via `include_bytes!`, decoded for `window::Settings::icon`, and applied to macOS `NSApplication::setApplicationIconImage` via `objc2-app-kit` so it appears in the macOS Dock and App Switcher even during `cargo run`.

---

## 3. Navigation & Menu Architecture

- **Native Menu Bar (Replaced Floating & Tear-Off Menus):** Rather than rendering a floating NeXTSTEP menu palette and tear-off submenus, `wsmanager` uses the native macOS menu bar (`muda` 0.15 `init_for_nsapp()`), polling `MenuEvent::receiver()` on a 100ms timer for `Workspace`, `File`, `View`, `Tools`, and `Disk` commands.
- **No Application Dock:** The separate vertical Application Dock window was removed; application launching remains available via **Workspace → Applications...** (`AppLauncher`).
- **Path Bar Placement & Format:**
  - Positioned **between the Shelf divider and the Miller Columns / Icon / Listing view**.
  - Uses the same `24×24` icon-above-label format as the Shelf (`Root` disk icon + folder icons), without highlighting the trailing item.
  - Appends the currently selected non-container item (file, `.app` bundle, symlink) or multi-selection (`N items`) at the end of the trail, with full-path hover tooltips.
  - Any Path Bar tile (folder, selected file, or multi-selection) can be dragged directly onto the Shelf.

---

## 4. The Shelf & Spatial Drag-and-Drop

- **Dynamic 2D Grid:** Shelf items store `(col, row)` coordinates in `workspace.toml`. Available grid columns (`100px` per column) and rows (`56px` per row) are computed dynamically from the File Viewer's live window width (`viewer_sizes` via `window::Event::Resized`) and `shelf_height`.
- **Borderless Tiles & No Recycler:** Empty grid cells have no visible outlines; Shelf items have no borders, close (`×`) buttons, or move buttons; and the Recycler tile was removed from the Shelf. Every Shelf item displays a full-path tooltip on hover.
- **Resizable & Persistent Height:** Dragging the `SHELF` divider bar (or using `−`/`+`) resizes `shelf_height` (`72.0`–`280.0`) and persists it in `workspace.toml`.
- **Drag-and-Drop Mechanics (`iced::widget::mouse_area`):**
  - Inner `button` widgets were replaced with `container`s wrapped in `mouse_area` so `button` does not swallow `ButtonPressed` / `ButtonReleased` events.
  - Dragging from **Miller columns**, the **Path Bar**, or **another Shelf slot** onto any Shelf grid cell stores/moves the item there.
  - Dragging a Shelf icon **outside the Shelf or window** and releasing removes it from the Shelf (`ClearDrag` checks `drag_moved` after widget `on_release` handlers).
  - Clicking a Shelf folder opens it; clicking a Shelf file or `.app`/`.rtfd` bundle reveals and selects it in its parent directory.
- **Drag Visual Feedback:** While dragging, the original Shelf tile fades to `0.35` opacity and a borderless, background-less `94×52` semi-transparent ghost (`0.72` opacity) floats centered on the mouse pointer (`stack![base, overlay]`).

---

## 5. Miller Columns, Multi-Selection & Auto-Scroll

- **Full Parent Chain:** `populate_viewer()` builds the complete directory chain from `/` down to `current_path` (no early break at `root_path` and no 4-column truncation) so ancestor columns are never omitted when jumping via the Shelf.
- **Always Show Rightmost Column:** Every action that modifies or navigates columns (`SelectInColumn`, `OpenSelected`, `CreateFolder`, `DuplicateSelected`, `TrashSelected`, `ToggleHidden`, `RefreshViewer`, `FinderOpenHit`, `ArrowUp`/`Down`/`Left`/`Right`, `RevealShelfItem`, `NavigateTo`) invokes `snap_columns_right()` (`scrollable::snap_to(..., RelativeOffset::END)`).
- **`iced 0.13` Scrollable Pitfalls Resolved:**
  - Horizontal scrollables use `Scrollable::with_direction(..., Direction::Horizontal(...))` directly instead of `scrollable(...).direction(...)` to avoid `Scrollable::new()` asserting on `Length::Fill` vertical content.
  - `view_listing_table` fixes its header row height (`24.0`) so `vertical_rule(1)` (`Length::Fill`) does not violate vertical `scrollable` constraints.
- **Multi-Selection & Shelf Groups:**
  - `Cmd/Ctrl + Click` toggles individual rows in the active column; `Shift + Click` selects contiguous ranges.
  - Multi-selections show a summary pane (`N items selected`, total size, **Pin Group to Shelf**, **Trash All**) and pin onto the Shelf as a single stacked multi-item icon (`SVG_MULTI`, `N items`) whose tooltip lists all included paths and whose click re-selects all items in the column.

---

## 6. Iconography & Volume Integration

- **MIME-Type File Icons (`icons.rs`):** Files render distinct SVG icons by extension category (`Image`, `Audio`, `Video`, `Archive`, `Code`, `Data`, `Text`, `Table`, `Binary`, `Font`, `Generic`).
- **Real macOS `.app` Icons:** `.app` bundles extract their `.icns` (via `Info.plist` `CFBundleIconFile` or `Contents/Resources/*.icns`) once via `sips` into a cached 64×64 PNG (`$TMPDIR/wsm_icon_cache`), rendered in columns, Shelf, Icon View, Inspector header, and drag ghosts (with `.opacity(...)` support).
- **Auto-Synced Volumes:** The separate Disks & Volumes window was removed. `sync_volumes_to_shelf()` polls `list_mounted_volumes()` on startup and every 2 seconds, automatically adding mounted volumes to the Shelf with a disk icon and removing them when unmounted/ejected (`Cmd/Ctrl + E`).

---

## 7. Release Packaging

- **macOS (`arm64`):** Built natively with `cargo build --release -p wsm-ui` and packaged as `dist/macos/wsmanager.app` (`Info.plist`, `wsmanager.icns`) and `dist/macos/wsmanager-0.1.0-macos-arm64.tar.gz`.
- **Linux (`aarch64` & `amd64`):** Built inside Docker (`rust:1.92-bookworm` with `libxkbcommon-dev`, `libwayland-dev`, `libx11-dev`, `libxcursor-dev`, `libxi-dev`, `libxrandr-dev`, `libfontconfig1-dev`) for both `linux/arm64` and `linux/amd64`, and packaged as `dist/linux/wsmanager-0.1.0-linux-arm64.tar.gz` and `dist/linux/wsmanager-0.1.0-linux-amd64.tar.gz` with `wsmanager.desktop` and `wsmanager.png`.
