//! AST -> document model bridge for the MdC parser (`mdcreader` layer).
//!
//! The parser layer produces a [`crate::parser::ast::AstDocument`] (literal
//! parse tree). This layer maps that AST onto the document model
//! ([`crate::model`]) and provides the high-level `parse_mdc` entry point used
//! by the API, writer, I/O and Tauri layers.

use crate::model::*;
use crate::parser::ast::{AstDocument, AstNode};
use crate::parser::parser::parse_document;

/// Parse a Manuel de Codage string into a [`HieroglyphicText`] document.
pub fn parse_mdc(mdc: &str) -> ModelResult<HieroglyphicText> {
    let ast: AstDocument = parse_document(mdc);
    let mut text = HieroglyphicText {
        top_items: Vec::new(),
        metadata: ModelMetadata {
            title: None,
            author: None,
            creation_date: None,
            commentary: None,
        },
    };

    for item in ast.items {
        match item {
            AstNode::Hieroglyph(hieroglyph) => {
                if let Ok(mdc_code) = ManuelDeCodage::parse(&hieroglyph.sign_code) {
                    text.top_items.push(TopItem::Hieroglyph(Hieroglyph {
                        id: uuid::Uuid::new_v4(),
                        sign_code: mdc_code,
                        sub_type: HieroglyphSubType::Regular,
                        orientation: TextOrientation::Horizontal,
                        size: 1.0,
                        in_ligature: false,
                        position: HieroglyphPosition::Absolute { x: 0.0, y: 0.0 },
                        modifiers: hieroglyph
                            .modifiers
                            .into_iter()
                            .map(|m| Modifier {
                                name: m.name,
                                value: m.value,
                            })
                            .collect(),
                    }));
                }
            }
            AstNode::LineBreak => text.top_items.push(TopItem::LineBreak),
            AstNode::PageBreak => text.top_items.push(TopItem::PageBreak),
        }
    }

    Ok(text)
}
