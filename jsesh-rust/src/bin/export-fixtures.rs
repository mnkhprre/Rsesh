//! Writes `parser-cases.json` (partial port of `jseshJsExport`'s `ExportFixtures`).
//!
//! Usage: `export-fixtures <outputDir>`
//!
//! Only the parser cases are exported: the corpus, layout and embedded-signs
//! fixtures stay Java-only (see `CLAUDE.md` and `ExportFixtures`).

use jsesh_rust::fixtures_export::export_parser_cases_json;
use std::path::Path;

fn main() {
    if let Err(error) = run() {
        eprintln!("export-fixtures: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let output_dir = std::env::args()
        .nth(1)
        .ok_or("usage: export-fixtures <outputDir>")?;
    let output_dir = Path::new(&output_dir);
    std::fs::create_dir_all(output_dir)?;
    let json = export_parser_cases_json()?;
    std::fs::write(output_dir.join("parser-cases.json"), json)?;
    println!("Exported parser-cases.json to {}", output_dir.display());
    Ok(())
}
