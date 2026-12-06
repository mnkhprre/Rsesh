use jsesh_rust::{parse_mdc, read_gly, write_gly, TopItem};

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
