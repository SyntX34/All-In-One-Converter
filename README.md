# OmniConvert

An all-in-one, high-performance document, image, and media converter built with a **Rust + C++20** hybrid engine.

- **Memory-safe core in Rust**: File I/O, image/PDF/document pipelines, hardware profiling, CLI, and Web server.
- **High-speed C++20 native module**: Fast magic-byte file signature inspection, binary header analysis, and stream recovery via FFI.
- **Cross-platform**: Windows and Linux, 32-bit (`i686`) and 64-bit (`x86_64`).
- **Multiple interfaces**: CLI (`omni-cli`), Web UI (`omni-web`), and Desktop GUI (Tauri-ready shared frontend in `web/`).

## Features

- **Images to PDF**: Convert JPEG, JPG, PNG, WebP, BMP, and TIFF files (single or batch) into a clean PDF.
- **Image to Image**: Fast format conversion across PNG, JPEG, WebP, BMP, TIFF, and ICO.
- **Documents to PDF**:
  - Native DOCX XML text/paragraph extraction and PDF rendering (zero external dependencies).
  - Optional LibreOffice (`soffice --headless`) fallback for complex Word layouts.
  - Plain text and Markdown to PDF.
- **Video to Audio**: Extract audio from MP4, MKV, WebM, MOV, and AVI into `mp3`, `aac`, `flac`, `wav`, `ogg`, `opus`, or `m4a` with configurable bitrate/quality and encoder selection via FFmpeg.
- **Hardware Detection**: Inspects CPU model, core/thread count, architecture (32/64-bit), RAM usage, OS details, and GPU devices.
- **Fast File Analysis & Recovery (C++20)**: Magic-byte format detection, corruption/truncation checks, and header inspection.

## Project Structure

```text
.
├── Cargo.toml                 # Rust workspace manifest
├── version.txt                # Single source of truth for release version
├── native/                    # C++20 binary analysis & recovery library
│   ├── include/omni_native.h
│   └── src/analyzer.cpp
├── crates/
│   ├── omni-core/             # Shared conversion engine, C++ FFI, hardware detection
│   ├── omni-cli/              # Command-line interface
│   └── omni-web/              # Axum HTTP server + REST API + embedded/static Web UI
├── web/                       # Frontend UI (HTML/CSS/JS, reusable for Web & Tauri GUI)
├── .vscode/                   # Shared editor settings, extensions, and tasks
└── .github/workflows/         # CI (Windows/Linux 32/64-bit) & manual release workflow
```

## Quick Start

### Prerequisites

- **Rust** (stable toolchain, 1.80+)
- **C++20 compiler** (`g++`, `clang++`, or MSVC)
- **FFmpeg** (optional, required for Video-to-Audio conversion)
- **LibreOffice** (optional, for high-fidelity DOCX-to-PDF fallback)

### Build

```bash
cargo build --workspace --release
```

### CLI Usage

```bash
# Show detected hardware (CPU, GPU, RAM, OS, arch)
cargo run -p omni-cli -- sysinfo

# Inspect a file using the C++20 native analyzer
cargo run -p omni-cli -- inspect path/to/file.png

# Convert images to PDF
cargo run -p omni-cli -- img2pdf -o output.pdf image1.jpg image2.png

# Convert DOCX to PDF
cargo run -p omni-cli -- docx2pdf -i document.docx -o document.pdf

# Extract audio from video
cargo run -p omni-cli -- vid2aud -i video.mp4 -o audio.mp3 --format mp3 --bitrate 320k
```

### Web UI

```bash
cargo run -p omni-web
```

Then open `http://127.0.0.1:8080` in your browser.

## Author & License

Created by **SyntX34**.

Licensed under the **Apache License, Version 2.0**. See [LICENSE](LICENSE) and [NOTICE](NOTICE) for full terms. Any redistribution or derivative work must retain attribution to **SyntX34**.
