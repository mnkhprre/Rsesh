//! Faz 2 canonical `MdCModelWriter` + round-trip.

use jsesh_rust::{parse_mdc, to_mdc, to_mdc_document, TopItem};

fn hieroglyphs(doc: &jsesh_rust::HieroglyphicText) -> Vec<String> {
    doc.top_items
        .iter()
        .filter_map(|i| match i {
            TopItem::Hieroglyph(h) => Some(h.sign_code.code.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn canonical_breaks_tabs_and_text() {
    let doc = parse_mdc("A1 ! A2 !! N35 ?12 {l0,100} +l hello +s").expect("parse");
    let out = to_mdc(&doc);
    assert!(out.contains('!'), "{out}");
    assert!(out.contains("!!"), "{out}");
    assert!(out.contains("?12"), "{out}");
    assert!(out.contains("{l0,100}"), "{out}");
    assert!(out.contains("+l hello +s"), "{out}");
}

#[test]
fn round_trip_preserves_signs_and_breaks() {
    let src = "A1 A2 G17 ! N35 !! A1";
    let doc = parse_mdc(src).expect("parse");
    let out = to_mdc(&doc);
    let re = parse_mdc(&out).expect("re-parse");
    assert_eq!(hieroglyphs(&re), vec!["A1", "A2", "G17", "N35", "A1"]);
    assert!(re.top_items.iter().any(|i| matches!(i, TopItem::LineBreak)));
    assert!(re.top_items.iter().any(|i| matches!(i, TopItem::PageBreak)));
}

#[test]
fn round_trip_preserves_sign_modifiers() {
    let doc = parse_mdc(r"A1\R270 A1\shading").expect("parse");
    let out = to_mdc(&doc);
    assert!(out.contains(r"A1\R270"), "{out}");
    assert!(out.contains(r"A1\shading"), "{out}");
    let re = parse_mdc(&out).expect("re-parse");
    let mods = re
        .top_items
        .iter()
        .filter_map(|i| match i {
            TopItem::Hieroglyph(h) => Some(h.modifiers.len()),
            _ => None,
        })
        .sum::<usize>();
    assert_eq!(mods, 2);
}

#[test]
fn to_mdc_document_emits_header_and_start_marker() {
    let doc = parse_mdc("A1 A2").expect("parse");
    let out = to_mdc_document(&doc);
    assert!(out.starts_with("++JSesh_Info 2.0 +s"), "{out}");
    assert!(out.contains("+s A1 A2"), "{out}");
    // re-parse the emitted document
    let re = parse_mdc(&out).expect("re-parse document");
    assert_eq!(hieroglyphs(&re), vec!["A1", "A2"]);
}
