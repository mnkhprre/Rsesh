//! Writes the glyph index and per-glyph shape JSON files (port of
//! `jseshJsExport`'s `ExportGlyphData`).
//!
//! Usage:
//!   export-glyph-data <outputDir> [jseshSvgDir] [bzrDir] [charisWoff]
//!
//! Defaults point at the Java source resources in this repository.

use jsesh_rust::glyph_export::{export_glyph_data, GlyphExportConfig};
use std::path::PathBuf;

fn main() {
    if let Err(error) = run() {
        eprintln!("export-glyph-data: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let output_dir = args
        .next()
        .ok_or("usage: export-glyph-data <outputDir> [jseshSvgDir] [bzrDir] [charisWoff]")?;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let jsesh_svg_dir = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("jseshGlyphs/src/main/resources/jseshGlyphs"));
    let bzr_dir = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("jsesh/src/main/resources/jseshResources/goodbzr"));
    let charis_woff = args.next().map(PathBuf::from).unwrap_or_else(|| {
        root.join("jseshJsExport/src/main/resources/jsesh/jsexport/CharisSIL-R.woff")
    });

    let result = export_glyph_data(&GlyphExportConfig {
        jsesh_svg_dir,
        gnutrace_bzr_dir: bzr_dir,
        charis_woff,
        output_dir: PathBuf::from(&output_dir),
    })?;
    println!("Exported {} glyphs to {}", result.glyph_count, output_dir);
    Ok(())
}
