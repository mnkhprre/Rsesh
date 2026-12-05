use jsesh_rust::{parse_mdc, TopItem};

#[test]
fn parse_gebel_barkal_stela_sample() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../jsesh-texts/src/main/assets/jsesh-texts/Urk.IV.1228.5-1243.8(Gebel Barkal Stela of Thutmose III).gly");
    let text = std::fs::read_to_string(&path).expect("read sample gly");
    let doc = parse_mdc(&text).expect("parse sample gly");
    let glyphs = doc
        .top_items
        .iter()
        .filter(|i| matches!(i, TopItem::Hieroglyph(_)))
        .count();
    // Basic parser should still extract a substantial number of signs from this large text.
    assert!(glyphs > 100, "expected many hieroglyphs, got {glyphs}");
}
