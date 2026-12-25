use clap::{Parser, Subcommand};
use omni_core::archive_tools::{batch_rename, compute_file_checksums, zip_create, zip_extract};
use omni_core::data_tools::{
    csv_to_json, file_to_data_uri, generate_qr_svg, json_to_csv, markdown_to_html,
};
use omni_core::doc_editor::docx_find_replace;
use omni_core::doc_pdf::{docx_to_markdown, docx_to_pdf, markdown_to_docx, text_to_pdf};
use omni_core::image_pdf::{convert_image, images_to_pdf_with_layout};
use omni_core::image_tools::{
    apply_image_filter, boost_image_quality, compress_image_lossless, decrease_image_quality,
    edit_image_color, image_to_ico, image_to_svg_code, transform_image, IcoOptions,
    ImageTransformOptions, ResizeQuality, SvgMode, SvgOptions,
};
use omni_core::media::{
    extract_audio_track, extract_subtitle_track, mux_video_tracks, probe_media_tracks,
    video_to_audio, video_to_gif, video_to_video, AudioFormat, AudioOptions, VideoOptions,
};
use omni_core::metadata::{inspect_deep_file_details, strip_exif_file};
use omni_core::native::{
    analyze_file, bytes_to_binary_native, hex_encode_native, recover_jpeg_bytes,
};
use omni_core::ocr::{clean_document_image, extract_text_from_image, DocCleanMode, DocScanOptions};
use omni_core::pdf_editor::{
    pdf_delete_pages, pdf_reorder_pages, pdf_set_metadata, pdf_stamp_text, PdfMetadataUpdate,
};
use omni_core::pdf_tools::{
    merge_pdfs, parse_page_ranges, pdf_compress, pdf_extract_images, pdf_extract_text, pdf_info,
    rotate_pdf, split_pdf, SplitMode,
};
use omni_core::pdf_writer::{ImagePdfLayout, PageSize};
use omni_core::sysinfo_probe::collect_hardware_info;
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

/* Renders a clean progress bar on stderr so stdout remains clean for piping. */
fn render_progress(percent: u8, label: &str, elapsed_ms: u128) {
    let filled = ((percent as usize) * 24) / 100;
    let empty = 24usize.saturating_sub(filled);
    let bar = format!("{}{}", "#".repeat(filled), "-".repeat(empty));
    let _ = write!(
        std::io::stderr(),
        "\r[{bar}] {percent:3}% | {label} ({elapsed_ms} ms)"
    );
    let _ = std::io::stderr().flush();
    if percent >= 100 {
        let _ = writeln!(std::io::stderr());
    }
}

#[derive(Parser)]
#[command(
    name = "omni-cli",
    version,
    author = "SyntX34",
    about = "OmniConvert - Fast Rust + C++20 all-in-one file converter"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /* Print detected CPU, GPU, RAM, OS, and available external tools. */
    Sysinfo,

    /* Analyze a file with the C++20 native magic-byte & entropy inspector. */
    Inspect {
        input: PathBuf,
    },

    /* Attempt to recover a truncated or trailing-garbage JPEG stream. */
    RecoverJpeg {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },

    /* Convert one or more images (JPG, PNG, WebP, BMP, TIFF) into a single PDF. */
    Img2pdf {
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value = "auto")]
        page_size: String,
        #[arg(long, default_value_t = false)]
        landscape: bool,
        #[arg(long, default_value_t = 0.0)]
        margin: f32,
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
    },

    /* Inspect PDF version and page count. */
    PdfInfo {
        input: PathBuf,
    },

    /* Split a multi-page PDF into multiple PDFs (each page, fixed chunk, or custom ranges). */
    PdfSplit {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        out_dir: PathBuf,
        #[arg(long, default_value = "each")]
        mode: String,
        #[arg(long)]
        chunk: Option<u32>,
        #[arg(long)]
        ranges: Option<String>,
    },

    /* Merge multiple PDFs into a single PDF. */
    PdfMerge {
        #[arg(short, long)]
        output: PathBuf,
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
    },

    /* Rotate all or selected pages of a PDF (90, 180, 270). */
    PdfRotate {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(short, long, default_value_t = 90)]
        degrees: i32,
        #[arg(long)]
        pages: Option<String>,
    },

    /* Update PDF metadata (Title, Author, Subject, Keywords) and save safely. */
    PdfMeta {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        author: Option<String>,
        #[arg(long)]
        subject: Option<String>,
        #[arg(long)]
        keywords: Option<String>,
        #[arg(long, default_value_t = true)]
        backup: bool,
    },

    /* Delete specific 1-based pages from a PDF and save safely. */
    PdfDelete {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(short, long)]
        pages: String,
        #[arg(long, default_value_t = true)]
        backup: bool,
    },

    /* Reorder PDF pages (e.g. --order 3,1,2) and save safely. */
    PdfReorder {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long)]
        order: String,
        #[arg(long, default_value_t = true)]
        backup: bool,
    },

    /* Stamp/watermark text onto a PDF and save safely. */
    PdfStamp {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(short, long)]
        text: String,
        #[arg(long, default_value_t = 50.0)]
        x: f32,
        #[arg(long, default_value_t = 780.0)]
        y: f32,
        #[arg(long, default_value_t = 18.0)]
        font_size: f32,
        #[arg(long)]
        pages: Option<String>,
        #[arg(long, default_value_t = true)]
        backup: bool,
    },

    /* Format-preserving find and replace inside a .docx file with safe atomic save. */
    DocxReplace {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long)]
        find: String,
        #[arg(long)]
        replace: String,
        #[arg(long, default_value_t = true)]
        backup: bool,
    },

    /* Extract readable text from a PDF to a .txt file. */
    Pdf2txt {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },

    /* Extract embedded JPEG images from a PDF into a directory. */
    PdfExtractImages {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        out_dir: PathBuf,
    },

    /* Compress and optimize a PDF file safely. */
    PdfCompress {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value_t = true)]
        backup: bool,
    },

    /* Convert or compress video with optional GPU hardware acceleration (auto/nvenc/amf/qsv/libx264). */
    Vid2vid {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(short, long, default_value = "auto")]
        encoder: String,
        #[arg(long, default_value_t = 23)]
        crf: u8,
        #[arg(long)]
        width: Option<u32>,
    },

    /* Convert a video clip into a palette-optimized animated GIF. */
    Vid2gif {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value_t = 12)]
        fps: u32,
        #[arg(long, default_value_t = 480)]
        width: u32,
    },

    /* Compute C++20 SHA-256 and CRC32 checksums for a file. */
    Checksum {
        input: PathBuf,
    },

    /* Pack files into a ZIP archive. */
    Zip {
        #[arg(short, long)]
        output: PathBuf,
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
    },

    /* Extract a ZIP archive into a directory. */
    Unzip {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        out_dir: PathBuf,
    },

    /* Bulk-rename files in a directory with prefix, sequential number, and suffix. */
    BatchRename {
        #[arg(short, long)]
        dir: PathBuf,
        #[arg(long, default_value = "file_")]
        prefix: String,
        #[arg(long, default_value = "")]
        suffix: String,
        #[arg(long, default_value_t = 1)]
        start: usize,
        #[arg(long, default_value_t = false)]
        dry_run: bool,
    },

    /* Convert a Markdown file to standalone styled HTML. */
    Md2html {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value = "Document")]
        title: String,
    },

    /* Generate an SVG QR code for text or a URL. */
    Qr {
        #[arg(short, long)]
        text: String,
        #[arg(short, long)]
        output: PathBuf,
    },

    /* Remove paper shadows/background in C++20 (B&W print, soft whiten, invert) -> image or A4 PDF. */
    DocScan {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(short, long, default_value = "bw")]
        mode: String,
        #[arg(long, default_value_t = 24)]
        radius: i32,
        #[arg(long, default_value_t = 0.14)]
        sensitivity: f32,
        #[arg(long, default_value_t = false)]
        invert: bool,
        #[arg(long, default_value_t = false)]
        a4_pdf: bool,
    },

    /* Apply a C++20 image filter (grayscale, sepia, invert, flip). */
    ImgFilter {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(short, long, default_value = "grayscale")]
        effect: String,
    },

    /* Losslessly compress an image (PNG Best DEFLATE, zero pixel loss). */
    ImgCompress {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },

    /* Decrease image quality/size (JPEG quality 1-95). */
    ImgQuality {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(short, long, default_value_t = 50)]
        quality: u8,
    },

    /* Boost low-res image quality via C++20 bicubic upscale + unsharp mask sharpening. */
    ImgBoost {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(short, long, default_value_t = 2)]
        scale: u32,
        #[arg(long, default_value_t = 0.8)]
        sharpen: f32,
    },

    /* Edit image brightness, contrast, saturation, and warmth in C++20. */
    ImgEdit {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value_t = 0.0)]
        brightness: f32,
        #[arg(long, default_value_t = 1.0)]
        contrast: f32,
        #[arg(long, default_value_t = 1.0)]
        saturation: f32,
        #[arg(long, default_value_t = 0.0)]
        warmth: f32,
    },

    /* Extract an image or file into hexadecimal text (C++20). */
    File2hex {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },

    /* Extract an image or file into 8-bit binary text (C++20). */
    File2bin {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },

    /* Convert a .docx Word document to Markdown (README.md). */
    Docx2md {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },

    /* Convert a Markdown (README.md) file to a .docx Word document. */
    Md2docx {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },

    /* Show deep file metadata (EXIF device, GPS, date, bitmap, PDF pages, SHA-256, CRC32). */
    Metadata {
        input: PathBuf,
    },

    /* Losslessly strip EXIF/GPS/camera metadata from a JPEG photo. */
    StripExif {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value_t = true)]
        backup: bool,
    },

    /* List all video, audio, and subtitle tracks inside an MKV/MP4 container. */
    VidTracks {
        input: PathBuf,
    },

    /* Extract an embedded subtitle track (0-based index) to .srt, .ass, or .vtt. */
    VidExtractSub {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(short, long, default_value_t = 0)]
        track: usize,
    },

    /* Extract a specific embedded audio track (0-based index) losslessly. */
    VidExtractTrack {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(short, long, default_value_t = 0)]
        track: usize,
    },

    /* Losslessly mux multiple audio tracks and subtitle files into a video (MKV/MP4). */
    VidMux {
        #[arg(short, long)]
        video: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(short, long)]
        audio: Vec<PathBuf>,
        #[arg(short, long)]
        sub: Vec<PathBuf>,
        #[arg(long, default_value_t = true)]
        keep_audio: bool,
    },

    /* Extract text from an image in any language/script using Tesseract OCR. */
    Ocr {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(short, long, default_value = "eng")]
        lang: String,
        #[arg(long, default_value_t = true)]
        preprocess: bool,
    },

    /* Convert an image between formats (e.g. png -> jpg, webp -> png). */
    ImgConvert {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },

    /* Convert an image into a multi-size .ico file with selectable resampling quality. */
    Img2ico {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(short, long, default_value = "16,32,48,64,128,256")]
        sizes: String,
        #[arg(short, long, default_value = "high")]
        quality: String,
    },

    /* Convert an image into standalone SVG markup (vector or embed mode). */
    Img2svg {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(short, long, default_value = "vector")]
        mode: String,
        #[arg(long, default_value_t = 96)]
        max_width: u32,
        #[arg(long, default_value_t = 16)]
        color_step: u8,
    },

    /* Resize, rotate, grayscale, or compress an image. */
    ImgTransform {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long)]
        width: Option<u32>,
        #[arg(long)]
        height: Option<u32>,
        #[arg(short, long, default_value_t = 85)]
        quality: u8,
        #[arg(long, default_value_t = false)]
        grayscale: bool,
        #[arg(long, default_value_t = 0)]
        rotate: u16,
    },

    /* Encode a file into a Base64 Data URI. */
    Base64 {
        input: PathBuf,
    },

    /* Convert a JSON array file to CSV. */
    Json2csv {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },

    /* Convert a CSV file to pretty-printed JSON. */
    Csv2json {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },

    /* Convert a DOCX document to PDF (native parser or LibreOffice fallback). */
    Docx2pdf {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value_t = true)]
        libreoffice: bool,
    },

    /* Convert a plain text or Markdown file to PDF. */
    Txt2pdf {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },

    /* Extract audio from a video file with format, bitrate, and encoder control. */
    Vid2aud {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(short, long, default_value = "mp3")]
        format: String,
        #[arg(short, long)]
        bitrate: Option<String>,
        #[arg(long)]
        sample_rate: Option<u32>,
        #[arg(long)]
        channels: Option<u8>,
        #[arg(short, long)]
        encoder: Option<String>,
    },
}

fn main() {
    let cli = Cli::parse();
    let started = Instant::now();
    render_progress(15, "Running task...", 0);

    let result = match cli.command {
        Commands::Sysinfo => {
            let info = collect_hardware_info();
            println!(
                "{}",
                serde_json::to_string_pretty(&info).unwrap_or_default()
            );
            Ok(())
        }
        Commands::Inspect { input } => analyze_file(&input).map(|info| {
            println!(
                "{}",
                serde_json::to_string_pretty(&info).unwrap_or_default()
            );
        }),
        Commands::RecoverJpeg { input, output } => {
            std::fs::read(&input)
                .map_err(omni_core::OmniError::Io)
                .and_then(|bytes| recover_jpeg_bytes(&bytes))
                .and_then(|fixed| {
                    std::fs::write(&output, fixed)?;
                    println!("Recovered JPEG saved to {}", output.display());
                    Ok(())
                })
        }
        Commands::Img2pdf {
            output,
            page_size,
            landscape,
            margin,
            inputs,
        } => {
            let layout = ImagePdfLayout {
                page_size: PageSize::from_str_loose(&page_size),
                fit_mode: omni_core::pdf_writer::FitMode::Cover,
                landscape,
                margin_pt: margin,
            };
            images_to_pdf_with_layout(&inputs, &output, layout).map(|_| {
                println!("Created PDF: {}", output.display());
            })
        }
        Commands::PdfInfo { input } => pdf_info(&input).map(|info| {
            println!(
                "{}",
                serde_json::to_string_pretty(&info).unwrap_or_default()
            );
        }),
        Commands::PdfSplit {
            input,
            out_dir,
            mode,
            chunk,
            ranges,
        } => pdf_info(&input).and_then(|info| {
            let split_mode = if let Some(r) = ranges {
                SplitMode::Ranges(parse_page_ranges(&r, info.page_count as u32)?)
            } else if let Some(n) = chunk {
                SplitMode::Chunk(n)
            } else if mode.eq_ignore_ascii_case("chunk") {
                SplitMode::Chunk(2)
            } else {
                SplitMode::EachPage
            };
            split_pdf(&input, &out_dir, &split_mode).map(|files| {
                println!("Created {} PDFs in {}", files.len(), out_dir.display());
            })
        }),
        Commands::PdfMerge { output, inputs } => merge_pdfs(&inputs, &output).map(|_| {
            println!("Merged {} PDFs into {}", inputs.len(), output.display());
        }),
        Commands::PdfRotate {
            input,
            output,
            degrees,
            pages,
        } => {
            let page_list: Option<Vec<u32>> = pages.map(|s| {
                s.split(',')
                    .filter_map(|p| p.trim().parse::<u32>().ok())
                    .collect()
            });
            rotate_pdf(&input, &output, degrees, page_list.as_deref()).map(|_| {
                println!("Saved rotated PDF: {}", output.display());
            })
        }
        Commands::PdfMeta {
            input,
            output,
            title,
            author,
            subject,
            keywords,
            backup,
        } => {
            let meta = PdfMetadataUpdate {
                title,
                author,
                subject,
                keywords,
            };
            pdf_set_metadata(&input, &output, &meta, backup).map(|_| {
                println!("Safely saved PDF metadata to {}", output.display());
            })
        }
        Commands::PdfDelete {
            input,
            output,
            pages,
            backup,
        } => {
            let list: Vec<u32> = pages
                .split(',')
                .filter_map(|p| p.trim().parse::<u32>().ok())
                .collect();
            pdf_delete_pages(&input, &output, &list, backup).map(|_| {
                println!("Deleted pages and safely saved {}", output.display());
            })
        }
        Commands::PdfReorder {
            input,
            output,
            order,
            backup,
        } => {
            let list: Vec<u32> = order
                .split(',')
                .filter_map(|p| p.trim().parse::<u32>().ok())
                .collect();
            pdf_reorder_pages(&input, &output, &list, backup).map(|_| {
                println!("Reordered pages and safely saved {}", output.display());
            })
        }
        Commands::PdfStamp {
            input,
            output,
            text,
            x,
            y,
            font_size,
            pages,
            backup,
        } => {
            let page_list: Option<Vec<u32>> = pages.map(|s| {
                s.split(',')
                    .filter_map(|p| p.trim().parse::<u32>().ok())
                    .collect()
            });
            pdf_stamp_text(
                &input,
                &output,
                &text,
                x,
                y,
                font_size,
                page_list.as_deref(),
                backup,
            )
            .map(|_| {
                println!("Stamped PDF and safely saved {}", output.display());
            })
        }
        Commands::DocxReplace {
            input,
            output,
            find,
            replace,
            backup,
        } => docx_find_replace(&input, &output, &find, &replace, backup).map(|count| {
            println!(
                "Replaced {count} occurrence(s) and safely saved {}",
                output.display()
            );
        }),
        Commands::Pdf2txt { input, output } => pdf_extract_text(&input, &output).map(|_| {
            println!("Extracted text to {}", output.display());
        }),
        Commands::PdfExtractImages { input, out_dir } => {
            pdf_extract_images(&input, &out_dir).map(|imgs| {
                println!("Extracted {} image(s) to {}", imgs.len(), out_dir.display());
            })
        }
        Commands::PdfCompress {
            input,
            output,
            backup,
        } => pdf_compress(&input, &output, backup).map(|(before, after)| {
            println!(
                "Compressed PDF: {before} -> {after} bytes ({})",
                output.display()
            );
        }),
        Commands::Vid2vid {
            input,
            output,
            encoder,
            crf,
            width,
        } => video_to_video(
            &input,
            &output,
            &VideoOptions {
                encoder,
                crf,
                scale_width: width,
            },
        )
        .map(|_| {
            println!("Converted video: {}", output.display());
        }),
        Commands::Vid2gif {
            input,
            output,
            fps,
            width,
        } => video_to_gif(&input, &output, fps, width).map(|_| {
            println!("Created GIF: {}", output.display());
        }),
        Commands::Checksum { input } => compute_file_checksums(&input).map(|sums| {
            println!(
                "{}",
                serde_json::to_string_pretty(&sums).unwrap_or_default()
            );
        }),
        Commands::Zip { output, inputs } => zip_create(&inputs, &output).map(|_| {
            println!("Created ZIP archive: {}", output.display());
        }),
        Commands::Unzip { input, out_dir } => zip_extract(&input, &out_dir).map(|files| {
            println!("Extracted {} file(s) to {}", files.len(), out_dir.display());
        }),
        Commands::BatchRename {
            dir,
            prefix,
            suffix,
            start,
            dry_run,
        } => batch_rename(&dir, &prefix, &suffix, start, dry_run).map(|plan| {
            println!(
                "{} {} file(s)",
                if dry_run { "Would rename" } else { "Renamed" },
                plan.len()
            );
        }),
        Commands::Md2html {
            input,
            output,
            title,
        } => std::fs::read_to_string(&input)
            .map_err(omni_core::OmniError::Io)
            .and_then(|md| {
                std::fs::write(&output, markdown_to_html(&md, &title))?;
                println!("Saved HTML: {}", output.display());
                Ok(())
            }),
        Commands::Qr { text, output } => generate_qr_svg(&text).and_then(|svg| {
            std::fs::write(&output, svg)?;
            println!("Saved QR SVG: {}", output.display());
            Ok(())
        }),
        Commands::DocScan {
            input,
            output,
            mode,
            radius,
            sensitivity,
            invert,
            a4_pdf,
        } => {
            let opts = DocScanOptions {
                mode: DocCleanMode::from_str_loose(&mode),
                window_radius: radius,
                sensitivity,
                invert,
                export_a4_pdf: a4_pdf,
            };
            clean_document_image(&input, &output, &opts).map(|_| {
                println!("Saved cleaned document: {}", output.display());
            })
        }
        Commands::ImgFilter {
            input,
            output,
            effect,
        } => apply_image_filter(&input, &output, &effect).map(|_| {
            println!("Applied '{effect}' filter: {}", output.display());
        }),
        Commands::ImgCompress { input, output } => {
            compress_image_lossless(&input, &output).map(|(before, after)| {
                println!(
                    "Lossless compressed: {before} -> {after} bytes ({})",
                    output.display()
                );
            })
        }
        Commands::ImgQuality {
            input,
            output,
            quality,
        } => decrease_image_quality(&input, &output, quality).map(|(before, after)| {
            println!(
                "Reduced quality ({quality}%): {before} -> {after} bytes ({})",
                output.display()
            );
        }),
        Commands::ImgBoost {
            input,
            output,
            scale,
            sharpen,
        } => boost_image_quality(&input, &output, scale, sharpen).map(|(w, h)| {
            println!("Boosted image to {w}x{h}: {}", output.display());
        }),
        Commands::ImgEdit {
            input,
            output,
            brightness,
            contrast,
            saturation,
            warmth,
        } => edit_image_color(&input, &output, brightness, contrast, saturation, warmth).map(
            |_| {
                println!("Saved color-edited image: {}", output.display());
            },
        ),
        Commands::File2hex { input, output } => std::fs::read(&input)
            .map_err(omni_core::OmniError::Io)
            .and_then(|b| hex_encode_native(&b))
            .and_then(|hex| {
                if let Some(out) = output {
                    std::fs::write(&out, hex)?;
                    println!("Saved hex dump to {}", out.display());
                } else {
                    println!("{hex}");
                }
                Ok(())
            }),
        Commands::File2bin { input, output } => std::fs::read(&input)
            .map_err(omni_core::OmniError::Io)
            .and_then(|b| bytes_to_binary_native(&b))
            .and_then(|bin| {
                if let Some(out) = output {
                    std::fs::write(&out, bin)?;
                    println!("Saved binary dump to {}", out.display());
                } else {
                    println!("{bin}");
                }
                Ok(())
            }),
        Commands::Docx2md { input, output } => docx_to_markdown(&input, &output).map(|_| {
            println!("Converted DOCX to Markdown: {}", output.display());
        }),
        Commands::Md2docx { input, output } => markdown_to_docx(&input, &output).map(|_| {
            println!("Converted Markdown to DOCX: {}", output.display());
        }),
        Commands::Metadata { input } => inspect_deep_file_details(&input).map(|details| {
            println!(
                "{}",
                serde_json::to_string_pretty(&details).unwrap_or_default()
            );
        }),
        Commands::StripExif {
            input,
            output,
            backup,
        } => strip_exif_file(&input, &output, backup).map(|_| {
            println!("Stripped EXIF/GPS metadata safely to {}", output.display());
        }),
        Commands::VidTracks { input } => probe_media_tracks(&input).map(|json| {
            println!("{json}");
        }),
        Commands::VidExtractSub {
            input,
            output,
            track,
        } => extract_subtitle_track(&input, &output, track).map(|_| {
            println!("Extracted subtitle track {track} to {}", output.display());
        }),
        Commands::VidExtractTrack {
            input,
            output,
            track,
        } => extract_audio_track(&input, &output, track).map(|_| {
            println!("Extracted audio track {track} to {}", output.display());
        }),
        Commands::VidMux {
            video,
            output,
            audio,
            sub,
            keep_audio,
        } => mux_video_tracks(&video, &audio, &sub, keep_audio, &output).map(|_| {
            println!(
                "Muxed {} audio + {} subtitle track(s) into {}",
                audio.len(),
                sub.len(),
                output.display()
            );
        }),
        Commands::Ocr {
            input,
            output,
            lang,
            preprocess,
        } => extract_text_from_image(&input, &lang, preprocess).and_then(|text| {
            if let Some(out) = output {
                std::fs::write(&out, &text)?;
                println!("Saved OCR text to {}", out.display());
            } else {
                println!("{text}");
            }
            Ok(())
        }),
        Commands::ImgConvert { input, output } => convert_image(&input, &output).map(|_| {
            println!("Converted image: {}", output.display());
        }),
        Commands::Img2ico {
            input,
            output,
            sizes,
            quality,
        } => {
            let parsed_sizes: Vec<u32> = sizes
                .split(',')
                .filter_map(|s| s.trim().parse::<u32>().ok())
                .collect();
            let opts = IcoOptions {
                sizes: parsed_sizes,
                quality: ResizeQuality::from_str_loose(&quality),
            };
            image_to_ico(&input, &output, &opts).map(|_| {
                println!("Created ICO: {}", output.display());
            })
        }
        Commands::Img2svg {
            input,
            output,
            mode,
            max_width,
            color_step,
        } => {
            let svg_mode = if mode.eq_ignore_ascii_case("embed") {
                SvgMode::Embed
            } else {
                SvgMode::Vector
            };
            let opts = SvgOptions {
                mode: svg_mode,
                max_width,
                color_step,
            };
            image_to_svg_code(&input, &opts).and_then(|svg| {
                if let Some(out_path) = output {
                    std::fs::write(&out_path, svg)?;
                    println!("Saved SVG: {}", out_path.display());
                } else {
                    println!("{svg}");
                }
                Ok(())
            })
        }
        Commands::ImgTransform {
            input,
            output,
            width,
            height,
            quality,
            grayscale,
            rotate,
        } => {
            let opts = ImageTransformOptions {
                width,
                height,
                quality,
                grayscale,
                rotate_deg: rotate,
            };
            transform_image(&input, &output, &opts).map(|_| {
                println!("Saved transformed image: {}", output.display());
            })
        }
        Commands::Base64 { input } => file_to_data_uri(&input).map(|uri| {
            println!("{uri}");
        }),
        Commands::Json2csv { input, output } => std::fs::read_to_string(&input)
            .map_err(omni_core::OmniError::Io)
            .and_then(|s| json_to_csv(&s))
            .and_then(|csv| {
                std::fs::write(&output, csv)?;
                println!("Saved CSV: {}", output.display());
                Ok(())
            }),
        Commands::Csv2json { input, output } => std::fs::read_to_string(&input)
            .map_err(omni_core::OmniError::Io)
            .and_then(|s| csv_to_json(&s))
            .and_then(|json| {
                std::fs::write(&output, json)?;
                println!("Saved JSON: {}", output.display());
                Ok(())
            }),
        Commands::Docx2pdf {
            input,
            output,
            libreoffice,
        } => docx_to_pdf(&input, &output, libreoffice).map(|_| {
            println!("Created PDF: {}", output.display());
        }),
        Commands::Txt2pdf { input, output } => text_to_pdf(&input, &output).map(|_| {
            println!("Created PDF: {}", output.display());
        }),
        Commands::Vid2aud {
            input,
            output,
            format,
            bitrate,
            sample_rate,
            channels,
            encoder,
        } => AudioFormat::from_str_loose(&format).and_then(|fmt| {
            let opts = AudioOptions {
                format: fmt,
                bitrate: bitrate.or_else(|| Some("192k".to_string())),
                sample_rate,
                channels,
                encoder,
            };
            video_to_audio(&input, &output, &opts).map(|final_path| {
                println!("Extracted audio: {}", final_path.display());
            })
        }),
    };

    if let Err(err) = result {
        let _ = writeln!(std::io::stderr());
        eprintln!("Error: {err}");
        std::process::exit(1);
    } else {
        render_progress(100, "Done", started.elapsed().as_millis());
    }
}
