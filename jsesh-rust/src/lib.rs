//! JSesh Rust port - core library (Phase 0 modularized)
//!
//! Modules are split by responsibility to follow the porting roadmap:
//! - `model`: core document/model types
//! - `parser`: MdC lexer, tokens, literal AST and recursive-descent parser (no `model` dependency)
//! - `mdcreader`: AST -> document model bridge and the high-level `parse_mdc` entry point
//! - `undo`: undo/redo state and operations
//! - `signs`: sign database abstractions and in-memory data
//! - `api`: convenience functions used by Tauri/frontend

pub mod model;
pub mod undo;
pub mod signs;
pub mod parser;
pub mod mdcreader;
pub mod api;
pub mod writer;
pub mod render;
pub mod glyphs;
pub mod io;
pub mod layout_settings;
pub mod document_preferences;
pub mod base64;
pub mod embedded_signs;
pub mod sign_info_events;
pub mod sign_info_editor;

pub use model::*;
pub use undo::*;
pub use signs::*;
pub use parser::*;
pub use mdcreader::*;
pub use api::*;
pub use writer::*;
pub use render::*;
pub use glyphs::*;
pub use io::*;
pub use sign_info_events::*;
pub use sign_info_editor::*;
