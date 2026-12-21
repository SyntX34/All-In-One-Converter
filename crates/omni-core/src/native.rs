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

extern "C" {
    fn omni_analyze_buffer(data: *const u8, len: usize, out: *mut OmniFileAnalysisC) -> i32;
    fn omni_recover_jpeg(
        data: *const u8,
        len: usize,
        out_buf: *mut u8,
        out_cap: usize,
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
