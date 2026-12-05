//! Outline-based optical kerning engine:
//! faithful Rust port of `jsesh.render.layout.insert.Kerner` and
//! `jsesh-js/packages/core/src/render/insert/kerner.ts`.
//!
//! Cuts the cross axis into `BANDS = 64` bands, computes exact min/max profiles
//! of the flattened glyph outlines, dilates the first profile with a Euclidean
//! disc of radius `skip`, and returns the exact shift bringing the two groups
//! within `skip` of each other.

use crate::mdc::symbols::KerningAxis;
use crate::render::glyphs::HieroglyphDrawer;
use crate::render::insert::shape_mask::flatten_path;
use crate::render::insert::view_outline_extractor::ViewOutlineExtractor;
use crate::render::path::{concatenate, translation, Matrix};
use crate::render::view::{MDCView, TextDirection};

/// Number of bands along the cross axis.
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

    /// Computes how far `after` can be shifted back towards `before` along `axis`
    /// while preserving `skip` clearance between their outlines.
    pub fn shift(
        &self,
        before: &[&MDCView],
        after: &MDCView,
        axis: KerningAxis,
        skip: f64,
    ) -> f64 {
        let horizontal = axis == KerningAxis::Horizontal;
        let mut before_start = f64::INFINITY;
        let mut cross_min = cross_pos(after, horizontal);
        let mut cross_max = cross_min + cross_len(after, horizontal);

        for &v in before {
            before_start = before_start.min(main_pos(v, horizontal));
            cross_min = cross_min.min(cross_pos(v, horizontal));
            cross_max = cross_max.max(cross_pos(v, horizontal) + cross_len(v, horizontal));
        }

        let max_shift = main_pos(after, horizontal) - before_start;
        if before.is_empty() || max_shift <= 0.0 || cross_max <= cross_min {
            return 0.0;
        }

        let mut first = Profile::new(cross_min, cross_max, horizontal);
        for &v in before {
            self.add_view(&mut first, v);
        }
        let mut second = Profile::new(cross_min, cross_max, horizontal);
        self.add_view(&mut second, after);

        let first_max = first.dilated_max(skip);
        let mut gap = f64::INFINITY;
        for b in 0..BANDS {
            if second.min[b].is_finite() && first_max[b].is_finite() {
                gap = gap.min(second.min[b] - first_max[b]);
            }
        }
        let shift = if gap.is_infinite() {
            max_shift
        } else {
            gap - skip
        };
        shift.clamp(0.0, max_shift)
    }

    fn add_view(&self, profile: &mut Profile, view: &MDCView) {
        let mut transform: Matrix = translation(view.position.x, view.position.y);
        if self.right_to_left {
            transform = concatenate(transform, [-1.0, 0.0, 0.0, 1.0, view.width, 0.0]);
        }
        for outline in self.outline_extractor.outlines(view) {
            let edges = flatten_path(&outline.path, transform, profile.band_size * 0.25);
            let mut i = 0;
            while i + 3 < edges.len() {
                profile.add_edge(edges[i], edges[i + 1], edges[i + 2], edges[i + 3]);
                i += 4;
            }
        }
    }
}

fn main_pos(v: &MDCView, horizontal: bool) -> f64 {
    if horizontal {
        v.position.x
    } else {
        v.position.y
    }
}

fn cross_pos(v: &MDCView, horizontal: bool) -> f64 {
    if horizontal {
        v.position.y
    } else {
        v.position.x
    }
}

fn cross_len(v: &MDCView, horizontal: bool) -> f64 {
    if horizontal {
        v.height
    } else {
        v.width
    }
}

struct Profile {
    origin: f64,
    horizontal: bool,
    band_size: f64,
    min: [f64; BANDS],
    max: [f64; BANDS],
}

impl Profile {
    fn new(origin: f64, cross_max: f64, horizontal: bool) -> Self {
        Self {
            origin,
            horizontal,
            band_size: (cross_max - origin) / (BANDS as f64),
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
        let first = (((low - self.origin) / self.band_size).floor() as isize)
            .clamp(0, (BANDS - 1) as isize) as usize;
        let last = (((high - self.origin) / self.band_size).floor() as isize)
            .clamp(0, (BANDS - 1) as isize) as usize;

        for b in first..=last {
            let band_low = low.max(self.origin + (b as f64) * self.band_size);
            let band_high = high.min(self.origin + ((b + 1) as f64) * self.band_size);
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
        let k = ((distance / self.band_size - 1e-9).ceil().max(0.0) as isize) + 1;
        let mut result = [f64::NEG_INFINITY; BANDS];
        for b in 0..BANDS {
            let mut m = f64::NEG_INFINITY;
            let lo = (b as isize - k).max(0) as usize;
            let hi = (b as isize + k).min((BANDS - 1) as isize) as usize;
            for j in lo..=hi {
                let band_diff = j.abs_diff(b);
                let dy = (band_diff.saturating_sub(1) as f64) * self.band_size;
                if self.max[j].is_finite() && dy < distance {
                    m = m.max(
                        self.max[j] + (distance * distance - dy * dy).sqrt() - distance,
                    );
                }
            }
            result[b] = m;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::glyphs::{GlyphEntry, GlyphIndexData, GlyphIndexProvider, SignShape};
    use crate::model::{Hieroglyph, SignModifiers};
    use crate::render::view::{Point, ViewElement};

    #[test]
    fn kerns_complementary_triangles_closer() {
        let mut glyphs = HashMap::new();
        glyphs.insert("A1".into(), GlyphEntry::Basic(13.0, 18.0));
        // Left sign occupies top-left triangle; right sign occupies bottom-right triangle.
        glyphs.insert("T1".into(), GlyphEntry::Basic(10.0, 10.0));
        glyphs.insert("T2".into(), GlyphEntry::Basic(10.0, 10.0));
        let mut provider = GlyphIndexProvider::from_index(
            GlyphIndexData {
                format: 1,
                canonical: HashMap::new(),
                ligatures: vec![],
                glyphs,
            },
            None,
        );
        provider.insert_shape(
            "T1",
            SignShape {
                d: "M0 0L10 0L0 10Z".into(),
                even_odd: None,
            },
        );
        provider.insert_shape(
            "T2",
            SignShape {
                d: "M10 0L10 10L0 10Z".into(),
                even_odd: None,
            },
        );
        let drawer = HieroglyphDrawer::new(&provider).unwrap();
        let kerner = Kerner::new(&drawer, 1.0, TextDirection::LeftToRight);

        let mut v1 = MDCView::new(ViewElement::Hieroglyph(Hieroglyph {
            code: "T1".into(),
            modifiers: SignModifiers::default(),
            x: 0,
            y: 0,
        }));
        v1.width = 10.0;
        v1.height = 10.0;
        v1.position = Point::new(0.0, 0.0);

        let mut v2 = MDCView::new(ViewElement::Hieroglyph(Hieroglyph {
            code: "T2".into(),
            modifiers: SignModifiers::default(),
            x: 0,
            y: 0,
        }));
        v2.width = 10.0;
        v2.height = 10.0;
        v2.position = Point::new(11.0, 0.0);

        let shift = kerner.shift(&[&v1], &v2, KerningAxis::Horizontal, 1.0);
        // Bounding boxes are already 1pt apart, but complementary diagonals can tuck deeply!
        assert!(shift > 5.0);
    }
}
