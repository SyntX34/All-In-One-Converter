use crate::{OmniError, Result};
use serde::Serialize;
use std::ffi::CStr;
use std::os::raw::c_char;
use std::path::Path;

#[repr(C)]
struct OmniFileAnalysisC {
    format: [c_char; 32],
    mime: [c_char; 64],
    size_bytes: u64,
    is_valid_header: u8,
    is_truncated: u8,
    recoverable: u8,
    entropy: f64,
}

#[repr(C)]
struct OmniExifInfoC {
    has_exif: u8,
    has_gps: u8,
    camera_make: [c_char; 64],
    camera_model: [c_char; 64],
    software: [c_char; 64],
    date_taken: [c_char; 32],
    gps_lat: f64,
    gps_lon: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExifInfo {
    pub has_exif: bool,
    pub has_gps: bool,
    pub camera_make: String,
    pub camera_model: String,
    pub software: String,
    pub date_taken: String,
    pub gps_lat: f64,
    pub gps_lon: f64,
}

#[repr(C)]
pub struct OmniIcoFrameC {
    pub dimension: u32,
    pub png_data: *const u8,
    pub png_len: usize,
}

extern "C" {
    fn omni_analyze_buffer(data: *const u8, len: usize, out: *mut OmniFileAnalysisC) -> i32;
    fn omni_recover_jpeg(
        data: *const u8,
        len: usize,
        out_buf: *mut u8,
        out_cap: usize,
        out_len: *mut usize,
    ) -> i32;
    fn omni_base64_encode(
        data: *const u8,
        len: usize,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32;
    fn omni_rgba_to_svg_vector(
        rgba: *const u8,
        width: u32,
        height: u32,
        color_step: u8,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32;
    fn omni_build_ico(
        frames: *const OmniIcoFrameC,
        frame_count: usize,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32;
    fn omni_free_buffer(ptr: *mut u8);
    fn omni_crc32(data: *const u8, len: usize) -> u32;
    fn omni_sha256_hex(data: *const u8, len: usize, out_hex: *mut c_char) -> i32;
    fn omni_rgba_grayscale(rgba: *mut u8, width: u32, height: u32) -> i32;
    fn omni_rgba_invert(rgba: *mut u8, width: u32, height: u32) -> i32;
    fn omni_rgba_sepia(rgba: *mut u8, width: u32, height: u32) -> i32;
    fn omni_rgba_flip_horizontal(rgba: *mut u8, width: u32, height: u32) -> i32;
    fn omni_doc_clean_background(
        rgba: *mut u8,
        width: u32,
        height: u32,
        window_radius: i32,
        sensitivity: f32,
        invert_output: u8,
    ) -> i32;
    fn omni_doc_whiten_soft(
        rgba: *mut u8,
        width: u32,
        height: u32,
        window_radius: i32,
        invert_output: u8,
    ) -> i32;
    fn omni_find_tool(
        tool_name: *const c_char,
        exe_dir: *const c_char,
        out_path: *mut c_char,
        out_cap: usize,
    ) -> i32;
    fn omni_rgba_color_edit(
        rgba: *mut u8,
        width: u32,
        height: u32,
        brightness: f32,
        contrast: f32,
        saturation: f32,
        warmth: f32,
    ) -> i32;
    fn omni_rgba_upscale_boost(
        src_rgba: *const u8,
        src_w: u32,
        src_h: u32,
        scale_factor: u32,
        sharpen_amount: f32,
        out_ptr: *mut *mut u8,
        out_w: *mut u32,
        out_h: *mut u32,
    ) -> i32;
    fn omni_hex_encode(
        data: *const u8,
        len: usize,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32;
    fn omni_bytes_to_binary(
        data: *const u8,
        len: usize,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32;
    fn omni_parse_jpeg_exif(data: *const u8, len: usize, out: *mut OmniExifInfoC) -> i32;
    fn omni_strip_jpeg_metadata(
        data: *const u8,
        len: usize,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32;
}

#[derive(Debug, Clone, Serialize)]
pub struct FileAnalysis {
    pub format: String,
    pub mime: String,
    pub size_bytes: u64,
    pub is_valid_header: bool,
    pub is_truncated: bool,
    pub recoverable: bool,
    pub entropy: f64,
}

fn c_char_array_to_string(buf: &[c_char]) -> String {
    /* SAFETY: The C++ routine always null-terminates strings within the fixed buffer. */
    unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

pub fn analyze_bytes(data: &[u8]) -> Result<FileAnalysis> {
    let mut raw = OmniFileAnalysisC {
        format: [0; 32],
        mime: [0; 64],
        size_bytes: 0,
        is_valid_header: 0,
        is_truncated: 0,
        recoverable: 0,
        entropy: 0.0,
    };

    let rc = unsafe { omni_analyze_buffer(data.as_ptr(), data.len(), &mut raw) };
    if rc != 0 {
        return Err(OmniError::Native(format!(
            "omni_analyze_buffer failed with code {rc}"
        )));
    }

    Ok(FileAnalysis {
        format: c_char_array_to_string(&raw.format),
        mime: c_char_array_to_string(&raw.mime),
        size_bytes: raw.size_bytes,
        is_valid_header: raw.is_valid_header != 0,
        is_truncated: raw.is_truncated != 0,
        recoverable: raw.recoverable != 0,
        entropy: (raw.entropy * 1000.0).round() / 1000.0,
    })
}

pub fn analyze_file(path: &Path) -> Result<FileAnalysis> {
    let bytes = std::fs::read(path)?;
    analyze_bytes(&bytes)
}

pub fn recover_jpeg_bytes(data: &[u8]) -> Result<Vec<u8>> {
    let mut out = vec![0u8; data.len() + 2];
    let mut out_len: usize = 0;

    let rc = unsafe {
        omni_recover_jpeg(
            data.as_ptr(),
            data.len(),
            out.as_mut_ptr(),
            out.len(),
            &mut out_len,
        )
    };

    if rc != 0 {
        return Err(OmniError::Native(format!(
            "omni_recover_jpeg failed with code {rc}"
        )));
    }

    out.truncate(out_len);
    Ok(out)
}

/* Safely copies a C++-allocated buffer into a Rust Vec and frees the C++ allocation. */
unsafe fn take_native_buffer(ptr: *mut u8, len: usize) -> Vec<u8> {
    let slice = std::slice::from_raw_parts(ptr, len);
    let owned = slice.to_vec();
    omni_free_buffer(ptr);
    owned
}

pub fn base64_encode_native(data: &[u8]) -> Result<String> {
    let mut ptr: *mut u8 = std::ptr::null_mut();
    let mut len: usize = 0;
    let rc = unsafe { omni_base64_encode(data.as_ptr(), data.len(), &mut ptr, &mut len) };
    if rc != 0 || ptr.is_null() {
        return Err(OmniError::Native(format!(
            "omni_base64_encode failed with code {rc}"
        )));
    }
    let bytes = unsafe { take_native_buffer(ptr, len) };
    String::from_utf8(bytes).map_err(|e| OmniError::Native(e.to_string()))
}

pub fn rgba_to_svg_native(
    rgba: &[u8],
    width: u32,
    height: u32,
    color_step: u8,
) -> Result<String> {
    let mut ptr: *mut u8 = std::ptr::null_mut();
    let mut len: usize = 0;
    let rc = unsafe {
        omni_rgba_to_svg_vector(rgba.as_ptr(), width, height, color_step, &mut ptr, &mut len)
    };
    if rc != 0 || ptr.is_null() {
        return Err(OmniError::Native(format!(
            "omni_rgba_to_svg_vector failed with code {rc}"
        )));
    }
    let bytes = unsafe { take_native_buffer(ptr, len) };
    String::from_utf8(bytes).map_err(|e| OmniError::Native(e.to_string()))
}

pub fn build_ico_native(frames: &[(u32, Vec<u8>)]) -> Result<Vec<u8>> {
    let c_frames: Vec<OmniIcoFrameC> = frames
        .iter()
        .map(|(dim, buf)| OmniIcoFrameC {
            dimension: *dim,
            png_data: buf.as_ptr(),
            png_len: buf.len(),
        })
        .collect();

    let mut ptr: *mut u8 = std::ptr::null_mut();
    let mut len: usize = 0;
    let rc = unsafe { omni_build_ico(c_frames.as_ptr(), c_frames.len(), &mut ptr, &mut len) };
    if rc != 0 || ptr.is_null() {
        return Err(OmniError::Native(format!(
            "omni_build_ico failed with code {rc}"
        )));
    }
    Ok(unsafe { take_native_buffer(ptr, len) })
}

pub fn crc32_native(data: &[u8]) -> u32 {
    unsafe { omni_crc32(data.as_ptr(), data.len()) }
}

pub fn sha256_hex_native(data: &[u8]) -> Result<String> {
    let mut hex_buf = [0 as c_char; 65];
    let rc = unsafe { omni_sha256_hex(data.as_ptr(), data.len(), hex_buf.as_mut_ptr()) };
    if rc != 0 {
        return Err(OmniError::Native(format!(
            "omni_sha256_hex failed with code {rc}"
        )));
    }
    Ok(c_char_array_to_string(&hex_buf))
}

pub fn rgba_grayscale_native(rgba: &mut [u8], width: u32, height: u32) -> Result<()> {
    let rc = unsafe { omni_rgba_grayscale(rgba.as_mut_ptr(), width, height) };
    if rc != 0 {
        return Err(OmniError::Native(format!("omni_rgba_grayscale failed: {rc}")));
    }
    Ok(())
}

pub fn rgba_sepia_native(rgba: &mut [u8], width: u32, height: u32) -> Result<()> {
    let rc = unsafe { omni_rgba_sepia(rgba.as_mut_ptr(), width, height) };
    if rc != 0 {
        return Err(OmniError::Native(format!("omni_rgba_sepia failed: {rc}")));
    }
    Ok(())
}

pub fn rgba_flip_horizontal_native(rgba: &mut [u8], width: u32, height: u32) -> Result<()> {
    let rc = unsafe { omni_rgba_flip_horizontal(rgba.as_mut_ptr(), width, height) };
    if rc != 0 {
        return Err(OmniError::Native(format!(
            "omni_rgba_flip_horizontal failed: {rc}"
        )));
    }
    Ok(())
}

pub fn rgba_invert_native(rgba: &mut [u8], width: u32, height: u32) -> Result<()> {
    let rc = unsafe { omni_rgba_invert(rgba.as_mut_ptr(), width, height) };
    if rc != 0 {
        return Err(OmniError::Native(format!("omni_rgba_invert failed: {rc}")));
    }
    Ok(())
}

pub fn doc_clean_background_native(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    window_radius: i32,
    sensitivity: f32,
    invert_output: bool,
) -> Result<()> {
    let rc = unsafe {
        omni_doc_clean_background(
            rgba.as_mut_ptr(),
            width,
            height,
            window_radius,
            sensitivity,
            u8::from(invert_output),
        )
    };
    if rc != 0 {
        return Err(OmniError::Native(format!(
            "omni_doc_clean_background failed: {rc}"
        )));
    }
    Ok(())
}

pub fn doc_whiten_soft_native(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    window_radius: i32,
    invert_output: bool,
) -> Result<()> {
    let rc = unsafe {
        omni_doc_whiten_soft(
            rgba.as_mut_ptr(),
            width,
            height,
            window_radius,
            u8::from(invert_output),
        )
    };
    if rc != 0 {
        return Err(OmniError::Native(format!(
            "omni_doc_whiten_soft failed: {rc}"
        )));
    }
    Ok(())
}

/* Resolves soffice, ffmpeg, or tesseract via the C++20 native tool locator. */
pub fn find_tool_native(tool_name: &str) -> Option<std::path::PathBuf> {
    let c_name = std::ffi::CString::new(tool_name).ok()?;
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let c_dir = std::ffi::CString::new(exe_dir).ok()?;

    let mut buf = [0 as c_char; 1024];
    let rc = unsafe { omni_find_tool(c_name.as_ptr(), c_dir.as_ptr(), buf.as_mut_ptr(), buf.len()) };
    if rc == 0 {
        let found = c_char_array_to_string(&buf);
        if !found.is_empty() {
            return Some(std::path::PathBuf::from(found));
        }
    }
    None
}

pub fn rgba_color_edit_native(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    brightness: f32,
    contrast: f32,
    saturation: f32,
    warmth: f32,
) -> Result<()> {
    let rc = unsafe {
        omni_rgba_color_edit(
            rgba.as_mut_ptr(),
            width,
            height,
            brightness,
            contrast,
            saturation,
            warmth,
        )
    };
    if rc != 0 {
        return Err(OmniError::Native(format!("omni_rgba_color_edit failed: {rc}")));
    }
    Ok(())
}

pub fn rgba_upscale_boost_native(
    src_rgba: &[u8],
    src_w: u32,
    src_h: u32,
    scale_factor: u32,
    sharpen_amount: f32,
) -> Result<(Vec<u8>, u32, u32)> {
    let mut ptr: *mut u8 = std::ptr::null_mut();
    let mut out_w: u32 = 0;
    let mut out_h: u32 = 0;
    let rc = unsafe {
        omni_rgba_upscale_boost(
            src_rgba.as_ptr(),
            src_w,
            src_h,
            scale_factor,
            sharpen_amount,
            &mut ptr,
            &mut out_w,
            &mut out_h,
        )
    };
    if rc != 0 || ptr.is_null() {
        return Err(OmniError::Native(format!(
            "omni_rgba_upscale_boost failed: {rc}"
        )));
    }
    let len = (out_w as usize) * (out_h as usize) * 4;
    Ok((unsafe { take_native_buffer(ptr, len) }, out_w, out_h))
}

pub fn hex_encode_native(data: &[u8]) -> Result<String> {
    let mut ptr: *mut u8 = std::ptr::null_mut();
    let mut len: usize = 0;
    let rc = unsafe { omni_hex_encode(data.as_ptr(), data.len(), &mut ptr, &mut len) };
    if rc != 0 || ptr.is_null() {
        return Err(OmniError::Native(format!("omni_hex_encode failed: {rc}")));
    }
    let bytes = unsafe { take_native_buffer(ptr, len) };
    String::from_utf8(bytes).map_err(|e| OmniError::Native(e.to_string()))
}

pub fn bytes_to_binary_native(data: &[u8]) -> Result<String> {
    let mut ptr: *mut u8 = std::ptr::null_mut();
    let mut len: usize = 0;
    let rc = unsafe { omni_bytes_to_binary(data.as_ptr(), data.len(), &mut ptr, &mut len) };
    if rc != 0 || ptr.is_null() {
        return Err(OmniError::Native(format!("omni_bytes_to_binary failed: {rc}")));
    }
    let bytes = unsafe { take_native_buffer(ptr, len) };
    String::from_utf8(bytes).map_err(|e| OmniError::Native(e.to_string()))
}

pub fn parse_jpeg_exif_native(data: &[u8]) -> Result<ExifInfo> {
    let mut raw = OmniExifInfoC {
        has_exif: 0,
        has_gps: 0,
        camera_make: [0; 64],
        camera_model: [0; 64],
        software: [0; 64],
        date_taken: [0; 32],
        gps_lat: 0.0,
        gps_lon: 0.0,
    };
    let rc = unsafe { omni_parse_jpeg_exif(data.as_ptr(), data.len(), &mut raw) };
    if rc != 0 {
        return Err(OmniError::Native(format!("omni_parse_jpeg_exif failed: {rc}")));
    }
    Ok(ExifInfo {
        has_exif: raw.has_exif != 0,
        has_gps: raw.has_gps != 0,
        camera_make: c_char_array_to_string(&raw.camera_make),
        camera_model: c_char_array_to_string(&raw.camera_model),
        software: c_char_array_to_string(&raw.software),
        date_taken: c_char_array_to_string(&raw.date_taken),
        gps_lat: raw.gps_lat,
        gps_lon: raw.gps_lon,
    })
}

pub fn strip_jpeg_metadata_native(data: &[u8]) -> Result<Vec<u8>> {
    let mut ptr: *mut u8 = std::ptr::null_mut();
    let mut len: usize = 0;
    let rc = unsafe { omni_strip_jpeg_metadata(data.as_ptr(), data.len(), &mut ptr, &mut len) };
    if rc != 0 || ptr.is_null() {
        return Err(OmniError::Native(format!(
            "omni_strip_jpeg_metadata failed: {rc}"
        )));
    }
    Ok(unsafe { take_native_buffer(ptr, len) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_and_recovers_truncated_jpeg() {
        let truncated = [0xFFu8, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        let info = analyze_bytes(&truncated).expect("analysis should succeed");
        assert_eq!(info.format, "jpeg");
        assert!(info.is_valid_header);
        assert!(info.is_truncated);
        assert!(info.recoverable);

        let recovered = recover_jpeg_bytes(&truncated).expect("recovery should succeed");
        assert_eq!(&recovered[recovered.len() - 2..], &[0xFF, 0xD9]);
    }
}
