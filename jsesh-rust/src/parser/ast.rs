//! Literal MdC AST node types.

use crate::parser::lexer::AstModifier;

/// The root of the literal MdC document.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AstDocument {
    pub items: Vec<AstNode>,
}

/// A node of the literal MdC document.
#[derive(Debug, Clone, PartialEq)]
pub enum AstNode {
    Hieroglyph(AstHieroglyph),
    LineBreak,
    PageBreak,
}

/// A single hieroglyph sign as written in the source.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AstHieroglyph {
    pub sign_code: String,
    pub modifiers: Vec<AstModifier>,
}

impl AstHieroglyph {
    pub fn new(sign_code: impl Into<String>) -> Self {
        AstHieroglyph {
            sign_code: sign_code.into(),
            modifiers: Vec::new(),
        }
    }
}
