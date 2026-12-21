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

#ifdef __cplusplus
}
#endif
