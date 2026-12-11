//! Writes a comparison `embedded-signs.json` (port of `ExportFixtures`'
//! embedded-signs section).
//!
//! Usage: `export-embedded-signs <outputDir>`.
//!
//! Writes `embedded-signs.json` where you point it. The protected Java
//! fixture `jsesh-js/fixtures/generated/embedded-signs.json` stays Java-only.

use jsesh_rust::layout_export::export_embedded_signs_to;
use std::path::Path;

fn main() {
    if let Err(error) = run() {
        eprintln!("export-embedded-signs: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let output_dir = std::env::args()
        .nth(1)
        .ok_or("usage: export-embedded-signs <outputDir>")?;
    let output_dir = Path::new(&output_dir);
    let export = export_embedded_signs_to(output_dir)?;
    println!(
        "Exported embedded-signs.json ({} variants) to {}",
        export.variants.len(),
        output_dir.display()
    );
    Ok(())
}
