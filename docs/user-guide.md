# MindsWall user guide

How the desktop app works, page by page. For installing, see
[installing.md](installing.md); for where logs and caches are kept, see
[logs-and-caches.md](logs-and-caches.md).

## Window and tray

<img alt="MindsWall Window Tray" src="images/window-tray.png">

The window has no separate title bar: the sidebar runs to the top edge, and
minimize, maximize, and close buttons in the Windows 11 style float over the
top-right corner, follow the Light/Dark theme, and dim while the window is not
focused. Drag the sidebar or the top line of the page to move the window, and
double-click them to maximize or restore. The sidebar and the top line stay in
place while the page scrolls.

Closing the window releases its WebView to save memory while the app keeps
running in the system tray.

A left click on the tray icon opens a small panel above it (beside the
taskbar wherever it is, inside the screen): the current wallpaper and the
time to the next change, a heart to add it to favorites, **Previous**,
**Pause** or **Resume**, **Next**, **Shuffle**, the fit mode (select it to
choose another), **Combine**, and a slider for how often the picture changes.
The gear opens **Settings**, and **Statistics** and **Open MindsWall** open
the window. It follows the Light/Dark theme over a blurred, see-through
background (Windows acrylic), and closes with Escape, a click outside, or
another click on the icon. When it stays closed for a minute, its WebView is
released to save memory, so the next click opens it a moment slower.

A right click opens the tray menu; use it to open the window again, move
to the next or previous image, pause, add the current wallpaper to favorites, change how often the picture changes
(**Change picture every**), switch profiles, or quit. While the window is minimized, the app stops polling the
slideshow status.

Feedback appears in a temporary snackbar on the page where the action was
made, and is cleared when you go to another page. Only file names and paths
can be selected and copied.

## Folders

<img alt="MindsWall Folders" src="images/folders.png">

Use **Folders** to choose image folders (JPG, JPEG, PNG, and BMP), whether
each includes subfolders, and whether it is enabled. A newly added folder
starts turned off and without subfolders, so adding a large folder does not
scan everything under it at once: turn it on, and tick **Include subfolders**
if needed. Paths on **Folders** and
**Monitors** show only the last folder (for example `******\wallpapers`) so
the rest stays out of screenshots; select a path to copy the full path. Each
folder has an **Open folder** button, and removing a folder asks for
confirmation first.

A scan resolves each folder once instead of opening every image, so adding a
large folder stays quick; the same image reached through another spelling of a
folder, a nested folder, or a link to a folder is listed once, and so is a
file copied under another name or into another folder: files of the same
size compare their first 64 KB, and only those that match are compared in
full, so most files are never opened. Only identical files count; a resized
or re-saved copy is a different image. The first by path is kept. Copies
added while the slideshow runs are noticed at the next full scan (start,
saving settings, or **Rescan collection**). **Settings** > **Storage** >
**Duplicate files** shows how many copies the last scan skipped; **Check
again** forgets what was compared and scans again. Folders that cannot be read are
logged and skipped.

Disabling or removing the last enabled folder stops the slideshow and applies
the Windows image at `%SystemRoot%\Web\Wallpaper\Windows\img0.jpg`. Enabling a
folder again resumes a running slideshow; a paused one stays paused.

## Overview and the slideshow

<img alt="MindsWall Overview" src="images/overview.png">

Start the slideshow from **Overview**. It shows the current file name and its
position and total in the current cycle (enabled subfolders included, active
filters and exclusions applied). Shuffle avoids repeats until every image has
been shown, and the cycle continues after the app or Windows restarts (it is
saved in `data\cycle.json` at most every five minutes, so a restart may show
again the images of the last few minutes). By default every image has the same chance, so a
folder with many images shows up more often than a small one; **Settings** >
**Mix folders evenly** takes one image from each folder in turn instead (a
nested folder counts as its own folder), until the small folders are used up
for the cycle. **Quick settings** change the interval (1 minute to 24 hours) and
the fit mode. Select a preview to open the image details (location, size, and
dates); for a combined wallpaper, the arrows or the Left and Right keys move
through its images.

While the slideshow runs, enabled folders are watched: added, removed, or
renamed images update the collection about two seconds after the last change,
without a full rescan, and new images join the current cycle. Files still
being copied are picked up by a later change. An open window shows how many
images were added or removed. **Rescan collection** forces a full rescan.
**Start a new cycle** ends the current cycle of the main slideshow and of every
display with its own folders, changes the wallpaper, and shuffles every image
again, so images already shown can appear again; Previous still goes back.
Saving settings keeps the current cycle; the wallpaper changes only when the
current image leaves the collection or the fit mode changes. Images that
cannot be applied, such as deleted files, are skipped.

When the wallpaper is changed outside MindsWall, for example in the Windows
Settings app (a picture, solid colour, slideshow, or Spotlight), the slideshow
pauses at its next change instead of replacing it. Overview explains why it
paused, and **Resume** continues. A wallpaper set by another program, such as
the CLI `set` command, also pauses it.

## Gallery and History

<img alt="MindsWall Gallery" src="images/gallery.png">

**Gallery** loads images in pages with local thumbnails, including enabled
subfolders and applying filters and exclusions. Choose a large grid, compact
grid, or list; the choice is remembered on this device. Select an image to
preview it and see its details, set it as wallpaper, or exclude it. **Excluded**
restores individual images, and **Settings** restores all exclusions.
Exclusions ignore letter case and `/` or `\` separators.

**History** shows the 10 most recently applied images with thumbnails. Each
wallpaper appears once: when it is shown again, its entry moves to the top
(a combined wallpaper counts as the same only with the same images). Each
entry shows the file name and only its last folder (for example
`******\wallpapers`); select the folder to copy its full path. With
more than one display, each entry names its display, and a filter shows one
display.

## Favorites

<!-- Screenshot: images/favorites.png (see docs/images/README.md) -->

Keep up to 500 favorite wallpapers. Select the heart on a card on
**Overview** (the main slideshow or a monitor with its own folders), on an
image in the **Gallery**, or on a single image in **History**; select it
again to remove the favorite. The tray item **Favorite current wallpaper**
and the **Favorite the wallpaper under the pointer** shortcut (**Settings** >
**Keyboard shortcuts**, not set at first) do the same for the monitor under
the mouse pointer; an open window says what changed. A monitor with a solid
color has nothing to add.

A single image is kept by its path. A combined wallpaper is kept as a copy of
the combined image in `data\favorites` (one file of a few MB each, nothing
else is copied), so it looks the same and stays after the cache is cleared;
it can only be added while it is shown, since History does not keep the
combined image. When 500 are saved, remove some before adding more.

**Favorites** lists them, newest first, with filters for all, single, or
combined wallpapers, and how much space the saved combined images use. Select an
available favorite's thumbnail to open its preview and details (for a combined
wallpaper, use the arrows or Left and Right keys to move through its images).
**Set wallpaper** applies it immediately when one monitor is connected; with
more than one monitor, it opens a menu on the card to choose **All monitors** or
a specific monitor. A single image in the main collection applied to **All
monitors** while every monitor shares the main slideshow is shown through the
slideshow, which continues from it; anything else is set directly and replaced
at the next change. A favorite whose image was moved or deleted shows
**Missing** and can only be removed. Applying a favorite counts as a manual
change in **Statistics**.

## Statistics

<!-- Screenshot: images/statistics.png (see docs/images/README.md) -->

**Statistics** shows, for the last 7 days, the last 30 days, or all time:

- **Total runtime**, split into time with the window open and time in the
  tray, and **Wallpaper changes**, split into automatic changes (the timer)
  and manual ones (Next, Previous, the tray, shortcuts, the Gallery, History,
  or Choose image). **Wallpaper activity** charts the changes per day, or per
  month for all time.
- For all time: **Unique wallpapers**, **Top wallpapers** (switch between
  **Most displayed** and **Longest displayed**, with ranks, thumbnails that open
  the image preview and details, and folder paths; images in a combined
  wallpaper count too), changes and display time per monitor, the current and
  longest session, launches, and when counting began.
- **Library**: images, folders, and their size, separate cards for **Format**,
  **Resolution** (Full HD, QHD, 4K or more), and **Orientation**, **Collection
  coverage** (displayed vs. never displayed), **Largest image** with a thumbnail
  that opens the preview, and **Most used folders** with relative usage bars.
  Each image's header is read for this, so the first visit can take a moment
  with a large collection.
- **Combined wallpapers**: how many were made, how often each layout was
  used and how long it took on average, and the size of their cache.

Running time is counted about once a minute; time while the computer sleeps
is not counted. An image counts as displayed while it is the wallpaper, also
while the slideshow is paused, until another image replaces it or the
wallpaper is changed outside MindsWall. Showing the same image again, for
example after saving settings, is not a change. Images that are no longer in
the collection are forgotten at the next full scan (start, saving settings,
or **Rescan collection**), so turning a folder off forgets its images'
statistics.

Statistics stay on this computer in `data\stats.json`, written at most every
five minutes and when you quit from the tray, so a crash or shutdown may lose
the last few minutes. Paths are shown with only their last folder. **Record
statistics** turns recording off (what was recorded stays), and **Reset
statistics** deletes everything. Only the desktop app records statistics;
the CLI does not. This setting is not part of profiles.

## Combined wallpapers

<!-- Screenshot: images/combined.png (see docs/images/README.md) -->

**Combine images to fill the screen** (**Settings**, off by default) has five
choices under **Combine layout** (`collage.layout`):

- **Auto** (`auto`): picks the layout that suits each image, looking only at
  image sizes before planning: an image within 1% of the monitor's shape is
  shown as it is; one within the 15% crop limit is planned as a Grid (v3);
  otherwise Adaptive Mosaic (v4) is weighed against a layout that keeps every
  image whole — Side by side (v1) for portrait images on a landscape monitor,
  or Justified (v2). Only those one or two layouts are planned, and only the
  winner is drawn. Plans are scored on empty space (40%), crop (30%),
  balance (15%), and enlargement (15%). When nothing combines, the image is
  shown whole over a blurred, darkened copy of itself instead of with empty
  bars. The log names the layout used (`layout` in `combined wallpaper
  prepared`).

- **Justified (v2)** (`mosaic`, the default; called Mosaic before 1.0.1):
  when an image fitted alone would
  cover less than 80% of a monitor, such as a portrait image on a landscape
  monitor, it is shown with up to five other images from the next eight in the
  cycle, in one to three rows over a blurred, darkened copy of it, with an
  adjustable gap (0–32 px, default 4). A combination must cover clearly more
  (15 points) than the image alone. No image is enlarged more than twice, and
  images more than four times as wide as tall (or the reverse) are not added.
- **Grid (v3)** (`grid`): like the Windows lock screen, images fill the whole
  monitor with no empty space. MindsWall tries every way to split the monitor
  into cells for the image and up to four of the next eight in the cycle,
  side by side or one above the other. Stretching a split to the monitor
  crops every image by the same share, never more than 15% of its width or
  height (portrait images keep more of their top). Up to 5% of crop is
  free, so evenly sized cells win over one large image beside small ones;
  beyond that, more crop, uneven cells, and each extra image (more so beyond
  four) cost more, and no image is enlarged more than twice. The chosen
  split may be mirrored left to right or top to bottom, depending on the
  images, so the first image is not always at the top left. An image that already fits the
  monitor is shown as it is, and one that fits within the crop limit may fill
  it alone. When no split is close enough, the Justified layout is used for that
  image. Its gap (`collage.grid_gap`) is 0 by default.
- **Adaptive Mosaic (v4)** (`adaptive`): two to six images fill the whole
  monitor with no empty space, chosen for how well their shapes fit together
  rather than their order. Of the next 30 images in the cycle, the 7 that best
  complete the current image to the monitor's shape are considered. Layouts
  split the monitor recursively side by side or one above the other (a BSP
  tree), with split ratios from the images' shapes; the splits may then move
  toward evenly sized cells as long as no image loses more than 15%. Each
  layout gets a penalty: balance 35% (free up to the largest cell being 1.5
  times the smallest, full at 6 times), crop 30% (free up to 5%, then rising
  to the 15% limit), repetition 15% when its arrangement, mirrored or not, is
  one of the last five used, resolution (enlargement) 10%, cell shape 10%,
  and a little more for each image beyond four. Layouts within a small margin
  of the lowest penalty count as equally good, and the images decide which
  one is shown and whether it is mirrored left to right or top to bottom, so
  the first image is not always at the top left and similar images do not
  always get the same arrangement. Portrait images keep more of their top. When nothing fits,
  Grid (v3) is tried, then Justified (v2). It shares Grid's gap
  (`collage.grid_gap`, 0 by default). Images chosen from further ahead count
  as shown, so the cycle still has no repeats, but the shuffle order (and
  **Mix folders evenly**) is followed less closely.
- **Side by side (v1)** (`row`): a portrait image on a landscape monitor is
  shown with the next portrait images of the cycle, side by side at full
  height.

Images shown together count as shown; the others stay in the cycle. The
combined image is made at the monitor's resolution, works with every fit mode,
and applies immediately on startup, when monitor folders are added or removed,
or when combine settings change. **Previous** shows the same combination again.
Overview shows a "+N images" badge, and History notes how many images were
combined. Original files are never changed. This setting is not part of
profiles.

## Monitors

<img alt="MindsWall Monitor" src="images/monitor.png">

**Monitors** draws the display arrangement to scale with each display's
current wallpaper, its reported name, resolution, and whether it is primary.
The pencil button gives a display your own name (up to 40 characters), used in
Monitors, Overview, and History. **Choose image** applies an image to one
display until the next change.

A display can get its own folders. It then runs its own slideshow at the same
interval and with the same shuffle, filter, exclusion, and fit settings, while
other displays share the main slideshow. Next, Previous, and Pause apply to
every display; pointing at a display's card on Overview shows buttons that
change only that display. Displays that share the main slideshow, and every
display with the Span fit mode, change together.

A display can instead show a **Solid color** (black at first; pick another
with the color box). Windows can only set one solid colour for the whole
desktop, so MindsWall shows an image of that colour at the display's size. It
is set once, again when the display is reconnected, and is not added to
History; the main slideshow skips that display. A display has either its own
folders or a colour: choosing one replaces the other (after a confirmation
when folders would be removed), and **Use the main slideshow** returns it to
the main slideshow. The Span fit mode shows one image across every display,
so a colour has no effect with it. **Folders** still needs at least one
enabled folder to start the slideshow.

While any display has its own folders or a colour, monitors are checked every 10 seconds:
a reconnected display gets its image again, and a disconnected one is skipped.
Settings (folders, colour, and name) of disconnected displays stay under **Saved monitor settings** until
you **Forget** them or **Move** them to a connected display (for example after
a monitor moved to another port). Profiles do not include per-monitor folders
or names. Windows may keep records of displays that are not available; those
whose size cannot be read are skipped.

## Profiles

<img alt="MindsWall Profile" src="images/profiles.png">

**Profiles** saves named collections: folders, interval, shuffle, filters,
exclusions, and fit mode. Names have 1–26 characters. The active profile is
shown at the top of every page and checked in the tray **Profiles** submenu.
When its settings change, it is marked **changed**: **Update profile** saves
the current settings into it, and **Revert** applies the saved ones again.
**Rename** changes a profile's name (Enter saves, Escape cancels) without
changing its settings; an active profile stays active. **Export** and
**Import** save or restore settings and profiles as JSON; importing replaces
the current ones.

## Editor

<img alt="MindsWall Editor" src="images/editor.png">

The **Editor** creates a cached copy with optional crop, resize, blur, and dim;
the original stays untouched. The edited preview appears next to the original
at the same scale with both sizes. **Keep aspect ratio** (on by default) fills
in the other side when width or height changes; with it off, a warning shows
when the image would be stretched. **Clear** starts over. The Editor keeps its
work when you switch pages. A running slideshow may replace an edited
wallpaper at its next change.

## Settings

<img alt="MindsWall Settings" src="images/settings.png">

- **Shuffle wallpapers** and **Mix folders evenly** (only with shuffle; not
  part of profiles).
- **Theme**: Light, Dark, or System (follows the Windows app mode).
- **Start with Windows**: starts the app in the tray without a window
  (`--hidden`).
- **Keyboard shortcuts** for next, previous, pause, and adding the wallpaper
  under the mouse pointer to favorites (or removing it), recorded from the
  keyboard.
- Filters (fit, minimum resolution, orientation, aspect ratio), exclusions,
  and combined wallpapers.
- **Storage**: how much the caches hold, and **Clear cache**; see
  [logs-and-caches.md](logs-and-caches.md#caches).
- **Log file**: the current log, with **View log**, **Open folder**, and
  **Copy path**; see [logs-and-caches.md](logs-and-caches.md).

## Your data

Everything stays on this computer. Folders, images, and backup files are
chosen through Windows dialogs, and the app only reads or writes paths chosen
this way, or paths already in the collection, history, or settings. **About**
shows the version and opens only the project's fixed GitHub pages in your
browser; nothing is sent from the app.

If the settings file is invalid, it is renamed to
`config.json.invalid-<timestamp>` and defaults are used; an invalid history
file is renamed to `history.json.invalid-<timestamp>`. The original files are
kept.
