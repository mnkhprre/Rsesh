//! Compares recorded Java `layout-cases.json` with Rust replay using the
//! recorded Java text measures.
//!
//! Usage: `check-layout-replay <layout-cases.json> [glyphsDataDir]`.
//!
//! Reads only; prints a `LayoutReplayReport`. No protected fixture is written.

use jsesh_rust::glyphs::FileGlyphProvider;
use jsesh_rust::java_json;
use jsesh_rust::layout_export::check_layout_cases_replay;
use std::path::PathBuf;

fn main() {
    if let Err(error) = run() {
        eprintln!("check-layout-replay: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let input = args
        .next()
        .ok_or("usage: check-layout-replay <layout-cases.json> [glyphsDataDir]")?;
    let recorded_json = std::fs::read_to_string(&input)?;
    let directory = args
        .next()
        .unwrap_or_else(|| crate_glyphs_data_dir().to_string_lossy().into_owned());
    let provider = FileGlyphProvider::new(&directory).map_err(|error| format!("{error:?}"))?;
    let report = check_layout_cases_replay(&recorded_json, &provider)?;
    let value = serde_json::to_value(report)?;
    println!("{}", java_json::serde_to_json(&value));
    Ok(())
}

/// `data/glyphs-data` of the crate, when no glyph directory is given.
fn crate_glyphs_data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join("glyphs-data")
}
