use crate::Error;
use rand::seq::SliceRandom;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub struct Slideshow {
    images: Vec<PathBuf>,
    queue: Vec<PathBuf>,
    index: usize,
    shuffle: bool,
    /// Folder keys for mixing folders evenly; see [`Slideshow::set_mix`].
    mix: Option<Vec<String>>,
    history: Vec<(PathBuf, usize)>,
    cycle_positions: HashMap<PathBuf, usize>,
    cursor: Option<usize>,
}

/// A path compared as Windows does: lowercase, with backslashes.
fn folder_key(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").to_lowercase()
}

/// Which of `roots` (folder keys) holds `image`: the longest matching one,
/// or `roots.len()` when none does.
fn group_of(roots: &[String], image: &Path) -> usize {
    let key = folder_key(image);
    roots
        .iter()
        .enumerate()
        .filter(|(_, root)| {
            let root = root.trim_end_matches('\\');
            key.len() > root.len() && key.starts_with(root) && key[root.len()..].starts_with('\\')
        })
        .max_by_key(|(_, root)| root.len())
        .map_or(roots.len(), |(index, _)| index)
}

/// `images` shuffled within each folder of `roots` and then taken one folder
/// at a time, so small folders appear as often as large ones until they run
/// out. The folder order is shuffled too.
pub fn interleave(
    images: Vec<PathBuf>,
    roots: &[String],
    rng: &mut impl rand::Rng,
) -> Vec<PathBuf> {
    let mut groups: Vec<Vec<PathBuf>> = vec![Vec::new(); roots.len() + 1];
    for image in images {
        let group = group_of(roots, &image);
        groups[group].push(image);
    }
    groups.retain(|group| !group.is_empty());
    for group in &mut groups {
        group.shuffle(rng);
    }
    groups.shuffle(rng);
    let total = groups.iter().map(Vec::len).sum();
    let mut order = Vec::with_capacity(total);
    let mut groups: Vec<_> = groups.into_iter().map(Vec::into_iter).collect();
    while order.len() < total {
        for group in &mut groups {
            if let Some(image) = group.next() {
                order.push(image);
            }
        }
    }
    order
}

impl Slideshow {
    pub fn new(images: Vec<PathBuf>, shuffle: bool) -> Result<Self, Error> {
        if images.is_empty() {
            return Err(Error::NoImages);
        }
        Ok(Self {
            images,
            queue: Vec::new(),
            index: 0,
            shuffle,
            mix: None,
            history: Vec::new(),
            cycle_positions: HashMap::new(),
            cursor: None,
        })
    }
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> &Path {
        if let Some(cursor) = self.cursor
            && cursor + 1 < self.history.len()
        {
            self.cursor = Some(cursor + 1);
            return &self.history[cursor + 1].0;
        }
        if self.index >= self.queue.len() {
            self.queue = self.arranged(self.images.clone());
            if self.shuffle
                && self.queue.len() > 1
                && self.history.last().map(|entry| &entry.0) == self.queue.first()
            {
                self.queue.swap(0, 1);
            }
            self.index = 0;
            self.cycle_positions.clear();
        }
        let path = self.queue[self.index].clone();
        let position = self.cycle_positions.len() + 1;
        self.cycle_positions.insert(path.clone(), position);
        self.history.push((path, position));
        self.index += 1;
        if self.history.len() > 100 {
            self.history.remove(0);
        }
        self.cursor = Some(self.history.len() - 1);
        &self.history.last().unwrap().0
    }
    pub fn previous(&mut self) -> Option<&Path> {
        let cursor = self.cursor?;
        if cursor == 0 {
            return None;
        }
        self.cursor = Some(cursor - 1);
        Some(&self.history[cursor - 1].0)
    }
    pub fn current(&self) -> Option<&Path> {
        self.cursor.map(|i| self.history[i].0.as_path())
    }
    pub fn position(&self) -> Option<usize> {
        self.cursor.map(|i| self.history[i].1)
    }
    pub fn total(&self) -> usize {
        self.images.len()
    }
    pub fn images(&self) -> &[PathBuf] {
        &self.images
    }
    pub fn contains(&self, path: &Path) -> bool {
        self.images.iter().any(|image| image == path)
    }

    /// Advance to the next image that `apply` accepts. Images that fail are
    /// removed so they cannot block the slideshow. When no image can be
    /// applied, the slideshow is left unchanged and the last error returned.
    pub fn next_available<E>(
        &mut self,
        mut apply: impl FnMut(&Path) -> Result<(), E>,
    ) -> Result<PathBuf, E> {
        self.next_available_with(|path, _| apply(path).map(|()| Vec::new()))
    }

    /// Like [`Slideshow::next_available`], but `apply` also receives the
    /// unplayed images of the current cycle in order, which may be empty for
    /// the last image of a cycle, or `None` when moving forward through
    /// history after Previous (the image was shown before). Images it returns
    /// were shown together with the new image and count as played in this
    /// cycle.
    pub fn next_available_with<E>(
        &mut self,
        mut apply: impl FnMut(&Path, Option<&[PathBuf]>) -> Result<Vec<PathBuf>, E>,
    ) -> Result<PathBuf, E> {
        let mut candidate = self.clone();
        loop {
            let replay = candidate
                .cursor
                .is_some_and(|cursor| cursor + 1 < candidate.history.len());
            let path = candidate.next().to_owned();
            let upcoming = if replay {
                None
            } else {
                Some(&candidate.queue[candidate.index.min(candidate.queue.len())..])
            };
            match apply(path.as_path(), upcoming) {
                Ok(used) => {
                    candidate.mark_played(&used);
                    *self = candidate;
                    return Ok(path);
                }
                Err(error) => {
                    candidate.remove(&path);
                    if candidate.images.is_empty() {
                        return Err(error);
                    }
                }
            }
        }
    }

    /// Apply the current image again with the unplayed images of the current
    /// cycle. Images returned by `apply` count as played in this cycle. Returns
    /// `None` when no image has been shown yet.
    pub fn reapply_with<E>(
        &mut self,
        mut apply: impl FnMut(&Path, &[PathBuf]) -> Result<Vec<PathBuf>, E>,
    ) -> Option<Result<PathBuf, E>> {
        let path = self.current()?.to_path_buf();
        let upcoming = &self.queue[self.index.min(self.queue.len())..];
        match apply(&path, upcoming) {
            Ok(used) => {
                self.mark_played(&used);
                Some(Ok(path))
            }
            Err(error) => Some(Err(error)),
        }
    }

    /// Go back to the most recent earlier image that `apply` accepts,
    /// removing earlier images that fail. Returns `None` when there is no
    /// earlier image. On failure the slideshow is left unchanged.
    pub fn previous_available<E>(
        &mut self,
        mut apply: impl FnMut(&Path) -> Result<(), E>,
    ) -> Option<Result<PathBuf, E>> {
        let mut candidate = self.clone();
        let mut path = candidate.previous()?.to_owned();
        loop {
            match apply(path.as_path()) {
                Ok(()) => {
                    *self = candidate;
                    return Some(Ok(path));
                }
                Err(error) => {
                    let cursor = candidate.cursor.unwrap_or(0);
                    let earlier = candidate.history[..cursor]
                        .iter()
                        .any(|(entry, _)| entry != &path);
                    candidate.remove(&path);
                    if !earlier || candidate.images.is_empty() {
                        return Some(Err(error));
                    }
                    // The cursor now points at the closest surviving earlier entry.
                    path = candidate.current()?.to_owned();
                }
            }
        }
    }

    /// Count unplayed images of the current cycle as played, so they are not
    /// shown again before the cycle ends. Other images are ignored.
    fn mark_played(&mut self, paths: &[PathBuf]) {
        for path in paths {
            let start = self.index.min(self.queue.len());
            if let Some(offset) = self.queue[start..].iter().position(|image| image == path) {
                let image = self.queue.remove(start + offset);
                self.queue.insert(start, image);
                self.index = start + 1;
                let position = self.cycle_positions.len() + 1;
                self.cycle_positions.insert(path.clone(), position);
            }
        }
    }

    /// Remove an image from the collection, the current queue, and history.
    pub fn remove(&mut self, path: &Path) {
        let mut paths = HashSet::new();
        paths.insert(path.to_owned());
        self.remove_all(&paths);
    }

    fn remove_all(&mut self, paths: &HashSet<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        self.images.retain(|image| !paths.contains(image));
        let played = self.index.min(self.queue.len());
        let removed_played = self.queue[..played]
            .iter()
            .filter(|image| paths.contains(*image))
            .count();
        self.queue.retain(|image| !paths.contains(image));
        self.index = played - removed_played;
        for path in paths {
            self.cycle_positions.remove(path);
        }
        let removed_before_cursor = self.cursor.map(|cursor| {
            self.history[..=cursor]
                .iter()
                .filter(|(entry, _)| paths.contains(entry))
                .count()
        });
        self.history.retain(|(entry, _)| !paths.contains(entry));
        self.cursor = match (self.cursor, removed_before_cursor) {
            _ if self.history.is_empty() => None,
            (Some(cursor), Some(removed)) => Some((cursor + 1 - removed).saturating_sub(1)),
            _ => None,
        };
    }

    /// Replace the collection while keeping the current cycle. Removed images
    /// leave the queue and history, new images join the unplayed part of the
    /// queue, and only the unplayed part is reordered for the shuffle setting.
    pub fn update(&mut self, images: Vec<PathBuf>, shuffle: bool) -> Result<(), Error> {
        if images.is_empty() {
            return Err(Error::NoImages);
        }
        let wanted: HashSet<&PathBuf> = images.iter().collect();
        let removed: HashSet<PathBuf> = self
            .images
            .iter()
            .filter(|image| !wanted.contains(image))
            .cloned()
            .collect();
        self.remove_all(&removed);
        let known: HashSet<&PathBuf> = self.images.iter().collect();
        let added: Vec<PathBuf> = images
            .iter()
            .filter(|image| !known.contains(image))
            .cloned()
            .collect();
        let reorder = !added.is_empty() || shuffle != self.shuffle;
        if !self.queue.is_empty() {
            self.queue.extend(added);
            if reorder {
                self.shuffle = shuffle;
                self.rearrange_unplayed();
            }
        }
        self.images = images;
        self.shuffle = shuffle;
        Ok(())
    }
    /// `images` in playing order: shuffled, mixed by folder, or sorted.
    fn arranged(&self, mut images: Vec<PathBuf>) -> Vec<PathBuf> {
        match (&self.mix, self.shuffle) {
            (_, false) => {
                images.sort();
                images
            }
            (Some(roots), true) => interleave(images, roots, &mut rand::rng()),
            (None, true) => {
                images.shuffle(&mut rand::rng());
                images
            }
        }
    }

    /// Put the images not yet played in this cycle in playing order again.
    fn rearrange_unplayed(&mut self) {
        let index = self.index.min(self.queue.len());
        let unplayed = self.queue.split_off(index);
        let unplayed = self.arranged(unplayed);
        self.queue.extend(unplayed);
    }

    /// Mix the enabled folders in `folders` evenly while shuffling: one image
    /// from each folder in turn, instead of one shuffle of all images where a
    /// large folder dominates. `None` shuffles all images together. Images
    /// not yet played in this cycle are reordered when the setting changes.
    pub fn set_mix(&mut self, folders: Option<&[crate::config::Folder]>) {
        let mix = folders.map(|folders| {
            folders
                .iter()
                .filter(|folder| folder.enabled)
                .map(|folder| folder_key(&folder.path))
                .collect::<Vec<_>>()
        });
        if mix != self.mix {
            self.mix = mix;
            if !self.queue.is_empty() {
                self.rearrange_unplayed();
            }
        }
    }

    /// The images shown so far in the current cycle, in the order shown.
    pub fn played(&self) -> Vec<PathBuf> {
        let mut played: Vec<_> = self.cycle_positions.iter().collect();
        played.sort_by_key(|(_, position)| **position);
        played.into_iter().map(|(path, _)| path.clone()).collect()
    }

    /// Continue a cycle saved with [`Slideshow::played`]: those images count
    /// as shown, and the next image is one that was not. Images no longer in
    /// the collection are ignored. When every image was shown, the next image
    /// starts a new cycle.
    pub fn restore(&mut self, played: &[PathBuf]) {
        let images: HashSet<&PathBuf> = self.images.iter().collect();
        let mut seen = HashSet::new();
        let played: Vec<PathBuf> = played
            .iter()
            .filter(|path| images.contains(path) && seen.insert(*path))
            .cloned()
            .collect();
        if played.is_empty() {
            return;
        }
        let rest = self
            .images
            .iter()
            .filter(|image| !seen.contains(image))
            .cloned()
            .collect();
        let rest = self.arranged(rest);
        self.cycle_positions = played
            .iter()
            .enumerate()
            .map(|(index, path)| (path.clone(), index + 1))
            .collect();
        self.index = played.len();
        self.queue = played;
        self.queue.extend(rest);
        self.history.clear();
        self.cursor = None;
    }

    /// End the current cycle: the next image starts a new cycle in a new
    /// order, and every image can be shown again. Images after the current
    /// one in history are dropped, so Next does not replay them; Previous
    /// still works.
    pub fn new_cycle(&mut self) {
        if let Some(cursor) = self.cursor {
            self.history.truncate(cursor + 1);
        }
        self.index = self.queue.len();
    }

    pub fn select(&mut self, path: PathBuf) -> Result<(), Error> {
        if !self.images.contains(&path) {
            return Err(Error::InvalidFile(path));
        }
        if self.queue.is_empty() {
            self.queue = self.arranged(self.images.clone());
        }
        if let Some(position) = self
            .queue
            .iter()
            .enumerate()
            .skip(self.index)
            .find_map(|(i, image)| (image == &path).then_some(i))
        {
            self.queue.remove(position);
        }
        if let Some(cursor) = self.cursor {
            self.history.truncate(cursor + 1);
        }
        let next_position = self.cycle_positions.len() + 1;
        let position = *self
            .cycle_positions
            .entry(path.clone())
            .or_insert(next_position);
        self.history.push((path, position));
        if self.history.len() > 100 {
            self.history.remove(0);
        }
        self.cursor = Some(self.history.len() - 1);
        Ok(())
    }
}
