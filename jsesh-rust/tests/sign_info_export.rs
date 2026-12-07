use jsesh_rust::glyphs::load_glyph_index;
use jsesh_rust::sign_info_export::export_sign_info;
use jsesh_rust::sign_info_xml::system_sign_descriptions_xml;
use std::path::Path;

#[test]
fn exported_sign_info_matches_java_fixture() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let index = load_glyph_index(
        root.join("data/glyphs-data/glyph-index.json")
            .to_str()
            .expect("UTF-8 path"),
    )
    .expect("load glyph-index.json");
    let exported =
        export_sign_info(system_sign_descriptions_xml(), &index).expect("export sign-info.json");
    let expected = std::fs::read_to_string(root.join("data/glyphs-data/sign-info.json"))
        .expect("read the Java-generated sign-info.json");

    if exported.json != expected {
        let position = exported
            .json
            .bytes()
            .zip(expected.bytes())
            .position(|(generated, reference)| generated != reference)
            .unwrap_or_else(|| exported.json.len().min(expected.len()));
        let start = position.saturating_sub(80);
        panic!(
            "sign-info.json differs at byte {position}\n  generated: {:?}\n  reference: {:?}",
            &exported.json[start..(position + 80).min(exported.json.len())],
            &expected[start..(position + 80).min(expected.len())]
        );
    }
    assert!(exported.sign_count > 6000, "unexpected sign count");
}
