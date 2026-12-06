//! Faz 3: `SignDatabase` over `sign-info.json`; no hardcoded sample data.

use jsesh_rust::signs::{create_sign_database, InMemorySignDatabase, SignDatabase};
use jsesh_rust::ManuelDeCodage;

#[test]
fn no_hardcoded_sample_data_remains() {
    // The hardcoded `load_sample_data` was removed; an empty db has no signs.
    let db = InMemorySignDatabase::new();
    assert!(db.list_signs().unwrap().is_empty());
}

#[test]
fn from_sign_info_json_maps_real_shape() {
    let json = r#"{
        "format": 1,
        "families": [["A","Man and his occupations"]],
        "signs": [
            {"c":"A1","b":1,"v":["i","z"],"t":["holding nothing","seated"],"var":[["A1A","PARTIAL"]],"d":"desc"},
            {"c":"G17","b":5,"v":[],"t":["owl"],"var":[],"d":""}
        ],
        "values": {}, "keyboard": {}, "tallNarrow": [], "lowBroad": [], "lowNarrow": []
    }"#;
    let db = InMemorySignDatabase::from_sign_info_json(json).expect("parse");
    assert_eq!(db.list_signs().unwrap().len(), 2);
    let a1 = db
        .get_sign_by_code(&ManuelDeCodage::parse("A1").unwrap())
        .unwrap();
    assert_eq!(a1.code.code, "A1");
    assert_eq!(a1.name_en, "holding nothing"); // t[0]
    assert!(a1.name_fr.is_none());
    assert!(a1.unicode.is_none());
    assert!(db.get_sign_by_name("holding nothing").is_ok());
    assert!(db
        .search_signs("owl")
        .unwrap()
        .iter()
        .any(|s| s.code.code == "G17"));
}

#[test]
fn create_sign_database_loads_full_sign_info_json() {
    let db = create_sign_database().expect("load sign-info.json");
    let signs = db.list_signs().unwrap();
    assert!(
        signs.len() > 6000,
        "expected ~6930 signs, got {}",
        signs.len()
    );
    assert!(db
        .get_sign_by_code(&ManuelDeCodage::parse("A1").unwrap())
        .is_ok());
}
