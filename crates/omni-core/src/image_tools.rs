use crate::{OmniError, Result};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{ColorType, ImageEncoder};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::Path;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResizeQuality {
    Fast,
    Balanced,
    High,
}

impl ResizeQuality {
    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "fast" | "nearest" => Self::Fast,
            "balanced" | "triangle" => Self::Balanced,
            _ => Self::High,
        }
    }

    pub fn filter(self) -> FilterType {
        match self {
            Self::Fast => FilterType::Nearest,
            Self::Balanced => FilterType::Triangle,
            Self::High => FilterType::Lanczos3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IcoOptions {
    pub sizes: Vec<u32>,
    pub quality: ResizeQuality,
}

impl Default for IcoOptions {
    fn default() -> Self {
        Self {
            sizes: vec![16, 32, 48, 64, 128, 256],
            quality: ResizeQuality::High,
        }
    }
}

/* Builds a multi-resolution .ico file using PNG-encoded frames for each requested size. */
pub fn image_to_ico(input: &Path, output: &Path, opts: &IcoOptions) -> Result<()> {
    if opts.sizes.is_empty() {
        return Err(OmniError::InvalidInput(
            "At least one ICO size is required".to_string(),
        ));
    }

    let img = image::open(input)?;
    let filter = opts.quality.filter();

    let mut frames: Vec<(u32, Vec<u8>)> = Vec::with_capacity(opts.sizes.len());
    for &sz in &opts.sizes {
        let clamped = sz.clamp(16, 256);
        let resized = img.resize_exact(clamped, clamped, filter).to_rgba8();
        let mut png_buf = Vec::new();
        let encoder = PngEncoder::new(&mut png_buf);
        encoder.write_image(resized.as_raw(), clamped, clamped, ColorType::Rgba8.into())?;
        frames.push((clamped, png_buf));
    }

    let count = frames.len() as u16;
    let mut ico = Vec::new();
    /* ICONDIR header: reserved (0), type (1 = ICO), count */
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&count.to_le_bytes());

    let mut offset: u32 = 6 + (frames.len() as u32) * 16;
    for (sz, png_data) in &frames {
        let dim_byte: u8 = if *sz >= 256 { 0 } else { *sz as u8 };
        ico.push(dim_byte);
        ico.push(dim_byte);
        ico.push(0); /* color palette */
        ico.push(0); /* reserved */
        ico.extend_from_slice(&1u16.to_le_bytes()); /* color planes */
        ico.extend_from_slice(&32u16.to_le_bytes()); /* bits per pixel */
        ico.extend_from_slice(&(png_data.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += png_data.len() as u32;
    }

    for (_, png_data) in frames {
        ico.extend_from_slice(&png_data);
    }

    std::fs::write(output, ico)?;
    Ok(())
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SvgMode {
    Vector,
    Embed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SvgOptions {
    pub mode: SvgMode,
    pub max_width: u32,
    pub color_step: u8,
}

impl Default for SvgOptions {
    fn default() -> Self {
        Self {
            mode: SvgMode::Vector,
            max_width: 96,
            color_step: 16,
        }
    }
}

/* Converts an image into standalone SVG markup (vectorized RLE rects or embedded PNG). */
pub fn image_to_svg_code(input: &Path, opts: &SvgOptions) -> Result<String> {
    let img = image::open(input)?;
    match opts.mode {
        SvgMode::Embed => {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let mut png_buf = Vec::new();
            PngEncoder::new(&mut png_buf).write_image(
                rgba.as_raw(),
                w,
                h,
                ColorType::Rgba8.into(),
            )?;
            let b64 = crate::data_tools::encode_base64(&png_buf);
            Ok(format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\">\n  \
                 <image href=\"data:image/png;base64,{b64}\" width=\"{w}\" height=\"{h}\"/>\n\
                 </svg>\n"
            ))
        }
        SvgMode::Vector => {
            let max_w = opts.max_width.clamp(8, 256);
            let scaled = if img.width() > max_w {
                img.resize(max_w, max_w * 4, FilterType::Lanczos3)
            } else {
                img
            };
            let rgba = scaled.to_rgba8();
            let (w, h) = rgba.dimensions();
            let step = opts.color_step.max(1);

            let quant = |v: u8| -> u8 { ((v / step) * step).min(255) };

            let mut svg = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" shape-rendering=\"crispEdges\">\n"
            );

            for y in 0..h {
                let mut x = 0;
                while x < w {
                    let px = rgba.get_pixel(x, y);
                    if px[3] < 16 {
                        x += 1;
                        continue;
                    }
                    let (r, g, b, a) = (quant(px[0]), quant(px[1]), quant(px[2]), px[3]);
                    let mut run = 1u32;
                    while x + run < w {
                        let nx = rgba.get_pixel(x + run, y);
                        if nx[3] >= 16
                            && quant(nx[0]) == r
                            && quant(nx[1]) == g
                            && quant(nx[2]) == b
                            && (nx[3] as i16 - a as i16).abs() < 16
                        {
                            run += 1;
                        } else {
                            break;
                        }
                    }
                    if a < 250 {
                        let opacity = (a as f32) / 255.0;
                        svg.push_str(&format!(
                            "  <rect x=\"{x}\" y=\"{y}\" width=\"{run}\" height=\"1\" fill=\"#{r:02x}{g:02x}{b:02x}\" fill-opacity=\"{opacity:.2}\"/>\n"
                        ));
                    } else {
                        svg.push_str(&format!(
                            "  <rect x=\"{x}\" y=\"{y}\" width=\"{run}\" height=\"1\" fill=\"#{r:02x}{g:02x}{b:02x}\"/>\n"
                        ));
                    }
                    x += run;
                }
            }

            svg.push_str("</svg>\n");
            Ok(svg)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageTransformOptions {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub quality: u8,
    pub grayscale: bool,
    pub rotate_deg: u16,
}

impl Default for ImageTransformOptions {
    fn default() -> Self {
        Self {
            width: None,
            height: None,
            quality: 85,
            grayscale: false,
            rotate_deg: 0,
        }
    }
}

/* Resizes, rotates, grayscales, and re-encodes an image with quality control. */
pub fn transform_image(input: &Path, output: &Path, opts: &ImageTransformOptions) -> Result<()> {
    let mut img = image::open(input)?;

    img = match opts.rotate_deg % 360 {
        90 => img.rotate90(),
        180 => img.rotate180(),
        270 => img.rotate270(),
        _ => img,
    };

    if opts.width.is_some() || opts.height.is_some() {
        let w = opts.width.unwrap_or(img.width());
        let h = opts.height.unwrap_or(img.height());
        img = img.resize(w, h, FilterType::Lanczos3);
    }

    if opts.grayscale {
        img = img.grayscale();
    }

    let ext = output
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ext == "jpg" || ext == "jpeg" {
        let rgb = img.to_rgb8();
        let mut buf = Cursor::new(Vec::new());
        let mut enc = JpegEncoder::new_with_quality(&mut buf, opts.quality.clamp(1, 100));
        enc.encode(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            ColorType::Rgb8.into(),
        )?;
        std::fs::write(output, buf.into_inner())?;
    } else {
        img.save(output)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    #[test]
    fn generates_multi_size_ico_and_svg() {
        let tmp = std::env::temp_dir();
        let png_path = tmp.join("omni_ico_src.png");
        let ico_path = tmp.join("omni_ico_out.ico");

        let mut img = RgbImage::new(32, 32);
        for p in img.pixels_mut() {
            *p = Rgb([20, 180, 100]);
        }
        img.save(&png_path).expect("save png");

        image_to_ico(&png_path, &ico_path, &IcoOptions::default()).expect("ico failed");
        let ico_bytes = std::fs::read(&ico_path).expect("read ico");
        assert_eq!(&ico_bytes[0..4], &[0, 0, 1, 0]);

        let svg = image_to_svg_code(&png_path, &SvgOptions::default()).expect("svg failed");
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("<rect "));

        let _ = std::fs::remove_file(png_path);
        let _ = std::fs::remove_file(ico_path);
    }
}
