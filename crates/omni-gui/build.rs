fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=../../resources/icons/app_icon.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../resources/icons/app_icon.ico");
        res.set("ProductName", "OmniConvert");
        res.set("FileDescription", "OmniConvert All-In-One Converter");
        res.set("LegalCopyright", "Copyright (C) 2026 SyntX34");
        res.set("CompanyName", "SyntX34");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Failed to embed Windows icon resource: {e}");
        }
    }
}
