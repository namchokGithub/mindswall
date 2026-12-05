//! Favorite wallpapers, at most [`LIMIT`].
//!
//! A single image is kept by its path. A combined wallpaper is kept as a copy
//! of the combined image in `data\favorites`, next to the list
//! (`favorites.json`), so it stays after the collage cache is trimmed and
//! looks the same when applied again. The original images are not copied.

use serde::{Deserialize, Serialize};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// The most favorites kept.
pub const LIMIT: usize = 500;
const LIST: &str = "favorites.json";

/// One favorite wallpaper.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Favorite {
    pub id: String,
    /// The image, or the first image of a combined wallpaper.
    pub path: PathBuf,
    /// The other images of a combined wallpaper.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub combined: Vec<PathBuf>,
    /// The saved combined image, a file name in the favorites folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// When it was added, in Unix seconds.
    pub added: i64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    entries: Vec<Favorite>,
}

/// Serializes changes to the list within this process.
static LOCK: Mutex<()> = Mutex::new(());

/// The favorites folder: the list and the saved combined images.
pub fn dir() -> Option<PathBuf> {
    crate::paths::data_dir().map(|dir| dir.join("favorites"))
}

fn folder() -> Result<PathBuf, String> {
    dir().ok_or_else(|| "user data directory unavailable".to_owned())
}

fn same(a: &Path, b: &Path) -> bool {
    crate::utilities::path_key(a) == crate::utilities::path_key(b)
}

fn same_images(favorite: &Favorite, path: &Path, combined: &[PathBuf]) -> bool {
    same(&favorite.path, path)
        && favorite.combined.len() == combined.len()
        && favorite
            .combined
            .iter()
            .zip(combined)
            .all(|(a, b)| same(a, b))
}

impl Favorite {
    /// The file to set as wallpaper: the saved combined image, or the image.
    pub fn wallpaper(&self, dir: &Path) -> PathBuf {
        match &self.file {
            Some(file) => dir.join(file),
            None => self.path.clone(),
        }
    }
}

fn load_in(dir: &Path) -> Vec<Favorite> {
    let path = dir.join(LIST);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                tracing::warn!(?path, %error, "could not read favorites");
            }
            return Vec::new();
        }
    };
    match serde_json::from_slice::<Saved>(&bytes) {
        Ok(saved) => saved.entries,
        Err(error) => {
            let backup = crate::config::quarantine(&path);
            tracing::warn!(?path, ?backup, %error, "invalid favorites moved aside");
            Vec::new()
        }
    }
}

fn save_in(dir: &Path, entries: &[Favorite]) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(
        &mut file,
        &Saved {
            version: 1,
            entries: entries.to_vec(),
        },
    )?;
    file.flush()?;
    file.persist(dir.join(LIST)).map_err(|error| error.error)?;
    Ok(())
}

fn new_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    format!(
        "{millis:x}{:04x}",
        COUNTER.fetch_add(1, Ordering::Relaxed) & 0xffff
    )
}

/// Add a favorite to the list in `dir`. `rendered` is the combined image to
/// copy when `combined` is not empty.
fn add_in(
    dir: &Path,
    path: &Path,
    combined: &[PathBuf],
    rendered: Option<&Path>,
) -> Result<Favorite, String> {
    let mut entries = load_in(dir);
    if let Some(existing) = entries
        .iter()
        .find(|favorite| same_images(favorite, path, combined))
    {
        return Ok(existing.clone());
    }
    if entries.len() >= LIMIT {
        return Err(format!(
            "Favorites are full ({LIMIT}). Remove some favorites first."
        ));
    }
    let id = new_id();
    let file = if combined.is_empty() {
        None
    } else {
        let rendered = rendered.ok_or("The combined wallpaper is not available")?;
        let extension = rendered
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("jpg");
        let name = format!("{id}.{extension}");
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        std::fs::copy(rendered, dir.join(&name))
            .map_err(|e| format!("Could not save the combined wallpaper: {e}"))?;
        Some(name)
    };
    let favorite = Favorite {
        id,
        path: path.to_owned(),
        combined: combined.to_vec(),
        file,
        added: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_secs() as i64),
    };
    entries.insert(0, favorite.clone());
    if let Err(error) = save_in(dir, &entries) {
        if let Some(file) = &favorite.file {
            let _ = std::fs::remove_file(dir.join(file));
        }
        return Err(format!("Could not save favorites: {error}"));
    }
    Ok(favorite)
}

fn remove_in(dir: &Path, id: &str) -> Result<(), String> {
    let mut entries = load_in(dir);
    let Some(index) = entries.iter().position(|favorite| favorite.id == id) else {
        return Ok(());
    };
    let removed = entries.remove(index);
    save_in(dir, &entries).map_err(|e| format!("Could not save favorites: {e}"))?;
    if let Some(file) = removed.file
        && let Err(error) = std::fs::remove_file(dir.join(&file))
        && error.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(%file, %error, "could not delete a favorite's combined image");
    }
    Ok(())
}

/// Every favorite, newest first.
pub fn list() -> Vec<Favorite> {
    let Ok(dir) = folder() else {
        return Vec::new();
    };
    let _lock = LOCK.lock();
    load_in(&dir)
}

/// The favorite with these images, if any.
pub fn find(path: &Path, combined: &[PathBuf]) -> Option<Favorite> {
    list()
        .into_iter()
        .find(|favorite| same_images(favorite, path, combined))
}

/// The favorite with `id`, if any.
pub fn get(id: &str) -> Option<Favorite> {
    list().into_iter().find(|favorite| favorite.id == id)
}

/// Add a favorite; see [`add_in`]. Adding one that exists returns it.
pub fn add(path: &Path, combined: &[PathBuf], rendered: Option<&Path>) -> Result<Favorite, String> {
    let dir = folder()?;
    let _lock = LOCK.lock();
    add_in(&dir, path, combined, rendered)
}

/// Remove a favorite and its saved combined image.
pub fn remove(id: &str) -> Result<(), String> {
    let dir = folder()?;
    let _lock = LOCK.lock();
    remove_in(&dir, id)
}

/// Add the wallpaper made of these images, or remove it when it is a
/// favorite already. Returns whether it is a favorite now.
pub fn toggle(path: &Path, combined: &[PathBuf], rendered: Option<&Path>) -> Result<bool, String> {
    let dir = folder()?;
    let _lock = LOCK.lock();
    match load_in(&dir)
        .into_iter()
        .find(|favorite| same_images(favorite, path, combined))
    {
        Some(existing) => remove_in(&dir, &existing.id).map(|()| false),
        None => add_in(&dir, path, combined, rendered).map(|_| true),
    }
}

/// Bytes used by the saved combined images.
pub fn saved_bytes() -> u64 {
    let Some(dir) = dir() else {
        return 0;
    };
    list()
        .iter()
        .filter_map(|favorite| favorite.file.as_ref())
        .filter_map(|file| std::fs::metadata(dir.join(file)).ok())
        .map(|meta| meta.len())
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_and_combined_favorites_are_kept_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("favorites");
        let rendered = dir.path().join("collage.jpg");
        std::fs::write(&rendered, b"combined").unwrap();
        let single = add_in(&store, Path::new("a.jpg"), &[], None).unwrap();
        assert!(single.file.is_none());
        let companions = vec![PathBuf::from("b.jpg")];
        let combined = add_in(&store, Path::new("a.jpg"), &companions, Some(&rendered)).unwrap();
        let saved = combined.wallpaper(&store);
        assert_eq!(std::fs::read(&saved).unwrap(), b"combined");
        // The same images are one favorite.
        assert_eq!(
            add_in(&store, Path::new("a.jpg"), &[], None).unwrap().id,
            single.id
        );
        let entries = load_in(&store);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].id, combined.id, "newest first");
        remove_in(&store, &combined.id).unwrap();
        assert!(!saved.exists());
        assert_eq!(load_in(&store), vec![single]);
    }

    #[test]
    fn a_combined_favorite_needs_its_image() {
        let dir = tempfile::tempdir().unwrap();
        let error = add_in(
            dir.path(),
            Path::new("a.jpg"),
            &[PathBuf::from("b.jpg")],
            None,
        );
        assert!(error.is_err());
        assert!(load_in(dir.path()).is_empty());
    }

    #[test]
    fn the_list_is_limited() {
        let dir = tempfile::tempdir().unwrap();
        let entries: Vec<Favorite> = (0..LIMIT)
            .map(|index| Favorite {
                id: index.to_string(),
                path: PathBuf::from(format!("{index}.jpg")),
                combined: Vec::new(),
                file: None,
                added: 0,
            })
            .collect();
        save_in(dir.path(), &entries).unwrap();
        let error = add_in(dir.path(), Path::new("new.jpg"), &[], None).unwrap_err();
        assert!(error.contains("full"));
        // One already in the list is still found.
        assert!(add_in(dir.path(), Path::new("3.jpg"), &[], None).is_ok());
    }
}
