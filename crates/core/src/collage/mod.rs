//! Combined wallpapers: an image that leaves much of a monitor empty is shown
//! with other images in rows of equal height (a justified layout) over a
//! blurred copy of it, or in
//! a grid that fills the whole monitor.

mod adaptive;
mod auto;
pub mod report;

pub use adaptive::{crop_loss, plan_adaptive};
pub use auto::{Choice, plan_auto};

use crate::config::{CollageLayout, CollageSettings};
use image::{DynamicImage, ImageEncoder, RgbImage, imageops::FilterType};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::{Path, PathBuf},
};

/// Largest allowed space between images, in pixels.
pub const MAX_GAP: u32 = 32;
/// Most images in one combined wallpaper, including the first.
const MAX_IMAGES: usize = 6;
/// How many unplayed images are checked for companions.
const SCAN_LIMIT: usize = 30;
/// How many usable unplayed images the layout may choose from.
const POOL: usize = 8;
/// Images are never enlarged more than this, so small images do not blur.
const MAX_UPSCALE: f64 = 2.0;
/// The first image is combined only when, fitted alone, it covers less than
/// this share of the monitor.
const COMBINE_BELOW: f64 = 0.8;
/// A layout must cover at least this much more of the monitor than the first
/// image alone.
const MIN_GAIN: f64 = 0.15;
/// Score taken off for each extra image, so fewer images win a near tie.
const IMAGE_COST: f64 = 0.02;
/// Companions wider or taller than this many times their other side are
/// skipped, because they would become thin strips.
const MAX_SHAPE: f64 = 4.0;
/// Combined wallpapers kept on disk and remembered for Previous.
const KEEP: usize = 10;

/// Plan `first` (of size `first_size`) with the layout in `settings`, from
/// `candidates` in cycle order, for a monitor of `size`. Returns the plan,
/// or `None` to show `first` alone, and the name of the layout used.
pub(crate) fn plan_layout(
    settings: CollageSettings,
    first_size: (u32, u32),
    candidates: Vec<(PathBuf, (u32, u32))>,
    size: (u32, u32),
    recent: &[String],
) -> (Option<Plan>, &'static str) {
    match settings.layout {
        CollageLayout::Row => (
            plan_row(first_size, candidates, size, settings.gap),
            "side by side",
        ),
        CollageLayout::Justified => (
            plan(first_size, candidates, size, settings.gap),
            "justified",
        ),
        CollageLayout::Grid => (
            plan_grid(first_size, candidates, size, settings.grid_gap),
            "grid",
        ),
        CollageLayout::Adaptive => (
            plan_adaptive(first_size, candidates, size, settings.grid_gap, recent),
            "adaptive",
        ),
        CollageLayout::Auto => {
            match plan_auto(
                first_size,
                candidates,
                size,
                settings.gap,
                settings.grid_gap,
                recent,
            ) {
                Some((plan, choice)) => (Some(plan), choice.name()),
                None => (None, "auto"),
            }
        }
    }
}

/// Where one image is drawn on the combined wallpaper, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tile {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// The images chosen to show next to the first one, and where every image
/// goes: `tiles[0]` is the first image, then the companions in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub companions: Vec<PathBuf>,
    pub tiles: Vec<Tile>,
    /// The share of the monitor covered by images, from 0 to 1.
    pub coverage: f64,
    /// The shape of an Adaptive Mosaic layout, without its images, so the
    /// same arrangement is not chosen again soon. `None` for other layouts.
    pub layout: Option<String>,
}

fn ratio((width, height): (u32, u32)) -> f64 {
    f64::from(width) / f64::from(height)
}

/// The share of `target` that `size` covers when fitted alone.
fn coverage_alone(size: (u32, u32), target: (u32, u32)) -> f64 {
    let (image, screen) = (ratio(size), ratio(target));
    image.min(screen) / image.max(screen)
}

/// Every way to split `count` images, in order, into one to three rows. Each entry lists the number of images per row.
fn row_splits(count: usize) -> Vec<Vec<usize>> {
    let mut splits = vec![vec![count]];
    for first in 1..count {
        splits.push(vec![first, count - first]);
        for second in 1..count - first {
            splits.push(vec![first, second, count - first - second]);
        }
    }
    splits
}

/// Arrange `sizes` in rows of `rows` images: every image in a row has the
/// same height and each row spans the monitor's width. When the rows are
/// taller than the monitor, everything is scaled down to fit. The result is
/// centered. Returns the covered share and the tiles, or `None` when an image
/// would be enlarged more than [`MAX_UPSCALE`] or there is no room.
fn layout(
    sizes: &[(u32, u32)],
    rows: &[usize],
    (width, height): (u32, u32),
    gap: u32,
) -> Option<(f64, Vec<Tile>)> {
    let (screen_width, screen_height, gap) = (f64::from(width), f64::from(height), f64::from(gap));
    let mut row_heights = Vec::with_capacity(rows.len());
    let mut start = 0;
    for &count in rows {
        let group = &sizes[start..start + count];
        let room = screen_width - gap * (count - 1) as f64;
        if room <= 0.0 {
            return None;
        }
        row_heights.push(room / group.iter().map(|&size| ratio(size)).sum::<f64>());
        start += count;
    }
    let row_gaps = gap * (rows.len() - 1) as f64;
    if row_gaps >= screen_height {
        return None;
    }
    let total: f64 = row_heights.iter().sum();
    let scale = if total + row_gaps > screen_height {
        (screen_height - row_gaps) / total
    } else {
        1.0
    };
    let mut y = (screen_height - (total * scale + row_gaps)) / 2.0;
    let mut tiles = Vec::with_capacity(sizes.len());
    let mut covered = 0.0;
    let mut start = 0;
    for (&count, &row_height) in rows.iter().zip(&row_heights) {
        let row_height = row_height * scale;
        let group = &sizes[start..start + count];
        let row_width = group
            .iter()
            .map(|&size| ratio(size) * row_height)
            .sum::<f64>()
            + gap * (count - 1) as f64;
        let mut x = (screen_width - row_width) / 2.0;
        for &size in group {
            if row_height > MAX_UPSCALE * f64::from(size.1) {
                return None;
            }
            let tile_width = ratio(size) * row_height;
            // Rounding both edges keeps neighbouring tiles from overlapping.
            let (left, right) = (x.round(), (x + tile_width).round());
            let (top, bottom) = (y.round(), (y + row_height).round());
            if right - left < 1.0 || bottom - top < 1.0 {
                return None;
            }
            tiles.push(Tile {
                x: left as u32,
                y: top as u32,
                width: (right - left) as u32,
                height: (bottom - top) as u32,
            });
            covered += tile_width * row_height;
            x += tile_width + gap;
        }
        y += row_height + gap;
        start += count;
    }
    Some((covered / (screen_width * screen_height), tiles))
}

/// Choose images to show with `first` on a `target` sized monitor and lay
/// them out in rows of equal height (a justified layout).
///
/// `first` is combined only when, fitted alone, it leaves much of the
/// monitor empty. Companions are chosen from the first usable candidates
/// (no more than four times as wide as tall or the other way round), keeping
/// their order; images that are not chosen
/// stay in the cycle. The layout that covers the most of the monitor wins,
/// with a small cost per extra image. No image is enlarged more than twice.
/// Returns `None` when no layout covers clearly more than `first` alone.
pub fn plan(
    first: (u32, u32),
    candidates: impl IntoIterator<Item = (PathBuf, (u32, u32))>,
    target: (u32, u32),
    gap: u32,
) -> Option<Plan> {
    let valid = |(width, height): (u32, u32)| width > 0 && height > 0;
    if !valid(first) || !valid(target) {
        return None;
    }
    let alone = coverage_alone(first, target);
    if alone >= COMBINE_BELOW {
        return None;
    }
    let pool: Vec<(PathBuf, (u32, u32))> = candidates
        .into_iter()
        .take(SCAN_LIMIT)
        .filter(|(_, size)| valid(*size) && (1.0 / MAX_SHAPE..=MAX_SHAPE).contains(&ratio(*size)))
        .take(POOL)
        .collect();
    let mut best: Option<(f64, Vec<usize>, f64, Vec<Tile>)> = None;
    for mask in 1u32..(1 << pool.len()) {
        let chosen: Vec<usize> = (0..pool.len()).filter(|i| mask & (1 << i) != 0).collect();
        if chosen.len() + 1 > MAX_IMAGES {
            continue;
        }
        let sizes: Vec<(u32, u32)> = std::iter::once(first)
            .chain(chosen.iter().map(|&i| pool[i].1))
            .collect();
        for rows in row_splits(sizes.len()) {
            let Some((coverage, tiles)) = layout(&sizes, &rows, target, gap) else {
                continue;
            };
            let score = coverage - IMAGE_COST * chosen.len() as f64;
            if coverage >= alone + MIN_GAIN && best.as_ref().is_none_or(|best| score > best.0) {
                best = Some((score, chosen.clone(), coverage, tiles));
            }
        }
    }
    let (_, chosen, coverage, tiles) = best?;
    Some(Plan {
        companions: chosen.into_iter().map(|i| pool[i].0.clone()).collect(),
        tiles,
        coverage,
        layout: None,
    })
}

/// Most images in a Grid wallpaper, including the first.
const GRID_IMAGES: usize = 5;
/// The most each image may lose to cropping in the Grid layout, as a share of
/// its width or height.
pub const MAX_GRID_CROP: f64 = 0.15;
/// An image that fits the monitor this well is shown alone, as it is.
const FITS_ALONE: f64 = 0.99;
/// No Grid cell may be smaller than this share of the monitor.
const MIN_GRID_CELL: f64 = 0.05;

/// A Grid layout: images in cells made by splitting the monitor again and
/// again, side by side or one above the other (a guillotine partition).
#[derive(Debug, Clone, Copy)]
enum Node {
    Leaf(usize),
    /// `vertical` puts the parts side by side; otherwise one above the other.
    Split {
        vertical: bool,
        first: u32,
        second: u32,
    },
}

/// Every Grid layout of up to [`GRID_IMAGES`] of `ratios` (width / height)
/// that includes item 0, with the shape (width / height) it has when no
/// image is cropped.
fn grid_layouts(ratios: &[f64]) -> (Vec<Node>, Vec<(f64, u32, u32)>) {
    let count = ratios.len();
    let mut nodes = Vec::new();
    // For each set of items (a bit mask), its layouts as (shape, node).
    let mut layouts: Vec<Vec<(f64, u32)>> = vec![Vec::new(); 1 << count];
    let mut masks: Vec<u32> = (1..(1u32 << count))
        .filter(|mask| mask.count_ones() as usize <= GRID_IMAGES)
        .collect();
    masks.sort_by_key(|mask| mask.count_ones());
    for mask in masks {
        let mut options = Vec::new();
        if mask.count_ones() == 1 {
            let item = mask.trailing_zeros() as usize;
            nodes.push(Node::Leaf(item));
            options.push((ratios[item], (nodes.len() - 1) as u32));
        } else {
            // Each split once: the part holding the lowest item comes first.
            let lowest = 1u32 << mask.trailing_zeros();
            let mut part = (mask - 1) & mask;
            while part > 0 {
                if part & lowest != 0 {
                    let rest = mask & !part;
                    for &(a, first) in &layouts[part as usize] {
                        for &(b, second) in &layouts[rest as usize] {
                            for vertical in [true, false] {
                                let shape = if vertical {
                                    a + b
                                } else {
                                    1.0 / (1.0 / a + 1.0 / b)
                                };
                                nodes.push(Node::Split {
                                    vertical,
                                    first,
                                    second,
                                });
                                options.push((shape, (nodes.len() - 1) as u32));
                            }
                        }
                    }
                }
                part = (part - 1) & mask;
            }
        }
        layouts[mask as usize] = options;
    }
    let with_first = layouts
        .iter()
        .enumerate()
        .filter(|(mask, _)| mask & 1 == 1)
        .flat_map(|(mask, options)| {
            options
                .iter()
                .map(move |&(shape, node)| (shape, node, mask as u32))
        })
        .collect();
    (nodes, with_first)
}

/// The cells of `node` inside the rectangle `(x, y, width, height)`, each
/// sized for its image's shape before stretching, as `(item, x, y, w, h)`.
fn grid_cells(
    nodes: &[Node],
    ratios: &[f64],
    node: u32,
    rect: (f64, f64, f64, f64),
    cells: &mut Vec<(usize, f64, f64, f64, f64)>,
) {
    let (x, y, width, height) = rect;
    match nodes[node as usize] {
        Node::Leaf(item) => cells.push((item, x, y, width, height)),
        Node::Split {
            vertical,
            first,
            second,
        } => {
            let shape = |node: u32| grid_shape(nodes, ratios, node);
            let (a, b) = (shape(first), shape(second));
            if vertical {
                // Side by side at the same height: widths follow the shapes.
                let split = width * a / (a + b);
                grid_cells(nodes, ratios, first, (x, y, split, height), cells);
                grid_cells(
                    nodes,
                    ratios,
                    second,
                    (x + split, y, width - split, height),
                    cells,
                );
            } else {
                // One above the other at the same width: heights follow 1/shape.
                let split = height * (1.0 / a) / (1.0 / a + 1.0 / b);
                grid_cells(nodes, ratios, first, (x, y, width, split), cells);
                grid_cells(
                    nodes,
                    ratios,
                    second,
                    (x, y + split, width, height - split),
                    cells,
                );
            }
        }
    }
}

fn grid_shape(nodes: &[Node], ratios: &[f64], node: u32) -> f64 {
    match nodes[node as usize] {
        Node::Leaf(item) => ratios[item],
        Node::Split {
            vertical,
            first,
            second,
        } => {
            let (a, b) = (
                grid_shape(nodes, ratios, first),
                grid_shape(nodes, ratios, second),
            );
            if vertical {
                a + b
            } else {
                1.0 / (1.0 / a + 1.0 / b)
            }
        }
    }
}

/// Choose images to show with `first` and arrange them so they fill the
/// whole `target` monitor without empty space, like the Windows lock screen.
///
/// Every way to split the monitor into cells for `first` and up to four of
/// the first usable candidates is tried. Stretching a layout to the monitor
/// crops each image by the same share, which must stay within
/// [`MAX_GRID_CROP`]. A little crop is free, so evenly sized cells win over
/// one large image beside small ones; more crop, uneven cells, and more
/// images cost more, and no image is enlarged more than twice. The chosen
/// layout may be mirrored, depending on the images. An image that already fits the monitor is shown
/// alone; when no layout is close enough, the Justified layout is used instead.
pub fn plan_grid(
    first: (u32, u32),
    candidates: impl IntoIterator<Item = (PathBuf, (u32, u32))>,
    target: (u32, u32),
    gap: u32,
) -> Option<Plan> {
    let valid = |(width, height): (u32, u32)| width > 0 && height > 0;
    if !valid(first) || !valid(target) || coverage_alone(first, target) >= FITS_ALONE {
        return None;
    }
    let candidates: Vec<(PathBuf, (u32, u32))> = candidates
        .into_iter()
        .take(SCAN_LIMIT)
        .filter(|(_, size)| valid(*size) && (1.0 / MAX_SHAPE..=MAX_SHAPE).contains(&ratio(*size)))
        .take(POOL)
        .collect();
    let sizes: Vec<(u32, u32)> = std::iter::once(first)
        .chain(candidates.iter().map(|(_, size)| *size))
        .collect();
    let ratios: Vec<f64> = sizes.iter().map(|&size| ratio(size)).collect();
    let (nodes, layouts) = grid_layouts(&ratios);
    let (width, height) = (f64::from(target.0), f64::from(target.1));
    let screen = width / height;
    let mut best: Option<(f64, u32, f64)> = None;
    for (shape, node, mask) in layouts {
        let crop = 1.0 - (shape / screen).min(screen / shape);
        if crop > MAX_GRID_CROP {
            continue;
        }
        let mut cells = Vec::new();
        grid_cells(&nodes, &ratios, node, (0.0, 0.0, width, height), &mut cells);
        let areas: Vec<f64> = cells
            .iter()
            .map(|cell| cell.3 * cell.4 / (width * height))
            .collect();
        let smallest = areas.iter().copied().fold(f64::INFINITY, f64::min);
        let largest = areas.iter().copied().fold(0.0, f64::max);
        if smallest < MIN_GRID_CELL {
            continue;
        }
        let enlarged = cells.iter().any(|&(item, _, _, w, h)| {
            let (iw, ih) = (f64::from(sizes[item].0), f64::from(sizes[item].1));
            (w / iw).max(h / ih) > MAX_UPSCALE
        });
        if enlarged {
            continue;
        }
        // As in the Adaptive Mosaic: a little crop is free, cells of uneven
        // size cost more, and so does each image beyond four.
        let images = mask.count_ones() as f64;
        let score = -0.15 * adaptive::crop_cost(crop)
            - 0.10 * adaptive::balance_cost(largest / smallest)
            - IMAGE_COST * (images - 1.0)
            - 0.03 * (images - 4.0).max(0.0);
        if best.as_ref().is_none_or(|best| score > best.0) {
            best = Some((score, node, crop));
        }
    }
    let Some((_, node, crop)) = best else {
        return plan(first, candidates, target, gap);
    };
    let mut cells = Vec::new();
    grid_cells(&nodes, &ratios, node, (0.0, 0.0, width, height), &mut cells);
    // The first image's tile comes first, then the companions in their order.
    cells.sort_by_key(|cell| cell.0);
    let variety = adaptive::variety(first, candidates.iter().map(|(path, _)| path));
    let tiles = cells_to_tiles(
        adaptive::mirror(
            cells.iter().map(|&(_, x, y, w, h)| (x, y, w, h)),
            (width, height),
            variety,
        ),
        (width, height),
        gap,
    );
    let companions = cells
        .iter()
        .filter(|cell| cell.0 > 0)
        .map(|cell| candidates[cell.0 - 1].0.clone())
        .collect();
    tracing::debug!(crop, images = cells.len(), "grid layout chosen");
    Some(Plan {
        companions,
        tiles,
        coverage: 1.0,
        layout: None,
    })
}

/// Pixel tiles for cells `(x, y, width, height)` that split a `width` ×
/// `height` monitor. Rounding shared edges the same way leaves no seams; a
/// gap is taken only from edges inside the monitor.
fn cells_to_tiles(
    cells: impl IntoIterator<Item = (f64, f64, f64, f64)>,
    (width, height): (f64, f64),
    gap: u32,
) -> Vec<Tile> {
    let half = f64::from(gap) / 2.0;
    cells
        .into_iter()
        .map(|(x, y, w, h)| {
            let inset =
                |edge: f64, outer: bool, toward: f64| if outer { edge } else { edge + toward };
            let left = inset(x, x < 0.5, half).round();
            let top = inset(y, y < 0.5, half).round();
            let right = inset(x + w, x + w > width - 0.5, -half).round();
            let bottom = inset(y + h, y + h > height - 0.5, -half).round();
            Tile {
                x: left as u32,
                y: top as u32,
                width: (right - left).max(1.0) as u32,
                height: (bottom - top).max(1.0) as u32,
            }
        })
        .collect()
}

/// The full-height width of an image on a monitor `target_height` tall, rounded up.
fn width_at((width, height): (u32, u32), target_height: u32) -> u32 {
    (u64::from(width) * u64::from(target_height)).div_ceil(u64::from(height.max(1))) as u32
}

/// The side-by-side layout: only a portrait image on a landscape monitor is
/// combined. Candidates are taken in order at full monitor height; images
/// that are not portrait are skipped (they stay in the cycle), and the search
/// stops at the first portrait image that no longer fits, with at most five
/// companions. The row is centered. Returns `None` when nothing fits next to
/// `first`.
pub fn plan_row(
    first: (u32, u32),
    candidates: impl IntoIterator<Item = (PathBuf, (u32, u32))>,
    target: (u32, u32),
    gap: u32,
) -> Option<Plan> {
    let portrait = |(width, height): (u32, u32)| width > 0 && height > width;
    let (target_width, target_height) = target;
    if target_width <= target_height || !portrait(first) {
        return None;
    }
    let mut widths = vec![width_at(first, target_height).min(target_width)];
    let mut used = widths[0];
    let mut companions = Vec::new();
    for (path, size) in candidates.into_iter().take(SCAN_LIMIT) {
        if !portrait(size) {
            continue;
        }
        let width = width_at(size, target_height);
        if used + gap + width > target_width {
            break;
        }
        used += gap + width;
        widths.push(width);
        companions.push(path);
        if companions.len() + 1 == MAX_IMAGES {
            break;
        }
    }
    if companions.is_empty() {
        return None;
    }
    let mut x = (target_width - used) / 2;
    let tiles = widths
        .iter()
        .map(|&width| {
            let tile = Tile {
                x,
                y: 0,
                width,
                height: target_height,
            };
            x += width + gap;
            tile
        })
        .collect();
    let covered: u64 = widths.iter().map(|&width| u64::from(width)).sum();
    Some(Plan {
        companions,
        tiles,
        coverage: covered as f64 / f64::from(target_width),
        layout: None,
    })
}

/// Draw `images` at their `tiles` over a blurred, darkened copy of the first
/// image on a `target` sized canvas, and save it as a JPEG in `cache`. The
/// same inputs reuse the existing file.
pub fn render(
    images: &[PathBuf],
    tiles: &[Tile],
    target: (u32, u32),
    cache: &Path,
) -> Result<PathBuf, Box<dyn std::error::Error + Send + Sync>> {
    let (width, height) = target;
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "Invalid combined wallpaper");
    if images.is_empty()
        || images.len() != tiles.len()
        || width == 0
        || height == 0
        || u64::from(width) * u64::from(height) > 64_000_000
        || tiles.iter().any(|tile| {
            tile.width == 0
                || tile.height == 0
                || u64::from(tile.x) + u64::from(tile.width) > u64::from(width)
                || u64::from(tile.y) + u64::from(tile.height) > u64::from(height)
        })
    {
        return Err(invalid().into());
    }
    let mut hash = DefaultHasher::new();
    for path in images {
        path.hash(&mut hash);
        let meta = fs::metadata(path)?;
        meta.len().hash(&mut hash);
        meta.modified()?.hash(&mut hash);
    }
    (width, height, tiles).hash(&mut hash);
    let file = cache.join(format!("{:016x}.jpg", hash.finish()));
    if file.is_file() {
        return Ok(file);
    }

    // Decode, scale, and draw one image at a time, each only at its tile's
    // size, so at most one source image is in memory next to the canvas.
    // Tiles that cover the whole monitor need no blurred background.
    let covered: u64 = tiles
        .iter()
        .map(|tile| u64::from(tile.width) * u64::from(tile.height))
        .sum();
    let filled = covered >= u64::from(width) * u64::from(height);
    let mut resizer = fast_image_resize::Resizer::new();
    let mut canvas: Option<RgbImage> = None;
    for (path, tile) in images.iter().zip(tiles) {
        let source = crate::utilities::dimensions(path)?;
        let image =
            crate::utilities::open_scaled(path, cover_size(source, (tile.width, tile.height)))?;
        if canvas.is_none() {
            canvas = Some(if filled {
                RgbImage::new(width, height)
            } else {
                background(&mut resizer, &image, target)?
            });
        }
        let image = crop_to(image, (tile.width, tile.height));
        let scaled = crate::utilities::resize_rgb(
            &mut resizer,
            image,
            (tile.width, tile.height),
            fast_image_resize::FilterType::CatmullRom,
        )?;
        if let Some(canvas) = canvas.as_mut() {
            image::imageops::overlay(canvas, &scaled, i64::from(tile.x), i64::from(tile.y));
        }
    }
    let canvas = canvas.ok_or_else(invalid)?;

    fs::create_dir_all(cache)?;
    let mut temp = tempfile::NamedTempFile::new_in(cache)?;
    // The encoder makes many small writes; buffer them.
    let mut writer = io::BufWriter::new(temp.as_file_mut());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, 90).write_image(
        canvas.as_raw(),
        width,
        height,
        image::ExtendedColorType::Rgb8,
    )?;
    io::Write::flush(&mut writer)?;
    drop(writer);
    temp.persist(&file).map_err(|e| io::Error::other(e.error))?;
    // While the app's window is open, Overview shows a preview of this
    // wallpaper; make it now from the canvas instead of decoding the file
    // again. Failing only means Overview makes it later.
    if crate::utilities::previews_wanted()
        && let Some(previews) = crate::utilities::preview_cache_dir()
        && let Err(error) = crate::utilities::preview_from(&file, &canvas, &previews)
    {
        tracing::warn!(%error, "could not prepare the preview of a combined wallpaper");
    }
    drop(canvas);
    crate::utilities::trim_memory_soon();
    Ok(file)
}

/// The size `source` is scaled to so it covers `tile`, cropping what is left
/// over; the decoder needs at least this much.
fn cover_size((width, height): (u32, u32), (tile_width, tile_height): (u32, u32)) -> (u32, u32) {
    let scale = (f64::from(tile_width) / f64::from(width.max(1)))
        .max(f64::from(tile_height) / f64::from(height.max(1)));
    let side = |length: u32| ((f64::from(length) * scale).ceil() as u32).max(1);
    (side(width), side(height))
}

/// `image` cropped to the shape of `tile`. Width is cut evenly from both
/// sides; height from the bottom more than the top for portrait images,
/// whose subject is usually in the upper part, and evenly otherwise. Images
/// that already have the tile's shape are left as they are.
fn crop_to(image: DynamicImage, (tile_width, tile_height): (u32, u32)) -> DynamicImage {
    let (width, height) = (image.width(), image.height());
    let wanted = f64::from(tile_width) / f64::from(tile_height);
    let shape = f64::from(width) / f64::from(height);
    if (shape / wanted - 1.0).abs() < 0.005 {
        return image;
    }
    if shape > wanted {
        let crop_width = ((f64::from(height) * wanted).round() as u32).clamp(1, width);
        image.crop_imm((width - crop_width) / 2, 0, crop_width, height)
    } else {
        let crop_height = ((f64::from(width) / wanted).round() as u32).clamp(1, height);
        let spare = height - crop_height;
        let top = if height > width { spare / 3 } else { spare / 2 };
        image.crop_imm(0, top, width, crop_height)
    }
}

/// A blurred, darkened copy of `image` that covers `target`. Blurring a
/// small copy and scaling it up keeps this fast for large monitors.
fn background(
    resizer: &mut fast_image_resize::Resizer,
    image: &DynamicImage,
    (width, height): (u32, u32),
) -> Result<RgbImage, Box<dyn std::error::Error + Send + Sync>> {
    let small = image
        .resize_to_fill(
            (width / 16).max(1),
            (height / 16).max(1),
            FilterType::Triangle,
        )
        .blur(3.0);
    let mut canvas = crate::utilities::resize_rgb(
        resizer,
        small,
        (width, height),
        fast_image_resize::FilterType::Bilinear,
    )?;
    for pixel in canvas.pixels_mut() {
        for channel in &mut pixel.0 {
            *channel = (u16::from(*channel) * 65 / 100) as u8;
        }
    }
    Ok(canvas)
}

/// A combined wallpaper that was shown, so Previous and reapplying can show
/// the same combination again.
struct Shown {
    target: String,
    first: PathBuf,
    combined: Vec<PathBuf>,
    file: PathBuf,
}

/// The combined wallpaper to show for an image.
pub struct Combined {
    pub file: PathBuf,
    pub combined: Vec<PathBuf>,
}

/// Builds and remembers combined wallpapers for the slideshow service.
pub struct Collages {
    settings: Cell<CollageSettings>,
    span: Cell<bool>,
    cache: Option<PathBuf>,
    shown: RefCell<VecDeque<Shown>>,
    /// The arrangements of the latest Adaptive Mosaic layouts, newest last,
    /// so the next one differs.
    recent: RefCell<VecDeque<String>>,
}

impl Collages {
    pub fn new(config: &crate::config::Config) -> Self {
        Self {
            settings: Cell::new(config.collage),
            span: Cell::new(config.fit_mode == crate::utilities::FitMode::Span),
            cache: crate::paths::cache_dir().map(|dir| dir.join("collages")),
            shown: RefCell::new(VecDeque::new()),
            recent: RefCell::new(VecDeque::new()),
        }
    }

    /// Like [`Collages::new`], with combined wallpapers kept in `cache`.
    pub fn with_cache(config: &crate::config::Config, cache: PathBuf) -> Self {
        Self {
            cache: Some(cache),
            ..Self::new(config)
        }
    }

    /// Use the settings of a reloaded configuration. Remembered combinations
    /// are dropped when the collage settings or the fit mode change. Returns
    /// whether the collage settings or fit mode changed.
    pub fn configure(&self, config: &crate::config::Config) -> bool {
        let span = config.fit_mode == crate::utilities::FitMode::Span;
        let changed = config.collage != self.settings.get() || span != self.span.get();
        if changed {
            self.shown.borrow_mut().clear();
        }
        self.settings.set(config.collage);
        self.span.set(span);
        changed
    }

    pub fn enabled(&self) -> bool {
        self.settings.get().enabled && self.cache.is_some()
    }

    /// Whether the fit mode spans one image across all monitors.
    pub fn span(&self) -> bool {
        self.span.get()
    }

    /// The combined wallpaper for `first` on the monitor named `target`.
    /// With `upcoming` images (possibly none), a new combination is planned
    /// from them; with `None`, the last combination shown for `first` is
    /// reused. Returns `None` when `first` should be shown alone. `size` is
    /// called only when a new combination is planned.
    pub fn combine(
        &self,
        target: &str,
        first: &Path,
        upcoming: Option<&[PathBuf]>,
        size: impl FnOnce() -> Option<(u32, u32)>,
    ) -> Option<Combined> {
        if !self.enabled() {
            return None;
        }
        let Some(upcoming) = upcoming else {
            return self.remembered(target, first);
        };
        let combined = self.combine_new(target, first, upcoming, size);
        if combined.is_none() {
            // `first` is shown alone now, so an older combination must not
            // be reported or shown again for it.
            self.forget(target, first);
        }
        combined
    }

    /// Reuse the last combination shown for `first` on `target`, or plan a new
    /// one from `upcoming` when none is remembered yet.
    pub fn combine_or_remember(
        &self,
        target: &str,
        first: &Path,
        upcoming: &[PathBuf],
        size: impl FnOnce() -> Option<(u32, u32)>,
    ) -> Option<Combined> {
        if !self.enabled() {
            return None;
        }
        if let Some(remembered) = self.remembered(target, first) {
            return Some(remembered);
        }
        self.combine_new(target, first, upcoming, size)
    }

    /// Plan, render, and remember a new combination; see [`Collages::combine`].
    fn combine_new(
        &self,
        target: &str,
        first: &Path,
        upcoming: &[PathBuf],
        size: impl FnOnce() -> Option<(u32, u32)>,
    ) -> Option<Combined> {
        let elapsed_ms = crate::utilities::elapsed_ms;
        let started = std::time::Instant::now();
        let first_size = crate::utilities::dimensions(first).ok()?;
        let size = size()?;
        let monitor_ms = elapsed_ms(started);
        let candidates: Vec<(PathBuf, (u32, u32))> = upcoming
            .iter()
            .filter(|path| path.as_path() != first)
            .take(SCAN_LIMIT)
            .filter_map(|path| Some((path.clone(), crate::utilities::dimensions(path).ok()?)))
            .collect();
        let sizes_ms = elapsed_ms(started) - monitor_ms;
        let settings = self.settings.get();
        let recent: Vec<String> = self.recent.borrow().iter().cloned().collect();
        let (planned, layout) = plan_layout(settings, first_size, candidates, size, &recent);
        let plan_ms = elapsed_ms(started) - monitor_ms - sizes_ms;
        let Some(plan) = planned else {
            tracing::info!(
                target,
                monitor_ms,
                sizes_ms,
                plan_ms,
                "showing one image; nothing to combine"
            );
            return None;
        };
        let render_started = std::time::Instant::now();
        let combined = plan.companions;
        let images: Vec<PathBuf> = std::iter::once(first.to_owned())
            .chain(combined.iter().cloned())
            .collect();
        let cache = self.cache.as_ref()?;
        let file = match render(&images, &plan.tiles, size, cache) {
            Ok(file) => {
                tracing::info!(
                    target,
                    layout,
                    companions = combined.len(),
                    monitor_ms,
                    sizes_ms,
                    plan_ms,
                    render_ms = elapsed_ms(render_started),
                    ram_mb = crate::utilities::ram_mb(),
                    peak_mb = crate::utilities::peak_ram_mb(),
                    commit_mb = crate::utilities::commit_mb(),
                    "combined wallpaper prepared"
                );
                crate::stats::combined_made(layout, elapsed_ms(started));
                file
            }
            Err(error) => {
                tracing::warn!(%error, "could not combine images; showing one image");
                return None;
            }
        };
        if let Some(layout) = plan.layout {
            let mut recent = self.recent.borrow_mut();
            recent.push_back(layout);
            while recent.len() > adaptive::RECENT_LAYOUTS {
                recent.pop_front();
            }
        }
        self.remember(Shown {
            target: target.to_owned(),
            first: first.to_owned(),
            combined: combined.clone(),
            file: file.clone(),
        });
        Some(Combined { file, combined })
    }

    /// The combination last shown for `first` on `target`, if its file still exists.
    pub fn remembered(&self, target: &str, first: &Path) -> Option<Combined> {
        if !self.enabled() {
            return None;
        }
        self.shown
            .borrow()
            .iter()
            .rev()
            .find(|shown| shown.target == target && shown.first == first && shown.file.is_file())
            .map(|shown| Combined {
                file: shown.file.clone(),
                combined: shown.combined.clone(),
            })
    }

    fn forget(&self, target: &str, first: &Path) {
        self.shown
            .borrow_mut()
            .retain(|entry| !(entry.target == target && entry.first == first));
    }

    fn remember(&self, shown: Shown) {
        let mut list = self.shown.borrow_mut();
        list.retain(|entry| !(entry.target == shown.target && entry.first == shown.first));
        list.push_back(shown);
        // Drop the oldest entries beyond KEEP, but never the newest entry of a
        // monitor: its file may be the wallpaper on screen right now.
        while list.len() > KEEP {
            let replaced = (0..list.len()).find(|&index| {
                list.iter()
                    .skip(index + 1)
                    .any(|later| later.target == list[index].target)
            });
            let Some(index) = replaced else {
                break;
            };
            list.remove(index);
        }
        let keep = list
            .iter()
            .filter_map(|entry| entry.file.file_name().map(ToOwned::to_owned))
            .collect();
        if let Some(cache) = &self.cache
            && let Err(error) = crate::utilities::prune_cache(cache, KEEP, u64::MAX, &keep)
        {
            tracing::warn!(%error, "could not clean up combined wallpapers");
        }
    }
}
