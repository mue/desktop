![A new wallpaper, whenever you like. Mue Desktop open from the tray, with how often to change the wallpaper](.github/banner.webp)

<h1 align="center">Mue Desktop</h1>

<p align="center">A small tray app that sets your wallpaper to a new Mue photo every so often.</p>

<p align="center">
  <a href="https://muetab.com/desktop">Website</a> ·
  <a href="https://github.com/mue/desktop/releases">Releases</a> ·
  <a href="https://discord.gg/zv8C9F8">Discord</a>
</p>

It is for people who like the photos in [Mue](https://github.com/mue/mue) and want them on their desktop too.

## Installing

Download it from [muetab.com/desktop](https://muetab.com/desktop) or the [releases page](https://github.com/mue/desktop/releases).

- Windows 10 and 11
- macOS, on Apple Silicon and Intel
- Linux, with a tray that supports StatusNotifierItem. GNOME needs the [AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/) for this.

Windows and Linux have x64 and ARM64 versions. So far, the app has mostly been tested on Windows 11, so please [report any problems](https://github.com/mue/desktop/issues) on other systems.

## Usage

Click the tray icon to change the wallpaper now, or to choose how often it changes, which categories and quality of photo to use, the theme, and whether Mue starts at login. This works with screen readers. Linux has a normal menu instead, without the theme.

The next few photos are downloaded ahead of time, so that changing the wallpaper is quick.

Once a day, the app asks GitHub whether there is a newer version, and shows a link to it if there is.

Photos, settings and `log.txt` are in `com.muetab.desktop`, inside `%LOCALAPPDATA%` on Windows, `~/Library/Application Support` on macOS and `~/.local/share` on Linux.

## Development

Install [Rust](https://rustup.rs), then run:

```bash
cargo build --release
```

The app is `target/release/mue-desktop` (`.exe` on Windows).

On Linux, install the Fontconfig development package first. On Debian and Ubuntu:

```bash
sudo apt install libfontconfig-dev
```

### Testing

```bash
cargo test
cargo test -- --ignored   # downloads a photo from the live API
```

### Formatting and linting

```bash
cargo fmt
cargo clippy --all-targets
```

`cargo fmt` doesn't format the `.slint` files. For those, install [`slint-lsp`](https://github.com/slint-ui/slint/releases) 1.19.1 and run `slint-lsp format -i` with the paths of the files, or format them with the Slint extension for your editor. CI checks all of this.

## Releasing

Set the version in `Cargo.toml`, then push a tag for it, such as `v0.1.0`. GitHub Actions builds the installers and adds them to a draft release. Publishing it tells everyone with an older version about it.

The macOS app is signed and notarised if the repository has these secrets: `APPLE_SIGNING_IDENTITY`, `APPLE_CERTIFICATE` (a base64 `.p12` file), `APPLE_CERTIFICATE_PASSWORD`, `APPLE_ID`, `APPLE_PASSWORD` (an app-specific password) and `APPLE_TEAM_ID`. The Windows installer isn't signed yet.

To build an installer yourself:

```bash
cargo install --locked cargo-packager
cargo install --locked cargo-about --features cli
cargo build --release
cargo about generate about.hbs -o target/THIRD-PARTY-LICENSES.txt
cargo packager --release
```

## Help and contributing

Ask questions and share ideas on [Discord](https://discord.gg/zv8C9F8). Found a bug? [Open an issue](https://github.com/mue/desktop/issues). For a security problem, follow our [security policy](https://github.com/mue/.github/blob/main/SECURITY.md) instead.

Pull requests are welcome. Read the [contributing guidelines](https://github.com/mue/.github/blob/main/CONTRIBUTING.md) and our [Code of Conduct](https://github.com/mue/.github/blob/main/CODE_OF_CONDUCT.md) first.

## Credits

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)

[Lexend Deca](https://fonts.google.com/specimen/Lexend+Deca) is licensed under the [SIL Open Font License](assets/fonts/OFL.txt). The shuffle icon is from [Lucide](https://lucide.dev), under the [ISC License](assets/img/LUCIDE-LICENSE.txt).

## License

[MIT](LICENSE) © The Mue Authors
