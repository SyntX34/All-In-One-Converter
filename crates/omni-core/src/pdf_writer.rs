use crate::Result;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::io::Write;

pub struct PdfImagePage {
    pub width_px: u32,
    pub height_px: u32,
    pub rgb_bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy)]
pub enum PageSize {
    Auto,
    A4,
    Letter,
}

impl PageSize {
    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "a4" => Self::A4,
            "letter" => Self::Letter,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum FitMode {
    Cover,
    Contain,
    Stretch,
}

impl FitMode {
    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "contain" | "fit" => Self::Contain,
            "stretch" => Self::Stretch,
            _ => Self::Cover,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ImagePdfLayout {
    pub page_size: PageSize,
    pub fit_mode: FitMode,
    pub landscape: bool,
    pub margin_pt: f32,
}

impl Default for ImagePdfLayout {
    fn default() -> Self {
        Self {
            page_size: PageSize::Auto,
            fit_mode: FitMode::Cover,
            landscape: false,
            margin_pt: 0.0,
        }
    }
}

fn escape_pdf_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_ascii() && !c.is_control() => out.push(c),
            _ => out.push(' '),
        }
    }
    out
}

/* Builds a valid PDF 1.4 document where each page contains one fitted RGB image. */
pub fn write_image_pdf(pages: &[PdfImagePage]) -> Result<Vec<u8>> {
    write_image_pdf_with_layout(pages, ImagePdfLayout::default())
}

pub fn write_image_pdf_with_layout(
    pages: &[PdfImagePage],
    layout: ImagePdfLayout,
) -> Result<Vec<u8>> {
    let mut pdf = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();

    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let push_obj = |pdf: &mut Vec<u8>, offsets: &mut Vec<usize>, id: usize, body: &[u8]| {
        offsets.push(pdf.len());
        let header = format!("{id} 0 obj\n");
        pdf.extend_from_slice(header.as_bytes());
        pdf.extend_from_slice(body);
        pdf.extend_from_slice(b"\nendobj\n");
    };

    /* Object 1: Catalog, Object 2: Pages */
    let page_count = pages.len();
    let mut page_ids = Vec::with_capacity(page_count);
    for idx in 0..page_count {
        page_ids.push(3 + idx * 3);
    }

    push_obj(
        &mut pdf,
        &mut offsets,
        1,
        b"<< /Type /Catalog /Pages 2 0 R >>",
    );

    let kids: String = page_ids
        .iter()
        .map(|id| format!("{id} 0 R"))
        .collect::<Vec<_>>()
        .join(" ");
    let pages_dict = format!("<< /Type /Pages /Kids [ {kids} ] /Count {page_count} >>");
    push_obj(&mut pdf, &mut offsets, 2, pages_dict.as_bytes());

    for (idx, page) in pages.iter().enumerate() {
        let page_id = 3 + idx * 3;
        let img_id = page_id + 1;
        let content_id = page_id + 2;

        /* Compute page box and centered fitted image placement. */
        let img_w = page.width_px as f32;
        let img_h = page.height_px as f32;
        let (mut page_w, mut page_h) = match layout.page_size {
            PageSize::Auto => (img_w, img_h),
            PageSize::A4 => (595.28, 841.89),
            PageSize::Letter => (612.0, 792.0),
        };
        if layout.landscape && page_w < page_h {
            std::mem::swap(&mut page_w, &mut page_h);
        }

        let margin = layout.margin_pt.max(0.0);
        let avail_w = (page_w - 2.0 * margin).max(1.0);
        let avail_h = (page_h - 2.0 * margin).max(1.0);
        let (draw_w, draw_h) = match layout.fit_mode {
            FitMode::Contain => {
                let scale = (avail_w / img_w).min(avail_h / img_h);
                (img_w * scale, img_h * scale)
            }
            FitMode::Cover => {
                let scale = (avail_w / img_w).max(avail_h / img_h);
                (img_w * scale, img_h * scale)
            }
            FitMode::Stretch => (avail_w, avail_h),
        };
        let offset_x = (page_w - draw_w) * 0.5;
        let offset_y = (page_h - draw_h) * 0.5;

        let page_dict = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w:.2} {page_h:.2}] \
             /Resources << /XObject << /Im0 {img_id} 0 R >> >> \
             /Contents {content_id} 0 R >>"
        );
        push_obj(&mut pdf, &mut offsets, page_id, page_dict.as_bytes());

        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&page.rgb_bytes)?;
        let compressed = encoder.finish()?;

        let mut img_obj = Vec::with_capacity(compressed.len() + 160);
        write!(
            &mut img_obj,
            "<< /Type /XObject /Subtype /Image /Width {} /Height {} \
             /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
            page.width_px,
            page.height_px,
            compressed.len()
        )?;
        img_obj.extend_from_slice(&compressed);
        img_obj.extend_from_slice(b"\nendstream");
        push_obj(&mut pdf, &mut offsets, img_id, &img_obj);

        let stream = format!("q\n{draw_w:.2} 0 0 {draw_h:.2} {offset_x:.2} {offset_y:.2} cm\n/Im0 Do\nQ\n");
        let content_obj = format!(
            "<< /Length {} >>\nstream\n{}endstream",
            stream.len(),
            stream
        );
        push_obj(&mut pdf, &mut offsets, content_id, content_obj.as_bytes());
    }

    finalize_pdf(&mut pdf, &offsets);
    Ok(pdf)
}

/* Builds a clean multi-page A4 text PDF using built-in Helvetica font. */
pub fn write_text_pdf(lines: &[String]) -> Result<Vec<u8>> {
    let mut wrapped: Vec<String> = Vec::new();
    const MAX_CHARS: usize = 86;

    for raw_line in lines {
        if raw_line.is_empty() {
            wrapped.push(String::new());
            continue;
        }
        let mut current = String::new();
        for word in raw_line.split_whitespace() {
            if current.len() + word.len() + 1 > MAX_CHARS && !current.is_empty() {
                wrapped.push(current);
                current = word.to_string();
            } else {
                if !current.is_empty() {
                    current.push(' ');
                }
                current.push_str(word);
            }
        }
        if !current.is_empty() {
            wrapped.push(current);
        }
    }

    if wrapped.is_empty() {
        wrapped.push(String::new());
    }

    const LINES_PER_PAGE: usize = 48;
    let chunks: Vec<&[String]> = wrapped.chunks(LINES_PER_PAGE).collect();

    let mut pdf = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let push_obj = |pdf: &mut Vec<u8>, offsets: &mut Vec<usize>, id: usize, body: &[u8]| {
        offsets.push(pdf.len());
        let header = format!("{id} 0 obj\n");
        pdf.extend_from_slice(header.as_bytes());
        pdf.extend_from_slice(body);
        pdf.extend_from_slice(b"\nendobj\n");
    };

    /* 1: Catalog, 2: Pages, 3: Font */
    let mut page_ids = Vec::with_capacity(chunks.len());
    for idx in 0..chunks.len() {
        page_ids.push(4 + idx * 2);
    }

    push_obj(
        &mut pdf,
        &mut offsets,
        1,
        b"<< /Type /Catalog /Pages 2 0 R >>",
    );

    let kids = page_ids
        .iter()
        .map(|id| format!("{id} 0 R"))
        .collect::<Vec<_>>()
        .join(" ");
    let pages_dict = format!("<< /Type /Pages /Kids [ {kids} ] /Count {} >>", chunks.len());
    push_obj(&mut pdf, &mut offsets, 2, pages_dict.as_bytes());
    push_obj(
        &mut pdf,
        &mut offsets,
        3,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    );

    for (idx, chunk) in chunks.iter().enumerate() {
        let page_id = 4 + idx * 2;
        let content_id = page_id + 1;

        let page_dict = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595.28 841.89] \
             /Resources << /Font << /F1 3 0 R >> >> \
             /Contents {content_id} 0 R >>"
        );
        push_obj(&mut pdf, &mut offsets, page_id, page_dict.as_bytes());

        let mut stream = String::from("BT\n/F1 11 Tf\n50 790 Td\n15 TL\n");
        for line in *chunk {
            let escaped = escape_pdf_text(line);
            stream.push_str(&format!("({escaped}) Tj\nT*\n"));
        }
        stream.push_str("ET\n");

        let content_obj = format!(
            "<< /Length {} >>\nstream\n{}endstream",
            stream.len(),
            stream
        );
        push_obj(&mut pdf, &mut offsets, content_id, content_obj.as_bytes());
    }

    finalize_pdf(&mut pdf, &offsets);
    Ok(pdf)
}

fn finalize_pdf(pdf: &mut Vec<u8>, offsets: &[usize]) {
    let xref_pos = pdf.len();
    let total_objs = offsets.len() + 1;

    let _ = write!(pdf, "xref\n0 {total_objs}\n0000000000 65535 f \n");
    for off in offsets {
        let _ = write!(pdf, "{off:010} 00000 n \n");
    }
    let _ = write!(
        pdf,
        "trailer\n<< /Size {total_objs} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n"
    );
}
