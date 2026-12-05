//! MdC parser layer: lexer, symbols, literal AST and recursive-descent parser.
//!
//! This module is the lower layer of the MdC pipeline: it turns a Manuel de
//! Codage string into an [`AstDocument`] without depending on the document
//! model (`crate::model`). The literal AST -> document model bridge lives in
//! the [`crate::mdcreader`] layer.

pub mod ast;
pub mod lexer;
pub mod parser;
pub mod symbols;

pub use ast::*;
pub use lexer::MdcLexer;
pub use parser::{parse_document, MDCParser, MdcParserOptions, MdcSyntaxError};
pub use symbols::*;
