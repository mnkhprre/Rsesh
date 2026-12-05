//! Coarse black-and-white raster of a vector outline over a fixed rectangular frame:
//! faithful Rust port of `jsesh.render.layout.insert.ShapeMask` and
//! `jsesh-js/packages/core/src/render/insert/shape-mask.ts`.
//!
//! Uses a deterministic 4-samples-per-row scanline filler matching Java's
//! `FlatteningPathIterator` so `%insert` collision detection is bit-for-bit consistent
//! with Java and TypeScript without needing any OS canvas.

use crate::render::path::{Matrix, PathSegment, IDENTITY};
use crate::render::view::Rect;

/// A filled outline: a path and the winding rule used to fill it.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    pub path: Vec<PathSegment>,
    pub even_odd: bool,
}

/// Constructs an outline for a rectangle, optionally transformed by `m`.
pub fn rect_outline(r: Rect, m: Matrix) -> Outline {
    let pt = |x: f64, y: f64| -> (f64, f64) {
        (
            m[0] * x + m[2] * y + m[4],
            m[1] * x + m[3] * y + m[5],
        )
    };
    let (x0, y0) = pt(r.min_x(), r.min_y());
    let (x1, y1) = pt(r.max_x(), r.min_y());
    let (x2, y2) = pt(r.max_x(), r.max_y());
    let (x3, y3) = pt(r.min_x(), r.max_y());
    Outline {
        path: vec![
            PathSegment::MoveTo(x0, y0),
            PathSegment::LineTo(x1, y1),
            PathSegment::LineTo(x2, y2),
            PathSegment::LineTo(x3, y3),
            PathSegment::Close,
        ],
        even_odd: false,
    }
}

/// Maximum number of columns (and rows) along the longest side of the frame.
pub const MAX_RESOLUTION: usize = 64;

/// Number of horizontal scanlines sampled per mask row.
const SAMPLES_PER_ROW: usize = 4;

/// `FlatteningPathIterator` recursion limit.
const FLATTENING_LIMIT: usize = 8;

/// Squared distance from point `(px, py)` to segment `(x1, y1)-(x2, y2)` (`Line2D.ptSegDistSq`).
fn pt_seg_dist_sq(x1: f64, y1: f64, mut x2: f64, mut y2: f64, mut px: f64, mut py: f64) -> f64 {
    x2 -= x1;
    y2 -= y1;
    px -= x1;
    py -= y1;
    let mut dotprod = px * x2 + py * y2;
    let projlen_sq = if dotprod <= 0.0 {
        0.0
    } else {
        px = x2 - px;
        py = y2 - py;
        dotprod = px * x2 + py * y2;
        if dotprod <= 0.0 {
            0.0
        } else {
            (dotprod * dotprod) / (x2 * x2 + y2 * y2)
        }
    };
    let len_sq = px * px + py * py - projlen_sq;
    if len_sq < 0.0 {
        0.0
    } else {
        len_sq
    }
}

/// Coarse raster mask for fast shape collision and overlap measurement.
#[derive(Debug, Clone)]
pub struct ShapeMask {
    pub cell_size: f64,
    pub columns: usize,
    pub row_count: usize,
    origin_x: f64,
    origin_y: f64,
    cells: Vec<u8>,
}

impl ShapeMask {
    /// Creates an empty mask covering `frame` with `resolution` cells along the longest side.
    pub fn new(frame: Rect, resolution: usize) -> Self {
        let res = resolution.clamp(1, MAX_RESOLUTION);
        let w = frame.width.max(1e-9);
        let h = frame.height.max(1e-9);
        let cell_size = w.max(h) / (res as f64);
        let columns = ((w / cell_size - 1e-9).ceil() as usize).clamp(1, res);
        let row_count = ((h / cell_size - 1e-9).ceil() as usize).clamp(1, res);
        Self {
            cell_size,
            columns,
            row_count,
            origin_x: frame.min_x(),
            origin_y: frame.min_y(),
            cells: vec![0; columns * row_count],
        }
    }

    /// Creates an empty mask sharing the exact grid geometry of `model`.
    pub fn from_grid(model: &ShapeMask) -> Self {
        Self {
            cell_size: model.cell_size,
            columns: model.columns,
            row_count: model.row_count,
            origin_x: model.origin_x,
            origin_y: model.origin_y,
            cells: vec![0; model.columns * model.row_count],
        }
    }

    pub fn clear(&mut self) {
        self.cells.fill(0);
    }

    pub fn is_empty(&self) -> bool {
        self.cells.iter().all(|&c| c == 0)
    }

    pub fn get(&self, column: usize, row: usize) -> bool {
        self.cells[row * self.columns + column] != 0
    }

    /// Sets every cell touched by `outline` after applying `transform`.
    pub fn fill(&mut self, outline: &Outline, transform: Matrix) {
        let edges = flatten_path(&outline.path, transform, self.cell_size * 0.25);
        let edge_count = edges.len() / 4;
        if edge_count == 0 {
            return;
        }
        let mut xs = vec![0.0_f64; edge_count];
        let mut dirs = vec![0_i8; edge_count];
        for row in 0..self.row_count {
            for sample in 0..SAMPLES_PER_ROW {
                let y = self.origin_y
                    + ((row as f64) + ((sample as f64) + 0.5) / (SAMPLES_PER_ROW as f64))
                        * self.cell_size;
                let n = crossings(&edges, y, &mut xs, &mut dirs);
                self.fill_spans(row, &xs, &dirs, n, outline.even_odd);
            }
        }
    }

    /// Convenience wrapper applying the identity transform.
    pub fn fill_identity(&mut self, outline: &Outline) {
        self.fill(outline, IDENTITY);
    }

    /// Grows the mask by `cells` cells in the 4 cardinal directions.
    pub fn dilate(&self, cells: usize) -> ShapeMask {
        let mut result = ShapeMask::from_grid(self);
        result.cells.copy_from_slice(&self.cells);
        let w = self.columns;
        let h = self.row_count;
        for _ in 0..cells {
            let src = result.cells.clone();
            for r in 0..h {
                for c in 0..w {
                    let i = r * w + c;
                    if src[i] != 0
                        || (c > 0 && src[i - 1] != 0)
                        || (c + 1 < w && src[i + 1] != 0)
                        || (r > 0 && src[i - w] != 0)
                        || (r + 1 < h && src[i + w] != 0)
                    {
                        result.cells[i] = 1;
                    }
                }
            }
        }
        result
    }

    /// Returns true if both masks share at least one filled cell.
    pub fn intersects(&self, other: &ShapeMask) -> bool {
        self.cells
            .iter()
            .zip(other.cells.iter())
            .any(|(&a, &b)| a != 0 && b != 0)
    }

    /// Number of cells set in both masks.
    pub fn overlap(&self, other: &ShapeMask) -> usize {
        self.cells
            .iter()
            .zip(other.cells.iter())
            .filter(|(&a, &b)| a != 0 && b != 0)
            .count()
    }

    fn fill_spans(&mut self, row: usize, xs: &[f64], dirs: &[i8], n: usize, even_odd: bool) {
        if n < 2 {
            return;
        }
        let mut winding: i32 = 0;
        for i in 0..(n - 1) {
            if even_odd {
                winding = if winding == 0 { 1 } else { 0 };
            } else {
                winding += dirs[i] as i32;
            }
            if winding != 0 {
                self.set_span(row, xs[i], xs[i + 1]);
            }
        }
    }

    fn set_span(&mut self, row: usize, x0: f64, x1: f64) {
        let u0 = (x0 - self.origin_x) / self.cell_size;
        let u1 = (x1 - self.origin_x) / self.cell_size;
        let mut c0 = u0.floor() as isize;
        let mut c1 = c0.max((u1.ceil() as isize) - 1);
        let cols = self.columns as isize;
        if c1 < 0 || c0 >= cols {
            return;
        }
        c0 = c0.max(0);
        c1 = c1.min(cols - 1);
        let row_start = row * self.columns;
        for c in (c0 as usize)..=(c1 as usize) {
            self.cells[row_start + c] = 1;
        }
    }
}

/// Flattens `path` transformed by `m` into closed `(x0, y0, x1, y1)` edge quadruples.
pub fn flatten_path(path: &[PathSegment], m: Matrix, flatness: f64) -> Vec<f64> {
    let square_flat = flatness * flatness;
    let mut edges: Vec<f64> = Vec::new();
    let mut start_x = 0.0_f64;
    let mut start_y = 0.0_f64;
    let mut cur_x = 0.0_f64;
    let mut cur_y = 0.0_f64;

    let tx = |x: f64, y: f64| -> (f64, f64) {
        (
            m[0] * x + m[2] * y + m[4],
            m[1] * x + m[3] * y + m[5],
        )
    };

    for seg in path {
        match *seg {
            PathSegment::MoveTo(x, y) => {
                if cur_x != start_x || cur_y != start_y {
                    edges.extend_from_slice(&[cur_x, cur_y, start_x, start_y]);
                }
                let (nx, ny) = tx(x, y);
                start_x = nx;
                start_y = ny;
                cur_x = nx;
                cur_y = ny;
            }
            PathSegment::LineTo(x, y) => {
                let (nx, ny) = tx(x, y);
                edges.extend_from_slice(&[cur_x, cur_y, nx, ny]);
                cur_x = nx;
                cur_y = ny;
            }
            PathSegment::QuadTo(x1, y1, x2, y2) => {
                let (cx, cy) = tx(x1, y1);
                let (ex, ey) = tx(x2, y2);
                flatten_quad(cur_x, cur_y, cx, cy, ex, ey, 0, square_flat, &mut edges);
                cur_x = ex;
                cur_y = ey;
            }
            PathSegment::CubicTo(x1, y1, x2, y2, x3, y3) => {
                let (c1x, c1y) = tx(x1, y1);
                let (c2x, c2y) = tx(x2, y2);
                let (ex, ey) = tx(x3, y3);
                flatten_cubic(
                    cur_x, cur_y, c1x, c1y, c2x, c2y, ex, ey, 0, square_flat, &mut edges,
                );
                cur_x = ex;
                cur_y = ey;
            }
            PathSegment::Close => {
                edges.extend_from_slice(&[cur_x, cur_y, start_x, start_y]);
                cur_x = start_x;
                cur_y = start_y;
            }
        }
    }
    if cur_x != start_x || cur_y != start_y {
        edges.extend_from_slice(&[cur_x, cur_y, start_x, start_y]);
    }
    edges
}

#[allow(clippy::too_many_arguments)]
fn flatten_quad(
    x1: f64,
    y1: f64,
    cx: f64,
    cy: f64,
    x2: f64,
    y2: f64,
    level: usize,
    square_flat: f64,
    edges: &mut Vec<f64>,
) {
    if level < FLATTENING_LIMIT && pt_seg_dist_sq(x1, y1, x2, y2, cx, cy) >= square_flat {
        let lx = (x1 + cx) * 0.5;
        let ly = (y1 + cy) * 0.5;
        let rx = (cx + x2) * 0.5;
        let ry = (cy + y2) * 0.5;
        let mx = (lx + rx) * 0.5;
        let my = (ly + ry) * 0.5;
        flatten_quad(x1, y1, lx, ly, mx, my, level + 1, square_flat, edges);
        flatten_quad(mx, my, rx, ry, x2, y2, level + 1, square_flat, edges);
    } else {
        edges.extend_from_slice(&[x1, y1, x2, y2]);
    }
}

#[allow(clippy::too_many_arguments)]
fn flatten_cubic(
    x1: f64,
    y1: f64,
    c1x: f64,
    c1y: f64,
    c2x: f64,
    c2y: f64,
    x2: f64,
    y2: f64,
    level: usize,
    square_flat: f64,
    edges: &mut Vec<f64>,
) {
    let flatness = pt_seg_dist_sq(x1, y1, x2, y2, c1x, c1y)
        .max(pt_seg_dist_sq(x1, y1, x2, y2, c2x, c2y));
    if level < FLATTENING_LIMIT && flatness >= square_flat {
        let abx = (x1 + c1x) * 0.5;
        let aby = (y1 + c1y) * 0.5;
        let bcx = (c1x + c2x) * 0.5;
        let bcy = (c1y + c2y) * 0.5;
        let cdx = (c2x + x2) * 0.5;
        let cdy = (c2y + y2) * 0.5;
        let abcx = (abx + bcx) * 0.5;
        let abcy = (aby + bcy) * 0.5;
        let bcdx = (bcx + cdx) * 0.5;
        let bcdy = (bcy + cdy) * 0.5;
        let mx = (abcx + bcdx) * 0.5;
        let my = (abcy + bcdy) * 0.5;
        flatten_cubic(x1, y1, abx, aby, abcx, abcy, mx, my, level + 1, square_flat, edges);
        flatten_cubic(mx, my, bcdx, bcdy, cdx, cdy, x2, y2, level + 1, square_flat, edges);
    } else {
        edges.extend_from_slice(&[x1, y1, x2, y2]);
    }
}

/// Computes sorted x-crossings of `edges` with horizontal line `y`.
fn crossings(edges: &[f64], y: f64, xs: &mut [f64], dirs: &mut [i8]) -> usize {
    let mut n = 0usize;
    let mut e = 0usize;
    while e + 3 < edges.len() {
        let x0 = edges[e];
        let y0 = edges[e + 1];
        let x1 = edges[e + 2];
        let y1 = edges[e + 3];
        e += 4;
        if y0 == y1 {
            continue;
        }
        let dir: i8 = if y1 > y0 { 1 } else { -1 };
        let low = y0.min(y1);
        let high = y0.max(y1);
        if y < low || y >= high {
            continue;
        }
        let x = x0 + ((y - y0) * (x1 - x0)) / (y1 - y0);
        let mut i = n;
        n += 1;
        while i > 0 && xs[i - 1] > x {
            xs[i] = xs[i - 1];
            dirs[i] = dirs[i - 1];
            i -= 1;
        }
        xs[i] = x;
        dirs[i] = dir;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rasterizes_rect_and_detects_overlap() {
        let frame = Rect::new(0.0, 0.0, 20.0, 20.0);
        let mut left = ShapeMask::new(frame, 20);
        left.fill_identity(&rect_outline(Rect::new(0.0, 0.0, 8.0, 20.0), IDENTITY));

        let mut right = ShapeMask::from_grid(&left);
        right.fill_identity(&rect_outline(Rect::new(12.0, 0.0, 8.0, 20.0), IDENTITY));

        assert!(!left.is_empty());
        assert!(!left.intersects(&right));
        assert_eq!(left.overlap(&right), 0);

        let dilated = left.dilate(4);
        assert!(dilated.intersects(&right));
    }
}
