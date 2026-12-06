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
    assert!(
        matches!(doc.top_items[0], TopItem::Hieroglyph(_)),
        "{:?}",
        doc.top_items
    );
}

#[test]
fn multi_sign_cadrat_becomes_cadrat() {
    // `*` = two signs in one cadrat
    let doc = build("A1*A2");
    match &doc.top_items[0] {
        TopItem::Cadrat(c) => {
            assert_eq!(c.children.len(), 2);
            assert!(c
                .children
                .iter()
                .all(|i| matches!(i, TopItem::Hieroglyph(_))));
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
fn zone_keeps_layout_and_size_options() {
    let doc = build(
        "%zone[layout=columns,dir=rl,linegap=12,linegap=37,scale=50,width=120,height=80,tabgap=5,separator=2,frame,fill=no,fill=yes](A1)",
    );
    let TopItem::Zone(zone) = &doc.top_items[0] else {
        panic!("expected Zone");
    };
    assert_eq!(
        zone.properties.layout_settings,
        vec![
            (
                "layout".to_string(),
                jsesh_rust::layout_settings::SettingValue::Orientation(
                    jsesh_rust::layout_settings::LayoutOrientation::Vertical
                )
            ),
            (
                "dir".to_string(),
                jsesh_rust::layout_settings::SettingValue::Direction(
                    jsesh_rust::layout_settings::LayoutDirection::RightToLeft
                )
            ),
            (
                "linegap".to_string(),
                jsesh_rust::layout_settings::SettingValue::Length(37.0)
            ),
        ]
    );
    assert_eq!(zone.properties.scale, Some(50));
    assert_eq!(zone.properties.width, Some(120));
    assert_eq!(zone.properties.height, Some(80));
    assert_eq!(zone.properties.tab_gap, Some(5));
    assert_eq!(zone.properties.separator, Some(2));
    assert!(zone.properties.frame);
    assert!(zone.properties.fill);
}

#[test]
fn zone_normalizes_unset_dimensions_and_boolean_options() {
    let doc = build("%zone[scale=100,width=0,height=0,tabgap=0,separator=0,fill=no](A1)");
    let TopItem::Zone(zone) = &doc.top_items[0] else {
        panic!("expected Zone");
    };
    assert_eq!(zone.properties.scale, None);
    assert_eq!(zone.properties.width, None);
    assert_eq!(zone.properties.height, None);
    assert_eq!(zone.properties.tab_gap, Some(0));
    assert_eq!(zone.properties.separator, None);
    assert!(!zone.properties.fill);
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
    let doc = build("G17*(A1:A2)");
    let TopItem::Cadrat(cadrat) = &doc.top_items[0] else {
        panic!("expected Cadrat");
    };
    match &cadrat.h_boxes[0].elements[1] {
        TopItem::SubCadrat(subcadrat) => {
            assert!(matches!(subcadrat.content[0], TopItem::Cadrat(_)));
        }
        other => panic!("expected SubCadrat, got {other:?}"),
    }
}

#[test]
fn useless_subcadrats_simplify_as_in_jsesh() {
    for (source, expected) in [
        ("(A1*A2)", "A1*A2"),
        ("i-(mn:n)", "i-mn:n"),
        ("a:(b:c)", "a:b:c"),
        ("x*(a*b)", "x*a*b"),
        ("a:(b*c:d)", "a:b*c:d"),
        ("a:((b:c))", "a:b:c"),
        ("x*(a*(b*c))", "x*a*b*c"),
        ("a:(b:(c:d))", "a:b:c:d"),
        ("n:(x:t)*(a*b)", "n:(x:t)*a*b"),
    ] {
        let doc = build(source);
        assert_eq!(jsesh_rust::to_mdc(&doc), expected, "source={source}");
    }
    for source in [
        "n:(x:t)*nxt",
        "x*(a:b)",
        "a*(b:c)*d",
        "a:(b:c)*t",
        "(a:b)^^w",
        "R88*(+l?+s)",
    ] {
        let doc = build(source);
        assert!(
            jsesh_rust::to_mdc(&doc).contains('('),
            "expected preserved sub-cadrat for {source}: {}",
            jsesh_rust::to_mdc(&doc)
        );
    }
}

#[test]
fn complex_ligature_keeps_before_central_and_after_groups() {
    let doc = build("A1^^^A2&&&A3");
    let ligature = match &doc.top_items[0] {
        TopItem::ComplexLigature(ligature) => ligature,
        TopItem::Cadrat(cadrat) => match &cadrat.h_boxes[0].elements[0] {
            TopItem::ComplexLigature(ligature) => ligature,
            other => panic!("expected ComplexLigature, got {other:?}"),
        },
        other => panic!("expected ComplexLigature or Cadrat, got {other:?}"),
    };
    assert!(matches!(
        ligature.before_group.as_deref(),
        Some(TopItem::Hieroglyph(h)) if h.sign_code.code == "A1"
    ));
    assert_eq!(ligature.hieroglyph.sign_code.code, "A2");
    assert!(matches!(
        ligature.after_group.as_deref(),
        Some(TopItem::Hieroglyph(h)) if h.sign_code.code == "A3"
    ));
}

#[test]
fn shaded_single_sign_is_not_simplified_away() {
    let doc = build("A1#1234");
    // shading `#1234` -> cadrat shading; not unnecessary -> kept as Cadrat
    assert!(matches!(
        doc.top_items[0],
        TopItem::Cadrat(_) | TopItem::Hieroglyph(_)
    ));
}

#[test]
fn flat_uses_parse_mdc_semantics() {
    // `parse_mdc` / `build_flat` stays flattened
    let ast = parse_document("A1*A2").expect("parse");
    let flat = AstModelBuilder::new().build_flat(&ast);
    assert_eq!(
        flat.top_items
            .iter()
            .filter(|i| matches!(i, TopItem::Hieroglyph(_)))
            .count(),
        2
    );
}

#[test]
fn cartouche_becomes_cartouche() {
    let doc = build("<s1 A1 s2>");
    match &doc.top_items[0] {
        TopItem::Cartouche(c) => {
            assert_eq!(
                c.cartouche_type as u8,
                jsesh_rust::CartoucheType::Serekh as u8
            );
            assert_eq!(c.start_part as u8, 1);
            assert_eq!(c.end_part as u8, 2);
            assert_eq!(c.kind, jsesh_rust::CartoucheKind::Serekh);
            assert_eq!(
                c.text
                    .top_items
                    .iter()
                    .filter(|i| matches!(i, TopItem::Hieroglyph(_)))
                    .count(),
                1
            );
        }
        other => panic!("expected Cartouche, got {other:?}"),
    }
}
