fn main() {
    slint_build::compile("slint-project.json").expect("could not compile ui.slint");
    println!("cargo:rerun-if-changed=assets/img/icon.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    winresource::WindowsResource::new()
        .set_icon("assets/img/icon.ico")
        .set("ProductName", "Mue Desktop")
        .set("FileDescription", "Mue Desktop")
        .set("CompanyName", "Mue")
        .set("LegalCopyright", "Copyright (c) 2026 The Mue Authors")
        .set("OriginalFilename", "mue-desktop.exe")
        .compile()
        .expect("could not add the exe's details");
}
