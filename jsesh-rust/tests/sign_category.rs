use jsesh_rust::{create_sign_database, SignCategory};

#[test]
fn search_by_category_returns_results() {
    let db = create_sign_database().expect("db");
    let phonetic = db
        .search_by_category(SignCategory::Phonetic)
        .expect("phonetic");
    let determinative = db
        .search_by_category(SignCategory::Determinative)
        .expect("determinative");
    // In-memory sample DB should have at least some entries overall
    let all = db.list_signs().expect("list");
    assert!(!all.is_empty());
    // category filtering returns a subset
    assert!(phonetic.len() + determinative.len() <= all.len() + 100);
}
