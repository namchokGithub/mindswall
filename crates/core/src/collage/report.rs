//! A report of how the combine layouts arrange a collection, for tuning
//! them: the slideshow is simulated on the images' sizes alone (nothing is
//! decoded or drawn), and the combined wallpapers it would show are
//! described.

use super::adaptive::RECENT_LAYOUTS;
use super::{Plan, SCAN_LIMIT, Tile, crop_loss, plan_layout, ratio};
use crate::config::CollageSettings;
use rand::SeedableRng;
use rand::seq::SliceRandom;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fmt;
use std::path::PathBuf;

/// What the simulated slideshow showed.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub wallpapers: usize,
    pub images: usize,
    pub target: (u32, u32),
    pub seed: u64,
    /// Wallpapers that showed one image.
    pub alone: usize,
    /// Combined wallpapers by the layout used.
    pub layouts: BTreeMap<String, usize>,
    /// Combined wallpapers by their number of images.
    pub counts: BTreeMap<usize, usize>,
    /// Largest cell area / smallest, per combined wallpaper.
    pub balance: Vec<f64>,
    /// Combined wallpapers whose largest cell is at least twice the next,
    /// with three or more images: one large image and smaller ones.
    pub dominant: usize,
    /// Where the first image's cell is: left, middle, or right third.
    pub first_at: [usize; 3],
    /// Where the largest cell is: left, middle, or right third.
    pub largest_at: [usize; 3],
    /// The largest crop of any image, per combined wallpaper.
    pub crop: Vec<f64>,
    /// Share of the monitor covered by images, per combined wallpaper.
    pub coverage: Vec<f64>,
    /// Combined wallpapers by their arrangement, such as `V(L,H(L,L))`.
    pub structures: HashMap<String, usize>,
}

/// The arrangement of `tiles` as nested splits: `V(a,b)` side by side,
/// `H(a,b)` one above the other, `L` one image, and `?n` for `n` tiles that
/// no straight line divides.
pub fn structure(tiles: &[Tile]) -> String {
    if tiles.len() <= 1 {
        return "L".into();
    }
    for vertical in [true, false] {
        let start = |tile: &Tile| if vertical { tile.x } else { tile.y };
        let end = |tile: &Tile| {
            if vertical {
                tile.x + tile.width
            } else {
                tile.y + tile.height
            }
        };
        let mut edges: Vec<u32> = tiles.iter().map(start).collect();
        edges.sort_unstable();
        edges.dedup();
        for &cut in edges.iter().skip(1) {
            let (before, after): (Vec<Tile>, Vec<Tile>) =
                tiles.iter().partition(|tile| start(tile) < cut);
            if before.iter().all(|tile| end(tile) <= cut) {
                return format!(
                    "{}({},{})",
                    if vertical { 'V' } else { 'H' },
                    structure(&before),
                    structure(&after)
                );
            }
        }
    }
    format!("?{}", tiles.len())
}

fn third(center: f64, length: f64) -> usize {
    ((center / length * 3.0).floor() as usize).min(2)
}

impl Report {
    fn record(&mut self, plan: &Plan, sizes: &[(u32, u32)], layout: &str) {
        let tiles = &plan.tiles;
        *self.layouts.entry(layout.to_owned()).or_default() += 1;
        *self.counts.entry(tiles.len()).or_default() += 1;
        let area = |tile: &Tile| f64::from(tile.width) * f64::from(tile.height);
        let mut areas: Vec<f64> = tiles.iter().map(area).collect();
        areas.sort_by(|a, b| b.total_cmp(a));
        if let (Some(largest), Some(smallest)) = (areas.first(), areas.last())
            && *smallest > 0.0
        {
            self.balance.push(largest / smallest);
        }
        if areas.len() >= 3 && areas[0] >= 2.0 * areas[1] {
            self.dominant += 1;
        }
        let width = f64::from(self.target.0);
        let center = |tile: &Tile| f64::from(tile.x) + f64::from(tile.width) / 2.0;
        if let Some(first) = tiles.first() {
            self.first_at[third(center(first), width)] += 1;
        }
        if let Some(largest) = tiles.iter().max_by(|a, b| area(a).total_cmp(&area(b))) {
            self.largest_at[third(center(largest), width)] += 1;
        }
        let crop = tiles
            .iter()
            .zip(sizes)
            .filter(|(tile, _)| tile.height > 0)
            .map(|(tile, size)| {
                crop_loss(ratio(*size), f64::from(tile.width) / f64::from(tile.height))
            })
            .fold(0.0, f64::max);
        self.crop.push(crop);
        self.coverage.push(plan.coverage.min(1.0));
        *self.structures.entry(structure(tiles)).or_default() += 1;
    }
}

/// Simulate `wallpapers` changes of a shuffled slideshow of images with
/// these `sizes` on a monitor of `target`, combined as in `settings`. Images
/// shown together count as shown, as in the slideshow, and the cycle starts
/// again when every image was shown. The same `seed` gives the same report.
pub fn simulate(
    sizes: &[(u32, u32)],
    target: (u32, u32),
    settings: CollageSettings,
    wallpapers: usize,
    seed: u64,
) -> Report {
    let mut report = Report {
        images: sizes.len(),
        target,
        seed,
        ..Report::default()
    };
    if sizes.is_empty() {
        return report;
    }
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
    let mut queue: Vec<usize> = (0..sizes.len()).collect();
    queue.shuffle(&mut rng);
    let mut shown = vec![false; sizes.len()];
    let mut position = 0;
    let mut recent: VecDeque<String> = VecDeque::new();
    for _ in 0..wallpapers {
        while position < queue.len() && shown[queue[position]] {
            position += 1;
        }
        if position >= queue.len() {
            queue.shuffle(&mut rng);
            shown.fill(false);
            position = 0;
        }
        let first = queue[position];
        shown[first] = true;
        position += 1;
        let candidates: Vec<(PathBuf, (u32, u32))> = queue[position..]
            .iter()
            .filter(|&&index| !shown[index])
            .take(SCAN_LIMIT)
            .map(|&index| (PathBuf::from(index.to_string()), sizes[index]))
            .collect();
        let recent_list: Vec<String> = recent.iter().cloned().collect();
        let (plan, layout) = plan_layout(settings, sizes[first], candidates, target, &recent_list);
        report.wallpapers += 1;
        let Some(plan) = plan else {
            report.alone += 1;
            continue;
        };
        let mut images = vec![sizes[first]];
        for companion in &plan.companions {
            if let Some(index) = companion
                .to_str()
                .and_then(|name| name.parse::<usize>().ok())
            {
                shown[index] = true;
                images.push(sizes[index]);
            }
        }
        report.record(&plan, &images, layout);
        if let Some(signature) = plan.layout.clone() {
            recent.push_back(signature);
            while recent.len() > RECENT_LAYOUTS {
                recent.pop_front();
            }
        }
    }
    report
}

fn percent(part: usize, whole: usize) -> String {
    if whole == 0 {
        "0%".into()
    } else {
        format!("{:.0}%", part as f64 * 100.0 / whole as f64)
    }
}

fn quantile(values: &[f64], share: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted[((sorted.len() - 1) as f64 * share).round() as usize]
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let combined = self.wallpapers - self.alone;
        writeln!(
            f,
            "{} wallpapers from {} images on {}x{} (seed {})",
            self.wallpapers, self.images, self.target.0, self.target.1, self.seed
        )?;
        writeln!(
            f,
            "Shown alone: {} ({}); combined: {} ({})",
            self.alone,
            percent(self.alone, self.wallpapers),
            combined,
            percent(combined, self.wallpapers)
        )?;
        if combined == 0 {
            return Ok(());
        }
        writeln!(f, "\nLayouts used:")?;
        for (layout, count) in &self.layouts {
            writeln!(
                f,
                "  {layout:<20} {count:>6}  {}",
                percent(*count, combined)
            )?;
        }
        writeln!(f, "\nImages per combined wallpaper:")?;
        for (images, count) in &self.counts {
            writeln!(
                f,
                "  {images:<20} {count:>6}  {}",
                percent(*count, combined)
            )?;
        }
        writeln!(f, "\nLargest cell / smallest cell:")?;
        let bins = [
            ("up to 1.5x", 0.0, 1.5),
            ("1.5x to 2x", 1.5, 2.0),
            ("2x to 3x", 2.0, 3.0),
            ("3x to 5x", 3.0, 5.0),
            ("more than 5x", 5.0, f64::INFINITY),
        ];
        for (label, low, high) in bins {
            let count = self
                .balance
                .iter()
                .filter(|value| **value > low && **value <= high)
                .count();
            writeln!(f, "  {label:<20} {count:>6}  {}", percent(count, combined))?;
        }
        writeln!(
            f,
            "  median {:.2}x, 90th percentile {:.2}x",
            quantile(&self.balance, 0.5),
            quantile(&self.balance, 0.9)
        )?;
        writeln!(
            f,
            "\nOne large image with smaller ones (largest at least 2x the next, 3+ images): {} ({})",
            self.dominant,
            percent(self.dominant, combined)
        )?;
        let thirds = |counts: &[usize; 3]| {
            format!(
                "left {}, middle {}, right {}",
                percent(counts[0], combined),
                percent(counts[1], combined),
                percent(counts[2], combined)
            )
        };
        writeln!(f, "First image: {}", thirds(&self.first_at))?;
        writeln!(f, "Largest cell: {}", thirds(&self.largest_at))?;
        writeln!(
            f,
            "\nLargest crop per wallpaper: median {:.1}%, 90th percentile {:.1}%, most {:.1}%",
            quantile(&self.crop, 0.5) * 100.0,
            quantile(&self.crop, 0.9) * 100.0,
            quantile(&self.crop, 1.0) * 100.0
        )?;
        writeln!(
            f,
            "Monitor covered by images: median {:.0}%, 10th percentile {:.0}%",
            quantile(&self.coverage, 0.5) * 100.0,
            quantile(&self.coverage, 0.1) * 100.0
        )?;
        writeln!(
            f,
            "\nMost common arrangements (V side by side, H stacked, L image):"
        )?;
        let mut structures: Vec<(&String, &usize)> = self.structures.iter().collect();
        structures.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
        for (structure, count) in structures.into_iter().take(10) {
            writeln!(
                f,
                "  {structure:<32} {count:>6}  {}",
                percent(*count, combined)
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::CollageLayout;

    fn tile(x: u32, y: u32, width: u32, height: u32) -> Tile {
        Tile {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn arrangements_are_named_by_their_splits() {
        assert_eq!(structure(&[tile(0, 0, 100, 100)]), "L");
        let tiles = [
            tile(0, 0, 50, 100),
            tile(50, 0, 50, 50),
            tile(50, 50, 50, 50),
        ];
        assert_eq!(structure(&tiles), "V(L,H(L,L))");
        // A gap between tiles still divides them.
        let tiles = [tile(0, 0, 48, 100), tile(52, 0, 48, 100)];
        assert_eq!(structure(&tiles), "V(L,L)");
    }

    #[test]
    fn the_same_seed_gives_the_same_report() {
        let sizes: Vec<(u32, u32)> = (0..60)
            .map(|index| match index % 3 {
                0 => (1080, 1620),
                1 => (1920, 1080),
                _ => (1200, 1200),
            })
            .collect();
        let settings = CollageSettings {
            enabled: true,
            layout: CollageLayout::Adaptive,
            ..CollageSettings::default()
        };
        let first = simulate(&sizes, (1920, 1080), settings, 200, 7);
        let again = simulate(&sizes, (1920, 1080), settings, 200, 7);
        assert_eq!(first.wallpapers, 200);
        assert_eq!(first.alone, again.alone);
        assert_eq!(first.counts, again.counts);
        assert_eq!(first.structures, again.structures);
        // Landscape images already fit the monitor and show alone.
        assert!(first.alone > 0 && first.alone < 200);
        assert!(first.to_string().contains("Images per combined wallpaper"));
    }
}
