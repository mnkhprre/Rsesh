//! Faz 2 `io`: `embedded-signs` header + base64 (no external crate).

use jsesh_rust::base64;
use jsesh_rust::embedded_signs::*;

#[test]
fn base64_round_trip_and_decode() {
    assert_eq!(base64::encode(b"hello"), "aGVsbG8=");
    assert_eq!(base64::encode(b"hi"), "aGk=");
    assert_eq!(base64::encode(b"h"), "aA==");
    assert_eq!(base64::decode("aGVsbG8=").unwrap(), b"hello");
    assert_eq!(base64::decode("aGk=").unwrap(), b"hi");
    assert_eq!(
        base64::decode_to_string("aGVsbG8=").as_deref(),
        Some("hello")
    );
    assert!(base64::decode("!!!not base64").is_none());
}

#[test]
fn embedded_sign_id_rules() {
    assert_eq!(embedded_sign_id("sign12"), Some(12));
    assert_eq!(embedded_sign_id("sign1"), Some(1));
    assert_eq!(embedded_sign_id("sign0"), None); // [1-9]
    assert_eq!(embedded_sign_id("sign"), None);
    assert_eq!(embedded_sign_id("A1"), None);
    assert!(is_embedded_sign_code("sign12"));
    assert!(!is_embedded_sign_code("A1"));
}

#[test]
fn reads_embedded_signs_from_map_skipping_malformed() {
    let svg = base64::encode(b"<svg/>");
    let desc = base64::encode("un crochet".as_bytes());
    let rendering = base64::encode(br#"{"w":1,"h":1,"d":"","zones":[]}"#);
    let map = vec![
        ("JSesh_Info".to_string(), "2.0".to_string()),
        ("JSesh_max_embedded_sign_id".to_string(), "3".to_string()),
        // valid: variantOf=-, v0, base64 desc, svg, rendering
        (
            format!("JSesh_embedded_sign_sign1"),
            format!("- v0 {desc} {svg} {rendering}"),
        ),
        // valid variantOf
        (
            format!("JSesh_embedded_sign_sign2"),
            format!("A1 v0 - {svg} {rendering}"),
        ),
        // malformed: wrong version
        (
            format!("JSesh_embedded_sign_sign3"),
            format!("- vX - {svg} {rendering}"),
        ),
        // malformed: wrong arity
        (
            format!("JSesh_embedded_sign_sign4"),
            format!("- v0 - {svg}"),
        ),
        // not an embedded sign key
        ("JSesh_linegap".to_string(), "10".to_string()),
    ];
    let signs = embedded_signs_from_map(&map);
    assert_eq!(signs.max_id, 3); // max(declared=3, seen=2)
    assert_eq!(signs.signs.len(), 2);
    assert_eq!(signs.signs[0].code, "sign1");
    assert_eq!(signs.signs[0].description, "un crochet");
    assert_eq!(signs.signs[0].variant_of, None);
    assert_eq!(signs.signs[1].variant_of.as_deref(), Some("A1"));
    // svg base64 kept as-is; decodes byte-for-byte
    assert_eq!(embedded_sign_svg(&signs.signs[0]), b"<svg/>");
    let r = embedded_sign_rendering(&signs.signs[0]).expect("rendering");
    assert_eq!(r.w, 1.0);
    assert_eq!(next_embedded_sign_code(&signs), "sign4");
}

#[test]
fn embedded_signs_to_map_round_trips() {
    let svg = base64::encode(b"<svg/>");
    let rendering = base64::encode(br#"{"w":1,"h":1,"d":"","zones":[]}"#);
    let signs = EmbeddedSigns {
        max_id: 1,
        signs: vec![EmbeddedSign {
            code: "sign1".to_string(),
            variant_of: None,
            description: String::new(),
            svg: svg.clone(),
            rendering: rendering.clone(),
        }],
    };
    let map = embedded_signs_to_map(&signs);
    assert!(map
        .iter()
        .any(|(k, v)| k == "JSesh_max_embedded_sign_id" && v == "1"));
    let entry = map
        .iter()
        .find(|(k, _)| k == "JSesh_embedded_sign_sign1")
        .unwrap();
    // Like Java, the rendering is computed again from the SVG when saving.
    let java_rendering = base64::encode(
        br#"{"w":0,"h":0,"d":"","zones":[[0,0,0,0,"ec"],[0,0,0,0,"st"],[0,0,0,19,"cb"]]}"#,
    );
    assert_ne!(rendering, java_rendering);
    assert_eq!(entry.1, format!("- v0 - {svg} {java_rendering}"));
    let back = embedded_signs_from_map(&map);
    let mut expected = signs.clone();
    expected.signs[0].rendering = java_rendering;
    assert_eq!(back, expected);
}

#[test]
fn embedded_signs_to_map_sorts_keys_like_java_tree_map() {
    let svg = base64::encode(b"<svg/>");
    let sign = |code: &str| EmbeddedSign {
        code: code.to_string(),
        variant_of: None,
        description: String::new(),
        svg: svg.clone(),
        rendering: String::new(),
    };
    let signs = EmbeddedSigns {
        max_id: 10,
        signs: vec![sign("sign2"), sign("sign9"), sign("sign10")],
    };
    let keys: Vec<String> = embedded_signs_to_map(&signs).into_iter().map(|(k, _)| k).collect();
    assert_eq!(
        keys,
        [
            "JSesh_embedded_sign_sign10",
            "JSesh_embedded_sign_sign2",
            "JSesh_embedded_sign_sign9",
            "JSesh_max_embedded_sign_id",
        ]
    );
}
