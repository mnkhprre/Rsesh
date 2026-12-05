//! MdC parser layer: lexer, tokens, literal AST and recursive-descent parser.
//!
//! This module is the lower layer of the MdC pipeline: it turns a Manuel de
//! Codage string into a [`AstDocument`] without depending on the document
//! model (`crate::model`). The literal AST -> document model bridge lives in
//! the [`crate::mdcreader`] layer.

pub mod ast;
pub mod lexer;
pub mod parser;
pub mod symbols;

pub use ast::{AstDocument, AstHieroglyph, AstNode};
pub use lexer::{AstModifier, Token, lex};
pub use parser::{MDCParser, parse_document};
pub use symbols::{COMPOUND_SEPARATORS, split_compound};
