//! Glyph shape/metric lookup and modifier resolution for rendering.
//! Port of `jsesh-js/packages/core/src/render/glyphs.ts`.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::embedded_signs::{embedded_sign_id, embedded_sign_rendering, EmbeddedSign, EmbeddedSigns};
use crate::glyphs::{ExplicitPosition, GlyphProvider, GlyphShape, LigatureZone};
use crate::model::{Hieroglyph, ModelResult};
use crate::render::path::{parse_path, path_bounds, rotation, transform_path, PathSegment};
use crate::render::style::{symbol_codes, JSeshStyle};
use crate::render::view::{HieroglyphViewInfo, Rect};

pub const EDITOR_MARKUP_SMALL_HEIGHT: f64 = 2.0;
pub const EDITOR_MARKUP_HEIGHT: f64 = 18.0;
pub const PARENTHESIS_STROKE_WIDTH: f64 = 0.75;
pub const SPECIAL_SYMBOL_WIDTH: f64 = 3.0;

pub fn is_special_symbol(code: &str) -> bool {
    matches!(
        code,
        "[[" | "]]"
            | "[?"
            | "?]"
            | "[&"
            | "&]"
            | "[{"
            | "}]"
            | "[\""
            | "\"]"
            | "['"
            | "']"
            | "[("
            | ")]"
    )
}

pub fn symbol_code_for_code(code: &str) -> i32 {
    match code {
        "." => symbol_codes::HALFSPACE,
        ".." => symbol_codes::FULLSPACE,
        "o" => symbol_codes::REDPOINT,
        "O" => symbol_codes::BLACKPOINT,
        "//" => symbol_codes::FULLSHADE,
        "v/" => symbol_codes::VERTICALSHADE,
        "h/" => symbol_codes::HORIZONTALSHADE,
        "/" => symbol_codes::QUATERSHADE,
        "[[" => symbol_codes::BEGINERASE,
        "]]" => symbol_codes::ENDERASE,
        "[&" => symbol_codes::BEGINEDITORADDITION,
        "&]" => symbol_codes::ENDEDITORADDITION,
        "[(" => symbol_codes::BEGINMINORADDITION,
        ")]" => symbol_codes::ENDMINORADDITION,
        "[?" => symbol_codes::BEGINDUBIOUS,
        "?]" => symbol_codes::ENDDUBIOUS,
        "[{" => symbol_codes::BEGINEDITORSUPERFLUOUS,
        "}]" => symbol_codes::ENDEDITORSUPERFLUOUS,
        "[\"" => symbol_codes::BEGINPREVIOUSLYREADABLE,
        "\"]" => symbol_codes::ENDPREVIOUSLYREADABLE,
        "['" => symbol_codes::BEGINSCRIBEADDITION,
        "']" => symbol_codes::ENDSCRIBEADDITION,
        _ if code.starts_with('"') && code.ends_with('"') && code.len() >= 2 => {
            symbol_codes::SMALLTEXT
        }
        _ => symbol_codes::MDCCODE,
    }
}

pub fn extract_small_text(code: &str) -> String {
    if code.starts_with('"') && code.ends_with('"') && code.len() >= 2 {
        code[1..code.len() - 1].to_string()
    } else {
        code.to_string()
    }
}

pub fn resolve_hieroglyph_info(h: &Hieroglyph) -> HieroglyphViewInfo {
    let symbol_code = symbol_code_for_code(&h.sign_code.code);
    let small_text = if symbol_code == symbol_codes::SMALLTEXT {
        extract_small_text(&h.sign_code.code)
    } else {
        String::new()
    };

    let mut angle: i32 = 0;
    let mut is_reversed = false;
    let mut scale: i32 = 100;
    let mut is_wide = false;

    for m in &h.modifiers {
        let val = m.value.as_deref().and_then(|s| s.parse::<i32>().ok());
        match (m.name.as_str(), val) {
            ("", None) => is_reversed = true,
            ("", Some(n)) => scale = n,
            ("r", Some(n)) => angle = ((360 - n * 90) % 360 + 360) % 360,
            ("t", Some(n)) => {
                angle = ((360 - n * 90) % 360 + 360) % 360;
                is_reversed = true;
            }
            ("R", Some(n)) => angle = ((n % 360) + 360) % 360,
            ("s", Some(n)) => {
                let mut s: f64 = 100.0;
                for _ in 0..n.clamp(0, 64) {
                    s /= std::f64::consts::SQRT_2;
                }
                scale = s.trunc() as i32;
            }
            ("l", None) => is_wide = true,
            _ => {}
        }
    }

    if (h.size as f64 - 1.0).abs() > 1e-4 {
        scale = (h.size as f64 * 100.0).round() as i32;
    }

    let (explicit_x, explicit_y) = match h.position {
        crate::model::HieroglyphPosition::Absolute { x, y } => (x as f64, y as f64),
        crate::model::HieroglyphPosition::Relative { dx, dy } => (dx as f64, dy as f64),
    };

    HieroglyphViewInfo {
        model: h.clone(),
        symbol_code,
        angle,
        is_reversed,
        scale,
        is_wide,
        small_text,
        explicit_x,
        explicit_y,
    }
}

/// Overlays document `embedded-signs` on top of any shared [`GlyphProvider`].
pub struct EmbeddedGlyphOverlay<'a> {
    base: &'a dyn GlyphProvider,
    embedded: Option<&'a EmbeddedSigns>,
}

impl<'a> EmbeddedGlyphOverlay<'a> {
    pub fn new(base: &'a dyn GlyphProvider, embedded: Option<&'a EmbeddedSigns>) -> Self {
        Self { base, embedded }
    }

    fn find_embedded(&self, code: &str) -> Option<&EmbeddedSign> {
        let embedded = self.embedded?;
        if let Some(id) = embedded_sign_id(code) {
            return embedded
                .signs
                .iter()
                .find(|s| embedded_sign_id(&s.code) == Some(id));
        }
        embedded.signs.iter().find(|s| s.code == code)
    }
}

impl<'a> GlyphProvider for EmbeddedGlyphOverlay<'a> {
    fn canonical_code(&self, code: &str) -> String {
        if let Some(sign) = self.find_embedded(code) {
            return sign.code.clone();
        }
        self.base.canonical_code(code)
    }

    fn shape(&self, code: &str) -> ModelResult<GlyphShape> {
        let canonical = self.canonical_code(code);
        if let Some(sign) = self.find_embedded(&canonical) {
            return Ok(match embedded_sign_rendering(sign) {
                Some(r) => GlyphShape {
                    d: r.d,
                    even_odd: false,
                },
                None => GlyphShape::default(),
            });
        }
        self.base.shape(&canonical)
    }

    fn codes(&self) -> Vec<String> {
        let mut codes = self.base.codes();
        if let Some(embedded) = self.embedded {
            for sign in &embedded.signs {
                codes.push(sign.code.clone());
            }
        }
        codes
    }

    fn size(&self, code: &str) -> Option<(f32, f32)> {
        self.size_f64(code).map(|(w, h)| (w as f32, h as f32))
    }

    fn size_f64(&self, code: &str) -> Option<(f64, f64)> {
        let canonical = self.canonical_code(code);
        if let Some(sign) = self.find_embedded(&canonical) {
            let rendering = embedded_sign_rendering(sign)?;
            return Some((rendering.w, rendering.h));
        }
        self.base.size_f64(&canonical)
    }

    fn ligature_zone(&self, code: &str, index: usize) -> Option<LigatureZone> {
        let canonical = self.canonical_code(code);
        if let Some(sign) = self.find_embedded(&canonical) {
            let rendering = embedded_sign_rendering(sign)?;
            let zone = rendering.zones.get(index)?.as_ref()?;
            let mut chars = zone.4.chars();
            let h = match chars.next()? {
                's' | 'S' => crate::glyphs::HorizontalGravity::Start,
                'c' | 'C' => crate::glyphs::HorizontalGravity::Center,
                'e' | 'E' => crate::glyphs::HorizontalGravity::End,
                _ => return None,
            };
            let v = match chars.next()? {
                't' | 'T' => crate::glyphs::VerticalGravity::Top,
                'c' | 'C' => crate::glyphs::VerticalGravity::Center,
                'b' | 'B' => crate::glyphs::VerticalGravity::Bottom,
                _ => return None,
            };
            return Some(LigatureZone {
                x: zone.0,
                y: zone.1,
                width: zone.2,
                height: zone.3,
                horizontal_gravity: h,
                vertical_gravity: v,
            });
        }
        self.base.ligature_zone(&canonical, index)
    }

    fn ligature_positions(&self, codes: &[&str]) -> Option<Vec<ExplicitPosition>> {
        self.base.ligature_positions(codes)
    }
}

#[derive(Debug, Clone)]
pub struct CachedShape {
    pub d: String,
    pub even_odd: bool,
    pub parsed: Vec<PathSegment>,
}

pub struct HieroglyphDrawer<'a> {
    pub provider: &'a dyn GlyphProvider,
    height_of_a1: f64,
    shading_sizes: [(&'static str, Rect); 4],
    shape_cache: RefCell<HashMap<String, Option<CachedShape>>>,
}

impl<'a> HieroglyphDrawer<'a> {
    pub fn new(provider: &'a dyn GlyphProvider) -> Result<Self, String> {
        let a1_code = provider.canonical_code("A1");
        let (w, h) = provider
            .size_f64(&a1_code)
            .ok_or_else(|| "The glyph provider has no A1 sign".to_string())?;
        Ok(Self {
            provider,
            height_of_a1: h,
            shading_sizes: [
                ("/", Rect::new(0.0, 0.0, w / 2.0, h / 2.0)),
                ("//", Rect::new(0.0, 0.0, w, h)),
                ("h/", Rect::new(0.0, 0.0, w, h / 2.0)),
                ("v/", Rect::new(0.0, 0.0, w / 2.0, h)),
            ],
            shape_cache: RefCell::new(HashMap::new()),
        })
    }

    fn shading_size(&self, code: &str) -> Option<Rect> {
        self.shading_sizes
            .iter()
            .find(|(k, _)| *k == code)
            .map(|(_, r)| *r)
    }

    pub fn cached_shape(&self, code: &str) -> Option<CachedShape> {
        let canonical = self.provider.canonical_code(code);
        if let Some(found) = self.shape_cache.borrow().get(&canonical) {
            return found.clone();
        }
        let loaded = self.provider.shape(&canonical).ok().map(|s| {
            let parsed = parse_path(&s.d);
            CachedShape {
                d: s.d,
                even_odd: s.even_odd,
                parsed,
            }
        });
        self.shape_cache
            .borrow_mut()
            .insert(canonical, loaded.clone());
        loaded
    }

    pub fn get_bbox(&self, code: &str, angle: i32, fixed: bool) -> Option<Rect> {
        if is_special_symbol(code) {
            if angle == 0 && !fixed {
                return Some(Rect::new(0.0, 0.0, SPECIAL_SYMBOL_WIDTH, EDITOR_MARKUP_SMALL_HEIGHT));
            }
            let r = Rect::new(0.0, 0.0, SPECIAL_SYMBOL_WIDTH, EDITOR_MARKUP_HEIGHT);
            return Some(if angle == 0 {
                r
            } else {
                rotated_rect(r, angle as f64)
            });
        }
        let canonical = self.provider.canonical_code(code);
        if angle == 0 {
            if let Some((w, h)) = self.provider.size_f64(&canonical) {
                return Some(Rect::new(0.0, 0.0, w, h));
            }
            return self.shading_size(code);
        }
        if let Some(shape) = self.cached_shape(&canonical) {
            return Some(path_bounds(&transform_path(
                &shape.parsed,
                rotation(angle as f64),
            )));
        }
        self.get_bbox(code, 0, fixed)
            .map(|box_r| rotated_rect(box_r, angle as f64))
    }

    pub fn get_group_unit_length(&self) -> f64 {
        self.height_of_a1 / 1000.0
    }

    pub fn get_height_of_a1(&self) -> f64 {
        self.height_of_a1
    }

    pub fn get_ligature_zone(&self, i: usize, code: &str) -> Option<LigatureZone> {
        if is_special_symbol(code) {
            return None;
        }
        let canonical = self.provider.canonical_code(code);
        self.provider.ligature_zone(&canonical, i)
    }

    pub fn is_known(&self, code: &str) -> bool {
        if is_special_symbol(code) {
            return true;
        }
        let canonical = self.provider.canonical_code(code);
        self.provider.size_f64(&canonical).is_some() || self.shading_size(code).is_some()
    }

    pub fn get_positions(&self, codes: &[&str]) -> Option<Vec<ExplicitPosition>> {
        let canonicals: Vec<String> = codes
            .iter()
            .map(|c| self.provider.canonical_code(c))
            .collect();
        let refs: Vec<&str> = canonicals.iter().map(String::as_str).collect();
        self.provider.ligature_positions(&refs)
    }

    pub fn scale_from_font_to_style(&self, style: &JSeshStyle) -> f64 {
        style.geometry.standard_sign_height / self.height_of_a1
    }
}

pub fn scale_zone(z: &LigatureZone, scale: f64) -> LigatureZone {
    z.scaled(scale)
}

fn rotated_rect(r: Rect, angle: f64) -> Rect {
    let pts = [
        PathSegment::M(r.min_x(), r.min_y()),
        PathSegment::L(r.max_x(), r.min_y()),
        PathSegment::L(r.max_x(), r.max_y()),
        PathSegment::L(r.min_x(), r.max_y()),
        PathSegment::Z,
    ];
    path_bounds(&transform_path(&pts, rotation(angle)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        HieroglyphPosition, HieroglyphSubType, ManuelDeCodage, ModelWordEnding, Modifier,
        TextOrientation, TopItemState,
    };

    fn hieroglyph_with_s(n: &str) -> Hieroglyph {
        Hieroglyph {
            id: uuid::Uuid::nil(),
            sign_code: ManuelDeCodage {
                code: "A1".to_string(),
            },
            sub_type: HieroglyphSubType::Regular,
            is_mdc_code: true,
            orientation: TextOrientation::Horizontal,
            size: 1.0,
            in_ligature: false,
            is_grammar: false,
            position: HieroglyphPosition::Relative { dx: 0.0, dy: 0.0 },
            modifiers: vec![Modifier {
                name: "s".to_string(),
                value: Some(n.to_string()),
            }],
            ending_code: ModelWordEnding::None,
            state: TopItemState::default(),
        }
    }

    #[test]
    fn resolve_hieroglyph_info_scales_with_sqrt_2_and_clamps_huge_exponents() {
        assert_eq!(resolve_hieroglyph_info(&hieroglyph_with_s("0")).scale, 100);
        assert_eq!(resolve_hieroglyph_info(&hieroglyph_with_s("1")).scale, 70);
        assert_eq!(resolve_hieroglyph_info(&hieroglyph_with_s("2")).scale, 49);
        assert_eq!(resolve_hieroglyph_info(&hieroglyph_with_s("3")).scale, 35);
        assert_eq!(resolve_hieroglyph_info(&hieroglyph_with_s("4")).scale, 24);
        assert_eq!(resolve_hieroglyph_info(&hieroglyph_with_s("-2")).scale, 100);
        assert_eq!(
            resolve_hieroglyph_info(&hieroglyph_with_s("1000000000")).scale,
            0
        );
    }
}
