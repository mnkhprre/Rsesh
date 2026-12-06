use jsesh_rust::{parse_mdc, TopItem};

#[test]
fn header_lines_are_skipped() {
    let mdc = "++JSesh_Info 1.0 +s\n++JSesh_line_skip 6.0 +s\nA1 A2 G17";
    let doc = parse_mdc(mdc).expect("parse");
    assert!(doc
        .top_items
        .iter()
        .any(|i| matches!(i, TopItem::Hieroglyph(_))));
}

#[test]
fn breaks_are_emitted() {
    let doc = parse_mdc("A1 - A2 ! N35 !! A1").expect("parse");
    assert!(doc
        .top_items
        .iter()
        .any(|i| matches!(i, TopItem::LineBreak(_))));
    assert!(doc
        .top_items
        .iter()
        .any(|i| matches!(i, TopItem::PageBreak(_))));
}

#[test]
fn basic_modifiers_are_captured_on_hieroglyph() {
    let doc = parse_mdc(r"A1\shading A1\R270 A1\B10").expect("parse");
    let hieroglyphs: Vec<_> = doc
        .top_items
        .iter()
        .filter_map(|i| match i {
            TopItem::Hieroglyph(h) => Some(h),
            _ => None,
        })
        .collect();
    assert!(!hieroglyphs.is_empty(), "expected hieroglyphs");
    // at least one parsed sign should carry a modifier
    assert!(hieroglyphs.iter().any(|h| !h.modifiers.is_empty()));
}

#[test]
fn compound_tokens_split_into_signs() {
    let doc = parse_mdc("A1-A2-G17").expect("parse");
    let count = doc
        .top_items
        .iter()
        .filter(|i| matches!(i, TopItem::Hieroglyph(_)))
        .count();
    assert_eq!(count, 3);
}
