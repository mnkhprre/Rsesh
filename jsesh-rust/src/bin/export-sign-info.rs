//! Writes `sign-info.json` (port of `jseshJsExport`'s `ExportSignInfo`).
//!
//! Usage: `export-sign-info <outputDir> [glyph-index.json]`.

use jsesh_rust::glyphs::load_glyph_index;
use jsesh_rust::sign_info_export::export_sign_info;
use jsesh_rust::sign_info_xml::system_sign_descriptions_xml;
use std::path::{Path, PathBuf};

fn main() {
    if let Err(error) = run() {
        eprintln!("export-sign-info: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let output_dir = args
        .next()
        .ok_or("usage: export-sign-info <outputDir> [glyph-index.json]")?;
    let index_path = args.next().map(PathBuf::from).unwrap_or_else(|| {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("data/glyphs-data/glyph-index.json")
    });
    let index_path = index_path
        .to_str()
        .ok_or("glyph-index.json path is not valid UTF-8")?;
    let index = load_glyph_index(index_path).map_err(|error| format!("{error:?}"))?;

    let exported = export_sign_info(system_sign_descriptions_xml(), &index)?;
    let output_dir = Path::new(&output_dir);
    std::fs::create_dir_all(output_dir)?;
    std::fs::write(output_dir.join("sign-info.json"), exported.json)?;
    println!(
        "Exported the description of {} signs to {}",
        exported.sign_count,
        output_dir.display()
    );
    Ok(())
}
