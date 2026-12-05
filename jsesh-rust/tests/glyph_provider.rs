use jsesh_rust::{FileGlyphProvider, GlyphProvider};

#[test]
fn file_glyph_provider_loads_shape() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../jsesh-js/packages/glyphs/data");
    let provider = FileGlyphProvider::new(data_dir.to_str().unwrap()).expect("provider");
    assert!(provider.codes().len() > 100);
    let shape = provider.shape("A1").expect("shape A1");
    assert!(!shape.d.is_empty());
    assert_eq!(provider.canonical_code("A1"), "A1");
}
