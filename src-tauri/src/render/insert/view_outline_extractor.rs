//! Extracts transformed vector outlines from a laid-out `MDCView` tree:
//! faithful Rust port of `jsesh.render.layout.insert.ViewOutlineExtractor` and
//! `jsesh-js/packages/core/src/render/insert/view-outline-extractor.ts`.

use crate::model::Hieroglyph;
use crate::render::glyphs::{is_special_symbol, HieroglyphDrawer};
use crate::render::insert::shape_mask::{rect_outline, Outline};
use crate::render::path::{
    concatenate, parse_path, path_bounds, rotation, scaling, transform_path, translation, Matrix,
    IDENTITY,
};
use crate::render::view::{MDCView, Rect, TextDirection, ViewElement};

/// Transformation from glyph coordinates (rotation included) to the sign's view coordinates.
pub fn glyph_to_view(
    reversed: bool,
    view_width: f64,
    base_sign_scale: f64,
    x_scale: f64,
    y_scale: f64,
) -> Matrix {
    let mirror: Matrix = [-1.0, 0.0, 0.0, 1.0, view_width, 0.0];
    let base = if reversed { mirror } else { IDENTITY };
    concatenate(
        concatenate(base, scaling(base_sign_scale, base_sign_scale)),
        scaling(x_scale, y_scale),
    )
}

/// Walks an `MDCView` subtree and collects each leaf sign's exact outline in the
/// root view's drawing coordinates.
pub struct ViewOutlineExtractor<'a> {
    drawer: &'a HieroglyphDrawer<'a>,
    base_sign_scale: f64,
    text_direction: TextDirection,
}

impl<'a> ViewOutlineExtractor<'a> {
    pub fn new(
        drawer: &'a HieroglyphDrawer<'a>,
        base_sign_scale: f64,
        text_direction: TextDirection,
    ) -> Self {
        Self {
            drawer,
            base_sign_scale,
            text_direction,
        }
    }

    pub fn outlines(&self, view: &MDCView) -> Vec<Outline> {
        let mut result = Vec::new();
        self.collect(view, IDENTITY, &mut result);
        result
    }

    fn collect(&self, view: &MDCView, to_root: Matrix, result: &mut Vec<Outline>) {
        if view.sub_views.is_empty() {
            self.collect_leaf(view, to_root, result);
            return;
        }
        let inner = concatenate(to_root, scaling(view.x_scale, view.y_scale));
        for i in 0..view.sub_views.len() {
            let bounds = view.get_sub_view_bounds(i);
            let child_to_root = concatenate(inner, translation(bounds.min_x(), bounds.min_y()));
            self.collect(&view.sub_views[i], child_to_root, result);
        }
    }

    fn collect_leaf(&self, view: &MDCView, to_root: Matrix, result: &mut Vec<Outline>) {
        match &view.element {
            ViewElement::Kerning { .. }
            | ViewElement::Comment
            | ViewElement::LineBreak { .. }
            | ViewElement::PageBreak
            | ViewElement::Tab { .. }
            | ViewElement::AbsoluteTab { .. } => return,
            ViewElement::Hieroglyph(h) => {
                if matches!(h.code.as_str(), "." | "..") {
                    return;
                }
                if !h.code.starts_with('"')
                    && !is_special_symbol(&h.code)
                    && self.drawer.is_known(&h.code)
                    && self.collect_sign(h, view, to_root, result)
                {
                    return;
                }
            }
            _ => {}
        }
        if view.width > 0.0 && view.height > 0.0 {
            result.push(rect_outline(Rect::new(0.0, 0.0, view.width, view.height), to_root));
        }
    }

    fn collect_sign(
        &self,
        h: &Hieroglyph,
        view: &MDCView,
        to_root: Matrix,
        result: &mut Vec<Outline>,
    ) -> bool {
        let Some(shape) = self.drawer.get_shape(&h.code) else {
            return false;
        };
        let reversed =
            h.modifiers.reversed != (self.text_direction == TextDirection::RightToLeft);
        let mut path = parse_path(&shape.d);
        if h.modifiers.angle != 0 {
            path = transform_path(&path, rotation(h.modifiers.angle as f64));
            let b = path_bounds(&path);
            path = transform_path(&path, translation(-b.min_x(), -b.min_y()));
        }
        let transform = concatenate(
            to_root,
            glyph_to_view(
                reversed,
                view.width,
                self.base_sign_scale,
                view.x_scale,
                view.y_scale,
            ),
        );
        result.push(Outline {
            path: transform_path(&path, transform),
            even_odd: shape.even_odd.unwrap_or(false),
        });
        true
    }
}
