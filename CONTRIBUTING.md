# Contributing to OmniConvert

Thanks for your interest in contributing to **OmniConvert** (created by **SyntX34**).

## Development Setup

1. Install the latest stable Rust toolchain (`rustup`).
2. Ensure a C++20 compiler (`g++`, `clang++`, or MSVC) is available on your `PATH`.
3. Open the repository in VS Code and install the recommended extensions from `.vscode/extensions.json`.

## Coding Standards

- **Rust**: Run `cargo clippy --workspace --all-targets` and `cargo test --workspace` before opening a pull request.
- **C++20**: Keep the FFI boundary (`native/include/omni_native.h`) strictly `extern "C"` with POD types and explicit buffer lengths. Never throw exceptions across the FFI boundary.
- **Attribution**: Preserve the `LICENSE` and `NOTICE` files crediting **SyntX34**.

## Pull Request Process

1. Fork the repository and create a feature branch from `main`.
2. Keep changes focused and include unit tests for new converters or recovery routines.
3. Write clear, conventional commit messages (e.g., `feat(core): add webp to pdf support`).
4. Ensure all CI checks pass across Windows and Linux targets.
