#include "omni_native.h"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstring>

namespace {

void copy_str(char* dst, size_t cap, const char* src) {
    if (cap == 0) {
        return;
    }
    size_t n = std::strlen(src);
    if (n >= cap) {
        n = cap - 1;
    }
    std::memcpy(dst, src, n);
    dst[n] = '\0';
}

bool starts_with(const uint8_t* data, size_t len, const uint8_t* sig, size_t sig_len) {
    return len >= sig_len && std::memcmp(data, sig, sig_len) == 0;
}

bool ends_with_in_tail(const uint8_t* data, size_t len, const uint8_t* sig, size_t sig_len, size_t window) {
    if (len < sig_len) {
        return false;
    }
    size_t start = len > window ? len - window : 0;
    for (size_t i = len - sig_len; i >= start; --i) {
        if (std::memcmp(data + i, sig, sig_len) == 0) {
            return true;
        }
        if (i == 0) {
            break;
        }
    }
    return false;
}

double compute_entropy(const uint8_t* data, size_t len) {
    if (len == 0) {
        return 0.0;
    }
    /* Sample up to 256 KB for fast analysis on large media files. */
    const size_t sample_len = std::min<size_t>(len, 262144);
    std::array<uint32_t, 256> freq{};
    for (size_t i = 0; i < sample_len; ++i) {
        freq[data[i]]++;
    }
    double entropy = 0.0;
    const double denom = static_cast<double>(sample_len);
    for (uint32_t count : freq) {
        if (count > 0) {
            double p = static_cast<double>(count) / denom;
            entropy -= p * std::log2(p);
        }
    }
    return entropy;
}

} /* namespace */

extern "C" {

int omni_analyze_buffer(const uint8_t* data, size_t len, OmniFileAnalysis* out) {
    if (!out) {
        return -1;
    }
    std::memset(out, 0, sizeof(OmniFileAnalysis));
    out->size_bytes = static_cast<uint64_t>(len);

    if (!data || len == 0) {
        copy_str(out->format, sizeof(out->format), "empty");
        copy_str(out->mime, sizeof(out->mime), "application/octet-stream");
        return 0;
    }

    out->entropy = compute_entropy(data, len);

    static const uint8_t kJpeg[] = {0xFF, 0xD8, 0xFF};
    static const uint8_t kJpegEoi[] = {0xFF, 0xD9};
    static const uint8_t kPng[] = {0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A};
    static const uint8_t kPngIend[] = {'I', 'E', 'N', 'D'};
    static const uint8_t kPdf[] = {'%', 'P', 'D', 'F', '-'};
    static const uint8_t kPdfEof[] = {'%', '%', 'E', 'O', 'F'};
    static const uint8_t kZip[] = {0x50, 0x4B, 0x03, 0x04};
    static const uint8_t kBmp[] = {'B', 'M'};
    static const uint8_t kRiff[] = {'R', 'I', 'F', 'F'};
    static const uint8_t kWebp[] = {'W', 'E', 'B', 'P'};
    static const uint8_t kWave[] = {'W', 'A', 'V', 'E'};
    static const uint8_t kAvi[] = {'A', 'V', 'I', ' '};
    static const uint8_t kFlac[] = {'f', 'L', 'a', 'C'};
    static const uint8_t kOgg[] = {'O', 'g', 'g', 'S'};
    static const uint8_t kMkv[] = {0x1A, 0x45, 0xDF, 0xA3};
    static const uint8_t kMp3Id3[] = {'I', 'D', '3'};

    if (starts_with(data, len, kJpeg, sizeof(kJpeg))) {
        copy_str(out->format, sizeof(out->format), "jpeg");
        copy_str(out->mime, sizeof(out->mime), "image/jpeg");
        out->is_valid_header = 1;
        bool has_eoi = ends_with_in_tail(data, len, kJpegEoi, sizeof(kJpegEoi), 64);
        out->is_truncated = has_eoi ? 0 : 1;
        out->recoverable = has_eoi ? 0 : 1;
    } else if (starts_with(data, len, kPng, sizeof(kPng))) {
        copy_str(out->format, sizeof(out->format), "png");
        copy_str(out->mime, sizeof(out->mime), "image/png");
        out->is_valid_header = 1;
        bool has_iend = ends_with_in_tail(data, len, kPngIend, sizeof(kPngIend), 64);
        out->is_truncated = has_iend ? 0 : 1;
    } else if (starts_with(data, len, kPdf, sizeof(kPdf))) {
        copy_str(out->format, sizeof(out->format), "pdf");
        copy_str(out->mime, sizeof(out->mime), "application/pdf");
        out->is_valid_header = 1;
        bool has_eof = ends_with_in_tail(data, len, kPdfEof, sizeof(kPdfEof), 1024);
        out->is_truncated = has_eof ? 0 : 1;
    } else if (starts_with(data, len, kZip, sizeof(kZip))) {
        copy_str(out->format, sizeof(out->format), "zip/docx");
        copy_str(out->mime, sizeof(out->mime), "application/zip");
        out->is_valid_header = 1;
    } else if (starts_with(data, len, kRiff, sizeof(kRiff)) && len >= 12) {
        out->is_valid_header = 1;
        if (std::memcmp(data + 8, kWebp, 4) == 0) {
            copy_str(out->format, sizeof(out->format), "webp");
            copy_str(out->mime, sizeof(out->mime), "image/webp");
        } else if (std::memcmp(data + 8, kWave, 4) == 0) {
            copy_str(out->format, sizeof(out->format), "wav");
            copy_str(out->mime, sizeof(out->mime), "audio/wav");
        } else if (std::memcmp(data + 8, kAvi, 4) == 0) {
            copy_str(out->format, sizeof(out->format), "avi");
            copy_str(out->mime, sizeof(out->mime), "video/x-msvideo");
        } else {
            copy_str(out->format, sizeof(out->format), "riff");
            copy_str(out->mime, sizeof(out->mime), "application/octet-stream");
        }
    } else if (starts_with(data, len, kBmp, sizeof(kBmp))) {
        copy_str(out->format, sizeof(out->format), "bmp");
        copy_str(out->mime, sizeof(out->mime), "image/bmp");
        out->is_valid_header = 1;
    } else if (len >= 12 && std::memcmp(data + 4, "ftyp", 4) == 0) {
        copy_str(out->format, sizeof(out->format), "mp4");
        copy_str(out->mime, sizeof(out->mime), "video/mp4");
        out->is_valid_header = 1;
    } else if (starts_with(data, len, kMkv, sizeof(kMkv))) {
        copy_str(out->format, sizeof(out->format), "mkv/webm");
        copy_str(out->mime, sizeof(out->mime), "video/x-matroska");
        out->is_valid_header = 1;
    } else if (starts_with(data, len, kFlac, sizeof(kFlac))) {
        copy_str(out->format, sizeof(out->format), "flac");
        copy_str(out->mime, sizeof(out->mime), "audio/flac");
        out->is_valid_header = 1;
    } else if (starts_with(data, len, kOgg, sizeof(kOgg))) {
        copy_str(out->format, sizeof(out->format), "ogg");
        copy_str(out->mime, sizeof(out->mime), "audio/ogg");
        out->is_valid_header = 1;
    } else if (starts_with(data, len, kMp3Id3, sizeof(kMp3Id3))) {
        copy_str(out->format, sizeof(out->format), "mp3");
        copy_str(out->mime, sizeof(out->mime), "audio/mpeg");
        out->is_valid_header = 1;
    } else {
        copy_str(out->format, sizeof(out->format), "unknown");
        copy_str(out->mime, sizeof(out->mime), "application/octet-stream");
    }

    return 0;
}

int omni_recover_jpeg(
    const uint8_t* data,
    size_t len,
    uint8_t* out_buf,
    size_t out_cap,
    size_t* out_len
) {
    if (!data || len < 3 || !out_buf || !out_len) {
        return -1;
    }
    if (data[0] != 0xFF || data[1] != 0xD8 || data[2] != 0xFF) {
        return -2;
    }

    /* Search backwards for an existing EOI marker and trim any trailing garbage. */
    size_t eoi_end = 0;
    for (size_t i = len - 1; i >= 1; --i) {
        if (data[i - 1] == 0xFF && data[i] == 0xD9) {
            eoi_end = i + 1;
            break;
        }
    }

    if (eoi_end > 0) {
        if (eoi_end > out_cap) {
            return -3;
        }
        std::memcpy(out_buf, data, eoi_end);
        *out_len = eoi_end;
        return 0;
    }

    /* Append missing EOI marker (FF D9) so decoders can recover the image. */
    if (len + 2 > out_cap) {
        return -3;
    }
    std::memcpy(out_buf, data, len);
    out_buf[len] = 0xFF;
    out_buf[len + 1] = 0xD9;
    *out_len = len + 2;
    return 0;
}

} /* extern "C" */
