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
mindswall config show
```

Press Ctrl+C to stop. When the desktop app starts its slideshow while `run` is
active, the CLI prints a message and exits, and the app continues with the
same image and paused state. The app and the CLI share the settings and a
per-user control pipe.

A portable build keeps its settings next to the programs instead; see
[installing.md](installing.md#3b-use-the-portable-zip).
