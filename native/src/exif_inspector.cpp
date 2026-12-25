#include "omni_native.h"

#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <vector>

namespace {

uint16_t read_u16(const uint8_t* p, bool le) {
    return le ? static_cast<uint16_t>(p[0] | (p[1] << 8))
              : static_cast<uint16_t>((p[0] << 8) | p[1]);
}

uint32_t read_u32(const uint8_t* p, bool le) {
    return le ? (static_cast<uint32_t>(p[0]) | (static_cast<uint32_t>(p[1]) << 8) |
                 (static_cast<uint32_t>(p[2]) << 16) | (static_cast<uint32_t>(p[3]) << 24))
              : ((static_cast<uint32_t>(p[0]) << 24) | (static_cast<uint32_t>(p[1]) << 16) |
                 (static_cast<uint32_t>(p[2]) << 8) | static_cast<uint32_t>(p[3]));
}

void copy_trimmed(char* dst, size_t cap, const uint8_t* src, size_t len) {
    if (!dst || cap == 0) return;
    size_t n = 0;
    while (n < len && n + 1 < cap && src[n] != '\0') {
        dst[n] = static_cast<char>(src[n]);
        ++n;
    }
    while (n > 0 && (dst[n - 1] == ' ' || dst[n - 1] == '\r' || dst[n - 1] == '\n')) {
        --n;
    }
    dst[n] = '\0';
}

double read_rational(const uint8_t* tiff, size_t tiff_len, uint32_t off, bool le) {
    if (off + 8 > tiff_len) return 0.0;
    uint32_t num = read_u32(tiff + off, le);
    uint32_t den = read_u32(tiff + off + 4, le);
    return den != 0 ? static_cast<double>(num) / static_cast<double>(den) : 0.0;
}

void parse_gps_ifd(const uint8_t* tiff, size_t tiff_len, uint32_t ifd_off, bool le, OmniExifInfo* out) {
    if (ifd_off + 2 > tiff_len) return;
    uint16_t count = read_u16(tiff + ifd_off, le);
    char lat_ref = 'N', lon_ref = 'E';
    double lat = 0.0, lon = 0.0;
    bool has_lat = false, has_lon = false;

    for (uint16_t i = 0; i < count; ++i) {
        size_t e = ifd_off + 2 + static_cast<size_t>(i) * 12;
        if (e + 12 > tiff_len) break;
        uint16_t tag = read_u16(tiff + e, le);
        uint32_t cnt = read_u32(tiff + e + 4, le);
        uint32_t val_off = read_u32(tiff + e + 8, le);

        if (tag == 0x0001) {
            lat_ref = static_cast<char>(tiff[e + 8]);
        } else if (tag == 0x0003) {
            lon_ref = static_cast<char>(tiff[e + 8]);
        } else if (tag == 0x0002 && cnt == 3 && val_off + 24 <= tiff_len) {
            double d = read_rational(tiff, tiff_len, val_off, le);
            double m = read_rational(tiff, tiff_len, val_off + 8, le);
            double s = read_rational(tiff, tiff_len, val_off + 16, le);
            lat = d + m / 60.0 + s / 3600.0;
            has_lat = true;
        } else if (tag == 0x0004 && cnt == 3 && val_off + 24 <= tiff_len) {
            double d = read_rational(tiff, tiff_len, val_off, le);
            double m = read_rational(tiff, tiff_len, val_off + 8, le);
            double s = read_rational(tiff, tiff_len, val_off + 16, le);
            lon = d + m / 60.0 + s / 3600.0;
            has_lon = true;
        }
    }

    if (has_lat && has_lon) {
        if (lat_ref == 'S' || lat_ref == 's') lat = -lat;
        if (lon_ref == 'W' || lon_ref == 'w') lon = -lon;
        out->has_gps = 1;
        out->gps_lat = lat;
        out->gps_lon = lon;
    }
}

void parse_exif_subifd(const uint8_t* tiff, size_t tiff_len, uint32_t ifd_off, bool le, OmniExifInfo* out) {
    if (ifd_off + 2 > tiff_len) return;
    uint16_t count = read_u16(tiff + ifd_off, le);
    for (uint16_t i = 0; i < count; ++i) {
        size_t e = ifd_off + 2 + static_cast<size_t>(i) * 12;
        if (e + 12 > tiff_len) break;
        uint16_t tag = read_u16(tiff + e, le);
        uint32_t cnt = read_u32(tiff + e + 4, le);
        uint32_t val_off = read_u32(tiff + e + 8, le);
        if (tag == 0x9003 && cnt > 0 && val_off + cnt <= tiff_len) {
            copy_trimmed(out->date_taken, sizeof(out->date_taken), tiff + val_off, cnt);
        }
    }
}

} /* namespace */

extern "C" {

/* Parses JPEG EXIF APP1 metadata (device make/model, date taken, software, GPS) in C++20. */
int omni_parse_jpeg_exif(const uint8_t* data, size_t len, OmniExifInfo* out) {
    if (!out) return -1;
    std::memset(out, 0, sizeof(OmniExifInfo));
    if (!data || len < 16 || data[0] != 0xFF || data[1] != 0xD8) {
        return 0;
    }

    size_t pos = 2;
    while (pos + 4 < len) {
        if (data[pos] != 0xFF) break;
        uint8_t marker = data[pos + 1];
        if (marker == 0xDA || marker == 0xD9) break; /* SOS or EOI */
        uint16_t seg_len = static_cast<uint16_t>((data[pos + 2] << 8) | data[pos + 3]);
        if (seg_len < 2 || pos + 2 + seg_len > len) break;

        if (marker == 0xE1 && seg_len > 14 && std::memcmp(data + pos + 4, "Exif\0\0", 6) == 0) {
            const uint8_t* tiff = data + pos + 10;
            size_t tiff_len = seg_len - 8;
            if (tiff_len < 8) break;

            bool le = (tiff[0] == 'I' && tiff[1] == 'I');
            bool be = (tiff[0] == 'M' && tiff[1] == 'M');
            if (!le && !be) break;

            uint32_t ifd0 = read_u32(tiff + 4, le);
            if (ifd0 + 2 > tiff_len) break;
            uint16_t count = read_u16(tiff + ifd0, le);
            out->has_exif = 1;

            for (uint16_t i = 0; i < count; ++i) {
                size_t e = ifd0 + 2 + static_cast<size_t>(i) * 12;
                if (e + 12 > tiff_len) break;
                uint16_t tag = read_u16(tiff + e, le);
                uint32_t cnt = read_u32(tiff + e + 4, le);
                uint32_t val_off = read_u32(tiff + e + 8, le);

                if (tag == 0x010F && val_off + cnt <= tiff_len) {
                    copy_trimmed(out->camera_make, sizeof(out->camera_make), tiff + val_off, cnt);
                } else if (tag == 0x0110 && val_off + cnt <= tiff_len) {
                    copy_trimmed(out->camera_model, sizeof(out->camera_model), tiff + val_off, cnt);
                } else if (tag == 0x0131 && val_off + cnt <= tiff_len) {
                    copy_trimmed(out->software, sizeof(out->software), tiff + val_off, cnt);
                } else if (tag == 0x0132 && out->date_taken[0] == '\0' && val_off + cnt <= tiff_len) {
                    copy_trimmed(out->date_taken, sizeof(out->date_taken), tiff + val_off, cnt);
                } else if (tag == 0x8769) {
                    parse_exif_subifd(tiff, tiff_len, val_off, le, out);
                } else if (tag == 0x8825) {
                    parse_gps_ifd(tiff, tiff_len, val_off, le, out);
                }
            }
            break;
        }
        pos += 2 + seg_len;
    }

    return 0;
}

/* Losslessly strips EXIF/GPS/XMP/Comment segments (APP1, APP13, COM) from a JPEG in C++20. */
int omni_strip_jpeg_metadata(
    const uint8_t* data,
    size_t len,
    uint8_t** out_ptr,
    size_t* out_len
) {
    if (!data || len < 4 || !out_ptr || !out_len || data[0] != 0xFF || data[1] != 0xD8) {
        return -1;
    }

    std::vector<uint8_t> out;
    out.reserve(len);
    out.push_back(0xFF);
    out.push_back(0xD8);

    size_t pos = 2;
    while (pos + 2 <= len) {
        if (data[pos] != 0xFF) {
            out.insert(out.end(), data + pos, data + len);
            break;
        }
        uint8_t marker = data[pos + 1];
        if (marker == 0xDA) {
            /* Start of Scan: copy remaining compressed image stream verbatim. */
            out.insert(out.end(), data + pos, data + len);
            break;
        }
        if (marker == 0xD9) {
            out.push_back(0xFF);
            out.push_back(0xD9);
            break;
        }
        if (pos + 4 > len) break;
        uint16_t seg_len = static_cast<uint16_t>((data[pos + 2] << 8) | data[pos + 3]);
        if (seg_len < 2 || pos + 2 + seg_len > len) break;

        /* Skip APP1 (EXIF/GPS/XMP), APP13 (IPTC), and COM (comments). */
        if (marker != 0xE1 && marker != 0xED && marker != 0xFE) {
            out.insert(out.end(), data + pos, data + pos + 2 + seg_len);
        }
        pos += 2 + seg_len;
    }

    auto* heap = static_cast<uint8_t*>(std::malloc(out.size() > 0 ? out.size() : 1));
    if (!heap) return -2;
    std::memcpy(heap, out.data(), out.size());
    *out_ptr = heap;
    *out_len = out.size();
    return 0;
}

} /* extern "C" */
