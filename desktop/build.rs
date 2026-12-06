fn main() {
    // Embed the app icon and version info in the Windows executable.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winres::WindowsResource::new();
        resource
            .set_icon("assets/app.ico")
            .set("ProductName", "OpenBill")
            .set("FileDescription", "OpenBill")
            .set("InternalName", "OpenBill")
            .set("OriginalFilename", "OpenBill.exe");
        resource
            .compile()
            .expect("Failed to compile Windows resources");
    }
}
