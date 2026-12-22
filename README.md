# Mue Desktop
A small tray app that sets your wallpaper to a random [Mue](https://muetab.com) photo every so often.

Click the tray icon to change the wallpaper now, or to choose how often it changes, which categories and quality of photo to use, the theme, and whether Mue starts at login. Right-click it for the same as a normal menu, without the theme, which also works with screen readers. Linux only has the menu.

The next few photos are downloaded ahead of time, so that changing the wallpaper is quick.

Once a day, the app asks GitHub whether there is a newer version, and shows a link to it if there is.

Photos, settings and `log.txt` are in `com.muetab.desktop`, inside `%LOCALAPPDATA%` on Windows, `~/Library/Application Support` on macOS and `~/.local/share` on Linux.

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

## Releasing
Set the version in `Cargo.toml`, then push a tag for it, such as `v0.1.0`. GitHub Actions builds the installers and adds them to a draft release. Publishing it tells everyone with an older version about it.

The macOS app is signed and notarised if the repository has these secrets: `APPLE_SIGNING_IDENTITY`, `APPLE_CERTIFICATE` (a base64 `.p12` file), `APPLE_CERTIFICATE_PASSWORD`, `APPLE_ID`, `APPLE_PASSWORD` (an app-specific password) and `APPLE_TEAM_ID`. The Windows installer isn't signed yet.

To build an installer yourself:

```
cargo install --locked cargo-packager
cargo install --locked cargo-about --features cli
cargo about generate about.hbs -o target/THIRD-PARTY-LICENSES.txt
cargo build --release
cargo packager --release
```

## Credits
[Lexend Deca](https://fonts.google.com/specimen/Lexend+Deca) is licensed under the [SIL Open Font License](assets/fonts/OFL.txt). The shuffle icon is from [Lucide](https://lucide.dev), under the [ISC License](assets/img/LUCIDE-LICENSE.txt).
