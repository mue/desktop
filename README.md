# Mue Desktop
A small tray app that sets your wallpaper to a random [Mue](https://muetab.com) photo every so often.

Click or right-click the tray icon to change the wallpaper now, or to choose how often it changes, which categories and quality of photo to use, the theme, and whether Mue starts at login. On Linux this is a normal tray menu.

The next few photos are downloaded ahead of time, so that changing the wallpaper is quick.

## Building
Install [Rust](https://rustup.rs), then run:

```
cargo build --release
```

The app is `target/release/mue-desktop` (`.exe` on Windows).

On Linux, install the GTK 3, Ayatana AppIndicator and xdo development packages first. On Debian and Ubuntu:

```
sudo apt install libgtk-3-dev libayatana-appindicator3-dev libxdo-dev
```

GNOME needs the [AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/) to show tray icons.

## Testing
```
cargo test
cargo test -- --ignored   # downloads a photo from the live API
```

## Credits
[Lexend Deca](https://fonts.google.com/specimen/Lexend+Deca) is licensed under the [SIL Open Font License](assets/fonts/OFL.txt). The shuffle icon is from [Lucide](https://lucide.dev) (ISC).
