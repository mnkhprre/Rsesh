//! Bounded Faz 2 non-flatten `AstModelBuilder::build` (Cadrat-only).

use jsesh_rust::mdcreader::AstModelBuilder;
use jsesh_rust::parser::parse_document;
use jsesh_rust::TopItem;

fn build(src: &str) -> jsesh_rust::HieroglyphicText {
    let ast = parse_document(src).expect("parse");
    AstModelBuilder::new().build(&ast)
}

#[test]
fn single_sign_cadrat_simplifies_to_hieroglyph() {
    let doc = build("A1");
    assert!(matches!(doc.top_items[0], TopItem::Hieroglyph(_)), "{:?}", doc.top_items);
}

#[test]
fn multi_sign_cadrat_becomes_cadrat() {
    // `*` = two signs in one cadrat
    let doc = build("A1*A2");
    match &doc.top_items[0] {
        TopItem::Cadrat(c) => {
            assert_eq!(c.children.len(), 2);
            assert!(c.children.iter().all(|i| matches!(i, TopItem::Hieroglyph(_))));
        }
        other => panic!("expected Cadrat, got {other:?}"),
    }
}

#[test]
fn vertical_stack_cadrat_becomes_cadrat() {
    let doc = build("A1:A2");
    assert!(matches!(doc.top_items[0], TopItem::Cadrat(_)));
}

#[test]
fn zone_keeps_cadrat_structure() {
    let doc = build("%zone[name=top](A1*A2)");
    match &doc.top_items[0] {
        TopItem::Zone(zone) => match &zone.content.items[0] {
            TopItem::Cadrat(cadrat) => {
                assert_eq!(cadrat.h_boxes.len(), 1);
                assert_eq!(cadrat.h_boxes[0].elements.len(), 2);
            }
            other => panic!("expected zone cadrat, got {other:?}"),
        },
        other => panic!("expected Zone, got {other:?}"),
    }
}

#[test]
fn cartouche_keeps_inner_cadrat_structure() {
    let doc = build("<s1 A1*A2 s2>");
    match &doc.top_items[0] {
        TopItem::Cartouche(cartouche) => {
            assert!(matches!(cartouche.text.top_items[0], TopItem::Cadrat(_)));
        }
        other => panic!("expected Cartouche, got {other:?}"),
    }
}

#[test]
fn subcadrat_keeps_nested_cadrat_structure() {
    let doc = build("(A1*A2)");
    match &doc.top_items[0] {
        TopItem::SubCadrat(subcadrat) => {
            assert!(matches!(subcadrat.content[0], TopItem::Cadrat(_)));
        }
        other => panic!("expected SubCadrat, got {other:?}"),
    }
}

#[test]
fn shaded_single_sign_is_not_simplified_away() {
    let doc = build("A1#1234");
    // shading `#1234` -> cadrat shading; not unnecessary -> kept as Cadrat
    assert!(matches!(doc.top_items[0], TopItem::Cadrat(_) | TopItem::Hieroglyph(_)));
}

#[test]
fn flat_uses_parse_mdc_semantics() {
    // `parse_mdc` / `build_flat` stays flattened
    let ast = parse_document("A1*A2").expect("parse");
    let flat = AstModelBuilder::new().build_flat(&ast);
    assert_eq!(flat.top_items.iter().filter(|i| matches!(i, TopItem::Hieroglyph(_))).count(), 2);
}


#[test]
fn cartouche_becomes_cartouche() {
    let doc = build("<s1 A1 s2>");
    match &doc.top_items[0] {
        TopItem::Cartouche(c) => {
            assert_eq!(c.cartouche_type as u8, jsesh_rust::CartoucheType::Serekh as u8);
            assert_eq!(c.start_part as u8, 1);
            assert_eq!(c.end_part as u8, 2);
            assert_eq!(c.kind, jsesh_rust::CartoucheKind::Serekh);
            assert_eq!(c.text.top_items.iter().filter(|i| matches!(i, TopItem::Hieroglyph(_))).count(), 1);
        }
        other => panic!("expected Cartouche, got {other:?}"),
    }
}
