//! Recursive-descent parser producing the literal MdC AST.

use crate::parser::ast::{AstDocument, AstHieroglyph, AstNode};
use crate::parser::lexer::Token;

/// Hand-written recursive-descent MdC parser.
///
/// High-level entry point of the parser layer: `MDCParser` turns a Manuel de
/// Codage string into a [`AstDocument`] (the literal parse tree).
pub struct MDCParser;

impl MDCParser {
    pub fn new() -> Self {
        MDCParser
    }

    /// Parse an MdC string into a literal AST.
    pub fn parse(&self, mdc: &str) -> AstDocument {
        let tokens = crate::parser::lexer::lex(mdc);
        let mut parser = AstParser {
            tokens,
            pos: 0,
        };
        parser.parse_document()
    }
}

impl Default for MDCParser {
    fn default() -> Self {
        Self::new()
    }
}

/// Parse an MdC string into a literal AST.
pub fn parse_document(mdc: &str) -> AstDocument {
    MDCParser::new().parse(mdc)
}

struct AstParser {
    tokens: Vec<Token>,
    pos: usize,
}

impl AstParser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn parse_document(&mut self) -> AstDocument {
        let mut items = Vec::new();
        while let Some(token) = self.peek().cloned() {
            self.pos += 1;
            let node = match token {
                Token::Sign { code, modifiers } => AstNode::Hieroglyph(AstHieroglyph {
                    sign_code: code,
                    modifiers,
                }),
                Token::LineBreak => AstNode::LineBreak,
                Token::PageBreak => AstNode::PageBreak,
            };
            items.push(node);
        }
        AstDocument { items }
    }
}
