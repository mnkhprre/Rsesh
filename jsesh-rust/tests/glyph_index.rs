use jsesh_rust::load_glyph_index;

#[test]
fn load_exported_glyph_index() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../jsesh-js/packages/glyphs/data/glyph-index.json");
    let idx = load_glyph_index(path.to_str().unwrap()).expect("load glyph-index.json");
    assert!(!idx.is_empty());
    assert!(idx.len() > 100, "expected many signs, got {}", idx.len());
    assert!(idx.codes().iter().any(|c| c == "A1"), "A1 should exist");
}
