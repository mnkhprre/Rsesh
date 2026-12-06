//! Minimal SVG path geometry: parsing, transforming, and exact Bezier bounds.
//! Port of `jsesh-js/packages/core/src/render/path.ts`.

use crate::render::view::Rect;

#[derive(Debug, Clone, PartialEq)]
pub enum PathSegment {
    M(f64, f64),
    L(f64, f64),
    Q(f64, f64, f64, f64),
    C(f64, f64, f64, f64, f64, f64),
    Z,
}

/// 2D affine transform `[a, b, c, d, e, f]`: `x' = a*x + c*y + e`, `y' = b*x + d*y + f`.
pub type Matrix = [f64; 6];

pub const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

pub fn translation(x: f64, y: f64) -> Matrix {
    [1.0, 0.0, 0.0, 1.0, x, y]
}

pub fn scaling(sx: f64, sy: f64) -> Matrix {
    [sx, 0.0, 0.0, sy, 0.0, 0.0]
}

/// Applies `n` first, then `m` (`m.concatenate(n)` in Java2D).
pub fn concatenate(m: Matrix, n: Matrix) -> Matrix {
    [
        m[0] * n[0] + m[2] * n[1],
        m[1] * n[0] + m[3] * n[1],
        m[0] * n[2] + m[2] * n[3],
        m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4],
        m[1] * n[4] + m[3] * n[5] + m[5],
    ]
}

pub fn rotation(degrees: f64) -> Matrix {
    let r = degrees * std::f64::consts::PI / 180.0;
    let cos = r.cos();
    let sin = r.sin();
    [cos, sin, -sin, cos, 0.0, 0.0]
}

/// Parses an SVG path string with absolute `M L Q C Z` commands (exported glyph format).
pub fn parse_path(d: &str) -> Vec<PathSegment> {
    let mut result = Vec::new();
    let bytes = d.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    let mut current_cmd: Option<u8> = None;
    while i < len {
        // Skip whitespace and commas
        while i < len && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= len {
            break;
        }
        if matches!(bytes[i], b'M' | b'L' | b'Q' | b'C' | b'Z' | b'h' | b'v') {
            let cmd = bytes[i];
            i += 1;
            if cmd == b'Z' {
                result.push(PathSegment::Z);
                current_cmd = None;
            } else {
                current_cmd = Some(cmd);
            }
            continue;
        }
        let Some(cmd) = current_cmd else {
            i += 1;
            continue;
        };
        let count = match cmd {
            b'h' | b'v' => 1,
            b'M' | b'L' => 2,
            b'Q' => 4,
            b'C' => 6,
            _ => break,
        };
        let mut nums = [0.0f64; 6];
        let mut ok = true;
        for slot in nums.iter_mut().take(count) {
            while i < len && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
                i += 1;
            }
            let start = i;
            if i < len && (bytes[i] == b'+' || bytes[i] == b'-') {
                i += 1;
            }
            while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            if i < len && (bytes[i] == b'e' || bytes[i] == b'E') {
                i += 1;
                if i < len && (bytes[i] == b'+' || bytes[i] == b'-') {
                    i += 1;
                }
                while i < len && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if i == start {
                ok = false;
                break;
            }
            if let Ok(v) = d[start..i].parse::<f64>() {
                *slot = v;
            } else {
                ok = false;
                break;
            }
        }
        if !ok {
            break;
        }
        let mut cx = 0.0f64;
        let mut cy = 0.0f64;
        if let Some(last) = result.last() {
            match *last {
                PathSegment::M(x, y) | PathSegment::L(x, y) => {
                    cx = x;
                    cy = y;
                }
                PathSegment::Q(_, _, x, y) | PathSegment::C(_, _, _, _, x, y) => {
                    cx = x;
                    cy = y;
                }
                PathSegment::Z => {
                    for seg in result.iter().rev() {
                        if let PathSegment::M(mx, my) = *seg {
                            cx = mx;
                            cy = my;
                            break;
                        }
                    }
                }
            }
        }
        match cmd {
            b'M' => {
                result.push(PathSegment::M(nums[0], nums[1]));
                current_cmd = Some(b'L');
            }
            b'L' => result.push(PathSegment::L(nums[0], nums[1])),
            b'h' => result.push(PathSegment::L(cx + nums[0], cy)),
            b'v' => result.push(PathSegment::L(cx, cy + nums[0])),
            b'Q' => result.push(PathSegment::Q(nums[0], nums[1], nums[2], nums[3])),
            b'C' => result.push(PathSegment::C(
                nums[0], nums[1], nums[2], nums[3], nums[4], nums[5],
            )),
            _ => {}
        }
    }
    result
}

pub fn apply_matrix(m: Matrix, x: f64, y: f64) -> (f64, f64) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

pub fn transform_path(path: &[PathSegment], m: Matrix) -> Vec<PathSegment> {
    path.iter()
        .map(|s| match *s {
            PathSegment::Z => PathSegment::Z,
            PathSegment::M(x, y) => {
                let (nx, ny) = apply_matrix(m, x, y);
                PathSegment::M(nx, ny)
            }
            PathSegment::L(x, y) => {
                let (nx, ny) = apply_matrix(m, x, y);
                PathSegment::L(nx, ny)
            }
            PathSegment::Q(x1, y1, x2, y2) => {
                let (nx1, ny1) = apply_matrix(m, x1, y1);
                let (nx2, ny2) = apply_matrix(m, x2, y2);
                PathSegment::Q(nx1, ny1, nx2, ny2)
            }
            PathSegment::C(x1, y1, x2, y2, x3, y3) => {
                let (nx1, ny1) = apply_matrix(m, x1, y1);
                let (nx2, ny2) = apply_matrix(m, x2, y2);
                let (nx3, ny3) = apply_matrix(m, x3, y3);
                PathSegment::C(nx1, ny1, nx2, ny2, nx3, ny3)
            }
        })
        .collect()
}

pub fn fmt_num(n: f64) -> String {
    let r = (n * 1000.0).round() / 1000.0;
    if r == 0.0 {
        "0".to_string()
    } else if r.fract() == 0.0 {
        format!("{r:.0}")
    } else {
        format!("{r}")
    }
}

pub fn path_to_string(path: &[PathSegment]) -> String {
    let mut out = String::new();
    for s in path {
        match *s {
            PathSegment::Z => out.push('Z'),
            PathSegment::M(x, y) => {
                out.push('M');
                out.push_str(&fmt_num(x));
                out.push(' ');
                out.push_str(&fmt_num(y));
            }
            PathSegment::L(x, y) => {
                out.push('L');
                out.push_str(&fmt_num(x));
                out.push(' ');
                out.push_str(&fmt_num(y));
            }
            PathSegment::Q(x1, y1, x2, y2) => {
                out.push('Q');
                out.push_str(&fmt_num(x1));
                out.push(' ');
                out.push_str(&fmt_num(y1));
                out.push(' ');
                out.push_str(&fmt_num(x2));
                out.push(' ');
                out.push_str(&fmt_num(y2));
            }
            PathSegment::C(x1, y1, x2, y2, x3, y3) => {
                out.push('C');
                out.push_str(&fmt_num(x1));
                out.push(' ');
                out.push_str(&fmt_num(y1));
                out.push(' ');
                out.push_str(&fmt_num(x2));
                out.push(' ');
                out.push_str(&fmt_num(y2));
                out.push(' ');
                out.push_str(&fmt_num(x3));
                out.push(' ');
                out.push_str(&fmt_num(y3));
            }
        }
    }
    out
}

/// Exact bounding box of a path, evaluating quadratic and cubic Bezier extrema.
pub fn path_bounds(path: &[PathSegment]) -> Rect {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    let mut add = |x: f64, y: f64| {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    };

    let mut cx = 0.0;
    let mut cy = 0.0;

    for s in path {
        match *s {
            PathSegment::M(x, y) | PathSegment::L(x, y) => {
                cx = x;
                cy = y;
                add(cx, cy);
            }
            PathSegment::Q(x1, y1, x2, y2) => {
                if let Some(t) = quad_extremum(cx, x1, x2) {
                    let u = 1.0 - t;
                    add(
                        u * u * cx + 2.0 * u * t * x1 + t * t * x2,
                        u * u * cy + 2.0 * u * t * y1 + t * t * y2,
                    );
                }
                if let Some(t) = quad_extremum(cy, y1, y2) {
                    let u = 1.0 - t;
                    add(
                        u * u * cx + 2.0 * u * t * x1 + t * t * x2,
                        u * u * cy + 2.0 * u * t * y1 + t * t * y2,
                    );
                }
                add(x2, y2);
                cx = x2;
                cy = y2;
            }
            PathSegment::C(x1, y1, x2, y2, x3, y3) => {
                for t in cubic_extrema(cx, x1, x2, x3) {
                    add(cubic_at(cx, x1, x2, x3, t), cubic_at(cy, y1, y2, y3, t));
                }
                for t in cubic_extrema(cy, y1, y2, y3) {
                    add(cubic_at(cx, x1, x2, x3, t), cubic_at(cy, y1, y2, y3, t));
                }
                add(x3, y3);
                cx = x3;
                cy = y3;
            }
            PathSegment::Z => {}
        }
    }

    if min_x.is_infinite() {
        Rect::default()
    } else {
        Rect::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }
}

fn quad_extremum(p0: f64, p1: f64, p2: f64) -> Option<f64> {
    let denominator = p0 - 2.0 * p1 + p2;
    if denominator == 0.0 {
        return None;
    }
    let t = (p0 - p1) / denominator;
    (t > 0.0 && t < 1.0).then_some(t)
}

fn cubic_at(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let u = 1.0 - t;
    u * u * u * p0 + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * p3
}

fn cubic_extrema(p0: f64, p1: f64, p2: f64, p3: f64) -> Vec<f64> {
    let a = 3.0 * (-p0 + 3.0 * p1 - 3.0 * p2 + p3);
    let b = 6.0 * (p0 - 2.0 * p1 + p2);
    let c = 3.0 * (p1 - p0);
    let mut roots = Vec::with_capacity(2);
    if a.abs() < 1e-12 {
        if b != 0.0 {
            roots.push(-c / b);
        }
    } else {
        let delta = b * b - 4.0 * a * c;
        if delta >= 0.0 {
            let sq = delta.sqrt();
            roots.push((-b + sq) / (2.0 * a));
            roots.push((-b - sq) / (2.0 * a));
        }
    }
    roots.into_iter().filter(|&t| t > 0.0 && t < 1.0).collect()
}
