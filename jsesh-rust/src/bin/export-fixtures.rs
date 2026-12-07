//! Writes parser/writer fixtures (partial port of `jseshJsExport`'s `ExportFixtures`).
//!
//! Usage: `export-fixtures <outputDir> [corpusDir]`
//! Currently exports `parser-cases.json`.

use jsesh_rust::fixtures_export::export_parser_cases_json;
use std::path::Path;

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
    println!("Exported parser-cases.json to {}", output_dir.display());
    Ok(())
}
