//! Writes the view trees built by the Rust layout (comparison port of
//! `jseshJsExport`'s `LayoutExporter`).
//!
//! Usage: `export-layout <outputDir> [corpusDir]`.
//!
//! Writes `layout-cases.json` and `layout/<name>.json` into `outputDir`. This
//! is a comparison tool: the golden fixtures under
//! `jsesh-js/fixtures/generated/layout*` stay Java-only, and the Rust text
//! measurer is approximate, so text positions differ from Java's.

use jsesh_rust::layout_export::export_layout_fixtures;
use std::path::{Path, PathBuf};

fn main() {
    if let Err(error) = run() {
        eprintln!("export-layout: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let output_dir = args
        .next()
        .ok_or("usage: export-layout <outputDir> [corpusDir]")?;
    let output_dir = Path::new(&output_dir);
    let corpus_dir = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(default_corpus_dir);
    let (cases, corpus) = export_layout_fixtures(output_dir, &corpus_dir)?;
    println!(
        "Exported {cases} layout cases and {corpus} corpus layouts to {}",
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
