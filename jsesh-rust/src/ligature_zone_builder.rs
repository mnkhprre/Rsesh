//! Automated ligature-zone construction (port of `jsesh.glyphs.shape.LigatureZoneBuilder`).
//!
//! The rectangle-intersection test uses `i_overlay`, but output is not claimed
//! byte-identical to Java AWT `Area` unless verified case by case.

use crate::glyphs::{HorizontalGravity, LigatureZone, VerticalGravity};
use crate::render::geometry::{rect_intersects, Contour};
use i_overlay::core::fill_rule::FillRule;

const MARGIN: f64 = 1.0;
const MAX_HEIGHT: f64 = 18.0;

#[derive(Debug, Clone)]
pub struct LigatureZoneBuilder {
    sign_width: f64,
    sign_height: f64,
    contours: Vec<Contour>,
    fill_rule: FillRule,
}

impl LigatureZoneBuilder {
    /// Build from already flattened closed contours, sign size, and fill rule.
    pub fn new(
        contours: Vec<Contour>,
        sign_width: f64,
        sign_height: f64,
        fill_rule: FillRule,
    ) -> Self {
        Self {
            sign_width,
            sign_height,
            contours,
            fill_rule,
        }
    }

    /// One of the three ligature areas: left, right, down.
    pub fn get_ligature_area(&self, index: usize) -> Option<LigatureZone> {
        match index {
            0 => self.compute_first_area(),
            1 => self.compute_second_area(),
            2 => self.compute_third_area(),
            _ => None,
        }
    }

    /// Compute the "down" ligature area (usable for `D`, `ns`, ...).
    fn compute_third_area(&self) -> Option<LigatureZone> {
        let sign_height = self.sign_height;
        let sign_width = self.sign_width;

        let outer = Point {
            x: sign_width / 2.0,
            y: sign_height,
        };
        let inner = Point {
            x: sign_width,
            y: 0.0,
        };

        let t = self.find_best_zone_position(outer, inner, -sign_width, sign_height);
        if t > 0.2 {
            let p = compute_position(outer, inner, t);
            let mut zone = LigatureZone {
                x: 0.0,
                y: p.y,
                width: p.x,
                height: MAX_HEIGHT - p.y + 1.0,
                horizontal_gravity: HorizontalGravity::Center,
                vertical_gravity: VerticalGravity::Center,
            };
            zone.vertical_gravity = VerticalGravity::Bottom;
            Some(zone)
        } else {
            // Java attempts a more oblique retry in this branch, but then
            // unconditionally clears `zones[2]`; no output can result. We omit
            // the no-side-effect retry.
            None
        }
    }

    fn compute_first_area(&self) -> Option<LigatureZone> {
        let y = 0.5 * self.sign_height;

        let mut height = self.sign_height / 3.0;
        let mut width = self.sign_width / 2.0;

        let outer = Point { x: -width, y };
        let inner = Point { x: 0.0, y };

        let mut t = self.find_best_zone_position(outer, inner, width, height);

        let mut zone = if t < 0.2 {
            // Too near the edge; try a smaller box.
            height = self.sign_height / 4.0;
            width = self.sign_width / 4.0;
            t = self.find_best_zone_position(outer, inner, width, height);
            if t < 0.1 {
                None
            } else {
                let p = compute_position(outer, inner, t);
                Some(LigatureZone {
                    x: p.x,
                    y: p.y,
                    width,
                    height,
                    horizontal_gravity: HorizontalGravity::Center,
                    vertical_gravity: VerticalGravity::Center,
                })
            }
        } else {
            let p = compute_position(outer, inner, t);
            Some(LigatureZone {
                x: p.x,
                y: p.y,
                width,
                height,
                horizontal_gravity: HorizontalGravity::Center,
                vertical_gravity: VerticalGravity::Center,
            })
        };
        if let Some(zone) = &mut zone {
            zone.horizontal_gravity = HorizontalGravity::End;
        }
        zone
    }

    fn compute_second_area(&self) -> Option<LigatureZone> {
        let width = self.sign_width / 2.0;
        let mut height = self.sign_height / 2.5;

        let inner = Point {
            x: self.sign_width / 2.0,
            y: 0.0,
        };
        let outer = Point {
            x: self.sign_width,
            y: 0.0,
        };
        let mut t = self.find_best_zone_position(outer, inner, width, height);
        let mut zone = if t < 0.2 {
            // Try same thing, but with a bit higher box.
            height = self.sign_height / 3.0;
            t = self.find_best_zone_position(outer, inner, width, height);
            if t < 0.1 {
                None
            } else {
                let p = compute_position(outer, inner, t);
                Some(LigatureZone {
                    x: p.x,
                    y: p.y,
                    width,
                    height,
                    horizontal_gravity: HorizontalGravity::Center,
                    vertical_gravity: VerticalGravity::Center,
                })
            }
        } else {
            let p = compute_position(outer, inner, t);
            Some(LigatureZone {
                x: p.x,
                y: p.y,
                width,
                height,
                horizontal_gravity: HorizontalGravity::Center,
                vertical_gravity: VerticalGravity::Center,
            })
        };
        if let Some(zone) = &mut zone {
            zone.horizontal_gravity = HorizontalGravity::Start;
            zone.vertical_gravity = VerticalGravity::Top;
        }
        zone
    }

    /// Return the largest barycentric coordinate on `outer-inner` such that
    /// the rectangle doesn't intersect the sign.
    fn find_best_zone_position(&self, outer: Point, inner: Point, width: f64, height: f64) -> f64 {
        let mut inner_t: f64 = 1.0;
        let mut outer_t: f64 = 0.0;
        while (inner_t - outer_t).abs() > 0.01 {
            let middle_t = (inner_t + outer_t) / 2.0;
            let p = compute_position(outer, inner, middle_t);

            let mut min_x = p.x - MARGIN;
            let mut min_y = p.y - MARGIN;
            if width < 0.0 {
                min_x += width;
            }
            if height < 0.0 {
                min_y += height;
            }
            if rect_intersects(
                &self.contours,
                min_x,
                min_y,
                width.abs() + 2.0 * MARGIN,
                height.abs() + 2.0 * MARGIN,
                self.fill_rule,
            ) {
                inner_t = middle_t;
            } else {
                outer_t = middle_t;
            }
        }
        outer_t
    }
}

#[derive(Debug, Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

fn compute_position(outer: Point, inner: Point, t: f64) -> Point {
    Point {
        x: outer.x + t * (inner.x - outer.x),
        y: outer.y + t * (inner.y - outer.y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::geometry::contours_from_path;

    fn close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
    }

    #[test]
    fn matches_java_rendering_cache_sign1() {
        let contours = contours_from_path("M8 0 L0 18 L16 18 L8 0 Z");
        let builder = LigatureZoneBuilder::new(contours, 16.0, 18.0, FillRule::NonZero);

        let first = builder.get_ligature_area(0).expect("first zone");
        close(first.x, -3.5);
        close(first.y, 9.0);
        close(first.width, 4.0);
        close(first.height, 4.5);
        assert!(matches!(first.horizontal_gravity, HorizontalGravity::End));
        assert!(matches!(first.vertical_gravity, VerticalGravity::Center));

        let second = builder.get_ligature_area(1).expect("second zone");
        close(second.x, 12.6875);
        close(second.y, 0.0);
        close(second.width, 8.0);
        close(second.height, 7.2);
        assert!(matches!(
            second.horizontal_gravity,
            HorizontalGravity::Start
        ));
        assert!(matches!(second.vertical_gravity, VerticalGravity::Top));
        assert!(builder.get_ligature_area(2).is_none());
    }

    #[test]
    fn matching_java_sign2_which_has_no_ligature_zones() {
        let contours = contours_from_path("M4 1 L4 11 L1 11 L1 1 Z M0 0 L0 12 L5 12 L5 0 Z");
        let builder = LigatureZoneBuilder::new(contours, 5.0, 12.0, FillRule::EvenOdd);
        assert!(builder.get_ligature_area(0).is_none());
        assert!(builder.get_ligature_area(1).is_none());
        assert!(builder.get_ligature_area(2).is_none());
    }
}
