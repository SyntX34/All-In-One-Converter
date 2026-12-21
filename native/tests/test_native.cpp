#include "omni_native.h"

#include <cassert>
#include <cstring>
#include <iostream>

int main() {
    /* 1. SHA-256 & CRC32 test vector ("abc") */
    const uint8_t abc[] = {'a', 'b', 'c'};
    char sha[65];
    assert(omni_sha256_hex(abc, 3, sha) == 0);
    assert(std::strcmp(sha, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad") == 0);
    assert(omni_crc32(abc, 3) == 0x352441c2u);

    /* 2. Text PDF generation in C++20 */
    const char* sample = "Hello from OmniConvert C++20 PDF Engine!\nLine 2.";
    uint8_t* pdf_buf = nullptr;
    size_t pdf_len = 0;
    assert(omni_build_text_pdf(sample, std::strlen(sample), &pdf_buf, &pdf_len) == 0);
    assert(pdf_buf != nullptr && pdf_len > 100);
    assert(std::memcmp(pdf_buf, "%PDF-1.4", 8) == 0);
    omni_free_buffer(pdf_buf);

    /* 3. Markdown -> HTML in C++20 */
    const char* md = "# OmniConvert\n- Fast C++20\n";
    uint8_t* html_buf = nullptr;
    size_t html_len = 0;
    assert(omni_markdown_to_html(md, std::strlen(md), "Test", &html_buf, &html_len) == 0);
    assert(html_buf != nullptr && std::strstr(reinterpret_cast<char*>(html_buf), "<h1>OmniConvert</h1>") != nullptr);
    omni_free_buffer(html_buf);

    /* 4. Image grayscale op in C++20 */
    uint8_t px[4] = {100, 150, 200, 255};
    assert(omni_rgba_grayscale(px, 1, 1) == 0);
    assert(px[0] == px[1] && px[1] == px[2] && px[3] == 255);

    std::cout << "All C++20 native engine tests passed!\n";
    return 0;
}
