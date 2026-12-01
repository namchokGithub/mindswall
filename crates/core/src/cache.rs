//! Limits for the cache folders, and trimming or clearing them.
//!
//! Every cache can be rebuilt from the original images, so trimming only
//! costs time later. Files in use are never deleted: the wallpapers Windows
//! shows now, and edited copies listed in History.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// How much one cache folder may keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limit {
    /// The folder inside the cache directory.
    pub folder: &'static str,
    pub max_files: usize,
    pub max_bytes: u64,
    /// Files not used for this long are deleted.
    pub max_age: Option<Duration>,
}

pub const THUMBNAILS: Limit = Limit {
    folder: "thumbnails",
    max_files: 5_000,
    max_bytes: 150 * 1024 * 1024,
    max_age: Some(Duration::from_secs(30 * 24 * 60 * 60)),
};
pub const PREVIEWS: Limit = Limit {
    folder: "previews",
    max_files: 40,
    max_bytes: 60 * 1024 * 1024,
    max_age: Some(Duration::from_secs(30 * 24 * 60 * 60)),
};
pub const COLLAGES: Limit = Limit {
    folder: "collages",
    max_files: 10,
    max_bytes: u64::MAX,
    max_age: None,
};
pub const EDITS: Limit = Limit {
    folder: "edits",
    max_files: 20,
    max_bytes: 300 * 1024 * 1024,
    max_age: None,
};
pub const SOLID: Limit = Limit {
    folder: "solid",
    max_files: 16,
    max_bytes: u64::MAX,
    max_age: None,
};
pub const ALL: [Limit; 5] = [THUMBNAILS, PREVIEWS, COLLAGES, EDITS, SOLID];

/// The folder of `limit` in the cache directory.
pub fn dir(limit: &Limit) -> Option<PathBuf> {
    crate::paths::cache_dir().map(|cache| cache.join(limit.folder))
}

/// A file was used again; keep it from being deleted as unused. Only files
/// not marked for a day are written, so frequent use stays cheap.
pub fn mark_used(path: &Path) {
    let stale = fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .is_some_and(|age| age > DAY);
    if stale {
        let touched = fs::File::options()
            .write(true)
            .open(path)
            .and_then(|file| file.set_modified(SystemTime::now()));
        if let Err(error) = touched {
            tracing::debug!(?path, %error, "could not mark a cached file as used");
        }
    }
}

/// Files in `dir`, oldest first, with their size.
fn files(dir: &Path) -> io::Result<Vec<(SystemTime, u64, PathBuf)>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_file() {
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            files.push((modified, meta.len(), entry.path()));
        }
    }
    files.sort();
    Ok(files)
}

fn kept(path: &Path, keep: &HashSet<PathBuf>) -> bool {
    let key = crate::utilities::path_key(path);
    keep.iter()
        .any(|kept| crate::utilities::path_key(kept) == key)
}

/// Delete files in `dir` that are older than `limit.max_age`, then the
/// oldest until the count and size fit `limit`. Files in `keep` stay.
/// Returns the number of files and bytes deleted.
pub fn trim_dir(
    dir: &Path,
    limit: &Limit,
    keep: &HashSet<PathBuf>,
    now: SystemTime,
) -> io::Result<(usize, u64)> {
    let files = files(dir)?;
    let mut count = files.len();
    let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
    let mut deleted = (0, 0);
    for (modified, size, path) in files {
        let old = limit
            .max_age
            .is_some_and(|max_age| now.duration_since(modified).is_ok_and(|age| age > max_age));
        if !old && count <= limit.max_files && total <= limit.max_bytes {
            continue;
        }
        if kept(&path, keep) {
            continue;
        }
        match fs::remove_file(&path) {
            Ok(()) => {
                count -= 1;
                total -= size;
                deleted.0 += 1;
                deleted.1 += size;
            }
            Err(error) => tracing::warn!(?path, %error, "could not delete cached file"),
        }
    }
    Ok(deleted)
}

/// Files that must stay: the wallpapers Windows shows now (a combined
/// wallpaper or solid colour lives in the cache) and the images in History.
pub fn in_use() -> HashSet<PathBuf> {
    let mut keep = HashSet::new();
    if let Ok(monitors) = crate::wallpaper::list_monitors() {
        keep.extend(monitors.into_iter().filter_map(|monitor| monitor.current));
    }
    if let Ok(path) = crate::history::History::default_path()
        && let Ok(history) = crate::history::History::load(&path)
    {
        keep.extend(history.entries.into_iter().map(|entry| entry.path));
    }
    keep
}

/// Trim every cache folder to its limit. Errors are logged.
pub fn trim_all() {
    let keep = in_use();
    let now = SystemTime::now();
    let (mut files, mut bytes) = (0, 0);
    for limit in &ALL {
        let Some(dir) = dir(limit) else {
            continue;
        };
        match trim_dir(&dir, limit, &keep, now) {
            Ok((count, size)) => {
                files += count;
                bytes += size;
            }
            Err(error) => tracing::warn!(?dir, %error, "could not trim the cache"),
        }
    }
    if files > 0 {
        tracing::info!(files, freed_mb = bytes / (1024 * 1024), "cache trimmed");
    }
}

/// The size of one cache folder.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Usage {
    pub folder: &'static str,
    pub files: usize,
    pub bytes: u64,
}

/// How many files and bytes each cache folder holds.
pub fn usage() -> Vec<Usage> {
    ALL.iter()
        .map(|limit| {
            let files = dir(limit)
                .and_then(|dir| files(&dir).ok())
                .unwrap_or_default();
            Usage {
                folder: limit.folder,
                files: files.len(),
                bytes: files.iter().map(|(_, size, _)| size).sum(),
            }
        })
        .collect()
}

/// Delete every cached file except those in `keep`. Returns the bytes freed.
pub fn clear_dirs(dirs: &[PathBuf], keep: &HashSet<PathBuf>) -> u64 {
    let mut freed = 0;
    for dir in dirs {
        for (_, size, path) in files(dir).unwrap_or_default() {
            if kept(&path, keep) {
                continue;
            }
            match fs::remove_file(&path) {
                Ok(()) => freed += size,
                Err(error) => tracing::warn!(?path, %error, "could not delete cached file"),
            }
        }
    }
    freed
}

/// Delete every cached file except those in use. Returns the bytes freed.
pub fn clear() -> u64 {
    let dirs: Vec<PathBuf> = ALL.iter().filter_map(dir).collect();
    let freed = clear_dirs(&dirs, &in_use());
    tracing::info!(freed_mb = freed / (1024 * 1024), "cache cleared");
    crate::utilities::trim_memory_soon();
    freed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, bytes: usize, age_days: u64) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, vec![0u8; bytes]).unwrap();
        let modified = SystemTime::now() - DAY * u32::try_from(age_days).unwrap();
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        path
    }

    #[test]
    fn old_files_go_and_the_newest_fit_the_limits() {
        let dir = tempfile::tempdir().unwrap();
        let limit = Limit {
            folder: "test",
            max_files: 3,
            max_bytes: 250,
            max_age: Some(DAY * 30),
        };
        let ancient = write(dir.path(), "ancient", 10, 40);
        let shown = write(dir.path(), "shown", 10, 50);
        for (index, age) in [5, 4, 3, 2, 1].into_iter().enumerate() {
            write(dir.path(), &format!("{index}"), 100, age);
        }
        let keep = HashSet::from([shown.clone()]);
        let (count, _) = trim_dir(dir.path(), &limit, &keep, SystemTime::now()).unwrap();
        assert!(!ancient.exists());
        // A file in use stays even when old.
        assert!(shown.exists());
        // 250 bytes allow two of the 100-byte files next to the kept one.
        let mut left: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["3", "4", "shown"]);
        assert_eq!(count, 4);
    }

    #[test]
    fn clearing_keeps_files_in_use() {
        let dir = tempfile::tempdir().unwrap();
        let wallpaper = write(dir.path(), "wallpaper.jpg", 30, 0);
        write(dir.path(), "old.jpg", 70, 0);
        let freed = clear_dirs(
            &[dir.path().to_path_buf(), dir.path().join("missing")],
            &HashSet::from([wallpaper.clone()]),
        );
        assert_eq!(freed, 70);
        assert!(wallpaper.exists());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn using_a_file_keeps_it_recent() {
        let dir = tempfile::tempdir().unwrap();
        let old = write(dir.path(), "old", 1, 10);
        mark_used(&old);
        let age = SystemTime::now()
            .duration_since(fs::metadata(&old).unwrap().modified().unwrap())
            .unwrap();
        assert!(age < DAY);
    }

    #[test]
    fn the_limits_match_the_plan() {
        assert_eq!(
            (THUMBNAILS.max_files, THUMBNAILS.max_bytes),
            (5_000, 150 << 20)
        );
        assert_eq!((PREVIEWS.max_files, PREVIEWS.max_bytes), (40, 60 << 20));
        assert_eq!((EDITS.max_files, EDITS.max_bytes), (20, 300 << 20));
        assert_eq!(THUMBNAILS.max_age, Some(DAY * 30));
    }
}
