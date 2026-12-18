//! Ports of OpenJDK `java.awt.geom.Path2D.Float` / `Path2D.Double` (the
//! parts JSesh uses), `FlatteningPathIterator`, and the flatness and
//! subdivision helpers of `QuadCurve2D`, `CubicCurve2D` and `Line2D`.

use super::curve::{SEG_CLOSE, SEG_CUBICTO, SEG_LINETO, SEG_MOVETO, SEG_QUADTO};

pub const WIND_EVEN_ODD: i32 = 0;
pub const WIND_NON_ZERO: i32 = 1;

/// One `PathIterator` step: its type and the coordinates
/// `currentSegment(double[])` fills (the rest are 0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    pub kind: i32,
    pub coords: [f64; 6],
}

pub fn coord_count(kind: i32) -> usize {
    match kind {
        SEG_MOVETO | SEG_LINETO => 2,
        SEG_QUADTO => 4,
        SEG_CUBICTO => 6,
        _ => 0,
    }
}

/// `Path2D.Float` (`float_coords == true`, as `GeneralPath`) or
/// `Path2D.Double`.
#[derive(Debug, Clone, PartialEq)]
pub struct Path2D {
    pub float_coords: bool,
    pub winding_rule: i32,
    types: Vec<i32>,
    coords: Vec<f64>,
}

impl Path2D {
    pub fn new_float(winding_rule: i32) -> Path2D {
        Path2D {
            float_coords: true,
            winding_rule,
            types: Vec::new(),
            coords: Vec::new(),
        }
    }

    pub fn new_double(winding_rule: i32) -> Path2D {
        Path2D {
            float_coords: false,
            winding_rule,
            types: Vec::new(),
            coords: Vec::new(),
        }
    }

    fn store(&self, v: f64) -> f64 {
        if self.float_coords {
            v as f32 as f64
        } else {
            v
        }
    }

    pub fn is_empty(&self) -> bool {
        self.types.is_empty()
    }

    pub fn last_type(&self) -> Option<i32> {
        self.types.last().copied()
    }

    pub fn move_to(&mut self, x: f64, y: f64) {
        let (x, y) = (self.store(x), self.store(y));
        if self.types.last() == Some(&SEG_MOVETO) {
            let n = self.coords.len();
            self.coords[n - 2] = x;
            self.coords[n - 1] = y;
        } else {
            self.types.push(SEG_MOVETO);
            self.coords.push(x);
            self.coords.push(y);
        }
    }

    fn need_move(&self) -> Result<(), String> {
        if self.types.is_empty() {
            return Err("missing initial moveto in path definition".into());
        }
        Ok(())
    }

    pub fn line_to(&mut self, x: f64, y: f64) -> Result<(), String> {
        self.need_move()?;
        self.types.push(SEG_LINETO);
        let v = [self.store(x), self.store(y)];
        self.coords.extend_from_slice(&v);
        Ok(())
    }

    pub fn quad_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) -> Result<(), String> {
        self.need_move()?;
        self.types.push(SEG_QUADTO);
        let v = [self.store(x1), self.store(y1), self.store(x2), self.store(y2)];
        self.coords.extend_from_slice(&v);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn curve_to(
        &mut self,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        x3: f64,
        y3: f64,
    ) -> Result<(), String> {
        self.need_move()?;
        self.types.push(SEG_CUBICTO);
        let v = [
            self.store(x1),
            self.store(y1),
            self.store(x2),
            self.store(y2),
            self.store(x3),
            self.store(y3),
        ];
        self.coords.extend_from_slice(&v);
        Ok(())
    }

    pub fn close_path(&mut self) -> Result<(), String> {
        if self.types.is_empty() || *self.types.last().unwrap() != SEG_CLOSE {
            self.need_move()?;
            self.types.push(SEG_CLOSE);
        }
        Ok(())
    }

    /// The current point, as `Path2D.getCurrentPoint` gives it.
    pub fn current_point(&self) -> Option<(f64, f64)> {
        if self.types.is_empty() || self.coords.len() < 2 {
            return None;
        }
        let n = self.coords.len();
        if *self.types.last().unwrap() == SEG_CLOSE {
            // Back to the last moveto.
            let mut idx = n;
            for &t in self.types.iter().rev() {
                idx -= coord_count(t);
                if t == SEG_MOVETO {
                    return Some((self.coords[idx], self.coords[idx + 1]));
                }
            }
            return None;
        }
        Some((self.coords[n - 2], self.coords[n - 1]))
    }

    /// `append(pi, connect)`. `segments` are double coordinates; a float path
    /// reads them through `currentSegment(float[])`, which rounds them first,
    /// as the double ones are rounded on storage anyway.
    pub fn append(&mut self, segments: &[Segment], connect: bool) -> Result<(), String> {
        let mut connect = connect;
        for seg in segments {
            let mut c = seg.coords;
            if self.float_coords {
                for v in c.iter_mut() {
                    *v = *v as f32 as f64;
                }
            }
            match seg.kind {
                SEG_MOVETO => {
                    if !connect || self.types.is_empty() || self.coords.is_empty() {
                        self.move_to(c[0], c[1]);
                    } else {
                        let n = self.coords.len();
                        if *self.types.last().unwrap() != SEG_CLOSE
                            && self.coords[n - 2] == c[0]
                            && self.coords[n - 1] == c[1]
                        {
                        } else {
                            self.line_to(c[0], c[1])?;
                        }
                    }
                }
                SEG_LINETO => self.line_to(c[0], c[1])?,
                SEG_QUADTO => self.quad_to(c[0], c[1], c[2], c[3])?,
                SEG_CUBICTO => self.curve_to(c[0], c[1], c[2], c[3], c[4], c[5])?,
                SEG_CLOSE => self.close_path()?,
                _ => {}
            }
            connect = false;
        }
        Ok(())
    }

    /// The segments of `getPathIterator(null)`, `currentSegment(double[])`.
    pub fn segments(&self) -> Vec<Segment> {
        let mut out = Vec::with_capacity(self.types.len());
        let mut p = 0usize;
        for &t in &self.types {
            let n = coord_count(t);
            let mut c = [0.0f64; 6];
            c[..n].copy_from_slice(&self.coords[p..p + n]);
            p += n;
            out.push(Segment { kind: t, coords: c });
        }
        out
    }

    /// `new Path2D.Double(this)` (or `Path2D.Float`), the coordinates being
    /// mapped by `f`: `createTransformedShape` and `transform` for the affine
    /// transforms JSesh uses.
    pub fn map_coords(&self, float_coords: bool, f: impl Fn(f64, f64) -> (f64, f64)) -> Path2D {
        let mut coords = Vec::with_capacity(self.coords.len());
        let mut i = 0;
        while i + 1 < self.coords.len() {
            let (x, y) = f(self.coords[i], self.coords[i + 1]);
            if float_coords {
                coords.push(x as f32 as f64);
                coords.push(y as f32 as f64);
            } else {
                coords.push(x);
                coords.push(y);
            }
            i += 2;
        }
        Path2D {
            float_coords,
            winding_rule: self.winding_rule,
            types: self.types.clone(),
            coords,
        }
    }
}

// ---------- Line2D / QuadCurve2D / CubicCurve2D helpers ----------

pub fn pt_seg_dist_sq(x1: f64, y1: f64, x2: f64, y2: f64, px: f64, py: f64) -> f64 {
    let x2 = x2 - x1;
    let y2 = y2 - y1;
    let mut px = px - x1;
    let mut py = py - y1;
    let mut dotprod = px * x2 + py * y2;
    let projlen_sq;
    if dotprod <= 0.0 {
        projlen_sq = 0.0;
    } else {
        px = x2 - px;
        py = y2 - py;
        dotprod = px * x2 + py * y2;
        if dotprod <= 0.0 {
            projlen_sq = 0.0;
        } else {
            projlen_sq = dotprod * dotprod / (x2 * x2 + y2 * y2);
        }
    }
    let mut len_sq = px * px + py * py - projlen_sq;
    if len_sq < 0.0 {
        len_sq = 0.0;
    }
    len_sq
}

fn quad_flatness_sq(c: &[f64], o: usize) -> f64 {
    pt_seg_dist_sq(c[o], c[o + 1], c[o + 4], c[o + 5], c[o + 2], c[o + 3])
}

fn cubic_flatness_sq(c: &[f64], o: usize) -> f64 {
    let a = pt_seg_dist_sq(c[o], c[o + 1], c[o + 6], c[o + 7], c[o + 2], c[o + 3]);
    let b = pt_seg_dist_sq(c[o], c[o + 1], c[o + 6], c[o + 7], c[o + 4], c[o + 5]);
    super::curve::java_max(a, b)
}

/// `QuadCurve2D.subdivide(src, srcoff, left, leftoff, right, rightoff)` with
/// all three arrays being `hold`.
fn quad_subdivide(h: &mut [f64], srcoff: usize, leftoff: usize, rightoff: usize) {
    let mut x1 = h[srcoff];
    let mut y1 = h[srcoff + 1];
    let mut ctrlx = h[srcoff + 2];
    let mut ctrly = h[srcoff + 3];
    let mut x2 = h[srcoff + 4];
    let mut y2 = h[srcoff + 5];
    h[leftoff] = x1;
    h[leftoff + 1] = y1;
    h[rightoff + 4] = x2;
    h[rightoff + 5] = y2;
    x1 = (x1 + ctrlx) / 2.0;
    y1 = (y1 + ctrly) / 2.0;
    x2 = (x2 + ctrlx) / 2.0;
    y2 = (y2 + ctrly) / 2.0;
    ctrlx = (x1 + x2) / 2.0;
    ctrly = (y1 + y2) / 2.0;
    h[leftoff + 2] = x1;
    h[leftoff + 3] = y1;
    h[leftoff + 4] = ctrlx;
    h[leftoff + 5] = ctrly;
    h[rightoff] = ctrlx;
    h[rightoff + 1] = ctrly;
    h[rightoff + 2] = x2;
    h[rightoff + 3] = y2;
}

fn cubic_subdivide(h: &mut [f64], srcoff: usize, leftoff: usize, rightoff: usize) {
    let mut x1 = h[srcoff];
    let mut y1 = h[srcoff + 1];
    let mut ctrlx1 = h[srcoff + 2];
    let mut ctrly1 = h[srcoff + 3];
    let mut ctrlx2 = h[srcoff + 4];
    let mut ctrly2 = h[srcoff + 5];
    let mut x2 = h[srcoff + 6];
    let mut y2 = h[srcoff + 7];
    h[leftoff] = x1;
    h[leftoff + 1] = y1;
    h[rightoff + 6] = x2;
    h[rightoff + 7] = y2;
    x1 = (x1 + ctrlx1) / 2.0;
    y1 = (y1 + ctrly1) / 2.0;
    x2 = (x2 + ctrlx2) / 2.0;
    y2 = (y2 + ctrly2) / 2.0;
    let mut centerx = (ctrlx1 + ctrlx2) / 2.0;
    let mut centery = (ctrly1 + ctrly2) / 2.0;
    ctrlx1 = (x1 + centerx) / 2.0;
    ctrly1 = (y1 + centery) / 2.0;
    ctrlx2 = (x2 + centerx) / 2.0;
    ctrly2 = (y2 + centery) / 2.0;
    centerx = (ctrlx1 + ctrlx2) / 2.0;
    centery = (ctrly1 + ctrly2) / 2.0;
    h[leftoff + 2] = x1;
    h[leftoff + 3] = y1;
    h[leftoff + 4] = ctrlx1;
    h[leftoff + 5] = ctrly1;
    h[leftoff + 6] = centerx;
    h[leftoff + 7] = centery;
    h[rightoff] = centerx;
    h[rightoff + 1] = centery;
    h[rightoff + 2] = ctrlx2;
    h[rightoff + 3] = ctrly2;
    h[rightoff + 4] = x2;
    h[rightoff + 5] = y2;
}

/// `new FlatteningPathIterator(src, flatness, limit)`: the flattened
/// segments (`currentSegment(double[])`), every curve replaced by lines.
pub fn flatten(src: &[Segment], flatness: f64, limit: usize) -> Vec<Segment> {
    const GROW_SIZE: usize = 24;
    let squareflat = flatness * flatness;
    let mut hold: Vec<f64> = vec![0.0; 14];
    let mut curx = 0.0;
    let mut cury = 0.0;
    let mut movx = 0.0;
    let mut movy = 0.0;
    let mut hold_type = SEG_MOVETO;
    let mut hold_end: usize = 0;
    let mut hold_index: usize = 0;
    let mut levels = vec![0usize; limit + 1];
    let mut level_index: isize = 0;
    let mut out = Vec::new();
    let mut src_pos = 0usize;
    let mut first = true;

    loop {
        // next(doNext)
        if hold_index >= hold_end {
            if !first {
                src_pos += 1;
            }
            first = false;
            if src_pos >= src.len() {
                break;
            }
            let seg = &src[src_pos];
            hold_type = seg.kind;
            let n = coord_count(seg.kind);
            hold[..n].copy_from_slice(&seg.coords[..n]);
            level_index = 0;
            levels[0] = 0;
        }
        match hold_type {
            SEG_MOVETO | SEG_LINETO => {
                curx = hold[0];
                cury = hold[1];
                if hold_type == SEG_MOVETO {
                    movx = curx;
                    movy = cury;
                }
                hold_index = 0;
                hold_end = 0;
            }
            SEG_CLOSE => {
                curx = movx;
                cury = movy;
                hold_index = 0;
                hold_end = 0;
            }
            SEG_QUADTO | SEG_CUBICTO => {
                let is_quad = hold_type == SEG_QUADTO;
                let (size, step) = if is_quad { (6, 4) } else { (8, 6) };
                if hold_index >= hold_end {
                    let len = hold.len();
                    hold_index = len - size;
                    hold_end = len - 2;
                    let src_c = hold[..size - 2].to_vec();
                    hold[hold_index] = curx;
                    hold[hold_index + 1] = cury;
                    hold[hold_index + 2..hold_index + size].copy_from_slice(&src_c);
                    curx = hold[hold_index + size - 2];
                    cury = hold[hold_index + size - 1];
                }
                let mut level = levels[level_index as usize];
                while level < limit {
                    let flat = if is_quad {
                        quad_flatness_sq(&hold, hold_index)
                    } else {
                        cubic_flatness_sq(&hold, hold_index)
                    };
                    if flat < squareflat {
                        break;
                    }
                    // ensureHoldCapacity(step)
                    if (hold_index as isize) - (step as isize) < 0 {
                        let have = hold.len() - hold_index;
                        let newsize = hold.len() + GROW_SIZE;
                        let mut newhold = vec![0.0f64; newsize];
                        newhold[hold_index + GROW_SIZE..hold_index + GROW_SIZE + have]
                            .copy_from_slice(&hold[hold_index..hold_index + have]);
                        hold = newhold;
                        hold_index += GROW_SIZE;
                        hold_end += GROW_SIZE;
                    }
                    if is_quad {
                        quad_subdivide(&mut hold, hold_index, hold_index - 4, hold_index);
                    } else {
                        cubic_subdivide(&mut hold, hold_index, hold_index - 6, hold_index);
                    }
                    hold_index -= step;
                    level += 1;
                    levels[level_index as usize] = level;
                    level_index += 1;
                    levels[level_index as usize] = level;
                }
                hold_index += step;
                level_index -= 1;
            }
            _ => {}
        }
        // currentSegment(double[])
        let mut c = [0.0f64; 6];
        let mut kind = hold_type;
        if kind != SEG_CLOSE {
            c[0] = hold[hold_index];
            c[1] = hold[hold_index + 1];
            if kind != SEG_MOVETO {
                kind = SEG_LINETO;
            }
        }
        out.push(Segment { kind, coords: c });
    }
    out
}

/// The bounds `[minx, miny, maxx, maxy]` of flattened segments, the way
/// `ShapeChar.fixShape` computes them: every point of every non-close
/// segment counts, starting from the first.
pub fn points_bounds(segments: &[Segment]) -> Option<[f64; 4]> {
    let mut b: Option<[f64; 4]> = None;
    for s in segments {
        if s.kind == SEG_CLOSE {
            continue;
        }
        let (x, y) = (s.coords[0], s.coords[1]);
        match &mut b {
            None => b = Some([x, y, x, y]),
            Some(bb) => {
                if x < bb[0] {
                    bb[0] = x;
                }
                if y < bb[1] {
                    bb[1] = y;
                }
                if x > bb[2] {
                    bb[2] = x;
                }
                if y > bb[3] {
                    bb[3] = y;
                }
            }
        }
    }
    b
}
