//! Gives the Windows exe an icon and the details shown in its properties.

fn main() {
    println!("cargo:rerun-if-changed=assets/img/icon.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // The version comes from Cargo.toml.
    winresource::WindowsResource::new()
        .set_icon("assets/img/icon.ico")
        .set("ProductName", "Mue Desktop")
        // Task Manager and the Windows startup settings show this as the app's name.
        .set("FileDescription", "Mue Desktop")
        .set("CompanyName", "Mue")
        .set("LegalCopyright", "Copyright (c) 2026 The Mue Authors")
        .set("OriginalFilename", "mue-desktop.exe")
        .compile()
        .expect("could not add the exe's details");
}
