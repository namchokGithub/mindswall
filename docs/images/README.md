# Screenshots

Screenshots for the README and the guides. Each document has a hidden
`<!-- Screenshot: … -->` comment where its picture goes; replace the comment
with the Markdown line given below once the file is here.

## Shot list

| File | What to show | Used in | Markdown |
| --- | --- | --- | --- |
| `overview.png` | **Overview** with the slideshow playing: the current wallpaper card, the player, and Quick settings | `README.md` (top), `user-guide.md` (Overview) | see below |
| `window-tray.png` | The tray menu open next to the taskbar (Open MindsWall, Previous, Next, Pause, Resume, Favorite current wallpaper, Change picture every, Profiles, Quit) | `user-guide.md` (Window and tray) | `![The MindsWall tray menu](images/window-tray.png)` |
| `tray-flyout.png` | The tray flyout open above the tray icon, over a colorful desktop so the acrylic shows | `user-guide.md` (Window and tray) | `![The MindsWall tray flyout](images/tray-flyout.png)` |
| `folders.png` | **Folders** with two or three folders, one disabled | `user-guide.md` (Folders) | `![Folders with enabled and disabled folders](images/folders.png)` |
| `gallery.png` | **Gallery** in the large grid | `user-guide.md` (Gallery and History) | `![The Gallery grid](images/gallery.png)` |
| `favorites.png` | **Favorites** with a few single images and one combined wallpaper | `user-guide.md` (Favorites) | `![Favorite wallpapers](images/favorites.png)` |
| `statistics.png` | **Statistics** with a week of activity and the most displayed wallpapers | `user-guide.md` (Statistics) | `![Wallpaper statistics](images/statistics.png)` |
| `combined.png` | The desktop showing a Justified (v2) combined wallpaper: a portrait image with others over a blurred background | `user-guide.md` (Combined wallpapers) | `![A combined wallpaper in the Mosaic layout](images/combined.png)` |
| `monitors.png` | **Monitors** with two displays, one with its own folders | `user-guide.md` (Monitors) | `![Monitors with two displays](images/monitors.png)` |
| `profiles.png` | **Profiles** with two profiles, one active | `user-guide.md` (Profiles) | `![Profiles with an active profile](images/profiles.png)` |
| `editor.png` | **Editor** with an image picked and an edited preview next to it | `user-guide.md` (Editor) | `![The Editor with an original and an edited preview](images/editor.png)` |
| `settings.png` | **Settings** showing Theme, Start with Windows, and Combine | `user-guide.md` (Settings) | `![Settings](images/settings.png)` |
| `setup-install.png` | MindsWall Setup, **Installation settings** | `installing.md` (3a) | `![MindsWall Setup installation settings](images/setup-install.png)` |
| `setup-uninstall.png` | The uninstaller's confirmation screen | `installing.md` (Uninstall) | `![The MindsWall uninstaller](images/setup-uninstall.png)` |

The README is one folder up, so its path starts with `docs/`. For the
Overview picture, a light and a dark version (`overview.png` and
`overview-dark.png`) follow the reader's GitHub theme:

```html
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/overview-dark.png">
  <img alt="MindsWall Overview with the slideshow playing" src="docs/images/overview.png">
</picture>
```

In `user-guide.md` the same picture is
`![Overview with the slideshow playing](images/overview.png)`.

## Before taking them

- Use images you own or free ones (for example from Unsplash or Pexels), not
  personal or copyrighted photos. The repository is public.
- Check that no user name, private folder name, or personal monitor name is
  visible. The app hides the user name in paths as `******`; the log viewer
  and the desktop do not.
- Use the default window size (1120 × 760) and Windows 11 at 100% scaling, so
  every picture has the same scale. Leave the desktop and taskbar out except
  for `window-tray.png` and `combined.png`.
- Use the dark theme unless a light version is noted.
- Save PNG files about 1600 px wide or less and under 300 KB each (compress
  them, for example with TinyPNG or `oxipng`). They stay in the Git history.
- Name files in lowercase with hyphens, as in the list.
