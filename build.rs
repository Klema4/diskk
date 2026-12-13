fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/icon.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Diskk");
        res.set("FileDescription", "Diskk — GPU-Accelerated Disk Usage Analyzer");
        res.set("LegalCopyright", "Apache-2.0");
        if let Err(err) = res.compile() {
            panic!("failed to compile Windows icon resource: {err}");
        }
    }
}
