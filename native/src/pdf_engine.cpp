#include "omni_native.h"

#include <algorithm>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

namespace {

uint8_t* alloc_and_copy(const void* src, size_t len) {
    auto* buf = static_cast<uint8_t*>(std::malloc(len > 0 ? len : 1));
    if (!buf) {
        return nullptr;
    }
    if (len > 0) {
        std::memcpy(buf, src, len);
    }
    return buf;
}

void append_str(std::vector<uint8_t>& dst, const std::string& s) {
    dst.insert(dst.end(), s.begin(), s.end());
}

void push_pdf_obj(
    std::vector<uint8_t>& pdf,
    std::vector<size_t>& offsets,
    size_t id,
    const uint8_t* body,
    size_t body_len
) {
    offsets.push_back(pdf.size());
    std::string header = std::to_string(id) + " 0 obj\n";
    append_str(pdf, header);
    pdf.insert(pdf.end(), body, body + body_len);
    append_str(pdf, "\nendobj\n");
}

void push_pdf_obj_str(
    std::vector<uint8_t>& pdf,
    std::vector<size_t>& offsets,
    size_t id,
    const std::string& body
) {
    push_pdf_obj(pdf, offsets, id, reinterpret_cast<const uint8_t*>(body.data()), body.size());
}

void finalize_pdf_doc(std::vector<uint8_t>& pdf, const std::vector<size_t>& offsets) {
    size_t xref_pos = pdf.size();
    size_t total_objs = offsets.size() + 1;

    char buf[128];
    std::snprintf(buf, sizeof(buf), "xref\n0 %zu\n0000000000 65535 f \n", total_objs);
    append_str(pdf, buf);

    for (size_t off : offsets) {
        std::snprintf(buf, sizeof(buf), "%010zu 00000 n \n", off);
        append_str(pdf, buf);
    }

    std::snprintf(
        buf,
        sizeof(buf),
        "trailer\n<< /Size %zu /Root 1 0 R >>\nstartxref\n%zu\n%%%%EOF\n",
        total_objs,
        xref_pos
    );
    append_str(pdf, buf);
}

std::string escape_pdf_literal(const std::string& text) {
    std::string out;
    out.reserve(text.size() + 16);
    for (unsigned char c : text) {
        if (c == '\\') {
            out.append("\\\\");
        } else if (c == '(') {
            out.append("\\(");
        } else if (c == ')') {
            out.append("\\)");
        } else if (c >= 32 && c < 127) {
            out.push_back(static_cast<char>(c));
        } else {
            out.push_back(' ');
        }
    }
    return out;
}

} /* namespace */

extern "C" {

int omni_build_image_pdf(
    const OmniPdfImageFrame* frames,
    size_t frame_count,
    const OmniPdfLayout* layout,
    uint8_t** out_ptr,
    size_t* out_len
) {
    if (!frames || frame_count == 0 || !layout || !out_ptr || !out_len) {
        return -1;
    }

    std::vector<uint8_t> pdf;
    pdf.reserve(4096 + frame_count * 4096);
    std::vector<size_t> offsets;
    offsets.reserve(2 + frame_count * 3);

    const uint8_t header[] = {'%', 'P', 'D', 'F', '-', '1', '.', '4', '\n', '%', 0xE2, 0xE3, 0xCF, 0xD3, '\n'};
    pdf.insert(pdf.end(), header, header + sizeof(header));

    push_pdf_obj_str(pdf, offsets, 1, "<< /Type /Catalog /Pages 2 0 R >>");

    std::string kids;
    for (size_t i = 0; i < frame_count; ++i) {
        if (i > 0) kids.push_back(' ');
        kids += std::to_string(3 + i * 3) + " 0 R";
    }
    push_pdf_obj_str(
        pdf,
        offsets,
        2,
        "<< /Type /Pages /Kids [ " + kids + " ] /Count " + std::to_string(frame_count) + " >>"
    );

    char tmp[320];
    for (size_t i = 0; i < frame_count; ++i) {
        const auto& f = frames[i];
        size_t page_id = 3 + i * 3;
        size_t img_id = page_id + 1;
        size_t content_id = page_id + 2;

        float img_w = static_cast<float>(f.width_px > 0 ? f.width_px : 1);
        float img_h = static_cast<float>(f.height_px > 0 ? f.height_px : 1);

        float page_w = img_w;
        float page_h = img_h;
        switch (layout->page_size) {
            case 1: /* A4 */
                page_w = 595.28f;
                page_h = 841.89f;
                break;
            case 2: /* Letter */
                page_w = 612.0f;
                page_h = 792.0f;
                break;
            case 3: /* Legal */
                page_w = 612.0f;
                page_h = 1008.0f;
                break;
            case 4: /* A5 */
                page_w = 419.53f;
                page_h = 595.28f;
                break;
            default: /* Auto */
                break;
        }

        if (layout->landscape && page_w < page_h) {
            std::swap(page_w, page_h);
        }

        float margin = std::max(0.0f, layout->margin_pt);
        float avail_w = std::max(1.0f, page_w - 2.0f * margin);
        float avail_h = std::max(1.0f, page_h - 2.0f * margin);

        float draw_w = avail_w;
        float draw_h = avail_h;
        if (layout->fit_mode == 1) {
            /* Contain */
            float scale = std::min(avail_w / img_w, avail_h / img_h);
            draw_w = img_w * scale;
            draw_h = img_h * scale;
        } else if (layout->fit_mode == 0) {
            /* Cover (fill page, no white borders) */
            float scale = std::max(avail_w / img_w, avail_h / img_h);
            draw_w = img_w * scale;
            draw_h = img_h * scale;
        }
        /* fit_mode == 2: Stretch (already avail_w x avail_h) */

        float ox = (page_w - draw_w) * 0.5f;
        float oy = (page_h - draw_h) * 0.5f;

        std::snprintf(
            tmp,
            sizeof(tmp),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 %.2f %.2f] "
            "/Resources << /XObject << /Im0 %zu 0 R >> >> /Contents %zu 0 R >>",
            page_w, page_h, img_id, content_id
        );
        push_pdf_obj_str(pdf, offsets, page_id, tmp);

        std::snprintf(
            tmp,
            sizeof(tmp),
            "<< /Type /XObject /Subtype /Image /Width %u /Height %u "
            "/ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length %zu >>\nstream\n",
            f.width_px, f.height_px, f.zlib_rgb_len
        );
        std::vector<uint8_t> img_obj;
        img_obj.reserve(f.zlib_rgb_len + 180);
        append_str(img_obj, tmp);
        img_obj.insert(img_obj.end(), f.zlib_rgb_data, f.zlib_rgb_data + f.zlib_rgb_len);
        append_str(img_obj, "\nendstream");
        push_pdf_obj(pdf, offsets, img_id, img_obj.data(), img_obj.size());

        std::snprintf(
            tmp,
            sizeof(tmp),
            "q\n%.2f 0 0 %.2f %.2f %.2f cm\n/Im0 Do\nQ\n",
            draw_w, draw_h, ox, oy
        );
        std::string stream(tmp);
        std::string content_obj = "<< /Length " + std::to_string(stream.size()) + " >>\nstream\n" + stream + "endstream";
        push_pdf_obj_str(pdf, offsets, content_id, content_obj);
    }

    finalize_pdf_doc(pdf, offsets);

    uint8_t* heap = alloc_and_copy(pdf.data(), pdf.size());
    if (!heap) {
        return -2;
    }
    *out_ptr = heap;
    *out_len = pdf.size();
    return 0;
}

int omni_build_text_pdf(
    const char* utf8_text,
    size_t text_len,
    uint8_t** out_ptr,
    size_t* out_len
) {
    if (!out_ptr || !out_len || (!utf8_text && text_len > 0)) {
        return -1;
    }

    std::string input(utf8_text ? utf8_text : "", text_len);
    std::vector<std::string> wrapped;
    constexpr size_t kMaxChars = 86;

    size_t pos = 0;
    while (pos <= input.size()) {
        size_t nl = input.find('\n', pos);
        std::string line = (nl == std::string::npos) ? input.substr(pos) : input.substr(pos, nl - pos);
        if (!line.empty() && line.back() == '\r') {
            line.pop_back();
        }
        if (line.empty()) {
            wrapped.push_back("");
        } else {
            size_t i = 0;
            while (i < line.size()) {
                size_t take = std::min(kMaxChars, line.size() - i);
                wrapped.push_back(line.substr(i, take));
                i += take;
            }
        }
        if (nl == std::string::npos) {
            break;
        }
        pos = nl + 1;
    }

    if (wrapped.empty()) {
        wrapped.push_back("");
    }

    constexpr size_t kLinesPerPage = 48;
    size_t page_count = (wrapped.size() + kLinesPerPage - 1) / kLinesPerPage;

    std::vector<uint8_t> pdf;
    pdf.reserve(4096 + page_count * 1024);
    std::vector<size_t> offsets;

    const uint8_t header[] = {'%', 'P', 'D', 'F', '-', '1', '.', '4', '\n', '%', 0xE2, 0xE3, 0xCF, 0xD3, '\n'};
    pdf.insert(pdf.end(), header, header + sizeof(header));

    push_pdf_obj_str(pdf, offsets, 1, "<< /Type /Catalog /Pages 2 0 R >>");

    std::string kids;
    for (size_t i = 0; i < page_count; ++i) {
        if (i > 0) kids.push_back(' ');
        kids += std::to_string(4 + i * 2) + " 0 R";
    }
    push_pdf_obj_str(
        pdf,
        offsets,
        2,
        "<< /Type /Pages /Kids [ " + kids + " ] /Count " + std::to_string(page_count) + " >>"
    );
    push_pdf_obj_str(pdf, offsets, 3, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>");

    char tmp[256];
    for (size_t p = 0; p < page_count; ++p) {
        size_t page_id = 4 + p * 2;
        size_t content_id = page_id + 1;

        std::snprintf(
            tmp,
            sizeof(tmp),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595.28 841.89] "
            "/Resources << /Font << /F1 3 0 R >> >> /Contents %zu 0 R >>",
            content_id
        );
        push_pdf_obj_str(pdf, offsets, page_id, tmp);

        std::string stream = "BT\n/F1 11 Tf\n50 790 Td\n15 TL\n";
        size_t start = p * kLinesPerPage;
        size_t end = std::min(wrapped.size(), start + kLinesPerPage);
        for (size_t l = start; l < end; ++l) {
            stream += "(" + escape_pdf_literal(wrapped[l]) + ") Tj\nT*\n";
        }
        stream += "ET\n";

        std::string content_obj = "<< /Length " + std::to_string(stream.size()) + " >>\nstream\n" + stream + "endstream";
        push_pdf_obj_str(pdf, offsets, content_id, content_obj);
    }

    finalize_pdf_doc(pdf, offsets);

    uint8_t* heap = alloc_and_copy(pdf.data(), pdf.size());
    if (!heap) {
        return -2;
    }
    *out_ptr = heap;
    *out_len = pdf.size();
    return 0;
}

} /* extern "C" */
