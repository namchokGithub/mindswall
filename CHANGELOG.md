# Changelog

All notable changes to MindsWall are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). See
[docs/releasing.md](docs/releasing.md) for the release process.

## [Unreleased]

### Added

- **Overview** > **Start a new cycle** (and CLI `new-cycle`) ends the current
  cycle of every slideshow and changes the wallpaper, so images already shown
  can appear again; the new cycle is saved at once.

### Changed

- **History** shows each wallpaper once: showing or applying a wallpaper again
  moves it to the top instead of adding another entry, so the list holds the
  10 most recent different wallpapers. A combined wallpaper counts as the same
  only with the same images. Repeated entries already saved are merged.

## [1.3.0] - 2026-12-07

### Changed

- Grid (v3) and Adaptive Mosaic (v4) prefer evenly sized cells over one large
  image beside small ones: up to 5% of crop is free (the 15% limit stays),
  uneven cells and images beyond four cost more, and the layout may be
  mirrored, so the first image is no longer always at the top left. On a
  simulated collection with 70% portrait images, v4's median largest-to-
  smallest cell went from 3.1x to 1.8x, wallpapers of six images from 32% to
  11%, and the median largest crop from 0.7% to 6.9%; every wallpaper still
  fills the screen.

## [1.2.0] - 2026-12-05

### Added

- CLI `collage-report` simulates the slideshow on the collection's image
  sizes and describes the combined wallpapers it would make (layouts, images
  per wallpaper, cell balance, positions, crop, and common arrangements), to
  compare layouts and settings with a fixed seed.
- A left click on the tray icon opens a flyout over the taskbar with the
  current wallpaper, time to the next change, favorite, Previous, Pause, Next,
  Shuffle, fit mode, Combine, the change interval, and links to Statistics,
  Settings, and the window. It uses the app's theme over Windows acrylic and
  closes on Escape or a click outside; a right click still opens the menu.
- **Statistics** page (Wallpaper Insights): running time (window and tray),
  wallpaper changes (automatic and manual) per day or month, unique, most, and
  longest displayed wallpapers, per-monitor totals, sessions and launches,
  what the library holds (formats, resolutions, orientations, size, largest
  image, never displayed images, most used folders), and combined wallpapers
  by layout with their average time. Statistics stay on this computer in
  `data\stats.json`; they can be turned off or reset.
- **Favorites**: up to 500 favorite wallpapers, single images and combined
  wallpapers (saved as one image in `data\favorites`, so they stay after the
  cache is cleared). Add them with the heart on Overview, in the Gallery, or
  in History, from the tray (**Favorite current wallpaper**), or with a new
  keyboard shortcut that adds or removes the wallpaper on the monitor under
  the mouse pointer. **Favorites** applies them to every monitor or one.

### Changed

- The color palette follows the MindsWall mascot: a midnight-blue workspace
  with a sky-blue accent, blue-violet secondary accents, mint for success, and
  pink for favorites, in both the dark and light themes. The palette is
  described in [docs/theme.md](docs/theme.md).

### Fixed

- Active Shuffle and Combine tiles in the tray flyout kept dark text on a dark
  background in the light theme.

## [1.1.0] - 2026-12-01

### Added

- The same image file copied under another name or folder is shown once;
  files are compared by size, then their first 64 KB, then in full, so most
  are never opened. **Settings** > **Storage** shows how many copies were
  skipped, and **Check again** compares the files again.
- **Combine layout** > **Auto** picks Side by side, Justified, Grid, or Adaptive
  Mosaic for each image from its size, planning only the one or two that suit
  it, and shows an image that combines with nothing over a blurred copy of
  itself instead of empty bars.
- **Combine layout** > **Adaptive Mosaic (v4)** fills the screen with two to
  six images chosen for how well their shapes fit together, in balanced cells
  made by recursive splits, cropping each by at most 15% and avoiding the last
  five arrangements.
- **Combine layout** > **Grid (v3)** fills the whole screen with up to five
  images and no empty space, like the Windows lock screen, cropping each by at
  most 15%. Justified stays the default.
- **Combine layout** > **Mosaic (v2)** is now called **Justified (v2)**, after
  how it lays images out (rows of equal height); saved settings are kept.
- **Settings** > **Storage** shows the cache size and has **Clear cache**,
  which keeps the wallpapers shown now and images in History.
- Profiles can be renamed from **Profiles** > **Rename**; the active profile
  stays active and its settings are kept.
- **Monitors** > **Solid color** shows one colour on a display instead of a
  slideshow, while other displays keep theirs; it is not added to History.
- The slideshow cycle is saved, so images shown before a restart do not
  repeat until every image has been shown.
- **Settings** > **Mix folders evenly** takes one image from each folder in
  turn while shuffling, so small folders appear as often as large ones.
- The tray menu has **Change picture every** to change the interval without
  opening the window.

### Changed

- For long runs: the saved cycle is written at most every five minutes instead
  of at every change; folder changes are applied within 30 seconds even when
  files keep changing, and files other than images are ignored; the Gallery's
  image list is released when the window closes.
- Caches are smaller (thumbnails 5,000 files / 150 MB, previews 40 / 60 MB,
  edited copies 300 MB), unused thumbnails and previews are removed after 30
  days, and every cache is trimmed at startup and when the window closes.
- While the window is open, a combined wallpaper prepares its Overview preview
  as it is made, so the card updates without decoding the wallpaper again.
- History shows only the last folder of each image, like **Folders**; select
  it to copy the full path.
- A folder added on **Folders** starts turned off and without subfolders, so a
  large folder is not scanned until you turn it on.

## [1.0.0] - 2026-11-28

### Added

- MindsWall Setup, a per-user installer and uninstaller with its own window
  (install location, shortcuts, launch after installing, Start with Windows,
  updates, and an option to delete settings when uninstalling). The NSIS
  installer remains as a fallback.
- Portable mode: `portable.txt` next to the programs keeps all files in that
  folder.
- Desktop app (Tauri 2) with tray controls, folders, gallery, history,
  monitors, profiles, editor, hotkeys, and start with Windows.
- CLI for scanning, setting wallpapers, running the slideshow, and
  controlling a running slideshow over a per-user named pipe.
- Folder watcher that updates the collection without a full rescan.
- Per-monitor slideshow folders, with connected and disconnected monitors
  noticed while the slideshow runs.
- The desktop app takes over a slideshow started from the CLI.
- Closing the window releases the WebView; "Start with Windows" starts in
  the tray without a window.
- GitHub Actions CI on Windows and a tag-triggered release workflow.
- Settings shows the log file location with a button to copy it.
- Monitors shows each display's name, position, and current wallpaper in a
  to-scale arrangement; displays can be renamed, and saved settings of a
  disconnected display can be moved to another one.
- Overview shows a thumbnail per display while a display has its own folders,
  and History names and filters displays.
- Every page shows the active profile and whether its settings changed;
  profiles can be updated with the current settings or reverted, and the tray
  checks the active profile.
- Light, dark, and system themes, a custom title bar, a fixed sidebar, hidden
  scroll bars, custom dropdowns, text selection limited to file names and
  paths, and one spinner for every loading state.
- Overview shows a card for the main slideshow and for each display with its
  own folders (the whole image over a blurred copy, in up to three columns),
  and a display with its own folders can go to its next or previous image
  alone.
- Selecting the Overview preview or a display opens the image details; the
  preview no longer shows the folder path.
- The app shows how many images the folder watcher added or removed.
- Folder paths show only their last folder; selecting a path copies it.
- Folders and Monitors folders can be opened in File Explorer, and removing
  a folder or forgetting a monitor asks for confirmation.
- Monitor thumbnails and Overview cards keep the previous image while the new
  one loads, instead of flashing a placeholder.
- The Editor previews the chosen image with its size, compares it with the
  edited copy at the same scale, keeps the aspect ratio when resizing (or
  warns about stretching), and has a **Clear** button.
- Settings can open the log folder and show the last 100 log lines.
- Overview cards load cached, downscaled previews, and the log records how
  long each wallpaper change and preview takes.
- Image details of a combined wallpaper move through each of its images with
  arrows or the Left and Right keys.
- Adding a folder no longer opens every image to find duplicates, and the
  log records how long folder scans and settings reloads take.
- New profile names are limited to 50 characters.
- An About page shows the version and opens the source code, releases,
  issues, and license on GitHub.
- Thumbnails, previews, and combined wallpapers decode large JPEG images at a
  reduced size, the Gallery builds two thumbnails at a time, and timing log
  lines record memory use.
- Optional combined wallpapers: an image that leaves much of a monitor empty
  (portrait, square, or landscape on a portrait monitor) is shown with other
  images in up to three rows, like a mosaic, over a blurred background, with
  an adjustable gap; small images are never enlarged more than twice.
  **Combine layout** chooses between this mosaic and the original side-by-side
  portrait row.
