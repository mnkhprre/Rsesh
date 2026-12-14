//! Rendering style, document preferences application, and helper constants.
//! Port of `jsesh-js/packages/core/src/render/style.ts` and `SymbolCodes`.

use std::collections::HashMap;

use crate::document_preferences::DocumentPreferences;
use crate::layout_settings::{LayoutDirection, LayoutOrientation, SettingValue};
use crate::model::{CartouchePart, CartoucheType, TextDirection, TextOrientation};

/// Sign types (`SymbolCodes` in Java / `constants.ts`).
pub mod symbol_codes {
    pub const HALFSPACE: i32 = 1;
    pub const FULLSPACE: i32 = 2;
    pub const REDPOINT: i32 = 3;
    pub const BLACKPOINT: i32 = 4;
    pub const FULLSHADE: i32 = 5;
    pub const VERTICALSHADE: i32 = 6;
    pub const HORIZONTALSHADE: i32 = 7;
    pub const QUATERSHADE: i32 = 8;
    pub const MDCCODE: i32 = 9;
    pub const SMALLTEXT: i32 = 10;

    // Philological marks when read as parentheses (tksesh).
    pub const ERASEDSIGNS: i32 = 50;
    pub const EDITORADDITION: i32 = 51;
    pub const EDITORSUPERFLUOUS: i32 = 52;
    pub const PREVIOUSLYREADABLE: i32 = 53;
    pub const SCRIBEADDITION: i32 = 54;
    pub const MINORADDITION: i32 = 55;
    pub const DUBIOUS: i32 = 56;

    // Philological marks as plain signs: x * 2 for start, x * 2 + 1 for end.
    pub const BEGINERASE: i32 = 100;
    pub const ENDERASE: i32 = 101;
    pub const BEGINEDITORADDITION: i32 = 102;
    pub const ENDEDITORADDITION: i32 = 103;
    pub const BEGINEDITORSUPERFLUOUS: i32 = 104;
    pub const ENDEDITORSUPERFLUOUS: i32 = 105;
    pub const BEGINPREVIOUSLYREADABLE: i32 = 106;
    pub const ENDPREVIOUSLYREADABLE: i32 = 107;
    pub const BEGINSCRIBEADDITION: i32 = 108;
    pub const ENDSCRIBEADDITION: i32 = 109;
    pub const BEGINMINORADDITION: i32 = 110;
    pub const ENDMINORADDITION: i32 = 111;
    pub const BEGINDUBIOUS: i32 = 112;
    pub const ENDDUBIOUS: i32 = 113;
}

/// Shading bits (`ShadingCode` in Java).
pub mod shading_code {
    pub const NONE: u8 = 0;
    pub const TOP_START: u8 = 1;
    pub const TOP_END: u8 = 2;
    pub const BOTTOM_START: u8 = 4;
    pub const BOTTOM_END: u8 = 8;
    pub const FULL: u8 = 15;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScriptCode {
    Latin,
    Bold,
    Italic,
    Transliteration,
    Coptic,
    Greek,
    Hebrew,
    Cyrillic,
    Other,
}

impl ScriptCode {
    /// The name Java uses in the layout fixtures (`ScriptCode.name()`).
    pub fn name(self) -> &'static str {
        match self {
            Self::Latin => "LATIN",
            Self::Bold => "BOLD",
            Self::Italic => "ITALIC",
            Self::Transliteration => "TRANSLITERATION",
            Self::Coptic => "COPTIC",
            Self::Greek => "GREEK",
            Self::Hebrew => "HEBREW",
            Self::Cyrillic => "CYRILLIC",
            Self::Other => "OTHER",
        }
    }

    pub fn from_mdc_code(code: &str) -> Self {
        match code {
            "l" => Self::Latin,
            "b" => Self::Bold,
            "i" => Self::Italic,
            "t" => Self::Transliteration,
            "c" => Self::Coptic,
            "g" => Self::Greek,
            "h" => Self::Hebrew,
            "r" => Self::Cyrillic,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageSpecification {
    pub page_width: f64,
    pub page_height: f64,
    pub margin_left: f64,
    pub margin_right: f64,
    pub margin_top: f64,
    pub margin_bottom: f64,
}

pub const NO_PAGE: PageSpecification = PageSpecification {
    page_width: 0.0,
    page_height: 0.0,
    margin_left: 0.0,
    margin_right: 0.0,
    margin_top: 0.0,
    margin_bottom: 0.0,
};

pub const PAGE_GAP: f64 = 24.0;

impl PageSpecification {
    pub fn is_defined(&self) -> bool {
        self.page_width > 0.0 && self.usable_width() > 0.0
    }

    pub fn is_paginated(&self) -> bool {
        self.is_defined() && self.usable_height() > 0.0 && self.page_height > 0.0
    }

    pub fn page_stride(&self) -> f64 {
        self.page_height + PAGE_GAP
    }

    pub fn page_count(&self, view_height: f64) -> usize {
        if !self.is_paginated() {
            1
        } else {
            ((view_height / self.page_stride()).ceil() as usize).max(1)
        }
    }

    pub fn usable_width(&self) -> f64 {
        self.page_width - self.margin_left - self.margin_right
    }

    pub fn usable_height(&self) -> f64 {
        if self.page_height > 0.0 {
            self.page_height - self.margin_top - self.margin_bottom
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PageTextPosition {
    #[default]
    None,
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl PageTextPosition {
    pub const ALL: [Self; 6] = [
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomCenter,
        Self::BottomRight,
    ];

    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_uppercase().as_str() {
            "TOP_LEFT" => Self::TopLeft,
            "TOP_CENTER" => Self::TopCenter,
            "TOP_RIGHT" => Self::TopRight,
            "BOTTOM_LEFT" => Self::BottomLeft,
            "BOTTOM_CENTER" => Self::BottomCenter,
            "BOTTOM_RIGHT" => Self::BottomRight,
            _ => Self::None,
        }
    }

    pub fn mirrored(self) -> Self {
        match self {
            Self::TopLeft => Self::TopRight,
            Self::TopRight => Self::TopLeft,
            Self::BottomLeft => Self::BottomRight,
            Self::BottomRight => Self::BottomLeft,
            _ => self,
        }
    }

    pub fn is_top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopCenter | Self::TopRight)
    }

    pub fn is_bottom(self) -> bool {
        matches!(self, Self::BottomLeft | Self::BottomCenter | Self::BottomRight)
    }

    pub fn is_left(self) -> bool {
        matches!(self, Self::TopLeft | Self::BottomLeft)
    }

    pub fn is_right(self) -> bool {
        matches!(self, Self::TopRight | Self::BottomRight)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PageDecoration {
    pub number_position: PageTextPosition,
    pub title_position: PageTextPosition,
    pub title: String,
    pub alternate: bool,
}

impl PageDecoration {
    pub const SEPARATOR: &'static str = " \u{2014} ";

    pub fn is_defined(&self) -> bool {
        self.number_position != PageTextPosition::None
            || (self.title_position != PageTextPosition::None && !self.title.is_empty())
    }

    fn position_on(&self, position: PageTextPosition, page_number: usize) -> PageTextPosition {
        if self.alternate && page_number % 2 == 0 {
            position.mirrored()
        } else {
            position
        }
    }

    pub fn text_at(&self, position: PageTextPosition, page_number: usize) -> Option<String> {
        if position == PageTextPosition::None {
            return None;
        }
        let mut result: Option<String> = None;
        if self.position_on(self.title_position, page_number) == position && !self.title.is_empty()
        {
            result = Some(self.title.clone());
        }
        if self.position_on(self.number_position, page_number) == position {
            let number = page_number.to_string();
            result = Some(match result {
                Some(title) => format!("{title}{}{number}", Self::SEPARATOR),
                None => number,
            });
        }
        result
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GeometrySpecification {
    pub fine_line_width: f64,
    pub wide_line_width: f64,
    pub line_skip: f64,
    pub column_skip: f64,
    pub tab_unit_width: f64,
    pub cartouche_line_width: f64,
    pub cartouche_loop_length: f64,
    pub cartouche_margin: f64,
    pub bastion_depth: f64,
    pub bastion_length: f64,
    pub hwt_small_margin: f64,
    pub hwt_square_size: f64,
    pub serekh_door_size: f64,
    pub left_margin: f64,
    pub top_margin: f64,
    pub max_cadrat_height: f64,
    pub max_cadrat_width: f64,
    pub small_skip: f64,
    pub inner_quadrat_skip: f64,
    pub large_sign_size_ratio: f64,
    pub small_sign_size_ratio: f64,
    pub small_body_scale_limit: f64,
    pub standard_sign_height: f64,
    pub alphabetic_text_baseline: f64,
    pub underline_gap: f64,
    pub small_text_size: f64,
    pub wrap_width: f64,
    pub column_height: f64,
    pub column_quadrat_skip: f64,
    pub unit: f64,
    pub page: PageSpecification,
    pub page_decoration: PageDecoration,
}

impl Default for GeometrySpecification {
    fn default() -> Self {
        Self {
            fine_line_width: 0.5,
            wide_line_width: 3.0,
            line_skip: 6.0,
            column_skip: 10.0,
            tab_unit_width: 18.0 / 200.0,
            cartouche_line_width: 1.0,
            cartouche_loop_length: 10.0,
            cartouche_margin: 2.0,
            bastion_depth: 3.0,
            bastion_length: 4.0,
            hwt_small_margin: 3.0,
            hwt_square_size: 10.0,
            serekh_door_size: 20.0,
            left_margin: 6.0,
            top_margin: 5.0,
            max_cadrat_height: 18.0,
            max_cadrat_width: 22.0,
            small_skip: 2.0,
            inner_quadrat_skip: 2.0,
            large_sign_size_ratio: 0.8,
            small_sign_size_ratio: 0.4,
            small_body_scale_limit: 12.0,
            standard_sign_height: 18.0,
            alphabetic_text_baseline: 4.0,
            underline_gap: 2.0,
            small_text_size: 7.2,
            wrap_width: 0.0,
            column_height: 0.0,
            column_quadrat_skip: 2.0,
            unit: 18.0,
            page: NO_PAGE,
            page_decoration: PageDecoration::default(),
        }
    }
}

impl GeometrySpecification {
    pub fn start_margin(&self, direction: TextDirection) -> f64 {
        if self.page.is_defined() && direction == TextDirection::RightToLeft {
            self.page.margin_right
        } else {
            self.left_margin
        }
    }

    pub fn document_right(&self, text_right: f64, direction: TextDirection) -> f64 {
        if self.page.is_defined() && direction == TextDirection::RightToLeft {
            text_right.max(self.page.page_width)
        } else {
            text_right + self.left_margin
        }
    }

    pub fn is_wrapping(&self) -> bool {
        self.page.is_defined() || self.wrap_width > 0.0
    }

    pub fn max_line_width(&self) -> f64 {
        if self.page.is_defined() {
            self.page.usable_width()
        } else {
            self.wrap_width - 2.0 * self.left_margin
        }
    }

    pub fn max_column_height(&self) -> f64 {
        if self.page.is_defined() && self.page.usable_height() > 0.0 {
            self.page.usable_height()
        } else if self.column_height > 0.0 {
            (self.column_height - 2.0 * self.top_margin).max(0.0)
        } else {
            0.0
        }
    }

    pub fn percent_unit(&self) -> f64 {
        self.unit / 100.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutOptions {
    pub text_direction: TextDirection,
    pub text_orientation: TextOrientation,
    pub paged: bool,
    pub small_sign_centered: bool,
    pub honour_max_quadrat_width_in_lines: bool,
    pub uniform_quadrat_scaling: bool,
    pub ignore_line_alignment: bool,
    pub justified: bool,
    pub fit_lone_signs: bool,
    pub retrograde: bool,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        Self {
            text_direction: TextDirection::LeftToRight,
            text_orientation: TextOrientation::Horizontal,
            paged: false,
            small_sign_centered: false,
            honour_max_quadrat_width_in_lines: true,
            uniform_quadrat_scaling: false,
            ignore_line_alignment: false,
            justified: false,
            fit_lone_signs: true,
            retrograde: false,
        }
    }
}

impl LayoutOptions {
    pub fn quadrat_direction(&self) -> TextDirection {
        if !self.retrograde {
            self.text_direction
        } else if self.text_direction == TextDirection::LeftToRight {
            TextDirection::RightToLeft
        } else {
            TextDirection::LeftToRight
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadingMode {
    GrayShading,
    LineHatching,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PaintingSpecifications {
    pub black_color: String,
    pub red_color: String,
    pub cursor_color: String,
    pub gray_color: String,
    pub background_color: String,
    pub shading_style: ShadingMode,
    pub underline_red: bool,
    pub color_map: HashMap<String, String>,
}

impl Default for PaintingSpecifications {
    fn default() -> Self {
        Self {
            black_color: "#000000".to_string(),
            red_color: "#ff0000".to_string(),
            cursor_color: "#0000ff".to_string(),
            gray_color: "rgba(153, 153, 153, 0.3)".to_string(),
            background_color: "#ffffff".to_string(),
            shading_style: ShadingMode::GrayShading,
            underline_red: false,
            color_map: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FontDescription {
    pub family: String,
    pub size: f64,
    pub style: &'static str,
    pub weight: &'static str,
}

impl FontDescription {
    pub fn css(&self) -> String {
        format!("{} {} {}px {}", self.style, self.weight, self.size, self.family)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YodChoice {
    U0313,
    U0486,
    Ua7bd,
    PlainJ,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FontSpecification {
    pub translit_unicode: bool,
    pub yod_choice: YodChoice,
    pub gardiner_qof_used: bool,
    pub plain_font: FontDescription,
    pub bold_font: FontDescription,
    pub italic_font: FontDescription,
    pub super_script_font: FontDescription,
    pub transliteration_font: FontDescription,
}

const SERIF: &str = "'Times New Roman', Times, serif";

impl Default for FontSpecification {
    fn default() -> Self {
        Self {
            translit_unicode: true,
            yod_choice: YodChoice::Ua7bd,
            gardiner_qof_used: true,
            plain_font: FontDescription {
                family: SERIF.to_string(),
                size: 12.0,
                style: "normal",
                weight: "normal",
            },
            bold_font: FontDescription {
                family: SERIF.to_string(),
                size: 12.0,
                style: "normal",
                weight: "bold",
            },
            italic_font: FontDescription {
                family: SERIF.to_string(),
                size: 12.0,
                style: "italic",
                weight: "normal",
            },
            super_script_font: FontDescription {
                family: SERIF.to_string(),
                size: 5.0,
                style: "italic",
                weight: "normal",
            },
            transliteration_font: FontDescription {
                family: format!("CharisSIL, {SERIF}"),
                size: 12.0,
                style: "normal",
                weight: "normal",
            },
        }
    }
}

impl FontSpecification {
    pub fn for_script(&self, script: ScriptCode) -> &FontDescription {
        match script {
            ScriptCode::Bold => &self.bold_font,
            ScriptCode::Italic => &self.italic_font,
            ScriptCode::Transliteration => &self.transliteration_font,
            _ => &self.plain_font,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct JSeshStyle {
    pub geometry: GeometrySpecification,
    pub painting: PaintingSpecifications,
    pub fonts: FontSpecification,
    pub options: LayoutOptions,
}

impl JSeshStyle {
    pub fn small_text_font(&self) -> FontDescription {
        let mut f = self.fonts.super_script_font.clone();
        f.size = self.geometry.small_text_size;
        f
    }

    pub fn superscript_font(&self, text: &str) -> FontDescription {
        let mut font = self.small_text_font();
        if !text.is_empty() && text.chars().all(|ch| ch.is_ascii_digit()) {
            font.style = "normal";
        }
        font
    }
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FontPreferences {
    pub base_font: Option<String>,
    pub base_font_size: Option<f64>,
    pub transliteration_font: Option<String>,
    pub transliteration_font_size: Option<f64>,
    pub use_unicode: Option<bool>,
    pub use_embedded_font: Option<bool>,
    pub yod_choice: Option<String>,
}

fn resolve_font_family(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("serif") {
        return SERIF.to_string();
    }
    if trimmed.contains(',')
        || matches!(
            trimmed.to_ascii_lowercase().as_str(),
            "sans-serif" | "monospace" | "cursive" | "fantasy" | "system-ui"
        )
    {
        return trimmed.to_string();
    }
    if trimmed.contains(char::is_whitespace)
        && !trimmed.starts_with('\'')
        && !trimmed.starts_with('"')
    {
        format!("'{trimmed}', {SERIF}")
    } else {
        format!("{trimmed}, {SERIF}")
    }
}

pub fn apply_font_preferences(prefs: &FontPreferences, style: &mut JSeshStyle) {
    if let Some(base_font) = prefs.base_font.as_deref() {
        let family = resolve_font_family(base_font);
        style.fonts.plain_font.family = family.clone();
        style.fonts.bold_font.family = family.clone();
        style.fonts.italic_font.family = family.clone();
        style.fonts.super_script_font.family = family;
    }
    if let Some(size) = prefs.base_font_size.filter(|s| s.is_finite() && *s > 0.0) {
        style.fonts.plain_font.size = size;
        style.fonts.bold_font.size = size;
        style.fonts.italic_font.size = size;
        style.fonts.super_script_font.size = (size * 5.0 / 12.0).max(1.0);
    }

    let current_has_embedded = style
        .fonts
        .transliteration_font
        .family
        .split(',')
        .next()
        .is_some_and(|first| first.trim().eq_ignore_ascii_case("CharisSIL"));
    let use_embedded = prefs.use_embedded_font.unwrap_or(current_has_embedded);

    if prefs.transliteration_font.is_some() || prefs.use_embedded_font.is_some() {
        let base_family = match prefs.transliteration_font.as_deref() {
            Some(raw) => resolve_font_family(raw),
            None => {
                let existing = style.fonts.transliteration_font.family.trim();
                if let Some(rest) = existing.strip_prefix("CharisSIL,") {
                    rest.trim().to_string()
                } else if existing.eq_ignore_ascii_case("CharisSIL") {
                    SERIF.to_string()
                } else {
                    existing.to_string()
                }
            }
        };
        let starts_with_charis = base_family
            .split(',')
            .next()
            .is_some_and(|first| first.trim().eq_ignore_ascii_case("CharisSIL"));
        style.fonts.transliteration_font.family = if use_embedded && !starts_with_charis {
            format!("CharisSIL, {base_family}")
        } else {
            base_family
        };
    }

    if let Some(size) = prefs
        .transliteration_font_size
        .filter(|s| s.is_finite() && *s > 0.0)
    {
        style.fonts.transliteration_font.size = size;
    }
    if let Some(use_unicode) = prefs.use_unicode {
        style.fonts.translit_unicode = use_unicode;
    }
    if let Some(yod) = prefs.yod_choice.as_deref() {
        match yod.trim().to_ascii_uppercase().as_str() {
            "U0313" | "U+0313" => style.fonts.yod_choice = YodChoice::U0313,
            "U0486" | "U+0486" => style.fonts.yod_choice = YodChoice::U0486,
            "UA7BD" | "U+A7BD" => style.fonts.yod_choice = YodChoice::Ua7bd,
            "PLAIN_J" | "PLAINJ" | "J" => style.fonts.yod_choice = YodChoice::PlainJ,
            _ => {}
        }
    }
}

pub fn setting_points(unit: f64, percent: f64) -> f64 {
    (unit * percent * 100.0).round() / 1e4
}

pub fn apply_layout_settings(
    style: &mut JSeshStyle,
    settings: &[(String, SettingValue)],
    unit: f64,
) {
    for (name, val) in settings {
        match (name.as_str(), *val) {
            ("layout", SettingValue::Orientation(o)) => {
                style.options.text_orientation = match o {
                    LayoutOrientation::Horizontal => TextOrientation::Horizontal,
                    LayoutOrientation::Vertical => TextOrientation::Vertical,
                };
            }
            ("dir", SettingValue::Direction(d)) => {
                style.options.text_direction = match d {
                    LayoutDirection::LeftToRight => TextDirection::LeftToRight,
                    LayoutDirection::RightToLeft => TextDirection::RightToLeft,
                };
            }
            ("fitsigns", SettingValue::Flag(b)) => style.options.fit_lone_signs = b,
            ("honourmaxquadratwidth", SettingValue::Flag(b)) => {
                style.options.honour_max_quadrat_width_in_lines = b
            }
            ("uniformquadratscaling", SettingValue::Flag(b)) => {
                style.options.uniform_quadrat_scaling = b
            }
            ("centresmallsigns", SettingValue::Flag(b)) => style.options.small_sign_centered = b,
            ("retrograde", SettingValue::Flag(b)) => style.options.retrograde = b,
            ("quadratheight", SettingValue::Length(v)) => {
                style.geometry.max_cadrat_height = setting_points(unit, v)
            }
            ("quadratwidth", SettingValue::Length(v)) => {
                style.geometry.max_cadrat_width = setting_points(unit, v)
            }
            ("signheight", SettingValue::Length(v)) => {
                style.geometry.standard_sign_height = setting_points(unit, v)
            }
            ("linegap", SettingValue::Length(v)) => {
                style.geometry.line_skip = setting_points(unit, v)
            }
            ("columngap", SettingValue::Length(v)) => {
                style.geometry.column_skip = setting_points(unit, v)
            }
            ("quadratgap", SettingValue::Length(v)) => {
                style.geometry.small_skip = setting_points(unit, v)
            }
            ("innerquadratgap", SettingValue::Length(v)) => {
                style.geometry.inner_quadrat_skip = setting_points(unit, v)
            }
            ("columnquadratgap", SettingValue::Length(v)) => {
                style.geometry.column_quadrat_skip = setting_points(unit, v)
            }
            ("cartouchelinewidth", SettingValue::Length(v)) => {
                style.geometry.cartouche_line_width = setting_points(unit, v)
            }
            ("textbaseline", SettingValue::Length(v)) => {
                style.geometry.alphabetic_text_baseline = setting_points(unit, v)
            }
            ("underlinegap", SettingValue::Length(v)) => {
                style.geometry.underline_gap = setting_points(unit, v)
            }
            ("smalltextsize", SettingValue::Length(v)) => {
                style.geometry.small_text_size = setting_points(unit, v)
            }
            _ => {}
        }
    }
}

pub fn apply_document_preferences(prefs: &DocumentPreferences, original: &JSeshStyle) -> JSeshStyle {
    let mut s = original.clone();
    s.geometry.unit = prefs.unit;
    s.geometry.small_body_scale_limit = prefs.small_body_scale_limit;
    s.geometry.page = if prefs.page_width > 0.0 {
        PageSpecification {
            page_width: prefs.page_width,
            page_height: prefs.page_height,
            margin_left: prefs.margin_left,
            margin_right: prefs.margin_right,
            margin_top: prefs.margin_top,
            margin_bottom: prefs.margin_bottom,
        }
    } else {
        NO_PAGE
    };
    s.geometry.page_decoration = PageDecoration {
        number_position: PageTextPosition::parse(&prefs.page_number_position),
        title_position: PageTextPosition::parse(&prefs.page_title_position),
        title: prefs.page_title.clone(),
        alternate: prefs.page_texts_alternate,
    };
    if prefs.page_width > 0.0 {
        s.geometry.left_margin = prefs.margin_left;
        s.geometry.top_margin = prefs.margin_top;
    }
    s.painting.shading_style = if prefs.use_lines_for_shading {
        ShadingMode::LineHatching
    } else {
        ShadingMode::GrayShading
    };
    s.painting.underline_red = prefs.use_underline_for_red;

    let settings: Vec<(String, SettingValue)> = crate::layout_settings::LAYOUT_SETTINGS
        .iter()
        .filter_map(|def| prefs.settings.get(def.name).map(|v| (def.name.to_string(), v)))
        .collect();
    apply_layout_settings(&mut s, &settings, prefs.unit);
    s
}

pub fn compute_cartouche_part_length(
    style: &JSeshStyle,
    kind: CartoucheType,
    part: CartouchePart,
) -> f64 {
    let g = &style.geometry;
    let p = part.digit();
    match kind {
        CartoucheType::Cartouche => match p {
            0 => 0.0,
            1 => g.cartouche_loop_length,
            2 => g.cartouche_loop_length + g.cartouche_line_width,
            _ => 0.0,
        },
        CartoucheType::CircularEnclosure => match p {
            0 => 0.0,
            1 | 2 => g.cartouche_loop_length,
            _ => 0.0,
        },
        CartoucheType::Serekh => match p {
            1 => g.hwt_small_margin + g.cartouche_line_width,
            2 => g.hwt_small_margin + g.cartouche_line_width + g.serekh_door_size,
            _ => 0.0,
        },
        CartoucheType::Hwt => match p {
            1 => g.hwt_small_margin + g.cartouche_line_width,
            2 | 3 => g.hwt_small_margin + g.cartouche_line_width + g.hwt_square_size,
            _ => 0.0,
        },
        CartoucheType::Castle => {
            if p != 0 {
                g.hwt_small_margin + g.bastion_depth + g.cartouche_line_width
            } else {
                0.0
            }
        }
    }
}

pub fn compute_cartouche_secondary_length(style: &JSeshStyle, kind: CartoucheType) -> f64 {
    let g = &style.geometry;
    let result = g.cartouche_margin + g.cartouche_line_width;
    if kind == CartoucheType::Castle {
        result + g.bastion_depth
    } else {
        result
    }
}

pub fn philology_width(mut philology_type: i32) -> f64 {
    if philology_type >= 100 {
        philology_type /= 2;
    }
    match philology_type {
        symbol_codes::EDITORADDITION
        | symbol_codes::EDITORSUPERFLUOUS
        | symbol_codes::ERASEDSIGNS
        | symbol_codes::SCRIBEADDITION
        | symbol_codes::PREVIOUSLYREADABLE
        | symbol_codes::MINORADDITION
        | symbol_codes::DUBIOUS => 4.0,
        _ => 0.0,
    }
}
