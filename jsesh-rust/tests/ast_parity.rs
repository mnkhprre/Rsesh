//! Faz 1 item 4: semantic parity of my literal AST against the
//! Java-generated `parser-cases.json` fixtures.
//!
//! `./gradlew :jseshJsExport:exportAll` produces the fixtures; like
//! `jsesh-js` `stripRecordTypes`, we normalize by dropping `nodeType` keys
//! except the `Philology` discriminator.

use serde_json::Value;

fn fixtures() -> Vec<Value> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../jsesh-js/fixtures/generated/parser-cases.json");
    if !path.exists() {
        return Vec::new();
    }
    let raw = std::fs::read_to_string(&path).expect("read parser-cases.json");
    serde_json::from_str(&raw).expect("parse fixtures")
}

fn normalize(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (key, val) in map {
                if key == "nodeType" {
                    if let Value::String(s) = val {
                        if s == "Philology" {
                            out.insert(key.clone(), val.clone());
                        }
                    }
                    continue;
                }
                out.insert(key.clone(), normalize(val));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(normalize).collect()),
        other => other.clone(),
    }
}

fn compare_cases(ast_field: &str, error_field: &str, philology_as_signs: bool) {
    let cases = fixtures();
    if cases.is_empty() {
        eprintln!("fixtures not generated; skipping (run ./gradlew :jseshJsExport:exportAll)");
        return;
    }
    let mut checked = 0usize;
    let mut mismatched: Vec<String> = Vec::new();

    let parser =
        jsesh_rust::parser::MDCParser::with_options(jsesh_rust::parser::MdcParserOptions {
            philology_as_signs,
        });

    for case in &cases {
        let input = case.get("input").and_then(Value::as_str).unwrap_or("");
        let Some(expected) = case.get(ast_field) else {
            continue;
        };
        if case.get(error_field).is_some() {
            continue;
        }
        match parser.parse(input) {
            Ok(ast) => {
                let mine = serde_json::to_value(ast).expect("serialize my ast");
                checked += 1;
                if normalize(&mine) != normalize(expected) {
                    mismatched.push(input.to_string());
                }
            }
            Err(err) => mismatched.push(format!("{input}: {err}")),
        }
    }

    assert!(checked > 0, "no cases checked");
    assert!(
        mismatched.is_empty(),
        "{}/{} mismatched (field {ast_field}): {mismatched:#?}",
        mismatched.len(),
        checked
    );
}

#[test]
fn ast_matches_java_fixtures() {
    compare_cases("ast", "astError", true);
}

#[test]
fn ast_philology_grouping_matches_java_fixtures() {
    compare_cases("astPhilologyGrouping", "astPhilologyGroupingError", false);
}

#[test]
fn writer_matches_java_parser_case_fixtures() {
    let cases = fixtures();
    if cases.is_empty() {
        eprintln!("fixtures not generated; skipping (run ./gradlew :jseshJsExport:exportAll)");
        return;
    }

    let mut checked = 0usize;
    let mut mismatched = Vec::new();
    for case in &cases {
        let input = case.get("input").and_then(Value::as_str).unwrap_or("");
        let Some(expected) = case.get("written").and_then(Value::as_str) else {
            continue;
        };
        let actual = jsesh_rust::parse_mdc_structural(input)
            .map(|document| jsesh_rust::to_mdc(&document))
            .unwrap_or_else(|error| panic!("Rust failed to parse Java writer case {input:?}: {error:?}"));
        checked += 1;
        if actual != expected {
            mismatched.push(format!(
                "{input:?}: Java={expected:?}, Rust={actual:?}"
            ));
        }
    }

    assert!(checked > 0, "no writer cases checked");
    assert!(
        mismatched.is_empty(),
        "{}/{} writer cases differ from Java:\n{}",
        mismatched.len(),
        checked,
        mismatched.join("\n")
    );
}
