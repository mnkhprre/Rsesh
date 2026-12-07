//! Writes a PDF catalogue of the JSesh signs which have a Unicode equivalent,
//! comparing the JSesh glyph with a user-supplied TrueType hieroglyphic font.
//!
//! Usage:
//!   unicode-catalogue <font file> <output pdf> [glyphsDataDir]

use jsesh_rust::glyphs::FileGlyphProvider;
use jsesh_rust::unicode_catalogue::generate_unicode_catalogue_to_file;
use std::path::PathBuf;

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 || args.len() > 3 {
        return Err("Usage: unicode-catalogue <font file> <output pdf> [glyphsDataDir]".to_string());
    }
    let font_path = PathBuf::from(&args[0]);
    if !font_path.is_file() {
        return Err(format!("Font file not found: {}", font_path.display()));
    }
    let output_path = PathBuf::from(&args[1]);
    let summary = if let Some(glyphs_dir) = args.get(2) {
        let provider =
            FileGlyphProvider::new(glyphs_dir).map_err(|e| format!("Failed to load glyphs: {e:?}"))?;
        generate_unicode_catalogue_to_file(&font_path, &output_path, Some(&provider))?
    } else {
        generate_unicode_catalogue_to_file(&font_path, &output_path, None)?
    };
    println!(
        "Wrote {} signs ({} not displayable by {}) to {}",
        summary.total_signs,
        summary.missing_signs,
        summary.font_name,
        output_path.display()
    );
    Ok(())
}
