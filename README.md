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
  - **Linux & macOS**: work-stealing parallel traversal, virtual/cross-filesystem exclusion (`/proc`, `/sys`, `/dev`, APFS firmlink protection), allocated disk-block sizing (accurate sparse files like `Docker.raw`), and `statvfs` volume discovery (`/proc/mounts` on Linux, `/Volumes` on macOS).
  - **Folder Exclusion Rules**: preset ignore filters (`node_modules`, `.git`, `target`, caches, containers) plus custom folder paths/names and right-click **Ignore Folder** in **Settings → Scanner & Memory**.
  - **Ultra-Compact Memory Layout**: 48-byte `DirNode` in a flat Compressed Sparse Row (CSR) arena + single contiguous UTF-8 name buffer + HDGraph-style deep-subtree rollup & sub-pixel pruning.
- **Compact Native GPU UI**
  - Integrated client-side titlebar with menu bar (`Diskk`, `File`, `View`, `Go`, `Help`) and native window controls.
  - Embedded **IBM Plex Sans** font (customizable in **Settings → Appearance**) and crisp 64×64 SVG vector icons cached in GPUI's GPU texture atlas.
  - 20 built-in dark & light themes, 4 color palettes (`Rainbow`, `Cobalt`, `Heat`, `Ocean`), right-click context menu (`Zoom Into Folder`, `Open in Explorer / Finder / File Manager`, `Copy Full Path`, `Move to Recycle Bin / Trash`).
- **Optional ACP AI Disk Assistant** *(disabled by default)*
  - Enable in **Settings → AI & ACP Agents** to connect any [Agent Client Protocol (ACP)](https://agentclientprotocol.com/) agent over stdio (e.g. Gemini CLI, Claude Code, Mistral Vibe, Codex CLI, or custom agents) with automatic disk-graph context, live model selection, and reasoning/thinking effort pickers.

---

## Benchmarks

![Diskk Performance Benchmarks](assets/benchmarks.png)

> Measured in `--release` (`opt-level = 3`, `lto = "thin"`) on **Intel Core i9-12900K (24 logical CPUs)**, Windows 10/11, warm OS directory cache (best of 3 runs).

### Head-to-Head vs. Popular Disk Analyzers (Same Machine & Cache)

Measured non-interactively with apparent size on **Intel Core i9-12900K (24 logical CPUs)**, Windows 10/11, best of 3 warm-cache runs. Speedup is shown relative to the slowest analyzer (`dust = 1.00×`):

#### `C:\Windows` (44.66 GB · 206,423 files · 104,159 dirs, Heavy NTFS Tree)

| Tool | Language | Wall Time | vs. Slowest (`dust`) | Peak RAM | Reported Total |
| --- | --- | :---: | :---: | :---: | :---: |
| **Diskk (`24T`)** | **Rust (Win32 `LARGE_FETCH`)** | **`3.48 s`** | **`3.85×` faster** | `26.6 MiB` (`7.42×` less) | **44.66 GB** |
| **gdu `5.38.0`** | Go | `5.30 s` | `2.53×` faster | `63.9 MiB` (`3.09×` less) | 44.7 GiB |
| **Diskk (`8T` default)** | **Rust (Win32 `LARGE_FETCH`)** | **`5.41 s`** | **`2.48×` faster** | **`22.5 MiB` (`8.77×` less)** | **44.66 GB** |
| **dua-cli `3.1.1`** | Rust | `5.52 s` | `2.43×` faster | `30.8 MiB` (`6.41×` less) | 33.80 GiB *(49 IO err)* |
| **dust `1.2.8`** | Rust | `13.39 s` | `1.00×` *(slowest)* | `197.4 MiB` *(1.00×)* | 44 GiB |

#### `C:\Program Files` (46.37 GB · 96,372 files · 11,434 dirs)

| Tool | Wall Time | vs. Slowest (`dust`) | Peak RAM | Notes |
| --- | :---: | :---: | :---: | --- |
| **dua-cli `3.1.1`** *(24T)* | `0.26 s` | `6.95×` faster | `17.7 MiB` | `45.59 GiB` *(2 IO err)* |
| **Diskk (`24T`)** | **`0.28 s`** | **`6.48×` faster** | **`7.4 MiB`** | **Full `46.37 GB`** |
| **gdu `5.38.0`** *(24T)* | `0.36 s` | `5.13×` faster | `31.3 MiB` | `46.4 GiB` |
| **Diskk (`8T` default)** | **`0.46 s`** | **`3.94×` faster** | **`5.4 MiB` (Lowest)** | **Full `46.37 GB`** |
| **dust `1.2.8`** | `1.82 s` | `1.00×` *(slowest)* | `56.6 MiB` | `46 GiB` |

### Scanner Throughput & Thread Scaling (`Diskk` Internal Engine)

| Target Directory | Dataset Size | Baseline `std::fs` (1T) | Diskk (1T) | Diskk (2T) | Diskk (4T) | Diskk (8T) | Peak Throughput |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `C:\Program Files` | 46.37 GB · 96,372 files · 11,434 dirs | 1.537s | 1.561s (0.98×) | 0.764s (2.01×) | 0.537s (2.86×) | **0.383s (4.01×)** | **281,444 entries/s** |
| `C:\Windows` | 44.66 GB · 206,423 files · 104,159 dirs | 18.977s | 16.442s (1.15×) | 9.718s (1.95×) | 6.697s (2.83×) | **5.485s (3.46×)** | **56,624 entries/s** |

### Memory & Chart Layout Compute (`1280 × 800`, 200-frame avg)

- **Compact Arena Footprint**: `48 B` per `DirNode` with zero-copy labels in a single contiguous UTF-8 buffer (`61.99 KB` / `5.55 B/scanned dir` for `C:\Program Files`, and `4.68 MB` / `47.07 B/scanned dir` for `C:\Windows`).
- **Chart Layout Compute**:
  - **Sunburst**: `1.1–1.8 µs` (`140–184` sectors)
  - **Icicle**: `0.9–1.2 µs` (`126–151` bars)
  - **Treemap**: `8.6–18.3 µs` (`215–482` tiles)
- **Standalone Release Binary**: `9.04 MiB` (`diskk.exe`, zero external DLL dependencies, embedded IBM Plex Sans fonts and vector icons).

Reproduce locally:

```bash
cargo run --release --example bench -- "C:\Program Files"
```

---

## Downloads & Installation

Prebuilt binaries are available on the [Releases](https://github.com/Klema4/diskk/releases) page:

- **Windows (`x86_64`)**: Download `diskk-*-windows-x86_64.exe` (standalone portable binary) or the `.zip` archive.
- **macOS (`Apple Silicon` & `Intel`)**: Download the `.dmg` for your architecture (`macos-arm64` or `macos-x86_64`), open it, and drag **Diskk.app** to **Applications**.
  > **Note on macOS Gatekeeper:** Because prebuilt macOS releases are not notarized with an Apple Developer ID certificate, macOS may show *"Apple could not verify that Diskk is free of malware"*. To open it:
  > - **Via System Settings:** Click **Done**, open **System Settings → Privacy & Security**, scroll down, and click **Open Anyway**.
  > - **Via Terminal:** Remove the download quarantine attribute:
  >   ```bash
  >   xattr -cr /Applications/Diskk.app
  >   ```
- **Linux (`x86_64`)**: Download the portable `.AppImage` (`chmod +x diskk-*-linux-x86_64.AppImage && ./diskk-*-linux-x86_64.AppImage`) or extract the `.tar.gz` archive and run `./diskk`.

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
git clone https://github.com/Klema4/diskk.git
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
│   ├── benchmarks.png  # Rendered 2x HiDPI benchmark infographic (IBM Plex Sans)
│   ├── benchmarks.svg  # Vector source for benchmark infographic
│   ├── diskk.desktop   # Freedesktop launcher for Linux
│   ├── Diskk.icon/     # Apple Icon Composer Liquid Glass bundle
│   ├── icon.ico        # Multi-resolution Windows icon
│   ├── icon.png        # 1024x1024 master PNG icon
│   └── fonts/          # Embedded IBM Plex Sans TTF weights
├── examples/
│   └── bench.rs        # Reproducible scanner, memory & chart benchmark
├── src/
│   ├── lib.rs          # Crate root modules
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
