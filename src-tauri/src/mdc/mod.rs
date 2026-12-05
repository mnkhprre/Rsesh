//! Manuel de Codage (MdC) lexer, literal AST, parser, and `.gly` document codec.
//!
//! Mirrors the layering of `jsesh.parser` + `jsesh.io.document`:
//! `symbols` and `ast` have zero dependency on any interpreted document model.

pub mod ast;
pub mod document;
pub mod lexer;
pub mod parser;
pub mod symbols;
