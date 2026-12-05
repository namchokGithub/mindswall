# Theme

MindsWall has a dark and a light theme, chosen in **Settings > Theme** (Light,
Dark, or System, which follows the Windows app mode). `ui/src/theme.ts` sets
`data-theme` on the page, and `ui/src/style.css` defines one set of color
tokens for each theme.

## Concept

The palette is taken from the MindsWall mascot:

- **Midnight blue** surfaces keep the workspace calm and let wallpapers stand
  out.
- **Sky blue** (`--accent`) is the mascot's highlight and marks the primary
  action, focus, links, and the selected item.
- **Blue violet** (`--accent-2`, `--accent-strong`) sits between the sky blue
  and the violet of the mascot, for hover borders, charts, sliders, and active
  toggles.
- **Mint** for success, **warm yellow** for warnings, **pink** for favorites
  (the mascot's cheeks), and **coral red** for errors.

The light theme uses the same hues with inverted lightness, adjusted so text
stays readable. Text drawn over wallpaper previews (`.preview`,
`.monitor-tile`) keeps the dark palette in both themes.

## Rules

- Use tokens by role (`var(--surface)`, `var(--accent)`); do not use raw color
  values in components. Exceptions: the Windows close button red and the
  shades over wallpaper images.
- Pair a fill with its `on-` token for text on it, for example `--accent` with
  `--on-accent`.
- When adding a token, add it to both themes and the wallpaper-preview block in
  `style.css`, and to this table.
- Keep body text at a contrast ratio of at least 4.5:1 against its background
  in both themes.

## Tokens

| Token | Dark | Light | Use |
|---|---|---|---|
| `--bg` | `#10121b` | `#f5f7fb` | Window background |
| `--bg-sidebar` | `#151824` | `#edf0f6` | Sidebar |
| `--surface` | `#1c202e` | `#ffffff` | Cards, panels, dialogs, menus |
| `--surface-muted` | `#222738` | `#e2e7f0` | Thumbnail placeholders |
| `--surface-hover` | `#22273a` | `#e1e5ef` | Navigation hover |
| `--surface-selected` | `#1f2540` | `#dde3f3` | Selected rows and the active profile |
| `--surface-raised` | `#252a3b` | `#e6e9f0` | Snackbar |
| `--control` | `#232838` | `#e3e7ef` | Buttons, inputs, selects |
| `--control-hover` | `#2c3246` | `#d4dae6` | Control hover |
| `--control-border` | `#363d54` | `#c3cad9` | Control borders |
| `--chip` | `#262c3f` | `#d8dde8` | Neutral chips |
| `--border` | `#2f354a` | `#d0d6e2` | Card and row borders |
| `--border-subtle` | `#262b3c` | `#dadfe8` | Dividers of the window frame |
| `--border-strong` | `#434b64` | `#b5bccc` | Status pill and snackbar borders |
| `--border-accent` | `#3f4766` | `#b6bfd6` | Preview and dialog borders |
| `--track` | `#434a62` | `#b3bac9` | Switch and spinner tracks |
| `--shadow` | `#00000099` | `#0000004c` | Dialog shadow |
| `--shadow-soft` | `#070a1480` | `#070a1440` | Menu and snackbar shadow |
| `--backdrop` | `#080a13c9` | `#080a1364` | Dialog backdrop |
| `--text-strong` | `#ffffff` | `#0b0d14` | Emphasized text, hover text |
| `--text` | `#eef1f8` | `#0d1018` | Body text |
| `--text-soft` | `#c5cadb` | `#272c3a` | Labels, flyout text |
| `--text-subtle` | `#a7adc2` | `#414759` | Secondary labels |
| `--text-secondary` | `#959cb4` | `#4c5266` | Paragraphs, navigation |
| `--text-muted` | `#8b92ab` | `#5a6075` | Hints, captions, paths |
| `--text-faint` | `#7b829b` | `#60667b` | Small decorative text |
| `--idle` | `#7a7f8c` | `#8f94a0` | Stopped status dot |
| `--accent` | `#8ad8ff` | `#075985` | Primary button, focus, links, icons |
| `--accent-hover` | `#b0e5ff` | `#0c6c9f` | Primary button hover |
| `--accent-muted` | `#7fc3e8` | `#0d5175` | Eyebrows, switch on |
| `--on-accent` | `#0b1a2a` | `#ffffff` | Text on `--accent` and `--danger` |
| `--accent-2` | `#7c8ef5` | `#2f3f9e` | Hover borders, charts, sliders |
| `--accent-strong` | `#5b5ea6` | `#4a4d94` | Active toggles |
| `--on-accent-strong` | `#ffffff` | `#ffffff` | Text on `--accent-strong` |
| `--accent-surface` | `#24304a` | `#d6e4f2` | Active navigation, pressed options |
| `--on-accent-surface` | `#cdeeff` | `#06324d` | Text on `--accent-surface` |
| `--accent-subtle` | `#22304a` | `#d9e7f3` | Icon tiles, count pills |
| `--preview-1` … `--preview-3` | `#2b3150` … `#151a2b` | `#c3c9df` … `#e5e9f2` | Empty preview gradient |
| `--preview-glow-1`, `--preview-glow-2` | `#8c7fd0`, `#4f6aa8` | `#4a3f8a`, `#7d93c4` | Empty preview glows |
| `--success` | `#7ce0c3` | `#1d6b55` | Success dots |
| `--success-text` | `#9be8d1` | `#165a46` | Success text and icons |
| `--success-bg` | `#173a33` | `#d6efe7` | Success pills |
| `--success-border` | `#24584b` | `#b5dfd2` | Success pill borders |
| `--warning` | `#f0c675` | `#7a5513` | Warnings, paused dot |
| `--warning-bg` | `#3b3120` | `#f1e6d0` | Warning pills |
| `--warning-border` | `#6e5a34` | `#d6c49c` | Warning pill borders |
| `--favorite` | `#ff8fb1` | `#b0284f` | Favorite hearts |
| `--danger` | `#ff7b8a` | `#b42335` | Errors, destructive buttons |
| `--danger-hover` | `#ff97a3` | `#c93a4b` | Destructive button hover |
