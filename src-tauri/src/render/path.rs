//! Minimal SVG path geometry: parsing exported sign paths (`M L Q C Z`),
//! 2D affine transforms, and exact Bezier bounding boxes (`Path2D.getBounds2D`).
//! Faithful Rust port of `jsesh-js/packages/core/src/render/path.ts`.

use crate::render::view::Rect;

#[derive(Debug, Clone, PartialEq)]
pub enum PathSegment {
    MoveTo(f64, f64),
    LineTo(f64, f64),
    QuadTo(f64, f64, f64, f64),
    CubicTo(f64, f64, f64, f64, f64, f64),
    Close,
}

/// 2D affine matrix `[a, b, c, d, e, f]`:
/// `x' = a * x + c * y + e`, `y' = b * x + d * y + f`.
pub type Matrix = [f64; 6];

pub const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

pub fn translation(x: f64, y: f64) -> Matrix {
    [1.0, 0.0, 0.0, 1.0, x, y]
}

pub fn scaling(sx: f64, sy: f64) -> Matrix {
    [sx, 0.0, 0.0, sy, 0.0, 0.0]
}

pub fn rotation(degrees: f64) -> Matrix {
    let r = degrees.to_radians();
    let cos = r.cos();
    let sin = r.sin();
    [cos, sin, -sin, cos, 0.0, 0.0]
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

fn apply_point(m: Matrix, x: f64, y: f64) -> (f64, f64) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

/// Parses an SVG path string with absolute `M L Q C Z` commands.
pub fn parse_path(d: &str) -> Vec<PathSegment> {
    let mut result = Vec::new();
    let bytes = d.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let cmd = bytes[i] as char;
        if !matches!(cmd, 'M' | 'L' | 'Q' | 'C' | 'Z') {
            i += 1;
            continue;
        }
        i += 1;
        if cmd == 'Z' {
            result.push(PathSegment::Close);
            continue;
        }
        let start = i;
        while i < bytes.len() && !matches!(bytes[i] as char, 'M' | 'L' | 'Q' | 'C' | 'Z') {
            i += 1;
        }
        let nums = parse_numbers(&d[start..i]);
        match cmd {
            'M' if nums.len() >= 2 => result.push(PathSegment::MoveTo(nums[0], nums[1])),
            'L' if nums.len() >= 2 => result.push(PathSegment::LineTo(nums[0], nums[1])),
            'Q' if nums.len() >= 4 => {
                result.push(PathSegment::QuadTo(nums[0], nums[1], nums[2], nums[3]))
            }
            'C' if nums.len() >= 6 => result.push(PathSegment::CubicTo(
                nums[0], nums[1], nums[2], nums[3], nums[4], nums[5],
            )),
            _ => {}
        }
    }
    result
}

fn parse_numbers(slice: &str) -> Vec<f64> {
    let mut nums = Vec::new();
    let bytes = slice.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let start = i;
        if bytes[i] == b'-' || bytes[i] == b'+' {
            i += 1;
        }
        let mut seen_dot = false;
        while i < bytes.len() {
            let b = bytes[i];
            if b.is_ascii_digit() {
                i += 1;
            } else if b == b'.' && !seen_dot {
                seen_dot = true;
                i += 1;
            } else if (b == b'e' || b == b'E') && i > start {
                i += 1;
                if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
                    i += 1;
                }
            } else {
                break;
            }
        }
        if i > start {
            if let Ok(val) = slice[start..i].parse::<f64>() {
                nums.push(val);
            }
        } else {
            i += 1;
        }
    }
    nums
}

pub fn transform_path(path: &[PathSegment], m: Matrix) -> Vec<PathSegment> {
    path.iter()
        .map(|seg| match *seg {
            PathSegment::MoveTo(x, y) => {
                let (nx, ny) = apply_point(m, x, y);
                PathSegment::MoveTo(nx, ny)
            }
            PathSegment::LineTo(x, y) => {
                let (nx, ny) = apply_point(m, x, y);
                PathSegment::LineTo(nx, ny)
            }
            PathSegment::QuadTo(x1, y1, x2, y2) => {
                let (nx1, ny1) = apply_point(m, x1, y1);
                let (nx2, ny2) = apply_point(m, x2, y2);
                PathSegment::QuadTo(nx1, ny1, nx2, ny2)
            }
            PathSegment::CubicTo(x1, y1, x2, y2, x3, y3) => {
                let (nx1, ny1) = apply_point(m, x1, y1);
                let (nx2, ny2) = apply_point(m, x2, y2);
                let (nx3, ny3) = apply_point(m, x3, y3);
                PathSegment::CubicTo(nx1, ny1, nx2, ny2, nx3, ny3)
            }
            PathSegment::Close => PathSegment::Close,
        })
        .collect()
}

/// Exact bounding box of a path, including quadratic & cubic Bezier extrema.
pub fn path_bounds(path: &[PathSegment]) -> Rect {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    let mut add = |x: f64, y: f64| {
        if x < min_x {
            min_x = x;
        }
        if y < min_y {
            min_y = y;
        }
        if x > max_x {
            max_x = x;
        }
        if y > max_y {
            max_y = y;
        }
    };

    let mut cx = 0.0;
    let mut cy = 0.0;
    for seg in path {
        match *seg {
            PathSegment::MoveTo(x, y) | PathSegment::LineTo(x, y) => {
                cx = x;
                cy = y;
                add(cx, cy);
            }
            PathSegment::QuadTo(x1, y1, x2, y2) => {
                for t in quad_extrema(cx, x1, x2)
                    .into_iter()
                    .chain(quad_extrema(cy, y1, y2))
                {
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
            PathSegment::CubicTo(x1, y1, x2, y2, x3, y3) => {
                for t in cubic_extrema(cx, x1, x2, x3)
                    .into_iter()
                    .chain(cubic_extrema(cy, y1, y2, y3))
                {
                    add(
                        cubic_at(cx, x1, x2, x3, t),
                        cubic_at(cy, y1, y2, y3, t),
                    );
                }
                add(x3, y3);
                cx = x3;
                cy = y3;
            }
            PathSegment::Close => {}
        }
    }
    if min_x.is_infinite() {
        Rect::default()
    } else {
        Rect::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }
}

fn quad_extrema(p0: f64, p1: f64, p2: f64) -> Option<f64> {
    let denom = p0 - 2.0 * p1 + p2;
    if denom.abs() < 1e-12 {
        return None;
    }
    let t = (p0 - p1) / denom;
    if t > 0.0 && t < 1.0 {
        Some(t)
    } else {
        None
    }
}

fn cubic_at(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let u = 1.0 - t;
    u * u * u * p0 + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * p3
}

fn cubic_extrema(p0: f64, p1: f64, p2: f64, p3: f64) -> Vec<f64> {
    let a = 3.0 * (-p0 + 3.0 * p1 - 3.0 * p2 + p3);
    let b = 6.0 * (p0 - 2.0 * p1 + p2);
    let c = 3.0 * (p1 - p0);
    let mut roots = Vec::new();
    if a.abs() < 1e-12 {
        if b.abs() > 1e-12 {
            let t = -c / b;
            if t > 0.0 && t < 1.0 {
                roots.push(t);
            }
        }
    } else {
        let delta = b * b - 4.0 * a * c;
        if delta >= 0.0 {
            let sq = delta.sqrt();
            let t1 = (-b + sq) / (2.0 * a);
            let t2 = (-b - sq) / (2.0 * a);
            if t1 > 0.0 && t1 < 1.0 {
                roots.push(t1);
            }
            if t2 > 0.0 && t2 < 1.0 {
                roots.push(t2);
            }
        }
    }
    roots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_computes_exact_bounds() {
        let segs = parse_path("M0 0L10 0L10 20L0 20Z");
        let b = path_bounds(&segs);
        assert!((b.width - 10.0).abs() < 1e-9);
        assert!((b.height - 20.0).abs() < 1e-9);

        let rot = transform_path(&segs, rotation(90.0));
        let rb = path_bounds(&rot);
        assert!((rb.width - 20.0).abs() < 1e-6);
        assert!((rb.height - 10.0).abs() < 1e-6);
    }
}
