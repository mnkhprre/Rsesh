use jsesh_rust::{parse_mdc, to_mdc, TopItem};

#[test]
fn to_mdc_emits_hieroglyphs_and_breaks() {
    let doc = parse_mdc("A1 A2 ! G17 !! N35").expect("parse");
    let out = to_mdc(&doc);
    assert!(out.contains("A1"));
    assert!(out.contains("A2"));
    assert!(out.contains("!"));
    assert!(out.contains("G17"));
    assert!(out.contains("!!"));
    assert!(out.contains("N35"));
}

#[test]
fn round_trip_simple_mdc_preserves_signs() {
    let doc = parse_mdc("A1 A2 G17").expect("parse");
    let out = to_mdc(&doc);
    let re = parse_mdc(&out).expect("re-parse");
    let count = re
        .top_items
        .iter()
        .filter(|i| matches!(i, TopItem::Hieroglyph(_)))
        .count();
    assert_eq!(count, 3);
}
