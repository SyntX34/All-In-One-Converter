fn main() {
    println!("cargo:rerun-if-changed=../../native/include/omni_native.h");
    println!("cargo:rerun-if-changed=../../native/src/analyzer.cpp");
    println!("cargo:rerun-if-changed=../../native/src/converters.cpp");
    println!("cargo:rerun-if-changed=../../native/src/hasher.cpp");

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .include("../../native/include")
        .file("../../native/src/analyzer.cpp")
        .file("../../native/src/converters.cpp")
        .file("../../native/src/hasher.cpp")
        .std("c++20")
        .warnings(true);

    build.compile("omni_native");
}
