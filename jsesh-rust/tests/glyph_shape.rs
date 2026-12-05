use jsesh_rust::{file_name_for_code, load_glyph_shape};

#[test]
fn file_name_for_code_matches_jsesh() {
    assert_eq!(file_name_for_code("A1"), "_a1");
    assert_eq!(file_name_for_code("G17"), "_g17");
    assert_eq!(file_name_for_code("nfr"), "nfr");
    assert_eq!(file_name_for_code("A1A"), "_a1_a");
}

#[test]
fn load_real_glyph_shape() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../jsesh-js/packages/glyphs/data/glyphs");
    let shape = load_glyph_shape(dir.to_str().unwrap(), "A1").expect("load shape");
    assert!(!shape.d.is_empty(), "SVG path data should not be empty");
}
