//! Usage statistics, kept only on this computer in `data\stats.json`.
//!
//! The desktop app counts how long it runs (and how long its window is
//! open), which wallpapers it shows, for how long, and how combined
//! wallpapers are made. Running time is counted about once a minute; a longer
//! gap between two counts means the computer slept, and that gap is not
//! counted. An image counts as displayed while it is the wallpaper, paused
//! or not. The file is written at most every five minutes and when the app
//! quits, so a crash loses at most a few minutes.

use chrono::{DateTime, Datelike, Days, Local, NaiveDate, TimeDelta};
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, Once};
use std::time::Duration;

/// How often running time is counted.
const TICK: Duration = Duration::from_secs(60);
/// A longer gap between two counts means the computer slept.
const MAX_GAP_SECS: i64 = 150;
/// The file is written every this many counts when something changed.
const SAVE_EVERY_TICKS: u32 = 5;
/// Daily totals older than this are dropped; the all-time totals keep them.
const KEEP_DAYS: u64 = 400;
/// Rows in each "most" list.
const TOP: usize = 5;
/// Months in the all-time activity chart.
const MONTHS: usize = 24;
/// The target of the main slideshow, as opposed to a monitor's own.
pub const MAIN: &str = "main";

/// Totals for one local day.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Day {
    pub changes: u64,
    pub manual: u64,
    pub runtime_secs: u64,
    pub window_secs: u64,
}

/// How often and how long one image was displayed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImageStat {
    pub shown: u64,
    pub secs: u64,
    /// When it was last displayed, in Unix seconds.
    pub last: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MonitorStat {
    pub changes: u64,
    pub secs: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutStat {
    pub count: u64,
    pub total_ms: u64,
}

/// Everything saved in `stats.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
    pub version: u32,
    /// The first launch counted, in Unix seconds; 0 when unknown.
    pub first_launch: i64,
    pub launches: u64,
    pub runtime_secs: u64,
    pub window_secs: u64,
    pub longest_session_secs: u64,
    pub changes: u64,
    pub manual: u64,
    /// Daily totals by local date (`YYYY-MM-DD`).
    pub days: BTreeMap<String, Day>,
    pub images: HashMap<PathBuf, ImageStat>,
    /// By monitor, or [`MAIN`] for the main slideshow.
    pub monitors: BTreeMap<String, MonitorStat>,
    /// Combined wallpapers by layout.
    pub layouts: BTreeMap<String, LayoutStat>,
}

/// The statistics and what is shown now.
#[derive(Debug, Default)]
struct Recorder {
    stats: Stats,
    enabled: bool,
    window_open: bool,
    session_secs: u64,
    last_count: Option<DateTime<Local>>,
    /// The images each target shows now.
    shown: BTreeMap<String, Vec<PathBuf>>,
    dirty: bool,
}

fn date_key(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

impl Recorder {
    fn day(&mut self, now: DateTime<Local>) -> &mut Day {
        self.stats
            .days
            .entry(date_key(now.date_naive()))
            .or_default()
    }

    fn launch(&mut self, now: DateTime<Local>) {
        self.last_count = Some(now);
        if !self.enabled {
            return;
        }
        self.stats.launches += 1;
        if self.stats.first_launch == 0 {
            self.stats.first_launch = now.timestamp();
        }
        self.dirty = true;
    }

    /// Count the time since the last count: running time, window time, and
    /// the display time of every image shown now.
    fn count(&mut self, now: DateTime<Local>) {
        let Some(last) = self.last_count else {
            self.last_count = Some(now);
            return;
        };
        let secs = (now - last).num_seconds();
        if !self.enabled || !(0..=MAX_GAP_SECS).contains(&secs) {
            // Disabled, the clock moved back, or the computer slept.
            self.last_count = Some(now);
            return;
        }
        if secs == 0 {
            return;
        }
        // Keep the fraction of a second for the next count.
        self.last_count = Some(last + TimeDelta::seconds(secs));
        let secs = secs as u64;
        self.stats.runtime_secs += secs;
        self.session_secs += secs;
        self.stats.longest_session_secs = self.stats.longest_session_secs.max(self.session_secs);
        let window = self.window_open;
        let day = self.day(now);
        day.runtime_secs += secs;
        if window {
            day.window_secs += secs;
            self.stats.window_secs += secs;
        }
        for (target, images) in &self.shown {
            self.stats.monitors.entry(target.clone()).or_default().secs += secs;
            for image in images {
                self.stats.images.entry(image.clone()).or_default().secs += secs;
            }
        }
        self.dirty = true;
    }

    fn shown(&mut self, now: DateTime<Local>, target: &str, images: Vec<PathBuf>, manual: bool) {
        self.count(now);
        // Showing the same images again, for example after the settings
        // were saved, is not a change.
        if !self.enabled || self.shown.get(target) == Some(&images) {
            return;
        }
        self.stats.changes += 1;
        if manual {
            self.stats.manual += 1;
        }
        let day = self.day(now);
        day.changes += 1;
        if manual {
            day.manual += 1;
        }
        self.stats
            .monitors
            .entry(target.to_owned())
            .or_default()
            .changes += 1;
        for image in &images {
            let stat = self.stats.images.entry(image.clone()).or_default();
            stat.shown += 1;
            stat.last = now.timestamp();
        }
        self.shown.insert(target.to_owned(), images);
        self.dirty = true;
    }

    fn hide(&mut self, now: DateTime<Local>, target: Option<&str>) {
        self.count(now);
        match target {
            Some(target) => {
                self.shown.remove(target);
            }
            None => self.shown.clear(),
        }
    }

    fn combined(&mut self, layout: &str, ms: u64) {
        if !self.enabled {
            return;
        }
        let stat = self.stats.layouts.entry(layout.to_owned()).or_default();
        stat.count += 1;
        stat.total_ms += ms;
        self.dirty = true;
    }

    fn keep_only(&mut self, images: &HashSet<PathBuf>) {
        // An empty collection means the slideshow stopped, not that every
        // image was removed.
        if images.is_empty() {
            return;
        }
        let before = self.stats.images.len();
        self.stats.images.retain(|path, _| images.contains(path));
        if self.stats.images.len() != before {
            self.dirty = true;
        }
    }

    fn reset(&mut self, now: DateTime<Local>) {
        self.stats = Stats {
            first_launch: now.timestamp(),
            launches: 1,
            ..Stats::default()
        };
        self.session_secs = 0;
        self.last_count = Some(now);
        self.shown.clear();
        self.dirty = true;
    }

    fn trim_days(&mut self, now: DateTime<Local>) {
        let Some(oldest) = now.date_naive().checked_sub_days(Days::new(KEEP_DAYS)) else {
            return;
        };
        let oldest = date_key(oldest);
        self.stats.days.retain(|date, _| *date >= oldest);
    }

    fn report(&self, now: DateTime<Local>, days: Option<u32>) -> Report {
        let stats = &self.stats;
        let today = now.date_naive();
        let mut report = Report {
            enabled: self.enabled,
            days,
            session_secs: self.session_secs,
            launches: stats.launches,
            first_launch: stats.first_launch,
            longest_session_secs: stats.longest_session_secs,
            unique: stats.images.values().filter(|stat| stat.shown > 0).count(),
            combined: stats.layouts.values().map(|stat| stat.count).sum(),
            ..Report::default()
        };
        match days {
            Some(count) => {
                let count = count.clamp(1, 366);
                for back in (0..u64::from(count)).rev() {
                    let Some(date) = today.checked_sub_days(Days::new(back)) else {
                        continue;
                    };
                    let key = date_key(date);
                    let day = stats.days.get(&key).cloned().unwrap_or_default();
                    report.runtime_secs += day.runtime_secs;
                    report.window_secs += day.window_secs;
                    report.changes += day.changes;
                    report.manual += day.manual;
                    report.activity.push(Bucket {
                        label: key,
                        changes: day.changes,
                        runtime_secs: day.runtime_secs,
                    });
                }
            }
            None => {
                report.runtime_secs = stats.runtime_secs;
                report.window_secs = stats.window_secs;
                report.changes = stats.changes;
                report.manual = stats.manual;
                let mut months: BTreeMap<String, Bucket> = BTreeMap::new();
                // Every month from the first one recorded (at most the last
                // 24) up to this one, so empty months show too.
                let first = stats
                    .days
                    .keys()
                    .next()
                    .and_then(|key| NaiveDate::parse_from_str(key, "%Y-%m-%d").ok())
                    .unwrap_or(today);
                let mut month = (today.year(), today.month());
                for _ in 0..MONTHS {
                    let label = format!("{:04}-{:02}", month.0, month.1);
                    months.insert(
                        label.clone(),
                        Bucket {
                            label,
                            ..Bucket::default()
                        },
                    );
                    if (month.0, month.1) <= (first.year(), first.month()) {
                        break;
                    }
                    month = if month.1 == 1 {
                        (month.0 - 1, 12)
                    } else {
                        (month.0, month.1 - 1)
                    };
                }
                for (key, day) in &stats.days {
                    if let Some(bucket) = key.get(..7).and_then(|month| months.get_mut(month)) {
                        bucket.changes += day.changes;
                        bucket.runtime_secs += day.runtime_secs;
                    }
                }
                report.activity = months.into_values().collect();
            }
        }
        let rows = |key: fn(&ImageStat) -> (u64, u64)| {
            let mut rows: Vec<(&PathBuf, &ImageStat)> = stats
                .images
                .iter()
                .filter(|(_, stat)| stat.shown > 0 || stat.secs > 0)
                .collect();
            rows.sort_by(|a, b| key(b.1).cmp(&key(a.1)).then_with(|| a.0.cmp(b.0)));
            rows.into_iter()
                .take(TOP)
                .map(|(path, stat)| ImageRow {
                    path: path.clone(),
                    shown: stat.shown,
                    secs: stat.secs,
                })
                .collect::<Vec<_>>()
        };
        report.most_shown = rows(|stat| (stat.shown, stat.secs));
        report.longest_shown = rows(|stat| (stat.secs, stat.shown));
        report.monitors = stats
            .monitors
            .iter()
            .map(|(monitor, stat)| MonitorRow {
                monitor: monitor.clone(),
                changes: stat.changes,
                secs: stat.secs,
            })
            .collect();
        let mut layouts: Vec<LayoutRow> = stats
            .layouts
            .iter()
            .map(|(layout, stat)| LayoutRow {
                layout: layout.clone(),
                count: stat.count,
                average_ms: stat.total_ms.checked_div(stat.count).unwrap_or(0),
            })
            .collect();
        layouts.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.layout.cmp(&b.layout)));
        report.layouts = layouts;
        report
    }
}

/// One bar of the activity chart: a day (`YYYY-MM-DD`) or a month
/// (`YYYY-MM`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Bucket {
    pub label: String,
    pub changes: u64,
    pub runtime_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImageRow {
    pub path: PathBuf,
    pub shown: u64,
    pub secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MonitorRow {
    pub monitor: String,
    pub changes: u64,
    pub secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LayoutRow {
    pub layout: String,
    pub count: u64,
    pub average_ms: u64,
}

/// The statistics for the last `days` days, or for all time. Launches,
/// sessions, images, monitors, and layouts always cover all time.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    pub enabled: bool,
    pub days: Option<u32>,
    pub runtime_secs: u64,
    pub window_secs: u64,
    pub changes: u64,
    pub manual: u64,
    pub session_secs: u64,
    pub launches: u64,
    pub first_launch: i64,
    pub longest_session_secs: u64,
    pub unique: usize,
    pub activity: Vec<Bucket>,
    pub most_shown: Vec<ImageRow>,
    pub longest_shown: Vec<ImageRow>,
    pub monitors: Vec<MonitorRow>,
    pub combined: u64,
    pub layouts: Vec<LayoutRow>,
}

static RECORDER: LazyLock<Mutex<Recorder>> = LazyLock::new(Default::default);

thread_local! {
    static MANUAL: Cell<bool> = const { Cell::new(false) };
}

fn with<T>(f: impl FnOnce(&mut Recorder) -> T) -> Option<T> {
    RECORDER.lock().ok().map(|mut recorder| f(&mut recorder))
}

/// Where the statistics are saved.
pub fn path() -> Option<PathBuf> {
    crate::paths::data_dir().map(|dir| dir.join("stats.json"))
}

/// Read saved statistics. A missing file gives empty statistics; an invalid
/// one is moved aside to `stats.json.invalid-<unix seconds>`.
pub fn load(path: &Path) -> Stats {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                tracing::warn!(?path, %error, "could not read statistics");
            }
            return Stats::default();
        }
    };
    match serde_json::from_slice(&bytes) {
        Ok(stats) => stats,
        Err(error) => {
            let backup = crate::config::quarantine(path);
            tracing::warn!(?path, ?backup, %error, "invalid statistics moved aside; starting again");
            Stats::default()
        }
    }
}

/// Write `bytes` to `path`, replacing the old file only once the new one is
/// complete.
fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("the statistics file has no folder"))?;
    std::fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(bytes)?;
    file.flush()?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

/// Start recording for this process: read the saved statistics, count a
/// launch, and count running time in the background. Only the desktop app
/// calls this; elsewhere nothing is recorded.
pub fn start(enabled: bool) {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let saved = path().map(|path| load(&path)).unwrap_or_default();
        with(|recorder| {
            recorder.stats = Stats {
                version: 1,
                ..saved
            };
            recorder.enabled = enabled;
            recorder.launch(Local::now());
        });
        std::thread::spawn(|| {
            let mut ticks = 0u32;
            loop {
                std::thread::sleep(TICK);
                with(|recorder| recorder.count(Local::now()));
                ticks += 1;
                if ticks.is_multiple_of(SAVE_EVERY_TICKS) {
                    save();
                }
            }
        });
    });
}

/// Turn recording on or off. What was recorded stays.
pub fn set_enabled(enabled: bool) {
    with(|recorder| {
        recorder.count(Local::now());
        recorder.enabled = enabled;
    });
}

/// Write the statistics when they changed since the last write.
pub fn save() {
    let Some(path) = path() else {
        return;
    };
    let bytes = with(|recorder| {
        if !recorder.dirty {
            return None;
        }
        recorder.count(Local::now());
        recorder.trim_days(Local::now());
        recorder.dirty = false;
        serde_json::to_vec(&recorder.stats).ok()
    })
    .flatten();
    if let Some(bytes) = bytes
        && let Err(error) = write(&path, &bytes)
    {
        tracing::warn!(?path, %error, "could not save statistics");
    }
}

/// Marks wallpaper changes on this thread as the user's own while it lives.
pub struct ManualScope(bool);

impl Drop for ManualScope {
    fn drop(&mut self) {
        MANUAL.with(|manual| manual.set(self.0));
    }
}

/// Count wallpapers shown on this thread as changed by the user, not by the
/// timer, until the returned guard is dropped.
pub fn manual_scope(manual: bool) -> ManualScope {
    ManualScope(MANUAL.with(|cell| cell.replace(manual)))
}

/// Record that `path`, with the images `combined` with it, became the
/// wallpaper of `monitor`, or of the main slideshow with `None`.
pub fn wallpaper_shown(path: &Path, monitor: Option<&str>, combined: &[PathBuf]) {
    let manual = MANUAL.with(Cell::get);
    let images = std::iter::once(path.to_owned())
        .chain(combined.iter().cloned())
        .collect();
    with(|recorder| recorder.shown(Local::now(), monitor.unwrap_or(MAIN), images, manual));
}

/// Stop counting display time for `monitor` ([`MAIN`] for the main
/// slideshow), or for every target with `None`, for example when the
/// wallpaper was changed outside MindsWall.
pub fn wallpaper_hidden(monitor: Option<&str>) {
    with(|recorder| recorder.hide(Local::now(), monitor));
}

/// Record a combined wallpaper made with `layout` in `ms` milliseconds.
pub fn combined_made(layout: &str, ms: u64) {
    with(|recorder| recorder.combined(layout, ms));
}

/// Record whether the window is open, to tell window time from tray time.
pub fn window_open(open: bool) {
    with(|recorder| {
        recorder.count(Local::now());
        recorder.window_open = open;
    });
}

/// Forget images that are no longer in `images`, the whole collection after
/// a full scan. Nothing is forgotten when `images` is empty.
pub fn keep_only(images: &HashSet<PathBuf>) {
    with(|recorder| recorder.keep_only(images));
}

/// Delete every statistic and start again from now.
pub fn reset() {
    with(|recorder| recorder.reset(Local::now()));
    save();
}

/// The statistics for the last `days` days, or all time with `None`.
pub fn report(days: Option<u32>) -> Report {
    with(|recorder| {
        recorder.count(Local::now());
        recorder.report(Local::now(), days)
    })
    .unwrap_or_default()
}

/// A share of the library, such as the PNG images.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Share {
    pub name: String,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileRow {
    pub path: PathBuf,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FolderRow {
    pub path: PathBuf,
    pub shown: u64,
}

/// What the collection holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Library {
    pub images: usize,
    pub folders: usize,
    pub bytes: u64,
    pub formats: Vec<Share>,
    pub resolutions: Vec<Share>,
    pub orientations: Vec<Share>,
    pub largest: Option<FileRow>,
    pub never_shown: usize,
    pub top_folders: Vec<FolderRow>,
}

/// The resolution class of an image `width` × `height`, either way round.
fn resolution(width: u32, height: u32) -> &'static str {
    let (long, short) = (width.max(height), width.min(height));
    if long >= 3840 && short >= 2160 {
        "4K or more"
    } else if long >= 2560 && short >= 1440 {
        "QHD (2K)"
    } else if long >= 1920 && short >= 1080 {
        "Full HD"
    } else {
        "Below Full HD"
    }
}

/// Landscape, portrait, or square (sides within 5% of each other).
fn orientation(width: u32, height: u32) -> &'static str {
    let (long, short) = (u64::from(width.max(height)), u64::from(width.min(height)));
    if (long - short) * 100 <= long * 5 {
        "Square"
    } else if width > height {
        "Landscape"
    } else {
        "Portrait"
    }
}

fn shares(names: &[&str], counts: &HashMap<&'static str, usize>) -> Vec<Share> {
    names
        .iter()
        .map(|name| Share {
            name: (*name).to_owned(),
            count: counts.get(name).copied().unwrap_or(0),
        })
        .filter(|share| share.count > 0)
        .collect()
}

/// Describe the collection `images`, read from the configured `folders`.
/// Reads each image's size on disk and its dimensions from its header.
pub fn library(images: &[PathBuf], folders: &[PathBuf]) -> Library {
    let shown: HashMap<PathBuf, u64> = with(|recorder| {
        recorder
            .stats
            .images
            .iter()
            .map(|(path, stat)| (path.clone(), stat.shown))
            .collect()
    })
    .unwrap_or_default();
    library_from(
        images,
        folders,
        &shown,
        |path| std::fs::metadata(path).ok().map(|meta| meta.len()),
        |path| crate::utilities::dimensions(path).ok(),
    )
}

fn library_from(
    images: &[PathBuf],
    folders: &[PathBuf],
    shown: &HashMap<PathBuf, u64>,
    size_of: impl Fn(&Path) -> Option<u64>,
    dimensions_of: impl Fn(&Path) -> Option<(u32, u32)>,
) -> Library {
    let mut library = Library {
        images: images.len(),
        folders: folders.len(),
        ..Library::default()
    };
    let (mut formats, mut resolutions, mut orientations) =
        (HashMap::new(), HashMap::new(), HashMap::new());
    let mut by_folder: HashMap<&Path, u64> = HashMap::new();
    for image in images {
        if let Some(bytes) = size_of(image) {
            library.bytes += bytes;
            if library.largest.as_ref().is_none_or(|row| bytes > row.bytes) {
                library.largest = Some(FileRow {
                    path: image.clone(),
                    bytes,
                });
            }
        }
        let format = match image
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("jpg" | "jpeg") => "JPG",
            Some("png") => "PNG",
            Some("bmp") => "BMP",
            _ => "Other",
        };
        *formats.entry(format).or_insert(0) += 1;
        let (class, shape) = match dimensions_of(image) {
            Some((width, height)) if width > 0 && height > 0 => {
                (resolution(width, height), orientation(width, height))
            }
            _ => ("Unknown", "Unknown"),
        };
        *resolutions.entry(class).or_insert(0) += 1;
        *orientations.entry(shape).or_insert(0) += 1;
        match shown.get(image).copied().filter(|count| *count > 0) {
            Some(count) => {
                // The configured folder holding the image: the longest one
                // that contains it, for nested folders.
                if let Some(folder) = folders
                    .iter()
                    .filter(|folder| image.starts_with(folder))
                    .max_by_key(|folder| folder.as_os_str().len())
                {
                    *by_folder.entry(folder.as_path()).or_insert(0) += count;
                }
            }
            None => library.never_shown += 1,
        }
    }
    library.formats = shares(&["JPG", "PNG", "BMP", "Other"], &formats);
    library.resolutions = shares(
        &[
            "4K or more",
            "QHD (2K)",
            "Full HD",
            "Below Full HD",
            "Unknown",
        ],
        &resolutions,
    );
    library.orientations = shares(
        &["Landscape", "Portrait", "Square", "Unknown"],
        &orientations,
    );
    let mut top: Vec<FolderRow> = by_folder
        .into_iter()
        .map(|(path, shown)| FolderRow {
            path: path.to_owned(),
            shown,
        })
        .collect();
    top.sort_by(|a, b| b.shown.cmp(&a.shown).then_with(|| a.path.cmp(&b.path)));
    top.truncate(3);
    library.top_folders = top;
    library
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(day: u32, hour: u32, minute: u32, second: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 11, day, hour, minute, second)
            .single()
            .unwrap()
    }

    fn recorder(now: DateTime<Local>) -> Recorder {
        let mut recorder = Recorder {
            enabled: true,
            ..Recorder::default()
        };
        recorder.launch(now);
        recorder
    }

    fn images(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn running_and_display_time_skip_sleep() {
        let mut recorder = recorder(at(2, 10, 0, 0));
        recorder.shown(at(2, 10, 0, 0), MAIN, images(&["a.jpg"]), false);
        recorder.count(at(2, 10, 1, 0));
        recorder.count(at(2, 10, 2, 0));
        // The computer slept for an hour.
        recorder.count(at(2, 11, 2, 0));
        recorder.count(at(2, 11, 3, 0));
        assert_eq!(recorder.stats.runtime_secs, 180);
        assert_eq!(recorder.session_secs, 180);
        assert_eq!(recorder.stats.longest_session_secs, 180);
        assert_eq!(recorder.stats.images[Path::new("a.jpg")].secs, 180);
        assert_eq!(recorder.stats.monitors[MAIN].secs, 180);
        assert_eq!(recorder.stats.launches, 1);
    }

    #[test]
    fn fractions_of_a_second_are_kept() {
        let mut recorder = recorder(at(2, 10, 0, 0));
        let start = at(2, 10, 0, 0);
        for step in 1..=4 {
            recorder.count(start + TimeDelta::milliseconds(step * 500));
        }
        assert_eq!(recorder.stats.runtime_secs, 2);
    }

    #[test]
    fn changes_count_once_and_manual_ones_apart() {
        let mut recorder = recorder(at(2, 10, 0, 0));
        recorder.shown(at(2, 10, 0, 0), MAIN, images(&["a.jpg"]), false);
        // Shown again after the settings were saved: not a change.
        recorder.shown(at(2, 10, 0, 30), MAIN, images(&["a.jpg"]), false);
        recorder.shown(at(2, 10, 1, 0), MAIN, images(&["b.jpg", "c.jpg"]), true);
        recorder.shown(at(2, 10, 1, 0), "left", images(&["a.jpg"]), false);
        assert_eq!((recorder.stats.changes, recorder.stats.manual), (3, 1));
        assert_eq!(recorder.stats.images[Path::new("a.jpg")].shown, 2);
        assert_eq!(recorder.stats.images[Path::new("c.jpg")].shown, 1);
        assert_eq!(recorder.stats.monitors["left"].changes, 1);
        let day = &recorder.stats.days["2026-11-02"];
        assert_eq!((day.changes, day.manual), (3, 1));
    }

    #[test]
    fn hidden_wallpapers_stop_counting_and_disabled_records_nothing() {
        let mut recorder = recorder(at(2, 10, 0, 0));
        recorder.shown(at(2, 10, 0, 0), MAIN, images(&["a.jpg"]), false);
        recorder.hide(at(2, 10, 1, 0), None);
        recorder.count(at(2, 10, 2, 0));
        assert_eq!(recorder.stats.images[Path::new("a.jpg")].secs, 60);
        recorder.enabled = false;
        recorder.shown(at(2, 10, 3, 0), MAIN, images(&["b.jpg"]), false);
        recorder.combined("grid", 100);
        recorder.count(at(2, 10, 4, 0));
        assert_eq!(recorder.stats.changes, 1);
        assert_eq!(recorder.stats.runtime_secs, 120);
        assert!(recorder.stats.layouts.is_empty());
    }

    #[test]
    fn window_time_is_counted_apart() {
        let mut recorder = recorder(at(2, 10, 0, 0));
        recorder.window_open = true;
        recorder.count(at(2, 10, 1, 0));
        recorder.window_open = false;
        recorder.count(at(2, 10, 2, 0));
        assert_eq!(recorder.stats.window_secs, 60);
        assert_eq!(recorder.stats.runtime_secs, 120);
    }

    #[test]
    fn images_outside_the_collection_are_forgotten() {
        let mut recorder = recorder(at(2, 10, 0, 0));
        recorder.shown(at(2, 10, 0, 0), MAIN, images(&["a.jpg", "b.jpg"]), false);
        recorder.keep_only(&HashSet::new());
        assert_eq!(recorder.stats.images.len(), 2);
        recorder.keep_only(&HashSet::from([PathBuf::from("a.jpg")]));
        assert_eq!(recorder.stats.images.len(), 1);
    }

    #[test]
    fn reports_cover_the_range_asked_for() {
        let mut recorder = recorder(at(1, 10, 0, 0));
        recorder.shown(at(1, 10, 0, 0), MAIN, images(&["a.jpg"]), false);
        recorder.shown(at(9, 10, 0, 0), MAIN, images(&["b.jpg"]), true);
        recorder.shown(at(9, 10, 0, 30), MAIN, images(&["a.jpg"]), false);
        recorder.combined("grid", 100);
        recorder.combined("grid", 300);
        recorder.combined("justified", 50);
        let week = recorder.report(at(10, 12, 0, 0), Some(7));
        assert_eq!(week.activity.len(), 7);
        assert_eq!(week.activity.last().unwrap().label, "2026-11-10");
        assert_eq!((week.changes, week.manual), (2, 1));
        assert_eq!(week.unique, 2);
        assert_eq!(week.most_shown[0].path, PathBuf::from("a.jpg"));
        assert_eq!(week.combined, 3);
        assert_eq!(week.layouts[0].layout, "grid");
        assert_eq!(week.layouts[0].average_ms, 200);
        let all = recorder.report(at(10, 12, 0, 0), None);
        assert_eq!(all.changes, 3);
        assert_eq!(all.activity.len(), 1);
        assert_eq!(all.activity[0].label, "2026-11");
        assert_eq!(all.activity[0].changes, 3);
    }

    #[test]
    fn old_days_are_trimmed_but_totals_stay() {
        let mut recorder = recorder(at(1, 10, 0, 0));
        recorder.shown(at(1, 10, 0, 0), MAIN, images(&["a.jpg"]), false);
        recorder.trim_days(at(1, 10, 0, 0) + TimeDelta::days(500));
        assert!(recorder.stats.days.is_empty());
        assert_eq!(recorder.stats.changes, 1);
    }

    #[test]
    fn statistics_survive_a_save_and_load() {
        let mut recorder = recorder(at(1, 10, 0, 0));
        recorder.shown(at(1, 10, 0, 0), "left", images(&["a.jpg"]), true);
        recorder.combined("auto", 10);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data").join("stats.json");
        write(&path, &serde_json::to_vec(&recorder.stats).unwrap()).unwrap();
        assert_eq!(load(&path), recorder.stats);
        std::fs::write(&path, "not json").unwrap();
        assert_eq!(load(&path), Stats::default());
    }

    #[test]
    fn the_library_is_described() {
        let images = images(&[
            "/p/a/one.jpg",
            "/p/a/two.JPEG",
            "/p/a/deep/three.png",
            "/p/b/four.bmp",
        ]);
        let folders = vec![
            PathBuf::from("/p/a"),
            PathBuf::from("/p/a/deep"),
            PathBuf::from("/p/b"),
        ];
        let shown = HashMap::from([
            (PathBuf::from("/p/a/one.jpg"), 3),
            (PathBuf::from("/p/a/deep/three.png"), 5),
        ]);
        let library = library_from(
            &images,
            &folders,
            &shown,
            |path| Some(path.as_os_str().len() as u64),
            |path| match path.file_stem().and_then(|stem| stem.to_str()) {
                Some("one") => Some((3840, 2160)),
                Some("two") => Some((1080, 1920)),
                Some("three") => Some((1000, 1000)),
                _ => None,
            },
        );
        assert_eq!((library.images, library.folders), (4, 3));
        assert_eq!(library.never_shown, 2);
        assert_eq!(library.formats[0].name, "JPG");
        assert_eq!(library.formats[0].count, 2);
        assert_eq!(
            library.largest.unwrap().path,
            PathBuf::from("/p/a/deep/three.png")
        );
        let count = |shares: &[Share], name: &str| {
            shares
                .iter()
                .find(|share| share.name == name)
                .map_or(0, |share| share.count)
        };
        assert_eq!(count(&library.resolutions, "4K or more"), 1);
        assert_eq!(count(&library.resolutions, "Full HD"), 1);
        assert_eq!(count(&library.orientations, "Square"), 1);
        assert_eq!(count(&library.orientations, "Portrait"), 1);
        assert_eq!(count(&library.orientations, "Unknown"), 1);
        assert_eq!(library.top_folders[0].path, PathBuf::from("/p/a/deep"));
        assert_eq!(library.top_folders[0].shown, 5);
        assert_eq!(library.top_folders[1].shown, 3);
    }
}
