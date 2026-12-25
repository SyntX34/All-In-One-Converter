# OmniConvert (All-In-One Converter)

A fast, memory-safe, cross-platform document, image, PDF, and media converter built with a **C++20 core engine** and a **Rust** orchestration/UI layer.

- **Original Author**: [SyntX34](https://github.com/SyntX34)
- **Repository**: [SyntX34/All-In-One-Converter](https://github.com/SyntX34/All-In-One-Converter)
- **License**: Apache-2.0 (see [LICENSE](LICENSE) and [NOTICE](NOTICE))

---

## Architecture

OmniConvert splits responsibilities cleanly between **C++20** and **Rust**:

- **C++20 Native Core (`native/`)**: High-speed binary inspection (`omni_analyze_buffer`), JPEG stream recovery (`omni_recover_jpeg`), Base64 encoding (`omni_base64_encode`), RGBA-to-SVG vectorization (`omni_rgba_to_svg_vector`), multi-resolution `.ico` assembly (`omni_build_ico`), SHA-256/CRC32 hashing (`hasher.cpp`), PDF 1.4 generation (`pdf_engine.cpp`), image pixel transforms (`image_ops.cpp`), Markdown-to-HTML (`data_engine.cpp`), and $O(1)$ integral-image paper shadow/background removal (`doc_scan.cpp`).
- **Rust Memory-Safe Layer (`crates/`)**: Manages buffer ownership across the FFI boundary, file I/O, PDF manipulation, FFmpeg/LibreOffice process execution, hardware probing, and all three user interfaces:
  - `omni-gui` — Native desktop app for Windows & Linux (Dark / Light / Midnight themes, persistent settings, OS autostart).
  - `omni-cli` — Scriptable command-line tool.
  - `omni-web` — Local HTTP server + Web UI (`http://127.0.0.1:8080`).

---

## Features

- **Paper Shadow & Background Remover (C++20)**: Clean photographed paper documents for ink-free A4 printing using adaptive integral-image thresholding (`bw` pure white background + crisp black text, `soft` color-preserving whiten, and `invert` color inversion) with direct A4 PDF export.
- **Zero-Config Image → Text (Multi-Language OCR)**: Extract text and symbols from images in any language (`eng`, `nep`, `hin`, `ara`, `chi_sim`, `jpn`, `kor`, `rus`, `eng+nep`, etc.) via Tesseract OCR (auto-detected) or built-in Windows 10/11 WinRT OCR fallback, with optional C++20 shadow pre-cleaning.
- **Integrated Zoomable Preview & Drag-and-Drop**: Built-in `25%–400%` zoomable/pannable live preview directly inside the Editor and OCR/Scanner tabs, with OS drag-and-drop support.
- **C++20 Image Booster, Editor & Compressors**:
  - **Image Quality Booster (`img-boost`)**: 2×–4× Catmull-Rom bicubic upscaling + unsharp-mask detail sharpening.
  - **Color & Tone Editor (`img-edit`, `img-filter`)**: Brightness, contrast, saturation, warmth, grayscale, sepia, invert, and horizontal flip.
  - **Lossless Compressor (`img-compress`) & Quality Reducer (`img-quality`)**: Shrink PNGs with zero pixel loss or reduce JPEG quality (`1–95`).
  - **Image/File → Hex & Binary Extractor (`file2hex`, `file2bin`)**.
- **C++20 Deep File & EXIF/GPS Inspector + Privacy Stripper**: Inspect camera make/model, software, date taken, GPS coordinates, bitmap bit-depth, SHA-256, CRC32, and losslessly strip EXIF/GPS metadata (`strip-exif`).
- **MKV/MP4 Media Toolkit**: Inspect video/audio/subtitle tracks (`vid-tracks`), extract embedded subtitles (`vid-extract-sub`) or audio tracks (`vid-extract-track`), and losslessly mux multiple audio + subtitle sources into one MKV/MP4 (`vid-mux`).
- **Bidirectional DOCX ↔ Markdown (`README.md`)**: Convert `.docx` ↔ `.md` (`docx2md`, `md2docx`) alongside DOCX/TXT/MD → PDF.
- **Safe Persistent Settings (`settings.json`)**: Configure custom LibreOffice, Tesseract, and FFmpeg paths (with C++20 auto-detect), themes, and OS autostart — saved atomically with `.bak` backup.
- **Multiple Images → 1 PDF**: Combine JPEG, JPG, PNG, WebP, BMP, and TIFF into a single PDF with configurable page size (`auto`, `a4`, `letter`), fit mode (`cover`/`contain`/`stretch`), orientation (`portrait` / `landscape`), and margins.
- **PDF Tools**:
  - **Split 1 PDF → Multiple PDFs**: Every page, fixed chunk size (e.g., every 2 pages), or custom ranges (e.g., `1-3,4-6,8`).
  - **Merge Multiple PDFs → 1 PDF**.
  - **Rotate PDF Pages**: Rotate all or selected pages by 90°, 180°, or 270°.
  - **PDF Info**: Inspect PDF version and page count.
- **Image Tools**:
  - **Image → Multi-Size ICO**: Generate a single `.ico` containing multiple resolutions (`16,32,48,64,128,256`) with selectable resampling quality (`fast`, `balanced`, `high`).
  - **Image → SVG Code**: Convert images into standalone vectorized `<rect>` SVG markup or embedded Data-URI SVG.
  - **Image Transform & Convert**: Format conversion, resize, rotate, grayscale, and JPEG quality control.
- **Documents → PDF**:
  - **DOCX → PDF**: Native XML parser (zero external deps) with optional LibreOffice (`soffice --headless`) fallback for complex Word layouts.
  - **TXT / Markdown → PDF**.
- **Video → Audio**: Extract audio from MP4, MKV, WebM, MOV, and AVI into `mp3`, `aac`, `m4a`, `flac`, `wav`, `ogg`, or `opus` with bitrate, sample rate, channel, and encoder selection via FFmpeg.
- **Data & Dev Utilities**: File → Base64 Data URI (auto-MIME) and JSON ↔ CSV conversion.
- **C++20 File Inspector & Recovery**: Magic-byte format detection, truncation check, Shannon entropy analysis, and JPEG EOI recovery.
- **Hardware Detection**: Reports OS, architecture (32/64-bit), CPU model/cores/threads, RAM, GPU devices, and FFmpeg/LibreOffice availability.

---

## Where to Use OmniConvert

- **Desktop App (`omni-gui`)**: Everyday offline document, PDF, image, and audio conversions on Windows and Linux with native file pickers, themes, and optional launch-at-login.
- **CLI (`omni-cli`)**: Batch scripts, CI/CD pipelines, and server automation.
- **Local Web UI (`omni-web`)**: Browser-based access on `localhost:8080` or over a local network.
- **Supported Platforms**: Windows (`x64`, `x86` 32-bit) and Linux (`x86_64`, `i686` 32-bit).

---

## Project Structure

```text
.
├── Cargo.toml                        # Rust workspace manifest
├── version.txt                       # Single source of truth for release version
├── native/                           # C++20 core engine
│   ├── include/omni_native.h         # C ABI header
│   └── src/
│       ├── analyzer.cpp              # Magic-byte detection, entropy, JPEG recovery
│       └── converters.cpp            # Base64, SVG vectorization, multi-size ICO
├── crates/
│   ├── omni-core/                    # Safe FFI bridge, PDF/doc/media/settings/hardware
│   ├── omni-gui/                     # Native Windows & Linux desktop GUI (eframe)
│   ├── omni-cli/                     # Command-line interface (clap)
│   └── omni-web/                     # Axum HTTP server + REST API
├── web/                              # Frontend HTML/CSS/JS served by omni-web
├── resources/icons/                  # App icon (.png and multi-size .ico)
├── installer/windows/OmniConvert.iss # Inno Setup 6 Windows installer script
├── packaging/linux/                  # Linux systemd service unit
├── .vscode/                          # Shared VS Code settings, extensions, and tasks
└── .github/workflows/                # CI & manual-trigger release workflow
```

---

## How to Compile

### Prerequisites

- **Rust** (stable, 1.80+) via [rustup](https://rustup.rs/)
- **C++20 Compiler**:
  - **Windows**: Visual Studio Build Tools (MSVC) or MinGW-w64 (`g++`)
  - **Linux**: `gcc`/`g++` (and `gcc-multilib g++-multilib` for 32-bit builds)
- **Optional Runtime Tools**:
  - **FFmpeg** on `PATH` (for Video → Audio)
  - **LibreOffice** (`soffice`) on `PATH` (for high-fidelity DOCX → PDF fallback)
  - **Inno Setup 6** (`ISCC.exe`) on Windows (to build `.exe` installers)

### Build Commands

```bash
# Debug build (all binaries: omni-gui, omni-cli, omni-web)
cargo build --workspace

# Optimized release build
cargo build --workspace --release

# Build a single binary
cargo build -p omni-gui --release
cargo build -p omni-cli --release
cargo build -p omni-web --release
```

### Cross-Compiling for 32-Bit

```bash
# Windows 32-bit
rustup target add i686-pc-windows-msvc
cargo build --workspace --release --target i686-pc-windows-msvc

# Linux 32-bit (requires gcc-multilib g++-multilib)
rustup target add i686-unknown-linux-gnu
cargo build --workspace --release --target i686-unknown-linux-gnu
```

### Building the Windows Installer (Inno Setup 6)

```powershell
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" `
  "/DMyAppVersion=0.1.0" `
  "/DMyVariant=GUI" `
  "/DMyArch=x64" `
  "/DMyAppExeName=omni-gui.exe" `
  "/DMySourceDir=..\..\dist\stage-web-x64" `
  "/DMyOutputDir=..\..\dist\out-x64" `
  "installer\windows\OmniConvert.iss"
```

---

## How to Debug & Test

### Run Unit Tests

```bash
# Run all C++20 FFI and Rust core unit tests
cargo test --workspace

# Run with printed stdout/stderr
cargo test --workspace -- --nocapture
```

### Static Analysis & Linting

```bash
cargo clippy --workspace --all-targets
```

### Debugging Tips

- **Backtraces**: Run with `RUST_BACKTRACE=1` (PowerShell: `$env:RUST_BACKTRACE=1; cargo run -p omni-cli -- ...`).
- **C++20 Compiler Warnings**: `crates/omni-core/build.rs` compiles `native/src/*.cpp` with `-std=c++20` and warnings enabled. Any edits to `native/include/omni_native.h` or `native/src/*.cpp` automatically trigger a rebuild.
- **VS Code**: Open the folder in VS Code and install the recommended extensions from `.vscode/extensions.json`. Use `Ctrl+Shift+B` to run the preconfigured build and test tasks in `.vscode/tasks.json`.

---

## How to Use

### 1. Desktop GUI

```bash
cargo run -p omni-gui --release
```

Or launch `target\release\omni-gui.exe` (Windows) / `target/release/omni-gui` (Linux).

### 2. Local Web UI

```bash
cargo run -p omni-web --release
```

Open `http://127.0.0.1:8080` in any browser.

### 3. CLI Examples

```bash
# Hardware & environment detection
omni-cli sysinfo

# C++20 magic-byte & entropy file inspector
omni-cli inspect photo.jpg

# Recover a truncated JPEG stream
omni-cli recover-jpeg -i broken.jpg -o fixed.jpg

# Multiple images -> 1 PDF (A4, landscape, 24pt margin)
omni-cli img2pdf -o album.pdf --page-size a4 --landscape --margin 24 img1.jpg img2.png

# Split 1 multi-page PDF into multiple PDFs
omni-cli pdf-split -i book.pdf -o ./pages --mode each
omni-cli pdf-split -i book.pdf -o ./parts --chunk 5
omni-cli pdf-split -i book.pdf -o ./ranges --ranges 1-3,4-6,10

# Merge multiple PDFs -> 1 PDF
omni-cli pdf-merge -o combined.pdf part1.pdf part2.pdf

# Rotate PDF pages
omni-cli pdf-rotate -i doc.pdf -o rotated.pdf -d 90 --pages 1,3

# Image -> multi-size ICO
omni-cli img2ico -i logo.png -o app.ico -s 16,32,48,64,128,256 -q high

# Image -> SVG code
omni-cli img2svg -i logo.png -o logo.svg --mode vector --max-width 96

# DOCX or TXT/MD -> PDF
omni-cli docx2pdf -i report.docx -o report.pdf
omni-cli txt2pdf -i notes.md -o notes.pdf

# Video -> Audio
omni-cli vid2aud -i video.mp4 -o track.mp3 -f mp3 -b 320k

# Remove paper shadows for clean A4 printing (B&W, soft color-preserving, or invert)
omni-cli doc-scan -i photo.jpg -o printable_a4.pdf --mode bw --a4-pdf
omni-cli doc-scan -i dark_notes.png -o inverted.png --mode invert

# Extract text from an image in any language (Tesseract or Windows built-in OCR)
omni-cli ocr -i scan.jpg -o extracted.txt --lang eng
omni-cli ocr -i multi_lang.png --lang eng+nep+hin

# Image quality booster, lossless compression, color editing, and hex/binary dump
omni-cli img-boost -i lowres.png -o boosted.png --scale 2 --sharpen 0.8
omni-cli img-compress -i big.png -o small.png
omni-cli img-quality -i photo.jpg -o light.jpg --quality 60
omni-cli img-edit -i photo.jpg -o edited.jpg --brightness 10 --contrast 1.2 --saturation 1.1
omni-cli file2hex -i icon.png -o icon.hex.txt
omni-cli file2bin -i icon.png -o icon.bin.txt

# Deep EXIF/GPS metadata inspection & lossless privacy stripping
omni-cli metadata photo.jpg
omni-cli strip-exif -i photo.jpg -o clean_no_gps.jpg

# MKV/MP4 track inspector, subtitle/audio extractor, and multi-track lossless muxer
omni-cli vid-tracks movie.mkv
omni-cli vid-extract-sub -i movie.mkv -o sub.srt --track 0
omni-cli vid-extract-track -i movie.mkv -o track1.aac --track 1
omni-cli vid-mux -v movie.mp4 -o multi.mkv -a eng.aac -a jpn.aac -s eng.srt -s nep.srt

# Bidirectional DOCX <-> Markdown (README.md)
omni-cli docx2md -i doc.docx -o README.md
omni-cli md2docx -i README.md -o doc.docx

# Base64 Data URI & JSON/CSV
omni-cli base64 icon.png
omni-cli json2csv -i data.json -o data.csv
omni-cli csv2json -i data.csv -o data.json
```

---

## Configuration & Startup Paths

Settings are saved automatically from the GUI **Settings** tab:

- **Windows**: `%APPDATA%\OmniConvert\config.json`
  - Startup entry: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\OmniConvert`
- **Linux**: `~/.config/OmniConvert/config.json`
  - Startup entry: `~/.config/autostart/omniconvert.desktop`

---

## Author & License

Created and authored by **[SyntX34](https://github.com/SyntX34)**.

Licensed under the **Apache License, Version 2.0**. See [LICENSE](LICENSE) and [NOTICE](NOTICE) for full terms. Any redistribution or derivative work must retain attribution to **SyntX34**.
