fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("media/Arithm.ico");
        res.set("ProductName", "Arithm");
        res.set("FileDescription", "Arithm");
        res.set("LegalCopyright", "Copyright (c) Björn Martensen");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Failed to embed Windows resources: {err}");
        }
    }
    println!("cargo:rerun-if-changed=media/Arithm.ico");
}
