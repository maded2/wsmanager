# wsmanager — Modern NeXTSTEP Workspace Manager

A modern, cross-platform reimagining of the classic NeXTSTEP `Workspace.app` built in **Pure Rust** for **macOS** and **Linux**, combining the spatial clarity and chiseled grayscale aesthetic of NeXTSTEP with HiDPI rendering, asynchronous I/O, and native OS integration.

## Status

**Phase:** Implemented (v0.1.0) — macOS & Linux release builds in `dist/`  
- [docs/TECHNICAL_DECISIONS.md](docs/TECHNICAL_DECISIONS.md) — Implemented architecture, UI/UX, platform, and packaging decisions.
- [docs/SPECIFICATION.md](docs/SPECIFICATION.md) — Original baseline system & functional specification.

## Planned Architecture

```
wsmanager/
├── Cargo.toml                 # Workspace manifest
├── crates/
│   ├── wsm-core/              # Filesystem model, Miller columns state, task queue, config
│   ├── wsm-platform/          # OS traits + macOS / Linux implementations (apps, trash, media, IPC)
│   ├── wsm-plugin/            # Modern WMInspector extension host (out-of-process / WASM)
│   └── wsm-ui/                # Pure Rust GUI (iced) + Modern NeXTSTEP theme & widgets
└── docs/
    └── SPECIFICATION.md       # Full modern system & functional specification
```
