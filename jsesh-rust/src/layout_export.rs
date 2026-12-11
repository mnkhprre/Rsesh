//! Exports the view trees built by the Rust layout (port of `jseshJsExport`'s
//! `LayoutExporter`).
//!
//! This is a **comparison tool**, not the generator of the golden fixtures:
//! `jsesh-js/fixtures/generated/layout-cases.json` and `layout/` stay
//! Java-only (see `CLAUDE.md`). Java measures alphabetic text with AWT
//! `TextLayout`; the Rust port uses [`ApproximateTextMeasurer`], so positions
//! differ wherever text is involved. The output is written where the caller
//! asks, never into the generated fixture directory.
//!
//! Each view is written as `{t, x, y, w, h}` (the model type, with the code
//! for hieroglyphs, the position and size), plus `sx`/`sy` (scales), `dx`/`dy`
//! (base deltas) and `rtl` when they are not the default, and `c` (the
//! subviews). The measures are the `char`, `run` and `small` entries the Java
//! exporter records, measured here with the Rust measurer.
//!
//! `embedded-signs.json` can be written as a comparison copy by
//! [`export_embedded_signs`] or `export-embedded-signs`, but the protected
//! Java-generated fixture stays authoritative.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use serde::Serialize;

use crate::document_preferences::document_preferences_from_map;
use crate::embedded_signs::{embedded_signs_to_map, EmbeddedSigns};
use crate::fixtures_export::{corpus_file_names, PARSER_CASES};
use crate::glyphs::GlyphProvider;
use crate::io::read_gly;
use crate::java_json;
use crate::mdcreader::parse_mdc_structural;
use crate::model::{HieroglyphicText, TextDirection, TextOrientation};
use crate::render::default_glyph_provider;
use crate::render::glyph_drawer::{EmbeddedGlyphOverlay, HieroglyphDrawer};
use crate::render::layout::{build_view, LayoutContext};
use crate::render::style::{
    apply_document_preferences, symbol_codes, JSeshStyle, PageSpecification, ScriptCode,
};
use crate::render::text::{
    display_string, is_run_right_to_left, ApproximateTextMeasurer, TextMeasurer,
};
use crate::render::view::{MDCView, ViewModel};

/// Wrapping width of the `wrapped` variants, in layout units (same as Java
/// `ExportFixtures.WRAP_WIDTH`).
pub const WRAP_WIDTH: f64 = 150.0;

/// Names of the style variants, in the order Java writes them.
pub const LAYOUT_VARIANT_NAMES: &[&str] = &[
    "default",
    "rtl",
    "columns",
    "columnsRtl",
    "retrograde",
    "retrogradeRtl",
    "centered",
    "uniformScaling",
    "columnsUniformScaling",
    "noWidthLimit",
    "wrapped",
    "wrappedIgnoringAlignment",
    "paged",
    "paginated",
    "paginatedRtl",
    "paginatedColumnsRtl",
];

/// One exported view node.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LayoutView {
    pub t: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sx: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sy: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dx: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dy: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rtl: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub c: Vec<LayoutView>,
}

/// One text measure recorded by the layout export.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum LayoutMeasure {
    Char {
        script: String,
        text: String,
        advance: f64,
        ascent: f64,
        descent: f64,
    },
    Run {
        script: String,
        #[serde(rename = "rightToLeft")]
        right_to_left: bool,
        pieces: Vec<String>,
        offsets: Vec<f64>,
        widths: Vec<f64>,
        width: f64,
    },
    Small {
        text: String,
        width: f64,
        height: f64,
    },
}

/// The `{view, measures}` document Java's `LayoutExporter.export` returns.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LayoutExport {
    pub view: LayoutView,
    pub measures: Vec<LayoutMeasure>,
}

/// One snippet and its view tree for every style variant.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LayoutCase {
    pub input: String,
    pub variants: BTreeMap<String, LayoutExport>,
}

/// A corpus layout, or the error Java writes when the file can't be read.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
enum CorpusLayout {
    Layout(LayoutExport),
    Error { error: String },
}

/// The style of a named `ExportFixtures.LAYOUT_VARIANTS` entry.
pub fn layout_variant_style(name: &str) -> JSeshStyle {
    let mut style = JSeshStyle::default();
    match name {
        "default" => {}
        "rtl" => style.options.text_direction = TextDirection::RightToLeft,
        "columns" => style.options.text_orientation = TextOrientation::Vertical,
        "columnsRtl" => {
            style.options.text_orientation = TextOrientation::Vertical;
            style.options.text_direction = TextDirection::RightToLeft;
        }
        "retrograde" => style.options.retrograde = true,
        "retrogradeRtl" => {
            style.options.retrograde = true;
            style.options.text_direction = TextDirection::RightToLeft;
        }
        "centered" => style.options.small_sign_centered = true,
        "uniformScaling" => style.options.uniform_quadrat_scaling = true,
        "columnsUniformScaling" => {
            style.options.text_orientation = TextOrientation::Vertical;
            style.options.uniform_quadrat_scaling = true;
        }
        "noWidthLimit" => style.options.honour_max_quadrat_width_in_lines = false,
        "wrapped" => style.geometry.wrap_width = WRAP_WIDTH,
        "wrappedIgnoringAlignment" => {
            style.geometry.wrap_width = WRAP_WIDTH;
            style.options.ignore_line_alignment = true;
        }
        "paged" => {
            style.geometry.page = PageSpecification {
                page_width: 200.0,
                page_height: 0.0,
                margin_left: 10.0,
                margin_right: 30.0,
                margin_top: 8.0,
                margin_bottom: 8.0,
            };
            style.geometry.left_margin = 10.0;
            style.geometry.top_margin = 8.0;
        }
        "paginated" => {
            style.geometry.page = PageSpecification {
                page_width: 200.0,
                page_height: 120.0,
                margin_left: 10.0,
                margin_right: 30.0,
                margin_top: 8.0,
                margin_bottom: 8.0,
            };
            style.geometry.left_margin = 10.0;
            style.geometry.top_margin = 8.0;
        }
        "paginatedRtl" => {
            style = layout_variant_style("paginated");
            style.options.text_direction = TextDirection::RightToLeft;
        }
        "paginatedColumnsRtl" => {
            style = layout_variant_style("paginatedRtl");
            style.options.text_orientation = TextOrientation::Vertical;
        }
        other => panic!("unknown layout variant {other}"),
    }
    style
}

/// The style of a document, with its header preferences applied.
pub fn style_for_text(text: &HieroglyphicText) -> JSeshStyle {
    let properties = &text.metadata.header_properties;
    if properties.is_empty() {
        JSeshStyle::default()
    } else {
        let preferences = document_preferences_from_map(properties);
        apply_document_preferences(&preferences, &JSeshStyle::default())
    }
}

/// Lays `text` out with the standard fonts and exports its view tree and the
/// measures it needed.
pub fn export_layout(text: &HieroglyphicText, style: &JSeshStyle) -> Result<LayoutExport, String> {
    export_layout_with_glyphs(text, style, default_glyph_provider())
}

/// Lays `text` out with `glyphs` (for documents with embedded signs) and
/// exports its view tree and the measures it needed.
pub fn export_layout_with_glyphs(
    text: &HieroglyphicText,
    style: &JSeshStyle,
    glyphs: &dyn GlyphProvider,
) -> Result<LayoutExport, String> {
    let drawer = HieroglyphDrawer::new(glyphs)?;
    let measurer = ApproximateTextMeasurer;
    let context = LayoutContext {
        style,
        drawer: &drawer,
        measurer: &measurer,
    };
    let view = build_view(text, &context);
    let mut recorder = MeasureRecorder::new(style, &measurer);
    let view = recorder.export_view(&view, &drawer);
    Ok(LayoutExport {
        view,
        measures: recorder.measures,
    })
}

/// Exports the parseable snippets, with every style variant.
///
/// Snippets which the parser rejects are skipped, as `ExportFixtures` does.
pub fn export_layout_cases(cases: &[&str]) -> Result<Vec<LayoutCase>, String> {
    let mut result = Vec::new();
    for mdc in cases {
        let text = match parse_mdc_structural(mdc) {
            Ok(text) => text,
            Err(_) => continue,
        };
        let mut variants = BTreeMap::new();
        for name in LAYOUT_VARIANT_NAMES {
            let style = layout_variant_style(name);
            variants.insert((*name).to_string(), export_layout(&text, &style)?);
        }
        result.push(LayoutCase {
            input: (*mdc).to_string(),
            variants,
        });
    }
    Ok(result)
}

/// Exports `layout/<name>.json` for every corpus file, with its own style.
pub fn export_corpus_layouts(output_dir: &Path, corpus_dir: &Path) -> Result<Vec<String>, String> {
    let layout_dir = output_dir.join("layout");
    std::fs::create_dir_all(&layout_dir)
        .map_err(|error| format!("create {}: {error}", layout_dir.display()))?;
    let names = corpus_file_names(corpus_dir).map_err(|error| error.to_string())?;
    for name in &names {
        let path = corpus_dir.join(name);
        let layout = match read_gly(path.to_str().unwrap_or_default()) {
            Ok(text) => {
                let style = style_for_text(&text);
                match export_layout(&text, &style) {
                    Ok(layout) => CorpusLayout::Layout(layout),
                    Err(error) => CorpusLayout::Error { error },
                }
            }
            Err(error) => CorpusLayout::Error {
                error: format!("{error:?}"),
            },
        };
        let file = format!("layout/{}.json", name.trim_end_matches(".gly"));
        let json_value = serde_json::to_value(&layout).map_err(|error| error.to_string())?;
        let json = java_json::serde_to_json(&json_value);
        std::fs::write(output_dir.join(&file), json)
            .map_err(|error| format!("write {file}: {error}"))?;
    }
    Ok(names)
}

/// Writes `layout-cases.json` and `layout/` into `output_dir`.
///
/// The protected Java fixtures are never touched: the caller chooses the
/// output directory.
pub fn export_layout_fixtures(
    output_dir: &Path,
    corpus_dir: &Path,
) -> Result<(usize, usize), String> {
    std::fs::create_dir_all(output_dir)
        .map_err(|error| format!("create {}: {error}", output_dir.display()))?;
    let cases = export_layout_cases(PARSER_CASES)?;
    let json_value = serde_json::to_value(&cases).map_err(|error| error.to_string())?;
    let json = java_json::serde_to_json(&json_value);
    std::fs::write(output_dir.join("layout-cases.json"), json)
        .map_err(|error| format!("write layout-cases.json: {error}"))?;
    let corpus = export_corpus_layouts(output_dir, corpus_dir)?;
    Ok((cases.len(), corpus.len()))
}

/// Text used by the embedded-signs comparison fixture.
pub const EMBEDDED_SIGNS_TEXT: &str = "sign1-A1:sign2-sign1*sign2-sign1&&A1-w&&&sign2-G17";

/// Two user drawings, 1800 units high as in the user sign folder: a triangle
/// and a narrow sign with a hole.
pub const EMBEDDED_SIGNS_SVG: [&str; 2] = [
    "<svg xmlns='http://www.w3.org/2000/svg' width='1600' height='1800'><path d='M 0 1800 L 800 0 L 1600 1800 Z'/></svg>",
    "<svg xmlns='http://www.w3.org/2000/svg' width='500' height='1200'><path d='M 0 0 L 500 0 L 500 1200 L 0 1200 Z M 100 100 L 100 1100 L 400 1100 L 400 100 Z'/></svg>",
];

/// The `embedded-signs.json` fixture, or a comparison copy of it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EmbeddedSignsLayout {
    pub source: String,
    pub variants: BTreeMap<String, LayoutExport>,
}

/// Builds a document with two embedded signs and lays it out in `default`,
/// `columnsRtl`, `retrograde`, as `ExportFixtures.exportEmbeddedSigns` does.
pub fn export_embedded_signs() -> Result<EmbeddedSignsLayout, String> {
    let mut embedded = EmbeddedSigns::default();
    for svg in EMBEDDED_SIGNS_SVG {
        embedded.add_sign_from_svg(svg.as_bytes(), Some("A1"), "Fixture sign")?;
    }

    let mut text = parse_mdc_structural(EMBEDDED_SIGNS_TEXT)
        .map_err(|error| format!("parse embedded-signs MdC: {error:?}"))?;
    let header_properties = embedded_signs_to_map(&embedded);
    let mut source_text = text.clone();
    source_text.metadata.header_properties = header_properties.clone();
    let source = crate::writer::to_mdc_document(&source_text);

    text.metadata.header_properties = header_properties;
    let default_style = style_for_text(&text);
    let provider = default_glyph_provider();
    let overlay = EmbeddedGlyphOverlay::new(provider, Some(&embedded));
    let mut variants = BTreeMap::new();

    for name in ["default", "columnsRtl", "retrograde"] {
        let style = if name == "default" {
            default_style.clone()
        } else {
            layout_variant_style(name)
        };
        variants.insert(
            name.to_string(),
            export_layout_with_glyphs(&text, &style, &overlay)?,
        );
    }

    Ok(EmbeddedSignsLayout { source, variants })
}

/// Writes `embedded-signs.json` into `output_dir`, without touching Java's
/// protected generated fixture.
pub fn export_embedded_signs_to(output_dir: &Path) -> Result<EmbeddedSignsLayout, String> {
    std::fs::create_dir_all(output_dir)
        .map_err(|error| format!("create {}: {error}", output_dir.display()))?;
    let export = export_embedded_signs()?;
    let json_value = serde_json::to_value(&export).map_err(|error| error.to_string())?;
    let json = java_json::serde_to_json(&json_value);
    std::fs::write(output_dir.join("embedded-signs.json"), json)
        .map_err(|error| format!("write embedded-signs.json: {error}"))?;
    Ok(export)
}

struct MeasureRecorder<'a> {
    style: &'a JSeshStyle,
    measurer: &'a dyn TextMeasurer,
    measures: Vec<LayoutMeasure>,
    seen: HashSet<String>,
}

impl<'a> MeasureRecorder<'a> {
    fn new(style: &'a JSeshStyle, measurer: &'a dyn TextMeasurer) -> Self {
        Self {
            style,
            measurer,
            measures: Vec::new(),
            seen: HashSet::new(),
        }
    }

    fn export_view(&mut self, view: &MDCView, drawer: &HieroglyphDrawer<'_>) -> LayoutView {
        self.record_measures(view, drawer);
        let mut children = Vec::with_capacity(view.subviews.len());
        for child in &view.subviews {
            children.push(self.export_view(child, drawer));
        }
        LayoutView {
            t: view_type(view),
            x: view.position.x,
            y: view.position.y,
            w: view.width,
            h: view.height,
            sx: (view.x_scale != 1.0).then_some(view.x_scale),
            sy: (view.y_scale != 1.0).then_some(view.y_scale),
            dx: (view.delta_base_x != 0.0).then_some(view.delta_base_x),
            dy: (view.delta_base_y != 0.0).then_some(view.delta_base_y),
            rtl: (view.direction == TextDirection::RightToLeft).then_some(true),
            c: children,
        }
    }

    /// Records the measures the layout of `view` needed, as Java's
    /// `LayoutExporter.recordMeasures` does.
    fn record_measures(&mut self, view: &MDCView, drawer: &HieroglyphDrawer<'_>) {
        match &view.model {
            ViewModel::AlphabeticCharacter(c) => {
                let text = display_string(c, &self.style.fonts);
                let script = script_name(c.script);
                let key = format!("char\u{0}{script}\u{0}{text}");
                if self.seen.insert(key) {
                    let metrics =
                        self.measurer
                            .character_metrics(&self.style.fonts, c.script, &text);
                    self.measures.push(LayoutMeasure::Char {
                        script: script.to_string(),
                        text,
                        advance: metrics.advance,
                        ascent: metrics.ascent,
                        descent: metrics.descent,
                    });
                }
            }
            ViewModel::Superscript(text) => self.record_small(text),
            ViewModel::Hieroglyph(h) if h.symbol_code == symbol_codes::SMALLTEXT => {
                self.record_small(&h.small_text);
            }
            ViewModel::Hieroglyph(h)
                if h.symbol_code == symbol_codes::MDCCODE && !drawer.is_known(h.code()) =>
            {
                self.record_small(h.code());
            }
            _ => {}
        }

        let count = view.subviews.len();
        let mut i = 0;
        while i < count {
            let first = match &view.subviews[i].model {
                ViewModel::AlphabeticCharacter(c) => c,
                _ => {
                    i += 1;
                    continue;
                }
            };
            let mut end = i + 1;
            while end < count {
                match &view.subviews[end].model {
                    ViewModel::AlphabeticCharacter(c) if c.is_same_script_as(first) => end += 1,
                    _ => break,
                }
            }
            let mut pieces = Vec::with_capacity(end - i);
            for child in &view.subviews[i..end] {
                if let ViewModel::AlphabeticCharacter(c) = &child.model {
                    pieces.push(display_string(c, &self.style.fonts));
                }
            }
            let right_to_left = is_run_right_to_left(&pieces);
            let script = script_name(first.script);
            let key = format!(
                "run\u{0}{script}\u{0}{right_to_left}\u{0}{}",
                pieces.join("\u{1}")
            );
            if self.seen.insert(key) {
                let measure = self.measurer.measure_run(
                    &self.style.fonts,
                    first.script,
                    &pieces,
                    right_to_left,
                );
                self.measures.push(LayoutMeasure::Run {
                    script: script.to_string(),
                    right_to_left,
                    pieces,
                    offsets: measure.offsets,
                    widths: measure.widths,
                    width: measure.width,
                });
            }
            i = end;
        }
    }

    fn record_small(&mut self, text: &str) {
        let key = format!("small\u{0}{text}");
        if self.seen.insert(key) {
            let dimensions = self
                .measurer
                .small_text_dimensions(&self.style.small_text_font(), text);
            self.measures.push(LayoutMeasure::Small {
                text: text.to_string(),
                width: dimensions.width,
                height: dimensions.height,
            });
        }
    }
}

fn view_type(view: &MDCView) -> String {
    match &view.model {
        ViewModel::Hieroglyph(h) => format!("Hieroglyph:{}", h.code()),
        other => other.kind_name().to_string(),
    }
}

fn script_name(script: ScriptCode) -> &'static str {
    script.name()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variants_match_the_java_names_and_styles() {
        assert_eq!(LAYOUT_VARIANT_NAMES.len(), 16);
        let columns = layout_variant_style("columnsRtl");
        assert_eq!(columns.options.text_orientation, TextOrientation::Vertical);
        assert_eq!(columns.options.text_direction, TextDirection::RightToLeft);
        assert_eq!(
            layout_variant_style("wrapped").geometry.wrap_width,
            WRAP_WIDTH
        );
        let paginated = layout_variant_style("paginated");
        assert_eq!(paginated.geometry.page.page_width, 200.0);
        assert_eq!(paginated.geometry.page.page_height, 120.0);
        assert_eq!(paginated.geometry.page.margin_right, 30.0);
    }

    #[test]
    fn embedded_signs_comparison_uses_the_three_java_variants() {
        let export = export_embedded_signs().expect("embedded signs");
        let mut names = export.variants.keys().cloned().collect::<Vec<_>>();
        names.sort();
        assert_eq!(names, vec!["columnsRtl", "default", "retrograde"]);
        let body = export.source.lines().last().unwrap_or_default();
        assert_eq!(body, "sign1-A1:sign2-sign1*sign2-sign1**A1-w&&&sign2-G17");
        assert!(export.source.contains("++JSesh_embedded_sign_sign1"));
        assert!(export.source.contains("++JSesh_embedded_sign_sign2"));
    }

    #[test]
    fn exports_a_view_tree_and_its_measures() {
        let text = parse_mdc_structural("+labcd+s").expect("parse");
        let export = export_layout(&text, &JSeshStyle::default()).expect("layout export");
        assert_eq!(export.view.t, "HieroglyphicText");
        assert!(export
            .measures
            .iter()
            .any(|measure| matches!(measure, LayoutMeasure::Run { .. })));
        assert!(export
            .measures
            .iter()
            .any(|measure| matches!(measure, LayoutMeasure::Char { .. })));
    }
}
