//! Faz 1 item 4: parse every `.gly` document in the JSesh corpus.
//!
//! The reference (JSesh / `jsesh-js`) accepts the corpus; a few files may
//! legitimately carry `astError` in the generated fixtures, so this test only
//! requires that the parser never panics or hangs, and reports failures.

use jsesh_rust::mdcreader::{parse_mdc, strip_jsesh_header};
use jsesh_rust::parser::parse_document;

fn corpus_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../jsesh-texts/src/main/assets/jsesh-texts")
}

#[test]
fn parses_all_corpus_gly_files_without_panicking() {
    let dir = corpus_dir();
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("read corpus directory")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().map(|e| e == "gly").unwrap_or(false))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no .gly files found in {dir:?}");

    let total = files.len();
    let mut parse_errors: Vec<String> = Vec::new();
    let mut model_errors: Vec<String> = Vec::new();

    for path in &files {
        let source = match std::fs::read_to_string(path) {
            Ok(source) => source,
            Err(err) => {
                parse_errors.push(format!("{}: read error: {err}", path.display()));
                continue;
            }
        };
        let body = strip_jsesh_header(&source);
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        match parse_document(body) {
            Ok(_) => {}
            Err(err) => parse_errors.push(format!("{name}: {err}")),
        }
        match parse_mdc(&source) {
            Ok(_) => {}
            Err(err) => model_errors.push(format!("{name}: {err:?}")),
        }
    }

    eprintln!("corpus size: {total}");
    eprintln!("parse errors: {}", parse_errors.len());
    for e in &parse_errors {
        eprintln!("  {e}");
    }
    eprintln!("model errors: {}", model_errors.len());
    for e in &model_errors {
        eprintln!("  {e}");
    }

    // The literal parser must not panic; and across the whole conforming
    // JSesh corpus every file must parse and lower with no error.
    assert!(total >= 190, "expected ~197 corpus files, got {total}");
    assert!(parse_errors.is_empty(), "parse errors:\n{parse_errors:#?}");
    assert!(model_errors.is_empty(), "model errors:\n{model_errors:#?}");
}
