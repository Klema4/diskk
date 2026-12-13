# Contributing to Diskk

Thank you for your interest in contributing to **Diskk**!

## Development Setup

1. **Install Rust** via [rustup](https://rustup.rs/) (Edition 2024 compatible toolchain).
2. **Platform dependencies**:
   - **Windows**: Visual Studio Build Tools with C++ workload.
   - **macOS**: Xcode Command Line Tools (`xcode-select --install`).
   - **Linux** (Ubuntu/Debian):
     ```bash
     sudo apt install pkg-config libvulkan-dev libxcb1-dev libxkbcommon-dev libfontconfig1-dev libwayland-dev
     ```
3. **Verify your build & tests**:
   ```bash
   cargo check
   cargo test
   ```

## Guidelines

- **Keep it fast and low-memory**: avoid per-file heap allocations in `src/scanner.rs` and avoid unnecessary GPU `PathBuilder::stroke()` calls in `src/charts/render.rs` (prefer thin visual gaps or `paint_quad` where possible).
- **Keep it cross-platform**: gate OS-specific APIs cleanly behind `#[cfg(windows)]`, `#[cfg(target_os = "macos")]`, and `#[cfg(unix)]`.
- **Keep icons crisp**: all icons in `src/icons.rs` are embedded 64×64 SVGs aligned to an 8px grid with uniform stroke weight (`4.5`) and rounded caps/joins.
- **Zero warnings**: ensure `cargo check` and `cargo test` pass cleanly without compiler warnings.

## Pull Request Process

1. Fork the repository and create a feature branch (`git checkout -b feat/my-change`).
2. Keep commits focused and well-described.
3. Add or update unit tests for scanner, tree, chart layout, or ACP changes.
4. Open a Pull Request describing **what** changed, **why**, and include a screenshot for UI changes.

## License

By contributing to Diskk, you agree that your contributions will be licensed under the [Apache License 2.0](LICENSE).
