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

#ifdef __cplusplus
}
#endif
