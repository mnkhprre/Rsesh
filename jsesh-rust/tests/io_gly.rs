use jsesh_rust::{parse_mdc, read_gly, to_mdc, write_gly, TopItem};

#[test]
fn read_write_gly_round_trip() {
    let dir = std::env::temp_dir();
    let path = dir.join("jsesh_rust_io_test.gly");
    let doc = parse_mdc("A1 A2 G17").expect("parse");
    write_gly(path.to_str().unwrap(), &doc).expect("write");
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
fn read_real_gly_file() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../jsesh-texts/src/main/assets/jsesh-texts/O. DM 607.gly");
    let doc = read_gly(path.to_str().unwrap()).expect("read real gly");
    assert!(doc
        .top_items
        .iter()
        .any(|i| matches!(i, TopItem::Hieroglyph(_))));
}

#[test]
fn read_gly_preserves_nested_cadrat_structure_and_header() {
    let dir = std::env::temp_dir();
    let source_path = dir.join("jsesh_rust_structural_source.gly");
    let written_path = dir.join("jsesh_rust_structural_round_trip.gly");
    let source = "++JSesh_Info 2.0 +s\n++JSesh_page_title Test page +s\n+s A1*A2";
    std::fs::write(&source_path, source).expect("write fixture");

    let document = read_gly(source_path.to_str().unwrap()).expect("read source");
    assert_eq!(
        document.metadata.header_properties,
        vec![
            ("JSesh_Info".to_string(), "2.0".to_string()),
            ("JSesh_page_title".to_string(), "Test page".to_string()),
        ]
    );
    let TopItem::Cadrat(cadrat) = &document.top_items[0] else {
        panic!("expected structural cadrat, got {:?}", document.top_items);
    };
    assert_eq!(cadrat.h_boxes.len(), 1);
    assert_eq!(cadrat.h_boxes[0].elements.len(), 2);

    write_gly(written_path.to_str().unwrap(), &document).expect("write round trip");
    let reread = read_gly(written_path.to_str().unwrap()).expect("reread round trip");
    assert_eq!(to_mdc(&reread), to_mdc(&document));
    assert!(matches!(reread.top_items[0], TopItem::Cadrat(_)));

    let _ = std::fs::remove_file(source_path);
    let _ = std::fs::remove_file(written_path);
}
