//! Draws pictures of the test texts with the Rust renderer (port of
//! `jseshJsExport`'s `ExportPictures`).
//!
//! Usage: `export-pictures <outputDir> [corpusDir]`.
//!
//! Writes `cases/<n>.png`, `corpus/<name>.png` and `index.json` into
//! `outputDir`. The pictures are for visual comparison with Java's
//! `jsesh-js/fixtures/generated/pictures`; they are not golden fixtures.

use jsesh_rust::pictures_export::export_pictures;
use std::path::{Path, PathBuf};

fn main() {
    if let Err(error) = run() {
        eprintln!("export-pictures: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let output_dir = args
        .next()
        .ok_or("usage: export-pictures <outputDir> [corpusDir]")?;
    let output_dir = Path::new(&output_dir);
    let corpus_dir = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(default_corpus_dir);
    let index = export_pictures(output_dir, &corpus_dir)?;
    println!(
        "Exported {} case pictures and {} corpus pictures to {}",
        index.cases.len(),
        index.corpus.len(),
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
