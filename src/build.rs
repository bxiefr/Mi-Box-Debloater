fn main() {
    println!("cargo:rerun-if-changed=assets/mbd.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/mbd.ico");
        res.set("ProductName", "Mi Box Debloater");
        res.set("FileDescription", "Mi Box Debloater");
        res.compile().expect("Windows ikonu gömülemedi");
    }
}
