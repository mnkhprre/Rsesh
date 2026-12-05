//! Native Rust SVG renderer: faithful port of `jsesh.render.draw.ViewDrawer`,
//! `DefaultElementDrawer`, and `jsesh-js/packages/core/src/render/svg.ts`.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::glyphs::SignShape;
use crate::mdc::symbols::{PhilologyKind, RunningAnnotationKind};
use crate::model::{Hieroglyph, TopItemState};
use crate::render::cartouches::draw_cartouche;
use crate::render::glyphs::{is_special_symbol, HieroglyphDrawer};
use crate::render::layout::measure_small_text;
use crate::render::path::{parse_path, path_bounds, rotation, transform_path};
use crate::render::style::{philology_width, FontDescription, JSeshStyle, ShadingMode};
use crate::render::svg_writer::{escape_xml, filled_path, num, stroked_path, PathBuilder};
use crate::render::symbols::draw_special_symbol;
use crate::render::view::{MDCView, Rect, TextDirection, TextOrientation, ViewElement};

pub const JSESH_SVG_NAMESPACE: &str = "https://jsesh.qenherkhopeshef.org/ns/svg";

const SHADE_TOP_START: u8 = 1;
const SHADE_TOP_END: u8 = 2;
const SHADE_BOTTOM_START: u8 = 4;
const SHADE_BOTTOM_END: u8 = 8;
const SHADE_FULL: u8 = 15;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SvgOptions {
    #[serde(default = "default_scale")]
    pub scale: f64,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default = "default_prefix")]
    pub id_prefix: String,
    #[serde(default)]
    pub background: bool,
    #[serde(default)]
    pub mdc_metadata: Option<String>,
}

fn default_scale() -> f64 {
    1.0
}

fn default_prefix() -> String {
    "jsesh".to_string()
}

impl Default for SvgOptions {
    fn default() -> Self {
        Self {
            scale: 1.0,
            title: None,
            id_prefix: "jsesh".to_string(),
            background: false,
            mdc_metadata: None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct PageTransform {
    sx: f64,
    sy: f64,
    tx: f64,
    ty: f64,
}

/// Draws a laid-out `MDCView` tree into a standalone SVG string.
pub fn draw_svg(
    view: &MDCView,
    style: &JSeshStyle,
    drawer: &HieroglyphDrawer<'_>,
    options: &SvgOptions,
) -> String {
    let width = view.width.ceil() + 2.0;
    let height = view.height.ceil() + 2.0;
    let mut svg_drawer = SvgViewDrawer {
        style: style.clone(),
        drawer,
        prefix: options.id_prefix.clone(),
        drawing_state: TopItemState::default(),
        hatched: Vec::new(),
        shape_ids: HashMap::new(),
        shape_defs: String::new(),
    };

    let content = svg_drawer.draw_view(
        view,
        0,
        PageTransform {
            sx: 1.0,
            sy: 1.0,
            tx: 0.0,
            ty: 0.0,
        },
        None,
    );

    let title = options
        .title
        .as_deref()
        .map(|t| format!("<title>{}</title>", escape_xml(t)))
        .unwrap_or_default();
    let role = if options.title.is_some() {
        r#" role="img""#
    } else {
        r#" aria-hidden="true""#
    };
    let (ns, metadata) = match options.mdc_metadata.as_deref() {
        Some(mdc) => (
            format!(r#" xmlns:jsesh="{JSESH_SVG_NAMESPACE}""#),
            format!("<metadata><jsesh:mdc>{}</jsesh:mdc></metadata>", escape_xml(mdc)),
        ),
        None => (String::new(), String::new()),
    };
    let background = if options.background {
        format!(
            r#"<rect width="100%" height="100%" fill="{}"/>"#,
            style.painting.background_color
        )
    } else {
        String::new()
    };

    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg"{ns} viewBox="0 0 {} {}" width="{}" height="{}"{role}>{title}{metadata}{}{background}{content}{}</svg>"#,
        num(width),
        num(height),
        num(width * options.scale),
        num(height * options.scale),
        svg_drawer.defs(),
        svg_drawer.hatching()
    )
}

struct SvgViewDrawer<'a> {
    style: JSeshStyle,
    drawer: &'a HieroglyphDrawer<'a>,
    prefix: String,
    drawing_state: TopItemState,
    hatched: Vec<Rect>,
    shape_ids: HashMap<String, String>,
    shape_defs: String,
}

impl<'a> SvgViewDrawer<'a> {
    fn use_shape(&mut self, canonical_code: &str, shape: &SignShape, color: &str) -> String {
        let id = if let Some(existing) = self.shape_ids.get(canonical_code) {
            existing.clone()
        } else {
            let new_id = format!("{}-s{}", self.prefix, self.shape_ids.len());
            let fill_rule = if shape.even_odd == Some(true) {
                r#" fill-rule="evenodd""#
            } else {
                ""
            };
            self.shape_defs
                .push_str(&format!(r#"<path id="{new_id}" d="{}"{fill_rule}/>"#, shape.d));
            self.shape_ids
                .insert(canonical_code.to_string(), new_id.clone());
            new_id
        };
        format!(r##"<use href="#{id}" fill="{color}"/>"##)
    }

    fn defs(&self) -> String {
        let mut d = self.shape_defs.clone();
        if !self.hatched.is_empty() {
            let period = num(3.0 / std::f64::consts::SQRT_2);
            d.push_str(&format!(
                r#"<pattern id="{}-hatching" patternUnits="userSpaceOnUse" width="{period}" height="{period}" patternTransform="rotate(45) translate(-0.25 0)"><rect width="0.5" height="{period}" fill="{}"/></pattern>"#,
                self.prefix, self.style.painting.black_color
            ));
        }
        if d.is_empty() {
            String::new()
        } else {
            format!("<defs>{d}</defs>")
        }
    }

    fn hatching(&self) -> String {
        if self.hatched.is_empty() {
            return String::new();
        }
        let mut pb = PathBuilder::new();
        for r in &self.hatched {
            pb.rect(r.x, r.y, r.width, r.height);
        }
        format!(
            r##"<path d="{}" fill="url(#{}-hatching)"/>"##,
            pb.as_str(),
            self.prefix
        )
    }

    fn draw_view(
        &mut self,
        v: &MDCView,
        depth: usize,
        page: PageTransform,
        parent_dir: Option<TextDirection>,
    ) -> String {
        if let Some(st) = v.state {
            if depth == 1 {
                self.drawing_state = st;
            }
        }

        let saved_style = if let ViewElement::Zone { parameters } = &v.element {
            let old = self.style.clone();
            self.style = old.for_zone(parameters);
            Some(old)
        } else {
            None
        };

        let color = if self.drawing_state.is_red && !self.style.painting.underline_red {
            self.style.painting.red_color.clone()
        } else {
            self.style.painting.black_color.clone()
        };

        let mut result = self.draw_element_prefix(v, &color, page, parent_dir);

        let mut inner = String::new();
        let inner_page = PageTransform {
            sx: page.sx * v.x_scale,
            sy: page.sy * v.y_scale,
            tx: page.tx,
            ty: page.ty,
        };
        for i in 0..v.sub_views.len() {
            let b = v.get_sub_view_bounds(i);
            let sub_page = PageTransform {
                sx: inner_page.sx,
                sy: inner_page.sy,
                tx: inner_page.tx + b.x * inner_page.sx,
                ty: inner_page.ty + b.y * inner_page.sy,
            };
            let sub = self.draw_view(&v.sub_views[i], depth + 1, sub_page, Some(v.direction));
            if !sub.is_empty() {
                inner.push_str(&group(&translate_attr(b.x, b.y), &sub));
            }
        }
        if !inner.is_empty() {
            result.push_str(&group(&scale_attr(v.x_scale, v.y_scale), &inner));
        }

        result.push_str(&self.draw_element_postfix(v, &color, page, parent_dir));

        if let Some(old) = saved_style {
            self.style = old;
        }
        result
    }

    fn draw_element_prefix(
        &mut self,
        v: &MDCView,
        color: &str,
        page: PageTransform,
        parent_dir: Option<TextDirection>,
    ) -> String {
        match &v.element {
            ViewElement::Cadrat { state, .. } => {
                if state.is_red && self.style.painting.underline_red {
                    let g = &self.style.geometry;
                    let y = v.height + g.underline_gap;
                    let mut pb = PathBuilder::new();
                    pb.line(0.0, y, v.width, y);
                    return stroked_path(pb.as_str(), color, g.fine_line_width);
                }
                String::new()
            }
            ViewElement::Hieroglyph(h) => {
                for m in &h.modifiers.modifiers {
                    if m.name == "shading" {
                        if let Some(val) = m.value {
                            let mask = parse_shading_digits(&val.to_string());
                            return self.do_shade(v, mask, page, parent_dir);
                        }
                    }
                }
                String::new()
            }
            _ => String::new(),
        }
    }

    fn draw_element_postfix(
        &mut self,
        v: &MDCView,
        base_color: &str,
        page: PageTransform,
        parent_dir: Option<TextDirection>,
    ) -> String {
        match &v.element {
            ViewElement::Cadrat { shading, .. } => self.do_shade(v, *shading, page, parent_dir),
            ViewElement::Hieroglyph(h) => self.draw_hieroglyph(v, h, base_color, page),
            ViewElement::Cartouche {
                cartouche_type,
                start_part,
                end_part,
                ..
            } => draw_cartouche(
                *cartouche_type,
                *start_part,
                *end_part,
                &self.style,
                v.width,
                v.height,
                base_color,
                v.direction,
                v.orientation.unwrap_or(self.style.options.text_orientation),
            ),
            ViewElement::AlphabeticText { script_code, text } => {
                let font = self.style.font_for_script(script_code);
                let ascent = font.size * 0.8;
                svg_text(text, 0.0, ascent, font, base_color)
            }
            ViewElement::Superscript { text } => {
                let font = self.style.small_text_font();
                let (w, h) = measure_small_text(&self.style, text);
                let mut out = svg_text(text, 0.0, h * 0.8, &font, base_color);
                let mut pb = PathBuilder::new();
                pb.line(
                    w * 0.5,
                    h + self.style.geometry.small_skip,
                    w * 0.5,
                    v.internal_height(),
                );
                out.push_str(&stroked_path(
                    pb.as_str(),
                    base_color,
                    self.style.geometry.fine_line_width,
                ));
                out
            }
            ViewElement::HRule {
                line_type,
                start_pos,
                end_pos,
            } => {
                let g = &self.style.geometry;
                let w = v.width;
                let sf = (*start_pos as f64) / 100.0;
                let ef = (*end_pos as f64) / 100.0;
                let (s, e) = if v.direction == TextDirection::RightToLeft {
                    (1.0 - ef, 1.0 - sf)
                } else {
                    (sf, ef)
                };
                let mut pb = PathBuilder::new();
                pb.line(s * w, 0.0, e * w, 0.0);
                let stroke = if line_type == "L" {
                    g.wide_line_width
                } else {
                    g.fine_line_width
                };
                stroked_path(pb.as_str(), base_color, stroke)
            }
            ViewElement::RunningAnnotation {
                annotation_kind, ..
            } => {
                let g = &self.style.geometry;
                let horizontal =
                    v.orientation.unwrap_or(self.style.options.text_orientation)
                        == TextOrientation::Horizontal;
                let length = if horizontal { v.width } else { v.height };
                let across = (if horizontal { v.height } else { v.width }) * 0.5;
                if length <= 0.0 {
                    return String::new();
                }
                let pt = |a: f64, c: f64| if horizontal { (a, c) } else { (c, a) };
                let mut pb = PathBuilder::new();
                let (x1, y1) = pt(0.0, across);
                let (x2, y2) = pt(length, across);
                pb.line(x1, y1, x2, y2);
                match annotation_kind {
                    RunningAnnotationKind::Haplography => {
                        let head = (g.max_cadrat_height / 5.0).min(length * 0.5);
                        let (a1x, a1y) = pt(head, across - head * 0.5);
                        let (a2x, a2y) = pt(0.0, across);
                        let (a3x, a3y) = pt(head, across + head * 0.5);
                        pb.move_to(a1x, a1y).line_to(a2x, a2y).line_to(a3x, a3y);
                        let (b1x, b1y) = pt(length - head, across - head * 0.5);
                        let (b2x, b2y) = pt(length, across);
                        let (b3x, b3y) = pt(length - head, across + head * 0.5);
                        pb.move_to(b1x, b1y).line_to(b2x, b2y).line_to(b3x, b3y);
                        stroked_path(pb.as_str(), base_color, g.fine_line_width)
                    }
                    RunningAnnotationKind::Lacuna => {
                        let dash = (g.fine_line_width * 4.0).max(g.max_cadrat_height / 20.0);
                        format!(
                            r#"<path d="{}" fill="none" stroke="{base_color}" stroke-width="{}" stroke-dasharray="{} {}" stroke-miterlimit="10"/>"#,
                            pb.as_str(),
                            num(g.fine_line_width),
                            num(dash),
                            num(dash)
                        )
                    }
                }
            }
            ViewElement::Philology { philology_type } => {
                let (open_s, close_s) = philology_brackets(*philology_type);
                let bw = philology_width(*philology_type);
                let h = v.height;
                let font = &self.style.fonts.plain_font;
                let sy = if font.size > 0.0 { h / font.size } else { 1.0 };
                let mk = |s: &str, x: f64| {
                    format!(
                        r#"<text x="0" y="0" fill="{base_color}" textLength="{}" lengthAdjust="spacingAndGlyphs" transform="translate({} {}) scale(1 {})" style="font:{}">{}</text>"#,
                        num(bw),
                        num(x),
                        num(h * 0.8),
                        num(sy),
                        escape_xml(&font.css_font()),
                        escape_xml(s)
                    )
                };
                format!("{}{}", mk(open_s, 0.0), mk(close_s, v.width - bw))
            }
            ViewElement::Zone { parameters } => {
                let mut out = String::new();
                let has_frame = parameters
                    .options
                    .get("frame")
                    .map(|s| s == "yes" || s == "true" || s == "1")
                    .unwrap_or(false);
                if has_frame {
                    let w = self.style.geometry.cartouche_line_width;
                    let mut pb = PathBuilder::new();
                    pb.rect(w * 0.5, w * 0.5, v.width - w, v.height - w);
                    out.push_str(&stroked_path(pb.as_str(), base_color, w));
                }
                if let Some(sep_pct) = parameters
                    .options
                    .get("separator")
                    .and_then(|s| s.parse::<f64>().ok())
                {
                    if let Some(content) = v.sub_views.first() {
                        if !content.separators.is_empty() {
                            let scale = parameters
                                .options
                                .get("scale")
                                .and_then(|s| s.parse::<f64>().ok())
                                .map(|s| s / 100.0)
                                .unwrap_or(1.0);
                            let thickness =
                                sep_pct * self.style.geometry.percent_unit() * scale;
                            let horizontal = content
                                .orientation
                                .unwrap_or(TextOrientation::Horizontal)
                                == TextOrientation::Horizontal;
                            let mut pb = PathBuilder::new();
                            for &pos in &content.separators {
                                if horizontal {
                                    pb.line(
                                        content.position.x,
                                        content.position.y + pos * scale,
                                        content.position.x + content.width,
                                        content.position.y + pos * scale,
                                    );
                                } else {
                                    let x = content
                                        .layout_to_drawing(Rect::new(pos, 0.0, 0.0, 0.0))
                                        .x
                                        * scale;
                                    pb.line(
                                        content.position.x + x,
                                        content.position.y,
                                        content.position.x + x,
                                        content.position.y + content.height,
                                    );
                                }
                            }
                            out.push_str(&stroked_path(pb.as_str(), base_color, thickness));
                        }
                    }
                }
                out
            }
            _ => String::new(),
        }
    }

    fn draw_hieroglyph(
        &mut self,
        v: &MDCView,
        h: &Hieroglyph,
        base_color: &str,
        page: PageTransform,
    ) -> String {
        let mut color = base_color.to_string();
        for m in &h.modifiers.modifiers {
            if let Some(mapped) = self.style.painting.color_map.get(&m.name) {
                color = mapped.clone();
            }
            if m.name == "red" && !self.style.painting.underline_red {
                color = self.style.painting.red_color.clone();
            }
            if m.name == "i" {
                color = self.style.painting.gray_color.clone();
            }
        }

        let code = h.code.as_str();
        if code.starts_with('"') && code.ends_with('"') && code.len() >= 2 {
            let txt = &code[1..code.len() - 1];
            let font = self.style.small_text_font();
            let (_, ht) = measure_small_text(&self.style, txt);
            return group(
                &scale_attr(v.x_scale, v.y_scale),
                &svg_text(txt, 0.0, ht, &font, &color),
            );
        }

        match code {
            "." | ".." => return String::new(),
            "/" | "//" | "h/" | "v/" => {
                return self.shade_areas(&[Rect::new(0.0, 0.0, v.width, v.height)], page);
            }
            "o" => {
                let red = self.style.painting.red_color.clone();
                let base_scale = self.drawer.scale_from_font_to_style(&self.style);
                return self.draw_sign(v, "o", 0.0, false, base_scale, &red);
            }
            _ => {}
        }

        let special = is_special_symbol(code);
        let reversed = h.modifiers.reversed != (v.direction == TextDirection::RightToLeft);
        let base_scale = if special {
            1.0
        } else {
            self.drawer.scale_from_font_to_style(&self.style)
        };
        self.draw_sign(v, code, h.modifiers.angle as f64, reversed, base_scale, &color)
    }

    fn draw_sign(
        &mut self,
        v: &MDCView,
        code: &str,
        angle: f64,
        reversed: bool,
        base_scale: f64,
        color: &str,
    ) -> String {
        let mut result = if self.drawer.is_known(code) {
            if is_special_symbol(code) {
                draw_special_symbol(code, angle, v.width, v.height, v.x_scale, v.y_scale, color)
            } else if let Some(shape) = self.drawer.get_shape(code).cloned() {
                let canonical = self.drawer.provider.canonical_code(code);
                let mut path = self.use_shape(&canonical, &shape, color);
                if angle != 0.0 {
                    let segs = parse_path(&shape.d);
                    let b = path_bounds(&transform_path(&segs, rotation(angle)));
                    let tr = format!(
                        "{} rotate({})",
                        translate_attr(-b.min_x(), -b.min_y()),
                        num(angle)
                    );
                    path = group(tr.trim(), &path);
                }
                group(&scale_attr(base_scale * v.x_scale, base_scale * v.y_scale), &path)
            } else {
                String::new()
            }
        } else {
            let font = self.style.small_text_font();
            let (_, ht) = measure_small_text(&self.style, code);
            let red = self.style.painting.red_color.clone();
            group(
                &scale_attr(v.x_scale, v.y_scale),
                &svg_text(code, 0.0, ht, &font, &red),
            )
        };

        if reversed && !result.is_empty() {
            result = group(&format!("matrix(-1 0 0 1 {} 0)", num(v.width)), &result);
        }
        result
    }

    fn do_shade(
        &mut self,
        v: &MDCView,
        mut local_shading: u8,
        page: PageTransform,
        parent_dir: Option<TextDirection>,
    ) -> String {
        if self.drawing_state.is_shaded {
            local_shading = SHADE_FULL;
        }
        if local_shading == 0 {
            return String::new();
        }
        let ltr = parent_dir.unwrap_or(TextDirection::LeftToRight) == TextDirection::LeftToRight;
        let (ts, te, bs, be) = if ltr {
            (SHADE_TOP_START, SHADE_TOP_END, SHADE_BOTTOM_START, SHADE_BOTTOM_END)
        } else {
            (SHADE_TOP_END, SHADE_TOP_START, SHADE_BOTTOM_END, SHADE_BOTTOM_START)
        };
        let w = v.width * 0.5;
        let h = v.height * 0.5;
        let mut areas = Vec::new();
        if local_shading & ts != 0 {
            areas.push(Rect::new(0.0, 0.0, w, h));
        }
        if local_shading & te != 0 {
            areas.push(Rect::new(w, 0.0, w, h));
        }
        if local_shading & bs != 0 {
            areas.push(Rect::new(0.0, h, w, h));
        }
        if local_shading & be != 0 {
            areas.push(Rect::new(w, h, w, h));
        }
        self.shade_areas(&areas, page)
    }

    fn shade_areas(&mut self, areas: &[Rect], page: PageTransform) -> String {
        if areas.is_empty() {
            return String::new();
        }
        if self.style.painting.shading_style == ShadingMode::GrayShading {
            let mut pb = PathBuilder::new();
            for r in areas {
                pb.rect(r.x, r.y, r.width, r.height);
            }
            filled_path(pb.as_str(), &self.style.painting.gray_color, false)
        } else {
            for r in areas {
                self.hatched.push(Rect::new(
                    page.tx + r.x * page.sx,
                    page.ty + r.y * page.sy,
                    r.width * page.sx,
                    r.height * page.sy,
                ));
            }
            String::new()
        }
    }
}

fn translate_attr(x: f64, y: f64) -> String {
    if x == 0.0 && y == 0.0 {
        String::new()
    } else {
        format!("translate({} {})", num(x), num(y))
    }
}

fn scale_attr(sx: f64, sy: f64) -> String {
    if (sx - 1.0).abs() < 1e-9 && (sy - 1.0).abs() < 1e-9 {
        String::new()
    } else if (sx - sy).abs() < 1e-9 {
        format!("scale({})", num(sx))
    } else {
        format!("scale({} {})", num(sx), num(sy))
    }
}

fn group(transform: &str, content: &str) -> String {
    if transform.is_empty() {
        content.to_string()
    } else {
        format!(r#"<g transform="{transform}">{content}</g>"#)
    }
}

fn svg_text(s: &str, x: f64, y: f64, font: &FontDescription, color: &str) -> String {
    if s.trim().is_empty() {
        return String::new();
    }
    format!(
        r#"<text x="{}" y="{}" fill="{color}" style="font:{};white-space:pre">{}</text>"#,
        num(x),
        num(y),
        escape_xml(&font.css_font()),
        escape_xml(s)
    )
}

fn philology_brackets(kind: PhilologyKind) -> (&'static str, &'static str) {
    match kind {
        PhilologyKind::ErasedSigns => ("[", "]"),
        PhilologyKind::EditorAddition => ("<", ">"),
        PhilologyKind::EditorSuperfluous => ("{", "}"),
        PhilologyKind::PreviouslyReadable => ("[|", "|]"),
        PhilologyKind::ScribeAddition => ("'", "'"),
        PhilologyKind::MinorAddition => ("(", ")"),
        PhilologyKind::Dubious => ("[?", "?]"),
    }
}

fn parse_shading_digits(s: &str) -> u8 {
    let mut mask = 0u8;
    for ch in s.chars() {
        match ch {
            '1' => mask |= SHADE_TOP_START,
            '2' => mask |= SHADE_TOP_END,
            '3' => mask |= SHADE_BOTTOM_START,
            '4' => mask |= SHADE_BOTTOM_END,
            _ => {}
        }
    }
    mask
}
