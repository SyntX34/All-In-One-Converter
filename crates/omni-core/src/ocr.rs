use crate::image_pdf::images_to_pdf_with_layout;
use crate::native::{doc_clean_background_native, doc_whiten_soft_native, rgba_invert_native};
use crate::pdf_writer::{FitMode, ImagePdfLayout, PageSize};
use crate::{OmniError, Result};
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DocCleanMode {
    BwPrint,
    SoftWhiten,
    InvertOnly,
}

impl DocCleanMode {
    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "soft" | "softwhiten" | "color" => Self::SoftWhiten,
            "invert" | "invertonly" => Self::InvertOnly,
            _ => Self::BwPrint,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocScanOptions {
    pub mode: DocCleanMode,
    pub window_radius: i32,
    pub sensitivity: f32,
    pub invert: bool,
    pub export_a4_pdf: bool,
}

impl Default for DocScanOptions {
    fn default() -> Self {
        Self {
            mode: DocCleanMode::BwPrint,
            window_radius: 24,
            sensitivity: 0.14,
            invert: false,
            export_a4_pdf: false,
        }
    }
}

/* Cleans paper shadows/background in C++20 and saves as an image or print-ready A4 PDF. */
pub fn clean_document_image(input: &Path, output: &Path, opts: &DocScanOptions) -> Result<()> {
    let img = image::open(input)?;
    let mut rgba: RgbaImage = img.to_rgba8();
    let (w, h) = rgba.dimensions();

    match opts.mode {
        DocCleanMode::BwPrint => {
            doc_clean_background_native(
                rgba.as_mut(),
                w,
                h,
                opts.window_radius,
                opts.sensitivity,
                opts.invert,
            )?;
        }
        DocCleanMode::SoftWhiten => {
            doc_whiten_soft_native(rgba.as_mut(), w, h, opts.window_radius, opts.invert)?;
        }
        DocCleanMode::InvertOnly => {
            rgba_invert_native(rgba.as_mut(), w, h)?;
        }
    }

    let is_pdf = opts.export_a4_pdf
        || output
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("pdf"))
            .unwrap_or(false);

    if is_pdf {
        let tmp_png = std::env::temp_dir().join("omni_doc_scan_clean.png");
        rgba.save(&tmp_png)?;
        let layout = ImagePdfLayout {
            page_size: PageSize::A4,
            fit_mode: FitMode::Contain,
            landscape: w > h,
            margin_pt: 18.0,
        };
        let res = images_to_pdf_with_layout(&[tmp_png.clone()], output, layout);
        let _ = std::fs::remove_file(tmp_png);
        res
    } else {
        rgba.save(output)?;
        Ok(())
    }
}

/* Resolves Tesseract binary from PATH or standard Windows install directories. */
fn find_tesseract_binary() -> Option<std::path::PathBuf> {
    if Command::new("tesseract").arg("--version").output().map(|o| o.status.success()).unwrap_or(false) {
        return Some(std::path::PathBuf::from("tesseract"));
    }
    #[cfg(target_os = "windows")]
    {
        let mut candidates = vec![
            std::path::PathBuf::from(r"C:\Program Files\Tesseract-OCR\tesseract.exe"),
            std::path::PathBuf::from(r"C:\Program Files (x86)\Tesseract-OCR\tesseract.exe"),
        ];
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            candidates.push(
                std::path::PathBuf::from(local)
                    .join("Programs")
                    .join("Tesseract-OCR")
                    .join("tesseract.exe"),
            );
        }
        for c in candidates {
            if c.exists() {
                return Some(c);
            }
        }
    }
    None
}

/* Built-in Windows 10/11 WinRT OCR fallback when Tesseract is not installed. */
#[cfg(target_os = "windows")]
fn windows_builtin_ocr(image_path: &Path) -> Result<String> {
    let abs = std::fs::canonicalize(image_path).unwrap_or_else(|_| image_path.to_path_buf());
    let path_str = abs.to_string_lossy().replace('\'', "''");
    let script = format!(
        "Add-Type -AssemblyName System.Runtime.WindowsRuntime; \
         $null = [Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime]; \
         $null = [Windows.Graphics.Imaging.BitmapDecoder,Windows.Graphics.Imaging,ContentType=WindowsRuntime]; \
         $null = [Windows.Media.Ocr.OcrEngine,Windows.Foundation,ContentType=WindowsRuntime]; \
         function Await($op, $t) {{ \
           $m = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {{ $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' }} | Select-Object -First 1; \
           $task = $m.MakeGenericMethod($t).Invoke($null, @($op)); \
           $task.Wait(); return $task.Result; \
         }}; \
         $file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync('{path_str}')) ([Windows.Storage.StorageFile]); \
         $stream = Await ($file.OpenAsync([Windows.Storage.FileAccessMode]::Read)) ([Windows.Storage.Streams.IRandomAccessStream]); \
         $dec = Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder]); \
         $bmp = Await ($dec.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap]); \
         $eng = [Windows.Media.Ocr.OcrEngine]::TryCreateFromUserProfileLanguages(); \
         $res = Await ($eng.RecognizeAsync($bmp)) ([Windows.Media.Ocr.OcrResult]); \
         Write-Output $res.Text"
    );

    let out = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .output()
        .map_err(|e| OmniError::ExternalTool(format!("Windows OCR invocation failed: {e}")))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(OmniError::ExternalTool(format!(
            "Windows built-in OCR failed (install Tesseract for 100+ languages): {stderr}"
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/* Extracts text from an image using Tesseract OCR (if installed) or Windows built-in WinRT OCR. */
pub fn extract_text_from_image(input: &Path, lang: &str, preprocess: bool) -> Result<String> {
    let mut cleanup_tmp = None;
    let target = if preprocess {
        let tmp_png = std::env::temp_dir().join("omni_ocr_precleaned.png");
        clean_document_image(
            input,
            &tmp_png,
            &DocScanOptions {
                mode: DocCleanMode::BwPrint,
                window_radius: 24,
                sensitivity: 0.12,
                invert: false,
                export_a4_pdf: false,
            },
        )?;
        cleanup_tmp = Some(tmp_png.clone());
        tmp_png
    } else {
        input.to_path_buf()
    };

    let result = if let Some(tess_bin) = find_tesseract_binary() {
        let lang_arg = if lang.trim().is_empty() { "eng" } else { lang.trim() };
        let out = Command::new(tess_bin)
            .arg(&target)
            .arg("stdout")
            .args(["-l", lang_arg, "--oem", "3", "--psm", "3"])
            .output()
            .map_err(|e| OmniError::ExternalTool(format!("Tesseract OCR error: {e}")))?;

        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            Err(OmniError::ExternalTool(format!(
                "Tesseract OCR error (language '{lang_arg}'): {stderr}"
            )))
        } else {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        }
    } else {
        #[cfg(target_os = "windows")]
        {
            windows_builtin_ocr(&target)
        }
        #[cfg(not(target_os = "windows"))]
        {
            Err(OmniError::ExternalTool(
                "Tesseract OCR not found. Install tesseract-ocr to extract text.".into(),
            ))
        }
    };

    if let Some(tmp) = cleanup_tmp {
        let _ = std::fs::remove_file(tmp);
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn cleans_shadowed_paper_to_pure_white_and_black_text() {
        let tmp = std::env::temp_dir();
        let src = tmp.join("omni_shadow_paper.png");
        let dst = tmp.join("omni_clean_paper.png");

        /* Simulate a dark-shadowed gray paper (130) with dark ink text (25) in center. */
        let mut img = RgbaImage::from_pixel(64, 64, Rgba([130, 130, 130, 255]));
        for y in 24..40 {
            for x in 20..44 {
                img.put_pixel(x, y, Rgba([25, 25, 25, 255]));
            }
        }
        img.save(&src).expect("save src");

        clean_document_image(&src, &dst, &DocScanOptions::default()).expect("clean failed");
        let cleaned = image::open(&dst).expect("open dst").to_rgba8();
        /* Corner background should now be pure white (255) for ink-free A4 printing. */
        assert_eq!(cleaned.get_pixel(2, 2)[0], 255);
        /* Center ink should remain pure black (0). */
        assert_eq!(cleaned.get_pixel(32, 32)[0], 0);

        let _ = std::fs::remove_file(src);
        let _ = std::fs::remove_file(dst);
    }
}
