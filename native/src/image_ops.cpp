#include "omni_native.h"

#include <algorithm>
#include <cmath>
#include <cstdint>

namespace {

inline uint8_t clamp_u8(double v) {
    if (v <= 0.0) return 0;
    if (v >= 255.0) return 255;
    return static_cast<uint8_t>(std::lround(v));
}

} /* namespace */

extern "C" {

int omni_rgba_grayscale(uint8_t* rgba, uint32_t width, uint32_t height) {
    if (!rgba || width == 0 || height == 0) {
        return -1;
    }
    const size_t total = static_cast<size_t>(width) * height;
    for (size_t i = 0; i < total; ++i) {
        uint8_t* px = rgba + i * 4;
        uint8_t luma = clamp_u8(0.299 * px[0] + 0.587 * px[1] + 0.114 * px[2]);
        px[0] = luma;
        px[1] = luma;
        px[2] = luma;
    }
    return 0;
}

int omni_rgba_invert(uint8_t* rgba, uint32_t width, uint32_t height) {
    if (!rgba || width == 0 || height == 0) {
        return -1;
    }
    const size_t total = static_cast<size_t>(width) * height;
    for (size_t i = 0; i < total; ++i) {
        uint8_t* px = rgba + i * 4;
        px[0] = static_cast<uint8_t>(255 - px[0]);
        px[1] = static_cast<uint8_t>(255 - px[1]);
        px[2] = static_cast<uint8_t>(255 - px[2]);
    }
    return 0;
}

int omni_rgba_sepia(uint8_t* rgba, uint32_t width, uint32_t height) {
    if (!rgba || width == 0 || height == 0) {
        return -1;
    }
    const size_t total = static_cast<size_t>(width) * height;
    for (size_t i = 0; i < total; ++i) {
        uint8_t* px = rgba + i * 4;
        double r = px[0], g = px[1], b = px[2];
        px[0] = clamp_u8(0.393 * r + 0.769 * g + 0.189 * b);
        px[1] = clamp_u8(0.349 * r + 0.686 * g + 0.168 * b);
        px[2] = clamp_u8(0.272 * r + 0.534 * g + 0.131 * b);
    }
    return 0;
}

int omni_rgba_brightness_contrast(
    uint8_t* rgba,
    uint32_t width,
    uint32_t height,
    float brightness,
    float contrast
) {
    if (!rgba || width == 0 || height == 0) {
        return -1;
    }
    const size_t total = static_cast<size_t>(width) * height;
    for (size_t i = 0; i < total; ++i) {
        uint8_t* px = rgba + i * 4;
        for (int c = 0; c < 3; ++c) {
            double v = (static_cast<double>(px[c]) - 128.0) * contrast + 128.0 + brightness;
            px[c] = clamp_u8(v);
        }
    }
    return 0;
}

int omni_rgba_flip_horizontal(uint8_t* rgba, uint32_t width, uint32_t height) {
    if (!rgba || width == 0 || height == 0) {
        return -1;
    }
    for (uint32_t y = 0; y < height; ++y) {
        for (uint32_t x = 0; x < width / 2; ++x) {
            uint8_t* left = rgba + (static_cast<size_t>(y) * width + x) * 4;
            uint8_t* right = rgba + (static_cast<size_t>(y) * width + (width - 1 - x)) * 4;
            for (int c = 0; c < 4; ++c) {
                std::swap(left[c], right[c]);
            }
        }
    }
    return 0;
}

} /* extern "C" */
