//! Sign measurement & shape lookup adapter for layout and SVG drawing:
//! faithful Rust port of `jsesh.render.elements.HieroglyphDrawer` and
//! `jsesh-js/packages/core/src/render/glyphs.ts`.

use std::collections::{HashMap, HashSet};

use crate::glyphs::{ExplicitPosition, GlyphIndexProvider, LigatureZone, SignShape};
use crate::model::{
    BasicItem, Cadrat, HieroglyphicText, HorizontalListElement, InnerGroup, TopItem, TopItemBody,
};
use crate::render::path::{parse_path, path_bounds, rotation, transform_path, PathSegment};
use crate::render::style::JSeshStyle;
use crate::render::view::Rect;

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

/// Port of `HieroglyphDrawer`, providing sign bounding boxes, ligature zones,
/// predefined ligature coordinates, and SVG outlines in font units.
pub struct HieroglyphDrawer<'a> {
    pub provider: &'a GlyphIndexProvider,
    height_of_a1: f64,
    shading_sizes: HashMap<&'static str, Rect>,
}

impl<'a> HieroglyphDrawer<'a> {
    pub fn new(provider: &'a GlyphIndexProvider) -> Result<Self, String> {
        let a1_code = provider.canonical_code("A1");
        let a1 = provider
            .size(&a1_code)
            .ok_or_else(|| "The glyph provider has no A1 sign".to_string())?;
        let w = a1.width;
        let h = a1.height;
        let mut shading_sizes = HashMap::new();
        shading_sizes.insert("/", Rect::new(0.0, 0.0, w * 0.5, h * 0.5));
        shading_sizes.insert("//", Rect::new(0.0, 0.0, w, h));
        shading_sizes.insert("h/", Rect::new(0.0, 0.0, w, h * 0.5));
        shading_sizes.insert("v/", Rect::new(0.0, 0.0, w * 0.5, h));
        Ok(Self {
            provider,
            height_of_a1: h,
            shading_sizes,
        })
    }

    pub fn get_bbox(&self, code: &str, angle: f64, fixed: bool) -> Option<Rect> {
        if is_special_symbol(code) {
            if angle == 0.0 && !fixed {
                return Some(Rect::new(
                    0.0,
                    0.0,
                    SPECIAL_SYMBOL_WIDTH,
                    EDITOR_MARKUP_SMALL_HEIGHT,
                ));
            }
            let r = Rect::new(0.0, 0.0, SPECIAL_SYMBOL_WIDTH, EDITOR_MARKUP_HEIGHT);
            return Some(if angle == 0.0 {
                r
            } else {
                rotated_rect(r, angle)
            });
        }
        let canonical = self.provider.canonical_code(code);
        if angle == 0.0 {
            if let Some(size) = self.provider.size(&canonical) {
                return Some(Rect::new(0.0, 0.0, size.width, size.height));
            }
            return self.shading_sizes.get(code).copied();
        }
        if let Some(shape) = self.provider.shape(&canonical) {
            let segs = parse_path(&shape.d);
            return Some(path_bounds(&transform_path(&segs, rotation(angle))));
        }
        self.get_bbox(code, 0.0, fixed)
            .map(|r| rotated_rect(r, angle))
    }

    /// One thousandth of A1's height: the unit of explicit positions (`{{x,y,s}}`).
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
        self.provider.size(&canonical).is_some() || self.shading_sizes.contains_key(code)
    }

    pub fn get_positions(&self, codes: &[&str]) -> Option<&[ExplicitPosition]> {
        let canonical: Vec<String> = codes
            .iter()
            .map(|c| self.provider.canonical_code(c))
            .collect();
        let refs: Vec<&str> = canonical.iter().map(String::as_str).collect();
        self.provider.ligature_positions(&refs)
    }

    pub fn get_shape(&self, code: &str) -> Option<&SignShape> {
        let canonical = self.provider.canonical_code(code);
        self.provider.shape(&canonical)
    }

    /// Scale from font units to points for `style`.
    pub fn scale_from_font_to_style(&self, style: &JSeshStyle) -> f64 {
        style.geometry.standard_sign_height / self.height_of_a1
    }
}

fn rotated_rect(r: Rect, angle: f64) -> Rect {
    let segs = [
        PathSegment::MoveTo(r.min_x(), r.min_y()),
        PathSegment::LineTo(r.max_x(), r.min_y()),
        PathSegment::LineTo(r.max_x(), r.max_y()),
        PathSegment::LineTo(r.min_x(), r.max_y()),
        PathSegment::Close,
    ];
    path_bounds(&transform_path(&segs, rotation(angle)))
}

/// Collects every canonical sign code referenced anywhere in `text` so the
/// provider can preload their SVG path files before layout & drawing.
pub fn collect_canonical_codes(
    text: &HieroglyphicText,
    provider: &GlyphIndexProvider,
) -> Vec<String> {
    let mut set = HashSet::new();
    collect_top_items(&text.items, provider, &mut set);
    let mut list: Vec<String> = set.into_iter().collect();
    list.sort();
    list
}

fn collect_top_items(
    items: &[TopItem],
    provider: &GlyphIndexProvider,
    out: &mut HashSet<String>,
) {
    for item in items {
        match &item.body {
            TopItemBody::Basic(b) => collect_basic_item(b, provider, out),
            TopItemBody::Zone { items, .. } => collect_top_items(items, provider, out),
            _ => {}
        }
    }
}

fn collect_basic_item(
    item: &BasicItem,
    provider: &GlyphIndexProvider,
    out: &mut HashSet<String>,
) {
    if let BasicItem::Cadrat(c) = item {
        collect_cadrat(c, provider, out);
    }
}

fn collect_cadrat(c: &Cadrat, provider: &GlyphIndexProvider, out: &mut HashSet<String>) {
    for hbox in &c.h_boxes {
        for elt in &hbox.elements {
            match elt {
                HorizontalListElement::Inner(group) => collect_inner_group(group, provider, out),
                HorizontalListElement::ComplexLigature {
                    before_group,
                    hieroglyph,
                    after_group,
                } => {
                    if let Some(bg) = before_group {
                        collect_inner_group(bg, provider, out);
                    }
                    record_code(&hieroglyph.code, provider, out);
                    if let Some(ag) = after_group {
                        collect_inner_group(ag, provider, out);
                    }
                }
            }
        }
    }
}

fn collect_inner_group(
    group: &InnerGroup,
    provider: &GlyphIndexProvider,
    out: &mut HashSet<String>,
) {
    match group {
        InnerGroup::Hieroglyph(h) => record_code(&h.code, provider, out),
        InnerGroup::Ligature { hieroglyphs } | InnerGroup::AbsoluteGroup { hieroglyphs } => {
            for h in hieroglyphs {
                record_code(&h.code, provider, out);
            }
        }
        InnerGroup::Overwrite { first, second } => {
            record_code(&first.code, provider, out);
            record_code(&second.code, provider, out);
        }
        InnerGroup::SubCadrat { items } | InnerGroup::Philology { items, .. } => {
            for b in items {
                collect_basic_item(b, provider, out);
            }
        }
        InnerGroup::Cartouche(c) => {
            for b in &c.items {
                collect_basic_item(b, provider, out);
            }
        }
        InnerGroup::Insert(ins) => {
            for b in &ins.first {
                collect_basic_item(b, provider, out);
            }
            for b in &ins.second {
                collect_basic_item(b, provider, out);
            }
        }
        InnerGroup::Stack(st) => {
            for b in &st.first {
                collect_basic_item(b, provider, out);
            }
            for b in &st.second {
                collect_basic_item(b, provider, out);
            }
        }
        InnerGroup::Kerning(_) => {}
    }
}

fn record_code(code: &str, provider: &GlyphIndexProvider, out: &mut HashSet<String>) {
    if code.is_empty() || code.starts_with('"') || is_special_symbol(code) {
        return;
    }
    let canonical = provider.canonical_code(code);
    out.insert(canonical);
}
