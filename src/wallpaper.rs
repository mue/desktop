//! Fills the gaps in the wallpaper crate.

use std::error::Error;

pub fn set(path: &str) -> Result<(), Box<dyn Error>> {
    // The crate starts another swaybg each time on Sway, and leaves the old ones running.
    #[cfg(target_os = "linux")]
    if std::env::var_os("SWAYSOCK").is_some() {
        return run("swaymsg", &[&format!("output * bg \"{path}\" fill")]);
    }

    ::wallpaper::set_from_path(path)?;

    // GNOME has a separate wallpaper for dark mode, which the crate doesn't set. Other
    // desktops don't have this setting, so failing is fine.
    #[cfg(target_os = "linux")]
    let _ = run(
        "gsettings",
        &[
            "set",
            "org.gnome.desktop.background",
            "picture-uri-dark",
            &format!("file://{path}"),
        ],
    );
    Ok(())
}

#[cfg(target_os = "linux")]
fn run(program: &str, args: &[&str]) -> Result<(), Box<dyn Error>> {
    let status = std::process::Command::new(program).args(args).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} failed: {status}").into())
    }
}
