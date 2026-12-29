//! Separate slideshows for monitors that have their own folders, and solid
//! colours for monitors that show one.
//!
//! The main slideshow covers every connected monitor without its own
//! folders or a colour. A monitor with its own folders runs its own
//! slideshow, which keeps its cycle while the monitor is disconnected and
//! continues when it returns. A monitor with a colour keeps that colour.

use crate::{config::Config, slideshow::Slideshow};
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
};

/// Where the main slideshow applies its wallpaper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SharedTarget {
    /// Every monitor, through a single desktop-wide call.
    Desktop,
    /// Only these monitors, one call each. Empty when every connected monitor
    /// has its own slideshow.
    Monitors(Vec<String>),
}

#[derive(Default)]
pub struct MonitorShows {
    shows: BTreeMap<String, Slideshow>,
    /// Monitors that show a solid colour.
    colors: BTreeMap<String, [u8; 3]>,
    connected: Vec<String>,
}

impl MonitorShows {
    /// Build or update the per-monitor slideshows from the configuration.
    /// Existing slideshows keep their cycle. A monitor whose folders contain
    /// no images is logged and falls back to the main slideshow. Returns the
    /// monitors whose slideshow was created or replaced.
    pub fn configure(&mut self, config: &Config) -> Vec<String> {
        let mut created = Vec::new();
        let mut configured = HashSet::new();
        for entry in &config.monitor_folders {
            if !entry.folders.iter().any(|folder| folder.enabled) {
                continue;
            }
            let images = match config.images_in(&entry.folders) {
                Ok(images) if !images.is_empty() => images,
                Ok(_) => {
                    tracing::warn!(monitor = %entry.monitor, "monitor folders contain no images");
                    continue;
                }
                Err(error) => {
                    tracing::warn!(monitor = %entry.monitor, %error, "could not scan monitor folders");
                    continue;
                }
            };
            configured.insert(entry.monitor.clone());
            let mix = config.mix_of(&entry.folders);
            let updated = self.shows.get_mut(&entry.monitor).is_some_and(|show| {
                let updated = show.update(images.clone(), config.shuffle).is_ok();
                show.set_mix(mix);
                updated
            });
            if !updated && let Ok(mut show) = Slideshow::new(images, config.shuffle) {
                show.set_mix(mix);
                self.shows.insert(entry.monitor.clone(), show);
                created.push(entry.monitor.clone());
            }
        }
        self.shows.retain(|monitor, _| configured.contains(monitor));
        self.colors = config
            .monitor_colors
            .iter()
            .filter(|entry| !self.shows.contains_key(&entry.monitor))
            .filter_map(|entry| Some((entry.monitor.clone(), crate::solid::parse(&entry.color)?)))
            .collect();
        created
    }

    /// Whether any monitor has its own folders or a colour configured, which
    /// means the connected monitors must be tracked.
    pub fn is_configured(config: &Config) -> bool {
        !config.monitor_colors.is_empty()
            || config
                .monitor_folders
                .iter()
                .any(|entry| entry.folders.iter().any(|folder| folder.enabled))
    }

    /// Record the connected monitors. Returns the monitors that were not
    /// connected before.
    pub fn set_connected(&mut self, monitors: Vec<String>) -> Vec<String> {
        let added = monitors
            .iter()
            .filter(|monitor| !self.connected.contains(monitor))
            .cloned()
            .collect();
        self.connected = monitors;
        added
    }

    pub fn connected(&self) -> &[String] {
        &self.connected
    }

    /// The connected monitors that run their own slideshow.
    pub fn active(&self) -> Vec<String> {
        self.connected
            .iter()
            .filter(|monitor| self.shows.contains_key(*monitor))
            .cloned()
            .collect()
    }

    /// Whether `monitor` shows its own slideshow or a colour rather than the
    /// main slideshow.
    fn is_separate(&self, monitor: &str) -> bool {
        self.shows.contains_key(monitor) || self.colors.contains_key(monitor)
    }

    pub fn shared_target(&self) -> SharedTarget {
        if !self
            .connected
            .iter()
            .any(|monitor| self.is_separate(monitor))
        {
            SharedTarget::Desktop
        } else {
            SharedTarget::Monitors(
                self.connected
                    .iter()
                    .filter(|monitor| !self.is_separate(monitor))
                    .cloned()
                    .collect(),
            )
        }
    }

    /// Show the colour of each of `monitors` that has one. Errors are logged
    /// so one monitor cannot stop the others.
    pub fn apply_colors(
        &self,
        monitors: &[String],
        apply: &impl Fn(&str, [u8; 3]) -> Result<(), String>,
    ) {
        for monitor in monitors {
            if let Some(color) = self.colors.get(monitor)
                && let Err(error) = apply(monitor, *color)
            {
                tracing::warn!(%monitor, %error, "monitor colour update failed");
            }
        }
    }

    pub fn current(&self, monitor: &str) -> Option<&Path> {
        self.shows.get(monitor).and_then(Slideshow::current)
    }

    /// Advance every connected monitor's slideshow. Errors are logged so one
    /// monitor cannot stop the others.
    pub fn advance(&mut self, apply: &impl Fn(&str, &Path) -> Result<(), String>) {
        for monitor in self.active() {
            if let Some(show) = self.shows.get_mut(&monitor)
                && let Err(error) = show.next_available(|path| apply(&monitor, path))
            {
                tracing::warn!(%monitor, %error, "monitor wallpaper update failed");
            }
        }
    }

    /// Like [`MonitorShows::advance`], but `apply` also receives each
    /// monitor's unplayed images and returns those it showed together with
    /// the new image (see [`Slideshow::next_available_with`]).
    pub fn advance_with(
        &mut self,
        apply: &impl Fn(&str, &Path, Option<&[PathBuf]>) -> Result<Vec<PathBuf>, String>,
    ) {
        for monitor in self.active() {
            if let Some(show) = self.shows.get_mut(&monitor)
                && let Err(error) =
                    show.next_available_with(|path, upcoming| apply(&monitor, path, upcoming))
            {
                tracing::warn!(%monitor, %error, "monitor wallpaper update failed");
            }
        }
    }

    /// End the cycle of every per-monitor slideshow; see
    /// [`Slideshow::new_cycle`].
    pub fn new_cycle(&mut self) {
        for show in self.shows.values_mut() {
            show.new_cycle();
        }
    }

    /// Every image of the per-monitor slideshows; an image in several of
    /// them is listed once per slideshow.
    pub fn images(&self) -> impl Iterator<Item = &PathBuf> {
        self.shows.values().flat_map(Slideshow::images)
    }

    /// The slideshow of a monitor with its own folders.
    pub fn show(&self, monitor: &str) -> Option<&Slideshow> {
        self.shows.get(monitor)
    }

    /// The images shown so far in each per-monitor slideshow's cycle.
    pub fn played(&self) -> std::collections::BTreeMap<String, Vec<PathBuf>> {
        self.shows
            .iter()
            .map(|(monitor, show)| (monitor.clone(), show.played()))
            .collect()
    }

    /// Continue the cycles saved with [`MonitorShows::played`].
    pub fn restore(&mut self, played: &std::collections::BTreeMap<String, Vec<PathBuf>>) {
        for (monitor, show) in &mut self.shows {
            if let Some(paths) = played.get(monitor) {
                show.restore(paths);
            }
        }
    }

    /// The slideshow of a connected monitor, or why it has none.
    fn active_show(&mut self, monitor: &str) -> Result<&mut Slideshow, String> {
        if !self.connected.iter().any(|connected| connected == monitor) {
            return Err("This monitor is not connected".into());
        }
        self.shows
            .get_mut(monitor)
            .ok_or_else(|| "This monitor shares the main slideshow".into())
    }

    /// Move only `monitor` forward; see [`MonitorShows::advance_with`].
    /// Fails when the monitor is not connected or has no own slideshow.
    pub fn advance_one(
        &mut self,
        monitor: &str,
        apply: &impl Fn(&str, &Path, Option<&[PathBuf]>) -> Result<Vec<PathBuf>, String>,
    ) -> Result<PathBuf, String> {
        self.active_show(monitor)?
            .next_available_with(|path, upcoming| apply(monitor, path, upcoming))
    }

    /// Go back only on `monitor`. Fails when it has no earlier image.
    pub fn previous_one(
        &mut self,
        monitor: &str,
        apply: &impl Fn(&str, &Path) -> Result<(), String>,
    ) -> Result<PathBuf, String> {
        self.active_show(monitor)?
            .previous_available(|path| apply(monitor, path))
            .unwrap_or_else(|| Err("No previous wallpaper on this monitor".into()))
    }

    /// Go back on every connected monitor that has an earlier image.
    pub fn previous(&mut self, apply: &impl Fn(&str, &Path) -> Result<(), String>) {
        for monitor in self.active() {
            if let Some(show) = self.shows.get_mut(&monitor)
                && let Some(Err(error)) = show.previous_available(|path| apply(&monitor, path))
            {
                tracing::warn!(%monitor, %error, "monitor wallpaper update failed");
            }
        }
    }

    /// Show the current image again on each of `monitors` that runs its own
    /// slideshow, or its next image when it has none yet.
    pub fn reapply(
        &mut self,
        monitors: &[String],
        apply: &impl Fn(&str, &Path) -> Result<(), String>,
    ) {
        self.reapply_with(
            monitors,
            &|monitor, path, _| apply(monitor, path).map(|()| Vec::new()),
            &|monitor, path, _| apply(monitor, path).map(|()| Vec::new()),
        );
    }

    /// Like [`MonitorShows::reapply`], passing unplayed companions so combined
    /// wallpapers can be built on the first show or after a reload.
    pub fn reapply_with(
        &mut self,
        monitors: &[String],
        reapply: &impl Fn(&str, &Path, &[PathBuf]) -> Result<Vec<PathBuf>, String>,
        next: &impl Fn(&str, &Path, Option<&[PathBuf]>) -> Result<Vec<PathBuf>, String>,
    ) {
        for monitor in monitors {
            let Some(show) = self.shows.get_mut(monitor) else {
                continue;
            };
            let result = match show.reapply_with(|path, upcoming| reapply(monitor, path, upcoming))
            {
                Some(Ok(path)) => Ok(path),
                _ => show.next_available_with(|path, upcoming| next(monitor, path, upcoming)),
            };
            if let Err(error) = result {
                tracing::warn!(%monitor, %error, "monitor wallpaper update failed");
            }
        }
    }

    /// Apply folder watcher changes to every per-monitor slideshow. A
    /// connected monitor whose current image was removed moves on. Returns
    /// whether any collection changed.
    pub fn apply_file_changes(
        &mut self,
        config: &Config,
        changed: &HashSet<PathBuf>,
        apply: &impl Fn(&str, &Path) -> Result<(), String>,
    ) -> bool {
        self.apply_file_changes_with(config, changed, &|monitor, path, _| {
            apply(monitor, path).map(|()| Vec::new())
        })
    }

    /// Like [`MonitorShows::apply_file_changes`], passing unplayed companions
    /// when a monitor moves on to a new image.
    pub fn apply_file_changes_with(
        &mut self,
        config: &Config,
        changed: &HashSet<PathBuf>,
        apply: &impl Fn(&str, &Path, Option<&[PathBuf]>) -> Result<Vec<PathBuf>, String>,
    ) -> bool {
        let mut any = false;
        for entry in &config.monitor_folders {
            let Some(show) = self.shows.get_mut(&entry.monitor) else {
                continue;
            };
            let images = config.apply_changes_in(&entry.folders, show.images(), changed);
            if images.as_slice() == show.images() {
                continue;
            }
            any = true;
            let current = show.current().map(Path::to_path_buf);
            if images.is_empty() || show.update(images, config.shuffle).is_err() {
                tracing::warn!(monitor = %entry.monitor, "monitor folders no longer contain images");
                continue;
            }
            let connected = self.connected.contains(&entry.monitor);
            if connected
                && current.is_some_and(|path| !show.contains(&path))
                && let Err(error) =
                    show.next_available_with(|path, upcoming| apply(&entry.monitor, path, upcoming))
            {
                tracing::warn!(monitor = %entry.monitor, %error, "monitor wallpaper update failed");
            }
        }
        any
    }
}
