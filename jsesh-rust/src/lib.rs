//! JSesh Rust port - core library (Phase 0 modularized)
//!
//! Modules are split by responsibility to follow the porting roadmap:
//! - `model`: core document/model types
//! - `parser`: MdC lexer, tokens, literal AST and recursive-descent parser (no `model` dependency)
//! - `mdcreader`: AST -> document model bridge and the high-level `parse_mdc` entry point
//! - `undo`: undo/redo state and operations
//! - `signs`: sign database abstractions and in-memory data
//! - `api`: convenience functions used by Tauri/frontend

pub mod api;
pub mod awt_geom;
pub mod svg_sign_source;
pub mod base64;
pub mod bezier;
pub mod document_preferences;
pub mod editor;
pub mod embedded_signs;
pub mod export;
pub mod glossary;
pub mod fixtures_export;
pub mod glyph_export;
pub mod glyphs;
pub mod importer;
pub mod io;
pub mod java_number_formatter;
pub mod java_json;
pub mod labels;
pub mod layout_export;
pub mod ligature_zone_builder;
pub mod layout_settings;
pub mod mdc711;
pub mod mdcreader;
pub mod metafile;
pub mod model;
pub mod palette;
pub mod parser;
pub mod pictures_export;
pub mod render;
pub mod search;
pub mod shared_vocabulary;
pub mod sign_import;
pub mod sign_info_editor;
pub mod sign_info_events;
pub mod sign_info_export;
pub mod sign_info_xml;
pub mod signs;
pub mod tab_line;
pub mod undo;
pub mod unicode;
pub mod unicode_catalogue;
pub mod writer;

pub use api::*;
pub use bezier::*;
pub use editor::*;
pub use export::*;
pub use glossary::*;
pub use glyphs::*;
pub use importer::*;
pub use io::*;
pub use java_number_formatter::*;
pub use labels::*;
pub use mdcreader::*;
pub use model::*;
pub use palette::*;
pub use parser::*;
pub use render::{
    bounds_for_laid_out, default_glyph_provider, draw_laid_out_text,
    get_hieroglyphic_text_bounds, get_mdc_bounds, lay_out_model, lay_out_model_reusing, draw_view_to_svg,
    render_hieroglyphic_text_to_svg,
    render_mdc_to_svg, render_to_svg, render_to_svg_with_annotator, try_draw_laid_out_text,
    with_laid_out_hieroglyphic_text, with_laid_out_mdc, LaidOutText, RenderBounds, RenderOptions,
};
pub use search::*;
pub use sign_import::*;
pub use sign_info_editor::*;
pub use sign_info_events::*;
pub use sign_info_xml::*;
pub use signs::*;
pub use tab_line::*;
pub use undo::*;
pub use unicode::*;
pub use unicode_catalogue::*;
pub use writer::*;
