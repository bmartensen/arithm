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
        // Expressions are nested data. The default of 1 MB leaves too little room for the
        // deepest ones that the parser accepts, above all in debug builds.
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    }
    println!("cargo:rerun-if-changed=media/Arithm.ico");
}
