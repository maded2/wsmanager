# Modern NeXTSTEP Workspace Manager (`wsmanager`) — System & Functional Specification

**Target Platforms:** macOS (14+, Apple Silicon & Intel) and Linux (Wayland & X11)  
**Implementation Language:** Pure Rust (`rustc 1.92+`, 2024/2021 edition)  
**GUI Framework:** `iced` (multi-window daemon architecture with custom chiseled NeXTSTEP theme & canvas/shader widgets; `egui` noted as an alternative)  
**Visual Direction:** Modern NeXTSTEP — faithful spatial layout, Miller columns, and chiseled grayscale chrome with HiDPI vector iconography and contemporary typography.

---

## 1. Purpose & System Role

Unlike the original `Workspace.app` (which acted as the Mach/BSD login session parent process atop Display PostScript), `wsmanager` runs as a **user-space, multi-window spatial shell and file manager** alongside macOS WindowServer or a Linux Wayland/X11 compositor.

### Core Responsibilities

- **Filesystem Abstraction:** Presents UNIX directories, files, bundles (`.app`, `.rtfd`), symbolic links, and network/virtual mounts as direct-manipulation graphical objects.
- **Application Lifecycle & Document Routing:** Discovers installed applications (`.app` on macOS, `.desktop` on Linux), launches them, tracks running processes, and routes double-clicked or dragged documents to registered handlers.
- **Hardware & Media Supervision:** Detects, mounts, and ejects removable media (USB drives, SD cards, optical discs, disk images) via native OS services.
- **Desktop Spatial Organization:** Maintains persistent screen real estate for the Application Dock, per-viewer Shelf staging areas, floating Inspector/Processes/Finder utilities, and tear-off menus.

---

## 2. Technology Stack & Crate Architecture

### 2.1 GUI Framework Selection (`iced`)

| Criterion | `iced` (Recommended) | `egui` / `eframe` |
|---|---|---|
| **Architecture** | Elm / TEA (Model-Update-View), strong state isolation across windows | Immediate mode, fast prototyping |
| **Multi-Window Support** | First-class `iced::daemon` for independent File Viewers, Dock, Inspector, Tear-offs | `Viewport` multi-window support (some Wayland/macOS edge quirks) |
| **Styling & HiDPI** | Custom `Theme` + `Canvas`/`Shader` for crisp chiseled bevels, `wgpu`/`tiny-skia` HiDPI text & SVG | Custom `Painter` bevels, bitmap-leaning text unless tuned |
| **Async Integration** | Native Tokio `Task` / `Subscription` integration for background file ops & watchers | Manual channel polling + `ctx.request_repaint()` |

### 2.2 Cargo Workspace Layout

```text
wsmanager/
├── crates/
│   ├── wsm-core/       # Pure domain logic: VFS nodes, Miller column state, selection,
│   │                   # async job queue, search query engine, config persistence
│   ├── wsm-platform/   # Cross-platform traits + cfg(target_os = "macos" | "linux") backends
│   ├── wsm-plugin/     # Modern WMInspector extension host & protocol
│   └── wsm-ui/         # iced daemon binary, Modern NeXTSTEP theme, custom widgets, windows
```

### 2.3 Key Rust Dependencies (Planned)

- **Async & Concurrency:** `tokio`, `futures`, `notify` (filesystem watching)
- **System & Process:** `sysinfo` (process/CPU/memory), `directories` (XDG / macOS App Support paths)
- **Serialization & Config:** `serde`, `toml`, `serde_json`
- **macOS Backend:** `objc2` / `objc2-app-kit` / `objc2-foundation` (or `osascript`/`open`/`diskutil` CLI bridges where simpler)
- **Linux Backend:** `zbus` (D-Bus for `org.freedesktop.UDisks2`, Trash, Desktop portals), `freedesktop-desktop-entry`, `xdg-mime`

---

## 3. Visual Design System ("Modern NeXTSTEP")

The UI preserves the unmistakable tactile clarity of NeXTSTEP while embracing HiDPI displays and smooth modern rendering:

- **Chiseled Grayscale Palette:**
  - Primary Surface: `#AAAAAA` (classic NeXT light gray) / `#B4B4B4`
  - Recessed Well (Shelf, Browser columns, List background): `#FFFFFF` or `#DCDCDC`
  - Bevel Highlight (Top / Left 1–2px): `#FFFFFF`
  - Bevel Shadow (Bottom / Right 1–2px): `#555555`
  - Primary Ink & Active Selection: `#000000` text, `#FFFFFF` selected row/tile highlight with `#000000` border or crisp high-contrast inversion
  - Optional subtle modern focus ring (e.g., `#4A6EA9` or classic monochrome) configurable in preferences
- **Typography:** Crisp modern sans-serif UI font (Inter / SF Pro / Noto Sans) paired with a clean monospace font (JetBrains Mono / SF Mono) for permissions, sizes, and path details.
- **Iconography:** Vector SVG icons rendered at crisp 48×48 (Icon View) and 64×64 (Dock / Inspector) logical pixels across 1x, 2x, and 3x displays.

---

## 4. User Interface Architecture

### 4.1 The File Viewer (Multi-Window)

Multiple independent File Viewer windows may be open simultaneously, each backed by its own `ViewerState` in `wsm-core`:

1. **Path Bar (Top):** Horizontal trail of clickable folder icons + names from `/` or `~` to the active directory. Supports drag-and-drop onto any ancestor icon to move/copy files upward.
2. **The Shelf (Upper Pane):** Persistent horizontal drop zone directly beneath the Path Bar, separated by a draggable split-view divider. Items pinned to the Shelf remain accessible across directory changes and persist across sessions.
3. **View Modes (Lower Pane):**
   - **Browser View (Miller Columns):** Multi-column horizontal paned view. Selecting a directory in column $N$ populates column $N+1$; selecting a leaf file renders a terminal metadata & quick-preview column (icon, kind, size, permissions, modified date).
   - **Icon View:** 2D spatial layout of 48×48 icons (grid-aligned by default, with optional free-form spatial coordinates persisted per directory).
   - **Listing View:** Sortable table (`Name`, `Size`, `Modified`, `Kind`, `Permissions`) with keyboard navigation and inline rename.

### 4.2 The Application Dock

A vertical strip of 64×64 logical-pixel chiseled tiles pinned to the right edge of the primary display:

- **Top Tile (Workspace Tile):** Permanent NeXT-inspired cube icon representing `wsmanager`; cannot be removed. Clicking focuses/raises active File Viewers or opens a new one.
- **Pinned Application Tiles:** Users drag `.app` bundles (macOS) or `.desktop` entries (Linux) onto the Dock to pin shortcuts. Order and paths are persisted in `dock.toml`.
- **Live State Indicators:**
  - `...` (three dots in lower-left): Application is not currently running.
  - No dots: Application is active in memory.
  - Dimmed / pulsing tile: Application is currently launching.
- **Recycler (Bottom Tile):** Trash receptacle. Dragging items onto the Recycler moves them to the OS Trash; context menu / main menu provides **Empty Recycler**.
- **Display Pinning Notes:**
  - *macOS:* Borderless floating `NSWindow` / `iced` window positioned at the right screen edge.
  - *Linux (X11):* `_NET_WM_WINDOW_TYPE_DOCK` / struts.
  - *Linux (Wayland):* `wlr-layer-shell` where supported (Sway, Hyprland, KDE), with automatic fallback to a compact floating utility window on compositors without layer-shell (e.g., GNOME).

### 4.3 Floating & Tear-Off Menus

- **Main Menu Palette:** Compact vertical menu (`Info`, `File`, `Edit`, `Disk`, `View`, `Tools`, `Windows`, `Services`, `Hide`, `Quit`) floating at the top-left (or toggled via global shortcut).
- **Tear-Off Submenus:** Dragging any submenu by its title bar detaches it into a persistent borderless utility window with an `X` close button in the upper-right corner.

---

## 5. Core Subsystems & Panels

### 5.1 The Inspector Panel (`Cmd/Ctrl + 1` through `Cmd/Ctrl + 4`)

A single floating utility window that dynamically tracks the active File Viewer selection:

1. **Attributes Inspector (`1`):**
   - Interactive `rwxrwxrwx` permission matrix (Owner, Group, Other) + setuid/setgid/sticky bits.
   - Owner/Group display, logical & disk size, `created` / `modified` / `accessed` timestamps, symlink target editor.
2. **Contents Inspector (`2`):**
   - Asynchronous inline preview: UTF-8 text/code (with syntax/line preview), Markdown/RTF, images (PNG, JPEG, TIFF, WebP, SVG), audio metadata, or directory item/size summary.
3. **Tools Inspector (`3`):**
   - Lists all installed applications registered to open the selected file's extension/MIME type and allows setting the default handler (persisted in `wsmanager` overrides and/or OS LaunchServices/XDG MIME).
4. **Access Control Inspector (`4`):**
   - Extended POSIX ACLs (`getfacl`/`setfacl` on Linux, macOS ACLs) and mount/share status.

### 5.2 The Processes Panel

- **Applications Tab:** Lists running GUI applications (`sysinfo` + OS app registry) with **Focus/Activate** and **Force Quit (`SIGTERM` / `SIGKILL`)** actions.
- **Background Tab:** Displays `wsmanager` async jobs (copy, move, delete, empty trash, archive, media format/eject) with real-time byte/item progress bars, throughput, and **Abort** controls.

### 5.3 The Finder Tool (`Cmd/Ctrl + F`)

Dedicated search window supporting:
- Live parallel directory traversal (`ignore` / `tokio`) for instant local results.
- Optional OS index acceleration (macOS Spotlight `mdfind`, Linux `tracker` / `baloo` or local SQLite FTS cache).
- Filters: filename glob/substring, file content substring/regex, owner, modification date range, and file type/extension.

---

## 6. Cross-Platform OS Integration (`wsm-platform`)

All OS-specific behavior is isolated behind Rust traits in `wsm-platform`:

| Subsystem | macOS Implementation | Linux Implementation |
|---|---|---|
| **App Discovery** | Scan `/Applications`, `~/Applications`, `/System/Applications` for `.app` bundles; parse `Info.plist` (`CFBundleIdentifier`, `CFBundleDocumentTypes`, `.icns`) | Scan `/usr/share/applications`, `~/.local/share/applications`, Flatpak/Snap exports for `.desktop` files; resolve icons via XDG icon theme |
| **App Launch & IPC** | `NSWorkspace` / `open -a <app> <file>` (replaces Mach `application:openFile:`) | Spawn `Exec=` from `.desktop` or `gio launch` / `xdg-open` + D-Bus activation |
| **Directory Bundles** | `.app` and `.rtfd` treated as atomic packages by default, with **Open as Folder** context action | Standard directories; optional bundle-style treatment for `.AppImage` / `.rtfd` |
| **Trash / Recycler** | Native `NSFileManager::trashItemAtURL` (preserves Finder "Put Back" metadata) | XDG Trash Specification (`~/.local/share/Trash/files` + `.trashinfo` metadata) |
| **Removable Media** | `DiskArbitration` / `diskutil mount` & `diskutil eject` | `org.freedesktop.UDisks2` over D-Bus (`zbus`) for mount, unmount, and power-off/eject |
| **Config & State** | `~/Library/Application Support/wsmanager/` | `$XDG_CONFIG_HOME/wsmanager/` & `$XDG_DATA_HOME/wsmanager/` |

---

## 7. Extensibility API (`wsm-plugin` — Modern `WMInspector`)

Instead of NeXTSTEP's Objective-C `.bundle` dynamic loading (which risks crashing the host process), `wsmanager` uses a **sandboxed, language-agnostic plugin model**:

- **Discovery Path:** `Inspectors/` inside the user's `wsmanager` data directory (`~/Library/Application Support/wsmanager/Inspectors/` on macOS, `~/.local/share/wsmanager/Inspectors/` on Linux).
- **Execution Modes:**
  1. **Out-of-process JSON-RPC plugins** (any language, communicates over stdin/stdout).
  2. **WebAssembly (WASM) plugins** (optional `wasmtime` feature for zero-install portable plugins).
- **Plugin Lifecycle (mirrors `WMInspector`):**
  - `manifest.toml`: Declares supported extensions, MIME types, and panel title.
  - `revert(path) -> InspectorPayload`: Reads file metadata/content and returns declarative UI fields (key-value pairs, toggles, text blocks, image bytes).
  - `ok(changes) -> Result<()>`: Commits user edits back to disk.

---

## 8. Keyboard Shortcuts & Direct Manipulation

| Action | macOS | Linux | Behavior |
|---|---|---|---|
| **Open / Launch** | `Cmd + O` / Double-click | `Ctrl + O` / Double-click | Opens directory in Viewer or launches file in default app |
| **Duplicate** | `Cmd + D` | `Ctrl + D` | Creates a copy of selected item(s) in the same directory |
| **Move / Copy / Link** | `Drag` / `Opt + Drag` / `Cmd + Opt + Drag` | `Drag` / `Alt + Drag` / `Ctrl + Alt + Drag` | Moves file, copies file, or creates a UNIX symlink (`ln -s`) |
| **New Folder** | `Cmd + N` | `Ctrl + N` | Creates `Untitled` directory in the active column/view |
| **Destroy (Bypass Trash)** | `Cmd + R` | `Ctrl + R` | Immediately unlinks selected file(s) after confirmation dialog |
| **Eject Media** | `Cmd + E` | `Ctrl + E` | Unmounts filesystem and ejects removable media |
| **Inspector** | `Cmd + 1..4` | `Ctrl + 1..4` | Opens/switches Inspector tabs (Attributes, Contents, Tools, ACLs) |
| **Finder** | `Cmd + F` | `Ctrl + F` | Opens the Finder search window |
| **Hide** | `Cmd + H` | `Ctrl + H` | Minimizes/hides `wsmanager` windows |

---

## 9. Phased Implementation Roadmap

1. **Phase 1 — Core Foundation & File Viewer:**
   - Initialize Cargo workspace (`wsm-core`, `wsm-platform`, `wsm-ui`).
   - Implement `Modern NeXTSTEP` `iced` theme & chiseled bevel widgets.
   - Build File Viewer with Path Bar, draggable Shelf, and Browser View (Miller Columns) + keyboard navigation.
2. **Phase 2 — Dock, App Launching & Additional Views:**
   - Implement Application Dock (Workspace tile, pinned apps, running state dots, Recycler/Trash).
   - Implement macOS `.app` and Linux `.desktop` discovery & launching.
   - Add Icon View and Listing View to File Viewer.
3. **Phase 3 — Inspector, Background Tasks & Processes:**
   - Build Inspector Panel (`1..4`) with live UNIX permissions editing and async content previews.
   - Add Tokio background job manager + Processes Panel (Applications & Background tabs).
4. **Phase 4 — Finder, Tear-Off Menus, Media & Plugins:**
   - Implement Finder search tool, Tear-Off Menu windows, removable media (`diskutil`/`UDisks2`), and `wsm-plugin` Inspector extensibility.
