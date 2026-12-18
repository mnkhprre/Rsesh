//! Faz 1 item 4: parse every `.gly` document in the JSesh corpus.
//!
//! The reference (JSesh / `jsesh-js`) accepts the corpus; a few files may
//! legitimately carry `astError` in the generated fixtures, so this test only
//! requires that the parser never panics or hangs, and reports failures.

use jsesh_rust::mdcreader::{parse_mdc, strip_jsesh_header};
use jsesh_rust::parser::parse_document;
use jsesh_rust::{read_gly, to_mdc, write_gly};

fn corpus_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets/jsesh-texts")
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

#[test]
fn structural_gly_read_write_read_is_stable_across_the_corpus() {
    let dir = corpus_dir();
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("read corpus directory")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().map(|e| e == "gly").unwrap_or(false))
        .collect();
    files.sort();

    let mut mismatches = Vec::new();
    for (index, source_path) in files.iter().enumerate() {
        let document = read_gly(source_path.to_str().expect("UTF-8 corpus path"))
            .unwrap_or_else(|error| panic!("read {}: {error:?}", source_path.display()));
        let expected = to_mdc(&document);
        let round_trip_path = std::env::temp_dir().join(format!(
            "jsesh-rust-corpus-roundtrip-{}-{index}.gly",
            std::process::id()
        ));
        if let Err(error) = write_gly(round_trip_path.to_str().unwrap(), &document) {
            let _ = std::fs::remove_file(&round_trip_path);
            panic!("write {}: {error:?}", source_path.display());
        }
        let round_tripped = match read_gly(round_trip_path.to_str().unwrap()) {
            Ok(round_tripped) => round_tripped,
            Err(error) => {
                let generated = std::fs::read_to_string(&round_trip_path).expect("read output");
                let marker = generated.find("&&&").unwrap_or(0);
                let excerpt: String = generated
                    .chars()
                    .skip(generated[..marker].chars().count().saturating_sub(80))
                    .take(200)
                    .collect();
                let _ = std::fs::remove_file(&round_trip_path);
                panic!(
                    "reread {}: {error:?}; excerpt={excerpt:?}",
                    source_path.display()
                );
            }
        };
        let actual = to_mdc(&round_tripped);
        if expected != actual {
            let mismatch_at = expected
                .chars()
                .zip(actual.chars())
                .position(|(before, after)| before != after)
                .unwrap_or_else(|| expected.chars().count().min(actual.chars().count()));
            let start = mismatch_at.saturating_sub(40);
            let expected_preview: String = expected.chars().skip(start).take(100).collect();
            let actual_preview: String = actual.chars().skip(start).take(100).collect();
            mismatches.push(format!(
                "{} at char {mismatch_at}: before={:?}, after={:?}",
                source_path.file_name().unwrap().to_string_lossy(),
                expected_preview,
                actual_preview,
            ));
        }
        let _ = std::fs::remove_file(round_trip_path);
    }

    assert!(
        mismatches.is_empty(),
        "unstable structural .gly round trips:\n{}",
        mismatches.join("\n")
    );
}

#[test]
fn writer_matches_java_golden_output_for_the_gly_corpus() {
    let repo_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("repository root");
    let source_dir = corpus_dir();
    let golden_dir = repo_dir.join("jsesh-js/fixtures/generated/corpus");
    let mut files: Vec<_> = std::fs::read_dir(&source_dir)
        .expect("read corpus directory")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "gly"))
        .collect();
    files.sort();

    let mut mismatches = Vec::new();
    for source_path in files {
        let name = source_path
            .file_name()
            .expect("corpus filename")
            .to_string_lossy();
        let golden_path = golden_dir.join(format!(
            "{}.json",
            source_path
                .file_stem()
                .expect("corpus stem")
                .to_string_lossy()
        ));
        let golden: serde_json::Value = serde_json::from_slice(
            &std::fs::read(&golden_path)
                .unwrap_or_else(|error| panic!("read {}: {error}", golden_path.display())),
        )
        .unwrap_or_else(|error| panic!("parse {}: {error}", golden_path.display()));
        let expected = golden["written"]
            .as_str()
            .unwrap_or_else(|| panic!("missing Java writer output in {}", golden_path.display()));
        let document = read_gly(source_path.to_str().expect("UTF-8 corpus path"))
            .unwrap_or_else(|error| panic!("read {}: {error:?}", source_path.display()));
        let actual = to_mdc(&document);
        let java_preferences: std::collections::BTreeMap<String, String> =
            serde_json::from_value(golden["preferences"].clone()).unwrap_or_else(|error| {
                panic!(
                    "parse Java preferences in {}: {error}",
                    golden_path.display()
                )
            });
        let rust_preferences: std::collections::BTreeMap<String, String> =
            jsesh_rust::document_preferences::document_preferences_to_map(
                &jsesh_rust::document_preferences::document_preferences_from_map(
                    &document.metadata.header_properties,
                ),
            )
            .into_iter()
            .collect();
        if java_preferences != rust_preferences {
            mismatches.push(format!("{name}: preference header differs"));
        }
        if expected != actual {
            let mismatch_at = expected
                .chars()
                .zip(actual.chars())
                .position(|(before, after)| before != after)
                .unwrap_or_else(|| expected.chars().count().min(actual.chars().count()));
            mismatches.push(format!(
                "{name} at char {mismatch_at} (Java {} chars, Rust {} chars)",
                expected.chars().count(),
                actual.chars().count(),
            ));
        }
    }

    assert!(
        mismatches.is_empty(),
        "Rust writer differs from Java golden output:\n{}",
        mismatches.join("\n")
    );
}
