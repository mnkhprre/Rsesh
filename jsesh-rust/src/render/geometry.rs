//! Geometry helpers for shape analysis.
//!
//! Uses `i_overlay` boolean operations. This is intentionally separate from
//! rendering; exact Java AWT `Area` normalization is not implied.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;

pub type Point = (f64, f64);
pub type Contour = Vec<Point>;

/// Parse an SVG path (`M L Q C Z`) into flattened closed contours.
///
/// The adaptive tolerance and recursion match the renderer's other SVG curve
/// flattening helpers; it is not a claim of byte-identical Java AWT curve
/// normalization.
pub fn contours_from_path(d: &str) -> Vec<Contour> {
    use crate::render::path::{parse_path, PathSegment};

    let mut result = Vec::new();
    let mut current = Vec::new();
    let mut cur = (0.0, 0.0);
    let mut start = (0.0, 0.0);

    for segment in parse_path(d) {
        match segment {
            PathSegment::M(x, y) => {
                if current.len() >= 2 {
                    result.push(std::mem::take(&mut current));
                } else {
                    current.clear();
                }
                cur = (x, y);
                start = cur;
                current.push(cur);
            }
            PathSegment::L(x, y) => {
                cur = (x, y);
                current.push(cur);
            }
            PathSegment::Q(x1, y1, x2, y2) => {
                flatten_quad(cur, (x1, y1), (x2, y2), 0, &mut current);
                cur = (x2, y2);
            }
            PathSegment::C(x1, y1, x2, y2, x3, y3) => {
                flatten_cubic(cur, (x1, y1), (x2, y2), (x3, y3), 0, &mut current);
                cur = (x3, y3);
            }
            PathSegment::Z => {
                if current.len() >= 2 {
                    result.push(std::mem::take(&mut current));
                } else {
                    current.clear();
                }
                cur = start;
            }
        }
    }
    if current.len() >= 2 {
        result.push(current);
    }
    result
}

fn flatten_quad(p0: Point, p1: Point, p2: Point, depth: u8, out: &mut Vec<Point>) {
    let mx = (p0.0 + p2.0) * 0.5;
    let my = (p0.1 + p2.1) * 0.5;
    let err = (p1.0 - mx).hypot(p1.1 - my);
    if depth >= 9 || err < 0.25 {
        out.push(p2);
        return;
    }
    let q0 = ((p0.0 + p1.0) * 0.5, (p0.1 + p1.1) * 0.5);
    let q1 = ((p1.0 + p2.0) * 0.5, (p1.1 + p2.1) * 0.5);
    let mid = ((q0.0 + q1.0) * 0.5, (q0.1 + q1.1) * 0.5);
    flatten_quad(p0, q0, mid, depth + 1, out);
    flatten_quad(mid, q1, p2, depth + 1, out);
}

fn flatten_cubic(p0: Point, p1: Point, p2: Point, p3: Point, depth: u8, out: &mut Vec<Point>) {
    let dx = p3.0 - p0.0;
    let dy = p3.1 - p0.1;
    let d1 = ((p1.0 - p3.0) * dy - (p1.1 - p3.1) * dx).abs();
    let d2 = ((p2.0 - p3.0) * dy - (p2.1 - p3.1) * dx).abs();
    let len2 = dx * dx + dy * dy;
    let flat = if len2 < 1e-9 {
        (p1.0 - p0.0).hypot(p1.1 - p0.1) + (p2.0 - p0.0).hypot(p2.1 - p0.1) < 0.25
    } else {
        (d1 + d2) * (d1 + d2) < 0.0625 * len2
    };
    if depth >= 9 || flat {
        out.push(p3);
        return;
    }
    let m01 = ((p0.0 + p1.0) * 0.5, (p0.1 + p1.1) * 0.5);
    let m12 = ((p1.0 + p2.0) * 0.5, (p1.1 + p2.1) * 0.5);
    let m23 = ((p2.0 + p3.0) * 0.5, (p2.1 + p3.1) * 0.5);
    let m012 = ((m01.0 + m12.0) * 0.5, (m01.1 + m12.1) * 0.5);
    let m123 = ((m12.0 + m23.0) * 0.5, (m12.1 + m23.1) * 0.5);
    let mid = ((m012.0 + m123.0) * 0.5, (m012.1 + m123.1) * 0.5);
    flatten_cubic(p0, m01, m012, mid, depth + 1, out);
    flatten_cubic(mid, m123, m23, p3, depth + 1, out);
}

/// Are `left` and `right` the same filled region, ignoring contour order,
/// orientation, start-point rotation, and outer/hole listing order?
pub fn contours_equal(left: &[Contour], right: &[Contour], fill_rule: FillRule) -> bool {
    fn overlay_contours(contours: &[Contour]) -> Vec<Vec<[f64; 2]>> {
        contours
            .iter()
            .filter(|contour| contour.len() >= 3)
            .map(|contour| contour.iter().map(|(x, y)| [*x, *y]).collect::<Vec<_>>())
            .collect()
    }
    let left = overlay_contours(left);
    let right = overlay_contours(right);
    left.overlay(&right, OverlayRule::Xor, fill_rule).is_empty()
}

/// Is `rectangle` (x, y, width, height; assumed positive) non-empty after
/// intersecting `contours` under `fill_rule`?
pub fn rect_intersects(
    contours: &[Contour],
    rectangle_x: f64,
    rectangle_y: f64,
    rectangle_width: f64,
    rectangle_height: f64,
    fill_rule: FillRule,
) -> bool {
    if contours.is_empty() || rectangle_width <= 0.0 || rectangle_height <= 0.0 {
        return false;
    }
    let rectangle = vec![vec![
        [rectangle_x, rectangle_y],
        [rectangle_x + rectangle_width, rectangle_y],
        [
            rectangle_x + rectangle_width,
            rectangle_y + rectangle_height,
        ],
        [rectangle_x, rectangle_y + rectangle_height],
    ]];
    let shape = contours
        .iter()
        .filter(|contour| contour.len() >= 3)
        .map(|contour| contour.iter().map(|(x, y)| [*x, *y]).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    if shape.is_empty() {
        return false;
    }
    !rectangle
        .overlay(&shape, OverlayRule::Intersect, fill_rule)
        .is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64, size: f64) -> Contour {
        vec![(x, y), (x + size, y), (x + size, y + size), (x, y + size)]
    }

    #[test]
    fn rect_intersects_detects_overlap_containment_and_holes() {
        let outer = square(0.0, 0.0, 10.0);
        assert!(rect_intersects(
            &[outer.clone()],
            2.0,
            2.0,
            1.0,
            1.0,
            FillRule::NonZero
        ));
        assert!(rect_intersects(
            &[outer.clone()],
            -1.0,
            -1.0,
            2.0,
            2.0,
            FillRule::NonZero
        ));
        assert!(!rect_intersects(
            &[outer.clone()],
            20.0,
            20.0,
            1.0,
            1.0,
            FillRule::NonZero
        ));

        let inner_hole = square(4.0, 4.0, 2.0);
        // With even-odd, a rectangle inside the inner contour isn't inside the
        // filled region when inner contour is a hole.
        let mut inner_reversed = inner_hole.clone();
        inner_reversed.reverse();
        assert!(!rect_intersects(
            &[outer, inner_reversed],
            4.5,
            4.5,
            0.5,
            0.5,
            FillRule::EvenOdd
        ));
    }
}
