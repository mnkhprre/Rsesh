//! Port of OpenJDK `sun.awt.geom.Curve`, `Order0`, `Order1`, `Order2` and
//! `Order3`: the monotonic (in y) curve pieces [`super::Area`] is built from.
//!
//! The arithmetic is kept operation for operation, so that the results are
//! the same doubles as Java's. `Order3`'s `TforY` cache is left out: it only
//! returns what the computation would return again.

use super::java_math as sm;
use std::rc::Rc;

pub const INCREASING: i32 = 1;
pub const DECREASING: i32 = -1;

/// `PathIterator` segment types.
pub const SEG_MOVETO: i32 = 0;
pub const SEG_LINETO: i32 = 1;
pub const SEG_QUADTO: i32 = 2;
pub const SEG_CUBICTO: i32 = 3;
pub const SEG_CLOSE: i32 = 4;

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Order0 {
        x: f64,
        y: f64,
    },
    Order1 {
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        xmin: f64,
        xmax: f64,
    },
    Order2 {
        x0: f64,
        y0: f64,
        cx0: f64,
        cy0: f64,
        x1: f64,
        y1: f64,
        xmin: f64,
        xmax: f64,
        xc: [f64; 3],
        yc: [f64; 3],
    },
    Order3 {
        x0: f64,
        y0: f64,
        cx0: f64,
        cy0: f64,
        cx1: f64,
        cy1: f64,
        x1: f64,
        y1: f64,
        xmin: f64,
        xmax: f64,
        xc: [f64; 4],
        yc: [f64; 4],
    },
}

/// A curve. Shared through `Rc`: Java compares curves by identity
/// (`CurveLink.absorb`), which `Rc::ptr_eq` stands for.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    pub direction: i32,
    pub kind: Kind,
}

pub type CurveRef = Rc<Curve>;

fn jmin(a: f64, b: f64) -> f64 {
    // Math.min: NaN if either is NaN; -0.0 < 0.0.
    if a.is_nan() {
        return a;
    }
    if b.is_nan() {
        return b;
    }
    if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() {
            return a;
        }
        return b;
    }
    if a <= b {
        a
    } else {
        b
    }
}

fn jmax(a: f64, b: f64) -> f64 {
    if a.is_nan() {
        return a;
    }
    if b.is_nan() {
        return b;
    }
    if a == 0.0 && b == 0.0 {
        if a.is_sign_positive() {
            return a;
        }
        return b;
    }
    if a >= b {
        a
    } else {
        b
    }
}

pub(crate) fn java_min(a: f64, b: f64) -> f64 {
    jmin(a, b)
}

pub(crate) fn java_max(a: f64, b: f64) -> f64 {
    jmax(a, b)
}

/// `QuadCurve2D.solveQuadratic(eqn, res)`; the roots are returned.
/// `None` stands for Java's `-1` (degenerate constant).
pub fn solve_quadratic(eqn: [f64; 3]) -> Option<Vec<f64>> {
    let a = eqn[2];
    let b = eqn[1];
    let c = eqn[0];
    let mut res = Vec::with_capacity(2);
    if a == 0.0 {
        if b == 0.0 {
            return None;
        }
        res.push(-c / b);
    } else {
        let mut d = b * b - 4.0 * a * c;
        if d < 0.0 {
            return Some(res);
        }
        d = d.sqrt();
        if b < 0.0 {
            d = -d;
        }
        let q = (b + d) / -2.0;
        res.push(q / a);
        if q != 0.0 {
            res.push(c / q);
        }
    }
    Some(res)
}

impl Curve {
    pub fn order0(x: f64, y: f64) -> Curve {
        Curve {
            direction: INCREASING,
            kind: Kind::Order0 { x, y },
        }
    }

    pub fn order1(x0: f64, y0: f64, x1: f64, y1: f64, direction: i32) -> Curve {
        let (xmin, xmax) = if x0 < x1 { (x0, x1) } else { (x1, x0) };
        Curve {
            direction,
            kind: Kind::Order1 {
                x0,
                y0,
                x1,
                y1,
                xmin,
                xmax,
            },
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn order2(
        x0: f64,
        y0: f64,
        cx0: f64,
        cy0: f64,
        x1: f64,
        y1: f64,
        direction: i32,
    ) -> Curve {
        let mut cy0 = cy0;
        if cy0 < y0 {
            cy0 = y0;
        } else if cy0 > y1 {
            cy0 = y1;
        }
        let xmin = jmin(jmin(x0, x1), cx0);
        let xmax = jmax(jmax(x0, x1), cx0);
        let xc = [x0, cx0 + cx0 - x0 - x0, x0 - cx0 - cx0 + x1];
        let yc = [y0, cy0 + cy0 - y0 - y0, y0 - cy0 - cy0 + y1];
        Curve {
            direction,
            kind: Kind::Order2 {
                x0,
                y0,
                cx0,
                cy0,
                x1,
                y1,
                xmin,
                xmax,
                xc,
                yc,
            },
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn order3(
        x0: f64,
        y0: f64,
        cx0: f64,
        cy0: f64,
        cx1: f64,
        cy1: f64,
        x1: f64,
        y1: f64,
        direction: i32,
    ) -> Curve {
        let mut cy0 = cy0;
        let mut cy1 = cy1;
        if cy0 < y0 {
            cy0 = y0;
        }
        if cy1 > y1 {
            cy1 = y1;
        }
        let xmin = jmin(jmin(x0, x1), jmin(cx0, cx1));
        let xmax = jmax(jmax(x0, x1), jmax(cx0, cx1));
        let xc = [
            x0,
            (cx0 - x0) * 3.0,
            (cx1 - cx0 - cx0 + x0) * 3.0,
            x1 - (cx1 - cx0) * 3.0 - x0,
        ];
        let yc = [
            y0,
            (cy0 - y0) * 3.0,
            (cy1 - cy0 - cy0 + y0) * 3.0,
            y1 - (cy1 - cy0) * 3.0 - y0,
        ];
        Curve {
            direction,
            kind: Kind::Order3 {
                x0,
                y0,
                cx0,
                cy0,
                cx1,
                cy1,
                x1,
                y1,
                xmin,
                xmax,
                xc,
                yc,
            },
        }
    }

    // ---------- Curve static insertion ----------

    pub fn insert_move(curves: &mut Vec<CurveRef>, x: f64, y: f64) {
        curves.push(Rc::new(Curve::order0(x, y)));
    }

    pub fn insert_line(curves: &mut Vec<CurveRef>, x0: f64, y0: f64, x1: f64, y1: f64) {
        if y0 < y1 {
            curves.push(Rc::new(Curve::order1(x0, y0, x1, y1, INCREASING)));
        } else if y0 > y1 {
            curves.push(Rc::new(Curve::order1(x1, y1, x0, y0, DECREASING)));
        }
    }

    pub fn insert_quad(curves: &mut Vec<CurveRef>, x0: f64, y0: f64, coords: &mut [f64; 23]) {
        let y1 = coords[3];
        if y0 > y1 {
            order2_insert(
                curves, coords, coords[2], y1, coords[0], coords[1], x0, y0, DECREASING,
            );
        } else if y0 == y1 && y0 == coords[1] {
        } else {
            order2_insert(
                curves, coords, x0, y0, coords[0], coords[1], coords[2], y1, INCREASING,
            );
        }
    }

    pub fn insert_cubic(curves: &mut Vec<CurveRef>, x0: f64, y0: f64, coords: &mut [f64; 23]) {
        let y1 = coords[5];
        if y0 > y1 {
            order3_insert(
                curves, coords, coords[4], y1, coords[2], coords[3], coords[0], coords[1], x0,
                y0, DECREASING,
            );
        } else if y0 == y1 && y0 == coords[1] && y0 == coords[3] {
        } else {
            order3_insert(
                curves, coords, x0, y0, coords[0], coords[1], coords[2], coords[3], coords[4],
                y1, INCREASING,
            );
        }
    }

    // ---------- accessors ----------

    pub fn order(&self) -> i32 {
        match self.kind {
            Kind::Order0 { .. } => 0,
            Kind::Order1 { .. } => 1,
            Kind::Order2 { .. } => 2,
            Kind::Order3 { .. } => 3,
        }
    }

    pub fn x_top(&self) -> f64 {
        match self.kind {
            Kind::Order0 { x, .. } => x,
            Kind::Order1 { x0, .. } | Kind::Order2 { x0, .. } | Kind::Order3 { x0, .. } => x0,
        }
    }

    pub fn y_top(&self) -> f64 {
        match self.kind {
            Kind::Order0 { y, .. } => y,
            Kind::Order1 { y0, .. } | Kind::Order2 { y0, .. } | Kind::Order3 { y0, .. } => y0,
        }
    }

    pub fn x_bot(&self) -> f64 {
        match self.kind {
            Kind::Order0 { x, .. } => x,
            Kind::Order1 { x1, .. } | Kind::Order2 { x1, .. } | Kind::Order3 { x1, .. } => x1,
        }
    }

    pub fn y_bot(&self) -> f64 {
        match self.kind {
            Kind::Order0 { y, .. } => y,
            Kind::Order1 { y1, .. } | Kind::Order2 { y1, .. } | Kind::Order3 { y1, .. } => y1,
        }
    }

    pub fn x_min(&self) -> f64 {
        match self.kind {
            Kind::Order0 { x, .. } => x,
            Kind::Order1 { xmin, .. } | Kind::Order2 { xmin, .. } | Kind::Order3 { xmin, .. } => {
                xmin
            }
        }
    }

    pub fn x_max(&self) -> f64 {
        match self.kind {
            Kind::Order0 { x, .. } => x,
            Kind::Order1 { xmax, .. } | Kind::Order2 { xmax, .. } | Kind::Order3 { xmax, .. } => {
                xmax
            }
        }
    }

    pub fn x0(&self) -> f64 {
        if let Kind::Order0 { x, .. } = self.kind {
            return x;
        }
        if self.direction == INCREASING {
            self.x_top()
        } else {
            self.x_bot()
        }
    }

    pub fn y0(&self) -> f64 {
        if let Kind::Order0 { y, .. } = self.kind {
            return y;
        }
        if self.direction == INCREASING {
            self.y_top()
        } else {
            self.y_bot()
        }
    }

    pub fn x1(&self) -> f64 {
        if let Kind::Order0 { x, .. } = self.kind {
            return x;
        }
        if self.direction == DECREASING {
            self.x_top()
        } else {
            self.x_bot()
        }
    }

    pub fn y1(&self) -> f64 {
        if let Kind::Order0 { y, .. } = self.kind {
            return y;
        }
        if self.direction == DECREASING {
            self.y_top()
        } else {
            self.y_bot()
        }
    }

    // ---------- evaluation ----------

    #[allow(non_snake_case)]
    pub fn XforY(&self, y: f64) -> f64 {
        match self.kind {
            // Sic: Java's Order0.XforY returns y.
            Kind::Order0 { .. } => y,
            Kind::Order1 { x0, y0, x1, y1, .. } => {
                if x0 == x1 || y <= y0 {
                    return x0;
                }
                if y >= y1 {
                    return x1;
                }
                x0 + (y - y0) * (x1 - x0) / (y1 - y0)
            }
            Kind::Order2 { x0, y0, x1, y1, .. } | Kind::Order3 { x0, y0, x1, y1, .. } => {
                if y <= y0 {
                    return x0;
                }
                if y >= y1 {
                    return x1;
                }
                self.XforT(self.TforY(y))
            }
        }
    }

    #[allow(non_snake_case)]
    pub fn TforY(&self, y: f64) -> f64 {
        match self.kind {
            Kind::Order0 { .. } => 0.0,
            Kind::Order1 { y0, y1, .. } => {
                if y <= y0 {
                    return 0.0;
                }
                if y >= y1 {
                    return 1.0;
                }
                (y - y0) / (y1 - y0)
            }
            Kind::Order2 { y0, y1, yc, .. } => {
                if y <= y0 {
                    return 0.0;
                }
                if y >= y1 {
                    return 1.0;
                }
                order2_t_for_y(y, yc[0], yc[1], yc[2])
            }
            Kind::Order3 { y0, y1, yc, .. } => {
                if y <= y0 {
                    return 0.0;
                }
                if y >= y1 {
                    return 1.0;
                }
                self.order3_t_for_y(y, yc)
            }
        }
    }

    #[allow(non_snake_case)]
    pub fn XforT(&self, t: f64) -> f64 {
        match self.kind {
            Kind::Order0 { x, .. } => x,
            Kind::Order1 { x0, x1, .. } => x0 + t * (x1 - x0),
            Kind::Order2 { xc, .. } => (xc[2] * t + xc[1]) * t + xc[0],
            Kind::Order3 { xc, .. } => (((xc[3] * t) + xc[2]) * t + xc[1]) * t + xc[0],
        }
    }

    #[allow(non_snake_case)]
    pub fn YforT(&self, t: f64) -> f64 {
        match self.kind {
            Kind::Order0 { y, .. } => y,
            Kind::Order1 { y0, y1, .. } => y0 + t * (y1 - y0),
            Kind::Order2 { yc, .. } => (yc[2] * t + yc[1]) * t + yc[0],
            Kind::Order3 { yc, .. } => (((yc[3] * t) + yc[2]) * t + yc[1]) * t + yc[0],
        }
    }

    #[allow(non_snake_case)]
    pub fn dYforT(&self, t: f64, deriv: i32) -> f64 {
        match self.kind {
            Kind::Order0 { .. } => 0.0,
            Kind::Order1 { y0, y1, .. } => match deriv {
                0 => y0 + t * (y1 - y0),
                1 => y1 - y0,
                _ => 0.0,
            },
            Kind::Order2 { yc, .. } => match deriv {
                0 => (yc[2] * t + yc[1]) * t + yc[0],
                1 => 2.0 * yc[2] * t + yc[1],
                2 => 2.0 * yc[2],
                _ => 0.0,
            },
            Kind::Order3 { yc, .. } => match deriv {
                0 => (((yc[3] * t) + yc[2]) * t + yc[1]) * t + yc[0],
                1 => ((3.0 * yc[3] * t) + 2.0 * yc[2]) * t + yc[1],
                2 => (6.0 * yc[3] * t) + 2.0 * yc[2],
                3 => 6.0 * yc[3],
                _ => 0.0,
            },
        }
    }

    pub fn next_vertical(&self, t0: f64, t1: f64) -> f64 {
        match self.kind {
            Kind::Order0 { .. } | Kind::Order1 { .. } => t1,
            Kind::Order2 { xc, .. } => {
                let t = -xc[1] / (2.0 * xc[2]);
                if t > t0 && t < t1 {
                    return t;
                }
                t1
            }
            Kind::Order3 { xc, .. } => {
                let mut t1 = t1;
                if let Some(roots) = solve_quadratic([xc[1], 2.0 * xc[2], 3.0 * xc[3]]) {
                    for r in roots {
                        if r > t0 && r < t1 {
                            t1 = r;
                        }
                    }
                }
                t1
            }
        }
    }

    // ---------- sub-curves ----------

    pub fn with_direction(self_rc: &CurveRef, direction: i32) -> CurveRef {
        if self_rc.direction == direction {
            self_rc.clone()
        } else {
            Rc::new(self_rc.reversed())
        }
    }

    pub fn reversed(&self) -> Curve {
        match self.kind {
            Kind::Order0 { .. } => self.clone(),
            Kind::Order1 { x0, y0, x1, y1, .. } => Curve::order1(x0, y0, x1, y1, -self.direction),
            Kind::Order2 {
                x0,
                y0,
                cx0,
                cy0,
                x1,
                y1,
                ..
            } => Curve::order2(x0, y0, cx0, cy0, x1, y1, -self.direction),
            Kind::Order3 {
                x0,
                y0,
                cx0,
                cy0,
                cx1,
                cy1,
                x1,
                y1,
                ..
            } => Curve::order3(x0, y0, cx0, cy0, cx1, cy1, x1, y1, -self.direction),
        }
    }

    pub fn sub_curve(self_rc: &CurveRef, ystart: f64, yend: f64, dir: i32) -> CurveRef {
        let c = &**self_rc;
        match c.kind {
            // Java returns `this` (same identity, whatever `dir`).
            Kind::Order0 { .. } => self_rc.clone(),
            Kind::Order1 { x0, y0, x1, y1, .. } => {
                if ystart == y0 && yend == y1 {
                    return Curve::with_direction(self_rc, dir);
                }
                if x0 == x1 {
                    return Rc::new(Curve::order1(x0, ystart, x1, yend, dir));
                }
                let num = x0 - x1;
                let denom = y0 - y1;
                let xstart = x0 + (ystart - y0) * num / denom;
                let xend = x0 + (yend - y0) * num / denom;
                Rc::new(Curve::order1(xstart, ystart, xend, yend, dir))
            }
            Kind::Order2 {
                x0,
                y0,
                cx0,
                cy0,
                x1,
                y1,
                yc,
                ..
            } => {
                let t0;
                let t1;
                if ystart <= y0 {
                    if yend >= y1 {
                        return Curve::with_direction(self_rc, dir);
                    }
                    t0 = 0.0;
                } else {
                    t0 = order2_t_for_y(ystart, yc[0], yc[1], yc[2]);
                }
                if yend >= y1 {
                    t1 = 1.0;
                } else {
                    t1 = order2_t_for_y(yend, yc[0], yc[1], yc[2]);
                }
                let mut eqn = [0.0f64; 10];
                eqn[0] = x0;
                eqn[1] = y0;
                eqn[2] = cx0;
                eqn[3] = cy0;
                eqn[4] = x1;
                eqn[5] = y1;
                if t1 < 1.0 {
                    order2_split(&mut eqn, 0, t1);
                }
                let i = if t0 <= 0.0 {
                    0
                } else {
                    order2_split(&mut eqn, 0, t0 / t1);
                    4
                };
                Rc::new(Curve::order2(
                    eqn[i],
                    ystart,
                    eqn[i + 2],
                    eqn[i + 3],
                    eqn[i + 4],
                    yend,
                    dir,
                ))
            }
            Kind::Order3 {
                x0,
                y0,
                cx0,
                cy0,
                cx1,
                cy1,
                x1,
                y1,
                ..
            } => {
                if ystart <= y0 && yend >= y1 {
                    return Curve::with_direction(self_rc, dir);
                }
                let mut eqn = [0.0f64; 14];
                let mut t0 = c.TforY(ystart);
                let mut t1 = c.TforY(yend);
                eqn[0] = x0;
                eqn[1] = y0;
                eqn[2] = cx0;
                eqn[3] = cy0;
                eqn[4] = cx1;
                eqn[5] = cy1;
                eqn[6] = x1;
                eqn[7] = y1;
                if t0 > t1 {
                    std::mem::swap(&mut t0, &mut t1);
                }
                if t1 < 1.0 {
                    order3_split(&mut eqn, 0, t1);
                }
                let i = if t0 <= 0.0 {
                    0
                } else {
                    order3_split(&mut eqn, 0, t0 / t1);
                    6
                };
                Rc::new(Curve::order3(
                    eqn[i],
                    ystart,
                    eqn[i + 2],
                    eqn[i + 3],
                    eqn[i + 4],
                    eqn[i + 5],
                    eqn[i + 6],
                    yend,
                    dir,
                ))
            }
        }
    }

    /// `getSegment`: the segment type and its coordinates.
    pub fn segment(&self, coords: &mut [f64; 6]) -> i32 {
        match self.kind {
            Kind::Order0 { x, y } => {
                coords[0] = x;
                coords[1] = y;
                SEG_MOVETO
            }
            Kind::Order1 { x0, y0, x1, y1, .. } => {
                if self.direction == INCREASING {
                    coords[0] = x1;
                    coords[1] = y1;
                } else {
                    coords[0] = x0;
                    coords[1] = y0;
                }
                SEG_LINETO
            }
            Kind::Order2 {
                x0,
                y0,
                cx0,
                cy0,
                x1,
                y1,
                ..
            } => {
                coords[0] = cx0;
                coords[1] = cy0;
                if self.direction == INCREASING {
                    coords[2] = x1;
                    coords[3] = y1;
                } else {
                    coords[2] = x0;
                    coords[3] = y0;
                }
                SEG_QUADTO
            }
            Kind::Order3 {
                x0,
                y0,
                cx0,
                cy0,
                cx1,
                cy1,
                x1,
                y1,
                ..
            } => {
                if self.direction == INCREASING {
                    coords[0] = cx0;
                    coords[1] = cy0;
                    coords[2] = cx1;
                    coords[3] = cy1;
                    coords[4] = x1;
                    coords[5] = y1;
                } else {
                    coords[0] = cx1;
                    coords[1] = cy1;
                    coords[2] = cx0;
                    coords[3] = cy0;
                    coords[4] = x0;
                    coords[5] = y0;
                }
                SEG_CUBICTO
            }
        }
    }

    // ---------- comparison (Curve.compareTo, Order1.compareTo) ----------

    pub fn compare_to(&self, that: &Curve, yrange: &mut [f64; 2]) -> Result<i32, String> {
        if let (
            Kind::Order1 {
                x0,
                y0,
                x1,
                y1,
                xmin,
                xmax,
            },
            Kind::Order1 {
                x0: cx0,
                y0: cy0,
                x1: cx1,
                y1: cy1,
                xmin: cxmin,
                xmax: cxmax,
            },
        ) = (&self.kind, &that.kind)
        {
            let (x0, y0, x1, y1, xmin, xmax) = (*x0, *y0, *x1, *y1, *xmin, *xmax);
            let (cx0, cy0, cx1, cy1, cxmin, cxmax) = (*cx0, *cy0, *cx1, *cy1, *cxmin, *cxmax);
            if yrange[1] <= yrange[0] {
                return Err("yrange already screwed up...".into());
            }
            yrange[1] = jmin(jmin(yrange[1], y1), cy1);
            if yrange[1] <= yrange[0] {
                return Err(format!("backstepping from {} to {}", yrange[0], yrange[1]));
            }
            if xmax <= cxmin {
                return Ok(if xmin == cxmax { 0 } else { -1 });
            }
            if xmin >= cxmax {
                return Ok(1);
            }
            let dxa = x1 - x0;
            let dya = y1 - y0;
            let dxb = cx1 - cx0;
            let dyb = cy1 - cy0;
            let denom = dxb * dya - dxa * dyb;
            let y;
            if denom != 0.0 {
                let num = (x0 - cx0) * dya * dyb - y0 * dxa * dyb + cy0 * dxb * dya;
                let yy = num / denom;
                if yy <= yrange[0] {
                    y = jmin(y1, cy1);
                } else {
                    if yy < yrange[1] {
                        yrange[1] = yy;
                    }
                    y = jmax(y0, cy0);
                }
            } else {
                y = jmax(y0, cy0);
            }
            return Ok(orderof(self.XforY(y), that.XforY(y)));
        }
        self.compare_to_generic(that, yrange)
    }

    fn compare_to_generic(&self, that: &Curve, yrange: &mut [f64; 2]) -> Result<i32, String> {
        let y0 = yrange[0];
        let mut y1 = yrange[1];
        y1 = jmin(jmin(y1, self.y_bot()), that.y_bot());
        if y1 <= yrange[0] {
            return Err(format!("backstepping from {} to {}", yrange[0], y1));
        }
        yrange[1] = y1;
        if self.x_max() <= that.x_min() {
            if self.x_min() == that.x_max() {
                return Ok(0);
            }
            return Ok(-1);
        }
        if self.x_min() >= that.x_max() {
            return Ok(1);
        }
        let mut s0 = self.TforY(y0);
        let mut ys0 = self.YforT(s0);
        if ys0 < y0 {
            s0 = self.refine_t_for_y(s0, y0);
            ys0 = self.YforT(s0);
        }
        let mut s1 = self.TforY(y1);
        if self.YforT(s1) < y0 {
            s1 = self.refine_t_for_y(s1, y0);
        }
        let mut t0 = that.TforY(y0);
        let mut yt0 = that.YforT(t0);
        if yt0 < y0 {
            t0 = that.refine_t_for_y(t0, y0);
            yt0 = that.YforT(t0);
        }
        let mut t1 = that.TforY(y1);
        if that.YforT(t1) < y0 {
            t1 = that.refine_t_for_y(t1, y0);
        }
        let mut xs0 = self.XforT(s0);
        let mut xt0 = that.XforT(t0);
        let scale = jmax(y0.abs(), y1.abs());
        let ymin = jmax(scale * 1E-14, 1E-300);
        if fairly_close(xs0, xt0) {
            let mut bump = ymin;
            let maxbump = jmin(ymin * 1E13, (y1 - y0) * 0.1);
            let mut y = y0 + bump;
            if !y1.is_finite() {
                return Ok(0);
            }
            while y <= y1 {
                if fairly_close(self.XforY(y), that.XforY(y)) {
                    bump *= 2.0;
                    if bump > maxbump {
                        bump = maxbump;
                    }
                } else {
                    y -= bump;
                    loop {
                        bump /= 2.0;
                        let newy = y + bump;
                        if newy <= y {
                            break;
                        }
                        if fairly_close(self.XforY(newy), that.XforY(newy)) {
                            y = newy;
                        }
                    }
                    break;
                }
                y += bump;
            }
            if y > y0 {
                if y < y1 {
                    yrange[1] = y;
                }
                return Ok(0);
            }
        }
        while s0 < s1 && t0 < t1 {
            let sh = self.next_vertical(s0, s1);
            let xsh = self.XforT(sh);
            let ysh = self.YforT(sh);
            let th = that.next_vertical(t0, t1);
            let xth = that.XforT(th);
            let yth = that.YforT(th);
            match self.find_intersect(
                that, yrange, ymin, 0, 0, s0, xs0, ys0, sh, xsh, ysh, t0, xt0, yt0, th, xth, yth,
            ) {
                Ok(true) => break,
                Ok(false) => {}
                // Java catches the Throwable and returns 0.
                Err(_) => return Ok(0),
            }
            if ysh < yth {
                if ysh > yrange[0] {
                    if ysh < yrange[1] {
                        yrange[1] = ysh;
                    }
                    break;
                }
                s0 = sh;
                xs0 = xsh;
                ys0 = ysh;
            } else {
                if yth > yrange[0] {
                    if yth < yrange[1] {
                        yrange[1] = yth;
                    }
                    break;
                }
                t0 = th;
                xt0 = xth;
                yt0 = yth;
            }
        }
        let ymid = (yrange[0] + yrange[1]) / 2.0;
        Ok(orderof(self.XforY(ymid), that.XforY(ymid)))
    }

    #[allow(clippy::too_many_arguments)]
    fn find_intersect(
        &self,
        that: &Curve,
        yrange: &mut [f64; 2],
        ymin: f64,
        slevel: i32,
        tlevel: i32,
        s0: f64,
        xs0: f64,
        ys0: f64,
        s1: f64,
        xs1: f64,
        ys1: f64,
        t0: f64,
        xt0: f64,
        yt0: f64,
        t1: f64,
        xt1: f64,
        yt1: f64,
    ) -> Result<bool, String> {
        const TMIN: f64 = 1E-3;
        if ys0 > yt1 || yt0 > ys1 {
            return Ok(false);
        }
        if jmin(xs0, xs1) > jmax(xt0, xt1) || jmax(xs0, xs1) < jmin(xt0, xt1) {
            return Ok(false);
        }
        if s1 - s0 > TMIN {
            let s = (s0 + s1) / 2.0;
            let xs = self.XforT(s);
            let ys = self.YforT(s);
            if s == s0 || s == s1 {
                return Err("no s progress!".into());
            }
            if t1 - t0 > TMIN {
                let t = (t0 + t1) / 2.0;
                let xt = that.XforT(t);
                let yt = that.YforT(t);
                if t == t0 || t == t1 {
                    return Err("no t progress!".into());
                }
                if ys >= yt0
                    && yt >= ys0
                    && self.find_intersect(
                        that, yrange, ymin, slevel + 1, tlevel + 1, s0, xs0, ys0, s, xs, ys, t0,
                        xt0, yt0, t, xt, yt,
                    )?
                {
                    return Ok(true);
                }
                if ys >= yt
                    && self.find_intersect(
                        that, yrange, ymin, slevel + 1, tlevel + 1, s0, xs0, ys0, s, xs, ys, t, xt,
                        yt, t1, xt1, yt1,
                    )?
                {
                    return Ok(true);
                }
                if yt >= ys
                    && self.find_intersect(
                        that, yrange, ymin, slevel + 1, tlevel + 1, s, xs, ys, s1, xs1, ys1, t0,
                        xt0, yt0, t, xt, yt,
                    )?
                {
                    return Ok(true);
                }
                if ys1 >= yt
                    && yt1 >= ys
                    && self.find_intersect(
                        that, yrange, ymin, slevel + 1, tlevel + 1, s, xs, ys, s1, xs1, ys1, t, xt,
                        yt, t1, xt1, yt1,
                    )?
                {
                    return Ok(true);
                }
            } else {
                if ys >= yt0
                    && self.find_intersect(
                        that, yrange, ymin, slevel + 1, tlevel, s0, xs0, ys0, s, xs, ys, t0, xt0,
                        yt0, t1, xt1, yt1,
                    )?
                {
                    return Ok(true);
                }
                if yt1 >= ys
                    && self.find_intersect(
                        that, yrange, ymin, slevel + 1, tlevel, s, xs, ys, s1, xs1, ys1, t0, xt0,
                        yt0, t1, xt1, yt1,
                    )?
                {
                    return Ok(true);
                }
            }
        } else if t1 - t0 > TMIN {
            let t = (t0 + t1) / 2.0;
            let xt = that.XforT(t);
            let yt = that.YforT(t);
            if t == t0 || t == t1 {
                return Err("no t progress!".into());
            }
            if yt >= ys0
                && self.find_intersect(
                    that, yrange, ymin, slevel, tlevel + 1, s0, xs0, ys0, s1, xs1, ys1, t0, xt0,
                    yt0, t, xt, yt,
                )?
            {
                return Ok(true);
            }
            if ys1 >= yt
                && self.find_intersect(
                    that, yrange, ymin, slevel, tlevel + 1, s0, xs0, ys0, s1, xs1, ys1, t, xt, yt,
                    t1, xt1, yt1,
                )?
            {
                return Ok(true);
            }
        } else {
            let xlk = xs1 - xs0;
            let ylk = ys1 - ys0;
            let xnm = xt1 - xt0;
            let ynm = yt1 - yt0;
            let xmk = xt0 - xs0;
            let ymk = yt0 - ys0;
            let det = xnm * ylk - ynm * xlk;
            if det != 0.0 {
                let detinv = 1.0 / det;
                let mut s = (xnm * ymk - ynm * xmk) * detinv;
                let mut t = (xlk * ymk - ylk * xmk) * detinv;
                if (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t) {
                    s = s0 + s * (s1 - s0);
                    t = t0 + t * (t1 - t0);
                    let y = (self.YforT(s) + that.YforT(t)) / 2.0;
                    if y <= yrange[1] && y > yrange[0] {
                        yrange[1] = y;
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }

    fn refine_t_for_y(&self, t0: f64, y0: f64) -> f64 {
        let mut t0 = t0;
        let mut t1 = 1.0;
        loop {
            let th = (t0 + t1) / 2.0;
            if th == t0 || th == t1 {
                return t1;
            }
            let y = self.YforT(th);
            if y < y0 {
                t0 = th;
            } else if y > y0 {
                t1 = th;
            } else {
                return t1;
            }
        }
    }

    // ---------- Order3.TforY ----------

    fn order3_t_for_y(&self, y: f64, yc: [f64; 4]) -> f64 {
        if yc[3] == 0.0 {
            return order2_t_for_y(y, yc[0], yc[1], yc[2]);
        }
        let a = yc[2] / yc[3];
        let b = yc[1] / yc[3];
        let c = (yc[0] - y) / yc[3];
        let mut q = (a * a - 3.0 * b) / 9.0;
        let mut r = (2.0 * a * a * a - 9.0 * a * b + 27.0 * c) / 54.0;
        let r2 = r * r;
        let q3 = q * q * q;
        let a_3 = a / 3.0;
        let mut t;
        if r2 < q3 {
            let theta = sm::acos(r / q3.sqrt());
            q = -2.0 * q.sqrt();
            t = self.refine(y, q * sm::cos(theta / 3.0) - a_3);
            if t < 0.0 {
                t = self.refine(y, q * sm::cos((theta + std::f64::consts::PI * 2.0) / 3.0) - a_3);
            }
            if t < 0.0 {
                t = self.refine(y, q * sm::cos((theta - std::f64::consts::PI * 2.0) / 3.0) - a_3);
            }
        } else {
            let neg = r < 0.0;
            let s = (r2 - q3).sqrt();
            if neg {
                r = -r;
            }
            let mut aa = sm::pow(r + s, 1.0 / 3.0);
            if !neg {
                aa = -aa;
            }
            let bb = if aa == 0.0 { 0.0 } else { q / aa };
            t = self.refine(y, (aa + bb) - a_3);
        }
        if t < 0.0 {
            let mut t0 = 0.0;
            let mut t1 = 1.0;
            loop {
                t = (t0 + t1) / 2.0;
                if t == t0 || t == t1 {
                    break;
                }
                let yt = self.YforT(t);
                if yt < y {
                    t0 = t;
                } else if yt > y {
                    t1 = t;
                } else {
                    break;
                }
            }
        }
        t
    }

    fn refine(&self, target: f64, t: f64) -> f64 {
        let mut t = t;
        if !(-0.1..=1.1).contains(&t) {
            return -1.0;
        }
        let mut y = self.YforT(t);
        let (mut t0, mut t1) = if y < target { (t, 1.0) } else { (0.0, t) };
        let mut useslope = true;
        while y != target {
            if !useslope {
                let t2 = (t0 + t1) / 2.0;
                if t2 == t0 || t2 == t1 {
                    break;
                }
                t = t2;
            } else {
                let slope = self.dYforT(t, 1);
                if slope == 0.0 {
                    useslope = false;
                    continue;
                }
                let t2 = t + ((target - y) / slope);
                if t2 == t || t2 <= t0 || t2 >= t1 {
                    useslope = false;
                    continue;
                }
                t = t2;
            }
            y = self.YforT(t);
            if y < target {
                t0 = t;
            } else if y > target {
                t1 = t;
            } else {
                break;
            }
        }
        if t > 1.0 {
            -1.0
        } else {
            t
        }
    }
}

fn orderof(x1: f64, x2: f64) -> i32 {
    if x1 < x2 {
        return -1;
    }
    if x1 > x2 {
        return 1;
    }
    0
}

fn fairly_close(v1: f64, v2: f64) -> bool {
    (v1 - v2).abs() < jmax(v1.abs(), v2.abs()) * 1E-8
}

/// `Order2.TforY(y, c0, c1, c2)`.
fn order2_t_for_y(y: f64, ycoeff0: f64, ycoeff1: f64, ycoeff2: f64) -> f64 {
    let ycoeff0 = ycoeff0 - y;
    if ycoeff2 == 0.0 {
        let root = -ycoeff0 / ycoeff1;
        if (0.0..=1.0).contains(&root) {
            return root;
        }
    } else {
        let mut d = ycoeff1 * ycoeff1 - 4.0 * ycoeff2 * ycoeff0;
        if d >= 0.0 {
            d = d.sqrt();
            if ycoeff1 < 0.0 {
                d = -d;
            }
            let q = (ycoeff1 + d) / -2.0;
            let root = q / ycoeff2;
            if (0.0..=1.0).contains(&root) {
                return root;
            }
            if q != 0.0 {
                let root = ycoeff0 / q;
                if (0.0..=1.0).contains(&root) {
                    return root;
                }
            }
        }
    }
    let y0 = ycoeff0;
    let y1 = ycoeff0 + ycoeff1 + ycoeff2;
    if 0.0 < (y0 + y1) / 2.0 {
        0.0
    } else {
        1.0
    }
}

fn order2_split(coords: &mut [f64], pos: usize, t: f64) {
    let mut x1 = coords[pos + 4];
    let mut y1 = coords[pos + 5];
    coords[pos + 8] = x1;
    coords[pos + 9] = y1;
    let mut cx = coords[pos + 2];
    let mut cy = coords[pos + 3];
    x1 = cx + (x1 - cx) * t;
    y1 = cy + (y1 - cy) * t;
    let mut x0 = coords[pos];
    let mut y0 = coords[pos + 1];
    x0 = x0 + (cx - x0) * t;
    y0 = y0 + (cy - y0) * t;
    cx = x0 + (x1 - x0) * t;
    cy = y0 + (y1 - y0) * t;
    coords[pos + 2] = x0;
    coords[pos + 3] = y0;
    coords[pos + 4] = cx;
    coords[pos + 5] = cy;
    coords[pos + 6] = x1;
    coords[pos + 7] = y1;
}

fn order3_split(coords: &mut [f64], pos: usize, t: f64) {
    let mut x1 = coords[pos + 6];
    let mut y1 = coords[pos + 7];
    coords[pos + 12] = x1;
    coords[pos + 13] = y1;
    let mut cx1 = coords[pos + 4];
    let mut cy1 = coords[pos + 5];
    x1 = cx1 + (x1 - cx1) * t;
    y1 = cy1 + (y1 - cy1) * t;
    let mut x0 = coords[pos];
    let mut y0 = coords[pos + 1];
    let mut cx0 = coords[pos + 2];
    let mut cy0 = coords[pos + 3];
    x0 = x0 + (cx0 - x0) * t;
    y0 = y0 + (cy0 - y0) * t;
    cx0 = cx0 + (cx1 - cx0) * t;
    cy0 = cy0 + (cy1 - cy0) * t;
    cx1 = cx0 + (x1 - cx0) * t;
    cy1 = cy0 + (y1 - cy0) * t;
    cx0 = x0 + (cx0 - x0) * t;
    cy0 = y0 + (cy0 - y0) * t;
    coords[pos + 2] = x0;
    coords[pos + 3] = y0;
    coords[pos + 4] = cx0;
    coords[pos + 5] = cy0;
    coords[pos + 6] = cx0 + (cx1 - cx0) * t;
    coords[pos + 7] = cy0 + (cy1 - cy0) * t;
    coords[pos + 8] = cx1;
    coords[pos + 9] = cy1;
    coords[pos + 10] = x1;
    coords[pos + 11] = y1;
}

#[allow(clippy::too_many_arguments)]
fn order2_insert(
    curves: &mut Vec<CurveRef>,
    tmp: &mut [f64; 23],
    x0: f64,
    y0: f64,
    cx0: f64,
    cy0: f64,
    x1: f64,
    y1: f64,
    direction: i32,
) {
    let numparams = order2_horizontal_params(y0, cy0, y1, tmp);
    if numparams == 0 {
        order2_add_instance(curves, x0, y0, cx0, cy0, x1, y1, direction);
        return;
    }
    let t = tmp[0];
    tmp[0] = x0;
    tmp[1] = y0;
    tmp[2] = cx0;
    tmp[3] = cy0;
    tmp[4] = x1;
    tmp[5] = y1;
    order2_split(tmp, 0, t);
    let i0 = if direction == INCREASING { 0 } else { 4 };
    let i1 = 4 - i0;
    order2_add_instance(
        curves,
        tmp[i0],
        tmp[i0 + 1],
        tmp[i0 + 2],
        tmp[i0 + 3],
        tmp[i0 + 4],
        tmp[i0 + 5],
        direction,
    );
    order2_add_instance(
        curves,
        tmp[i1],
        tmp[i1 + 1],
        tmp[i1 + 2],
        tmp[i1 + 3],
        tmp[i1 + 4],
        tmp[i1 + 5],
        direction,
    );
}

#[allow(clippy::too_many_arguments)]
fn order2_add_instance(
    curves: &mut Vec<CurveRef>,
    x0: f64,
    y0: f64,
    cx0: f64,
    cy0: f64,
    x1: f64,
    y1: f64,
    direction: i32,
) {
    if y0 > y1 {
        curves.push(Rc::new(Curve::order2(x1, y1, cx0, cy0, x0, y0, -direction)));
    } else if y1 > y0 {
        curves.push(Rc::new(Curve::order2(x0, y0, cx0, cy0, x1, y1, direction)));
    }
}

fn order2_horizontal_params(c0: f64, cp: f64, c1: f64, ret: &mut [f64; 23]) -> i32 {
    if c0 <= cp && cp <= c1 {
        return 0;
    }
    let c0 = c0 - cp;
    let c1 = c1 - cp;
    let denom = c0 + c1;
    if denom == 0.0 {
        return 0;
    }
    let t = c0 / denom;
    if t <= 0.0 || t >= 1.0 {
        return 0;
    }
    ret[0] = t;
    1
}

#[allow(clippy::too_many_arguments)]
fn order3_insert(
    curves: &mut Vec<CurveRef>,
    tmp: &mut [f64; 23],
    x0: f64,
    y0: f64,
    cx0: f64,
    cy0: f64,
    cx1: f64,
    cy1: f64,
    x1: f64,
    y1: f64,
    direction: i32,
) {
    let mut numparams = order3_horizontal_params(y0, cy0, cy1, y1, tmp);
    if numparams == 0 {
        order3_add_instance(curves, x0, y0, cx0, cy0, cx1, cy1, x1, y1, direction);
        return;
    }
    tmp[3] = x0;
    tmp[4] = y0;
    tmp[5] = cx0;
    tmp[6] = cy0;
    tmp[7] = cx1;
    tmp[8] = cy1;
    tmp[9] = x1;
    tmp[10] = y1;
    let mut t = tmp[0];
    if numparams > 1 && t > tmp[1] {
        tmp[0] = tmp[1];
        tmp[1] = t;
        t = tmp[0];
    }
    order3_split(tmp, 3, t);
    if numparams > 1 {
        t = (tmp[1] - t) / (1.0 - t);
        order3_split(tmp, 9, t);
    }
    let mut index: i64 = 3;
    if direction == DECREASING {
        index += numparams as i64 * 6;
    }
    while numparams >= 0 {
        let i = index as usize;
        order3_add_instance(
            curves,
            tmp[i],
            tmp[i + 1],
            tmp[i + 2],
            tmp[i + 3],
            tmp[i + 4],
            tmp[i + 5],
            tmp[i + 6],
            tmp[i + 7],
            direction,
        );
        numparams -= 1;
        if direction == INCREASING {
            index += 6;
        } else {
            index -= 6;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn order3_add_instance(
    curves: &mut Vec<CurveRef>,
    x0: f64,
    y0: f64,
    cx0: f64,
    cy0: f64,
    cx1: f64,
    cy1: f64,
    x1: f64,
    y1: f64,
    direction: i32,
) {
    if y0 > y1 {
        curves.push(Rc::new(Curve::order3(
            x1, y1, cx1, cy1, cx0, cy0, x0, y0, -direction,
        )));
    } else if y1 > y0 {
        curves.push(Rc::new(Curve::order3(
            x0, y0, cx0, cy0, cx1, cy1, x1, y1, direction,
        )));
    }
}

fn order3_horizontal_params(c0: f64, cp0: f64, cp1: f64, c1: f64, ret: &mut [f64; 23]) -> i32 {
    if c0 <= cp0 && cp0 <= cp1 && cp1 <= c1 {
        return 0;
    }
    let c1 = c1 - cp1;
    let cp1 = cp1 - cp0;
    let cp0 = cp0 - c0;
    ret[0] = cp0;
    ret[1] = (cp1 - cp0) * 2.0;
    ret[2] = c1 - cp1 - cp1 + cp0;
    let roots = solve_quadratic([ret[0], ret[1], ret[2]]);
    let roots = match roots {
        None => return 0,
        Some(r) => r,
    };
    // Java writes the roots into `ret` itself before filtering them.
    for (i, r) in roots.iter().enumerate() {
        ret[i] = *r;
    }
    let mut j = 0usize;
    for i in 0..roots.len() {
        let t = ret[i];
        if t > 0.0 && t < 1.0 {
            if j < i {
                ret[j] = t;
            }
            j += 1;
        }
    }
    j as i32
}
