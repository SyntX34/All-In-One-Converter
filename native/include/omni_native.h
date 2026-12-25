#pragma once

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct OmniFileAnalysis {
    char format[32];
    char mime[64];
    uint64_t size_bytes;
    uint8_t is_valid_header;
    uint8_t is_truncated;
    uint8_t recoverable;
    double entropy;
} OmniFileAnalysis;

typedef struct OmniIcoFrame {
    uint32_t dimension;
    const uint8_t* png_data;
    size_t png_len;
} OmniIcoFrame;

/* Inspects raw file bytes using magic signatures, trailer checks, and Shannon entropy. */
int omni_analyze_buffer(const uint8_t* data, size_t len, OmniFileAnalysis* out);

/* Repairs a JPEG stream by trimming trailing garbage or appending a missing EOI marker. */
int omni_recover_jpeg(
    const uint8_t* data,
    size_t len,
    uint8_t* out_buf,
    size_t out_cap,
    size_t* out_len
);

/* Encodes raw bytes to Base64 in C++20. Caller must free *out_ptr with omni_free_buffer. */
int omni_base64_encode(
    const uint8_t* data,
    size_t len,
    uint8_t** out_ptr,
    size_t* out_len
);

/* Converts RGBA pixels into run-length encoded SVG <rect> markup in C++20. */
int omni_rgba_to_svg_vector(
    const uint8_t* rgba,
    uint32_t width,
    uint32_t height,
    uint8_t color_step,
    uint8_t** out_ptr,
    size_t* out_len
);

/* Assembles a multi-resolution Windows .ico container from PNG frames in C++20. */
int omni_build_ico(
    const OmniIcoFrame* frames,
    size_t frame_count,
    uint8_t** out_ptr,
    size_t* out_len
);

/* Frees a buffer allocated by C++20 omni_* functions. */
void omni_free_buffer(uint8_t* ptr);

/* Computes IEEE 802.3 CRC32 checksum in C++20. */
uint32_t omni_crc32(const uint8_t* data, size_t len);

/* Computes FIPS 180-4 SHA-256 hex digest (64 hex chars + NUL) in C++20. */
int omni_sha256_hex(const uint8_t* data, size_t len, char out_hex[65]);

typedef struct OmniPdfImageFrame {
    uint32_t width_px;
    uint32_t height_px;
    const uint8_t* zlib_rgb_data;
    size_t zlib_rgb_len;
} OmniPdfImageFrame;

typedef struct OmniPdfLayout {
    uint8_t page_size; /* 0=Auto, 1=A4, 2=Letter, 3=Legal, 4=A5 */
    uint8_t fit_mode;  /* 0=Cover, 1=Contain, 2=Stretch */
    uint8_t landscape;
    float margin_pt;
} OmniPdfLayout;

/* Builds a PDF 1.4 document from zlib-compressed RGB image frames in C++20. */
int omni_build_image_pdf(
    const OmniPdfImageFrame* frames,
    size_t frame_count,
    const OmniPdfLayout* layout,
    uint8_t** out_ptr,
    size_t* out_len
);

/* Builds a multi-page A4 text PDF in C++20. */
int omni_build_text_pdf(
    const char* utf8_text,
    size_t text_len,
    uint8_t** out_ptr,
    size_t* out_len
);

/* In-place C++20 RGBA pixel operations. */
int omni_rgba_grayscale(uint8_t* rgba, uint32_t width, uint32_t height);
int omni_rgba_invert(uint8_t* rgba, uint32_t width, uint32_t height);
int omni_rgba_sepia(uint8_t* rgba, uint32_t width, uint32_t height);
int omni_rgba_brightness_contrast(
    uint8_t* rgba,
    uint32_t width,
    uint32_t height,
    float brightness,
    float contrast
);
int omni_rgba_flip_horizontal(uint8_t* rgba, uint32_t width, uint32_t height);

/* Converts Markdown to styled HTML and encodes bytes to lowercase hex in C++20. */
int omni_markdown_to_html(
    const char* md_text,
    size_t md_len,
    const char* title,
    uint8_t** out_ptr,
    size_t* out_len
);
int omni_hex_encode(
    const uint8_t* data,
    size_t len,
    uint8_t** out_ptr,
    size_t* out_len
);

/* Paper document shadow/background removal in C++20 using integral-image adaptive thresholding. */
int omni_doc_clean_background(
    uint8_t* rgba,
    uint32_t width,
    uint32_t height,
    int window_radius,
    float sensitivity,
    uint8_t invert_output
);

/* Soft paper whitening in C++20: removes gray shadows while preserving colored ink/stamps. */
int omni_doc_whiten_soft(
    uint8_t* rgba,
    uint32_t width,
    uint32_t height,
    int window_radius,
    uint8_t invert_output
);

/* Resolves external/bundled tools (soffice, ffmpeg, tesseract) in C++20. Returns 0 if found. */
int omni_find_tool(
    const char* tool_name,
    const char* exe_dir,
    char* out_path,
    size_t out_cap
);

/* C++20 color/tone editor: brightness, contrast, saturation, warmth. */
int omni_rgba_color_edit(
    uint8_t* rgba,
    uint32_t width,
    uint32_t height,
    float brightness,
    float contrast,
    float saturation,
    float warmth
);

/* C++20 image quality booster: Catmull-Rom bicubic upscale + unsharp mask sharpening. */
int omni_rgba_upscale_boost(
    const uint8_t* src_rgba,
    uint32_t src_w,
    uint32_t src_h,
    uint32_t scale_factor,
    float sharpen_amount,
    uint8_t** out_ptr,
    uint32_t* out_w,
    uint32_t* out_h
);

/* C++20 raw bytes to 8-bit binary text extractor. */
int omni_bytes_to_binary(
    const uint8_t* data,
    size_t len,
    uint8_t** out_ptr,
    size_t* out_len
);

typedef struct OmniExifInfo {
    uint8_t has_exif;
    uint8_t has_gps;
    char camera_make[64];
    char camera_model[64];
    char software[64];
    char date_taken[32];
    double gps_lat;
    double gps_lon;
} OmniExifInfo;

/* Parses JPEG EXIF device/date/GPS metadata in C++20. */
int omni_parse_jpeg_exif(const uint8_t* data, size_t len, OmniExifInfo* out);

/* Losslessly strips EXIF/GPS/XMP/Comment segments from a JPEG in C++20. */
int omni_strip_jpeg_metadata(
    const uint8_t* data,
    size_t len,
    uint8_t** out_ptr,
    size_t* out_len
);

#ifdef __cplusplus
}
#endif
