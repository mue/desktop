use std::path::PathBuf;

use auto_launch::{AutoLaunch, AutoLaunchBuilder, WindowsEnableMode};

pub fn auto_launch() -> AutoLaunch {
    AutoLaunchBuilder::new()
        .set_app_name("Mue Desktop")
        .set_app_path(&executable().to_string_lossy())
        .set_windows_enable_mode(WindowsEnableMode::CurrentUser)
        .build()
        .expect("start at login options are valid")
}

/// The file to run at login.
fn executable() -> PathBuf {
    let exe = std::env::current_exe().expect("no path to this executable");

    #[cfg(target_os = "linux")]
    if let (Some(image), Some(dir)) = (std::env::var_os("APPIMAGE"), std::env::var_os("APPDIR"))
        && exe.starts_with(dir)
    {
        return image.into();
    }
    exe
}
