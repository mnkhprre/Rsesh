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

#[test]
fn full_sign_info_and_database_queries_match_sign_info_json() {
    let db = create_sign_database().expect("load sign-info.json");

    let families = db.list_sign_families().unwrap();
    assert_eq!(families[0].0, "A");
    assert!(families.iter().any(|(c, _)| c == "Aa"));

    let a1 = db
        .get_sign_by_code(&ManuelDeCodage::parse("A1").unwrap())
        .unwrap();
    assert_eq!(a1.family.as_deref(), Some("A"));
    assert!(a1.always_displayed);
    assert!(a1.values.iter().any(|v| v == "i"));
    assert!(a1.tags.iter().any(|t| t == "seated"));
    assert!(a1.variants.iter().any(|v| v.code == "A1B"));
    assert!(!a1.description.is_empty());

    let all_a = db.codes_for_family("A", true).unwrap();
    let basic_a = db.codes_for_family("A", false).unwrap();
    assert_eq!(&all_a[..2], &["A1", "A1A"]);
    assert!(basic_a.contains(&"A1".to_string()));
    assert!(!basic_a.contains(&"A1A".to_string()));
    assert!(basic_a.len() < all_a.len());
    assert!(!all_a.contains(&"Aa1".to_string()));
    assert!(all_a.contains(&"US1A6BEXTU".to_string()));

    let a5 = db
        .get_sign_by_code(&ManuelDeCodage::parse("A5").unwrap())
        .unwrap();
    assert!(a5.contains.contains(&"O38".to_string()));
    assert!(db.signs_containing("O38").contains(&"A5".to_string()));

    assert_eq!(db.possibility_for("nfr").first().map(String::as_str), Some("F35"));
    assert_eq!(db.suitable_signs_for_code("a1")[0], "A1");
    assert!(db.suitable_signs_for_code("a1").contains(&"A1A".to_string()));
    assert!(!db.suitable_signs_for_code("a1").contains(&"A10".to_string()));
    assert!(db.codes_starting_with("A1").contains(&"A10".to_string()));
    assert!(db.compare_codes("A2", "A10").is_lt());

    let i_poss = db.possibility_list_for("i");
    assert_eq!(i_poss[0], "i");
    assert!(i_poss.contains(&"A1".to_string()));
    assert_eq!(db.possibility_list_for("m-n"), db.possibility_list_for("mn"));
    assert_eq!(db.possibility_list_for("zzzz"), vec!["zzzz".to_string()]);

    assert!(!db.tall_narrow_signs().is_empty());
    assert!(!db.low_broad_signs().is_empty());
    assert!(!db.low_narrow_signs().is_empty());

    // Case-insensitive code + phonetic value + secondary tag search
    let a1_search = db.search_signs("a1").unwrap();
    assert_eq!(a1_search[0].code.code, "A1");
    let nfr_search = db.search_signs("nfr").unwrap();
    assert_eq!(nfr_search[0].code.code, "F35");
    assert!(db
        .search_signs("seated")
        .unwrap()
        .iter()
        .any(|s| s.code.code == "A1"));
}

#[test]
fn embedded_signs_are_searchable_in_sign_database() {
    let embedded = jsesh_rust::embedded_signs::EmbeddedSigns {
        max_id: 1,
        signs: vec![jsesh_rust::embedded_signs::EmbeddedSign {
            code: "sign1".to_string(),
            variant_of: Some("A1".to_string()),
            description: "custom kneeling scribe".to_string(),
            svg: String::new(),
            rendering: String::new(),
        }],
    };
    let db = InMemorySignDatabase::new().with_embedded_signs(embedded);
    let results = db.search_signs("scribe").unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].code.code, "sign1");
    assert_eq!(results[0].variants[0].code, "A1");
}
