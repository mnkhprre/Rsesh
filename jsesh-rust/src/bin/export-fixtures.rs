//! Writes parser/writer fixtures (partial port of `jseshJsExport`'s `ExportFixtures`).
//!
//! Usage: `export-fixtures <outputDir> [corpusDir]`
//! Currently exports `parser-cases.json`.

use jsesh_rust::fixtures_export::{export_corpus, export_parser_cases_json};
use std::path::{Path, PathBuf};

fn main() {
    if let Err(error) = run() {
        eprintln!("export-fixtures: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let output_dir = args
        .next()
        .ok_or("usage: export-fixtures <outputDir> [corpusDir]")?;
    let output_dir = Path::new(&output_dir);
    std::fs::create_dir_all(output_dir)?;
    let json = export_parser_cases_json()?;
    std::fs::write(output_dir.join("parser-cases.json"), json)?;
    let corpus_dir = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(default_corpus_dir);
    let names = export_corpus(output_dir, &corpus_dir)?;
    println!(
        "Exported parser-cases.json and {} corpus files to {}",
        names.len(),
        output_dir.display()
    );
    Ok(())
}

/// `assets/jsesh-texts` of the crate, when no corpus directory is given.
fn default_corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("jsesh-texts")
}
