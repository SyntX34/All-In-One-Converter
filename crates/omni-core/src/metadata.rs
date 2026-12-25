use crate::archive_tools::compute_file_checksums;
use crate::native::{analyze_bytes, parse_jpeg_exif_native, strip_jpeg_metadata_native, ExifInfo};
use crate::pdf_tools::pdf_info;
use crate::Result;
use serde::Serialize;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize)]
pub struct DeepFileDetails {
    pub file_name: String,
    pub format: String,
    pub mime: String,
    pub size_bytes: u64,
    pub size_human: String,
    pub created_unix: Option<u64>,
    pub modified_unix: Option<u64>,
    pub entropy: f64,
    pub sha256: String,
    pub crc32: String,
    pub dimensions: Option<String>,
    pub color_depth: Option<String>,
    pub bitmap_size_human: Option<String>,
    pub exif: Option<ExifInfo>,
    pub pdf_summary: Option<String>,
}

fn format_bytes(b: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    let f = b as f64;
    if f >= MB {
        format!("{:.2} MB ({b} bytes)", f / MB)
    } else if f >= KB {
        format!("{:.2} KB ({b} bytes)", f / KB)
    } else {
        format!("{b} bytes")
    }
}

fn to_unix(t: std::io::Result<SystemTime>) -> Option<u64> {
    t.ok()
        .and_then(|st| st.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
}

/* Collects comprehensive file metadata: OS timestamps, C++20 magic/EXIF/GPS/hashes, image bitmap, and PDF info. */
pub fn inspect_deep_file_details(path: &Path) -> Result<DeepFileDetails> {
    let meta = std::fs::metadata(path)?;
    let bytes = std::fs::read(path)?;
    let analysis = analyze_bytes(&bytes)?;
    let sums = compute_file_checksums(path)?;

    let mut dimensions = None;
    let mut color_depth = None;
    let mut bitmap_size_human = None;
    let mut exif = None;
    let mut pdf_summary = None;

    if analysis.mime.starts_with("image/") {
        if let Ok(img) = image::load_from_memory(&bytes) {
            let w = img.width();
            let h = img.height();
            let mp = (w as f64 * h as f64) / 1_000_000.0;
            dimensions = Some(format!("{w} x {h} px ({mp:.2} MP)"));
            let ct = img.color();
            color_depth = Some(format!("{ct:?} ({} bpp)", ct.bits_per_pixel()));
            let raw_bitmap = (w as u64) * (h as u64) * (ct.bytes_per_pixel() as u64);
            bitmap_size_human = Some(format_bytes(raw_bitmap));
        }
        if analysis.format == "jpeg" {
            if let Ok(ex) = parse_jpeg_exif_native(&bytes) {
                if ex.has_exif {
                    exif = Some(ex);
                }
            }
        }
    } else if analysis.format == "pdf" {
        if let Ok(pi) = pdf_info(path) {
            pdf_summary = Some(format!("PDF {} • {} page(s)", pi.version, pi.page_count));
        }
    }

    Ok(DeepFileDetails {
        file_name: path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string(),
        format: analysis.format.to_uppercase(),
        mime: analysis.mime,
        size_bytes: meta.len(),
        size_human: format_bytes(meta.len()),
        created_unix: to_unix(meta.created()),
        modified_unix: to_unix(meta.modified()),
        entropy: analysis.entropy,
        sha256: sums.sha256_hex,
        crc32: sums.crc32_hex,
        dimensions,
        color_depth,
        bitmap_size_human,
        exif,
        pdf_summary,
    })
}

/* Strips EXIF/GPS/XMP metadata from a JPEG losslessly and saves atomically. */
pub fn strip_exif_file(input: &Path, output: &Path, create_backup: bool) -> Result<()> {
    let bytes = std::fs::read(input)?;
    let stripped = strip_jpeg_metadata_native(&bytes)?;
    crate::pdf_editor::safe_write_bytes(output, &stripped, create_backup)
}
