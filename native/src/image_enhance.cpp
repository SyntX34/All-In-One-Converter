#include "omni_native.h"

#include <algorithm>
#include <cmath>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

namespace {

inline uint8_t clamp_u8(double v) {
    if (v <= 0.0) return 0;
    if (v >= 255.0) return 255;
    return static_cast<uint8_t>(std::lround(v));
}

inline double cubic_weight(double x) {
    x = std::abs(x);
    if (x <= 1.0) {
        return 1.5 * x * x * x - 2.5 * x * x + 1.0;
    }
    if (x < 2.0) {
        return -0.5 * x * x * x + 2.5 * x * x - 4.0 * x + 2.0;
    }
    return 0.0;
}

uint8_t* copy_to_heap(const void* src, size_t len) {
    auto* buf = static_cast<uint8_t*>(std::malloc(len > 0 ? len : 1));
    if (!buf) return nullptr;
    if (len > 0) std::memcpy(buf, src, len);
    return buf;
}

} /* namespace */

extern "C" {

/* Adjusts brightness (-100..100), contrast (0.2..3.0), saturation (0.0..3.0), and warmth (-50..50). */
int omni_rgba_color_edit(
    uint8_t* rgba,
    uint32_t width,
    uint32_t height,
    float brightness,
    float contrast,
    float saturation,
    float warmth
) {
    if (!rgba || width == 0 || height == 0) {
        return -1;
    }
    const size_t total = static_cast<size_t>(width) * height;
    for (size_t i = 0; i < total; ++i) {
        uint8_t* px = rgba + i * 4;
        double r = (static_cast<double>(px[0]) - 128.0) * contrast + 128.0 + brightness + warmth;
        double g = (static_cast<double>(px[1]) - 128.0) * contrast + 128.0 + brightness;
        double b = (static_cast<double>(px[2]) - 128.0) * contrast + 128.0 + brightness - warmth;

        double luma = 0.299 * r + 0.587 * g + 0.114 * b;
        r = luma + (r - luma) * saturation;
        g = luma + (g - luma) * saturation;
        b = luma + (b - luma) * saturation;

        px[0] = clamp_u8(r);
        px[1] = clamp_u8(g);
        px[2] = clamp_u8(b);
    }
    return 0;
}

/* Boosts low-res images via C++20 Catmull-Rom bicubic upscaling + unsharp-mask sharpening. */
int omni_rgba_upscale_boost(
    const uint8_t* src_rgba,
    uint32_t src_w,
    uint32_t src_h,
    uint32_t scale_factor,
    float sharpen_amount,
    uint8_t** out_ptr,
    uint32_t* out_w,
    uint32_t* out_h
) {
    if (!src_rgba || src_w == 0 || src_h == 0 || !out_ptr || !out_w || !out_h) {
        return -1;
    }
    uint32_t sf = std::clamp(scale_factor, 1u, 4u);
    uint32_t dst_w = src_w * sf;
    uint32_t dst_h = src_h * sf;
    std::vector<uint8_t> up(static_cast<size_t>(dst_w) * dst_h * 4);

    for (uint32_t y = 0; y < dst_h; ++y) {
        double sy = (static_cast<double>(y) + 0.5) / sf - 0.5;
        int iy = static_cast<int>(std::floor(sy));
        for (uint32_t x = 0; x < dst_w; ++x) {
            double sx = (static_cast<double>(x) + 0.5) / sf - 0.5;
            int ix = static_cast<int>(std::floor(sx));

            double acc[4] = {0.0, 0.0, 0.0, 0.0};
            double wsum = 0.0;
            for (int dy = -1; dy <= 2; ++dy) {
                int py = std::clamp(iy + dy, 0, static_cast<int>(src_h) - 1);
                double wy = cubic_weight(sy - (iy + dy));
                for (int dx = -1; dx <= 2; ++dx) {
                    int px_i = std::clamp(ix + dx, 0, static_cast<int>(src_w) - 1);
                    double w = wy * cubic_weight(sx - (ix + dx));
                    const uint8_t* sp = src_rgba + (static_cast<size_t>(py) * src_w + px_i) * 4;
                    for (int c = 0; c < 4; ++c) {
                        acc[c] += sp[c] * w;
                    }
                    wsum += w;
                }
            }
            uint8_t* dp = up.data() + (static_cast<size_t>(y) * dst_w + x) * 4;
            for (int c = 0; c < 4; ++c) {
                dp[c] = clamp_u8(wsum != 0.0 ? acc[c] / wsum : acc[c]);
            }
        }
    }

    /* Apply 3x3 unsharp mask sharpening to enhance edges and fine details. */
    std::vector<uint8_t> final_buf = up;
    double amt = std::clamp(static_cast<double>(sharpen_amount), 0.0, 2.5);
    if (amt > 0.01 && dst_w >= 3 && dst_h >= 3) {
        for (uint32_t y = 1; y + 1 < dst_h; ++y) {
            for (uint32_t x = 1; x + 1 < dst_w; ++x) {
                uint8_t* dst = final_buf.data() + (static_cast<size_t>(y) * dst_w + x) * 4;
                const uint8_t* center = up.data() + (static_cast<size_t>(y) * dst_w + x) * 4;
                for (int c = 0; c < 3; ++c) {
                    double blur = (
                        up[((y - 1) * dst_w + (x - 1)) * 4 + c] +
                        up[((y - 1) * dst_w + x) * 4 + c] +
                        up[((y - 1) * dst_w + (x + 1)) * 4 + c] +
                        up[(y * dst_w + (x - 1)) * 4 + c] +
                        center[c] +
                        up[(y * dst_w + (x + 1)) * 4 + c] +
                        up[((y + 1) * dst_w + (x - 1)) * 4 + c] +
                        up[((y + 1) * dst_w + x) * 4 + c] +
                        up[((y + 1) * dst_w + (x + 1)) * 4 + c]
                    ) / 9.0;
                    double sharp = static_cast<double>(center[c]) + amt * (static_cast<double>(center[c]) - blur);
                    dst[c] = clamp_u8(sharp);
                }
            }
        }
    }

    uint8_t* heap = copy_to_heap(final_buf.data(), final_buf.size());
    if (!heap) return -2;
    *out_ptr = heap;
    *out_w = dst_w;
    *out_h = dst_h;
    return 0;
}

/* Converts raw file/image bytes into space-separated 8-bit binary strings in C++20. */
int omni_bytes_to_binary(
    const uint8_t* data,
    size_t len,
    uint8_t** out_ptr,
    size_t* out_len
) {
    if (!out_ptr || !out_len || (!data && len > 0)) {
        return -1;
    }
    std::string bin;
    bin.reserve(len * 9);
    for (size_t i = 0; i < len; ++i) {
        uint8_t b = data[i];
        for (int bit = 7; bit >= 0; --bit) {
            bin.push_back(((b >> bit) & 1u) ? '1' : '0');
        }
        bin.push_back(((i + 1) % 8 == 0) ? '\n' : ' ');
    }
    uint8_t* heap = copy_to_heap(bin.data(), bin.size());
    if (!heap) return -2;
    *out_ptr = heap;
    *out_len = bin.size();
    return 0;
}

} /* extern "C" */
