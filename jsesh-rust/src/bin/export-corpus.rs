//! Writes `corpus/<name>.json` + `corpus/index.json` to a caller-supplied
//! directory (comparison output; the protected Java-generated `corpus/`
//! fixture stays authoritative).
//!
//! Usage: `export-corpus <outputDir> [corpusDir]`.
//!
//! `export-fixtures` remains limited to `parser-cases.json`; this separate
//! exporter exposes the already implemented `fixtures_export::export_corpus`.

use jsesh_rust::fixtures_export::export_corpus;
use std::path::{Path, PathBuf};

fn main() {
    if let Err(error) = run() {
        eprintln!("export-corpus: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let output_dir = args
        .next()
        .ok_or("usage: export-corpus <outputDir> [corpusDir]")?;
    let output_dir = Path::new(&output_dir);
    let corpus_dir = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(default_corpus_dir);
    let names = export_corpus(output_dir, &corpus_dir)?;
    println!(
        "Exported {} corpus files to {}",
        names.len(),
        output_dir.join("corpus").display()
    );
    Ok(())
}

/// `assets/jsesh-texts` of the crate, when no corpus directory is given.
fn default_corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("jsesh-texts")
}
