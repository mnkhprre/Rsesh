use jsesh_rust::{
    base64,
    embedded_signs::{EmbeddedSign, EmbeddedSigns},
    FileGlyphProvider, GlyphProvider, HorizontalGravity, VerticalGravity,
};

#[test]
fn file_glyph_provider_loads_shape() {
    let data_dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../jsesh-js/packages/glyphs/data");
    let provider = FileGlyphProvider::new(data_dir.to_str().unwrap()).expect("provider");
    assert!(provider.codes().len() > 100);
    let shape = provider.shape("A1").expect("shape A1");
    assert!(!shape.d.is_empty());
    assert_eq!(provider.canonical_code("A1"), "A1");
    assert_eq!(provider.canonical_code("nfr"), "F35");
    assert_eq!(provider.canonical_code("O29V"), "O29v");
    assert_eq!(provider.canonical_code("aAv"), "O29v");

    let (w, h) = provider.size("A1").expect("A1 size");
    assert!(w > 0.0 && h > 0.0);

    let zone = provider.ligature_zone("A1", 0).expect("A1 zone 0");
    assert_eq!(zone.horizontal_gravity, HorizontalGravity::End);
    assert_eq!(zone.vertical_gravity, VerticalGravity::Center);

    let lig = provider
        .ligature_positions(&["i", "i"])
        .expect("M17+M17 ligature");
    assert_eq!(lig.len(), 2);
    assert_eq!(lig[1].scale, 100.0);
}

#[test]
fn file_glyph_provider_serves_embedded_sign_shape_size_and_zone() {
    let data_dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../jsesh-js/packages/glyphs/data");
    let rendering = base64::encode(
        br#"{"w":12.5,"h":18.0,"d":"M 0 0 L 10 10 Z","zones":[[1.0,2.0,3.0,4.0,"ec"],null,null]}"#,
    );
    let embedded = EmbeddedSigns {
        max_id: 1,
        signs: vec![EmbeddedSign {
            code: "sign1".to_string(),
            variant_of: Some("A1".to_string()),
            description: "custom".to_string(),
            svg: String::new(),
            rendering,
        }],
    };
    let provider = FileGlyphProvider::new(data_dir.to_str().unwrap())
        .expect("provider")
        .with_embedded_signs(embedded);
    assert_eq!(provider.canonical_code("sign1"), "sign1");
    assert!(provider.codes().iter().any(|c| c == "sign1"));
    assert_eq!(provider.size("sign1"), Some((12.5, 18.0)));
    assert_eq!(provider.shape("sign1").unwrap().d, "M 0 0 L 10 10 Z");
    let zone = provider.ligature_zone("sign1", 0).expect("embedded zone");
    assert_eq!(zone.horizontal_gravity, HorizontalGravity::End);
    assert_eq!(zone.vertical_gravity, VerticalGravity::Center);
}
