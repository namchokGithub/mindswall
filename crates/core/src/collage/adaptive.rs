//! Adaptive Mosaic (v4): two to six images that fill the whole monitor,
//! arranged by recursive guillotine partitioning (a BSP tree) and chosen for
//! how well their shapes fit together rather than their order in the cycle.
//!
//! The search stays small: the candidates are ranked by how well each pairs
//! with the first image and only the best few are kept; layouts of each set
//! of images are built bottom-up, keeping one layout per band of shapes (the
//! most even one), so six images do not mean tens of thousands of trees per
//! set. Each surviving layout is stretched to the monitor, its splits are
//! moved toward even cells while every image stays within the crop limit,
//! and the result is scored.

use super::{
    FITS_ALONE, MAX_GRID_CROP, MAX_SHAPE, MAX_UPSCALE, MIN_GRID_CELL, Plan, SCAN_LIMIT,
    cells_to_tiles, coverage_alone, ratio,
};
use std::path::PathBuf;

/// How many candidates are kept after ranking them against the first image.
const POOL: usize = 7;
/// Most images in one layout, including the first.
const MAX_IMAGES: usize = 6;
/// Layout shapes are grouped in bands this wide (natural log of width /
/// height); each band keeps one layout per set of images.
const BAND: f64 = 0.1;
const BAND_MIN: f64 = -3.4;
const BANDS: usize = 68;
/// How many recent layout shapes are avoided.
pub const RECENT_LAYOUTS: usize = 5;
/// How far the splits may be moved toward even cells, as shares of the way.
const RELAX_STEPS: [f64; 3] = [0.0, 0.5, 1.0];
/// Crop up to this share of an image costs nothing; beyond it the cost
/// grows to the limit ([`MAX_GRID_CROP`]). Spending a little crop on evenly
/// sized cells looks better than one large image beside small ones.
pub(super) const FREE_CROP: f64 = 0.05;
/// The largest cell may be this many times the smallest for free; the
/// balance cost is full at [`WORST_BALANCE`].
const FREE_BALANCE: f64 = 1.5;
const WORST_BALANCE: f64 = 6.0;
/// Layouts with more images than this cost [`EXTRA_IMAGE`] for each one.
const PREFERRED_IMAGES: usize = 4;
const EXTRA_IMAGE: f64 = 0.04;
/// Layouts within this of the best score are equally good; the images
/// decide which one is shown, so the same shapes do not always look alike.
const NEAR_BEST: f64 = 0.03;

/// The cost of cropping `crop` of an image, from 0 to 1; see [`FREE_CROP`].
pub(super) fn crop_cost(crop: f64) -> f64 {
    ((crop - FREE_CROP) / (MAX_GRID_CROP - FREE_CROP))
        .clamp(0.0, 1.0)
        .powi(2)
}

/// The cost of the largest cell being `ratio` times the smallest, from 0
/// to 1; see [`FREE_BALANCE`].
pub(super) fn balance_cost(ratio: f64) -> f64 {
    ((ratio.ln() - FREE_BALANCE.ln()) / (WORST_BALANCE.ln() - FREE_BALANCE.ln())).clamp(0.0, 1.0)
}

/// A number from the images, to pick among equally good layouts and to
/// mirror them, so the choice varies with the images but repeats for the
/// same ones.
pub(super) fn variety<'a>(first: (u32, u32), paths: impl IntoIterator<Item = &'a PathBuf>) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    first.hash(&mut hasher);
    for path in paths {
        path.hash(&mut hasher);
    }
    hasher.finish()
}

/// Mirror cells `(x, y, width, height)` across the monitor, left to right
/// when bit 32 of `variety` is set and top to bottom when bit 33 is, so the
/// first image is not always at the top left.
pub(super) fn mirror(
    cells: impl Iterator<Item = (f64, f64, f64, f64)>,
    (width, height): (f64, f64),
    variety: u64,
) -> Vec<(f64, f64, f64, f64)> {
    let (across, down) = (variety >> 32 & 1 == 1, variety >> 33 & 1 == 1);
    cells
        .map(|(x, y, w, h)| {
            (
                if across { width - x - w } else { x },
                if down { height - y - h } else { y },
                w,
                h,
            )
        })
        .collect()
}

/// The share of an image lost when it is cropped to fill a slot.
pub fn crop_loss(image_ratio: f64, slot_ratio: f64) -> f64 {
    1.0 - (image_ratio / slot_ratio).min(slot_ratio / image_ratio)
}

fn band(shape: f64) -> Option<usize> {
    let index = ((shape.ln() - BAND_MIN) / BAND).floor();
    (index >= 0.0 && (index as usize) < BANDS).then_some(index as usize)
}

/// The shape of two parts split side by side (`vertical`) or one above the
/// other, and the share of the first part (its width or height).
fn join(a: f64, b: f64, vertical: bool) -> (f64, f64) {
    if vertical {
        (a + b, a / (a + b))
    } else {
        (1.0 / (1.0 / a + 1.0 / b), (1.0 / a) / (1.0 / a + 1.0 / b))
    }
}

/// Two parts, each a (set of images, shape band), split side by side
/// (`vertical`) or one above the other.
type Split = (bool, (usize, usize), (usize, usize));

/// The best layout found for a set of images in one shape band.
#[derive(Debug, Clone, Copy)]
struct Layout {
    shape: f64,
    /// The smallest and largest image cell, as shares of the layout's area.
    smallest: f64,
    largest: f64,
    /// How it was made: a single image, or two parts split.
    split: Option<Split>,
}

impl Layout {
    fn evenness(&self) -> f64 {
        self.smallest / self.largest
    }
}

#[derive(Debug, Clone)]
enum Tree {
    Leaf(usize),
    Split {
        vertical: bool,
        first: Box<Tree>,
        second: Box<Tree>,
    },
}

impl Tree {
    fn shape(&self, ratios: &[f64]) -> f64 {
        match self {
            Tree::Leaf(item) => ratios[*item],
            Tree::Split {
                vertical,
                first,
                second,
            } => join(first.shape(ratios), second.shape(ratios), *vertical).0,
        }
    }

    fn leaves(&self) -> usize {
        match self {
            Tree::Leaf(_) => 1,
            Tree::Split { first, second, .. } => first.leaves() + second.leaves(),
        }
    }

    /// The arrangement without its images and ignoring which side each part
    /// is on, so a mirrored arrangement counts as the same one.
    fn shape_signature(&self) -> String {
        match self {
            Tree::Leaf(_) => "L".into(),
            Tree::Split {
                vertical,
                first,
                second,
            } => {
                let (a, b) = (first.shape_signature(), second.shape_signature());
                let (a, b) = if a <= b { (a, b) } else { (b, a) };
                format!("{}({a},{b})", if *vertical { 'V' } else { 'H' })
            }
        }
    }

    /// The arrangement without its images, such as `V(L,H(L,L))`.
    #[cfg(test)]
    fn signature(&self) -> String {
        match self {
            Tree::Leaf(_) => "L".into(),
            Tree::Split {
                vertical,
                first,
                second,
            } => format!(
                "{}({},{})",
                if *vertical { 'V' } else { 'H' },
                first.signature(),
                second.signature()
            ),
        }
    }
}

/// Layouts of every set of up to [`MAX_IMAGES`] items, one per shape band.
fn layouts(ratios: &[f64]) -> Vec<Vec<Option<Layout>>> {
    let count = ratios.len();
    let mut table: Vec<Vec<Option<Layout>>> = vec![vec![None; BANDS]; 1 << count];
    let mut sets: Vec<usize> = (1..(1usize << count))
        .filter(|set| set.count_ones() as usize <= MAX_IMAGES)
        .collect();
    sets.sort_by_key(|set| set.count_ones());
    for set in sets {
        if set.count_ones() == 1 {
            let item = set.trailing_zeros() as usize;
            if let Some(index) = band(ratios[item]) {
                table[set][index] = Some(Layout {
                    shape: ratios[item],
                    smallest: 1.0,
                    largest: 1.0,
                    split: None,
                });
            }
            continue;
        }
        // Each split once: the part holding the lowest item comes first.
        let lowest = 1usize << set.trailing_zeros();
        let mut part = (set - 1) & set;
        while part > 0 {
            if part & lowest != 0 {
                let rest = set & !part;
                for (band_a, a) in table[part].clone().into_iter().enumerate() {
                    let Some(a) = a else { continue };
                    for (band_b, b) in table[rest].clone().into_iter().enumerate() {
                        let Some(b) = b else { continue };
                        for vertical in [true, false] {
                            let (shape, share) = join(a.shape, b.shape, vertical);
                            let Some(index) = band(shape) else { continue };
                            let option = Layout {
                                shape,
                                smallest: (a.smallest * share).min(b.smallest * (1.0 - share)),
                                largest: (a.largest * share).max(b.largest * (1.0 - share)),
                                split: Some((vertical, (part, band_a), (rest, band_b))),
                            };
                            let slot = &mut table[set][index];
                            if slot.is_none_or(|kept| option.evenness() > kept.evenness()) {
                                *slot = Some(option);
                            }
                        }
                    }
                }
            }
            part = (part - 1) & set;
        }
    }
    table
}

fn tree(table: &[Vec<Option<Layout>>], set: usize, index: usize) -> Tree {
    let option = table[set][index].expect("layout exists");
    match option.split {
        None => Tree::Leaf(set.trailing_zeros() as usize),
        Some((vertical, (a, band_a), (b, band_b))) => Tree::Split {
            vertical,
            first: Box::new(tree(table, a, band_a)),
            second: Box::new(tree(table, b, band_b)),
        },
    }
}

/// One image's cell on the monitor and how much of the image it crops.
#[derive(Debug, Clone, Copy)]
struct Cell {
    item: usize,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    crop: f64,
}

/// Place `tree` in `rect`, whose shape differs from the tree's own by the
/// factor `distortion`. Each split moves `relax` of the way from the share
/// that fits its images exactly toward cells sized by their number of
/// images, as far as every image stays within the crop limit.
fn place(
    tree: &Tree,
    ratios: &[f64],
    rect: (f64, f64, f64, f64),
    distortion: f64,
    relax: f64,
    cells: &mut Vec<Cell>,
) {
    let (x, y, width, height) = rect;
    match tree {
        Tree::Leaf(item) => cells.push(Cell {
            item: *item,
            x,
            y,
            width,
            height,
            crop: crop_loss(1.0, distortion),
        }),
        Tree::Split {
            vertical,
            first,
            second,
        } => {
            let (exact, even) = (
                join(first.shape(ratios), second.shape(ratios), *vertical).1,
                first.leaves() as f64 / (first.leaves() + second.leaves()) as f64,
            );
            // A part given a larger share than fits it exactly is stretched
            // along the split; its images are cropped by that factor.
            let factors = |share: f64| {
                if *vertical {
                    (
                        distortion * share / exact,
                        distortion * (1.0 - share) / (1.0 - exact),
                    )
                } else {
                    (
                        distortion * exact / share,
                        distortion * (1.0 - exact) / (1.0 - share),
                    )
                }
            };
            let fits = |share: f64| {
                let (a, b) = factors(share);
                crop_loss(1.0, a) <= MAX_GRID_CROP && crop_loss(1.0, b) <= MAX_GRID_CROP
            };
            // Back off from the wanted move until both parts fit.
            let mut step = relax;
            let mut share = exact + (even - exact) * step;
            while step > 0.0 && !fits(share) {
                step = (step - 0.125).max(0.0);
                share = exact + (even - exact) * step;
            }
            let (a, b) = factors(share);
            if *vertical {
                let split = width * share;
                place(first, ratios, (x, y, split, height), a, relax, cells);
                place(
                    second,
                    ratios,
                    (x + split, y, width - split, height),
                    b,
                    relax,
                    cells,
                );
            } else {
                let split = height * share;
                place(first, ratios, (x, y, width, split), a, relax, cells);
                place(
                    second,
                    ratios,
                    (x, y + split, width, height - split),
                    b,
                    relax,
                    cells,
                );
            }
        }
    }
}

/// The weighted penalty of a placed layout, lower being better, or `None`
/// when it breaks a hard limit (too much crop, too small a cell, or an image
/// enlarged more than twice).
fn penalty(cells: &[Cell], sizes: &[(u32, u32)], area: f64, repeated: bool) -> Option<f64> {
    // The costs below are 0 to 1 each.
    let clamp = |value: f64| value.clamp(0.0, 1.0);
    let count = cells.len() as f64;
    let mut crop_sum = 0.0;
    let mut crop_max: f64 = 0.0;
    let mut resolution = 0.0;
    let mut geometry = 0.0;
    let mut smallest = f64::INFINITY;
    let mut largest: f64 = 0.0;
    for cell in cells {
        if cell.crop > MAX_GRID_CROP + 1e-9 {
            return None;
        }
        let share = cell.width * cell.height / area;
        if share < MIN_GRID_CELL {
            return None;
        }
        let (image_width, image_height) =
            (f64::from(sizes[cell.item].0), f64::from(sizes[cell.item].1));
        let scale = (cell.width / image_width).max(cell.height / image_height);
        if scale > MAX_UPSCALE {
            return None;
        }
        crop_sum += crop_cost(cell.crop);
        crop_max = crop_max.max(crop_cost(cell.crop));
        resolution += clamp((scale - 1.0) / (MAX_UPSCALE - 1.0));
        // Narrow cells (beyond 2:1, worst at 4:1) and small cells (below
        // 12% of the monitor, worst at the 5% limit) look awkward.
        let narrow =
            clamp(((cell.width / cell.height).ln().abs() - 2f64.ln()) / (4f64.ln() - 2f64.ln()));
        let small = clamp((0.12 - share) / (0.12 - MIN_GRID_CELL));
        geometry += narrow.max(small);
        smallest = smallest.min(share);
        largest = largest.max(share);
    }
    let crop = 0.5 * crop_sum / count + 0.5 * crop_max;
    let balance = balance_cost(largest / smallest);
    let resolution = resolution / count;
    let geometry = geometry / count;
    let repetition = if repeated { 1.0 } else { 0.0 };
    let extra = cells.len().saturating_sub(PREFERRED_IMAGES) as f64;
    Some(
        crop * 0.30
            + balance * 0.35
            + resolution * 0.10
            + geometry * 0.10
            + repetition * 0.15
            + extra * EXTRA_IMAGE,
    )
}

/// Choose two to six images, `first` among them, and arrange them to fill
/// the `target` monitor without empty space (Adaptive Mosaic, v4).
///
/// Candidates are the first usable of the upcoming images, ranked by how
/// close `first` and each one side by side or stacked come to the monitor's
/// shape, keeping the best [`POOL`]. Every layout of `first` with up to five
/// of them is considered (one per band of shapes), stretched to the monitor,
/// relaxed toward even cells, and scored on crop, balance, resolution, cell
/// shape, and whether its arrangement is among `recent`. No image loses more
/// than [`MAX_GRID_CROP`] or is enlarged more than twice. An image that
/// already fits the monitor is shown alone; when nothing fits, the Grid
/// layout (v3) is tried, and then the Justified layout (v2).
pub fn plan_adaptive(
    first: (u32, u32),
    candidates: impl IntoIterator<Item = (PathBuf, (u32, u32))>,
    target: (u32, u32),
    gap: u32,
    recent: &[String],
) -> Option<Plan> {
    let valid = |(width, height): (u32, u32)| width > 0 && height > 0;
    if !valid(first) || !valid(target) || coverage_alone(first, target) >= FITS_ALONE {
        return None;
    }
    let all: Vec<(PathBuf, (u32, u32))> = candidates
        .into_iter()
        .take(SCAN_LIMIT)
        .filter(|(_, size)| valid(*size) && (1.0 / MAX_SHAPE..=MAX_SHAPE).contains(&ratio(*size)))
        .collect();
    let (width, height) = (f64::from(target.0), f64::from(target.1));
    let screen = width / height;
    // Rank by the crop of the pair with `first`; earlier images win ties.
    let mut ranked: Vec<(usize, f64)> = all
        .iter()
        .enumerate()
        .map(|(index, (_, size))| {
            let pair = |vertical| crop_loss(join(ratio(first), ratio(*size), vertical).0, screen);
            (index, pair(true).min(pair(false)))
        })
        .collect();
    ranked.sort_by(|a, b| {
        ((a.1 / 0.02).floor(), a.0)
            .partial_cmp(&((b.1 / 0.02).floor(), b.0))
            .expect("finite")
    });
    let pool: Vec<&(PathBuf, (u32, u32))> = ranked
        .iter()
        .take(POOL)
        .map(|&(index, _)| &all[index])
        .collect();
    if pool.is_empty() {
        return super::plan_grid(first, all, target, gap);
    }
    let sizes: Vec<(u32, u32)> = std::iter::once(first)
        .chain(pool.iter().map(|(_, size)| *size))
        .collect();
    let ratios: Vec<f64> = sizes.iter().map(|&size| ratio(size)).collect();
    let table = layouts(&ratios);
    // Every layout within [`NEAR_BEST`] of the best score so far.
    let mut near: Vec<(f64, Vec<Cell>, String)> = Vec::new();
    let mut best_score = f64::INFINITY;
    for (set, options) in table.iter().enumerate() {
        if set & 1 == 0 || set.count_ones() < 2 {
            continue;
        }
        for (index, option) in options.iter().enumerate() {
            let Some(option) = option else { continue };
            if crop_loss(option.shape, screen) > MAX_GRID_CROP {
                continue;
            }
            let layout = tree(&table, set, index);
            let signature = layout.shape_signature();
            let repeated = recent.contains(&signature);
            let distortion = screen / option.shape;
            for relax in RELAX_STEPS {
                let mut cells = Vec::new();
                place(
                    &layout,
                    &ratios,
                    (0.0, 0.0, width, height),
                    distortion,
                    relax,
                    &mut cells,
                );
                let Some(score) = penalty(&cells, &sizes, width * height, repeated) else {
                    continue;
                };
                if score <= best_score + NEAR_BEST {
                    if score < best_score {
                        best_score = score;
                        near.retain(|option| option.0 <= best_score + NEAR_BEST);
                    }
                    near.push((score, cells, signature.clone()));
                }
            }
        }
    }
    if near.is_empty() {
        return super::plan_grid(first, all, target, gap);
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.2.cmp(&b.2)));
    let variety = variety(first, pool.iter().map(|(path, _)| path));
    let pick = (variety % near.len() as u64) as usize;
    let (score, mut cells, signature) = near.swap_remove(pick);
    // The first image's tile comes first, then the companions in order.
    cells.sort_by_key(|cell| cell.item);
    let tiles = cells_to_tiles(
        mirror(
            cells
                .iter()
                .map(|cell| (cell.x, cell.y, cell.width, cell.height)),
            (width, height),
            variety,
        ),
        (width, height),
        gap,
    );
    let companions = cells
        .iter()
        .skip(1)
        .map(|cell| pool[cell.item - 1].0.clone())
        .collect();
    tracing::debug!(score, images = cells.len(), layout = %signature, "adaptive mosaic chosen");
    Some(Plan {
        companions,
        tiles,
        coverage: 1.0,
        layout: Some(signature),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_loss_follows_the_shapes() {
        // 0.75 in a 0.80 slot keeps 93.75%.
        assert!((crop_loss(0.75, 0.80) - 0.0625).abs() < 1e-9);
        assert_eq!(crop_loss(1.5, 1.5), 0.0);
        assert!((crop_loss(2.0, 1.0) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_little_crop_is_free_and_uneven_cells_cost() {
        assert_eq!(crop_cost(0.03), 0.0);
        assert!(crop_cost(0.10) > 0.0 && crop_cost(0.10) < crop_cost(0.14));
        assert_eq!(crop_cost(0.20), 1.0);
        assert_eq!(balance_cost(1.4), 0.0);
        assert!(balance_cost(4.0) > 0.5);
        assert_eq!(balance_cost(10.0), 1.0);
    }

    #[test]
    fn mirroring_keeps_cells_on_the_monitor() {
        let cells = [(0.0, 0.0, 600.0, 1080.0), (600.0, 0.0, 1320.0, 540.0)];
        let across = mirror(cells.into_iter(), (1920.0, 1080.0), 1 << 32);
        assert_eq!(across[0], (1320.0, 0.0, 600.0, 1080.0));
        assert_eq!(across[1], (0.0, 0.0, 1320.0, 540.0));
        let down = mirror(cells.into_iter(), (1920.0, 1080.0), 1 << 33);
        assert_eq!(down[1], (600.0, 540.0, 1320.0, 540.0));
        assert_eq!(mirror(cells.into_iter(), (1920.0, 1080.0), 0), cells);
    }

    #[test]
    fn portraits_get_even_cells_rather_than_one_large_image() {
        // Three 2:3 portraits across a 16:9 monitor crop about 11% each,
        // which beats one large portrait beside a column of small ones.
        let candidates: Vec<(PathBuf, (u32, u32))> = (0..12)
            .map(|index| (PathBuf::from(format!("{index}.jpg")), (1200, 1800)))
            .collect();
        let plan = plan_adaptive((1200, 1800), candidates, (2560, 1440), 0, &[]).unwrap();
        let areas: Vec<u32> = plan
            .tiles
            .iter()
            .map(|tile| tile.width * tile.height)
            .collect();
        let (largest, smallest) = (*areas.iter().max().unwrap(), *areas.iter().min().unwrap());
        assert!(
            f64::from(largest) / f64::from(smallest) < 1.5,
            "{:?}",
            plan.tiles
        );
        let covered: u32 = areas.iter().sum();
        assert_eq!(covered, 2560 * 1440);
    }

    #[test]
    fn joined_shapes_add_up() {
        assert_eq!(join(1.0, 1.0, true), (2.0, 0.5));
        let (shape, share) = join(2.0, 2.0, false);
        assert!((shape - 1.0).abs() < 1e-9 && (share - 0.5).abs() < 1e-9);
    }

    #[test]
    fn relaxed_splits_keep_every_crop_within_the_limit() {
        // A narrow and a wider image side by side, close to 16:9.
        let ratios = [0.6, 1.2];
        let layout = Tree::Split {
            vertical: true,
            first: Box::new(Tree::Leaf(0)),
            second: Box::new(Tree::Leaf(1)),
        };
        let screen = 16.0 / 9.0;
        let distortion = screen / layout.shape(&ratios);
        let mut exact = Vec::new();
        place(
            &layout,
            &ratios,
            (0.0, 0.0, 1920.0, 1080.0),
            distortion,
            0.0,
            &mut exact,
        );
        let mut relaxed = Vec::new();
        place(
            &layout,
            &ratios,
            (0.0, 0.0, 1920.0, 1080.0),
            distortion,
            1.0,
            &mut relaxed,
        );
        let share = |cells: &[Cell]| cells[0].width / 1920.0;
        // Moving toward even cells widens the narrow first cell.
        assert!(share(&relaxed) > share(&exact));
        assert!(relaxed.iter().all(|cell| cell.crop <= MAX_GRID_CROP + 1e-9));
        assert_eq!(layout.signature(), "V(L,L)");
    }
}
