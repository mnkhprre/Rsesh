use jsesh_rust::{parse_mdc, HieroglyphicText, RunningAnnotation, TopItem};

#[test]
fn model_json_round_trip() {
    let doc = parse_mdc("A1 A2 G17 ! N35").expect("parse");
    let json = serde_json::to_string(&doc).expect("serialize");
    let back: HieroglyphicText = serde_json::from_str(&json).expect("deserialize");
    let count = back
        .top_items
        .iter()
        .filter(|i| matches!(i, TopItem::Hieroglyph(_)))
        .count();
    assert_eq!(count, 4);
    assert!(back
        .top_items
        .iter()
        .any(|i| matches!(i, TopItem::LineBreak(_))));
}

#[test]
fn new_variants_serialize() {
    let doc = parse_mdc("A1 !! N35").expect("parse");
    let json = serde_json::to_string(&doc).expect("serialize");
    assert!(json.contains("PageBreak"), "json={json}");
}

#[test]
fn running_annotation_defaults_deserialize_legacy_model_json() {
    let value = serde_json::json!({
        "id": "00000000-0000-0000-0000-000000000001",
        "text": "",
        "annotation_kind": "Haplography",
        "position": "Full"
    });
    let annotation: RunningAnnotation = serde_json::from_value(value).expect("deserialize");
    assert_eq!(annotation.percent, 100);
    assert!(!annotation.fill);
}
