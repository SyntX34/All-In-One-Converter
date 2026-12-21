#include "omni_native.h"

#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>

namespace {

uint8_t* copy_string_to_heap(const std::string& s, size_t* out_len) {
    auto* buf = static_cast<uint8_t*>(std::malloc(s.size() > 0 ? s.size() : 1));
    if (!buf) {
        return nullptr;
    }
    if (!s.empty()) {
        std::memcpy(buf, s.data(), s.size());
    }
    *out_len = s.size();
    return buf;
}

} /* namespace */

extern "C" {

int omni_markdown_to_html(
    const char* md_text,
    size_t md_len,
    const char* title,
    uint8_t** out_ptr,
    size_t* out_len
) {
    if (!out_ptr || !out_len || (!md_text && md_len > 0)) {
        return -1;
    }

    std::string input(md_text ? md_text : "", md_len);
    std::string body;
    body.reserve(md_len * 2 + 256);

    bool in_code = false;
    size_t pos = 0;
    while (pos <= input.size()) {
        size_t nl = input.find('\n', pos);
        std::string line = (nl == std::string::npos) ? input.substr(pos) : input.substr(pos, nl - pos);
        if (!line.empty() && line.back() == '\r') {
            line.pop_back();
        }

        if (line.rfind("```", 0) == 0) {
            body += in_code ? "</code></pre>\n" : "<pre><code>\n";
            in_code = !in_code;
        } else if (in_code) {
            body += line + "\n";
        } else if (line.rfind("### ", 0) == 0) {
            body += "<h3>" + line.substr(4) + "</h3>\n";
        } else if (line.rfind("## ", 0) == 0) {
            body += "<h2>" + line.substr(3) + "</h2>\n";
        } else if (line.rfind("# ", 0) == 0) {
            body += "<h1>" + line.substr(2) + "</h1>\n";
        } else if (line.rfind("> ", 0) == 0) {
            body += "<blockquote>" + line.substr(2) + "</blockquote>\n";
        } else if (line == "---" || line == "***") {
            body += "<hr/>\n";
        } else if (line.rfind("- ", 0) == 0 || line.rfind("* ", 0) == 0) {
            body += "<li>" + line.substr(2) + "</li>\n";
        } else if (line.empty()) {
            body += "<br/>\n";
        } else {
            body += "<p>" + line + "</p>\n";
        }

        if (nl == std::string::npos) {
            break;
        }
        pos = nl + 1;
    }

    std::string doc_title = (title && title[0] != '\0') ? title : "Document";
    std::string html =
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"UTF-8\"/>\n<title>" +
        doc_title +
        "</title>\n<style>body{font-family:system-ui,sans-serif;max-width:820px;margin:2rem auto;"
        "padding:0 1rem;line-height:1.6;color:#1f2328;}pre{background:#f3f4f6;padding:1rem;border-radius:8px;overflow:auto;}"
        "blockquote{border-left:4px solid #3b82f6;margin:0;padding-left:1rem;color:#4b5563;}</style>\n"
        "</head>\n<body>\n" +
        body + "</body>\n</html>\n";

    uint8_t* heap = copy_string_to_heap(html, out_len);
    if (!heap) {
        return -2;
    }
    *out_ptr = heap;
    return 0;
}

int omni_hex_encode(
    const uint8_t* data,
    size_t len,
    uint8_t** out_ptr,
    size_t* out_len
) {
    if (!out_ptr || !out_len || (!data && len > 0)) {
        return -1;
    }
    static constexpr char kHex[] = "0123456789abcdef";
    std::string hex;
    hex.reserve(len * 2);
    for (size_t i = 0; i < len; ++i) {
        hex.push_back(kHex[(data[i] >> 4) & 0x0F]);
        hex.push_back(kHex[data[i] & 0x0F]);
    }
    uint8_t* heap = copy_string_to_heap(hex, out_len);
    if (!heap) {
        return -2;
    }
    *out_ptr = heap;
    return 0;
}

} /* extern "C" */
