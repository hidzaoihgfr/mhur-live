fn main() {
    println!("cargo:rerun-if-changed=icone.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("icone.ico").set_language(0x040c);
        for (k, v) in [("ProductName", "MHUR Live"), ("FileDescription", "MHUR Live"), ("OriginalFilename", "MHUR Live.exe"), ("LegalCopyright", "")] {
            r.set(k, v);
        }
        r.compile().expect("icône");
    }
}
