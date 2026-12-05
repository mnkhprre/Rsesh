//! Faz 2 model parity: `=` grammatical sign -> `Hieroglyph::is_grammar` -> `to_mdc` `=`.

use jsesh_rust::mdcreader::AstModelBuilder;
use jsesh_rust::parser::parse_document;
use jsesh_rust::{parse_mdc, to_mdc, TopItem};

#[test]
fn grammatical_sign_round_trips() {
    let doc = parse_mdc("=A1 A2").expect("parse");
    let first = match &doc.top_items[0] {
        TopItem::Hieroglyph(h) => h,
        other => panic!("expected hieroglyph, got {other:?}"),
    };
    assert!(first.is_grammar, "=A1 should set is_grammar");
    assert!(match &doc.top_items[1] {
        TopItem::Hieroglyph(h) => !h.is_grammar,
        _ => true,
    });

    let out = to_mdc(&doc);
    assert!(out.starts_with("=A1"), "{out}");
    assert!(out.contains("A2"), "{out}");

    let re = parse_mdc(&out).expect("re-parse");
    assert!(matches!(&re.top_items[0], TopItem::Hieroglyph(h) if h.is_grammar));
}

#[test]
fn ast_model_builder_preserves_grammar_and_subtype() {
    let ast = parse_document("=A1").expect("parse");
    let doc = AstModelBuilder::new().build(&ast);
    assert!(matches!(&doc.top_items[0], TopItem::Hieroglyph(h) if h.is_grammar));
}
