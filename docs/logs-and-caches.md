# Logs, caches, and memory

Paths below are for an installed build. A portable build keeps the same
folders next to the programs; see [installing.md](installing.md#where-files-are-kept).

## Logs

Logs are in `%APPDATA%\MindsWall\data\logs`, one file each time the slideshow
starts, named after the local start time
(`mindswall-2026-11-27_10-34-58.log`). A slideshow still running at midnight
continues in a new file. Each file starts with a `log started` line naming the
program, its version, the Windows version, whether it is portable, and its
memory use. Every line is stamped with local time and its UTC offset. The
newest 100 files are kept, and files not written for 30 days are deleted.

**Settings** > **Log file** shows the current file with the Windows user name
hidden as `******`. **Copy path** copies the full path, **Open folder** opens
the folder, and **View log** shows the last 100 lines (user names hidden).
Logs contain local paths and file names; check them before sharing.

### What the log records

| Line | Fields |
| --- | --- |
| `wallpaper changed` | `path`, `combined`, `set_ms`, `history_ms` |
| `wallpaper change timing` | `combine_ms`, `total_ms` |
| `combined wallpaper prepared` | `monitor_ms`, `sizes_ms`, `plan_ms`, `render_ms` |
| `preview created` / `preview read from cache` | `ms` |
| `preview created with the combined wallpaper` | `ms` |
| `collection scanned` | `images`, `duplicates`, `scan_ms`, `filter_ms`, `duplicate_ms` |
| `settings reloaded` | `scan_ms`, `apply_ms` |
| `memory returned to Windows` | `before_mb`, `ram_mb`, `commit_mb` |
| `cache trimmed` / `cache cleared` | `files`, `freed_mb` |
| `window opened` / `window closed` | `ram_mb`, `commit_mb` |
| `monitor colour set` | `monitor`, `color` |
| `wallpaper changed outside MindsWall; slideshow paused` | – |

On Windows the timing lines also record memory: `ram_mb` (the current working
set), `peak_mb` (the highest so far), and `commit_mb` (private memory
committed, which keeps rising only if memory is never freed).

## Caches

Caches are in `%LOCALAPPDATA%\MindsWall\cache`. Each can be made again from
the original images, so trimming them only costs time later:

| Folder | Holds | Limit |
| --- | --- | --- |
| `thumbnails` | Gallery and History thumbnails | 5,000 files, 150 MB, unused for 30 days |
| `previews` | Overview previews (at most 1600×900) | 40 files, 60 MB, unused for 30 days |
| `collages` | Combined wallpapers | 10 most recent files |
| `edits` | Editor copies | 20 files, 300 MB, plus any listed in History |
| `solid` | Solid colour images for monitors | 16 most recent |

Every cache is trimmed when the app starts and when its window closes to the
tray (`cache trimmed`, with `files` and `freed_mb`); oldest files go first,
and a file counts as used again when it is shown. **Settings** > **Storage**
shows how much each cache holds, and **Clear cache** deletes them (`cache
cleared`). Trimming and clearing keep the wallpapers Windows shows now (a
combined wallpaper or solid colour lives in the cache) and the images in
History.

## Memory

Thumbnails, previews, and combined wallpapers decode JPEG images at 1/2, 1/4,
or 1/8 size when the result is shown smaller, and the Gallery builds at most
two thumbnails at a time. A combined wallpaper is drawn one image at a time
and scaled with `fast_image_resize` on 8-bit pixels. Images are not kept in
memory; the disk caches are used instead. While the window is open, a
combined wallpaper also writes its Overview preview from the image still in
memory, so Overview does not decode the saved wallpaper again; with the window
closed this step is skipped.

About two seconds after image work stops, and when the window closes to the
tray, the app returns unused memory to Windows. The app's manifest asks
Windows for the segment heap (Windows 10 version 2004 and later), which hands
freed memory back more readily. WebView2 runs as separate `msedgewebview2.exe`
processes, which the log does not count.

To measure CPU and memory, see [performance.md](performance.md).
