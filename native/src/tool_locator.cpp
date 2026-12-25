#include "omni_native.h"

#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <string>
#include <vector>

namespace fs = std::filesystem;

namespace {

bool file_exists(const fs::path& p) {
    std::error_code ec;
    return fs::is_regular_file(p, ec);
}

void write_out(const std::string& val, char* out, size_t cap) {
    if (!out || cap == 0) return;
    size_t n = val.size();
    if (n >= cap) n = cap - 1;
    std::memcpy(out, val.data(), n);
    out[n] = '\0';
}

std::vector<fs::path> split_path_env() {
    std::vector<fs::path> dirs;
    const char* env = std::getenv("PATH");
    if (!env) return dirs;

#ifdef _WIN32
    constexpr char kSep = ';';
#else
    constexpr char kSep = ':';
#endif

    std::string s(env);
    size_t pos = 0;
    while (pos <= s.size()) {
        size_t next = s.find(kSep, pos);
        std::string part = (next == std::string::npos) ? s.substr(pos) : s.substr(pos, next - pos);
        if (!part.empty()) {
            dirs.emplace_back(part);
        }
        if (next == std::string::npos) break;
        pos = next + 1;
    }
    return dirs;
}

} /* namespace */

extern "C" {

/* Resolves soffice, ffmpeg, or tesseract from <exe_dir>/bin, PATH, or standard OS locations. */
int omni_find_tool(
    const char* tool_name,
    const char* exe_dir,
    char* out_path,
    size_t out_cap
) {
    if (!tool_name || !out_path || out_cap == 0) {
        return -1;
    }
    out_path[0] = '\0';

    std::string name(tool_name);
#ifdef _WIN32
    std::string bin_name = (name.size() >= 4 && name.substr(name.size() - 4) == ".exe")
                               ? name
                               : (name + ".exe");
#else
    std::string bin_name = name;
#endif

    std::vector<fs::path> candidates;

    /* 1. Bundled <exe_dir>/bin/ locations (zero-install distribution). */
    if (exe_dir && exe_dir[0] != '\0') {
        fs::path base(exe_dir);
        candidates.push_back(base / "bin" / bin_name);
        candidates.push_back(base / "bin" / name / bin_name);
    }

    /* 2. PATH entries. */
    for (const auto& dir : split_path_env()) {
        candidates.push_back(dir / bin_name);
    }

    /* 3. Standard OS installation directories. */
#ifdef _WIN32
    if (name == "soffice" || name == "libreoffice") {
        candidates.emplace_back(R"(C:\Program Files\LibreOffice\program\soffice.exe)");
        candidates.emplace_back(R"(C:\Program Files (x86)\LibreOffice\program\soffice.exe)");
    } else if (name == "tesseract") {
        candidates.emplace_back(R"(C:\Program Files\Tesseract-OCR\tesseract.exe)");
        candidates.emplace_back(R"(C:\Program Files (x86)\Tesseract-OCR\tesseract.exe)");
        if (const char* local = std::getenv("LOCALAPPDATA")) {
            candidates.push_back(fs::path(local) / "Programs" / "Tesseract-OCR" / "tesseract.exe");
        }
    } else if (name == "ffmpeg") {
        candidates.emplace_back(R"(C:\FFMPEG\bin\ffmpeg.exe)");
        candidates.emplace_back(R"(C:\ffmpeg\bin\ffmpeg.exe)");
        candidates.emplace_back(R"(C:\Program Files\ffmpeg\bin\ffmpeg.exe)");
    }
#else
    if (name == "soffice" || name == "libreoffice") {
        candidates.emplace_back("/usr/bin/soffice");
        candidates.emplace_back("/usr/local/bin/soffice");
        candidates.emplace_back("/usr/lib/libreoffice/program/soffice");
        candidates.emplace_back("/snap/bin/libreoffice");
    } else if (name == "tesseract") {
        candidates.emplace_back("/usr/bin/tesseract");
        candidates.emplace_back("/usr/local/bin/tesseract");
    } else if (name == "ffmpeg") {
        candidates.emplace_back("/usr/bin/ffmpeg");
        candidates.emplace_back("/usr/local/bin/ffmpeg");
    }
#endif

    for (const auto& c : candidates) {
        if (file_exists(c)) {
            write_out(c.string(), out_path, out_cap);
            return 0;
        }
    }

    return 1; /* not found */
}

} /* extern "C" */
