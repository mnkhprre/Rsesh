//! Phase 4 layout parity test against `jsesh-js` golden fixtures (derived from Java JSesh).
//!
//! Compares every view tree in `jsesh-js/fixtures/generated/layout-cases.json`
//! (all 16 style variants) and every corpus document in
//! `jsesh-js/fixtures/generated/layout/*.json` within relative tolerance `1e-3`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use jsesh_rust::document_preferences::document_preferences_from_map;
use jsesh_rust::embedded_signs::embedded_signs_from_map;
use jsesh_rust::glyphs::FileGlyphProvider;
use jsesh_rust::mdcreader::parse_mdc_structural;
use jsesh_rust::model::TextDirection;
use jsesh_rust::read_gly;
use jsesh_rust::render::glyph_drawer::{EmbeddedGlyphOverlay, HieroglyphDrawer};
use jsesh_rust::render::layout::{build_view, LayoutContext};
use jsesh_rust::render::style::{
    apply_document_preferences, JSeshStyle, PageSpecification, ScriptCode,
};
use jsesh_rust::render::text::{
    CharacterMetrics, RunMeasure, SmallTextDimensions, TextMeasurer,
};
use jsesh_rust::render::view::{MDCView, ViewModel};

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum JavaMeasure {
    Run {
        script: String,
        #[serde(rename = "rightToLeft")]
        right_to_left: bool,
        pieces: Vec<String>,
        offsets: Vec<f64>,
        widths: Vec<f64>,
        width: f64,
    },
    Char {
        script: String,
        text: String,
        advance: f64,
        ascent: f64,
        descent: f64,
    },
    Small {
        text: String,
        width: f64,
        height: f64,
        #[serde(default)]
        ascent: Option<f64>,
    },
}

#[derive(Deserialize)]
struct JavaView {
    t: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    #[serde(default)]
    sx: Option<f64>,
    #[serde(default)]
    sy: Option<f64>,
    #[serde(default)]
    dx: Option<f64>,
    #[serde(default)]
    dy: Option<f64>,
    #[serde(default)]
    rtl: Option<bool>,
    #[serde(default)]
    c: Vec<JavaView>,
}

#[derive(Deserialize)]
struct JavaLayout {
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    view: Option<JavaView>,
    #[serde(default)]
    measures: Vec<JavaMeasure>,
}

#[derive(Deserialize)]
struct LayoutCase {
    input: String,
    variants: HashMap<String, JavaLayout>,
}

struct ReplayMeasurer {
    runs: HashMap<(String, bool, Vec<String>), RunMeasure>,
    chars: HashMap<(String, String), CharacterMetrics>,
    small: HashMap<String, SmallTextDimensions>,
}

impl ReplayMeasurer {
    fn new(measures: Vec<JavaMeasure>) -> Self {
        let mut runs = HashMap::new();
        let mut chars = HashMap::new();
        let mut small = HashMap::new();
        for m in measures {
            match m {
                JavaMeasure::Run {
                    script,
                    right_to_left,
                    pieces,
                    offsets,
                    widths,
                    width,
                } => {
                    runs.insert(
                        (script, right_to_left, pieces),
                        RunMeasure {
                            offsets,
                            widths,
                            width,
                        },
                    );
                }
                JavaMeasure::Char {
                    script,
                    text,
                    advance,
                    ascent,
                    descent,
                } => {
                    chars.insert(
                        (script, text),
                        CharacterMetrics {
                            advance,
                            ascent,
                            descent,
                        },
                    );
                }
                JavaMeasure::Small {
                    text,
                    width,
                    height,
                    ascent,
                } => {
                    small.insert(
                        text,
                        SmallTextDimensions {
                            width,
                            height,
                            ascent,
                        },
                    );
                }
            }
        }
        Self { runs, chars, small }
    }
}

fn script_key(script: ScriptCode) -> &'static str {
    match script {
        ScriptCode::Latin => "LATIN",
        ScriptCode::Bold => "BOLD",
        ScriptCode::Italic => "ITALIC",
        ScriptCode::Transliteration => "TRANSLITERATION",
        ScriptCode::Coptic => "COPTIC",
        ScriptCode::Greek => "GREEK",
        ScriptCode::Hebrew => "HEBREW",
        ScriptCode::Cyrillic => "CYRILLIC",
        ScriptCode::Other => "OTHER",
    }
}

impl TextMeasurer for ReplayMeasurer {
    fn measure_run(
        &self,
        _fonts: &jsesh_rust::render::style::FontSpecification,
        script: ScriptCode,
        pieces: &[String],
        right_to_left: bool,
    ) -> RunMeasure {
        let key = (script_key(script).to_string(), right_to_left, pieces.to_vec());
        self.runs
            .get(&key)
            .cloned()
            .unwrap_or_else(|| panic!("No Java measure for run {:?}", key))
    }

    fn character_metrics(
        &self,
        _fonts: &jsesh_rust::render::style::FontSpecification,
        script: ScriptCode,
        text: &str,
    ) -> CharacterMetrics {
        let key = (script_key(script).to_string(), text.to_string());
        self.chars
            .get(&key)
            .copied()
            .unwrap_or_else(|| panic!("No Java measure for char {:?}", key))
    }

    fn small_text_dimensions(
        &self,
        _font: &jsesh_rust::render::style::FontDescription,
        text: &str,
    ) -> SmallTextDimensions {
        self.small
            .get(text)
            .copied()
            .unwrap_or_else(|| panic!("No Java measure for small text {:?}", text))
    }
}

fn view_type(v: &MDCView) -> String {
    match &v.model {
        ViewModel::Hieroglyph(h) => format!("Hieroglyph:{}", h.code()),
        other => other.kind_name().to_string(),
    }
}

fn compare_views(actual: &MDCView, expected: &JavaView, path: &str, tolerance: f64) -> Option<String> {
    let here = format!("{path}/{}", expected.t);
    let actual_t = view_type(actual);
    if actual_t != expected.t {
        return Some(format!("{here}: type {actual_t}, Java: {}", expected.t));
    }
    let values = [
        ("x", actual.position.x, expected.x),
        ("y", actual.position.y, expected.y),
        ("w", actual.width, expected.w),
        ("h", actual.height, expected.h),
        ("sx", actual.x_scale, expected.sx.unwrap_or(1.0)),
        ("sy", actual.y_scale, expected.sy.unwrap_or(1.0)),
        ("dx", actual.delta_base_x, expected.dx.unwrap_or(0.0)),
        ("dy", actual.delta_base_y, expected.dy.unwrap_or(0.0)),
    ];
    for (name, a, e) in values {
        if (a - e).abs() > tolerance * 1.0_f64.max(e.abs()) {
            return Some(format!("{here}: {name} = {a}, Java: {e}"));
        }
    }
    if (actual.direction == TextDirection::RightToLeft) != expected.rtl.unwrap_or(false) {
        return Some(format!(
            "{here}: direction {:?}, Java rtl: {:?}",
            actual.direction, expected.rtl
        ));
    }
    if actual.subviews.len() != expected.c.len() {
        return Some(format!(
            "{here}: {} subviews, Java: {}",
            actual.subviews.len(),
            expected.c.len()
        ));
    }
    for (i, child) in expected.c.iter().enumerate() {
        if let Some(diff) = compare_views(&actual.subviews[i], child, &format!("{here}[{i}]"), tolerance) {
            return Some(diff);
        }
    }
    None
}

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn glyph_provider() -> FileGlyphProvider {
    let dir = manifest_dir().join("public").join("glyphs-data");
    FileGlyphProvider::new(dir.to_str().expect("utf8 path")).expect("load public/glyphs-data")
}

fn fixtures_dir() -> PathBuf {
    manifest_dir().join("..").join("jsesh-js").join("fixtures").join("generated")
}

fn corpus_dir() -> PathBuf {
    manifest_dir()
        .join("..")
        .join("jsesh-texts")
        .join("src")
        .join("main")
        .join("assets")
        .join("jsesh-texts")
}

fn variant_style(name: &str) -> JSeshStyle {
    let mut s = JSeshStyle::default();
    match name {
        "default" => {}
        "rtl" => s.options.text_direction = TextDirection::RightToLeft,
        "columns" => s.options.text_orientation = jsesh_rust::model::TextOrientation::Vertical,
        "columnsRtl" => {
            s.options.text_orientation = jsesh_rust::model::TextOrientation::Vertical;
            s.options.text_direction = TextDirection::RightToLeft;
        }
        "retrograde" => s.options.retrograde = true,
        "retrogradeRtl" => {
            s.options.retrograde = true;
            s.options.text_direction = TextDirection::RightToLeft;
        }
        "centered" => s.options.small_sign_centered = true,
        "uniformScaling" => s.options.uniform_quadrat_scaling = true,
        "columnsUniformScaling" => {
            s.options.text_orientation = jsesh_rust::model::TextOrientation::Vertical;
            s.options.uniform_quadrat_scaling = true;
        }
        "noWidthLimit" => s.options.honour_max_quadrat_width_in_lines = false,
        "wrapped" => s.geometry.wrap_width = 150.0,
        "wrappedIgnoringAlignment" => {
            s.geometry.wrap_width = 150.0;
            s.options.ignore_line_alignment = true;
        }
        "paged" => {
            s.geometry.page = PageSpecification {
                page_width: 200.0,
                page_height: 0.0,
                margin_left: 10.0,
                margin_right: 30.0,
                margin_top: 8.0,
                margin_bottom: 8.0,
            };
            s.geometry.left_margin = 10.0;
            s.geometry.top_margin = 8.0;
        }
        "paginated" => {
            s.geometry.page = PageSpecification {
                page_width: 200.0,
                page_height: 120.0,
                margin_left: 10.0,
                margin_right: 30.0,
                margin_top: 8.0,
                margin_bottom: 8.0,
            };
            s.geometry.left_margin = 10.0;
            s.geometry.top_margin = 8.0;
        }
        "paginatedRtl" => {
            s = variant_style("paginated");
            s.options.text_direction = TextDirection::RightToLeft;
        }
        "paginatedColumnsRtl" => {
            s = variant_style("paginatedRtl");
            s.options.text_orientation = jsesh_rust::model::TextOrientation::Vertical;
        }
        other => panic!("Unknown variant {other}"),
    }
    s
}

#[test]
fn layout_cases_match_java_fixtures() {
    let cases_path = fixtures_dir().join("layout-cases.json");
    if !cases_path.exists() {
        eprintln!("Skipping layout_cases_match_java_fixtures: {} not found", cases_path.display());
        return;
    }
    let raw = std::fs::read_to_string(&cases_path).expect("read layout-cases.json");
    let cases: Vec<LayoutCase> = serde_json::from_str(&raw).expect("parse layout-cases.json");
    let provider = glyph_provider();
    let drawer = HieroglyphDrawer::new(&provider).expect("create HieroglyphDrawer");

    let mut total = 0usize;
    let mut failures = Vec::new();
    for case in cases {
        let doc = parse_mdc_structural(&case.input)
            .unwrap_or_else(|e| panic!("parse_mdc_structural({:?}): {e:?}", case.input));
        for (variant, java) in case.variants {
            total += 1;
            let expected = java.view.expect("variant view");
            let measurer = ReplayMeasurer::new(java.measures);
            let style = variant_style(&variant);
            let ctx = LayoutContext {
                style: &style,
                drawer: &drawer,
                measurer: &measurer,
            };
            let actual = build_view(&doc, &ctx);
            if let Some(diff) = compare_views(&actual, &expected, "", 1e-3) {
                failures.push(format!("{:?} ({variant}): {diff}", case.input));
            }
        }
    }

    eprintln!("layout-cases checked: {total}, failures: {}", failures.len());
    assert!(
        failures.is_empty(),
        "Layout case failures ({}/{}):\n{}",
        failures.len(),
        total,
        failures.iter().take(25).cloned().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn corpus_layout_matches_java_fixtures() {
    let index_path = fixtures_dir().join("corpus").join("index.json");
    if !index_path.exists() {
        eprintln!("Skipping corpus_layout_matches_java_fixtures: {} not found", index_path.display());
        return;
    }
    let index_raw = std::fs::read_to_string(&index_path).expect("read corpus/index.json");
    let files: Vec<String> = serde_json::from_str(&index_raw).expect("parse corpus/index.json");
    let provider = glyph_provider();

    let mut total = 0usize;
    let mut failures = Vec::new();
    for file in files {
        let json_name = format!("{}.json", file.trim_end_matches(".gly"));
        let java_path = Path::new(&fixtures_dir()).join("layout").join(&json_name);
        let java_raw = std::fs::read_to_string(&java_path)
            .unwrap_or_else(|e| panic!("read {}: {e}", java_path.display()));
        let java: JavaLayout = serde_json::from_str(&java_raw)
            .unwrap_or_else(|e| panic!("parse {}: {e}", java_path.display()));
        if java.error.is_some() {
            continue;
        }
        let expected = match java.view {
            Some(v) => v,
            None => continue,
        };
        total += 1;

        let gly_path = corpus_dir().join(&file);
        let doc = read_gly(gly_path.to_str().expect("utf8 path"))
            .unwrap_or_else(|e| panic!("read_gly {}: {e:?}", gly_path.display()));
        let prefs = document_preferences_from_map(&doc.metadata.header_properties);
        let embedded = embedded_signs_from_map(&doc.metadata.header_properties);
        let style = apply_document_preferences(&prefs, &JSeshStyle::default());
        let overlay = EmbeddedGlyphOverlay::new(
            &provider,
            if embedded.signs.is_empty() {
                None
            } else {
                Some(&embedded)
            },
        );
        let drawer = HieroglyphDrawer::new(&overlay).expect("create overlay drawer");
        let measurer = ReplayMeasurer::new(java.measures);
        let ctx = LayoutContext {
            style: &style,
            drawer: &drawer,
            measurer: &measurer,
        };
        let actual = build_view(&doc, &ctx);
        if let Some(diff) = compare_views(&actual, &expected, "", 1e-3) {
            failures.push(format!("{file}: {diff}"));
        }
    }

    eprintln!("corpus layouts checked: {total}, failures: {}", failures.len());
    assert!(
        failures.is_empty(),
        "Corpus layout failures ({}/{}):\n{}",
        failures.len(),
        total,
        failures.iter().take(25).cloned().collect::<Vec<_>>().join("\n")
    );
}
