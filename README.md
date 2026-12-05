# MindsWall

A lightweight, local-first wallpaper manager for Windows 11. It works offline
and needs no administrator rights.

<img alt="MindsWall Overview" src="docs/images/overview.png">

## Features

- Slideshow from your own folders (JPG, JPEG, PNG, BMP), with shuffle that
  avoids repeats until every image has been shown.
- Per-monitor slideshows or solid colours, and combined wallpapers that fill
  the screen with several images.
- Gallery, favorites, history, statistics, filters, and exclusions; folders
  are watched for changes.
- Profiles, a simple image editor, keyboard shortcuts, and a tray icon.
- Pauses instead of overwriting when you change the wallpaper in Windows.
- A CLI for scanning, setting wallpapers, and controlling the slideshow.

## Status

Version 1.1.0 is in development; version 1.0.0 is available on GitHub Releases.

## Install

Releases offer MindsWall Setup (a per-user installer), the NSIS installer
as a fallback, and a portable ZIP. They are not code-signed, so Windows
SmartScreen may warn about them. See [docs/installing.md](docs/installing.md)
for checking, installing, the portable mode, upgrading, and uninstalling.

## Use

Add image folders in **Folders**, then start the slideshow from **Overview**.
Closing the window keeps MindsWall running in the tray. The
[user guide](docs/user-guide.md) covers every page, and the [CLI guide](docs/cli.md)
covers `mindswall.exe`.

## Build from source

Install Node.js, Rust, and the Tauri Windows prerequisites (WebView2 and the
MSVC build tools), then:

```powershell
npm.cmd --prefix ui install
npm.cmd --prefix ui run tauri dev
npm.cmd --prefix ui run tauri build
```

See [docs/development.md](docs/development.md) for the project layout, checks,
and CI.

To update the development version, run `node scripts/set-version.cjs 1.2.3`
from the repository root. See [releasing](docs/releasing.md) for the remaining
release steps.

## Documentation

- [Installing](docs/installing.md)
- [User guide](docs/user-guide.md)
- [CLI](docs/cli.md)
- [Logs, caches, and memory](docs/logs-and-caches.md)
- [Development](docs/development.md) and [releasing](docs/releasing.md)
- [MindsWall Setup](installer/README.md)
- [Changelog](CHANGELOG.md)

---

© 2026 Namchok Singhachai. MindsWall is released under the [MIT License](LICENSE).
