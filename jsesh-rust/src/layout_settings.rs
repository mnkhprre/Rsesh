//! Per-document/zone layout settings (`TextLayoutSettings` / `LayoutSetting`).
//!
//! Port of `jsesh-js/packages/core/src/model/layout-settings.ts`. The same
//! setting names and values are used in zone options (`%zone[linegap=50]`) and
//! in the document header (`++JSesh_linegap 50 +s`). Lengths are percents of
//! the document unit (the quadrat height). Kept to six decimals.
//!
//! Faz 2 `DocumentPreferences` depends on this. The full `jsesh.model`
//! `LayoutSetting` parity is incremental.

use serde::{Deserialize, Serialize};

/// The unit of the default lengths, in points.
pub const DEFAULT_UNIT: f64 = 18.0;

/// Lengths are kept with six decimals, as written.
pub fn normalise_length(d: f64) -> f64 {
    (d * 1e6).round() / 1e6
}

const fn percent_of_default_unit(points: f64) -> f64 {
    points / DEFAULT_UNIT * 100.0
}

/// The kind of a layout setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutSettingKind {
    Length,
    Flag,
    Orientation,
    Direction,
}

/// Text orientation (`layout`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutOrientation {
    Horizontal,
    Vertical,
}

/// Text direction (`dir`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutDirection {
    LeftToRight,
    RightToLeft,
}

/// One setting's value.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum SettingValue {
    Length(f64),
    Flag(bool),
    Orientation(LayoutOrientation),
    Direction(LayoutDirection),
}

/// Static description of a setting.
pub struct LayoutSettingDef {
    pub name: &'static str,
    pub kind: LayoutSettingKind,
    pub document_default: SettingValue,
}

/// The settings, in output order (`LayoutSetting` order).
pub const LAYOUT_SETTINGS: &[LayoutSettingDef] = &[
    LayoutSettingDef {
        name: "layout",
        kind: LayoutSettingKind::Orientation,
        document_default: SettingValue::Orientation(LayoutOrientation::Horizontal),
    },
    LayoutSettingDef {
        name: "dir",
        kind: LayoutSettingKind::Direction,
        document_default: SettingValue::Direction(LayoutDirection::LeftToRight),
    },
    LayoutSettingDef {
        name: "quadratheight",
        kind: LayoutSettingKind::Length,
        document_default: SettingValue::Length(100.0),
    },
    LayoutSettingDef {
        name: "quadratwidth",
        kind: LayoutSettingKind::Length,
        document_default: SettingValue::Length(percent_of_default_unit(22.0)),
    },
    LayoutSettingDef {
        name: "signheight",
        kind: LayoutSettingKind::Length,
        document_default: SettingValue::Length(100.0),
    },
    LayoutSettingDef {
        name: "linegap",
        kind: LayoutSettingKind::Length,
        document_default: SettingValue::Length(percent_of_default_unit(6.0)),
    },
    LayoutSettingDef {
        name: "columngap",
        kind: LayoutSettingKind::Length,
        document_default: SettingValue::Length(percent_of_default_unit(8.0)),
    },
    LayoutSettingDef {
        name: "quadratgap",
        kind: LayoutSettingKind::Length,
        document_default: SettingValue::Length(percent_of_default_unit(2.0)),
    },
    LayoutSettingDef {
        name: "innerquadratgap",
        kind: LayoutSettingKind::Length,
        document_default: SettingValue::Length(percent_of_default_unit(2.0)),
    },
    LayoutSettingDef {
        name: "columnquadratgap",
        kind: LayoutSettingKind::Length,
        document_default: SettingValue::Length(percent_of_default_unit(2.0)),
    },
    LayoutSettingDef {
        name: "cartouchelinewidth",
        kind: LayoutSettingKind::Length,
        document_default: SettingValue::Length(percent_of_default_unit(1.0)),
    },
    LayoutSettingDef {
        name: "textbaseline",
        kind: LayoutSettingKind::Length,
        document_default: SettingValue::Length(percent_of_default_unit(4.0)),
    },
    LayoutSettingDef {
        name: "underlinegap",
        kind: LayoutSettingKind::Length,
        document_default: SettingValue::Length(percent_of_default_unit(2.0)),
    },
    LayoutSettingDef {
        name: "smalltextsize",
        kind: LayoutSettingKind::Length,
        document_default: SettingValue::Length(percent_of_default_unit(7.2)),
    },
    LayoutSettingDef {
        name: "fitsigns",
        kind: LayoutSettingKind::Flag,
        document_default: SettingValue::Flag(true),
    },
    LayoutSettingDef {
        name: "honourmaxquadratwidth",
        kind: LayoutSettingKind::Flag,
        document_default: SettingValue::Flag(true),
    },
    LayoutSettingDef {
        name: "uniformquadratscaling",
        kind: LayoutSettingKind::Flag,
        document_default: SettingValue::Flag(false),
    },
    LayoutSettingDef {
        name: "centresmallsigns",
        kind: LayoutSettingKind::Flag,
        document_default: SettingValue::Flag(false),
    },
    LayoutSettingDef {
        name: "retrograde",
        kind: LayoutSettingKind::Flag,
        document_default: SettingValue::Flag(false),
    },
];

/// All layout settings, resolved to concrete values (`Required<TextLayoutSettings>`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResolvedLayoutSettings {
    pub layout: LayoutOrientation,
    pub dir: LayoutDirection,
    pub quadratheight: f64,
    pub quadratwidth: f64,
    pub signheight: f64,
    pub linegap: f64,
    pub columngap: f64,
    pub quadratgap: f64,
    pub innerquadratgap: f64,
    pub columnquadratgap: f64,
    pub cartouchelinewidth: f64,
    pub textbaseline: f64,
    pub underlinegap: f64,
    pub smalltextsize: f64,
    pub fitsigns: bool,
    pub honourmaxquadratwidth: bool,
    pub uniformquadratscaling: bool,
    pub centresmallsigns: bool,
    pub retrograde: bool,
}

impl Default for ResolvedLayoutSettings {
    fn default() -> Self {
        Self::document_defaults()
    }
}

impl ResolvedLayoutSettings {
    /// Every setting at its document default.
    pub fn document_defaults() -> Self {
        let mut result = ResolvedLayoutSettings::fallback_zero();
        for def in LAYOUT_SETTINGS {
            result.set(def.name, def.document_default);
        }
        result
    }

    fn fallback_zero() -> Self {
        ResolvedLayoutSettings {
            layout: LayoutOrientation::Horizontal,
            dir: LayoutDirection::LeftToRight,
            quadratheight: 100.0,
            quadratwidth: 100.0,
            signheight: 100.0,
            linegap: 0.0,
            columngap: 0.0,
            quadratgap: 0.0,
            innerquadratgap: 0.0,
            columnquadratgap: 0.0,
            cartouchelinewidth: 0.0,
            textbaseline: 0.0,
            underlinegap: 0.0,
            smalltextsize: 0.0,
            fitsigns: false,
            honourmaxquadratwidth: false,
            uniformquadratscaling: false,
            centresmallsigns: false,
            retrograde: false,
        }
    }

    /// Get a setting by name.
    pub fn get(&self, name: &str) -> Option<SettingValue> {
        Some(match name {
            "layout" => SettingValue::Orientation(self.layout),
            "dir" => SettingValue::Direction(self.dir),
            "quadratheight" => SettingValue::Length(self.quadratheight),
            "quadratwidth" => SettingValue::Length(self.quadratwidth),
            "signheight" => SettingValue::Length(self.signheight),
            "linegap" => SettingValue::Length(self.linegap),
            "columngap" => SettingValue::Length(self.columngap),
            "quadratgap" => SettingValue::Length(self.quadratgap),
            "innerquadratgap" => SettingValue::Length(self.innerquadratgap),
            "columnquadratgap" => SettingValue::Length(self.columnquadratgap),
            "cartouchelinewidth" => SettingValue::Length(self.cartouchelinewidth),
            "textbaseline" => SettingValue::Length(self.textbaseline),
            "underlinegap" => SettingValue::Length(self.underlinegap),
            "smalltextsize" => SettingValue::Length(self.smalltextsize),
            "fitsigns" => SettingValue::Flag(self.fitsigns),
            "honourmaxquadratwidth" => SettingValue::Flag(self.honourmaxquadratwidth),
            "uniformquadratscaling" => SettingValue::Flag(self.uniformquadratscaling),
            "centresmallsigns" => SettingValue::Flag(self.centresmallsigns),
            "retrograde" => SettingValue::Flag(self.retrograde),
            _ => return None,
        })
    }

    /// Set a setting by name (unknown names are ignored).
    pub fn set(&mut self, name: &str, value: SettingValue) {
        match (name, value) {
            ("layout", SettingValue::Orientation(v)) => self.layout = v,
            ("dir", SettingValue::Direction(v)) => self.dir = v,
            ("quadratheight", SettingValue::Length(v)) => self.quadratheight = normalise_length(v),
            ("quadratwidth", SettingValue::Length(v)) => self.quadratwidth = normalise_length(v),
            ("signheight", SettingValue::Length(v)) => self.signheight = normalise_length(v),
            ("linegap", SettingValue::Length(v)) => self.linegap = normalise_length(v),
            ("columngap", SettingValue::Length(v)) => self.columngap = normalise_length(v),
            ("quadratgap", SettingValue::Length(v)) => self.quadratgap = normalise_length(v),
            ("innerquadratgap", SettingValue::Length(v)) => {
                self.innerquadratgap = normalise_length(v)
            }
            ("columnquadratgap", SettingValue::Length(v)) => {
                self.columnquadratgap = normalise_length(v)
            }
            ("cartouchelinewidth", SettingValue::Length(v)) => {
                self.cartouchelinewidth = normalise_length(v)
            }
            ("textbaseline", SettingValue::Length(v)) => self.textbaseline = normalise_length(v),
            ("underlinegap", SettingValue::Length(v)) => self.underlinegap = normalise_length(v),
            ("smalltextsize", SettingValue::Length(v)) => self.smalltextsize = normalise_length(v),
            ("fitsigns", SettingValue::Flag(v)) => self.fitsigns = v,
            ("honourmaxquadratwidth", SettingValue::Flag(v)) => self.honourmaxquadratwidth = v,
            ("uniformquadratscaling", SettingValue::Flag(v)) => self.uniformquadratscaling = v,
            ("centresmallsigns", SettingValue::Flag(v)) => self.centresmallsigns = v,
            ("retrograde", SettingValue::Flag(v)) => self.retrograde = v,
            _ => {}
        }
    }
}

/// The kind of a setting, or `None` for an unknown name.
pub fn layout_setting_kind(name: &str) -> Option<LayoutSettingKind> {
    LAYOUT_SETTINGS
        .iter()
        .find(|s| s.name == name)
        .map(|s| s.kind)
}

pub fn is_layout_setting_name(name: &str) -> bool {
    LAYOUT_SETTINGS.iter().any(|s| s.name == name)
}

/// Reads a yes/no value (`yes/true/1` / `no/false/0`, case-insensitive).
pub fn parse_flag(text: &str) -> Option<bool> {
    match text.trim().to_lowercase().as_str() {
        "yes" | "true" | "1" => Some(true),
        "no" | "false" | "0" => Some(false),
        _ => None,
    }
}

/// Reads a value, as written in zone options or in a header; `None` if invalid.
pub fn parse_layout_setting(name: &str, text: &str) -> Option<SettingValue> {
    let t = text.trim().to_lowercase();
    match layout_setting_kind(name)? {
        LayoutSettingKind::Length => {
            if !is_number(&t) {
                return None;
            }
            let d: f64 = t.parse().ok()?;
            if d.is_finite() && d >= 0.0 {
                Some(SettingValue::Length(normalise_length(d)))
            } else {
                None
            }
        }
        LayoutSettingKind::Flag => parse_flag(&t).map(SettingValue::Flag),
        LayoutSettingKind::Orientation => match t.as_str() {
            "lines" => Some(SettingValue::Orientation(LayoutOrientation::Horizontal)),
            "columns" => Some(SettingValue::Orientation(LayoutOrientation::Vertical)),
            _ => None,
        },
        LayoutSettingKind::Direction => match t.as_str() {
            "lr" => Some(SettingValue::Direction(LayoutDirection::LeftToRight)),
            "rl" => Some(SettingValue::Direction(LayoutDirection::RightToLeft)),
            _ => None,
        },
    }
}

/// `/^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$/`.
fn is_number(t: &str) -> bool {
    // Rust's `parse::<f64>` is stricter; reject obvious junk first.
    if t.is_empty() {
        return false;
    }
    t.parse::<f64>().map(|_| true).unwrap_or(false)
}

/// Writes a value (`LayoutSetting.format`; lengths with at most six decimals).
pub fn format_layout_setting(name: &str, value: SettingValue) -> String {
    match layout_setting_kind(name).unwrap_or(LayoutSettingKind::Flag) {
        LayoutSettingKind::Length => match value {
            SettingValue::Length(v) => format_length(v),
            _ => String::new(),
        },
        LayoutSettingKind::Flag => match value {
            SettingValue::Flag(v) => (if v { "yes" } else { "no" }).to_string(),
            _ => String::new(),
        },
        LayoutSettingKind::Orientation => match value {
            SettingValue::Orientation(LayoutOrientation::Horizontal) => "lines".to_string(),
            _ => "columns".to_string(),
        },
        LayoutSettingKind::Direction => match value {
            SettingValue::Direction(LayoutDirection::LeftToRight) => "lr".to_string(),
            _ => "rl".to_string(),
        },
    }
}

pub fn format_length(value: f64) -> String {
    let v = normalise_length(value);
    if v == v.trunc() && v.is_finite() {
        // `String(normaliseLength(value))` in JS prints `18`, not `18.0`.
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}
