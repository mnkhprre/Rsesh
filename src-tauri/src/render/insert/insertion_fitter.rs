//! Optical `%insert` fitter using rasterized glyph outlines:
//! faithful Rust port of `jsesh.render.layout.insert.InsertionFitter` and
//! `jsesh-js/packages/core/src/render/insert/insertion-fitter.ts`.

use crate::render::insert::shape_mask::{Outline, ShapeMask, MAX_RESOLUTION};
use crate::render::path::{concatenate, scaling, translation, Matrix};
use crate::render::view::{Point, Rect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorizontalSide {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerticalSide {
    Top,
    Center,
    Bottom,
}

pub struct FitRequest<'a> {
    pub target: &'a [Outline],
    pub frame: Rect,
    pub inserted: &'a [Outline],
    pub inserted_box: Rect,
    pub horizontal: HorizontalSide,
    pub vertical: VerticalSide,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub scale: f64,
    pub translate_x: f64,
    pub translate_y: f64,
    pub fits: bool,
}

impl Placement {
    pub fn transform(&self) -> Matrix {
        concatenate(
            translation(self.translate_x, self.translate_y),
            scaling(self.scale, self.scale),
        )
    }

    pub fn placed_box(&self, b: Rect) -> Rect {
        Rect::new(
            self.translate_x + self.scale * b.x,
            self.translate_y + self.scale * b.y,
            self.scale * b.width,
            self.scale * b.height,
        )
    }
}

/// Number of scales tried: `1, 2^(-1/4), ..., 2^(-8/4) = 1/4`.
pub const SCALE_STEPS: usize = 9;
/// Number of points on the center line for side insertions.
pub const SIDE_POINTS: usize = 10;
/// Number of grid points per side for oblique corner insertions.
pub const GRID_POINTS: usize = 5;
/// Corner square fraction of frame size for oblique insertions.
pub const CORNER_SQUARE: f64 = 0.25;

const EPSILON: f64 = 1e-9;

pub fn scale_at(k: usize) -> f64 {
    2.0_f64.powf(-(k as f64) / 4.0)
}

/// Enlarges `target_box` on the insertion side by `(dw%, dh%)` of `inserted_box`.
pub fn enlarged_frame(
    target_box: Rect,
    inserted_box: Rect,
    horizontal: HorizontalSide,
    vertical: VerticalSide,
    dw: i32,
    dh: i32,
) -> Rect {
    let center = horizontal == HorizontalSide::Center && vertical == VerticalSide::Center;
    let w = inserted_box.width * (dw as f64) / 100.0;
    let h = inserted_box.height * (dh as f64) / 100.0;
    let mut min_x = target_box.min_x();
    let mut max_x = target_box.max_x();
    let mut min_y = target_box.min_y();
    let mut max_y = target_box.max_y();
    if center {
        min_x -= w * 0.5;
        max_x += w * 0.5;
        min_y -= h * 0.5;
        max_y += h * 0.5;
    } else {
        match horizontal {
            HorizontalSide::Left => min_x -= w,
            HorizontalSide::Right => max_x += w,
            HorizontalSide::Center => {}
        }
        match vertical {
            VerticalSide::Top => min_y -= h,
            VerticalSide::Bottom => max_y += h,
            VerticalSide::Center => {}
        }
    }
    Rect::new(min_x, min_y, max_x - min_x, max_y - min_y)
}

/// Finds the largest collision-free placement (or minimum-overlap fallback) of the inserted element.
pub fn fit_insertion(
    request: &FitRequest<'_>,
    resolution: usize,
    margin_cells: usize,
) -> Placement {
    let frame = request.frame;
    let b = request.inserted_box;
    let anchor = anchor_of(b, request.horizontal, request.vertical);
    let candidates = candidate_positions(frame, request.horizontal, request.vertical);
    let from_side = (request.horizontal == HorizontalSide::Center)
        != (request.vertical == VerticalSide::Center);

    if frame.width <= 0.0 || frame.height <= 0.0 || b.width <= 0.0 || b.height <= 0.0 {
        return placement_at(1.0, candidates[0], anchor, false);
    }

    let mut target = ShapeMask::new(frame, resolution.min(MAX_RESOLUTION));
    for s in request.target {
        target.fill_identity(s);
    }
    let forbidden = target.dilate(margin_cells);
    let mut trial = ShapeMask::from_grid(&forbidden);

    let mut best_scale = scale_at(SCALE_STEPS - 1);
    let mut best_position = candidates[0];
    let mut best_overlap = usize::MAX;

    for k in 0..SCALE_STEPS {
        let scale = scale_at(k);
        let last_scale = k + 1 == SCALE_STEPS;
        for &position in &candidates {
            let p = placement_at(scale, position, anchor, true);
            let inside = is_inside(frame, b, p);
            if inside || last_scale {
                trial.clear();
                let t = p.transform();
                for s in request.inserted {
                    trial.fill(s, t);
                }
                let overlap = forbidden.overlap(&trial);
                if overlap == 0 && inside {
                    return p;
                }
                if last_scale && overlap < best_overlap {
                    best_overlap = overlap;
                    best_scale = scale;
                    best_position = position;
                }
                if from_side && overlap > 0 {
                    break;
                }
            }
        }
    }
    placement_at(best_scale, best_position, anchor, false)
}

fn placement_at(scale: f64, position: Point, anchor: Point, fits: bool) -> Placement {
    Placement {
        scale,
        translate_x: position.x - scale * anchor.x,
        translate_y: position.y - scale * anchor.y,
        fits,
    }
}

fn is_inside(frame: Rect, b: Rect, p: Placement) -> bool {
    let moved = p.placed_box(b);
    let eps = EPSILON * frame.width.max(frame.height);
    moved.min_x() >= frame.min_x() - eps
        && moved.max_x() <= frame.max_x() + eps
        && moved.min_y() >= frame.min_y() - eps
        && moved.max_y() <= frame.max_y() + eps
}

fn anchor_of(b: Rect, h: HorizontalSide, v: VerticalSide) -> Point {
    let x = match h {
        HorizontalSide::Left => b.min_x(),
        HorizontalSide::Right => b.max_x(),
        HorizontalSide::Center => b.center_x(),
    };
    let y = match v {
        VerticalSide::Top => b.min_y(),
        VerticalSide::Bottom => b.max_y(),
        VerticalSide::Center => b.center_y(),
    };
    Point::new(x, y)
}

/// Candidate positions ordered nearest-to-insertion-corner/edge first.
pub fn candidate_positions(frame: Rect, h: HorizontalSide, v: VerticalSide) -> Vec<Point> {
    let mut result = Vec::new();
    let w = frame.width;
    let ht = frame.height;
    let sx = if h == HorizontalSide::Left { 1.0 } else { -1.0 };
    let sy = if v == VerticalSide::Top { 1.0 } else { -1.0 };
    let corner_x = if h == HorizontalSide::Left {
        frame.min_x()
    } else {
        frame.max_x()
    };
    let corner_y = if v == VerticalSide::Top {
        frame.min_y()
    } else {
        frame.max_y()
    };

    if h == HorizontalSide::Center && v == VerticalSide::Center {
        result.push(Point::new(frame.center_x(), frame.center_y()));
    } else if h != HorizontalSide::Center && v != VerticalSide::Center {
        let mut grid: Vec<(usize, usize)> = Vec::with_capacity(GRID_POINTS * GRID_POINTS);
        for j in 0..GRID_POINTS {
            for i in 0..GRID_POINTS {
                grid.push((i, j));
            }
        }
        grid.sort_by_key(|&(i, j)| (i * i + j * j, i));
        let step_x = (CORNER_SQUARE * w) / ((GRID_POINTS - 1) as f64);
        let step_y = (CORNER_SQUARE * ht) / ((GRID_POINTS - 1) as f64);
        for (i, j) in grid {
            result.push(Point::new(
                corner_x + sx * (i as f64) * step_x,
                corner_y + sy * (j as f64) * step_y,
            ));
        }
    } else if v == VerticalSide::Center {
        for k in 0..SIDE_POINTS {
            let t = (0.5 * (k as f64)) / ((SIDE_POINTS - 1) as f64);
            result.push(Point::new(corner_x + sx * t * w, frame.center_y()));
        }
    } else {
        for k in 0..SIDE_POINTS {
            let t = (0.5 * (k as f64)) / ((SIDE_POINTS - 1) as f64);
            result.push(Point::new(frame.center_x(), corner_y + sy * t * ht));
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::insert::shape_mask::rect_outline;
    use crate::render::path::IDENTITY;

    #[test]
    fn fits_small_sign_into_empty_corner_of_l_shape() {
        // An L-shaped target leaving the top-right quadrant completely free.
        let target = vec![
            rect_outline(Rect::new(0.0, 0.0, 5.0, 20.0), IDENTITY),
            rect_outline(Rect::new(0.0, 15.0, 20.0, 5.0), IDENTITY),
        ];
        let inserted_box = Rect::new(0.0, 0.0, 6.0, 6.0);
        let inserted = vec![rect_outline(inserted_box, IDENTITY)];
        let placement = fit_insertion(
            &FitRequest {
                target: &target,
                frame: Rect::new(0.0, 0.0, 20.0, 20.0),
                inserted: &inserted,
                inserted_box,
                horizontal: HorizontalSide::Right,
                vertical: VerticalSide::Top,
            },
            MAX_RESOLUTION,
            1,
        );
        assert!(placement.fits);
        assert!((placement.scale - 1.0).abs() < 1e-9);
        assert!(placement.translate_x >= 13.0);
        assert!(placement.translate_y <= 1.0);
    }
}
