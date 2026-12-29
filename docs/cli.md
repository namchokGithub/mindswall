# MindsWall CLI

`mindswall.exe` (in the portable ZIP, or `cargo run -p mindswall-cli --` from
source) scans folders, sets wallpapers, and runs or controls the slideshow.
Wallpaper commands need Windows. Errors are reported on stderr.

## Scan and set

```powershell
mindswall scan "C:\Pictures"
mindswall scan --no-recursive "C:\Pictures" "D:\Wallpapers"
mindswall set "C:\Pictures\wallpaper.jpg"
mindswall random "C:\Pictures"
```

Scanning includes subfolders unless `--no-recursive` is given. Supported
extensions are JPG, JPEG, PNG, and BMP. If the desktop wallpaper API is not
available and the fit mode is Fill, a fallback changes the image and keeps the
current fit setting; other fit modes report an error.

## Slideshow

The CLI reads the same settings as the desktop app. To set them up by hand,
copy `config.example.json` and edit the folder paths (JSON paths need doubled
backslashes). The interval is in seconds (60–86400); set `shuffle` to `false`
for sequential order.

```powershell
New-Item -ItemType Directory -Force "$env:APPDATA\MindsWall\config"
Copy-Item config.example.json "$env:APPDATA\MindsWall\config\config.json"
mindswall run
```

Settings are read when the slideshow starts. Keep that terminal open; from
another terminal:

```powershell
mindswall status
mindswall next
mindswall previous
mindswall pause
mindswall resume
mindswall new-cycle
mindswall config show
```

`new-cycle` ends the current cycle of every slideshow and shows the first image
of a new one, so images already shown can appear again.

Press Ctrl+C to stop. When the desktop app starts its slideshow while `run` is
active, the CLI prints a message and exits, and the app continues with the
same image and paused state. The app and the CLI share the settings and a
per-user control pipe.

A portable build keeps its settings next to the programs instead; see
[installing.md](installing.md#3b-use-the-portable-zip).

## Collage report

`collage-report` simulates the slideshow on the sizes of the images in the
enabled folders of your settings and describes the combined wallpapers it
would make, to compare layouts and settings. It reads only image headers;
nothing is drawn, shown, or changed, and it works without Windows.

```powershell
mindswall collage-report
mindswall collage-report --layout adaptive --runs 2000
mindswall collage-report --layout grid --size 2560x1440 --seed 7
```

- `--layout`: `auto`, `justified`, `grid`, `adaptive`, or `row`; the
  configured layout by default (even when combining is turned off).
- `--runs`: wallpaper changes to simulate (1000 by default).
- `--size`: the monitor as `WIDTHxHEIGHT`; the primary monitor by default, or
  1920x1080 when it cannot be read.
- `--seed`: the shuffle; the same seed and images give the same report, so
  runs before and after a change can be compared.

The report shows how many wallpapers were shown alone or combined, the
layouts used, images per wallpaper, how much larger the largest cell is than
the smallest, how often one large image sits with smaller ones, where the
first image and the largest cell are (left, middle, or right third), the
largest crop per wallpaper, how much of the monitor is covered, and the most
common arrangements, written as nested splits: `V(a,b)` side by side,
`H(a,b)` one above the other, `L` one image. From source, build it with
`--release`; the Adaptive Mosaic is slow in a debug build.
