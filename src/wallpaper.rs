use std::error::Error;

pub fn set(path: &str) -> Result<(), Box<dyn Error>> {
    #[cfg(target_os = "linux")]
    if std::env::var_os("SWAYSOCK").is_some() {
        return run("swaymsg", &[&format!("output * bg \"{path}\" fill")]);
    }

    ::wallpaper::set_from_path(path)?;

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
