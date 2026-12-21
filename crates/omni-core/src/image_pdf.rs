use crate::pdf_writer::{write_image_pdf_with_layout, ImagePdfLayout, PdfImagePage};
use crate::{OmniError, Result};
use std::path::{Path, PathBuf};

pub fn images_to_pdf(inputs: &[PathBuf], output: &Path) -> Result<()> {
    images_to_pdf_with_layout(inputs, output, ImagePdfLayout::default())
}

pub fn images_to_pdf_with_layout(
    inputs: &[PathBuf],
    output: &Path,
    layout: ImagePdfLayout,
) -> Result<()> {
    if inputs.is_empty() {
        return Err(OmniError::InvalidInput(
            "At least one input image is required".to_string(),
        ));
    }

    let mut pages = Vec::with_capacity(inputs.len());
    for path in inputs {
        let img = image::open(path)?;
        let rgb = img.to_rgb8();
        let (width_px, height_px) = rgb.dimensions();
        pages.push(PdfImagePage {
            width_px,
            height_px,
            rgb_bytes: rgb.into_raw(),
        });
    }

    let pdf_bytes = write_image_pdf_with_layout(&pages, layout)?;
    std::fs::write(output, pdf_bytes)?;
    Ok(())
}

pub fn convert_image(input: &Path, output: &Path) -> Result<()> {
    let img = image::open(input)?;
    img.save(output)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    #[test]
    fn converts_png_to_pdf() {
        let tmp = std::env::temp_dir();
        let png_path = tmp.join("omni_test_sample.png");
        let pdf_path = tmp.join("omni_test_sample.pdf");

        let mut img = RgbImage::new(16, 16);
        for p in img.pixels_mut() {
            *p = Rgb([40, 120, 220]);
        }
        img.save(&png_path).expect("failed to save test png");

        images_to_pdf(&[png_path.clone()], &pdf_path).expect("img2pdf failed");
        let bytes = std::fs::read(&pdf_path).expect("failed to read output pdf");
        assert!(bytes.starts_with(b"%PDF-1.4"));

        let _ = std::fs::remove_file(png_path);
        let _ = std::fs::remove_file(pdf_path);
    }
}
