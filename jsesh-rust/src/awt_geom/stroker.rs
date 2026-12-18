//! Port of OpenJDK's Marlin stroker (`sun.java2d.marlin.Stroker`, with the
//! parts of `Helpers`, `Curve`, `CurveBasicMonotonizer` and `PolyStack` it
//! uses), as `BasicStroke.createStrokedShape` runs it: no clipping, no
//! dashes, no transform, with curve monotonization.
//!
//! Only what `new BasicStroke(width)` needs is covered: square caps and
//! miter joins (limit 10); round caps and joins are ported too, bevel joins
//! and butt caps come for free.

use super::curve::{SEG_CLOSE, SEG_CUBICTO, SEG_LINETO, SEG_MOVETO, SEG_QUADTO};
use super::path::{Path2D, Segment, WIND_NON_ZERO};
use super::java_math as sm;

pub const CAP_BUTT: i32 = 0;
pub const CAP_ROUND: i32 = 1;
pub const CAP_SQUARE: i32 = 2;
pub const JOIN_MITER: i32 = 0;
pub const JOIN_ROUND: i32 = 1;
pub const JOIN_BEVEL: i32 = 2;

const MOVE_TO: i32 = 0;
const DRAWING_OP_TO: i32 = 1;
const CLOSE: i32 = 2;

const T_ERR: f64 = 1e-4;
const T_A: f64 = T_ERR;
const T_B: f64 = 1.0 - T_ERR;
const EPS: f64 = 1e-9;
const MAX_N_CURVES: usize = 11;

fn ulp(v: f64) -> f64 {
    sm::ulp_f32(v as f32)
}

fn within(x: f64, y: f64, err: f64) -> bool {
    within_d(y - x, err)
}

fn within_d(d: f64, err: f64) -> bool {
    d <= err && d >= -err
}

fn within_d2(dx: f64, dy: f64, err: f64) -> bool {
    within_d(dx, err) && within_d(dy, err)
}

fn quadratic_roots(a: f64, b: f64, c: f64, zeroes: &mut [f64], off: usize) -> usize {
    let mut ret = off;
    if a != 0.0 {
        let mut d = b * b - 4.0 * a * c;
        if d > 0.0 {
            d = d.sqrt();
            if b < 0.0 {
                d = -d;
            }
            let q = (b + d) / -2.0;
            zeroes[ret] = q / a;
            ret += 1;
            if q != 0.0 {
                zeroes[ret] = c / q;
                ret += 1;
            }
        } else if d == 0.0 {
            zeroes[ret] = -b / (2.0 * a);
            ret += 1;
        }
    } else if b != 0.0 {
        zeroes[ret] = -c / b;
        ret += 1;
    }
    ret - off
}

#[allow(clippy::too_many_arguments)]
fn cubic_roots_in_ab(
    d: f64,
    a: f64,
    b: f64,
    c: f64,
    pts: &mut [f64],
    off: usize,
    aa: f64,
    bb: f64,
) -> usize {
    if d == 0.0 {
        let num = quadratic_roots(a, b, c, pts, off);
        return filter_out_not_in_ab(pts, off, num, aa, bb) - off;
    }
    let a = a / d;
    let b = b / d;
    let c = c / d;
    let sq_a = a * a;
    let p = (1.0 / 3.0) * ((-1.0 / 3.0) * sq_a + b);
    let sub = (1.0 / 3.0) * a;
    let q = (1.0 / 2.0) * ((2.0 / 27.0) * a * sq_a - sub * b + c);
    let cb_p = p * p * p;
    let dd = q * q + cb_p;
    let num;
    if within(dd, 0.0, EPS) {
        if within(q, 0.0, EPS) {
            pts[off] = -sub;
            num = 1;
        } else {
            let u = sm::cbrt(-q);
            pts[off] = 2.0 * u - sub;
            pts[off + 1] = -u - sub;
            num = 2;
        }
    } else if dd < 0.0 {
        let phi = (1.0 / 3.0) * sm::acos(-q / (-cb_p).sqrt());
        let t = 2.0 * (-p).sqrt();
        pts[off] = t * sm::cos(phi) - sub;
        pts[off + 1] = -t * sm::cos(phi + (std::f64::consts::PI / 3.0)) - sub;
        pts[off + 2] = -t * sm::cos(phi - (std::f64::consts::PI / 3.0)) - sub;
        num = 3;
    } else {
        let sqrt_d = dd.sqrt();
        let u = sm::cbrt(sqrt_d - q);
        let v = -sm::cbrt(sqrt_d + q);
        pts[off] = u + v - sub;
        num = 1;
    }
    filter_out_not_in_ab(pts, off, num, aa, bb) - off
}

fn filter_out_not_in_ab(nums: &mut [f64], off: usize, len: usize, a: f64, b: f64) -> usize {
    let mut ret = off;
    for i in off..off + len {
        if nums[i] >= a && nums[i] < b {
            nums[ret] = nums[i];
            ret += 1;
        }
    }
    ret
}

fn isort(a: &mut [f64], off: usize, len: usize) {
    let mut i = off + 1;
    while i < len {
        let ai = a[i];
        let mut j = i as isize - 1;
        while j >= off as isize && a[j as usize] > ai {
            a[(j + 1) as usize] = a[j as usize];
            j -= 1;
        }
        a[(j + 1) as usize] = ai;
        i += 1;
    }
}

fn subdivide_cubic_at(t: f64, pts: &mut [f64], off_s: usize, off_l: usize, off_r: usize) {
    let mut x1 = pts[off_s];
    let mut y1 = pts[off_s + 1];
    let mut cx1 = pts[off_s + 2];
    let mut cy1 = pts[off_s + 3];
    let mut cx2 = pts[off_s + 4];
    let mut cy2 = pts[off_s + 5];
    let mut x2 = pts[off_s + 6];
    let mut y2 = pts[off_s + 7];
    pts[off_l] = x1;
    pts[off_l + 1] = y1;
    pts[off_r + 6] = x2;
    pts[off_r + 7] = y2;
    x1 += t * (cx1 - x1);
    y1 += t * (cy1 - y1);
    x2 = cx2 + t * (x2 - cx2);
    y2 = cy2 + t * (y2 - cy2);
    let mut cx = cx1 + t * (cx2 - cx1);
    let mut cy = cy1 + t * (cy2 - cy1);
    cx1 = x1 + t * (cx - x1);
    cy1 = y1 + t * (cy - y1);
    cx2 = cx + t * (x2 - cx);
    cy2 = cy + t * (y2 - cy);
    cx = cx1 + t * (cx2 - cx1);
    cy = cy1 + t * (cy2 - cy1);
    pts[off_l + 2] = x1;
    pts[off_l + 3] = y1;
    pts[off_l + 4] = cx1;
    pts[off_l + 5] = cy1;
    pts[off_l + 6] = cx;
    pts[off_l + 7] = cy;
    pts[off_r] = cx;
    pts[off_r + 1] = cy;
    pts[off_r + 2] = cx2;
    pts[off_r + 3] = cy2;
    pts[off_r + 4] = x2;
    pts[off_r + 5] = y2;
}

fn subdivide_quad_at(t: f64, pts: &mut [f64], off_s: usize, off_l: usize, off_r: usize) {
    let mut x1 = pts[off_s];
    let mut y1 = pts[off_s + 1];
    let mut cx = pts[off_s + 2];
    let mut cy = pts[off_s + 3];
    let mut x2 = pts[off_s + 4];
    let mut y2 = pts[off_s + 5];
    pts[off_l] = x1;
    pts[off_l + 1] = y1;
    pts[off_r + 4] = x2;
    pts[off_r + 5] = y2;
    x1 += t * (cx - x1);
    y1 += t * (cy - y1);
    x2 = cx + t * (x2 - cx);
    y2 = cy + t * (y2 - cy);
    cx = x1 + t * (x2 - x1);
    cy = y1 + t * (y2 - y1);
    pts[off_l + 2] = x1;
    pts[off_l + 3] = y1;
    pts[off_l + 4] = cx;
    pts[off_l + 5] = cy;
    pts[off_r] = cx;
    pts[off_r + 1] = cy;
    pts[off_r + 2] = x2;
    pts[off_r + 3] = y2;
}

/// `sun.java2d.marlin.Curve`.
#[derive(Default)]
struct MCurve {
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
    cx: f64,
    cy: f64,
    dax: f64,
    day: f64,
    dbx: f64,
    dby: f64,
}

impl MCurve {
    #[allow(clippy::too_many_arguments)]
    fn set8(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64, x4: f64, y4: f64) {
        let dx32 = 3.0 * (x3 - x2);
        let dy32 = 3.0 * (y3 - y2);
        let dx21 = 3.0 * (x2 - x1);
        let dy21 = 3.0 * (y2 - y1);
        self.ax = (x4 - x1) - dx32;
        self.ay = (y4 - y1) - dy32;
        self.bx = dx32 - dx21;
        self.by = dy32 - dy21;
        self.cx = dx21;
        self.cy = dy21;
        self.dax = 3.0 * self.ax;
        self.day = 3.0 * self.ay;
        self.dbx = 2.0 * self.bx;
        self.dby = 2.0 * self.by;
    }

    fn set6(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64) {
        let dx21 = x2 - x1;
        let dy21 = y2 - y1;
        self.ax = 0.0;
        self.ay = 0.0;
        self.bx = (x3 - x2) - dx21;
        self.by = (y3 - y2) - dy21;
        self.cx = 2.0 * dx21;
        self.cy = 2.0 * dy21;
        self.dax = 0.0;
        self.day = 0.0;
        self.dbx = 2.0 * self.bx;
        self.dby = 2.0 * self.by;
    }

    fn dx_roots(&self, roots: &mut [f64], off: usize) -> usize {
        quadratic_roots(self.dax, self.dbx, self.cx, roots, off)
    }

    fn dy_roots(&self, roots: &mut [f64], off: usize) -> usize {
        quadratic_roots(self.day, self.dby, self.cy, roots, off)
    }

    fn inf_points(&self, pts: &mut [f64], off: usize) -> usize {
        let a = self.dax * self.dby - self.dbx * self.day;
        let b = 2.0 * (self.cy * self.dax - self.day * self.cx);
        let c = self.cy * self.dbx - self.cx * self.dby;
        quadratic_roots(a, b, c, pts, off)
    }

    fn perpendiculardfddf(&self, pts: &mut [f64], off: usize, aa: f64, bb: f64) -> usize {
        let a = 2.0 * (self.dax * self.dax + self.day * self.day);
        let b = 3.0 * (self.dax * self.dbx + self.day * self.dby);
        let c = 2.0 * (self.dax * self.cx + self.day * self.cy)
            + self.dbx * self.dbx
            + self.dby * self.dby;
        let d = self.dbx * self.cx + self.dby * self.cy;
        cubic_roots_in_ab(a, b, c, d, pts, off, aa, bb)
    }

    fn roots_of_roc_minus_w(&self, roots: &mut [f64], off: usize, w2: f64, aa: f64, bb: f64) -> usize {
        let mut ret = off;
        let end = off + self.perpendiculardfddf(roots, off, aa, bb);
        isort(roots, off, end);
        roots[end] = 1.0;
        let mut t0 = 0.0;
        let mut ft0 = eliminate_inf(self.roc_sq(t0) - w2);
        for i in off..=end {
            let t1 = roots[i];
            let ft1 = eliminate_inf(self.roc_sq(t1) - w2);
            if ft0 == 0.0 {
                roots[ret] = t0;
                ret += 1;
            } else if ft1 * ft0 < 0.0 {
                roots[ret] = self.false_position_roc_sq_minus_x(t0, t1, ft0, ft1, w2, aa);
                ret += 1;
            }
            t0 = t1;
            ft0 = ft1;
        }
        ret - off
    }

    fn false_position_roc_sq_minus_x(
        &self,
        t0: f64,
        t1: f64,
        ft0: f64,
        ft1: f64,
        w2: f64,
        err: f64,
    ) -> f64 {
        let iter_limit = 100;
        let mut side: i32 = 0;
        let mut s = t0;
        let mut fs = eliminate_inf(ft0);
        let mut t = t1;
        let mut ft = eliminate_inf(ft1);
        let mut i = 0;
        while i < iter_limit && (t - s).abs() > err {
            let r = (fs * t - ft * s) / (fs - ft);
            let fr = eliminate_inf(self.roc_sq(r) - w2);
            if same_sign(fr, ft) {
                ft = fr;
                t = r;
                if side < 0 {
                    fs /= (1i32 << (-side)) as f64;
                    side -= 1;
                } else {
                    side = -1;
                }
            } else if fr * fs > 0.0 {
                fs = fr;
                s = r;
                if side > 0 {
                    ft /= (1i32 << side) as f64;
                    side += 1;
                } else {
                    side = 1;
                }
            } else {
                break;
            }
            i += 1;
        }
        if ft.abs() <= fs.abs() {
            t
        } else {
            s
        }
    }

    fn roc_sq(&self, t: f64) -> f64 {
        let dx = t * (t * self.dax + self.dbx) + self.cx;
        let dy = t * (t * self.day + self.dby) + self.cy;
        let ddx = 2.0 * self.dax * t + self.dbx;
        let ddy = 2.0 * self.day * t + self.dby;
        let dx2dy2 = dx * dx + dy * dy;
        let dxddyddxdy = dx * ddy - dy * ddx;
        (dx2dy2 * dx2dy2 * dx2dy2) / (dxddyddxdy * dxddyddxdy)
    }
}

fn eliminate_inf(x2: f64) -> f64 {
    if x2 <= 1e20 {
        x2
    } else {
        1e20
    }
}

fn same_sign(x: f64, y: f64) -> bool {
    (x < 0.0 && y < 0.0) || (x > 0.0 && y > 0.0)
}

/// `Helpers.findSubdivPoints`.
fn find_subdiv_points(c: &mut MCurve, pts: &[f64], ts: &mut [f64], typ: usize, w2: f64) -> usize {
    let x12 = pts[2] - pts[0];
    let y12 = pts[3] - pts[1];
    if y12 != 0.0 && x12 != 0.0 {
        let hypot = (x12 * x12 + y12 * y12).sqrt();
        let cos = x12 / hypot;
        let sin = y12 / hypot;
        let x1 = cos * pts[0] + sin * pts[1];
        let y1 = cos * pts[1] - sin * pts[0];
        let x2 = cos * pts[2] + sin * pts[3];
        let y2 = cos * pts[3] - sin * pts[2];
        let x3 = cos * pts[4] + sin * pts[5];
        let y3 = cos * pts[5] - sin * pts[4];
        if typ == 8 {
            let x4 = cos * pts[6] + sin * pts[7];
            let y4 = cos * pts[7] - sin * pts[6];
            c.set8(x1, y1, x2, y2, x3, y3, x4, y4);
        } else {
            c.set6(x1, y1, x2, y2, x3, y3);
        }
    } else if typ == 8 {
        c.set8(pts[0], pts[1], pts[2], pts[3], pts[4], pts[5], pts[6], pts[7]);
    } else {
        c.set6(pts[0], pts[1], pts[2], pts[3], pts[4], pts[5]);
    }
    let mut ret = 0;
    ret += c.dx_roots(ts, ret);
    ret += c.dy_roots(ts, ret);
    if typ == 8 {
        ret += c.inf_points(ts, ret);
    }
    ret += c.roots_of_roc_minus_w(ts, ret, w2, T_A, T_B);
    ret = filter_out_not_in_ab(ts, 0, ret, T_A, T_B);
    isort(ts, 0, ret);
    ret
}

enum Rev {
    Line(f64, f64),
    Quad(f64, f64, f64, f64),
    Cubic(f64, f64, f64, f64, f64, f64),
}

struct Stroker {
    out: Path2D,
    cap_style: i32,
    join_style: i32,
    line_width2: f64,
    inv_half_line_width2_sq: f64,
    miter_limit_sq: f64,
    join_limit_min_sq: f64,
    prev: i32,
    sx0: f64,
    sy0: f64,
    sdx: f64,
    sdy: f64,
    cx0: f64,
    cy0: f64,
    cdx: f64,
    cdy: f64,
    smx: f64,
    smy: f64,
    cmx: f64,
    cmy: f64,
    reverse: Vec<Rev>,
    opened: bool,
    cap_start: bool,
    // monotonizer
    lw2: f64,
    curve: MCurve,
    middle: [f64; MAX_N_CURVES * 6 + 2],
    subdiv_ts: [f64; MAX_N_CURVES - 1 + 1],
}

fn compute_offset(lx: f64, ly: f64, w: f64) -> (f64, f64) {
    let mut len = lx * lx + ly * ly;
    if len == 0.0 {
        (0.0, 0.0)
    } else {
        len = len.sqrt();
        ((ly * w) / len, -(lx * w) / len)
    }
}

fn is_cw(dx1: f64, dy1: f64, dx2: f64, dy2: f64) -> bool {
    dx1 * dy2 <= dy1 * dx2
}

#[allow(clippy::too_many_arguments)]
fn compute_miter(
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    x0p: f64,
    y0p: f64,
    x1p: f64,
    y1p: f64,
) -> (f64, f64) {
    let x10 = x1 - x0;
    let y10 = y1 - y0;
    let x10p = x1p - x0p;
    let y10p = y1p - y0p;
    let den = x10 * y10p - x10p * y10;
    let mut t = x10p * (y0 - y0p) - y10p * (x0 - x0p);
    t /= den;
    (x0 + t * x10, y0 + t * y10)
}

#[allow(clippy::too_many_arguments)]
fn safe_compute_miter(
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    x0p: f64,
    y0p: f64,
    x1p: f64,
    y1p: f64,
) -> (f64, f64) {
    let x10 = x1 - x0;
    let y10 = y1 - y0;
    let x10p = x1p - x0p;
    let y10p = y1p - y0p;
    let den = x10 * y10p - x10p * y10;
    if den == 0.0 {
        ((x0 + x0p) / 2.0, (y0 + y0p) / 2.0)
    } else {
        let mut t = x10p * (y0 - y0p) - y10p * (x0 - x0p);
        t /= den;
        (x0 + t * x10, y0 + t * y10)
    }
}

impl Stroker {
    fn new(line_width: f64, cap_style: i32, join_style: i32, miter_limit: f64) -> Stroker {
        let line_width2 = line_width / 2.0;
        let mut miter_limit_sq = 0.0;
        if join_style == JOIN_MITER {
            let miter_scaled_limit = miter_limit * line_width2;
            miter_limit_sq = miter_scaled_limit * miter_scaled_limit;
        }
        Stroker {
            out: Path2D::new_double(WIND_NON_ZERO),
            cap_style,
            join_style,
            line_width2,
            inv_half_line_width2_sq: 1.0 / (2.0 * line_width2 * line_width2),
            miter_limit_sq,
            // rdrCtx.doRender is false for createStrokedShape.
            join_limit_min_sq: 0.0,
            prev: CLOSE,
            sx0: 0.0,
            sy0: 0.0,
            sdx: 0.0,
            sdy: 0.0,
            cx0: 0.0,
            cy0: 0.0,
            cdx: 0.0,
            cdy: 0.0,
            smx: 0.0,
            smy: 0.0,
            cmx: 0.0,
            cmy: 0.0,
            reverse: Vec::new(),
            opened: false,
            cap_start: false,
            lw2: (line_width * line_width) / 4.0,
            curve: MCurve::default(),
            middle: [0.0; MAX_N_CURVES * 6 + 2],
            subdiv_ts: [0.0; MAX_N_CURVES],
        }
    }

    // ----- output -----

    fn emit_move_to(&mut self, x: f64, y: f64) {
        self.out.move_to(x, y);
    }

    fn emit_line_to(&mut self, x: f64, y: f64) {
        let _ = self.out.line_to(x, y);
    }

    fn emit_line_to_rev(&mut self, x: f64, y: f64) {
        self.reverse.push(Rev::Line(x, y));
    }

    fn emit_line_to_r(&mut self, x: f64, y: f64, rev: bool) {
        if rev {
            self.emit_line_to_rev(x, y);
        } else {
            self.emit_line_to(x, y);
        }
    }

    fn emit_quad_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) {
        let _ = self.out.quad_to(x1, y1, x2, y2);
    }

    fn emit_curve_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64) {
        let _ = self.out.curve_to(x1, y1, x2, y2, x3, y3);
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_curve_to_r(
        &mut self,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        x3: f64,
        y3: f64,
        rev: bool,
    ) {
        if rev {
            self.reverse.push(Rev::Cubic(x0, y0, x1, y1, x2, y2));
        } else {
            self.emit_curve_to(x1, y1, x2, y2, x3, y3);
        }
    }

    fn emit_close(&mut self) {
        let _ = self.out.close_path();
    }

    /// `PolyStack.popAll`: the reversed side, last pushed first.
    fn emit_reverse(&mut self) {
        while let Some(r) = self.reverse.pop() {
            match r {
                // Stored as (x2, y2, x1, y1, x0, y0): popped in that order.
                Rev::Line(x, y) => self.emit_line_to(x, y),
                Rev::Quad(x0, y0, x1, y1) => self.emit_quad_to(x1, y1, x0, y0),
                Rev::Cubic(x0, y0, x1, y1, x2, y2) => self.emit_curve_to(x2, y2, x1, y1, x0, y0),
            }
        }
    }

    // ----- joins and caps -----

    #[allow(clippy::too_many_arguments)]
    fn may_draw_round_join(
        &mut self,
        cx: f64,
        cy: f64,
        omx: f64,
        omy: f64,
        mx: f64,
        my: f64,
        rev: bool,
    ) {
        if (omx == 0.0 && omy == 0.0) || (mx == 0.0 && my == 0.0) {
            return;
        }
        let domx = omx - mx;
        let domy = omy - my;
        let len_sq = domx * domx + domy * domy;
        if len_sq < self.join_limit_min_sq {
            return;
        }
        let (omx, omy, mx, my) = if rev {
            (-omx, -omy, -mx, -my)
        } else {
            (omx, omy, mx, my)
        };
        self.draw_round_join(cx, cy, omx, omy, mx, my, rev);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_round_join(&mut self, cx: f64, cy: f64, omx: f64, omy: f64, mx: f64, my: f64, rev: bool) {
        let cosext = omx * mx + omy * my;
        if cosext >= 0.0 {
            self.draw_bez_approx_for_arc(cx, cy, omx, omy, mx, my, rev);
        } else {
            let nx = my - omy;
            let ny = omx - mx;
            let nlen = (nx * nx + ny * ny).sqrt();
            let scale = self.line_width2 / nlen;
            let mut mmx = nx * scale;
            let mut mmy = ny * scale;
            if rev {
                mmx = -mmx;
                mmy = -mmy;
            }
            self.draw_bez_approx_for_arc(cx, cy, omx, omy, mmx, mmy, rev);
            self.draw_bez_approx_for_arc(cx, cy, mmx, mmy, mx, my, rev);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_bez_approx_for_arc(
        &mut self,
        cx: f64,
        cy: f64,
        omx: f64,
        omy: f64,
        mx: f64,
        my: f64,
        rev: bool,
    ) {
        let cosext2 = (omx * mx + omy * my) * self.inv_half_line_width2_sq;
        if cosext2 >= 0.5 {
            return;
        }
        let mut cv = (4.0 / 3.0) * (0.5 - cosext2).sqrt() / (1.0 + (cosext2 + 0.5).sqrt());
        if rev {
            cv = -cv;
        }
        let x1 = cx + omx;
        let y1 = cy + omy;
        let x2 = x1 - cv * omy;
        let y2 = y1 + cv * omx;
        let x4 = cx + mx;
        let y4 = cy + my;
        let x3 = x4 + cv * my;
        let y3 = y4 - cv * mx;
        self.emit_curve_to_r(x1, y1, x2, y2, x3, y3, x4, y4, rev);
    }

    fn draw_round_cap(&mut self, cx: f64, cy: f64, mx: f64, my: f64) {
        let c = 4.0 * (2.0f64.sqrt() - 1.0) / 3.0;
        let cmx = c * mx;
        let cmy = c * my;
        self.emit_curve_to(
            cx + mx - cmy,
            cy + my + cmx,
            cx - my + cmx,
            cy + mx + cmy,
            cx - my,
            cy + mx,
        );
        self.emit_curve_to(
            cx - my - cmx,
            cy + mx - cmy,
            cx - mx - cmy,
            cy - my + cmx,
            cx - mx,
            cy - my,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_miter(
        &mut self,
        pdx: f64,
        pdy: f64,
        x0: f64,
        y0: f64,
        dx: f64,
        dy: f64,
        omx: f64,
        omy: f64,
        mx: f64,
        my: f64,
        rev: bool,
    ) {
        if (mx == omx && my == omy) || (pdx == 0.0 && pdy == 0.0) || (dx == 0.0 && dy == 0.0) {
            return;
        }
        let (omx, omy, mx, my) = if rev {
            (-omx, -omy, -mx, -my)
        } else {
            (omx, omy, mx, my)
        };
        let (miter_x, miter_y) = compute_miter(
            (x0 - pdx) + omx,
            (y0 - pdy) + omy,
            x0 + omx,
            y0 + omy,
            (dx + x0) + mx,
            (dy + y0) + my,
            x0 + mx,
            y0 + my,
        );
        let len_sq = (miter_x - x0) * (miter_x - x0) + (miter_y - y0) * (miter_y - y0);
        if len_sq < self.miter_limit_sq && len_sq >= self.join_limit_min_sq {
            self.emit_line_to_r(miter_x, miter_y, rev);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_join(
        &mut self,
        pdx: f64,
        pdy: f64,
        x0: f64,
        y0: f64,
        dx: f64,
        dy: f64,
        omx: f64,
        omy: f64,
        mx: f64,
        my: f64,
    ) {
        if self.prev != DRAWING_OP_TO {
            self.prev = DRAWING_OP_TO;
            self.emit_move_to(x0 + mx, y0 + my);
            if !self.opened {
                self.sdx = dx;
                self.sdy = dy;
                self.smx = mx;
                self.smy = my;
            }
        } else {
            // rdrCtx.firstFlags == 0 and outcode == 0: no clipping.
            let cw = is_cw(pdx, pdy, dx, dy);
            if self.join_style == JOIN_MITER {
                self.draw_miter(pdx, pdy, x0, y0, dx, dy, omx, omy, mx, my, cw);
            } else if self.join_style == JOIN_ROUND {
                self.may_draw_round_join(x0, y0, omx, omy, mx, my, cw);
            }
            self.emit_line_to_r(x0, y0, !cw);
        }
    }

    fn finish(&mut self) {
        // rdrCtx.closedPath is false, outcode is 0.
        if self.cap_style == CAP_ROUND {
            self.draw_round_cap(self.cx0, self.cy0, self.cmx, self.cmy);
        } else if self.cap_style == CAP_SQUARE {
            let (cx0, cy0, cmx, cmy) = (self.cx0, self.cy0, self.cmx, self.cmy);
            self.emit_line_to(cx0 - cmy + cmx, cy0 + cmx + cmy);
            self.emit_line_to(cx0 - cmy - cmx, cy0 + cmx - cmy);
        }
        self.emit_reverse();
        if !self.cap_start {
            self.cap_start = true;
            if self.cap_style == CAP_ROUND {
                self.draw_round_cap(self.sx0, self.sy0, -self.smx, -self.smy);
            } else if self.cap_style == CAP_SQUARE {
                let (sx0, sy0, smx, smy) = (self.sx0, self.sy0, self.smx, self.smy);
                self.emit_line_to(sx0 + smy - smx, sy0 - smx - smy);
                self.emit_line_to(sx0 + smy + smx, sy0 - smx + smy);
            }
        }
        self.emit_close();
    }

    // ----- path consumer -----

    fn move_to(&mut self, x0: f64, y0: f64) {
        self.inner_move_to(x0, y0);
        self.sx0 = x0;
        self.sy0 = y0;
        self.sdx = 1.0;
        self.sdy = 0.0;
        self.opened = false;
        self.cap_start = false;
    }

    fn inner_move_to(&mut self, x0: f64, y0: f64) {
        if self.prev == MOVE_TO {
            self.cx0 = x0;
            self.cy0 = y0;
        } else {
            if self.prev == DRAWING_OP_TO {
                self.finish();
            }
            self.prev = MOVE_TO;
            self.cx0 = x0;
            self.cy0 = y0;
            self.cdx = 1.0;
            self.cdy = 0.0;
        }
    }

    fn line_to(&mut self, x1: f64, y1: f64) {
        let mut dx = x1 - self.cx0;
        let dy = y1 - self.cy0;
        if dx == 0.0 && dy == 0.0 {
            if self.prev == DRAWING_OP_TO {
                return;
            }
            dx = 1.0;
        }
        let (mx, my) = compute_offset(dx, dy, self.line_width2);
        let (cdx, cdy, cx0, cy0, cmx, cmy) =
            (self.cdx, self.cdy, self.cx0, self.cy0, self.cmx, self.cmy);
        self.draw_join(cdx, cdy, cx0, cy0, dx, dy, cmx, cmy, mx, my);
        self.emit_line_to(cx0 + mx, cy0 + my);
        self.emit_line_to(x1 + mx, y1 + my);
        self.emit_line_to_rev(cx0 - mx, cy0 - my);
        self.emit_line_to_rev(x1 - mx, y1 - my);
        self.prev = DRAWING_OP_TO;
        self.cx0 = x1;
        self.cy0 = y1;
        self.cdx = dx;
        self.cdy = dy;
        self.cmx = mx;
        self.cmy = my;
    }

    fn close_path(&mut self) {
        if self.prev != DRAWING_OP_TO && !self.opened {
            if self.prev == CLOSE {
                return;
            }
            let (cx0, cy0) = (self.cx0, self.cy0);
            self.emit_move_to(cx0, cy0 - self.line_width2);
            self.sdx = 1.0;
            self.sdy = 0.0;
            self.cdx = 1.0;
            self.cdy = 0.0;
            self.smx = 0.0;
            self.smy = -self.line_width2;
            self.cmx = 0.0;
            self.cmy = -self.line_width2;
            self.finish();
            return;
        }
        // sOutCode & cOutCode == 0, sOutCode == 0: no clipping.
        if self.cx0 != self.sx0 || self.cy0 != self.sy0 {
            self.line_to(self.sx0, self.sy0);
        }
        let (cdx, cdy, cx0, cy0, sdx, sdy, cmx, cmy, smx, smy) = (
            self.cdx, self.cdy, self.cx0, self.cy0, self.sdx, self.sdy, self.cmx, self.cmy,
            self.smx, self.smy,
        );
        self.draw_join(cdx, cdy, cx0, cy0, sdx, sdy, cmx, cmy, smx, smy);
        let (sx0, sy0) = (self.sx0, self.sy0);
        self.emit_line_to(sx0 + smx, sy0 + smy);
        if self.opened {
            self.emit_line_to(sx0 - smx, sy0 - smy);
        } else {
            self.emit_move_to(sx0 - smx, sy0 - smy);
        }
        self.emit_reverse();
        self.prev = CLOSE;
        self.cx0 = self.sx0;
        self.cy0 = self.sy0;
        if self.opened {
            self.opened = false;
        } else {
            self.emit_close();
        }
    }

    fn path_done(&mut self) {
        if self.prev == DRAWING_OP_TO {
            self.finish();
        }
        self.prev = CLOSE;
        self.reverse.clear();
        self.opened = false;
        self.cap_start = false;
    }

    fn compute_offset_cubic(&self, pts: &[f64], off: usize, left: &mut [f64; 8], right: &mut [f64; 8]) -> usize {
        let x1 = pts[off];
        let y1 = pts[off + 1];
        let x2 = pts[off + 2];
        let y2 = pts[off + 3];
        let x3 = pts[off + 4];
        let y3 = pts[off + 5];
        let x4 = pts[off + 6];
        let y4 = pts[off + 7];
        let mut dx1 = x2 - x1;
        let mut dy1 = y2 - y1;
        let mut dx4 = x4 - x3;
        let mut dy4 = y4 - y3;
        let p1eqp2 = within_d2(dx1, dy1, 6.0 * ulp(y2));
        let p3eqp4 = within_d2(dx4, dy4, 6.0 * ulp(y4));
        if p1eqp2 && p3eqp4 {
            return self.get_line_offsets(x1, y1, x4, y4, left, right);
        } else if p1eqp2 {
            dx1 = x3 - x1;
            dy1 = y3 - y1;
        } else if p3eqp4 {
            dx4 = x4 - x2;
            dy4 = y4 - y2;
        }
        let mut dotsq = dx1 * dx4 + dy1 * dy4;
        dotsq *= dotsq;
        let l1sq = dx1 * dx1 + dy1 * dy1;
        let l4sq = dx4 * dx4 + dy4 * dy4;
        if within(dotsq, l1sq * l4sq, 4.0 * ulp(dotsq)) {
            return self.get_line_offsets(x1, y1, x4, y4, left, right);
        }
        let xm = (x1 + x4 + 3.0 * (x2 + x3)) / 8.0;
        let ym = (y1 + y4 + 3.0 * (y2 + y3)) / 8.0;
        let dxm = x3 + x4 - (x1 + x2);
        let dym = y3 + y4 - (y1 + y2);
        let lw = self.line_width2;
        let offset0 = compute_offset(dx1, dy1, lw);
        let offset1 = compute_offset(dxm, dym, lw);
        let offset2 = compute_offset(dx4, dy4, lw);
        let invdet43 = 4.0 / (3.0 * (dx1 * dy4 - dy1 * dx4));
        for (side, out) in [(1.0f64, &mut *left), (-1.0f64, &mut *right)] {
            let (o0x, o0y, o1x, o1y, o2x, o2y) = if side > 0.0 {
                (offset0.0, offset0.1, offset1.0, offset1.1, offset2.0, offset2.1)
            } else {
                (offset0.0, offset0.1, offset1.0, offset1.1, offset2.0, offset2.1)
            };
            let (x1p, y1p, xi, yi, x4p, y4p) = if side > 0.0 {
                (x1 + o0x, y1 + o0y, xm + o1x, ym + o1y, x4 + o2x, y4 + o2y)
            } else {
                (x1 - o0x, y1 - o0y, xm - o1x, ym - o1y, x4 - o2x, y4 - o2y)
            };
            let two_pi_m_p1_m_p4x = 2.0 * xi - (x1p + x4p);
            let two_pi_m_p1_m_p4y = 2.0 * yi - (y1p + y4p);
            let c1 = invdet43 * (dy4 * two_pi_m_p1_m_p4x - dx4 * two_pi_m_p1_m_p4y);
            let c2 = invdet43 * (dx1 * two_pi_m_p1_m_p4y - dy1 * two_pi_m_p1_m_p4x);
            let (x2p, y2p, x3p, y3p);
            if c1 * c2 > 0.0 {
                let (ax2p, ay2p, ax3p, ay3p) = if side > 0.0 {
                    (x2 + o1x, y2 + o1y, x3 + o1x, y3 + o1y)
                } else {
                    (x2 - o1x, y2 - o1y, x3 - o1x, y3 - o1y)
                };
                let m = safe_compute_miter(
                    x1p,
                    y1p,
                    x1p + dx1,
                    y1p + dy1,
                    ax2p,
                    ay2p,
                    ax2p - dxm,
                    ay2p - dym,
                );
                x2p = m.0;
                y2p = m.1;
                let m = safe_compute_miter(
                    x4p,
                    y4p,
                    x4p + dx4,
                    y4p + dy4,
                    ax3p,
                    ay3p,
                    ax3p - dxm,
                    ay3p - dym,
                );
                x3p = m.0;
                y3p = m.1;
            } else {
                x2p = x1p + c1 * dx1;
                y2p = y1p + c1 * dy1;
                x3p = x4p + c2 * dx4;
                y3p = y4p + c2 * dy4;
            }
            *out = [x1p, y1p, x2p, y2p, x3p, y3p, x4p, y4p];
        }
        8
    }

    fn compute_offset_quad(&self, pts: &[f64], off: usize, left: &mut [f64; 8], right: &mut [f64; 8]) -> usize {
        let x1 = pts[off];
        let y1 = pts[off + 1];
        let x2 = pts[off + 2];
        let y2 = pts[off + 3];
        let x3 = pts[off + 4];
        let y3 = pts[off + 5];
        let dx12 = x2 - x1;
        let dy12 = y2 - y1;
        let dx23 = x3 - x2;
        let dy23 = y3 - y2;
        let p1eqp2 = within_d2(dx12, dy12, 6.0 * ulp(y2));
        let p2eqp3 = within_d2(dx23, dy23, 6.0 * ulp(y3));
        if p1eqp2 || p2eqp3 {
            return self.get_line_offsets(x1, y1, x3, y3, left, right);
        }
        let mut dotsq = dx12 * dx23 + dy12 * dy23;
        dotsq *= dotsq;
        let l1sq = dx12 * dx12 + dy12 * dy12;
        let l3sq = dx23 * dx23 + dy23 * dy23;
        if within(dotsq, l1sq * l3sq, 4.0 * ulp(dotsq)) {
            return self.get_line_offsets(x1, y1, x3, y3, left, right);
        }
        let offset0 = compute_offset(dx12, dy12, self.line_width2);
        let offset1 = compute_offset(dx23, dy23, self.line_width2);
        let x1p = x1 + offset0.0;
        let y1p = y1 + offset0.1;
        let x3p = x3 + offset1.0;
        let y3p = y3 + offset1.1;
        let m = safe_compute_miter(
            x1p,
            y1p,
            x1p + dx12,
            y1p + dy12,
            x3p,
            y3p,
            x3p - dx23,
            y3p - dy23,
        );
        left[0] = x1p;
        left[1] = y1p;
        left[2] = m.0;
        left[3] = m.1;
        left[4] = x3p;
        left[5] = y3p;
        let x1p = x1 - offset0.0;
        let y1p = y1 - offset0.1;
        let x3p = x3 - offset1.0;
        let y3p = y3 - offset1.1;
        let m = safe_compute_miter(
            x1p,
            y1p,
            x1p + dx12,
            y1p + dy12,
            x3p,
            y3p,
            x3p - dx23,
            y3p - dy23,
        );
        right[0] = x1p;
        right[1] = y1p;
        right[2] = m.0;
        right[3] = m.1;
        right[4] = x3p;
        right[5] = y3p;
        6
    }

    #[allow(clippy::too_many_arguments)]
    fn get_line_offsets(
        &self,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        left: &mut [f64; 8],
        right: &mut [f64; 8],
    ) -> usize {
        let (mx, my) = compute_offset(x2 - x1, y2 - y1, self.line_width2);
        left[0] = x1 + mx;
        left[1] = y1 + my;
        left[2] = x2 + mx;
        left[3] = y2 + my;
        right[0] = x1 - mx;
        right[1] = y1 - my;
        right[2] = x2 - mx;
        right[3] = y2 - my;
        4
    }

    fn curve_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64) {
        let cx0 = self.cx0;
        let cy0 = self.cy0;
        let mut dxs = x1 - cx0;
        let mut dys = y1 - cy0;
        let mut dxf = x3 - x2;
        let mut dyf = y3 - y2;
        if dxs == 0.0 && dys == 0.0 {
            dxs = x2 - cx0;
            dys = y2 - cy0;
            if dxs == 0.0 && dys == 0.0 {
                dxs = x3 - cx0;
                dys = y3 - cy0;
            }
        }
        if dxf == 0.0 && dyf == 0.0 {
            dxf = x3 - x1;
            dyf = y3 - y1;
            if dxf == 0.0 && dyf == 0.0 {
                dxf = x3 - cx0;
                dyf = y3 - cy0;
            }
        }
        if dxs == 0.0 && dys == 0.0 {
            self.line_to(cx0, cy0);
            return;
        }
        if dxs.abs() < 0.1 && dys.abs() < 0.1 {
            let len = (dxs * dxs + dys * dys).sqrt();
            dxs /= len;
            dys /= len;
        }
        if dxf.abs() < 0.1 && dyf.abs() < 0.1 {
            let len = (dxf * dxf + dyf * dyf).sqrt();
            dxf /= len;
            dyf /= len;
        }
        let o = compute_offset(dxs, dys, self.line_width2);
        let (cdx, cdy, cmx, cmy) = (self.cdx, self.cdy, self.cmx, self.cmy);
        self.draw_join(cdx, cdy, cx0, cy0, dxs, dys, cmx, cmy, o.0, o.1);
        // monotonizer.curve
        let mut mid = self.middle;
        mid[0] = cx0;
        mid[1] = cy0;
        mid[2] = x1;
        mid[3] = y1;
        mid[4] = x2;
        mid[5] = y2;
        mid[6] = x3;
        mid[7] = y3;
        let mut ts = self.subdiv_ts;
        let n_splits = find_subdiv_points(&mut self.curve, &mid, &mut ts, 8, self.lw2);
        let mut prev_t = 0.0;
        let mut off = 0;
        for &t in ts.iter().take(n_splits) {
            subdivide_cubic_at((t - prev_t) / (1.0 - prev_t), &mut mid, off, off, off + 6);
            prev_t = t;
            off += 6;
        }
        let mut l = [0.0f64; 8];
        let mut r = [0.0f64; 8];
        let mut kind = 0;
        let mut off = 0;
        for _ in 0..=n_splits {
            kind = self.compute_offset_cubic(&mid, off, &mut l, &mut r);
            self.emit_line_to(l[0], l[1]);
            match kind {
                8 => {
                    self.emit_curve_to(l[2], l[3], l[4], l[5], l[6], l[7]);
                    self.reverse.push(Rev::Cubic(r[0], r[1], r[2], r[3], r[4], r[5]));
                }
                4 => {
                    self.emit_line_to(l[2], l[3]);
                    self.emit_line_to_rev(r[0], r[1]);
                }
                _ => {}
            }
            self.emit_line_to_rev(r[kind - 2], r[kind - 1]);
            off += 6;
        }
        self.prev = DRAWING_OP_TO;
        self.cx0 = x3;
        self.cy0 = y3;
        self.cdx = dxf;
        self.cdy = dyf;
        self.cmx = (l[kind - 2] - r[kind - 2]) / 2.0;
        self.cmy = (l[kind - 1] - r[kind - 1]) / 2.0;
    }

    fn quad_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) {
        let cx0 = self.cx0;
        let cy0 = self.cy0;
        let mut dxs = x1 - cx0;
        let mut dys = y1 - cy0;
        let mut dxf = x2 - x1;
        let mut dyf = y2 - y1;
        if (dxs == 0.0 && dys == 0.0) || (dxf == 0.0 && dyf == 0.0) {
            dxs = x2 - cx0;
            dxf = dxs;
            dys = y2 - cy0;
            dyf = dys;
        }
        if dxs == 0.0 && dys == 0.0 {
            self.line_to(cx0, cy0);
            return;
        }
        if dxs.abs() < 0.1 && dys.abs() < 0.1 {
            let len = (dxs * dxs + dys * dys).sqrt();
            dxs /= len;
            dys /= len;
        }
        if dxf.abs() < 0.1 && dyf.abs() < 0.1 {
            let len = (dxf * dxf + dyf * dyf).sqrt();
            dxf /= len;
            dyf /= len;
        }
        let o = compute_offset(dxs, dys, self.line_width2);
        let (cdx, cdy, cmx, cmy) = (self.cdx, self.cdy, self.cmx, self.cmy);
        self.draw_join(cdx, cdy, cx0, cy0, dxs, dys, cmx, cmy, o.0, o.1);
        let mut mid = self.middle;
        mid[0] = cx0;
        mid[1] = cy0;
        mid[2] = x1;
        mid[3] = y1;
        mid[4] = x2;
        mid[5] = y2;
        let mut ts = self.subdiv_ts;
        let n_splits = find_subdiv_points(&mut self.curve, &mid, &mut ts, 6, self.lw2);
        let mut prev_t = 0.0;
        let mut off = 0;
        for &t in ts.iter().take(n_splits) {
            subdivide_quad_at((t - prev_t) / (1.0 - prev_t), &mut mid, off, off, off + 4);
            prev_t = t;
            off += 4;
        }
        let mut l = [0.0f64; 8];
        let mut r = [0.0f64; 8];
        let mut kind = 0;
        let mut off = 0;
        for _ in 0..=n_splits {
            kind = self.compute_offset_quad(&mid, off, &mut l, &mut r);
            self.emit_line_to(l[0], l[1]);
            match kind {
                6 => {
                    self.emit_quad_to(l[2], l[3], l[4], l[5]);
                    self.reverse.push(Rev::Quad(r[0], r[1], r[2], r[3]));
                }
                4 => {
                    self.emit_line_to(l[2], l[3]);
                    self.emit_line_to_rev(r[0], r[1]);
                }
                _ => {}
            }
            self.emit_line_to_rev(r[kind - 2], r[kind - 1]);
            off += 4;
        }
        self.prev = DRAWING_OP_TO;
        self.cx0 = x2;
        self.cy0 = y2;
        self.cdx = dxf;
        self.cdy = dyf;
        self.cmx = (l[kind - 2] - r[kind - 2]) / 2.0;
        self.cmy = (l[kind - 1] - r[kind - 1]) / 2.0;
    }
}

/// `new BasicStroke(width, cap, join, miterLimit).createStrokedShape(src)`
/// for a shape given by its (double) path segments. The result is a
/// `Path2D.Double` with the non-zero winding rule.
pub fn create_stroked_shape(
    src: &[Segment],
    width: f32,
    cap: i32,
    join: i32,
    miter_limit: f32,
) -> Path2D {
    let mut s = Stroker::new(width as f64, cap, join, miter_limit as f64);
    let upper = f32::MAX as f64 / 2.0;
    let lower = -upper;
    let ok = |x: f64, y: f64| x < upper && x > lower && y < upper && y > lower;
    let mut subpath_started = false;
    for seg in src {
        let c = seg.coords;
        match seg.kind {
            SEG_MOVETO => {
                if ok(c[0], c[1]) {
                    s.move_to(c[0], c[1]);
                    subpath_started = true;
                }
            }
            SEG_LINETO => {
                if ok(c[0], c[1]) {
                    if subpath_started {
                        s.line_to(c[0], c[1]);
                    } else {
                        s.move_to(c[0], c[1]);
                        subpath_started = true;
                    }
                }
            }
            SEG_QUADTO => {
                if ok(c[2], c[3]) {
                    if subpath_started {
                        if ok(c[0], c[1]) {
                            s.quad_to(c[0], c[1], c[2], c[3]);
                        } else {
                            s.line_to(c[2], c[3]);
                        }
                    } else {
                        s.move_to(c[2], c[3]);
                        subpath_started = true;
                    }
                }
            }
            SEG_CUBICTO => {
                if ok(c[4], c[5]) {
                    if subpath_started {
                        if ok(c[0], c[1]) && ok(c[2], c[3]) {
                            s.curve_to(c[0], c[1], c[2], c[3], c[4], c[5]);
                        } else {
                            s.line_to(c[4], c[5]);
                        }
                    } else {
                        s.move_to(c[4], c[5]);
                        subpath_started = true;
                    }
                }
            }
            SEG_CLOSE => {
                if subpath_started {
                    s.close_path();
                }
            }
            _ => {}
        }
    }
    s.path_done();
    s.out
}

#[allow(dead_code)]
const _UNUSED: (i32, i32) = (CAP_BUTT, JOIN_BEVEL);
