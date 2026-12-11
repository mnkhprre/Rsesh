//! Draws pictures of the test texts with the Rust renderer (port of
//! `jseshJsExport`'s `ExportPictures`).
//!
//! The pictures are meant for visual comparison with the pictures drawn by
//! Java (`jsesh-js/examples/compare`), not as golden fixtures: the glyph
//! rasterizer and the text measurer are not the AWT ones, so the pixels are
//! expected to differ a little.
//!
//! Usage: `export-pictures <outputDir> [corpusDir]`. Writes `cases/<n>.png`
//! for each snippet of [`crate::fixtures_export::PARSER_CASES`],
//! `corpus/<name>.png` for each `.gly` file, and `index.json`, which lists
//! them.

use crate::export::{export_model_to_png, PngExportOptions};
use crate::fixtures_export::{corpus_file_names, PARSER_CASES};
use crate::io::read_gly;
use crate::java_json;
use crate::mdcreader::parse_mdc_structural;
use serde::Serialize;
use std::path::Path;

/// Height of A1, in pixels (same as Java `ExportPictures.CADRAT_HEIGHT`).
pub const CADRAT_HEIGHT: f64 = 30.0;

/// Safety cap on the picture width, in pixels (`MDCDrawingFacade.maxSize`).
pub const MAX_WIDTH: usize = 1600;

/// Safety cap on the picture height, in pixels (`MDCDrawingFacade.maxSize`).
pub const MAX_HEIGHT: usize = 3000;

/// One snippet picture, listed in `index.json` (`{mdc, picture}`).
#[derive(Debug, Clone, Serialize)]
pub struct PictureCase {
    pub mdc: String,
    pub picture: String,
}

/// One corpus picture, listed in `index.json` (`{file, picture}`).
#[derive(Debug, Clone, Serialize)]
pub struct PictureCorpusEntry {
    pub file: String,
    pub picture: String,
}

/// The `index.json` written next to the pictures.
#[derive(Debug, Clone, Serialize)]
pub struct PictureIndex {
    #[serde(rename = "cadratHeight")]
    pub cadrat_height: f64,
    pub cases: Vec<PictureCase>,
    pub corpus: Vec<PictureCorpusEntry>,
}

/// PNG options matching Java's `ExportPictures.facade`: A1 is
/// [`CADRAT_HEIGHT`] pixels high, white background, cropped at
/// [`MAX_WIDTH`]×[`MAX_HEIGHT`].
pub fn picture_png_options() -> PngExportOptions {
    PngExportOptions {
        scale: 1.0,
        cadrat_height: Some(CADRAT_HEIGHT),
        background: Some("#ffffff".to_string()),
        padding: 2.0,
        max_width: Some(MAX_WIDTH),
        max_height: Some(MAX_HEIGHT),
        ..PngExportOptions::default()
    }
}

/// Draws `cases/<n>.png` for each parseable MdC snippet.
///
/// Snippets which the parser rejects are skipped, as `ExportPictures` does.
pub fn export_case_pictures(output_dir: &Path, cases: &[&str]) -> Result<Vec<PictureCase>, String> {
    let cases_dir = output_dir.join("cases");
    std::fs::create_dir_all(&cases_dir)
        .map_err(|error| format!("create {}: {error}", cases_dir.display()))?;
    let options = picture_png_options();
    let mut pictures = Vec::new();
    for mdc in cases {
        let text = match parse_mdc_structural(mdc) {
            Ok(text) => text,
            Err(_) => continue,
        };
        let png = export_model_to_png(&text, &options)?;
        let file = format!("cases/{}.png", pictures.len());
        std::fs::write(output_dir.join(&file), png)
            .map_err(|error| format!("write {file}: {error}"))?;
        pictures.push(PictureCase {
            mdc: (*mdc).to_string(),
            picture: file,
        });
    }
    Ok(pictures)
}

/// Draws `corpus/<name>.png` for each `.gly` file of `corpus_dir`.
///
/// A corpus file which can't be read is reported on stderr and skipped, as
/// `ExportPictures` does.
pub fn export_corpus_pictures(
    output_dir: &Path,
    corpus_dir: &Path,
) -> Result<Vec<PictureCorpusEntry>, String> {
    let corpus_out = output_dir.join("corpus");
    std::fs::create_dir_all(&corpus_out)
        .map_err(|error| format!("create {}: {error}", corpus_out.display()))?;
    let names = corpus_file_names(corpus_dir).map_err(|error| error.to_string())?;
    let options = picture_png_options();
    let mut pictures = Vec::new();
    for name in names {
        let path = corpus_dir.join(&name);
        let text = match read_gly(path.to_str().unwrap_or_default()) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("{name}: {error:?}");
                continue;
            }
        };
        let png = export_model_to_png(&text, &options)?;
        let file = format!("corpus/{}.png", name.trim_end_matches(".gly"));
        std::fs::write(output_dir.join(&file), png)
            .map_err(|error| format!("write {file}: {error}"))?;
        pictures.push(PictureCorpusEntry {
            file: name,
            picture: file,
        });
    }
    Ok(pictures)
}

/// Draws all the pictures and writes `index.json`.
pub fn export_pictures(output_dir: &Path, corpus_dir: &Path) -> Result<PictureIndex, String> {
    std::fs::create_dir_all(output_dir)
        .map_err(|error| format!("create {}: {error}", output_dir.display()))?;
    let cases = export_case_pictures(output_dir, PARSER_CASES)?;
    let corpus = export_corpus_pictures(output_dir, corpus_dir)?;
    let index = PictureIndex {
        cadrat_height: CADRAT_HEIGHT,
        cases,
        corpus,
    };
    let json_value = serde_json::to_value(&index).map_err(|error| error.to_string())?;
    let json = java_json::serde_to_json(&json_value);
    std::fs::write(output_dir.join("index.json"), json)
        .map_err(|error| format!("write index.json: {error}"))?;
    Ok(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_unparseable_cases_and_numbers_the_others() {
        let dir = std::env::temp_dir().join(format!("jsesh-pictures-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let pictures = export_case_pictures(&dir, &["A1", "<A1", "G17"]).expect("pictures");
        // `<A1` is an unterminated cartouche, so only the two other snippets
        // are drawn, numbered 0 and 1.
        assert_eq!(pictures.len(), 2);
        assert_eq!(pictures[0].picture, "cases/0.png");
        assert_eq!(pictures[1].picture, "cases/1.png");
        assert!(dir.join("cases/0.png").is_file());
        assert!(dir.join("cases/1.png").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn picture_options_cap_the_size_and_fix_the_cadrat_height() {
        let options = picture_png_options();
        assert_eq!(options.cadrat_height, Some(CADRAT_HEIGHT));
        assert_eq!(options.max_width, Some(MAX_WIDTH));
        assert_eq!(options.max_height, Some(MAX_HEIGHT));
        assert_eq!(options.background.as_deref(), Some("#ffffff"));
    }

    #[test]
    fn index_json_uses_the_java_field_names() {
        let index = PictureIndex {
            cadrat_height: CADRAT_HEIGHT,
            cases: vec![PictureCase {
                mdc: "A1".to_string(),
                picture: "cases/0.png".to_string(),
            }],
            corpus: vec![PictureCorpusEntry {
                file: "demo.gly".to_string(),
                picture: "corpus/demo.png".to_string(),
            }],
        };
        let value = serde_json::to_value(&index).expect("json");
        assert_eq!(value["cadratHeight"], 30.0);
        assert_eq!(value["cases"][0]["mdc"], "A1");
        assert_eq!(value["cases"][0]["picture"], "cases/0.png");
        assert_eq!(value["corpus"][0]["file"], "demo.gly");
    }

    #[test]
    fn renders_a_zero_sized_lacuna_without_stalling() {
        use crate::export::export_model_to_png;
        use crate::mdcreader::parse_mdc_structural;

        // `size=0` is read as 100 %, and the dashed stroke used to stall in
        // the rasterizer because the dash phase no longer advanced.
        let text = parse_mdc_structural("A1-%lacuna[size=0]-B1").expect("parse");
        let png = export_model_to_png(&text, &picture_png_options()).expect("png");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
}
