//! Phase 4 rendering, layout, optical insertion, and SVG output.

pub mod glyph_drawer;
pub mod insert;
pub mod layout;
pub mod path;
pub mod style;
pub mod text;
pub mod view;

use crate::model::HieroglyphicText;

pub fn render_to_svg(_text: &HieroglyphicText) -> String {
    String::new()
}
