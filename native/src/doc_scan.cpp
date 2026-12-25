#include "omni_native.h"

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <vector>

namespace {

inline uint8_t clamp_u8(double v) {
    if (v <= 0.0) return 0;
    if (v >= 255.0) return 255;
    return static_cast<uint8_t>(std::lround(v));
}

/* Builds a 1-padded 2D integral image (summed-area table) of grayscale luminance. */
std::vector<uint64_t> build_luma_integral(const uint8_t* rgba, uint32_t w, uint32_t h) {
    const size_t stride = static_cast<size_t>(w) + 1;
    std::vector<uint64_t> sat((static_cast<size_t>(h) + 1) * stride, 0);

    for (uint32_t y = 0; y < h; ++y) {
        uint64_t row_sum = 0;
        for (uint32_t x = 0; x < w; ++x) {
            const uint8_t* px = rgba + (static_cast<size_t>(y) * w + x) * 4;
            uint32_t luma = (77u * px[0] + 150u * px[1] + 29u * px[2]) >> 8;
            row_sum += luma;
            sat[(static_cast<size_t>(y) + 1) * stride + (x + 1)] =
                sat[static_cast<size_t>(y) * stride + (x + 1)] + row_sum;
        }
    }
    return sat;
}

inline double local_mean(
    const std::vector<uint64_t>& sat,
    uint32_t w,
    uint32_t h,
    uint32_t cx,
    uint32_t cy,
    int radius
) {
    const size_t stride = static_cast<size_t>(w) + 1;
    int x0 = std::max(0, static_cast<int>(cx) - radius);
    int y0 = std::max(0, static_cast<int>(cy) - radius);
    int x1 = std::min(static_cast<int>(w) - 1, static_cast<int>(cx) + radius);
    int y1 = std::min(static_cast<int>(h) - 1, static_cast<int>(cy) + radius);

    uint64_t sum = sat[static_cast<size_t>(y1 + 1) * stride + (x1 + 1)]
                 - sat[static_cast<size_t>(y0) * stride + (x1 + 1)]
                 - sat[static_cast<size_t>(y1 + 1) * stride + x0]
                 + sat[static_cast<size_t>(y0) * stride + x0];

    double area = static_cast<double>((x1 - x0 + 1) * (y1 - y0 + 1));
    return static_cast<double>(sum) / area;
}

} /* namespace */

extern "C" {

/* Removes uneven paper shadows using fast O(1) adaptive thresholding for clean A4 printing. */
int omni_doc_clean_background(
    uint8_t* rgba,
    uint32_t width,
    uint32_t height,
    int window_radius,
    float sensitivity,
    uint8_t invert_output
) {
    if (!rgba || width == 0 || height == 0) {
        return -1;
    }

    int radius = std::clamp(window_radius, 4, 128);
    /* sensitivity in [0.02, 0.45]: higher removes heavier shadows, lower keeps faint pencil strokes. */
    double sens = std::clamp(static_cast<double>(sensitivity), 0.02, 0.45);
    auto sat = build_luma_integral(rgba, width, height);

    for (uint32_t y = 0; y < height; ++y) {
        for (uint32_t x = 0; x < width; ++x) {
            uint8_t* px = rgba + (static_cast<size_t>(y) * width + x) * 4;
            double luma = (77.0 * px[0] + 150.0 * px[1] + 29.0 * px[2]) / 256.0;
            double mean = local_mean(sat, width, height, x, y, radius);
            double threshold = mean * (1.0 - sens);

            uint8_t out_val = (luma < threshold) ? 0 : 255;
            if (invert_output) {
                out_val = static_cast<uint8_t>(255 - out_val);
            }
            px[0] = out_val;
            px[1] = out_val;
            px[2] = out_val;
            px[3] = 255;
        }
    }
    return 0;
}

/* Soft shadow removal: divides each pixel by local background illumination to whiten paper while keeping colors. */
int omni_doc_whiten_soft(
    uint8_t* rgba,
    uint32_t width,
    uint32_t height,
    int window_radius,
    uint8_t invert_output
) {
    if (!rgba || width == 0 || height == 0) {
        return -1;
    }

    int radius = std::clamp(window_radius, 8, 128);
    auto sat = build_luma_integral(rgba, width, height);

    for (uint32_t y = 0; y < height; ++y) {
        for (uint32_t x = 0; x < width; ++x) {
            uint8_t* px = rgba + (static_cast<size_t>(y) * width + x) * 4;
            double bg = std::max(1.0, local_mean(sat, width, height, x, y, radius));
            double gain = 255.0 / bg;

            for (int c = 0; c < 3; ++c) {
                double norm = static_cast<double>(px[c]) * gain;
                /* Push near-white paper cleanly to 255 to avoid printer toner waste. */
                if (norm > 232.0) {
                    norm = 255.0;
                }
                uint8_t v = clamp_u8(norm);
                if (invert_output) {
                    v = static_cast<uint8_t>(255 - v);
                }
                px[c] = v;
            }
            px[3] = 255;
        }
    }
    return 0;
}

} /* extern "C" */
