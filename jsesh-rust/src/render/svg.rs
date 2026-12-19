//! Draws a view tree as SVG.
//! Port of `jsesh-js/packages/core/src/render/svg.ts`.

use std::collections::HashMap;

use crate::model::{
    Hieroglyph, ModelWordEnding, RunningAnnotationKind, TextDirection, TextOrientation,
    TopItemState, Zone,
};
use crate::render::cartouches::draw_cartouche;
use crate::render::glyph_drawer::{is_special_symbol, CachedShape, HieroglyphDrawer};
use crate::render::layout::zone_style;
use crate::render::path::{path_bounds, rotation, transform_path};
use crate::render::sign_annotations::{
    ConfigurableSignAnnotator, SignAnnotator, SvgSignAnnotationOptions,
};
use crate::render::style::{
    philology_width, shading_code, symbol_codes, FontDescription, JSeshStyle, ShadingMode,
};
use crate::render::svg_writer::{escape_xml, filled_path, num, stroked_path, PathBuilder};
use crate::render::symbols::draw_special_symbol;
use crate::render::text::{layout_page_decorations, TextMeasurer};
use crate::render::view::{MDCView, Rect, ViewModel};
use crate::shared_vocabulary::KerningAxis;

/// The colour of the marks of dynamic tabs.
const TAB_COLOR: &str = "#1e64e6";

/// The namespace of JSesh's own elements in SVG pictures (`SVGExporter.JSESH_SVG_NAMESPACE`).
pub const JSESH_SVG_NAMESPACE: &str = "https://jsesh.qenherkhopeshef.org/ns/svg";

pub struct DrawContext<'a> {
    pub style: &'a JSeshStyle,
    pub drawer: &'a HieroglyphDrawer<'a>,
    pub measurer: &'a dyn TextMeasurer,
}

pub enum SignAnnotations<'a> {
    Options(SvgSignAnnotationOptions),
    Custom(&'a dyn SignAnnotator),
}

#[derive(Default)]
pub struct SvgOptions<'a> {
    /// Size of a point, in CSS pixels (default 1).
    pub scale: Option<f64>,
    /// Accessible description of the picture (usually the MdC text).
    pub title: Option<String>,
    /// Prefix for the ids defined in the picture (default `jsesh`).
    pub id_prefix: Option<String>,
    /// Fill the background with the style's background colour.
    pub background: bool,
    /// Extra attributes for the `svg` element, already escaped.
    pub attributes: Option<String>,
    /// Draw kerning operators as marks.
    pub show_kerning_marks: bool,
    /// Draw dynamic tabs (`%tab`) as marks.
    pub show_tabs: bool,
    /// Draw line break (`!`) indicators as marks.
    pub show_line_breaks: bool,
    /// Draw unframed zone limits (`%zone`) as dashed outlines.
    pub show_zone_limits: bool,
    /// Draw page break (`!!`) and page boundary guides as marks.
    pub show_page_limits: bool,
    /// Sign/zone `data-jsesh-*` annotations.
    pub sign_annotations: Option<SignAnnotations<'a>>,
    /// MdC text written in `<metadata><jsesh:mdc>...</jsesh:mdc></metadata>`.
    pub mdc_metadata: Option<String>,
    /// Draw only the top-level items which meet this rectangle (in the
    /// coordinates of the view, before `scale`). The picture keeps the size
    /// of the whole text. The editor uses it to draw only what can be seen.
    pub visible_region: Option<Rect>,
}

/// Draws a view tree (usually of a whole text) as an SVG document.
pub fn draw_svg(view: &MDCView, context: &DrawContext<'_>, options: &SvgOptions<'_>) -> String {
    try_draw_svg(view, context, options).expect("valid sign annotation modifier configuration")
}

/// Draws a view tree as an SVG document, returning an error if `sign_annotations`
/// contains an invalid modifier list.
pub fn try_draw_svg(
    view: &MDCView,
    context: &DrawContext<'_>,
    options: &SvgOptions<'_>,
) -> Result<String, String> {
    let scale = options.scale.unwrap_or(1.0);
    let width = view.width.ceil() as i64 + 2;
    let height = view.height.ceil() as i64 + 2;
    let prefix = options.id_prefix.as_deref().unwrap_or("jsesh");

    let owned_annotator;
    let annotator: Option<&dyn SignAnnotator> = match &options.sign_annotations {
        None => None,
        Some(SignAnnotations::Custom(a)) => Some(*a),
        Some(SignAnnotations::Options(opts)) if opts.is_empty() => None,
        Some(SignAnnotations::Options(opts)) => {
            let provider = context.drawer.provider;
            owned_annotator = ConfigurableSignAnnotator::new(opts.clone(), move |code| {
                provider.canonical_code(code)
            })?;
            Some(&owned_annotator)
        }
    };

    let mut drawer = SvgViewDrawer {
        style: context.style.clone(),
        drawer: context.drawer,
        measurer: context.measurer,
        prefix,
        show_kerning_marks: options.show_kerning_marks,
        show_tabs: options.show_tabs,
        show_line_breaks: options.show_line_breaks,
        show_zone_limits: options.show_zone_limits,
        show_page_limits: options.show_page_limits,
        visible_region: options.visible_region,
        drawing_state: TopItemState::default(),
        pending_underline: None,
        hatched: Vec::new(),
        shape_ids: HashMap::new(),
        shape_defs: String::new(),
        annotator,
    };

    let content = drawer.draw(view);
    let title = match &options.title {
        None => String::new(),
        Some(t) => format!("<title>{}</title>", escape_xml(t)),
    };
    let role = if options.title.is_none() {
        r#" aria-hidden="true""#
    } else {
        r#" role="img""#
    };
    let (namespace, metadata) = match &options.mdc_metadata {
        None => (String::new(), String::new()),
        Some(m) => (
            format!(r#" xmlns:jsesh="{JSESH_SVG_NAMESPACE}""#),
            format!("<metadata><jsesh:mdc>{}</jsesh:mdc></metadata>", escape_xml(m)),
        ),
    };
    let background = if options.background {
        format!(
            r#"<rect width="100%" height="100%" fill="{}"/>"#,
            context.style.painting.background_color
        )
    } else {
        String::new()
    };
    let attrs = match &options.attributes {
        Some(a) if !a.is_empty() => format!(" {a}"),
        _ => String::new(),
    };

    Ok(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg"{namespace} viewBox="0 0 {width} {height}" width="{}" height="{}"{role}{attrs}>{title}{metadata}{}{background}{content}{}</svg>"#,
        num(width as f64 * scale),
        num(height as f64 * scale),
        drawer.defs(),
        drawer.hatching()
    ))
}

#[derive(Clone, Copy)]
struct PageTransform {
    sx: f64,
    sy: f64,
    tx: f64,
    ty: f64,
}

struct SvgViewDrawer<'a> {
    style: JSeshStyle,
    drawer: &'a HieroglyphDrawer<'a>,
    measurer: &'a dyn TextMeasurer,
    prefix: &'a str,
    show_kerning_marks: bool,
    show_tabs: bool,
    show_line_breaks: bool,
    show_zone_limits: bool,
    show_page_limits: bool,
    visible_region: Option<Rect>,
    drawing_state: TopItemState,
    pending_underline: Option<(f64, f64)>,
    hatched: Vec<Rect>,
    shape_ids: HashMap<String, String>,
    shape_defs: String,
    annotator: Option<&'a dyn SignAnnotator>,
}

impl<'a> SvgViewDrawer<'a> {
    fn draw(&mut self, view: &MDCView) -> String {
        let mut out = self.draw_view(
            view,
            0,
            PageTransform {
                sx: 1.0,
                sy: 1.0,
                tx: 0.0,
                ty: 0.0,
            },
            false,
            None,
            None,
            0,
        );
        let page = self.style.geometry.page;
        if page.is_paginated() && self.style.geometry.page_decoration.is_defined() {
            let page_count = page.page_count(view.height);
            let font = &self.style.fonts.plain_font;
            let color = &self.style.painting.black_color;
            for page_idx in 0..page_count {
                let page_number = page_idx + 1;
                let page_top = page_idx as f64 * page.page_stride();
                for dec in
                    layout_page_decorations(&self.style, self.measurer, page_number, page_top)
                {
                    out.push_str(&text_element(&dec.text, dec.x, dec.y, font, color));
                }
            }
        }
        out
    }

    fn use_shape(&mut self, code: &str, shape: &CachedShape, color: &str) -> String {
        let id = if let Some(existing) = self.shape_ids.get(code) {
            existing.clone()
        } else {
            let new_id = format!("{}-s{}", self.prefix, self.shape_ids.len());
            let rule = if shape.even_odd {
                r#" fill-rule="evenodd""#
            } else {
                ""
            };
            self.shape_defs
                .push_str(&format!(r#"<path id="{new_id}" d="{}"{rule}/>"#, shape.d));
            self.shape_ids.insert(code.to_string(), new_id.clone());
            new_id
        };
        format!(r##"<use href="#{id}" fill="{color}"/>"##)
    }

    fn defs(&self) -> String {
        let mut result = self.shape_defs.clone();
        if !self.hatched.is_empty() {
            result.push_str(&self.hatching_pattern());
        }
        if result.is_empty() {
            String::new()
        } else {
            format!("<defs>{result}</defs>")
        }
    }

    fn hatching_pattern(&self) -> String {
        let period = num(3.0 / std::f64::consts::SQRT_2);
        format!(
            r#"<pattern id="{}-hatching" patternUnits="userSpaceOnUse" width="{period}" height="{period}" patternTransform="rotate(45) translate(-0.25 0)"><rect width="0.5" height="{period}" fill="{}"/></pattern>"#,
            self.prefix, self.style.painting.black_color
        )
    }

    fn hatching(&self) -> String {
        if self.hatched.is_empty() {
            return String::new();
        }
        let mut d = PathBuilder::new();
        for r in &self.hatched {
            d.rect(r.x, r.y, r.width, r.height);
        }
        format!(
            r##"<path d="{}" fill="url(#{}-hatching)"/>"##,
            d.as_str(),
            self.prefix
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_view(
        &mut self,
        v: &MDCView,
        depth: usize,
        page: PageTransform,
        parent_is_zone_content: bool,
        parent_direction: Option<TextDirection>,
        next_sibling: Option<&MDCView>,
        tab_stop_index: u32,
    ) -> String {
        if is_top_item_view(&v.model) && (depth == 1 || parent_is_zone_content) {
            self.drawing_state = v.model.state();
        }
        // Only the content of a zone draws with another style (copying the
        // style for every view made the drawing of large texts slow).
        let outer_style = if let ViewModel::ZoneContent(zone) = &v.model {
            let inner = zone_style(&self.style, &zone.properties, f64::NAN, f64::NAN);
            Some(std::mem::replace(&mut self.style, inner))
        } else {
            None
        };
        let drawing = self.draw_view_in(
            v,
            depth,
            page,
            parent_direction,
            next_sibling,
            tab_stop_index,
        );
        if let Some(outer_style) = outer_style {
            self.style = outer_style;
        }

        if !drawing.is_empty() {
            if let ViewModel::Zone(zone) = &v.model {
                if let Some(annotator) = self.annotator {
                    let attrs = annotator.zone(zone);
                    return annotated_group(&attrs, &drawing);
                }
            }
        }
        drawing
    }

    fn draw_view_in(
        &mut self,
        v: &MDCView,
        depth: usize,
        page: PageTransform,
        parent_direction: Option<TextDirection>,
        next_sibling: Option<&MDCView>,
        tab_stop_index: u32,
    ) -> String {
        let painting = &self.style.painting;
        let base_color = if self.drawing_state.is_red && !painting.underline_red {
            painting.red_color.clone()
        } else {
            painting.black_color.clone()
        };
        let underline = self.pending_underline.take();

        let mut result = self.draw_element(
            v,
            &base_color,
            page,
            false,
            underline,
            parent_direction,
            next_sibling,
            tab_stop_index,
        );

        let mut inner = String::new();
        let inner_page = PageTransform {
            sx: page.sx * v.x_scale,
            sy: page.sy * v.y_scale,
            tx: page.tx,
            ty: page.ty,
        };
        let is_zone_content = matches!(v.model, ViewModel::ZoneContent(_));
        let group_alphabetic_runs = v.orientation.unwrap_or(self.style.options.text_orientation)
            == TextOrientation::Horizontal;
        let mut current_tab_stop = 0u32;
        let mut i = 0usize;
        while i < v.subviews.len() {
            let b = v.get_subview_bounds(i);
            if depth == 0 {
                if let Some(region) = self.visible_region {
                    let outside = b.x > region.x + region.width
                        || b.x + b.width < region.x
                        || b.y > region.y + region.height
                        || b.y + b.height < region.y;
                    if outside {
                        match &v.subviews[i].model {
                            ViewModel::LineBreak(_) | ViewModel::PageBreak(_) => current_tab_stop = 0,
                            ViewModel::Tab(t) => {
                                current_tab_stop = if t.index > current_tab_stop {
                                    t.index
                                } else {
                                    current_tab_stop + 1
                                };
                            }
                            _ => {}
                        }
                        i += 1;
                        continue;
                    }
                }
            }
            if group_alphabetic_runs {
                if let ViewModel::AlphabeticCharacter(first) = &v.subviews[i].model {
                    let first_text = crate::render::text::display_string(first, &self.style.fonts);
                    if !crate::render::text::is_run_right_to_left(std::slice::from_ref(&first_text))
                    {
                        let mut text = first_text;
                        let mut end = i + 1;
                        let mut previous_is_space = first.is_space();
                        while end < v.subviews.len() {
                            let Some(ViewModel::AlphabeticCharacter(next)) =
                                v.subviews.get(end).map(|view| &view.model)
                            else {
                                break;
                            };
                            let next_bounds = v.get_subview_bounds(end);
                            if !first.is_same_script_as(next)
                                || first.state != next.state
                                || (next_bounds.y - b.y).abs() > 1e-3
                                || (previous_is_space && !next.is_space())
                            {
                                break;
                            }
                            text.push_str(&crate::render::text::display_string(
                                next,
                                &self.style.fonts,
                            ));
                            previous_is_space = next.is_space();
                            end += 1;
                        }
                        if end > i + 1 {
                            let font = self.style.fonts.for_script(first.script);
                            let metrics = self.measurer.character_metrics(
                                &self.style.fonts,
                                first.script,
                                &text,
                            );
                            let rendered =
                                text_element(&text, 0.0, metrics.ascent, font, &base_color);
                            inner.push_str(&group(&translate(b.x, b.y), &rendered));
                            i = end;
                            continue;
                        }
                    }
                }
            }
            let sub_page = PageTransform {
                sx: inner_page.sx,
                sy: inner_page.sy,
                tx: inner_page.tx + b.x * inner_page.sx,
                ty: inner_page.ty + b.y * inner_page.sy,
            };
            match &v.subviews[i].model {
                ViewModel::LineBreak(_) | ViewModel::PageBreak(_) => current_tab_stop = 0,
                ViewModel::Tab(t) => {
                    current_tab_stop = if t.index > current_tab_stop {
                        t.index
                    } else {
                        current_tab_stop + 1
                    };
                }
                _ => {}
            }
            self.pending_underline = self.underline_for(v, i, depth);
            let next = v.subviews.get(i + 1);
            let sub = self.draw_view(
                &v.subviews[i],
                depth + 1,
                sub_page,
                is_zone_content,
                Some(v.direction),
                next,
                current_tab_stop,
            );
            if !sub.is_empty() {
                inner.push_str(&group(&translate(b.x, b.y), &sub));
            }
            i += 1;
        }
        if !inner.is_empty() {
            result.push_str(&group(&scale(v.x_scale, v.y_scale), &inner));
        }

        result.push_str(&self.draw_element(
            v,
            &base_color,
            page,
            true,
            underline,
            parent_direction,
            next_sibling,
            tab_stop_index,
        ));
        result
    }

    fn underline_for(&self, parent: &MDCView, i: usize, parent_depth: usize) -> Option<(f64, f64)> {
        if !self.style.painting.underline_red {
            return None;
        }
        let is_red_quadrat = |view: &MDCView| -> bool {
            matches!(&view.model, ViewModel::Cadrat { model, .. } if model.state.is_red)
        };
        if !is_red_quadrat(&parent.subviews[i])
            || !(parent_depth + 1 == 1 || matches!(parent.model, ViewModel::ZoneContent(_)))
        {
            return None;
        }
        let mut left = 0.0;
        let mut right = 0.0;
        if let Some(next_view) = parent.subviews.get(i + 1) {
            if is_red_quadrat(next_view) {
                let here = parent.get_subview_bounds(i);
                let next = parent.get_subview_bounds(i + 1);
                if next.y < here.y + here.height && here.y < next.y + next.height {
                    if next.x >= here.x + here.width {
                        right = next.x - (here.x + here.width);
                    } else if next.x + next.width <= here.x {
                        left = here.x - (next.x + next.width);
                    }
                }
            }
        }
        Some((left, right))
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_element(
        &mut self,
        v: &MDCView,
        base_color: &str,
        page: PageTransform,
        postfix: bool,
        underline: Option<(f64, f64)>,
        parent_direction: Option<TextDirection>,
        next_sibling: Option<&MDCView>,
        tab_stop_index: u32,
    ) -> String {
        let mut out = String::new();
        let mut color = base_color.to_string();

        match &v.model {
            ViewModel::AlphabeticCharacter(c) => {
                if !postfix {
                    return out;
                }
                let fonts = &self.style.fonts;
                let s = crate::render::text::display_string(c, fonts);
                let m = self.measurer.character_metrics(fonts, c.script, &s);
                out.push_str(&text_element(
                    &s,
                    0.0,
                    m.ascent,
                    fonts.for_script(c.script),
                    &color,
                ));
            }
            ViewModel::Cartouche(c) => {
                if !postfix {
                    return out;
                }
                let orientation = v.orientation.unwrap_or(self.style.options.text_orientation);
                out.push_str(&draw_cartouche(
                    c,
                    &self.style,
                    v.width,
                    v.height,
                    &color,
                    v.direction,
                    orientation,
                ));
            }
            ViewModel::Cadrat { model, .. } => {
                if postfix {
                    out.push_str(&self.do_shade(
                        v,
                        model.shading,
                        page,
                        parent_direction,
                        next_sibling,
                    ));
                } else if let Some((left, right)) = underline {
                    let g = &self.style.geometry;
                    let y = v.height + g.underline_gap;
                    let mut d = PathBuilder::new();
                    d.line(-left, y, v.width + right, y);
                    out.push_str(&stroked_path(d.as_str(), &color, g.fine_line_width));
                }
            }
            ViewModel::Hieroglyph(info) => {
                if !postfix {
                    if let Some(shading_str) = info
                        .model
                        .modifiers
                        .iter()
                        .find(|m| m.name == "shading")
                        .and_then(|m| m.value.as_deref())
                    {
                        if shading_str.parse::<i32>().is_ok() {
                            out.push_str(&self.do_shade(
                                v,
                                parse_shading(shading_str),
                                page,
                                parent_direction,
                                next_sibling,
                            ));
                        }
                    }
                    return out;
                }
                for m in &info.model.modifiers {
                    if let Some(tag_color) = self.style.painting.color_map.get(&m.name) {
                        color = tag_color.clone();
                    }
                }
                if info.has_modifier_boolean("red") && !self.style.painting.underline_red {
                    color = self.style.painting.red_color.clone();
                }
                if info.has_modifier_boolean("i") {
                    color = self.style.painting.gray_color.clone();
                }
                match info.symbol_code {
                    symbol_codes::SMALLTEXT => {
                        let font = self.style.small_text_font();
                        let r = self
                            .measurer
                            .small_text_dimensions(&font, &info.small_text);
                        out.push_str(&group(
                            &scale(v.x_scale, v.y_scale),
                            &text_element(&info.small_text, 0.0, r.height, &font, &color),
                        ));
                    }
                    symbol_codes::REDPOINT => {
                        let base_scale = self.drawer.scale_from_font_to_style(&self.style);
                        let red = self.style.painting.red_color.clone();
                        out.push_str(&self.draw_sign(v, info.code(), 0, false, base_scale, &red));
                    }
                    symbol_codes::HALFSPACE | symbol_codes::FULLSPACE => {}
                    symbol_codes::FULLSHADE
                    | symbol_codes::VERTICALSHADE
                    | symbol_codes::HORIZONTALSHADE
                    | symbol_codes::QUATERSHADE => {
                        out.push_str(
                            &self.shade_area(&[Rect::new(0.0, 0.0, v.width, v.height)], page),
                        );
                    }
                    _ => {
                        let special = (symbol_codes::BEGINERASE..=symbol_codes::ENDDUBIOUS)
                            .contains(&info.symbol_code);
                        let reversed = info.is_reversed
                            != (v.direction == TextDirection::RightToLeft);
                        let base_sign_scale = if special {
                            1.0
                        } else {
                            self.drawer.scale_from_font_to_style(&self.style)
                        };
                        let sign_svg = self.draw_sign(
                            v,
                            info.code(),
                            info.angle,
                            reversed,
                            base_sign_scale,
                            &color,
                        );
                        out.push_str(&self.annotate_sign(
                            &info.model,
                            info.symbol_code,
                            &sign_svg,
                        ));
                    }
                }
            }
            ViewModel::Kerning(axis) => {
                if !postfix || !self.show_kerning_marks {
                    return out;
                }
                let half = self.style.geometry.max_cadrat_height / 6.0;
                let tip = half / 2.0;
                let lines = [
                    (0.0, -half, 0.0, half),
                    (-2.0 * tip, -tip / 2.0, -tip / 2.0, 0.0),
                    (-tip / 2.0, 0.0, -2.0 * tip, tip / 2.0),
                    (2.0 * tip, -tip / 2.0, tip / 2.0, 0.0),
                    (tip / 2.0, 0.0, 2.0 * tip, tip / 2.0),
                ];
                let horizontal = *axis == KerningAxis::Horizontal;
                let mut d = PathBuilder::new();
                for (x1, y1, x2, y2) in lines {
                    if horizontal {
                        d.line(x1, y1, x2, y2);
                    } else {
                        d.line(y1, x1, y2, x2);
                    }
                }
                out.push_str(&stroked_path(
                    d.as_str(),
                    &self.style.painting.cursor_color,
                    self.style.geometry.fine_line_width,
                ));
            }
            ViewModel::HRule(h) => {
                if !postfix {
                    return out;
                }
                let g = &self.style.geometry;
                let w = v.width;
                let rtl = v.direction == TextDirection::RightToLeft;
                let start_frac = h.start_pos as f64 / 100.0;
                let end_frac = h.end_pos as f64 / 100.0;
                let start = if rtl { 1.0 - end_frac } else { start_frac };
                let end = if rtl { 1.0 - start_frac } else { end_frac };
                let mut d = PathBuilder::new();
                d.line(start * w, 0.0, end * w, 0.0);
                let stroke = if h.line_type == 'L' {
                    g.wide_line_width
                } else {
                    g.fine_line_width
                };
                out.push_str(&stroked_path(d.as_str(), &color, stroke));
            }
            ViewModel::RunningAnnotation(a) => {
                if !postfix {
                    return out;
                }
                let g = &self.style.geometry;
                let horizontal = v.orientation.unwrap_or(self.style.options.text_orientation)
                    == TextOrientation::Horizontal;
                let length = if horizontal { v.width } else { v.height };
                let across = if horizontal { v.height } else { v.width } / 2.0;
                if length <= 0.0 {
                    return out;
                }
                let point = |along: f64, cross: f64| -> (f64, f64) {
                    if horizontal {
                        (along, cross)
                    } else {
                        (cross, along)
                    }
                };
                let mut d = PathBuilder::new();
                let (a1, a2) = (point(0.0, across), point(length, across));
                d.line(a1.0, a1.1, a2.0, a2.1);
                if a.annotation_kind == RunningAnnotationKind::Haplography {
                    let head = (g.max_cadrat_height / 5.0).min(length / 2.0);
                    let p1 = point(head, across - head / 2.0);
                    let p2 = point(0.0, across);
                    let p3 = point(head, across + head / 2.0);
                    d.move_to(p1.0, p1.1).line_to(p2.0, p2.1).line_to(p3.0, p3.1);
                    let q1 = point(length - head, across - head / 2.0);
                    let q2 = point(length, across);
                    let q3 = point(length - head, across + head / 2.0);
                    d.move_to(q1.0, q1.1).line_to(q2.0, q2.1).line_to(q3.0, q3.1);
                    out.push_str(&stroked_path(d.as_str(), &color, g.fine_line_width));
                } else {
                    let dash = (g.fine_line_width * 4.0).max(g.max_cadrat_height / 20.0);
                    out.push_str(&format!(
                        r#"<path d="{}" fill="none" stroke="{color}" stroke-width="{}" stroke-dasharray="{} {}" stroke-miterlimit="10"/>"#,
                        d.as_str(),
                        num(g.fine_line_width),
                        num(dash),
                        num(dash)
                    ));
                }
            }
            ViewModel::Tab(_) => {
                if !postfix || !self.show_tabs {
                    return out;
                }
                let g = &self.style.geometry;
                let horizontal = v.orientation.unwrap_or(self.style.options.text_orientation)
                    == TextOrientation::Horizontal;
                let quadrat = g.max_cadrat_height;
                let length = if horizontal {
                    quadrat
                } else {
                    g.max_cadrat_width
                };
                let flag = quadrat / 8.0;
                let rtl = v.direction == TextDirection::RightToLeft;
                let dir = if rtl { -1.0 } else { 1.0 };
                let mut d = PathBuilder::new();
                if horizontal {
                    d.line(0.0, 0.0, 0.0, length)
                        .line(0.0, 0.0, flag * dir, 0.0);
                } else {
                    d.line(0.0, 0.0, length * dir, 0.0)
                        .line(0.0, 0.0, 0.0, flag);
                }
                out.push_str(&stroked_path(d.as_str(), TAB_COLOR, g.fine_line_width));
                let size = quadrat / 4.0;
                let font = FontDescription {
                    family: "sans-serif".to_string(),
                    size,
                    style: "normal",
                    weight: "normal",
                };
                let (x, y, anchor) = if horizontal {
                    (0.0, -size * 0.2, if dir > 0.0 { "start" } else { "end" })
                } else {
                    ((-flag / 4.0) * dir, size * 0.8, if dir > 0.0 { "end" } else { "start" })
                };
                out.push_str(&format!(
                    r#"<text x="{}" y="{}" fill="{TAB_COLOR}" text-anchor="{anchor}" style="font:{}">{}</text>"#,
                    num(x),
                    num(y),
                    escape_xml(&font.css()),
                    tab_stop_index
                ));
            }
            ViewModel::LineBreak(_) => {
                if !postfix || !self.show_line_breaks {
                    return out;
                }
                let g = &self.style.geometry;
                let h = v.height.max(g.max_cadrat_height);
                let size = (g.max_cadrat_height / 3.0).max(4.0);
                let mut d = PathBuilder::new();
                d.line(0.0, 0.0, 0.0, h)
                    .line(0.0, h / 2.0, -size * 0.6, h / 2.0)
                    .move_to(-size * 0.35, h / 2.0 - size * 0.25)
                    .line_to(-size * 0.6, h / 2.0)
                    .line_to(-size * 0.35, h / 2.0 + size * 0.25);
                out.push_str(&stroked_path(d.as_str(), TAB_COLOR, g.fine_line_width));
            }
            ViewModel::PageBreak(_) => {
                let show_unpaginated =
                    !self.style.options.paged && !self.style.geometry.page.is_paginated();
                if !postfix || (!show_unpaginated && !self.show_page_limits) {
                    return out;
                }
                let mut d = PathBuilder::new();
                d.line(-10000.0, 0.0, 10000.0, 0.0);
                if self.show_page_limits && !show_unpaginated {
                    out.push_str(&format!(
                        r#"<path d="{}" fill="none" stroke="{TAB_COLOR}" stroke-width="{}" stroke-dasharray="4 3"/>"#,
                        d.as_str(),
                        num(self.style.geometry.fine_line_width)
                    ));
                } else {
                    out.push_str(&stroked_path(
                        d.as_str(),
                        &color,
                        self.style.geometry.fine_line_width,
                    ));
                }
            }
            ViewModel::Philology(ptype) => {
                if !postfix {
                    return out;
                }
                let w = philology_width(*ptype);
                out.push_str(&self.bracket(v, ptype * 2 + 1, v.width - w, &color));
                out.push_str(&self.bracket(v, ptype * 2, 0.0, &color));
            }
            ViewModel::Superscript(s) => {
                if !postfix {
                    return out;
                }
                let font = self.style.superscript_font(s);
                let dims = self.measurer.small_text_dimensions(&font, s);
                let ascent = dims.ascent.unwrap_or(dims.height * 0.8);
                out.push_str(&text_element(s, 0.0, ascent, &font, &color));
                let mut d = PathBuilder::new();
                d.line(
                    dims.width / 2.0,
                    dims.height + self.style.geometry.small_skip,
                    dims.width / 2.0,
                    v.internal_height(),
                );
                out.push_str(&stroked_path(
                    d.as_str(),
                    &color,
                    self.style.geometry.fine_line_width,
                ));
            }
            ViewModel::Zone(zone) => {
                if !postfix {
                    return out;
                }
                if zone.properties.frame {
                    let w = self.style.geometry.cartouche_line_width;
                    let mut d = PathBuilder::new();
                    d.rect(w / 2.0, w / 2.0, v.width - w, v.height - w);
                    out.push_str(&stroked_path(d.as_str(), &color, w));
                } else if self.show_zone_limits {
                    let w = self.style.geometry.fine_line_width;
                    let mut d = PathBuilder::new();
                    d.rect(w / 2.0, w / 2.0, (v.width - w).max(0.0), (v.height - w).max(0.0));
                    out.push_str(&format!(
                        r#"<path d="{}" fill="none" stroke="{TAB_COLOR}" stroke-width="{}" stroke-dasharray="3 2"/>"#,
                        d.as_str(),
                        num(w)
                    ));
                }
                if zone.properties.separator.is_some() {
                    out.push_str(&self.draw_separators(v, zone, &color));
                }
            }
            _ => {}
        }

        out
    }

    fn annotate_sign(&self, h: &Hieroglyph, symbol_code: i32, drawing: &str) -> String {
        let Some(annotator) = self.annotator else {
            return drawing.to_string();
        };
        if drawing.is_empty() || symbol_code != symbol_codes::MDCCODE {
            return drawing.to_string();
        }
        let attrs = annotator.sign(h);
        annotated_group(&attrs, drawing)
    }

    fn draw_sign(
        &mut self,
        v: &MDCView,
        code: &str,
        angle: i32,
        reversed: bool,
        base_sign_scale: f64,
        color: &str,
    ) -> String {
        let mut result = if self.drawer.is_known(code) {
            if is_special_symbol(code) {
                draw_special_symbol(code, angle, v.width, v.height, v.x_scale, v.y_scale, color)
            } else if let Some(shape) = self.drawer.cached_shape(code) {
                let canonical = self.drawer.provider.canonical_code(code);
                let mut path = self.use_shape(&canonical, &shape, color);
                if angle != 0 {
                    let b = path_bounds(&transform_path(&shape.parsed, rotation(angle as f64)));
                    let t = format!(
                        "{} rotate({})",
                        translate(-b.min_x(), -b.min_y()),
                        num(angle as f64)
                    );
                    path = group(t.trim(), &path);
                }
                group(
                    &scale(base_sign_scale * v.x_scale, base_sign_scale * v.y_scale),
                    &path,
                )
            } else {
                String::new()
            }
        } else {
            let font = self.style.small_text_font();
            let r = self.measurer.small_text_dimensions(&font, code);
            let red = self.style.painting.red_color.clone();
            group(
                &scale(v.x_scale, v.y_scale),
                &text_element(code, 0.0, r.height, &font, &red),
            )
        };

        if reversed && !result.is_empty() {
            result = group(&format!("matrix(-1 0 0 1 {} 0)", num(v.width)), &result);
        }
        result
    }

    fn bracket(&self, v: &MDCView, code: i32, x: f64, color: &str) -> String {
        let s = bracket_str(code);
        let width = philology_width(code);
        let height = v.height;
        let font = &self.style.fonts.plain_font;
        format!(
            r#"<text x="0" y="0" fill="{color}" textLength="{}" lengthAdjust="spacingAndGlyphs" transform="translate({} {}) scale(1 {})" style="font:{}">{}</text>"#,
            num(width),
            num(x),
            num(height * 0.8),
            num(height / font.size),
            escape_xml(&font.css()),
            escape_xml(s)
        )
    }

    fn draw_separators(&self, v: &MDCView, zone: &Zone, color: &str) -> String {
        let Some(sep) = zone.properties.separator else {
            return String::new();
        };
        let Some(content) = v.subviews.first() else {
            return String::new();
        };
        if content.separators.is_empty() {
            return String::new();
        }
        let zscale = crate::render::layout::zone_scale_factor(&zone.properties);
        let thickness = (sep as f64 * self.style.geometry.percent_unit()) * zscale;
        let horizontal = content.orientation.unwrap_or(TextOrientation::Horizontal)
            == TextOrientation::Horizontal;
        let x0 = content.position.x;
        let y0 = content.position.y;
        let mut d = PathBuilder::new();
        for &pos in &content.separators {
            if horizontal {
                d.line(x0, y0 + pos * zscale, x0 + content.width, y0 + pos * zscale);
            } else {
                let x = content
                    .layout_to_drawing(Rect::new(pos, 0.0, 0.0, 0.0))
                    .x
                    * zscale;
                d.line(x0 + x, y0, x0 + x, y0 + content.height);
            }
        }
        stroked_path(d.as_str(), color, thickness)
    }

    fn do_shade(
        &mut self,
        v: &MDCView,
        mut local_shading: u8,
        page: PageTransform,
        parent_direction: Option<TextDirection>,
        next_sibling: Option<&MDCView>,
    ) -> String {
        let shaded = self.drawing_state.is_shaded;
        if shaded {
            local_shading = shading_code::FULL;
        }
        if local_shading == shading_code::NONE {
            return String::new();
        }
        let left_to_right = parent_direction == Some(TextDirection::LeftToRight);
        let (top_start, top_end, bottom_start, bottom_end) = if left_to_right {
            (
                shading_code::TOP_START,
                shading_code::TOP_END,
                shading_code::BOTTOM_START,
                shading_code::BOTTOM_END,
            )
        } else {
            (
                shading_code::TOP_END,
                shading_code::TOP_START,
                shading_code::BOTTOM_END,
                shading_code::BOTTOM_START,
            )
        };
        let w = v.width / 2.0;
        let h = v.height / 2.0;
        let mut areas = Vec::new();
        if (local_shading & top_start) != 0 {
            areas.push(Rect::new(0.0, 0.0, w, h));
        }
        if (local_shading & top_end) != 0 {
            areas.push(Rect::new(w, 0.0, w, h));
        }
        if (local_shading & bottom_start) != 0 {
            areas.push(Rect::new(0.0, h, w, h));
        }
        if (local_shading & bottom_end) != 0 {
            areas.push(Rect::new(w, h, w, h));
        }
        let orientation = v.orientation.unwrap_or(self.style.options.text_orientation);
        if let Some(next) = next_sibling {
            if shaded
                && orientation == TextOrientation::Horizontal
                && !matches!(next.model, ViewModel::LineBreak(_) | ViewModel::PageBreak(_))
                && next.model.state().is_shaded
                && next.position.y < v.position.y + v.height
                && v.position.y < next.position.y + next.height
            {
                let outer_width = next.position.x - v.position.x - v.width;
                if outer_width > 0.0 {
                    if parent_direction == Some(TextDirection::RightToLeft) {
                        areas.push(Rect::new(-outer_width, 0.0, outer_width, v.height));
                    } else {
                        areas.push(Rect::new(v.width, 0.0, outer_width, v.height));
                    }
                }
            }
        }
        self.shade_area(&areas, page)
    }

    fn shade_area(&mut self, areas: &[Rect], page: PageTransform) -> String {
        if self.style.painting.shading_style == ShadingMode::GrayShading {
            let mut d = PathBuilder::new();
            for r in areas {
                d.rect(r.x, r.y, r.width, r.height);
            }
            filled_path(d.as_str(), &self.style.painting.gray_color, false)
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

fn is_top_item_view(model: &ViewModel) -> bool {
    matches!(
        model,
        ViewModel::Cadrat { .. }
            | ViewModel::Hieroglyph(_)
            | ViewModel::Insert(_)
            | ViewModel::Cartouche(_)
            | ViewModel::AlphabeticCharacter(_)
            | ViewModel::LineBreak(_)
            | ViewModel::PageBreak(_)
            | ViewModel::Tab(_)
            | ViewModel::HRule(_)
            | ViewModel::RunningAnnotation(_)
    )
}

fn translate(x: f64, y: f64) -> String {
    if x == 0.0 && y == 0.0 {
        String::new()
    } else {
        format!("translate({} {})", num(x), num(y))
    }
}

fn scale(sx: f64, sy: f64) -> String {
    if sx == 1.0 && sy == 1.0 {
        String::new()
    } else if (sx - sy).abs() <= f64::EPSILON {
        format!("scale({})", num(sx))
    } else {
        format!("scale({} {})", num(sx), num(sy))
    }
}

fn annotated_group(annotations: &[(String, String)], drawing: &str) -> String {
    if annotations.is_empty() {
        return drawing.to_string();
    }
    let mut attrs = String::new();
    for (k, v) in annotations {
        attrs.push_str(&format!(r#" {k}="{}""#, escape_xml(v)));
    }
    format!("<g{attrs}>{drawing}</g>")
}

fn group(transform: &str, content: &str) -> String {
    if transform.is_empty() {
        content.to_string()
    } else {
        format!(r#"<g transform="{transform}">{content}</g>"#)
    }
}

fn text_element(s: &str, x: f64, y: f64, font: &FontDescription, color: &str) -> String {
    if s.trim().is_empty() {
        return String::new();
    }
    format!(
        r#"<text x="{}" y="{}" fill="{color}" style="font:{};white-space:pre">{}</text>"#,
        num(x),
        num(y),
        escape_xml(&font.css()),
        escape_xml(s)
    )
}

fn bracket_str(code: i32) -> &'static str {
    match code {
        symbol_codes::BEGINERASE => "[",
        symbol_codes::ENDERASE => "]",
        symbol_codes::BEGINEDITORADDITION => "<",
        symbol_codes::ENDEDITORADDITION => ">",
        symbol_codes::BEGINEDITORSUPERFLUOUS => "{",
        symbol_codes::ENDEDITORSUPERFLUOUS => "}",
        symbol_codes::BEGINPREVIOUSLYREADABLE => "[|",
        symbol_codes::ENDPREVIOUSLYREADABLE => "|]",
        symbol_codes::BEGINSCRIBEADDITION => "'",
        symbol_codes::ENDSCRIBEADDITION => "'",
        _ => "??",
    }
}

fn parse_shading(s: &str) -> u8 {
    let mut result = 0u8;
    for c in s.chars() {
        match c {
            '1' => result |= shading_code::TOP_START,
            '2' => result |= shading_code::TOP_END,
            '3' => result |= shading_code::BOTTOM_START,
            '4' => result |= shading_code::BOTTOM_END,
            _ => {}
        }
    }
    result
}

/// Checks if a `Hieroglyph` carries an ending annotation.
#[allow(dead_code)]
fn _ending_label(h: &Hieroglyph) -> Option<&'static str> {
    match h.ending_code {
        ModelWordEnding::WordEnd => Some("word"),
        ModelWordEnding::SentenceEnd => Some("sentence"),
        ModelWordEnding::None => None,
    }
}
