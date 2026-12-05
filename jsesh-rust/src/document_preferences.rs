//! Per-document preferences saved in the JSesh file header.
//!
//! Port of `jsesh-js/packages/core/src/document/preferences.ts`
//! (`jsesh.document.DocumentPreferences` + `DocumentHeaderCodec`). Reading is
//! tolerant: unknown properties and invalid values are ignored, missing ones
//! get their default. Writing sorts keys. Faz 2 `io`.
//!
//! Bounded scope: reads/writes the `JSesh_…` keys for the current format;
//! **legacy** (pre-`JSesh_unit`, points-based) key conversion
//! (`WRITE_LEGACY_KEYS`, `readLegacy`) is not yet implemented.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::layout_settings::*;

const UNIT: &str = "JSesh_unit";
const SMALL_BODY_LIMIT: &str = "JSesh_smallbodylimit";
const SHADING: &str = "JSesh_shading";
const RED_SIGNS: &str = "JSesh_redsigns";

const PAGE_WIDTH: &str = "JSesh_page_width";
const PAGE_HEIGHT: &str = "JSesh_page_height";
const MARGIN_LEFT: &str = "JSesh_page_margin_left";
const MARGIN_RIGHT: &str = "JSesh_page_margin_right";
const MARGIN_TOP: &str = "JSesh_page_margin_top";
const MARGIN_BOTTOM: &str = "JSesh_page_margin_bottom";

const PAGE_NUMBER_POSITION: &str = "JSesh_page_number_position";
const PAGE_TITLE_POSITION: &str = "JSesh_page_title_position";
const PAGE_TEXTS_ALTERNATE: &str = "JSesh_page_texts_alternate";
const PAGE_TITLE: &str = "JSesh_page_title";

const PAGE_TEXT_POSITIONS: &[&str] = &[
    "NONE",
    "TOP_LEFT",
    "TOP_CENTER",
    "TOP_RIGHT",
    "BOTTOM_LEFT",
    "BOTTOM_CENTER",
    "BOTTOM_RIGHT",
];

/// Per-document layout preferences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocumentPreferences {
    /// Unit of the document (quadrat height), in points.
    pub unit: f64,
    /// Layout settings, all set, lengths in percents of the unit.
    pub settings: ResolvedLayoutSettings,
    /// Height of A1, in points, under which signs use the small body font.
    pub small_body_scale_limit: f64,
    pub use_lines_for_shading: bool,
    /// Red quadrats drawn in black and underlined (monochrome convention).
    pub use_underline_for_red: bool,
    /// Page width; `0` means no page (as large as the text).
    pub page_width: f64,
    pub page_height: f64,
    pub margin_left: f64,
    pub margin_right: f64,
    pub margin_top: f64,
    pub margin_bottom: f64,
    /// `NONE`, `TOP_LEFT`, `TOP_CENTER`, `TOP_RIGHT`, `BOTTOM_LEFT`,
    /// `BOTTOM_CENTER` or `BOTTOM_RIGHT`.
    pub page_number_position: String,
    pub page_title_position: String,
    pub page_texts_alternate: bool,
    /// Title written on each page; may contain spaces.
    pub page_title: String,
}

impl Default for DocumentPreferences {
    fn default() -> Self {
        DocumentPreferences {
            unit: DEFAULT_UNIT,
            settings: ResolvedLayoutSettings::document_defaults(),
            small_body_scale_limit: 12.0,
            use_lines_for_shading: false,
            use_underline_for_red: false,
            page_width: 0.0,
            page_height: 0.0,
            margin_left: 0.0,
            margin_right: 0.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            page_number_position: "NONE".to_string(),
            page_title_position: "NONE".to_string(),
            page_texts_alternate: false,
            page_title: String::new(),
        }
    }
}

/// The header property key for a layout setting (`JSesh_<name>`).
pub fn header_key(name: &str) -> String {
    format!("JSesh_{name}")
}

/// The value in points of a length setting.
pub fn preference_points(preferences: &DocumentPreferences, name: &str) -> f64 {
    let percents = match preferences.settings.get(name) {
        Some(SettingValue::Length(v)) => v,
        _ => 0.0,
    };
    preferences.unit * percents / 100.0
}

fn map_get<'a>(map: &'a [(String, String)], key: &str) -> Option<&'a str> {
    map.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn num(text: Option<&str>, default: f64) -> f64 {
    match text {
        None => default,
        Some(t) => match t.trim().parse::<f64>() {
            Ok(d) if d.is_finite() => d,
            _ => default,
        },
    }
}

fn positive(text: Option<&str>, default: f64) -> f64 {
    let d = num(text, default);
    if d > 0.0 {
        d
    } else {
        default
    }
}

fn flag(text: Option<&str>) -> Option<bool> {
    match text {
        None => None,
        Some(t) => parse_flag(t),
    }
}

fn position(text: Option<&str>) -> String {
    match text {
        Some(t) if PAGE_TEXT_POSITIONS.contains(&t.trim()) => t.trim().to_string(),
        _ => "NONE".to_string(),
    }
}

/// `Double.toString`, for values written in points (`18.0` rather than `18`).
fn java_double_to_string(d: f64) -> String {
    if d == d.trunc() && d.is_finite() {
        format!("{d:.1}")
    } else {
        format!("{d}")
    }
}

/// Read preferences from header properties (current format); unknown properties
/// and invalid values are ignored, missing ones get defaults.
pub fn document_preferences_from_map(map: &[(String, String)]) -> DocumentPreferences {
    let mut prefs = DocumentPreferences::default();

    let unit_key = map_get(map, UNIT);
    prefs.unit = positive(unit_key.or(map_get(map, "JSesh_max_quadrantHeight")), DEFAULT_UNIT);

    // layout settings, in output order so `innerquadratgap` can inherit `quadratgap`
    let mut settings = ResolvedLayoutSettings::document_defaults();
    for def in LAYOUT_SETTINGS {
        let key = header_key(def.name);
        let mut value = match map_get(map, &key) {
            Some(text) => parse_layout_setting(def.name, text),
            None => None,
        };
        if value.is_none() && def.name == "innerquadratgap" {
            value = settings.get("quadratgap");
        }
        if let Some(v) = value {
            settings.set(def.name, v);
        }
    }
    prefs.settings = settings;

    let shading = map_get(map, SHADING);
    prefs.use_lines_for_shading = match shading {
        Some(s) => s.trim() == "lines",
        None => flag(map_get(map, "JSesh_use_lines_for_shading")).unwrap_or(false),
    };
    prefs.use_underline_for_red = matches!(map_get(map, RED_SIGNS).map(str::trim), Some("underline"));

    prefs.small_body_scale_limit = positive(
        map_get(map, SMALL_BODY_LIMIT).or(map_get(map, "JSesh_small_body_scale_limit")),
        12.0,
    );

    prefs.page_width = num(map_get(map, PAGE_WIDTH), 0.0);
    prefs.page_height = num(map_get(map, PAGE_HEIGHT), 0.0);
    prefs.margin_left = num(map_get(map, MARGIN_LEFT), 0.0);
    prefs.margin_right = num(map_get(map, MARGIN_RIGHT), 0.0);
    prefs.margin_top = num(map_get(map, MARGIN_TOP), 0.0);
    prefs.margin_bottom = num(map_get(map, MARGIN_BOTTOM), 0.0);
    prefs.page_number_position = position(map_get(map, PAGE_NUMBER_POSITION));
    prefs.page_title_position = position(map_get(map, PAGE_TITLE_POSITION));
    prefs.page_texts_alternate = flag(map_get(map, PAGE_TEXTS_ALTERNATE)).unwrap_or(false);
    prefs.page_title = map_get(map, PAGE_TITLE).unwrap_or("").to_string();

    prefs
}

/// Write preferences as header properties, sorted by name (as Java does).
pub fn document_preferences_to_map(preferences: &DocumentPreferences) -> Vec<(String, String)> {
    let mut result: BTreeMap<String, String> = BTreeMap::new();

    result.insert(UNIT.to_string(), format_length(preferences.unit));
    for def in LAYOUT_SETTINGS {
        if let Some(value) = preferences.settings.get(def.name) {
            result.insert(header_key(def.name), format_layout_setting(def.name, value));
        }
    }
    result.insert(
        SMALL_BODY_LIMIT.to_string(),
        format_length(preferences.small_body_scale_limit),
    );
    result.insert(
        SHADING.to_string(),
        (if preferences.use_lines_for_shading { "lines" } else { "gray" }).to_string(),
    );
    result.insert(
        RED_SIGNS.to_string(),
        (if preferences.use_underline_for_red { "underline" } else { "colour" }).to_string(),
    );

    if preferences.page_width > 0.0 {
        result.insert(PAGE_WIDTH.to_string(), java_double_to_string(preferences.page_width));
        result.insert(PAGE_HEIGHT.to_string(), java_double_to_string(preferences.page_height));
        result.insert(MARGIN_LEFT.to_string(), java_double_to_string(preferences.margin_left));
        result.insert(MARGIN_RIGHT.to_string(), java_double_to_string(preferences.margin_right));
        result.insert(MARGIN_TOP.to_string(), java_double_to_string(preferences.margin_top));
        result.insert(MARGIN_BOTTOM.to_string(), java_double_to_string(preferences.margin_bottom));

        let has_page_texts = preferences.page_number_position != "NONE"
            || (preferences.page_title_position != "NONE" && !preferences.page_title.is_empty());
        if has_page_texts {
            result.insert(PAGE_NUMBER_POSITION.to_string(), preferences.page_number_position.clone());
            result.insert(PAGE_TITLE_POSITION.to_string(), preferences.page_title_position.clone());
            if preferences.page_texts_alternate {
                result.insert(PAGE_TEXTS_ALTERNATE.to_string(), "true".to_string());
            }
            if !preferences.page_title.is_empty() {
                let cleaned = preferences
                    .page_title
                    .replace(|c| c == '\r' || c == '\n', " ");
                result.insert(PAGE_TITLE.to_string(), cleaned);
            }
        }
    }

    result.into_iter().collect()
}
