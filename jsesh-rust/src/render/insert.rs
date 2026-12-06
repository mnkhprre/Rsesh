//! Optical insertion (`ShapeMask`, `ViewOutlineExtractor`, `InsertionFitter`)
//! and optical kerning (`Kerner`, `KerningPacker`).
//!
//! Port of `jsesh-js/packages/core/src/render/insert/` and `kerning-packer.ts`.

use crate::model::TextDirection;
use crate::shared_vocabulary::KerningAxis;
use crate::render::glyph_drawer::HieroglyphDrawer;
use crate::render::path::{
    apply_matrix, concatenate, path_bounds, rotation, scaling, transform_path, translation, Matrix,
    PathSegment, IDENTITY,
};
use crate::render::style::symbol_codes;
use crate::render::view::{MDCView, Point, Rect, ViewModel};

#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    pub path: Vec<PathSegment>,
    pub even_odd: bool,
}

pub fn rect_outline(r: Rect, transform: Matrix) -> Outline {
    let pt = |x: f64, y: f64| apply_matrix(transform, x, y);
    let p0 = pt(r.min_x(), r.min_y());
    let p1 = pt(r.max_x(), r.min_y());
    let p2 = pt(r.max_x(), r.max_y());
    let p3 = pt(r.min_x(), r.max_y());
    Outline {
        path: vec![
            PathSegment::M(p0.0, p0.1),
            PathSegment::L(p1.0, p1.1),
            PathSegment::L(p2.0, p2.1),
            PathSegment::L(p3.0, p3.1),
            PathSegment::Z,
        ],
        even_odd: false,
    }
}

pub const MAX_RESOLUTION: usize = 64;
const SAMPLES_PER_ROW: usize = 4;
const FLATTENING_LIMIT: usize = 8;

fn pt_seg_dist_sq(
    x1: f64,
    y1: f64,
    mut x2: f64,
    mut y2: f64,
    mut px: f64,
    mut py: f64,
) -> f64 {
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

/// Flattened edges `[x0, y0, x1, y1]` quadruples, matching `FlatteningPathIterator`.
pub fn flatten_path(path: &[PathSegment], m: Matrix, flatness: f64) -> Vec<f64> {
    let square_flat = flatness * flatness;
    let mut edges = Vec::new();
    let mut start_x = 0.0;
    let mut start_y = 0.0;
    let mut cur_x = 0.0;
    let mut cur_y = 0.0;

    let line_to = |edges: &mut Vec<f64>, cx: &mut f64, cy: &mut f64, x: f64, y: f64| {
        edges.push(*cx);
        edges.push(*cy);
        edges.push(x);
        edges.push(y);
        *cx = x;
        *cy = y;
    };

    for s in path {
        match *s {
            PathSegment::M(x, y) => {
                if cur_x != start_x || cur_y != start_y {
                    edges.push(cur_x);
                    edges.push(cur_y);
                    edges.push(start_x);
                    edges.push(start_y);
                }
                let (nx, ny) = apply_matrix(m, x, y);
                start_x = nx;
                start_y = ny;
                cur_x = start_x;
                cur_y = start_y;
            }
            PathSegment::L(x, y) => {
                let (nx, ny) = apply_matrix(m, x, y);
                line_to(&mut edges, &mut cur_x, &mut cur_y, nx, ny);
            }
            PathSegment::Q(cx, cy, ex, ey) => {
                let (ncx, ncy) = apply_matrix(m, cx, cy);
                let (nex, ney) = apply_matrix(m, ex, ey);
                flatten_quad(
                    cur_x,
                    cur_y,
                    ncx,
                    ncy,
                    nex,
                    ney,
                    0,
                    square_flat,
                    &mut edges,
                    &mut cur_x,
                    &mut cur_y,
                );
            }
            PathSegment::C(c1x, c1y, c2x, c2y, ex, ey) => {
                let (nc1x, nc1y) = apply_matrix(m, c1x, c1y);
                let (nc2x, nc2y) = apply_matrix(m, c2x, c2y);
                let (nex, ney) = apply_matrix(m, ex, ey);
                flatten_cubic(
                    cur_x,
                    cur_y,
                    nc1x,
                    nc1y,
                    nc2x,
                    nc2y,
                    nex,
                    ney,
                    0,
                    square_flat,
                    &mut edges,
                    &mut cur_x,
                    &mut cur_y,
                );
            }
            PathSegment::Z => {
                line_to(&mut edges, &mut cur_x, &mut cur_y, start_x, start_y);
            }
        }
    }
    if cur_x != start_x || cur_y != start_y {
        edges.push(cur_x);
        edges.push(cur_y);
        edges.push(start_x);
        edges.push(start_y);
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
    cur_x: &mut f64,
    cur_y: &mut f64,
) {
    if level < FLATTENING_LIMIT && pt_seg_dist_sq(x1, y1, x2, y2, cx, cy) >= square_flat {
        let lx = (x1 + cx) / 2.0;
        let ly = (y1 + cy) / 2.0;
        let rx = (cx + x2) / 2.0;
        let ry = (cy + y2) / 2.0;
        let mx = (lx + rx) / 2.0;
        let my = (ly + ry) / 2.0;
        flatten_quad(x1, y1, lx, ly, mx, my, level + 1, square_flat, edges, cur_x, cur_y);
        flatten_quad(mx, my, rx, ry, x2, y2, level + 1, square_flat, edges, cur_x, cur_y);
    } else {
        edges.push(*cur_x);
        edges.push(*cur_y);
        edges.push(x2);
        edges.push(y2);
        *cur_x = x2;
        *cur_y = y2;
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
    cur_x: &mut f64,
    cur_y: &mut f64,
) {
    let flatness = pt_seg_dist_sq(x1, y1, x2, y2, c1x, c1y)
        .max(pt_seg_dist_sq(x1, y1, x2, y2, c2x, c2y));
    if level < FLATTENING_LIMIT && flatness >= square_flat {
        let abx = (x1 + c1x) / 2.0;
        let aby = (y1 + c1y) / 2.0;
        let bcx = (c1x + c2x) / 2.0;
        let bcy = (c1y + c2y) / 2.0;
        let cdx = (c2x + x2) / 2.0;
        let cdy = (c2y + y2) / 2.0;
        let abcx = (abx + bcx) / 2.0;
        let abcy = (aby + bcy) / 2.0;
        let bcdx = (bcx + cdx) / 2.0;
        let bcdy = (bcy + cdy) / 2.0;
        let mx = (abcx + bcdx) / 2.0;
        let my = (abcy + bcdy) / 2.0;
        flatten_cubic(
            x1, y1, abx, aby, abcx, abcy, mx, my, level + 1, square_flat, edges, cur_x, cur_y,
        );
        flatten_cubic(
            mx, my, bcdx, bcdy, cdx, cdy, x2, y2, level + 1, square_flat, edges, cur_x, cur_y,
        );
    } else {
        edges.push(*cur_x);
        edges.push(*cur_y);
        edges.push(x2);
        edges.push(y2);
        *cur_x = x2;
        *cur_y = y2;
    }
}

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
    pub fn new(frame: Rect, resolution: usize) -> Self {
        assert!(
            (1..=MAX_RESOLUTION).contains(&resolution),
            "resolution out of range"
        );
        assert!(frame.width > 0.0 && frame.height > 0.0, "empty frame");
        let cell_size = frame.width.max(frame.height) / resolution as f64;
        let columns = (frame.width / cell_size - 1e-9)
            .ceil()
            .clamp(1.0, resolution as f64) as usize;
        let row_count = (frame.height / cell_size - 1e-9)
            .ceil()
            .clamp(1.0, resolution as f64) as usize;
        Self {
            cell_size,
            columns,
            row_count,
            origin_x: frame.min_x(),
            origin_y: frame.min_y(),
            cells: vec![0; columns * row_count],
        }
    }

    pub fn from_template(model: &ShapeMask) -> Self {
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

    pub fn fill(&mut self, outline: &Outline, transform: Matrix) {
        let edges = flatten_path(&outline.path, transform, self.cell_size / 4.0);
        let edge_count = edges.len() / 4;
        if edge_count == 0 {
            return;
        }
        let mut xs = vec![0.0; edge_count];
        let mut dirs = vec![0i8; edge_count];
        for row in 0..self.row_count {
            for sample in 0..SAMPLES_PER_ROW {
                let y = self.origin_y
                    + (row as f64 + (sample as f64 + 0.5) / SAMPLES_PER_ROW as f64)
                        * self.cell_size;
                let n = crossings(&edges, y, &mut xs, &mut dirs);
                self.fill_spans(row, &xs, &dirs, n, outline.even_odd);
            }
        }
    }

    pub fn dilate(&self, cells: usize) -> ShapeMask {
        let mut result = Self::from_template(self);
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

    pub fn intersects(&self, other: &ShapeMask) -> bool {
        self.cells
            .iter()
            .zip(other.cells.iter())
            .any(|(&a, &b)| a != 0 && b != 0)
    }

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
        for i in 0..n - 1 {
            winding = if even_odd {
                if winding == 0 {
                    1
                } else {
                    0
                }
            } else {
                winding + dirs[i] as i32
            };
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
        if c1 < 0 || c0 >= self.columns as isize {
            return;
        }
        c0 = c0.max(0);
        c1 = c1.min(self.columns as isize - 1);
        let base = row * self.columns;
        for c in (c0 as usize)..=(c1 as usize) {
            self.cells[base + c] = 1;
        }
    }
}

fn crossings(edges: &[f64], y: f64, xs: &mut [f64], dirs: &mut [i8]) -> usize {
    let mut n = 0;
    for chunk in edges.chunks_exact(4) {
        let x0 = chunk[0];
        let y0 = chunk[1];
        let x1 = chunk[2];
        let y1 = chunk[3];
        if y0 == y1 {
            continue;
        }
        let dir = if y1 > y0 { 1 } else { -1 };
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

// ---- ViewOutlineExtractor ----

pub fn glyph_to_view(
    reversed: bool,
    view_width: f64,
    base_sign_scale: f64,
    x_scale: f64,
    y_scale: f64,
) -> Matrix {
    let mirror = [-1.0, 0.0, 0.0, 1.0, view_width, 0.0];
    concatenate(
        concatenate(
            if reversed { mirror } else { IDENTITY },
            scaling(base_sign_scale, base_sign_scale),
        ),
        scaling(x_scale, y_scale),
    )
}

pub struct ViewOutlineExtractor<'a> {
    drawer: &'a HieroglyphDrawer<'a>,
    base_sign_scale: f64,
    text_direction: TextDirection,
}

impl<'a> ViewOutlineExtractor<'a> {
    pub fn new(
        drawer: &'a HieroglyphDrawer<'a>,
        base_sign_scale: f64,
        text_direction: TextDirection,
    ) -> Self {
        Self {
            drawer,
            base_sign_scale,
            text_direction,
        }
    }

    pub fn outlines(&self, view: &MDCView) -> Vec<Outline> {
        let mut result = Vec::new();
        self.collect(view, IDENTITY, &mut result);
        result
    }

    fn collect(&self, view: &MDCView, to_root: Matrix, result: &mut Vec<Outline>) {
        if view.subviews.is_empty() {
            self.collect_leaf(view, to_root, result);
            return;
        }
        let inner = concatenate(to_root, scaling(view.x_scale, view.y_scale));
        for i in 0..view.subviews.len() {
            let bounds = view.get_subview_bounds(i);
            self.collect(
                &view.subviews[i],
                concatenate(inner, translation(bounds.min_x(), bounds.min_y())),
                result,
            );
        }
    }

    fn collect_leaf(&self, view: &MDCView, to_root: Matrix, result: &mut Vec<Outline>) {
        match &view.model {
            ViewModel::Kerning(_) => {}
            ViewModel::Hieroglyph(h) => {
                if h.symbol_code == symbol_codes::HALFSPACE
                    || h.symbol_code == symbol_codes::FULLSPACE
                {
                    return;
                }
                if h.symbol_code == symbol_codes::MDCCODE
                    && self.drawer.is_known(h.code())
                    && self.collect_sign(h.code(), h.is_reversed, h.angle, view, to_root, result)
                {
                    return;
                }
                result.push(rect_outline(
                    Rect::new(0.0, 0.0, view.width, view.height),
                    to_root,
                ));
            }
            _ => {
                result.push(rect_outline(
                    Rect::new(0.0, 0.0, view.width, view.height),
                    to_root,
                ));
            }
        }
    }

    fn collect_sign(
        &self,
        code: &str,
        sign_reversed: bool,
        angle: i32,
        view: &MDCView,
        to_root: Matrix,
        result: &mut Vec<Outline>,
    ) -> bool {
        let Some(shape) = self.drawer.cached_shape(code) else {
            return false;
        };
        let reversed = sign_reversed != (self.text_direction == TextDirection::RightToLeft);
        let mut path = shape.parsed;
        if angle != 0 {
            path = transform_path(&path, rotation(angle as f64));
            let b = path_bounds(&path);
            path = transform_path(&path, translation(-b.min_x(), -b.min_y()));
        }
        let transform = concatenate(
            to_root,
            glyph_to_view(
                reversed,
                view.width,
                self.base_sign_scale,
                view.x_scale,
                view.y_scale,
            ),
        );
        result.push(Outline {
            path: transform_path(&path, transform),
            even_odd: shape.even_odd,
        });
        true
    }
}

// ---- InsertionFitter ----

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

pub fn placement_transform(p: &Placement) -> Matrix {
    concatenate(
        translation(p.translate_x, p.translate_y),
        scaling(p.scale, p.scale),
    )
}

pub fn placed_box(p: &Placement, r: Rect) -> Rect {
    Rect::new(
        p.translate_x + p.scale * r.x,
        p.translate_y + p.scale * r.y,
        p.scale * r.width,
        p.scale * r.height,
    )
}

pub const SCALE_STEPS: usize = 9;
pub const SIDE_POINTS: usize = 10;
pub const GRID_POINTS: usize = 5;
pub const CORNER_SQUARE: f64 = 0.25;
const EPSILON: f64 = 1e-9;

pub fn scale_at(k: usize) -> f64 {
    2.0f64.powf(-(k as f64) / 4.0)
}

pub fn enlarged_frame(
    target_box: Rect,
    inserted_box: Rect,
    horizontal: HorizontalSide,
    vertical: VerticalSide,
    dw: f64,
    dh: f64,
) -> Rect {
    let center = horizontal == HorizontalSide::Center && vertical == VerticalSide::Center;
    let w = inserted_box.width * dw / 100.0;
    let h = inserted_box.height * dh / 100.0;
    let mut min_x = target_box.min_x();
    let mut max_x = target_box.max_x();
    let mut min_y = target_box.min_y();
    let mut max_y = target_box.max_y();
    if center {
        min_x -= w / 2.0;
        max_x += w / 2.0;
        min_y -= h / 2.0;
        max_y += h / 2.0;
    } else {
        if horizontal == HorizontalSide::Left {
            min_x -= w;
        } else if horizontal == HorizontalSide::Right {
            max_x += w;
        }
        if vertical == VerticalSide::Top {
            min_y -= h;
        } else if vertical == VerticalSide::Bottom {
            max_y += h;
        }
    }
    Rect::new(min_x, min_y, max_x - min_x, max_y - min_y)
}

pub fn fit_insertion(request: &FitRequest<'_>, resolution: usize, margin_cells: usize) -> Placement {
    let frame = request.frame;
    let box_r = request.inserted_box;
    let anchor = anchor_of(box_r, request.horizontal, request.vertical);
    let candidates = candidate_positions(frame, request.horizontal, request.vertical);
    let from_side = (request.horizontal == HorizontalSide::Center)
        != (request.vertical == VerticalSide::Center);

    if frame.width <= 0.0 || frame.height <= 0.0 || box_r.width <= 0.0 || box_r.height <= 0.0 {
        return placement_at(1.0, candidates[0], anchor, false);
    }

    let mut target = ShapeMask::new(frame, resolution);
    for s in request.target {
        target.fill(s, IDENTITY);
    }
    let forbidden = target.dilate(margin_cells);
    let mut trial = ShapeMask::from_template(&forbidden);

    let mut best_scale = scale_at(SCALE_STEPS - 1);
    let mut best_position = candidates[0];
    let mut best_overlap = usize::MAX;

    for k in 0..SCALE_STEPS {
        let scale = scale_at(k);
        let last_scale = k == SCALE_STEPS - 1;
        for &position in &candidates {
            let p = placement_at(scale, position, anchor, true);
            let inside = is_inside(frame, box_r, &p);
            if inside || last_scale {
                trial.clear();
                let t = placement_transform(&p);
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

fn is_inside(frame: Rect, box_r: Rect, p: &Placement) -> bool {
    let moved = placed_box(p, box_r);
    let eps = EPSILON * frame.width.max(frame.height);
    moved.min_x() >= frame.min_x() - eps
        && moved.max_x() <= frame.max_x() + eps
        && moved.min_y() >= frame.min_y() - eps
        && moved.max_y() <= frame.max_y() + eps
}

fn anchor_of(box_r: Rect, h: HorizontalSide, v: VerticalSide) -> Point {
    Point::new(
        match h {
            HorizontalSide::Left => box_r.min_x(),
            HorizontalSide::Right => box_r.max_x(),
            HorizontalSide::Center => box_r.center_x(),
        },
        match v {
            VerticalSide::Top => box_r.min_y(),
            VerticalSide::Bottom => box_r.max_y(),
            VerticalSide::Center => box_r.center_y(),
        },
    )
}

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
        grid.sort_by(|a, b| {
            let da = a.0 * a.0 + a.1 * a.1;
            let db = b.0 * b.0 + b.1 * b.1;
            da.cmp(&db).then_with(|| a.0.cmp(&b.0))
        });
        let step_x = (CORNER_SQUARE * w) / (GRID_POINTS - 1) as f64;
        let step_y = (CORNER_SQUARE * ht) / (GRID_POINTS - 1) as f64;
        for (i, j) in grid {
            result.push(Point::new(
                corner_x + sx * i as f64 * step_x,
                corner_y + sy * j as f64 * step_y,
            ));
        }
    } else if v == VerticalSide::Center {
        for k in 0..SIDE_POINTS {
            let t = 0.5 * k as f64 / (SIDE_POINTS - 1) as f64;
            result.push(Point::new(corner_x + sx * t * w, frame.center_y()));
        }
    } else {
        for k in 0..SIDE_POINTS {
            let t = 0.5 * k as f64 / (SIDE_POINTS - 1) as f64;
            result.push(Point::new(frame.center_x(), corner_y + sy * t * ht));
        }
    }
    result
}

// ---- Kerner & KerningPacker ----

pub const BANDS: usize = 64;

pub struct Kerner<'a> {
    outline_extractor: ViewOutlineExtractor<'a>,
    right_to_left: bool,
}

impl<'a> Kerner<'a> {
    pub fn new(
        drawer: &'a HieroglyphDrawer<'a>,
        base_sign_scale: f64,
        text_direction: TextDirection,
    ) -> Self {
        Self {
            outline_extractor: ViewOutlineExtractor::new(drawer, base_sign_scale, text_direction),
            right_to_left: text_direction == TextDirection::RightToLeft,
        }
    }

    pub fn shift(&self, before: &[MDCView], after: &MDCView, axis: KerningAxis, skip: f64) -> f64 {
        let horizontal = axis == KerningAxis::Horizontal;
        let mut before_start = f64::INFINITY;
        let mut cross_min = view_cross(after, horizontal);
        let mut cross_max = cross_min + view_cross_length(after, horizontal);
        for v in before {
            before_start = before_start.min(view_main(v, horizontal));
            cross_min = cross_min.min(view_cross(v, horizontal));
            cross_max = cross_max.max(view_cross(v, horizontal) + view_cross_length(v, horizontal));
        }
        let max_shift = view_main(after, horizontal) - before_start;
        if before.is_empty() || max_shift <= 0.0 || cross_max <= cross_min {
            return 0.0;
        }

        let mut first = Profile::new(cross_min, cross_max, horizontal);
        for v in before {
            self.add_view(&mut first, v);
        }
        let mut second = Profile::new(cross_min, cross_max, horizontal);
        self.add_view(&mut second, after);

        let first_max = first.dilated_max(skip);
        let mut gap = f64::INFINITY;
        for b in 0..BANDS {
            if second.min[b] != f64::INFINITY && first_max[b] != f64::NEG_INFINITY {
                gap = gap.min(second.min[b] - first_max[b]);
            }
        }
        let shift = if gap == f64::INFINITY {
            max_shift
        } else {
            gap - skip
        };
        shift.min(max_shift).max(0.0)
    }

    fn add_view(&self, profile: &mut Profile, view: &MDCView) {
        let mut transform = translation(view.position.x, view.position.y);
        if self.right_to_left {
            transform = concatenate(transform, [-1.0, 0.0, 0.0, 1.0, view.width, 0.0]);
        }
        for outline in self.outline_extractor.outlines(view) {
            let edges = flatten_path(&outline.path, transform, profile.band_size / 4.0);
            for chunk in edges.chunks_exact(4) {
                profile.add_edge(chunk[0], chunk[1], chunk[2], chunk[3]);
            }
        }
    }
}

fn view_main(v: &MDCView, horizontal: bool) -> f64 {
    if horizontal {
        v.position.x
    } else {
        v.position.y
    }
}

fn view_cross(v: &MDCView, horizontal: bool) -> f64 {
    if horizontal {
        v.position.y
    } else {
        v.position.x
    }
}

fn view_cross_length(v: &MDCView, horizontal: bool) -> f64 {
    if horizontal {
        v.height
    } else {
        v.width
    }
}

struct Profile {
    band_size: f64,
    origin: f64,
    horizontal: bool,
    min: [f64; BANDS],
    max: [f64; BANDS],
}

impl Profile {
    fn new(origin: f64, cross_max: f64, horizontal: bool) -> Self {
        Self {
            band_size: (cross_max - origin) / BANDS as f64,
            origin,
            horizontal,
            min: [f64::INFINITY; BANDS],
            max: [f64::NEG_INFINITY; BANDS],
        }
    }

    fn add_edge(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        let (u0, v0, u1, v1) = if self.horizontal {
            (x0, y0, x1, y1)
        } else {
            (y0, x0, y1, x1)
        };
        let low = v0.min(v1);
        let high = v0.max(v1);
        let first = ((low - self.origin) / self.band_size).floor().max(0.0) as isize;
        let last = ((high - self.origin) / self.band_size)
            .floor()
            .min((BANDS - 1) as f64) as isize;
        if last < first {
            return;
        }
        for b in (first as usize)..=(last as usize) {
            let band_low = low.max(self.origin + b as f64 * self.band_size);
            let band_high = high.min(self.origin + (b + 1) as f64 * self.band_size);
            if band_low > band_high {
                continue;
            }
            let (a, c) = if v0 == v1 {
                (u0, u1)
            } else {
                (
                    u0 + ((band_low - v0) * (u1 - u0)) / (v1 - v0),
                    u0 + ((band_high - v0) * (u1 - u0)) / (v1 - v0),
                )
            };
            self.min[b] = self.min[b].min(a).min(c);
            self.max[b] = self.max[b].max(a).max(c);
        }
    }

    fn dilated_max(&self, distance: f64) -> [f64; BANDS] {
        let k = ((distance / self.band_size - 1e-9).ceil() as isize + 1).max(0) as usize;
        let mut result = [f64::NEG_INFINITY; BANDS];
        for (b, slot) in result.iter_mut().enumerate() {
            let mut m = f64::NEG_INFINITY;
            let lo = b.saturating_sub(k);
            let hi = (b + k).min(BANDS - 1);
            for j in lo..=hi {
                let dy = (j.abs_diff(b).saturating_sub(1) as f64) * self.band_size;
                if self.max[j] != f64::NEG_INFINITY && dy < distance {
                    m = m.max(self.max[j] + (distance * distance - dy * dy).sqrt() - distance);
                }
            }
            *slot = m;
        }
        result
    }
}

pub fn kerning_of(view: &MDCView) -> Option<KerningAxis> {
    view.model.kerning_axis()
}

pub fn has_kerning(view: &MDCView) -> bool {
    view.subviews.iter().any(|sub| kerning_of(sub).is_some())
}

pub struct KerningPacker<'a> {
    kerner: Kerner<'a>,
    axis: KerningAxis,
    skip: f64,
}

impl<'a> KerningPacker<'a> {
    pub fn new(kerner: Kerner<'a>, axis: KerningAxis, skip: f64) -> Self {
        Self { kerner, axis, skip }
    }

    pub fn blocks(&self, parent: &MDCView) -> Vec<Vec<usize>> {
        let mut blocks: Vec<Vec<usize>> = Vec::new();
        let mut current: Option<usize> = None;
        let mut leading: Vec<usize> = Vec::new();
        let mut kern = false;

        for i in 0..parent.subviews.len() {
            if let Some(k) = kerning_of(&parent.subviews[i]) {
                if let Some(cur_idx) = current {
                    blocks[cur_idx].push(i);
                    kern = kern || (k == self.axis);
                } else {
                    leading.push(i);
                }
            } else {
                if current.is_none() || !kern {
                    blocks.push(Vec::new());
                    current = Some(blocks.len() - 1);
                }
                let cur_idx = current.unwrap();
                blocks[cur_idx].push(i);
                kern = false;
                if !leading.is_empty() {
                    let mut combined = std::mem::take(&mut leading);
                    combined.append(&mut blocks[cur_idx]);
                    blocks[cur_idx] = combined;
                }
            }
        }
        if !leading.is_empty() {
            blocks.push(leading);
        }
        blocks
    }

    pub fn pack(&self, parent: &mut MDCView) -> f64 {
        let mut block: Vec<MDCView> = Vec::new();
        let mut pending_kernings: Vec<usize> = Vec::new();
        let mut has_prev = false;
        let mut end = 0.0;
        let mut kern = false;

        let n = parent.subviews.len();
        for i in 0..n {
            if let Some(k) = kerning_of(&parent.subviews[i]) {
                kern = kern || (has_prev && k == self.axis);
                pending_kernings.push(i);
                continue;
            }
            let mut start = 0.0;
            if has_prev {
                start = end + self.skip;
                self.set_main(&mut parent.subviews[i], start);
                if kern {
                    let shift = self.kerner.shift(&block, &parent.subviews[i], self.axis, self.skip);
                    start -= shift;
                } else {
                    block.clear();
                }
            }
            self.set_main(&mut parent.subviews[i], start);
            for p_idx in pending_kernings.drain(..) {
                let p_pos = if !has_prev {
                    start
                } else {
                    (end + start) / 2.0
                };
                self.set_main(&mut parent.subviews[p_idx], p_pos);
            }
            let sub_clone = parent.subviews[i].clone();
            block.push(sub_clone);
            end = end.max(start + self.length(&parent.subviews[i]));
            has_prev = true;
            kern = false;
        }
        for p_idx in pending_kernings {
            self.set_main(&mut parent.subviews[p_idx], end);
        }
        end
    }

    pub fn distribute(&self, parent: &mut MDCView, blocks: &[Vec<usize>], length: f64) {
        let sum: f64 = blocks.iter().map(|b| self.block_length(parent, b)).sum();
        let inter_space = (length - sum) / (blocks.len() - 1) as f64;
        let mut pos = 0.0;
        for b in blocks {
            self.move_block_to(parent, b, pos);
            pos += self.block_length(parent, b) + inter_space;
        }
    }

    pub fn move_block_to(&self, parent: &mut MDCView, block: &[usize], pos: f64) {
        let delta = pos - self.block_start(parent, block);
        for &i in block {
            let cur = self.main(&parent.subviews[i]);
            self.set_main(&mut parent.subviews[i], cur + delta);
        }
    }

    pub fn block_length(&self, parent: &MDCView, block: &[usize]) -> f64 {
        let mut start = f64::INFINITY;
        let mut end = f64::NEG_INFINITY;
        for &i in block {
            let v = &parent.subviews[i];
            if kerning_of(v).is_none() {
                start = start.min(self.main(v));
                end = end.max(self.main(v) + self.length(v));
            }
        }
        if start > end {
            0.0
        } else {
            end - start
        }
    }

    fn block_start(&self, parent: &MDCView, block: &[usize]) -> f64 {
        let mut start = f64::INFINITY;
        for &i in block {
            let v = &parent.subviews[i];
            if kerning_of(v).is_none() {
                start = start.min(self.main(v));
            }
        }
        if start == f64::INFINITY {
            self.main(&parent.subviews[block[0]])
        } else {
            start
        }
    }

    fn main(&self, v: &MDCView) -> f64 {
        if self.axis == KerningAxis::Horizontal {
            v.position.x
        } else {
            v.position.y
        }
    }

    fn set_main(&self, v: &mut MDCView, pos: f64) {
        if self.axis == KerningAxis::Horizontal {
            v.position.x = pos;
        } else {
            v.position.y = pos;
        }
    }

    fn length(&self, v: &MDCView) -> f64 {
        if self.axis == KerningAxis::Horizontal {
            v.width
        } else {
            v.height
        }
    }
}
