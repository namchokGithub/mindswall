//! Auto: picks the combine layout for each image.
//!
//! Only layouts that suit the image are planned, chosen from image sizes
//! alone (no decoding): an image that fits the monitor is shown as it is;
//! one within the crop limit is planned as a Grid (v3); otherwise the gapless
//! Adaptive Mosaic (v4) is weighed against a layout that keeps every image
//! whole — Side by side (v1) for a row of portrait images on a landscape
//! monitor, or Justified (v2). The plans are scored the same way and the best
//! one is rendered. When none works, the image is shown alone over a blurred
//! copy of itself instead of with empty bars.

use super::{
    COMBINE_BELOW, FITS_ALONE, MAX_GRID_CROP, MAX_UPSCALE, Plan, Tile, coverage_alone, crop_loss,
    plan, plan_adaptive, plan_grid, plan_row, ratio,
};
use std::path::PathBuf;

/// The layout Auto chose, for the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Row,
    Justified,
    Grid,
    Adaptive,
    /// The image alone over a blurred copy of itself.
    Blurred,
}

impl Choice {
    pub fn name(self) -> &'static str {
        match self {
            Choice::Row => "side by side",
            Choice::Justified => "justified",
            Choice::Grid => "grid",
            Choice::Adaptive => "adaptive",
            Choice::Blurred => "blurred background",
        }
    }
}

/// Empty space counts fully against a layout at this share of the monitor.
const FULL_UNUSED: f64 = 0.3;

/// The penalty of a plan, lower being better: empty space 40%, crop 30%,
/// balance 15%, and enlargement 15%, each from 0 to 1.
fn penalty(plan: &Plan, sizes: &[(u32, u32)], target: (u32, u32)) -> f64 {
    let clamp = |value: f64| value.clamp(0.0, 1.0);
    let area = f64::from(target.0) * f64::from(target.1);
    let mut covered = 0.0;
    let (mut crop_sum, mut crop_max, mut upscale) = (0.0, 0.0f64, 0.0);
    let (mut smallest, mut largest) = (f64::INFINITY, 0.0f64);
    for (tile, &(width, height)) in plan.tiles.iter().zip(sizes) {
        let (tile_width, tile_height) = (f64::from(tile.width), f64::from(tile.height));
        let share = tile_width * tile_height / area;
        covered += share;
        let crop = crop_loss(ratio((width, height)), tile_width / tile_height);
        crop_sum += crop;
        crop_max = crop_max.max(crop);
        let scale = (tile_width / f64::from(width)).max(tile_height / f64::from(height));
        upscale += clamp((scale - 1.0) / (MAX_UPSCALE - 1.0));
        smallest = smallest.min(share);
        largest = largest.max(share);
    }
    let count = plan.tiles.len().max(1) as f64;
    let unused = clamp((1.0 - covered) / FULL_UNUSED);
    let crop = clamp((0.5 * crop_sum / count + 0.5 * crop_max) / MAX_GRID_CROP);
    let balance = if plan.tiles.len() < 2 {
        0.0
    } else {
        clamp(((largest / smallest).ln() - 2f64.ln()) / (12f64.ln() - 2f64.ln()))
    };
    unused * 0.40 + crop * 0.30 + balance * 0.15 + upscale / count * 0.15
}

/// `first` fitted inside `target` and centered, to draw over a blurred copy.
fn fitted(first: (u32, u32), (width, height): (u32, u32)) -> Tile {
    let scale = (f64::from(width) / f64::from(first.0)).min(f64::from(height) / f64::from(first.1));
    let tile_width = (f64::from(first.0) * scale)
        .round()
        .clamp(1.0, f64::from(width)) as u32;
    let tile_height = (f64::from(first.1) * scale)
        .round()
        .clamp(1.0, f64::from(height)) as u32;
    Tile {
        x: (width - tile_width) / 2,
        y: (height - tile_height) / 2,
        width: tile_width,
        height: tile_height,
    }
}

/// Plan `first` with whichever layout suits it best; see the module notes.
/// `gap` is the Justified and Side by side gap, `grid_gap` the Grid and
/// Adaptive Mosaic gap. Returns `None` only when `first` already fits the
/// monitor and is shown as it is.
pub fn plan_auto(
    first: (u32, u32),
    candidates: Vec<(PathBuf, (u32, u32))>,
    target: (u32, u32),
    gap: u32,
    grid_gap: u32,
    recent: &[String],
) -> Option<(Plan, Choice)> {
    let valid = |(width, height): (u32, u32)| width > 0 && height > 0;
    if !valid(first) || !valid(target) {
        return None;
    }
    let alone = coverage_alone(first, target);
    if alone >= FITS_ALONE {
        return None;
    }
    let sizes_of = |plan: &Plan| -> Vec<(u32, u32)> {
        std::iter::once(first)
            .chain(plan.companions.iter().filter_map(|path| {
                candidates
                    .iter()
                    .find(|(candidate, _)| candidate == path)
                    .map(|(_, size)| *size)
            }))
            .collect()
    };
    let mut options: Vec<(Plan, Choice)> = Vec::new();
    if 1.0 - alone <= MAX_GRID_CROP {
        // Close to the monitor's shape: a Grid fills it, alone or with a few
        // images, with little cropping.
        if let Some(plan) = plan_grid(first, candidates.clone(), target, grid_gap) {
            let choice = if plan.coverage >= 1.0 {
                Choice::Grid
            } else {
                Choice::Justified
            };
            options.push((plan, choice));
        }
    } else if !candidates.is_empty() {
        // Far from the monitor's shape: weigh a gapless layout against one
        // that keeps every image whole.
        if let Some(plan) = plan_adaptive(first, candidates.clone(), target, grid_gap, recent) {
            let choice = match (plan.layout.is_some(), plan.coverage >= 1.0) {
                (true, _) => Choice::Adaptive,
                (false, true) => Choice::Grid,
                (false, false) => Choice::Justified,
            };
            options.push((plan, choice));
        }
        let portrait = |(width, height): (u32, u32)| height > width;
        let row_fits = target.0 > target.1
            && portrait(first)
            && candidates
                .iter()
                .take(4)
                .filter(|(_, size)| portrait(*size))
                .count()
                >= 2;
        let whole = if row_fits {
            plan_row(first, candidates.clone(), target, gap).map(|plan| (plan, Choice::Row))
        } else if alone < COMBINE_BELOW {
            plan(first, candidates.clone(), target, gap).map(|plan| (plan, Choice::Justified))
        } else {
            None
        };
        // The Adaptive Mosaic may already have fallen back to the same
        // Justified plan; keep it once.
        if let Some(whole) = whole
            && !options.iter().any(|(plan, _)| plan.tiles == whole.0.tiles)
        {
            options.push(whole);
        }
    }
    let best = options
        .into_iter()
        .map(|(plan, choice)| (penalty(&plan, &sizes_of(&plan), target), plan, choice))
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((score, plan, choice)) = best {
        tracing::debug!(score, layout = choice.name(), "auto combine chose a layout");
        return Some((plan, choice));
    }
    // Nothing combines: show the image whole over a blurred copy of itself.
    Some((
        Plan {
            companions: Vec::new(),
            tiles: vec![fitted(first, target)],
            coverage: alone,
            layout: None,
        },
        Choice::Blurred,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fitted_image_is_centered() {
        let tile = fitted((1000, 1500), (1920, 1080));
        assert_eq!((tile.width, tile.height), (720, 1080));
        assert_eq!((tile.x, tile.y), (600, 0));
    }

    #[test]
    fn empty_space_and_crop_both_cost() {
        let full = Plan {
            companions: Vec::new(),
            tiles: vec![Tile {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            }],
            coverage: 1.0,
            layout: None,
        };
        let half = Plan {
            tiles: vec![Tile {
                x: 480,
                y: 0,
                width: 960,
                height: 1080,
            }],
            ..full.clone()
        };
        // A 16:9 image filling the monitor costs nothing; a portrait image
        // in half of it leaves space unused.
        assert!(penalty(&full, &[(1920, 1080)], (1920, 1080)) < 1e-9);
        assert!(penalty(&half, &[(960, 1080)], (1920, 1080)) > 0.3);
        // A 16:10 image cropped to fill 16:9 costs a little.
        let cropped = penalty(&full, &[(1920, 1200)], (1920, 1080));
        assert!(cropped > 0.0 && cropped < 0.3);
    }
}
