//! Finding copies of the same image file under different names or folders.
//!
//! Three steps keep this cheap: files are grouped by size, which the folder
//! listing already reports, so most files are never opened; files of the same
//! size compare their first 64 KB (remembered for the rest of the run); only
//! files whose start matches are compared in full. Only identical files
//! count; a resized or re-saved copy is a different file.

use crate::scanner::FileInfo;
use std::collections::HashMap;
use std::fs::File;
use std::hash::{DefaultHasher, Hasher};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

/// How much of the start of a file is compared before the whole file.
const HEAD: usize = 64 * 1024;
/// Remembered file starts; cleared when it grows past this many.
const REMEMBERED: usize = 50_000;

static HEADS: LazyLock<Mutex<HashMap<(PathBuf, FileInfo), u64>>> = LazyLock::new(Default::default);
/// Copies found in the main collection by the latest scan in this process.
static MAIN_COPIES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Forget the remembered file starts, so the next scan reads them again.
pub fn forget() {
    if let Ok(mut heads) = HEADS.lock() {
        heads.clear();
    }
}

/// Record how many copies the latest scan of the main collection skipped.
pub fn record_main_copies(count: usize) {
    MAIN_COPIES.store(count, std::sync::atomic::Ordering::Relaxed);
}

/// How many copies the latest scan of the main collection skipped.
pub fn main_copies() -> usize {
    MAIN_COPIES.load(std::sync::atomic::Ordering::Relaxed)
}

/// A hash of the first [`HEAD`] bytes of `path`, remembered by its path,
/// size, and modification time.
fn head(path: &Path, info: FileInfo) -> Option<u64> {
    let key = (path.to_path_buf(), info);
    if let Some(hash) = HEADS.lock().ok().and_then(|heads| heads.get(&key).copied()) {
        return Some(hash);
    }
    let mut buffer = vec![0u8; HEAD];
    let read = read_up_to(&mut File::open(path).ok()?, &mut buffer).ok()?;
    let mut hasher = DefaultHasher::new();
    hasher.write(&buffer[..read]);
    let hash = hasher.finish();
    if let Ok(mut heads) = HEADS.lock() {
        if heads.len() >= REMEMBERED {
            heads.clear();
        }
        heads.insert(key, hash);
    }
    Some(hash)
}

/// Fill `buffer` from `file` as far as the file allows.
fn read_up_to(file: &mut File, buffer: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buffer.len() {
        match file.read(&mut buffer[filled..])? {
            0 => break,
            read => filled += read,
        }
    }
    Ok(filled)
}

/// Whether `a` and `b` hold the same bytes. Unreadable files differ.
fn same_content(a: &Path, b: &Path) -> bool {
    let (Ok(mut a), Ok(mut b)) = (File::open(a), File::open(b)) else {
        return false;
    };
    let (mut left, mut right) = (vec![0u8; HEAD], vec![0u8; HEAD]);
    loop {
        let (Ok(read_a), Ok(read_b)) = (
            read_up_to(&mut a, &mut left),
            read_up_to(&mut b, &mut right),
        ) else {
            return false;
        };
        if read_a != read_b || left[..read_a] != right[..read_b] {
            return false;
        }
        if read_a == 0 {
            return true;
        }
    }
}

/// Remove copies from `images`, keeping the first of each set of identical
/// files. `info` holds each image's size and modification time; images
/// without it are kept as they are. Returns how many copies were removed.
pub fn remove_copies(images: &mut Vec<PathBuf>, info: &HashMap<PathBuf, FileInfo>) -> usize {
    let mut by_size: HashMap<u64, Vec<usize>> = HashMap::new();
    for (index, image) in images.iter().enumerate() {
        if let Some(info) = info.get(image)
            && info.len > 0
        {
            by_size.entry(info.len).or_default().push(index);
        }
    }
    let mut copies = vec![false; images.len()];
    for group in by_size.into_values().filter(|group| group.len() > 1) {
        let mut by_head: HashMap<u64, Vec<usize>> = HashMap::new();
        for index in group {
            if let Some(hash) = head(&images[index], info[&images[index]]) {
                by_head.entry(hash).or_default().push(index);
            }
        }
        for mut same_start in by_head.into_values().filter(|group| group.len() > 1) {
            same_start.sort_unstable();
            // Compare each file with the earlier files kept so far.
            let mut kept: Vec<usize> = Vec::new();
            for index in same_start {
                if kept
                    .iter()
                    .any(|&original| same_content(&images[original], &images[index]))
                {
                    copies[index] = true;
                } else {
                    kept.push(index);
                }
            }
        }
    }
    let removed = copies.iter().filter(|copy| **copy).count();
    if removed > 0 {
        let mut index = 0;
        images.retain(|_| {
            let keep = !copies[index];
            index += 1;
            keep
        });
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn info(path: &Path) -> FileInfo {
        let meta = fs::metadata(path).unwrap();
        FileInfo {
            len: meta.len(),
            modified: meta.modified().unwrap(),
        }
    }

    #[test]
    fn only_identical_files_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let bytes: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let mut late_change = bytes.clone();
        *late_change.last_mut().unwrap() ^= 1;
        let files = [
            ("a/original.jpg", bytes.clone()),
            ("b/copy.jpg", bytes.clone()),
            // Same size and the same first 64 KB, different at the end.
            ("c/edited.jpg", late_change),
            // Different size.
            ("d/other.jpg", bytes[..150_000].to_vec()),
            ("e/second-copy.jpg", bytes),
        ];
        let mut images = Vec::new();
        let mut infos = HashMap::new();
        for (name, content) in files {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, content).unwrap();
            infos.insert(path.clone(), info(&path));
            images.push(path);
        }
        assert_eq!(remove_copies(&mut images, &infos), 2);
        let names: Vec<_> = images
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["original.jpg", "edited.jpg", "other.jpg"]);
    }

    #[test]
    fn files_without_a_listing_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.png"), dir.path().join("b.png"));
        fs::write(&a, b"same").unwrap();
        fs::write(&b, b"same").unwrap();
        let mut images = vec![a.clone(), b];
        let infos = HashMap::from([(a.clone(), info(&a))]);
        assert_eq!(remove_copies(&mut images, &infos), 0);
        assert_eq!(images.len(), 2);
    }
}
