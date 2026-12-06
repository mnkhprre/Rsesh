//! Faz 3 `FileGlyphProvider`: lazy `glyphs/*.json` + cache + user font directory.

use jsesh_rust::{FileGlyphProvider, GlyphProvider};

fn data_dir() -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../jsesh-js/packages/glyphs/data")
        .to_string_lossy()
        .into_owned()
}

#[test]
fn lazy_loading_populates_cache_and_reuses_it() {
    let provider = FileGlyphProvider::new(&data_dir()).expect("provider");
    assert_eq!(provider.cached_len(), 0, "cache starts empty (lazy)");
    let first = provider.shape("A1").expect("A1");
    assert!(!first.d.is_empty());
    assert_eq!(provider.cached_len(), 1, "one lazy entry cached");
    let second = provider.shape("A1").expect("A1 cached");
    assert_eq!(first, second);
    assert_eq!(provider.cached_len(), 1, "cache reused, no duplicate");
    provider.clear_cache();
    assert_eq!(provider.cached_len(), 0);
}

#[test]
fn user_font_directory_is_checked_first() {
    // user dir with no `glyphs/` -> falls back to built-in
    let provider = FileGlyphProvider::new(&data_dir())
        .expect("provider")
        .with_user_font_directory(std::env::temp_dir().to_string_lossy().into_owned());
    let shape = provider.shape("A1").expect("A1");
    assert!(!shape.d.is_empty());
}

#[test]
fn user_font_directory_overrides_builtin_shape() {
    let root = std::env::temp_dir().join(format!("jsesh_user_font_test_{}", uuid::Uuid::new_v4()));
    let glyphs_dir = root.join("glyphs");
    std::fs::create_dir_all(&glyphs_dir).expect("create temp user glyphs dir");
    std::fs::write(
        glyphs_dir.join("_a1.json"),
        r#"{"d":"M 1 2 L 3 4 Z","evenOdd":true}"#,
    )
    .expect("write user override");

    let provider = FileGlyphProvider::new(&data_dir())
        .expect("provider")
        .with_user_font_directory(root.to_string_lossy().into_owned());
    let shape = provider.shape("A1").expect("A1 override");
    assert_eq!(shape.d, "M 1 2 L 3 4 Z");
    assert!(shape.even_odd);

    let _ = std::fs::remove_dir_all(&root);
}
