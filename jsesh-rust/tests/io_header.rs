//! Faz 2 `io`: JSesh `++JSesh_… +s` header reading/writing + UTF-8 BOM.

use jsesh_rust::io::{parse_jsesh_header, write_jsesh_header, HEADER_VERSION, JSESH_INFO_PREFIX};
use jsesh_rust::{parse_mdc, read_gly, write_gly, TopItem};

#[test]
fn write_jsesh_header_emits_info_first_and_preserves_version_until_changed() {
    let props = vec![
        (
            "JSesh_page_direction".to_string(),
            "LEFTTORIGHT".to_string(),
        ),
        ("JSesh_Info".to_string(), "1.0".to_string()),
    ];
    let header = write_jsesh_header(&props);
    assert!(header.starts_with(&format!("{JSESH_INFO_PREFIX}Info 1.0 +s\n")));
    assert!(header.contains("++JSesh_page_direction LEFTTORIGHT +s\n"));
    // a provided JSesh_Info is not duplicated
    assert_eq!(header.matches("JSesh_Info").count(), 1);

    let default_header = write_jsesh_header(&[(
        "JSesh_page_direction".to_string(),
        "LEFTTORIGHT".to_string(),
    )]);
    assert!(default_header.starts_with(&format!("{JSESH_INFO_PREFIX}Info {HEADER_VERSION} +s\n")));
}

#[test]
fn parse_jsesh_header_reads_properties_and_body() {
    let src = "++JSesh_Info 2.0 +s\n++JSesh_page_direction LEFTTORIGHT +s\nA1 A2";
    let (props, body) = parse_jsesh_header(src);
    assert_eq!(props.len(), 2);
    assert_eq!(props[0], ("JSesh_Info".to_string(), "2.0".to_string()));
    assert_eq!(
        props[1],
        (
            "JSesh_page_direction".to_string(),
            "LEFTTORIGHT".to_string()
        )
    );
    assert_eq!(body, "A1 A2");
}

#[test]
fn parse_jsesh_header_keeps_spaces_in_value_and_strips_bom() {
    let src = "\u{feff}++JSesh_page_title My Title +s\nA1";
    let (props, body) = parse_jsesh_header(src);
    assert_eq!(
        props[0],
        ("JSesh_page_title".to_string(), "My Title".to_string())
    );
    assert_eq!(body, "A1");
}

#[test]
fn header_round_trips_through_write_and_parse() {
    let props = vec![("JSesh_line_skip".to_string(), "6.0".to_string())];
    let written = write_jsesh_header(&props) + "A1";
    let (read_back, body) = parse_jsesh_header(&written);
    assert!(read_back
        .iter()
        .any(|(k, v)| k == "JSesh_line_skip" && v == "6.0"));
    assert_eq!(body, "A1");
}

#[test]
fn write_gly_emits_header_and_read_gly_round_trips() {
    let dir = std::env::temp_dir();
    let path = dir.join("jsesh_rust_io_header_test.gly");
    let doc = parse_mdc("A1 A2 G17").expect("parse");
    write_gly(path.to_str().unwrap(), &doc).expect("write");

    let raw = std::fs::read_to_string(&path).expect("read raw");
    assert!(raw.starts_with("++JSesh_Info 2.0 +s"), "raw={raw}");

    let back = read_gly(path.to_str().unwrap()).expect("read");
    let count = back
        .top_items
        .iter()
        .filter(|i| matches!(i, TopItem::Hieroglyph(_)))
        .count();
    assert_eq!(count, 3);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn default_gly_header_matches_original_jsesh_output() {
    let text = parse_mdc("A1").expect("parse");
    let saved = jsesh_rust::to_mdc_document(&text);
    let expected = concat!(
        "++JSesh_Info 2.0 +s\n",
        "++JSesh_alphabetic_text_baseline 4.0 +s\n",
        "++JSesh_cartouche_line_width 1.0 +s\n",
        "++JSesh_cartouchelinewidth 5.555556 +s\n",
        "++JSesh_centresmallsigns no +s\n",
        "++JSesh_column_skip 8.0 +s\n",
        "++JSesh_columngap 44.444444 +s\n",
        "++JSesh_columnquadratgap 11.111111 +s\n",
        "++JSesh_dir lr +s\n",
        "++JSesh_fit_lone_signs true +s\n",
        "++JSesh_fitsigns yes +s\n",
        "++JSesh_honourmaxquadratwidth yes +s\n",
        "++JSesh_innerquadratgap 11.111111 +s\n",
        "++JSesh_layout lines +s\n",
        "++JSesh_limit_quadrat_width_in_lines true +s\n",
        "++JSesh_line_skip 6.0 +s\n",
        "++JSesh_linegap 33.333333 +s\n",
        "++JSesh_max_quadrantHeight 18.0 +s\n",
        "++JSesh_max_quadrant_width 22.0 +s\n",
        "++JSesh_page_direction LEFT_TO_RIGHT +s\n",
        "++JSesh_page_orientation HORIZONTAL +s\n",
        "++JSesh_quadratgap 11.111111 +s\n",
        "++JSesh_quadratheight 100 +s\n",
        "++JSesh_quadratwidth 122.222222 +s\n",
        "++JSesh_redsigns colour +s\n",
        "++JSesh_retrograde no +s\n",
        "++JSesh_shading gray +s\n",
        "++JSesh_signheight 100 +s\n",
        "++JSesh_small_body_scale_limit 12.0 +s\n",
        "++JSesh_small_sign_centered false +s\n",
        "++JSesh_small_skip 2.0 +s\n",
        "++JSesh_smallbodylimit 12 +s\n",
        "++JSesh_smalltextsize 40 +s\n",
        "++JSesh_standard_sign_height 18.0 +s\n",
        "++JSesh_textbaseline 22.222222 +s\n",
        "++JSesh_underlinegap 11.111111 +s\n",
        "++JSesh_uniformquadratscaling no +s\n",
        "++JSesh_unit 18 +s\n",
        "++JSesh_use_lines_for_shading false +s\n",
    );
    let (properties, _) = parse_jsesh_header(&saved);
    assert_eq!(write_jsesh_header(&properties), expected);
}
