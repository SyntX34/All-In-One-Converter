fn main() {
    println!("cargo:rerun-if-changed=../../native/include/omni_native.h");
    println!("cargo:rerun-if-changed=../../native/src/analyzer.cpp");
    println!("cargo:rerun-if-changed=../../native/src/converters.cpp");
    println!("cargo:rerun-if-changed=../../native/src/hasher.cpp");
    println!("cargo:rerun-if-changed=../../native/src/pdf_engine.cpp");
    println!("cargo:rerun-if-changed=../../native/src/image_ops.cpp");
    println!("cargo:rerun-if-changed=../../native/src/data_engine.cpp");
    println!("cargo:rerun-if-changed=../../native/src/doc_scan.cpp");
    println!("cargo:rerun-if-changed=../../native/src/tool_locator.cpp");
    println!("cargo:rerun-if-changed=../../native/src/image_enhance.cpp");
    println!("cargo:rerun-if-changed=../../native/src/exif_inspector.cpp");

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .include("../../native/include")
        .file("../../native/src/analyzer.cpp")
        .file("../../native/src/converters.cpp")
        .file("../../native/src/hasher.cpp")
        .file("../../native/src/pdf_engine.cpp")
        .file("../../native/src/image_ops.cpp")
        .file("../../native/src/data_engine.cpp")
        .file("../../native/src/doc_scan.cpp")
        .file("../../native/src/tool_locator.cpp")
        .file("../../native/src/image_enhance.cpp")
        .file("../../native/src/exif_inspector.cpp")
        .std("c++20")
        .warnings(true);

    build.compile("omni_native");
}
