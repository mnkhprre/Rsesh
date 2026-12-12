//! Host-measured font metrics: the advances a text engine reports replace the
//! crude per-character table used when nothing was measured.
//!
//! The `installed_metrics_*` test mutates process-wide state; it is the only
//! test in this file that does, and each integration test file is its own
//! process, so the other suites are unaffected.

use jsesh_rust::export::export_to_svg;
use jsesh_rust::mdcreader::parse_mdc_structural;
use jsesh_rust::render::style::{JSeshStyle, ScriptCode};
use jsesh_rust::render::text::{
    font_metrics_key, font_metrics_reference_css, install_font_metrics, installed_font_metrics,
    ApproximateTextMeasurer, FontMetricsTable, FontMetricsTextMeasurer, InstalledTextMeasurer,
    TextMeasurer,
};
use jsesh_rust::render::{default_glyph_provider, lay_out_model};
use jsesh_rust::SvgExportOptions;
use serde_json::json;

/// Build the JSON the host sends back, from `(ascii char, advance)` pairs.
fn table_json(key: &str, advances: &[(char, f64)], ascent: f64, descent: f64) -> String {
    let mut measured = serde_json::Map::new();
    for (ch, advance) in advances {
        measured.insert(ch.to_string(), json!(advance));
    }
    let mut faces = serde_json::Map::new();
    faces.insert(
        key.to_string(),
        json!({ "ascent": ascent, "descent": descent, "advances": measured }),
    );
    json!({ "faces": faces }).to_string()
}

#[test]
fn key_and_css_describe_the_font_without_its_size() {
    let style = JSeshStyle::default();
    let font = &style.fonts.plain_font;
    assert_eq!(
        font_metrics_key(font),
        format!("{}|{}|{}", font.style, font.weight, font.family)
    );
    assert_eq!(
        font_metrics_reference_css(font),
        format!("{} {} 100px {}", font.style, font.weight, font.family)
    );
}

#[test]
fn metrics_drive_run_widths_and_vertical_metrics() {
    let style = JSeshStyle::default();
    let font = style.fonts.plain_font.clone();
    assert_eq!(font.size, 12.0);
    let key = font_metrics_key(&font);
    let table = FontMetricsTable::from_json(&table_json(
        &key,
        &[('H', 0.72), ('e', 0.44), ('l', 0.28), ('o', 0.5)],
        0.75,
        0.25,
    ))
    .expect("table");

    assert_eq!(table.len(), 1);
    let face = table.face(&font).expect("measured face");
    assert_eq!(face.advance('H'), Some(0.72));
    assert_eq!(face.advance('z'), None);

    let measurer = FontMetricsTextMeasurer::new(&table);
    let pieces: Vec<String> = "Hello".chars().map(|c| c.to_string()).collect();
    let run = measurer.measure_run(&style.fonts, ScriptCode::Latin, &pieces, false);

    assert!((run.width - 26.64).abs() < 1e-9, "width {}", run.width);
    assert!((run.widths[0] - 8.64).abs() < 1e-9);
    assert!((run.widths[1] - 5.28).abs() < 1e-9);
    assert!((run.offsets[0] - 0.0).abs() < 1e-9);
    assert!((run.offsets[4] - 20.64).abs() < 1e-9);

    let metrics = measurer.character_metrics(&style.fonts, ScriptCode::Latin, "He");
    assert!((metrics.advance - 13.92).abs() < 1e-9);
    assert!((metrics.ascent - 9.0).abs() < 1e-9);
    assert!((metrics.descent - 3.0).abs() < 1e-9);

    let small = measurer.small_text_dimensions(&font, "He");
    assert!((small.width - 13.92).abs() < 1e-9);
    assert!((small.height - 12.0).abs() < 1e-9);
    assert_eq!(small.ascent, Some(9.0));
}

#[test]
fn right_to_left_runs_mirror_the_offsets() {
    let style = JSeshStyle::default();
    let font = style.fonts.plain_font.clone();
    let table = FontMetricsTable::from_json(&table_json(
        &font_metrics_key(&font),
        &[('a', 1.0), ('b', 0.5)],
        0.9,
        0.2,
    ))
    .expect("table");
    let measurer = FontMetricsTextMeasurer::new(&table);
    let pieces: Vec<String> = "ab".chars().map(|c| c.to_string()).collect();
    let run = measurer.measure_run(&style.fonts, ScriptCode::Latin, &pieces, true);
    assert!((run.width - 18.0).abs() < 1e-9);
    assert!((run.offsets[0] - 6.0).abs() < 1e-9);
    assert!((run.offsets[1] - 0.0).abs() < 1e-9);
}

#[test]
fn a_character_the_host_did_not_measure_falls_back_to_the_crude_table() {
    let style = JSeshStyle::default();
    let font = style.fonts.plain_font.clone();
    let table = FontMetricsTable::from_json(&table_json(
        &font_metrics_key(&font),
        &[('H', 1.0)],
        0.9,
        0.2,
    ))
    .expect("table");
    let measurer = FontMetricsTextMeasurer::new(&table);
    // 'z' is not measured: the crude table gives it 0.5 em.
    let widths = measurer.measure_run(&style.fonts, ScriptCode::Latin, &["Hz".to_string()], false);
    assert!((widths.width - 18.0).abs() < 1e-9, "width {}", widths.width);
}

#[test]
fn an_unmeasured_font_behaves_like_the_crude_measurer() {
    let style = JSeshStyle::default();
    let table =
        FontMetricsTable::from_json(&table_json("some other font", &[('H', 1.0)], 1.0, 0.5))
            .expect("table");
    let measurer = FontMetricsTextMeasurer::new(&table);
    let pieces = vec!["Hi".to_string(), " there".to_string()];

    let measured = measurer.measure_run(&style.fonts, ScriptCode::Latin, &pieces, false);
    let crude =
        ApproximateTextMeasurer.measure_run(&style.fonts, ScriptCode::Latin, &pieces, false);
    assert_eq!(measured, crude);
}

#[test]
fn malformed_measurements_are_rejected() {
    // Advance keys must be exactly one character.
    assert!(FontMetricsTable::from_json(r#"{"faces": {"k": {"advances": {"ab": 1.0}}}}"#).is_err());
    // Advances must be finite and non-negative.
    assert!(FontMetricsTable::from_json(r#"{"faces": {"k": {"advances": {"a": -1.0}}}}"#).is_err());
    assert!(
        FontMetricsTable::from_json(r#"{"faces": {"k": {"advances": {"a": 1e999}}}}"#).is_err()
    );
    // Font keys must not be blank.
    assert!(FontMetricsTable::from_json(r#"{"faces": {"  ": {}}}"#).is_err());
    // Missing vertical metrics fall back to the crude proportions.
    let table = FontMetricsTable::from_json(r#"{"faces": {"k": {}}}"#).expect("table");
    let face = table.faces().next().expect("face");
    assert!((face.1.ascent - 0.9).abs() < 1e-9);
    assert!((face.1.descent - 0.22).abs() < 1e-9);
}

#[test]
fn installed_metrics_are_used_by_layout_and_export() {
    let style = JSeshStyle::default();
    let key = font_metrics_key(&style.fonts.plain_font);
    let table = FontMetricsTable::from_json(&table_json(
        &key,
        &[('H', 1.0), ('e', 1.0), ('l', 1.0), ('o', 1.0), (' ', 1.0)],
        0.8,
        0.2,
    ))
    .expect("table");

    let text = parse_mdc_structural("A1-+lHello+s").expect("mdc");
    let glyphs = default_glyph_provider();
    let crude =
        lay_out_model(&text, style.clone(), glyphs, &InstalledTextMeasurer).expect("layout");
    let crude_svg = export_to_svg("A1-+lHello+s", &SvgExportOptions::default()).expect("svg");
    assert!(installed_font_metrics().is_none());

    assert_eq!(install_font_metrics(Some(table)), 1);
    assert!(installed_font_metrics().is_some());
    let measured =
        lay_out_model(&text, style.clone(), glyphs, &InstalledTextMeasurer).expect("layout");
    let measured_svg = export_to_svg("A1-+lHello+s", &SvgExportOptions::default()).expect("svg");

    assert!(
        measured.view.width > crude.view.width + 1.0,
        "measured {} vs crude {}",
        measured.view.width,
        crude.view.width
    );
    assert_ne!(measured_svg, crude_svg);

    install_font_metrics(None);
    assert!(installed_font_metrics().is_none());
    let restored = lay_out_model(&text, style, glyphs, &InstalledTextMeasurer).expect("layout");
    assert!((restored.view.width - crude.view.width).abs() < 1e-9);
    assert_eq!(
        export_to_svg("A1-+lHello+s", &SvgExportOptions::default()).expect("svg"),
        crude_svg
    );
}
