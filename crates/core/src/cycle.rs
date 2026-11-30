//! The images shown so far in each slideshow's current cycle, kept on disk so
//! a restart continues the cycle instead of starting a new shuffle that may
//! repeat images shown recently.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedCycles {
    pub version: u32,
    /// The main slideshow, in the order shown.
    pub main: Vec<PathBuf>,
    /// Each monitor with its own folders, keyed by its device path.
    pub monitors: BTreeMap<String, Vec<PathBuf>>,
}

/// `cycle.json` in the data folder.
pub fn path() -> Option<PathBuf> {
    crate::paths::data_dir().map(|dir| dir.join("cycle.json"))
}

/// The saved cycles, or none when the file is missing or cannot be read; a
/// broken file only means the next cycle starts fresh.
pub fn load(path: &Path) -> SavedCycles {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice::<SavedCycles>(&bytes)
            .ok()
            .filter(|saved| saved.version == 1)
            .unwrap_or_else(|| {
                tracing::warn!(?path, "saved slideshow cycle ignored");
                SavedCycles::default()
            }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => SavedCycles::default(),
        Err(error) => {
            tracing::warn!(?path, %error, "could not read the saved slideshow cycle");
            SavedCycles::default()
        }
    }
}

/// Write `saved` to `path`, replacing the old file only once the new one is
/// complete.
pub fn save(path: &Path, saved: &SavedCycles) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("the cycle file has no folder"))?;
    std::fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    {
        use io::Write;
        let mut writer = io::BufWriter::new(file.as_file_mut());
        let saved = SavedCycles {
            version: 1,
            ..saved.clone()
        };
        serde_json::to_writer(&mut writer, &saved).map_err(io::Error::other)?;
        writer.flush()?;
    }
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycles_are_saved_and_loaded() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data").join("cycle.json");
        assert_eq!(load(&path), SavedCycles::default());
        let saved = SavedCycles {
            version: 0,
            main: vec![PathBuf::from("a.jpg"), PathBuf::from("b.jpg")],
            monitors: BTreeMap::from([("left".to_owned(), vec![PathBuf::from("c.jpg")])]),
        };
        save(&path, &saved).unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.version, 1);
        assert_eq!(loaded.main, saved.main);
        assert_eq!(loaded.monitors, saved.monitors);
        std::fs::write(&path, "not json").unwrap();
        assert_eq!(load(&path), SavedCycles::default());
    }
}
