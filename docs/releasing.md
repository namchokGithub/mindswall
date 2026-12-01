# Releasing MindsWall

Releases are built by `.github/workflows/release.yml` when a version tag is
pushed. The workflow produces a draft GitHub Release; a maintainer reviews and
publishes it by hand.

## Branches

- `main` is for development. CI runs on pushes to `release` and pull requests
  targeting `release`.
- `release` holds only what has been released. It is updated by merging
  `main` into it and is never merged back, because everything starts on
  `main`.
- Version tags (`v<version>`) are made on `release`. The release workflow
  fails for a tag that is not on `release`.

```
main     ──●──●──●──●──●──●──
              \        \
release  ──────●────────●────
              v1.0.0   v1.1.0
```

On GitHub, protect `release` (no force pushes or deletion, CI must pass) and
limit who can create `v*` tags.

## Version bump

From the repository root, update the development version everywhere with:

```powershell
node scripts/set-version.cjs 1.2.3
```

Use the intended `major.minor.patch` version. The script validates the version
and the expected entries before writing files. It updates the README's
development version, UI footer, and the following files, which must match the
release tag:

- `crates/core/Cargo.toml`
- `crates/cli/Cargo.toml`
- `src-tauri/Cargo.toml`
- `src-tauri/tauri.conf.json`
- `ui/package.json` and `ui/package-lock.json`
- `installer/Cargo.toml`
- `installer/tauri.conf.json`
- `installer/ui/package.json` and `installer/ui/package-lock.json`
- `Cargo.lock`

1. On `main`, run the version script above and then `cargo check --locked`.
2. In `CHANGELOG.md`, rename `## [Unreleased]` to
   `## [<version>] - <YYYY-MM-DD>` and add a new empty `## [Unreleased]`
   section above it.
3. Commit, for example `chore(release): prepare <version>`, and push `main`.
4. Merge `main` into `release`, push it, and wait for CI to pass. Then tag
   `release` and push the tag:

   ```powershell
   git switch release
   git pull
   git merge --ff-only main
   git push origin release
   # Wait for CI on release to pass before continuing.
   git tag v<version>
   git push origin v<version>
   git switch main
   ```

   The first time, create the branch from `main` instead of merging:
   `git switch -c release`, then `git push -u origin release`.

   `--ff-only` stops if `release` has commits that are not on `main`, such
   as a hotfix that was not made on `main` first; see below.

## Hotfix

To fix a released version without releasing other work from `main`:

1. Fix and commit on `main` first, so the fix is not lost later.
2. Copy the fix to `release`, bump the patch version (for example 1.0.1) and
   the changelog there, then tag:

   ```powershell
   git switch release
   git cherry-pick <commit>
   # Update the versions and CHANGELOG.md for <version>, then commit.
   git tag v<version>
   git push origin release v<version>
   git switch main
   ```

3. Bring the version and changelog changes back to `main` (cherry-pick that
   commit), so the next release continues from them. After a hotfix,
   `release` has its own commits, so the next update of `release` is
   `git merge main` instead of `git merge --ff-only main`.

## What the workflow does

1. Runs the CI checks (format, Clippy, tests) through `ci.yml`.
2. Fails if any version above differs from the tag or `CHANGELOG.md` has no
   section for the version.
3. Builds the app and the NSIS installer with `npm --prefix ui run tauri
   build`, the CLI with `cargo build --release -p mindswall-cli`, and
   MindsWall Setup with `cargo build --release -p mindswall-setup` after
   building its screens (`npm --prefix installer/ui run build`) and setting
   `MINDSWALL_APP_EXE` to the release `mindswall-desktop.exe`, which the setup
   embeds.
4. Names MindsWall Setup `MindsWall_<version>_x64-setup.exe` and the NSIS
   installer `MindsWall_<version>_x64-nsis-setup.exe`, packages
   `MindsWall_<version>_x64_portable.zip` with `MindsWall.exe`,
   `mindswall-cli.exe`, `portable.txt`, `LICENSE`, and `README.md`, and writes
   `SHA256SUMS.txt`. Neither installer includes the CLI.
5. Uploads the files as a workflow artifact and attaches them to a draft
   release. Its notes are the changelog section followed by a fixed
   **Downloads** section that lists the files (GitHub adds the source code
   archives) and warns that the builds are not code-signed and may be blocked
   by SmartScreen, Smart App Control, or antivirus software, linking to the
   README steps.

MindsWall Setup (`installer/`, see its README) has its own window and needs
the WebView2 Runtime, which Windows 11 includes. The NSIS installer embeds the
WebView2 bootstrapper (`webviewInstallMode` `embedBootstrapper` in
`src-tauri/tauri.conf.json`), so it can install the runtime where it is
missing; the runtime itself still comes from Microsoft. The NSIS installer is
kept as a fallback while MindsWall Setup is new; both register under the same
**Settings** > **Apps** entry, so use one or the other. The portable build
needs the runtime already installed.

A setup built without `MINDSWALL_APP_EXE` (as `cargo build` and the CI checks
do) contains no app and refuses to install.

`portable.txt` next to the programs makes the build portable: settings,
history, logs, caches, and the WebView profile are kept in `config`, `data`,
and `cache` folders beside it (see `crates/core/src/paths.rs`). Neither build
needs administrator rights. Neither build is code-signed.

The user guide for these files is [installing.md](installing.md); update it
when the files or their behavior change.

The CI workflow also uploads `mindswall-setup.exe` as an artifact on pushes to
`release` and pull requests targeting `release`, for testing MindsWall Setup.

Before publishing the draft, install with MindsWall Setup and run the portable ZIP on
Windows 11 as a standard user, and try the changes listed in `CHANGELOG.md`.
