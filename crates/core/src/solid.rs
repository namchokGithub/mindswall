//! Solid colour wallpapers for single monitors.
//!
//! Windows can set a solid colour only for the whole desktop, so a monitor
//! that shows a colour gets an image of that colour at its own size instead.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// How many colour images are kept in the cache.
const KEEP: usize = 16;

/// The colour in `text`, written as `#rrggbb`.
pub fn parse(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |index: usize| u8::from_str_radix(&hex[index..index + 2], 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}

/// `#rrggbb` for `color`, in lowercase.
pub fn format(color: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2])
}

/// The folder that keeps the colour images.
pub fn cache_dir() -> Option<PathBuf> {
    crate::paths::cache_dir().map(|dir| dir.join("solid"))
}

/// An image of `color` at `size`, created in `dir` unless it is already
/// there. Older images beyond the newest few are deleted.
pub fn image(dir: &Path, color: [u8; 3], size: (u32, u32)) -> io::Result<PathBuf> {
    let (width, height) = (size.0.clamp(1, 16_384), size.1.clamp(1, 16_384));
    let name = format!("solid-{}-{width}x{height}.png", &format(color)[1..]);
    let path = dir.join(name);
    if path.is_file() {
        return Ok(path);
    }
    fs::create_dir_all(dir)?;
    let pixels = image::RgbImage::from_pixel(width, height, image::Rgb(color));
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    {
        use io::Write;
        let mut writer = io::BufWriter::new(file.as_file_mut());
        pixels
            .write_to(&mut writer, image::ImageFormat::Png)
            .map_err(io::Error::other)?;
        writer.flush()?;
    }
    file.persist(&path).map_err(|error| error.error)?;
    prune(dir, &path);
    crate::utilities::trim_memory_soon();
    Ok(path)
}

/// Delete all but the newest [`KEEP`] colour images, never `keep`.
fn prune(dir: &Path, keep: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut images: Vec<_> = entries
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("solid-"))
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    images.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
    for (_, path) in images.into_iter().skip(KEEP) {
        if path != keep {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_read_and_written_as_hex() {
        assert_eq!(parse("#000000"), Some([0, 0, 0]));
        assert_eq!(parse("#1A2b3C"), Some([0x1a, 0x2b, 0x3c]));
        assert_eq!(parse("000000"), None);
        assert_eq!(parse("#00000"), None);
        assert_eq!(parse("#gg0000"), None);
        assert_eq!(parse("#ééé"), None);
        assert_eq!(format([0x1a, 0x2b, 0x3c]), "#1a2b3c");
    }

    #[test]
    fn colour_images_match_the_size_and_are_reused() {
        let dir = tempfile::tempdir().unwrap();
        let path = image(dir.path(), [10, 20, 30], (64, 36)).unwrap();
        assert!(path.ends_with("solid-0a141e-64x36.png"));
        let picture = image::open(&path).unwrap().to_rgb8();
        assert_eq!(picture.dimensions(), (64, 36));
        assert_eq!(picture.get_pixel(63, 35).0, [10, 20, 30]);
        let modified = fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(image(dir.path(), [10, 20, 30], (64, 36)).unwrap(), path);
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), modified);
    }

    #[test]
    fn only_the_newest_colour_images_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        for index in 0..(KEEP as u32 + 4) {
            image(dir.path(), [0, 0, 0], (index + 1, 1)).unwrap();
        }
        let count = fs::read_dir(dir.path()).unwrap().count();
        assert!(count <= KEEP + 1, "{count}");
    }
}
