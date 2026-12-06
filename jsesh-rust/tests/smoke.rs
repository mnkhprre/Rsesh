use jsesh_rust::{add_hieroglyph_to_document, parse_mdc, ChangeObserver, TopItem};

#[test]
fn parse_simple_mdc() {
    let doc = parse_mdc("A1 A2 G17").expect("parse");
    assert_eq!(doc.top_items.len(), 3);
}

#[test]
fn add_hieroglyph_updates_model() {
    let mut doc = parse_mdc("A1").expect("parse");
    add_hieroglyph_to_document(&mut doc, "G17").expect("add");
    assert_eq!(doc.top_items.len(), 2);
    match &doc.top_items[1] {
        TopItem::Hieroglyph(h) => assert_eq!(h.sign_code.code, "G17"),
        _ => panic!("expected hieroglyph"),
    }
}

#[test]
fn change_observer_records_add() {
    let doc = parse_mdc("A1").expect("parse");
    let mut obs = ChangeObserver::new(100);
    let h = match &doc.top_items[0] {
        TopItem::Hieroglyph(h) => h.clone(),
        _ => panic!("expected hieroglyph"),
    };
    obs.record_add(h, 0);
    assert!(!obs.changes().is_empty());
    assert!(obs.can_undo());
}

#[test]
fn parse_real_gly_sample_does_not_panic() {
    // Small real JSesh text sample (from jsesh-texts). The Rust parser is still basic,
    // but it should skip headers and extract some sign codes without error.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../jsesh-texts/src/main/assets/jsesh-texts/O. DM 607.gly");
    let text = std::fs::read_to_string(&path).expect("read sample gly");
    let doc = parse_mdc(&text).expect("parse sample gly");
    let glyphs = doc
        .top_items
        .iter()
        .filter(|i| matches!(i, TopItem::Hieroglyph(_)))
        .count();
    assert!(glyphs > 0, "expected at least one hieroglyph, got {glyphs}");
}
