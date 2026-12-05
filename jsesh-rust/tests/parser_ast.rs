//! Tests for the literal MdC parser layer (lexer + AST + recursive-descent
//! parser), which must not depend on the document model.

use jsesh_rust::parser::{lex, parse_document, AstNode, Token};

#[test]
fn lexer_splits_compound_tokens_and_breaks() {
    let tokens = lex("A1-A2 - G17 .. N35");
    assert_eq!(tokens.len(), 6);

    assert!(matches!(tokens[0], Token::Sign { ref code, .. } if code == "A1"));
    assert!(matches!(tokens[1], Token::Sign { ref code, .. } if code == "A2"));
    assert!(matches!(tokens[2], Token::LineBreak));
    assert!(matches!(tokens[3], Token::Sign { ref code, .. } if code == "G17"));
    assert!(matches!(tokens[4], Token::PageBreak));
    assert!(matches!(tokens[5], Token::Sign { ref code, .. } if code == "N35"));
}

#[test]
fn lexer_skips_jsesh_headers_and_number_annotations() {
    let tokens = lex("++JSesh_Info 1.0 +s\nA1 1234 G17");
    assert_eq!(tokens.len(), 2);
    assert!(matches!(tokens[0], Token::Sign { ref code, .. } if code == "A1"));
    assert!(matches!(tokens[1], Token::Sign { ref code, .. } if code == "G17"));
}

#[test]
fn parser_builds_ast_with_modifiers() {
    let ast = parse_document(r"A1~ - B2\R270");
    assert_eq!(ast.items.len(), 3);

    match &ast.items[0] {
        AstNode::Hieroglyph(h) => {
            assert_eq!(h.sign_code, "A1");
            assert_eq!(h.modifiers.len(), 1);
            assert_eq!(h.modifiers[0].name, "shading");
        }
        other => panic!("expected hieroglyph, got {other:?}"),
    }
    assert!(matches!(ast.items[1], AstNode::LineBreak));
    match &ast.items[2] {
        AstNode::Hieroglyph(h) => {
            assert_eq!(h.sign_code, "B2");
            assert_eq!(h.modifiers.len(), 1);
            assert_eq!(h.modifiers[0].value.as_deref(), Some("R270"));
        }
        other => panic!("expected hieroglyph, got {other:?}"),
    }
}
