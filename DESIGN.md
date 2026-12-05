# MindsWall design context

MindsWall is a quiet desktop utility for managing a personal wallpaper collection.
The interface should stay out of the way of the images, use clear English labels,
and make the current slideshow state easy to understand at a glance.

- Use a midnight-blue workspace with a sky-blue accent taken from the mascot,
  blue-violet secondary accents, soft borders, and generous spacing. Colors
  come from the role-named tokens described in `docs/theme.md`.
- Use the system UI font and consistent shared controls; reserve bright accents
  for the primary action, focus indicators, and active navigation.
- Use the MindsWall mascot from `src/images/` for the app identity and icons.
- Organize the application into Overview, Folders, Gallery, Monitors, History,
  Profiles, Editor, and Settings. Show loading,
  empty, error, and saved states explicitly; do not present planned features as
  working controls.
- Support keyboard navigation, visible focus, accessible labels, and reduced motion.
- Show transient feedback in a floating snackbar scoped to the active page;
  discard feedback from an earlier page when navigation changes.
- Keep image paths and settings local to the device.
