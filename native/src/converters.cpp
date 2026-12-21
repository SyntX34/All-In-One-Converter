#include "omni_native.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

namespace {

uint8_t* copy_to_c_heap(const void* src, size_t len) {
    auto* buf = static_cast<uint8_t*>(std::malloc(len > 0 ? len : 1));
    if (!buf) {
        return nullptr;
    }
    if (len > 0) {
        std::memcpy(buf, src, len);
    }
    return buf;
}

void push_u16_le(std::vector<uint8_t>& out, uint16_t v) {
    out.push_back(static_cast<uint8_t>(v & 0xFF));
    out.push_back(static_cast<uint8_t>((v >> 8) & 0xFF));
}

void push_u32_le(std::vector<uint8_t>& out, uint32_t v) {
    out.push_back(static_cast<uint8_t>(v & 0xFF));
    out.push_back(static_cast<uint8_t>((v >> 8) & 0xFF));
    out.push_back(static_cast<uint8_t>((v >> 16) & 0xFF));
    out.push_back(static_cast<uint8_t>((v >> 24) & 0xFF));
}

} /* namespace */

extern "C" {

void omni_free_buffer(uint8_t* ptr) {
    std::free(ptr);
}

int omni_base64_encode(
    const uint8_t* data,
    size_t len,
    uint8_t** out_ptr,
    size_t* out_len
) {
    if (!out_ptr || !out_len || (!data && len > 0)) {
        return -1;
    }

    static constexpr char kTable[65] =
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    std::string encoded;
    encoded.reserve(((len + 2) / 3) * 4);

    for (size_t i = 0; i < len; i += 3) {
        uint32_t b0 = data[i];
        uint32_t b1 = (i + 1 < len) ? data[i + 1] : 0;
        uint32_t b2 = (i + 2 < len) ? data[i + 2] : 0;
        uint32_t n = (b0 << 16) | (b1 << 8) | b2;

        encoded.push_back(kTable[(n >> 18) & 0x3F]);
        encoded.push_back(kTable[(n >> 12) & 0x3F]);
        encoded.push_back((i + 1 < len) ? kTable[(n >> 6) & 0x3F] : '=');
        encoded.push_back((i + 2 < len) ? kTable[n & 0x3F] : '=');
    }

    uint8_t* heap = copy_to_c_heap(encoded.data(), encoded.size());
    if (!heap) {
        return -2;
    }
    *out_ptr = heap;
    *out_len = encoded.size();
    return 0;
}

int omni_rgba_to_svg_vector(
    const uint8_t* rgba,
    uint32_t width,
    uint32_t height,
    uint8_t color_step,
    uint8_t** out_ptr,
    size_t* out_len
) {
    if (!rgba || width == 0 || height == 0 || !out_ptr || !out_len) {
        return -1;
    }

    const uint8_t step = color_step > 0 ? color_step : 1;
    auto quant = [step](uint8_t v) -> uint8_t {
        return static_cast<uint8_t>((v / step) * step);
    };

    std::string svg;
    svg.reserve(static_cast<size_t>(width) * height * 16);

    char header[160];
    std::snprintf(
        header,
        sizeof(header),
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 %u %u\" shape-rendering=\"crispEdges\">\n",
        width,
        height
    );
    svg.append(header);

    char line[160];
    for (uint32_t y = 0; y < height; ++y) {
        uint32_t x = 0;
        while (x < width) {
            const uint8_t* px = rgba + (static_cast<size_t>(y) * width + x) * 4;
            if (px[3] < 16) {
                ++x;
                continue;
            }
            uint8_t r = quant(px[0]);
            uint8_t g = quant(px[1]);
            uint8_t b = quant(px[2]);
            uint8_t a = px[3];

            uint32_t run = 1;
            while (x + run < width) {
                const uint8_t* nx = rgba + (static_cast<size_t>(y) * width + (x + run)) * 4;
                int da = static_cast<int>(nx[3]) - static_cast<int>(a);
                if (nx[3] >= 16 && quant(nx[0]) == r && quant(nx[1]) == g && quant(nx[2]) == b && std::abs(da) < 16) {
                    ++run;
                } else {
                    break;
                }
            }

            if (a < 250) {
                double opacity = static_cast<double>(a) / 255.0;
                std::snprintf(
                    line,
                    sizeof(line),
                    "  <rect x=\"%u\" y=\"%u\" width=\"%u\" height=\"1\" fill=\"#%02x%02x%02x\" fill-opacity=\"%.2f\"/>\n",
                    x, y, run, r, g, b, opacity
                );
            } else {
                std::snprintf(
                    line,
                    sizeof(line),
                    "  <rect x=\"%u\" y=\"%u\" width=\"%u\" height=\"1\" fill=\"#%02x%02x%02x\"/>\n",
                    x, y, run, r, g, b
                );
            }
            svg.append(line);
            x += run;
        }
    }

    svg.append("</svg>\n");

    uint8_t* heap = copy_to_c_heap(svg.data(), svg.size());
    if (!heap) {
        return -2;
    }
    *out_ptr = heap;
    *out_len = svg.size();
    return 0;
}

int omni_build_ico(
    const OmniIcoFrame* frames,
    size_t frame_count,
    uint8_t** out_ptr,
    size_t* out_len
) {
    if (!frames || frame_count == 0 || !out_ptr || !out_len) {
        return -1;
    }

    std::vector<uint8_t> ico;
    ico.reserve(6 + frame_count * 16 + 4096);

    /* ICONDIR header: reserved (0), type (1 = ICO), count */
    push_u16_le(ico, 0);
    push_u16_le(ico, 1);
    push_u16_le(ico, static_cast<uint16_t>(frame_count));

    uint32_t offset = static_cast<uint32_t>(6 + frame_count * 16);
    for (size_t i = 0; i < frame_count; ++i) {
        uint8_t dim = frames[i].dimension >= 256 ? 0 : static_cast<uint8_t>(frames[i].dimension);
        ico.push_back(dim);
        ico.push_back(dim);
        ico.push_back(0); /* color palette */
        ico.push_back(0); /* reserved */
        push_u16_le(ico, 1); /* color planes */
        push_u16_le(ico, 32); /* bits per pixel */
        push_u32_le(ico, static_cast<uint32_t>(frames[i].png_len));
        push_u32_le(ico, offset);
        offset += static_cast<uint32_t>(frames[i].png_len);
    }

    for (size_t i = 0; i < frame_count; ++i) {
        ico.insert(ico.end(), frames[i].png_data, frames[i].png_data + frames[i].png_len);
    }

    uint8_t* heap = copy_to_c_heap(ico.data(), ico.size());
    if (!heap) {
        return -2;
    }
    *out_ptr = heap;
    *out_len = ico.size();
    return 0;
}

} /* extern "C" */
