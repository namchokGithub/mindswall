# Developing MindsWall

## Layout

| Path | What it is |
| --- | --- |
| `crates/core` | Scanning, slideshow, settings, wallpapers, logs (Rust) |
| `crates/cli` | `mindswall.exe`, the CLI |
| `src-tauri` | The desktop app (Tauri 2) |
| `ui` | The desktop app's screens (React, TypeScript) |
| `installer` | MindsWall Setup, the custom installer; see [its README](../installer/README.md) |

## Desktop app

Install Node.js, Rust, and the Tauri Windows prerequisites (WebView2 and the
MSVC build tools), then from the repository root:

```powershell
npm.cmd --prefix ui install
npm.cmd --prefix ui run tauri dev
```

`npm.cmd --prefix ui run tauri build` builds `mindswall-desktop.exe` and the
NSIS installer. The CLI runs with `cargo run -p mindswall-cli -- --help`; see
[cli.md](cli.md).

## Checks

```powershell
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm.cmd --prefix ui run build
```

`src-tauri` and `installer` embed their screens, so build `ui` and
`installer/ui` (`npm --prefix <folder> run build`) before running Clippy or
the tests on the whole workspace. Windows-specific behavior must be checked on
Windows with [testing/windows-11-checklist.md](testing/windows-11-checklist.md).

## Continuous integration

`.github/workflows/ci.yml` runs on Windows for every push and pull request: it
builds both frontends, runs the checks above, and uploads the NSIS installer
and `mindswall-setup.exe` as workflow artifacts. Pushing a `v*.*.*` tag on the
`release` branch runs `.github/workflows/release.yml`, which builds the
installers and the portable ZIP into a draft GitHub Release; see
[releasing.md](releasing.md).

## More

- [requirements/requirement.md](requirements/requirement.md): scope,
  architecture, and roadmap.
- [progress.md](progress.md): phase checklist and decisions.
- [performance.md](performance.md): measuring CPU and memory.
