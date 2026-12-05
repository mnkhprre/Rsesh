//! Rendering style specifications: faithful Rust port of `jsesh.render.style`
//! and `jsesh-js/packages/core/src/render/style.ts`.
//!
//! All lengths are in points; A1 is `standard_sign_height` (18 pt by default).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::mdc::symbols::{CartoucheType, PhilologyKind};
use crate::model::ZoneParameters;
use crate::render::view::{TextDirection, TextOrientation};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageSpecification {
    pub page_width: f64,
    pub page_height: f64,
    pub margin_left: f64,
    pub margin_right: f64,
    pub margin_top: f64,
    pub margin_bottom: f64,
}

impl PageSpecification {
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

    pub fn is_defined(&self) -> bool {
        self.page_width > 0.0 && self.usable_width() > 0.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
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
            page: PageSpecification::default(),
        }
    }
}

impl GeometrySpecification {
    pub fn percent_unit(&self) -> f64 {
        self.unit / 100.0
    }

    pub fn is_wrapping(&self) -> bool {
        self.page.is_defined() || self.wrap_width > 0.0
    }

    pub fn max_line_width(&self) -> f64 {
        if self.page.is_defined() {
            self.page.usable_width()
        } else {
            (self.wrap_width - 2.0 * self.left_margin).max(0.0)
        }
    }

    pub fn start_margin(&self, direction: TextDirection) -> f64 {
        if self.page.is_defined() && direction == TextDirection::RightToLeft {
            self.page.margin_right
        } else {
            self.left_margin
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutOptions {
    pub text_direction: TextDirection,
    pub text_orientation: TextOrientation,
    pub paged: bool,
    pub small_sign_centered: bool,
    pub honour_max_quadrat_width_in_lines: bool,
    pub uniform_quadrat_scaling: bool,
    pub ignore_line_alignment: bool,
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
            fit_lone_signs: true,
            retrograde: false,
        }
    }
}

impl LayoutOptions {
    pub fn quadrat_direction(&self) -> TextDirection {
        if !self.retrograde {
            self.text_direction
        } else {
            match self.text_direction {
                TextDirection::LeftToRight => TextDirection::RightToLeft,
                TextDirection::RightToLeft => TextDirection::LeftToRight,
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ShadingMode {
    GrayShading,
    LineHatching,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaintingSpecifications {
    pub black_color: String,
    pub red_color: String,
    pub cursor_color: String,
    pub gray_color: String,
    pub background_color: String,
    pub shading_style: ShadingMode,
    pub underline_red: bool,
    pub color_map: BTreeMap<String, String>,
}

impl Default for PaintingSpecifications {
    fn default() -> Self {
        Self {
            black_color: "#000000".into(),
            red_color: "#ff0000".into(),
            cursor_color: "#0000ff".into(),
            gray_color: "rgba(153, 153, 153, 0.3)".into(),
            background_color: "#ffffff".into(),
            shading_style: ShadingMode::GrayShading,
            underline_red: false,
            color_map: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontDescription {
    pub family: String,
    pub size: f64,
    pub style: String,
    pub weight: String,
}

impl FontDescription {
    pub fn css_font(&self) -> String {
        format!("{} {} {}px {}", self.style, self.weight, self.size, self.family)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontSpecification {
    pub plain_font: FontDescription,
    pub bold_font: FontDescription,
    pub italic_font: FontDescription,
    pub super_script_font: FontDescription,
    pub transliteration_font: FontDescription,
}

impl Default for FontSpecification {
    fn default() -> Self {
        let serif = "'Times New Roman', Times, serif";
        Self {
            plain_font: FontDescription {
                family: serif.into(),
                size: 12.0,
                style: "normal".into(),
                weight: "normal".into(),
            },
            bold_font: FontDescription {
                family: serif.into(),
                size: 12.0,
                style: "normal".into(),
                weight: "bold".into(),
            },
            italic_font: FontDescription {
                family: serif.into(),
                size: 12.0,
                style: "italic".into(),
                weight: "normal".into(),
            },
            super_script_font: FontDescription {
                family: serif.into(),
                size: 5.0,
                style: "italic".into(),
                weight: "normal".into(),
            },
            transliteration_font: FontDescription {
                family: format!("CharisSIL, {serif}"),
                size: 12.0,
                style: "normal".into(),
                weight: "normal".into(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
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

    pub fn font_for_script(&self, script_code: &str) -> &FontDescription {
        match script_code {
            "b" => &self.fonts.bold_font,
            "i" => &self.fonts.italic_font,
            "t" => &self.fonts.transliteration_font,
            _ => &self.fonts.plain_font,
        }
    }

    /// Applies `.gly` header keys (`JSesh_text_direction`, `JSesh_text_orientation`,
    /// `JSesh_use_lines_for_shading`, `JSesh_max_quadrant_height`, etc.).
    pub fn apply_gly_headers(&mut self, headers: &BTreeMap<String, String>) {
        if let Some(dir) = headers.get("JSesh_text_direction") {
            match dir.trim().to_ascii_uppercase().as_str() {
                "RTL" | "RIGHT_TO_LEFT" => {
                    self.options.text_direction = TextDirection::RightToLeft;
                }
                "LTR" | "LEFT_TO_RIGHT" => {
                    self.options.text_direction = TextDirection::LeftToRight;
                }
                _ => {}
            }
        }
        if let Some(orient) = headers.get("JSesh_text_orientation") {
            match orient.trim().to_ascii_uppercase().as_str() {
                "COLUMNS" | "VERTICAL" => {
                    self.options.text_orientation = TextOrientation::Vertical;
                }
                "LINES" | "HORIZONTAL" => {
                    self.options.text_orientation = TextOrientation::Horizontal;
                }
                _ => {}
            }
        }
        if let Some(shading) = headers.get("JSesh_use_lines_for_shading") {
            if shading.trim().eq_ignore_ascii_case("true") {
                self.painting.shading_style = ShadingMode::LineHatching;
            }
        }
        if let Some(h) = headers
            .get("JSesh_max_quadrant_height")
            .and_then(|v| v.trim().parse::<f64>().ok())
        {
            if h > 0.0 {
                self.geometry.max_cadrat_height = h;
            }
        }
        if let Some(w) = headers
            .get("JSesh_max_quadrant_width")
            .and_then(|v| v.trim().parse::<f64>().ok())
        {
            if w > 0.0 {
                self.geometry.max_cadrat_width = w;
            }
        }
    }

    /// Derives a nested zone's style from its parent style and `%zone[...]` parameters.
    pub fn for_zone(&self, params: &ZoneParameters) -> JSeshStyle {
        let mut s = self.clone();
        s.geometry.left_margin = 0.0;
        s.geometry.top_margin = 0.0;
        s.geometry.page = PageSpecification::default();
        s.geometry.wrap_width = 0.0;
        s.geometry.column_height = 0.0;
        s.options.paged = false;
        s.options.ignore_line_alignment = false;

        let unit = self.geometry.percent_unit();
        if let Some(layout) = params.options.get("layout") {
            match layout.as_str() {
                "columns" | "vertical" => s.options.text_orientation = TextOrientation::Vertical,
                "lines" | "horizontal" => s.options.text_orientation = TextOrientation::Horizontal,
                _ => {}
            }
        }
        if let Some(dir) = params.options.get("dir") {
            match dir.as_str() {
                "rtl" => s.options.text_direction = TextDirection::RightToLeft,
                "ltr" => s.options.text_direction = TextDirection::LeftToRight,
                _ => {}
            }
        }
        if let Some(w) = params
            .options
            .get("width")
            .and_then(|v| v.parse::<f64>().ok())
        {
            if s.options.text_orientation == TextOrientation::Horizontal {
                s.geometry.wrap_width = w * unit;
            }
        }
        if let Some(h) = params
            .options
            .get("height")
            .and_then(|v| v.parse::<f64>().ok())
        {
            if s.options.text_orientation == TextOrientation::Vertical {
                s.geometry.column_height = h * unit;
            }
        }
        s
    }
}

/// Length of a cartouche end along its main axis
/// (`CartoucheSizeHelper.computeCartouchePartLength`).
pub fn compute_cartouche_part_length(style: &JSeshStyle, ctype: CartoucheType, part: u8) -> f64 {
    let g = &style.geometry;
    match ctype {
        CartoucheType::Cartouche => match part {
            0 => 0.0,
            1 => g.cartouche_loop_length,
            _ => g.cartouche_loop_length + g.cartouche_line_width,
        },
        CartoucheType::CircularEnclosure => match part {
            0 => 0.0,
            _ => g.cartouche_loop_length,
        },
        CartoucheType::Serekh => match part {
            1 => g.hwt_small_margin + g.cartouche_line_width,
            2 => g.hwt_small_margin + g.cartouche_line_width + g.serekh_door_size,
            _ => 0.0,
        },
        CartoucheType::Hwt => match part {
            1 => g.hwt_small_margin + g.cartouche_line_width,
            2 | 3 => g.hwt_small_margin + g.cartouche_line_width + g.hwt_square_size,
            _ => 0.0,
        },
        CartoucheType::Castle => {
            if part != 0 {
                g.hwt_small_margin + g.bastion_depth + g.cartouche_line_width
            } else {
                0.0
            }
        }
    }
}

/// Length along the secondary axis of a cartouche, from outer edge to content.
pub fn compute_cartouche_secondary_length(style: &JSeshStyle, ctype: CartoucheType) -> f64 {
    let g = &style.geometry;
    let base = g.cartouche_margin + g.cartouche_line_width;
    if ctype == CartoucheType::Castle {
        base + g.bastion_depth
    } else {
        base
    }
}

/// Width of a philological bracket (`PhilologyHelper.philologyWidth`).
pub fn philology_width(_kind: PhilologyKind) -> f64 {
    4.0
}

pub fn zone_frame_padding(style: &JSeshStyle) -> f64 {
    style.geometry.cartouche_margin + style.geometry.cartouche_line_width
}
