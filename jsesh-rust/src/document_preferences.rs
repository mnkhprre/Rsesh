//! Per-document preferences saved in the JSesh file header.
//!
//! Port of `jsesh-js/packages/core/src/document/preferences.ts`
//! (`jsesh.document.DocumentPreferences` + `DocumentHeaderCodec`). Reading is
//! tolerant: unknown properties and invalid values are ignored, missing ones
//! get their default. Writing sorts keys. Faz 2 `io`.
//!
//! Reads/writes the `JSesh_…` keys for the current format and converts
//! **legacy** (pre-`JSesh_unit`, points-based) properties (`readLegacy`,
//! `WRITE_LEGACY_KEYS`).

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

/// Write the old-format properties as well (`DocumentHeaderCodec.WRITE_LEGACY_KEYS`).
pub const WRITE_LEGACY_KEYS: bool = true;

/// The old property of each layout setting (lengths in points for LENGTH kind).
const LEGACY_KEYS: &[(&str, &str)] = &[
    ("layout", "JSesh_page_orientation"),
    ("dir", "JSesh_page_direction"),
    ("quadratheight", "JSesh_max_quadrantHeight"),
    ("quadratwidth", "JSesh_max_quadrant_width"),
    ("signheight", "JSesh_standard_sign_height"),
    ("linegap", "JSesh_line_skip"),
    ("columngap", "JSesh_column_skip"),
    ("quadratgap", "JSesh_small_skip"),
    // The old line skip was also the space between the quadrats of a column.
    ("columnquadratgap", "JSesh_line_skip"),
    ("cartouchelinewidth", "JSesh_cartouche_line_width"),
    ("textbaseline", "JSesh_alphabetic_text_baseline"),
    ("fitsigns", "JSesh_fit_lone_signs"),
    (
        "honourmaxquadratwidth",
        "JSesh_limit_quadrat_width_in_lines",
    ),
    ("centresmallsigns", "JSesh_small_sign_centered"),
];

fn legacy_key(name: &str) -> Option<&'static str> {
    LEGACY_KEYS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, k)| *k)
}

/// Per-document layout preferences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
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

impl DocumentPreferences {
    pub fn has_page(&self) -> bool {
        self.page_width > 0.0
    }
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

/// True for keys written/managed by `document_preferences_to_map` and legacy aliases.
pub fn is_managed_document_header_key(key: &str) -> bool {
    matches!(
        key,
        UNIT
            | SMALL_BODY_LIMIT
            | "JSesh_small_body_scale_limit"
            | SHADING
            | "JSesh_use_lines_for_shading"
            | RED_SIGNS
            | PAGE_WIDTH
            | PAGE_HEIGHT
            | MARGIN_LEFT
            | MARGIN_RIGHT
            | MARGIN_TOP
            | MARGIN_BOTTOM
            | "JSesh_margin_left"
            | "JSesh_margin_right"
            | "JSesh_margin_top"
            | "JSesh_margin_bottom"
            | PAGE_NUMBER_POSITION
            | PAGE_TITLE_POSITION
            | PAGE_TEXTS_ALTERNATE
            | PAGE_TITLE
            | "JSesh_page_orientation"
            | "JSesh_page_direction"
            | "JSesh_max_quadrantHeight"
            | "JSesh_max_quadrant_width"
            | "JSesh_standard_sign_height"
            | "JSesh_line_skip"
            | "JSesh_column_skip"
            | "JSesh_small_skip"
            | "JSesh_cartouche_line_width"
            | "JSesh_alphabetic_text_baseline"
            | "JSesh_fit_lone_signs"
            | "JSesh_limit_quadrat_width_in_lines"
            | "JSesh_small_sign_centered"
    ) || key
        .strip_prefix("JSesh_")
        .is_some_and(is_layout_setting_name)
}

/// Read preferences from header properties (current format); unknown properties
/// and invalid values are ignored, missing ones get defaults.
pub fn document_preferences_from_map(map: &[(String, String)]) -> DocumentPreferences {
    let mut prefs = DocumentPreferences::default();

    let unit_key = map_get(map, UNIT);
    // A header without `JSesh_unit` is an old one, with every length in points.
    let legacy = !map.iter().any(|(k, _)| k == UNIT);
    prefs.unit = positive(
        unit_key.or(map_get(map, "JSesh_max_quadrantHeight")),
        DEFAULT_UNIT,
    );

    // layout settings, in output order so `innerquadratgap` can inherit `quadratgap`
    let mut settings = ResolvedLayoutSettings::document_defaults();
    for def in LAYOUT_SETTINGS {
        let key = header_key(def.name);
        let mut value = match map_get(map, &key) {
            Some(text) => parse_layout_setting(def.name, text),
            None => None,
        };
        if value.is_none() && legacy {
            if let Some(legacy_key) = legacy_key(def.name) {
                value = read_legacy(def, map_get(map, legacy_key), prefs.unit);
            }
        }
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
    prefs.use_underline_for_red =
        matches!(map_get(map, RED_SIGNS).map(str::trim), Some("underline"));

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

fn read_legacy(def: &LayoutSettingDef, text: Option<&str>, unit: f64) -> Option<SettingValue> {
    match def.kind {
        LayoutSettingKind::Length => {
            // A missing length had its old default value, in points.
            let default_points = match def.document_default {
                SettingValue::Length(d) => d * DEFAULT_UNIT / 100.0,
                _ => 0.0,
            };
            let d = num(text, default_points);
            Some(SettingValue::Length(normalise_length(d / unit * 100.0)))
        }
        LayoutSettingKind::Flag => flag(text).map(SettingValue::Flag),
        LayoutSettingKind::Orientation => match text.map(str::trim) {
            Some("HORIZONTAL") => Some(SettingValue::Orientation(LayoutOrientation::Horizontal)),
            Some("VERTICAL") => Some(SettingValue::Orientation(LayoutOrientation::Vertical)),
            _ => None,
        },
        LayoutSettingKind::Direction => match text.map(str::trim) {
            Some("LEFT_TO_RIGHT") | Some("LEFTTORIGHT") => {
                Some(SettingValue::Direction(LayoutDirection::LeftToRight))
            }
            Some("RIGHT_TO_LEFT") | Some("RIGHTTOLEFT") => {
                Some(SettingValue::Direction(LayoutDirection::RightToLeft))
            }
            _ => None,
        },
    }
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
        (if preferences.use_lines_for_shading {
            "lines"
        } else {
            "gray"
        })
        .to_string(),
    );
    result.insert(
        RED_SIGNS.to_string(),
        (if preferences.use_underline_for_red {
            "underline"
        } else {
            "colour"
        })
        .to_string(),
    );

    if WRITE_LEGACY_KEYS {
        put_legacy_keys(preferences, &mut result);
    }

    if preferences.page_width > 0.0 {
        result.insert(
            PAGE_WIDTH.to_string(),
            java_double_to_string(preferences.page_width),
        );
        result.insert(
            PAGE_HEIGHT.to_string(),
            java_double_to_string(preferences.page_height),
        );
        result.insert(
            MARGIN_LEFT.to_string(),
            java_double_to_string(preferences.margin_left),
        );
        result.insert(
            MARGIN_RIGHT.to_string(),
            java_double_to_string(preferences.margin_right),
        );
        result.insert(
            MARGIN_TOP.to_string(),
            java_double_to_string(preferences.margin_top),
        );
        result.insert(
            MARGIN_BOTTOM.to_string(),
            java_double_to_string(preferences.margin_bottom),
        );

        let has_page_texts = preferences.page_number_position != "NONE"
            || (preferences.page_title_position != "NONE" && !preferences.page_title.is_empty());
        if has_page_texts {
            result.insert(
                PAGE_NUMBER_POSITION.to_string(),
                preferences.page_number_position.clone(),
            );
            result.insert(
                PAGE_TITLE_POSITION.to_string(),
                preferences.page_title_position.clone(),
            );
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

/// `putLegacyKeys`: write the old-format properties.
fn put_legacy_keys(p: &DocumentPreferences, result: &mut BTreeMap<String, String>) {
    for def in LAYOUT_SETTINGS {
        // The old format has a single line skip, the line gap's.
        if def.name == "columnquadratgap" {
            continue;
        }
        let Some(legacy_key) = legacy_key(def.name) else {
            continue;
        };
        let value = match p.settings.get(def.name) {
            Some(v) => v,
            None => continue,
        };
        let rendered = match value {
            SettingValue::Length(_) => {
                let points = preference_points(p, def.name);
                java_double_to_string((points * 1e6).round() / 1e6)
            }
            SettingValue::Flag(b) => b.to_string(),
            SettingValue::Orientation(LayoutOrientation::Horizontal) => "HORIZONTAL".to_string(),
            SettingValue::Orientation(LayoutOrientation::Vertical) => "VERTICAL".to_string(),
            SettingValue::Direction(LayoutDirection::LeftToRight) => "LEFT_TO_RIGHT".to_string(),
            SettingValue::Direction(LayoutDirection::RightToLeft) => "RIGHT_TO_LEFT".to_string(),
        };
        result.insert(legacy_key.to_string(), rendered);
    }
    result.insert(
        "JSesh_small_body_scale_limit".to_string(),
        java_double_to_string(p.small_body_scale_limit),
    );
    result.insert(
        "JSesh_use_lines_for_shading".to_string(),
        p.use_lines_for_shading.to_string(),
    );
}
