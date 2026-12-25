fn main() {
    /* Match Linux's 8 MB default stack on Windows MSVC so debug CLI parsing never overflows. */
    #[cfg(all(target_os = "windows", target_env = "msvc"))]
    println!("cargo:rustc-link-arg=/STACK:8388608");
}
