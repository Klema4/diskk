# Diskk

**Fast, modern, GPU-accelerated disk usage analyzer** inspired by [HDGraph](https://www.hdgraph.com/), built from the ground up in **Rust** with **GPUI**.

[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-2024%20edition-orange.svg)](https://www.rust-lang.org/)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20Linux%20%7C%20macOS-lightgrey.svg)](#building-from-source)

<img width="1920" height="1080" alt="Diskk" src="https://github.com/user-attachments/assets/4a616339-3972-4e67-93fa-627593af1ff8" />


---

## Features

- **4 Interactive Visualizations**
  - **Sunburst** (HDGraph style): concentric rings, configurable draw depth (2–10), auto-expanding large branches, dotted outer arcs for hidden depth, and optional unallocated free-space slice.
  - **Treemap**: squarified (Bruls–Huizing–van Wijk) nested directory tiles.
  - **Icicle**: horizontal stacked hierarchy bars.
  - **List**: dense sortable directory breakdown with share bars and quick actions.
- **Smooth Pan & Cursor-Centered Zoom**
  - Drag with left or middle mouse button to pan freely in any direction; scroll wheel zooms sharply (40%–600%) with vector re-tessellation; middle-click resets view.
- **High-Speed, Low-Memory Parallel Scanner**
  - **Windows**: native Win32 `FindFirstFileExW` with `FindExInfoBasic` and `FIND_FIRST_EX_LARGE_FETCH`, extended-length `\\?\` path support, and zero extra `stat` syscalls per file.
  - **Linux & macOS**: work-stealing parallel traversal + `statvfs` volume discovery (`/proc/mounts` on Linux, `/Volumes` on macOS).
  - **Ultra-Compact Memory Layout**: 48-byte `DirNode` in a flat Compressed Sparse Row (CSR) arena + single contiguous UTF-8 name buffer + HDGraph-style deep-subtree rollup & sub-pixel pruning.
- **Compact Native GPU UI**
  - Integrated client-side titlebar with menu bar (`Diskk`, `File`, `View`, `Go`, `Help`) and native window controls.
  - Embedded **IBM Plex Sans** font (customizable in **Settings → Appearance**) and crisp 64×64 SVG vector icons cached in GPUI's GPU texture atlas.
  - 20 built-in dark & light themes, 4 color palettes (`Rainbow`, `Cobalt`, `Heat`, `Ocean`), right-click context menu (`Zoom Into Folder`, `Open in Explorer / Finder / File Manager`, `Copy Full Path`, `Move to Recycle Bin / Trash`).
- **Optional ACP AI Disk Assistant** *(disabled by default)*
  - Enable in **Settings → AI & ACP Agents** to connect any [Agent Client Protocol (ACP)](https://agentclientprotocol.com/) agent over stdio (e.g. Gemini CLI, Claude Code, Mistral Vibe, Codex CLI, or custom agents) with automatic disk-graph context, live model selection, and reasoning/thinking effort pickers.

---

## Building from Source

### Prerequisites

- **Rust** toolchain (`rustc` + `cargo` 1.85+ / Edition 2024)
- **Windows**: Visual Studio 2022+ with *Desktop development with C++* (MSVC linker)
- **macOS**: Xcode Command Line Tools (`xcode-select --install`)
- **Linux** (Ubuntu / Debian):
  ```bash
  sudo apt install pkg-config libvulkan-dev libxcb1-dev libxkbcommon-dev libfontconfig1-dev libwayland-dev
  ```

### Compile & Run

```bash
git clone https://github.com/your-username/diskk.git
cd diskk
cargo build --release
```

The standalone executable is located at:
- **Windows**: `target\release\diskk.exe` *(single self-contained `.exe`, no extra DLLs or asset folders required)*
- **Linux / macOS**: `target/release/diskk`

Run directly with:
```bash
cargo run --release
```

### Run Tests

```bash
cargo test
```

---

## Controls & Shortcuts

| Action | Control |
| --- | --- |
| Zoom into folder | **Left Click** on a sector / tile / bar |
| Go up one level | **Left Click** on center circle (Sunburst) or `↑` button |
| Pan graph in any direction | **Left Drag** or **Middle Drag** |
| Zoom at cursor (40%–600%) | **Mouse Wheel** |
| Reset pan & zoom | **Middle Click** or **`Reset`** button |
| Folder actions menu | **Right Click** on any sector / tile / bar |
| Open Settings | `Ctrl+,` or Settings icon in bottom status bar |
| Quit | `Ctrl+Q` |

---

## Project Structure

```text
diskk/
├── assets/
│   └── fonts/          # Embedded IBM Plex Sans TTF weights
├── src/
│   ├── main.rs         # GPUI application bootstrap, font & asset registration
│   ├── app.rs          # Main UI, titlebar, panels, Settings, AI chat
│   ├── theme.rs        # Dark/Light surface tokens and chart color palettes
│   ├── icons.rs        # Embedded 64x64 8px-grid SVG icons via GPUI AssetSource
│   ├── drives.rs       # Cross-platform volume discovery (Win32 / statvfs)
│   ├── tree.rs         # 48-byte DirNode CSR + string-arena directory tree
│   ├── scanner.rs      # Work-stealing parallel Win32/Unix scanner + pruning
│   ├── acp.rs          # Agent Client Protocol (JSON-RPC 2.0 over stdio) client
│   ├── ai_context.rs   # Compact disk-graph snapshot serializer for AI chat
│   └── charts/
│       ├── sunburst.rs # HDGraph-style sunburst layout & polar hit-testing
│       ├── treemap.rs  # Squarified treemap layout & hit-testing
│       ├── icicle.rs   # Horizontal icicle hierarchy layout & hit-testing
│       └── render.rs   # GPU canvas rendering for all chart views
├── Cargo.toml
├── CONTRIBUTING.md
└── LICENSE
```

---

## Contributing

Contributions, bug reports, and feature ideas are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

## License

Diskk is licensed under the **Apache License 2.0**. See [LICENSE](LICENSE) for details.
