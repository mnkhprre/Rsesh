//! Pure-Rust Vector PDF 1.4 writer directly from a laid-out `MDCView` tree.
//!
//! Converts every hieroglyph outline (`M/L/Q/C/Z`), cartouche enclosure,
//! philology bracket, shading mask, horizontal rule, and text label into native
//! vector PDF drawing operators with exact byte-offset cross-reference tables.

use std::fmt::Write as _;

use crate::mdc::symbols::{CartoucheType, PhilologyKind, RunningAnnotationKind};
use crate::model::{Hieroglyph, TopItemState};
use crate::render::glyphs::{is_special_symbol, HieroglyphDrawer};
use crate::render::path::{parse_path, path_bounds, rotation, transform_path, PathSegment};
use crate::render::style::{philology_width, JSeshStyle, ShadingMode};
use crate::render::view::{MDCView, Rect, TextDirection, TextOrientation, ViewElement};

#[derive(Debug, Clone)]
pub struct PdfExportOptions {
    pub scale: f64,
    pub title: String,
    pub mdc_source: String,
    pub background: bool,
}

impl Default for PdfExportOptions {
    fn default() -> Self {
        Self {
            scale: 1.5,
            title: "JSesh Document".to_string(),
            mdc_source: String::new(),
            background: true,
        }
    }
}

/// Renders a laid-out `MDCView` tree directly into vector PDF 1.4 bytes.
pub fn draw_pdf(
    view: &MDCView,
    style: &JSeshStyle,
    drawer: &HieroglyphDrawer<'_>,
    opts: &PdfExportOptions,
) -> Vec<u8> {
    let scale = if opts.scale > 0.0 { opts.scale } else { 1.0 };
    let page_w = (view.width * scale).max(1.0);
    let page_h = (view.height * scale).max(1.0);

    let mut stream = String::with_capacity(8192);
    if opts.background {
        let _ = writeln!(
            stream,
            "1 1 1 rg 0 0 {} {} re f",
            pdf_num(page_w),
            pdf_num(page_h)
        );
    }

    // Flip Y axis from PDF y-up to JSesh y-down coordinates
    let _ = writeln!(
        stream,
        "q {} 0 0 {} 0 {} cm",
        pdf_num(scale),
        pdf_num(-scale),
        pdf_num(page_h)
    );

    let mut ctx = PdfContext {
        style,
        drawer,
        base_scale: drawer.scale_from_font_to_style(style),
        stream: &mut stream,
    };
    ctx.draw_view(view, TopItemState::default(), false);
    stream.push_str("Q\n");

    assemble_pdf(page_w, page_h, &stream, &opts.title, &opts.mdc_source)
}

struct PdfContext<'a> {
    style: &'a JSeshStyle,
    drawer: &'a HieroglyphDrawer<'a>,
    base_scale: f64,
    stream: &'a mut String,
}

impl<'a> PdfContext<'a> {
    fn set_color(&mut self, red: bool) {
        if red {
            self.stream.push_str("0.8 0 0 rg 0.8 0 0 RG\n");
        } else {
            self.stream.push_str("0 0 0 rg 0 0 0 RG\n");
        }
    }

    fn draw_view(&mut self, view: &MDCView, inherited: TopItemState, in_cartouche: bool) {
        let mut state = view.state.unwrap_or(inherited);
        if let ViewElement::Cadrat { state: cs, .. } = &view.element {
            state = *cs;
        }
        let red = state.red;

        match &view.element {
            ViewElement::Hieroglyph(h) => {
                self.draw_hieroglyph(h, view, red, in_cartouche);
                return;
            }
            ViewElement::HRule {
                line_type,
                start_pos,
                end_pos,
            } => {
                let lw = if line_type == "l" {
                    self.style.geometry.wide_line_width
                } else {
                    self.style.geometry.thin_line_width
                };
                let x1 = (*start_pos as f64) * self.style.geometry.tab_unit_width;
                let x2 = if *end_pos > 0 {
                    (*end_pos as f64) * self.style.geometry.tab_unit_width
                } else {
                    view.width
                };
                let y = view.height * 0.5;
                self.set_color(red);
                let _ = writeln!(
                    self.stream,
                    "{} w {} {} m {} {} l S",
                    pdf_num(lw),
                    pdf_num(x1),
                    pdf_num(y),
                    pdf_num(x2),
                    pdf_num(y)
                );
                return;
            }
            ViewElement::AlphabeticText { text, .. } => {
                self.draw_text(text, 0.0, view.height * 0.78, self.style.fonts.plain_font.size, red);
                return;
            }
            ViewElement::Superscript { text } => {
                self.draw_text(
                    text,
                    0.0,
                    self.style.fonts.super_script_font.size * 0.9,
                    self.style.fonts.super_script_font.size,
                    red,
                );
                return;
            }
            ViewElement::RunningAnnotation {
                annotation_kind, ..
            } => {
                self.set_color(red);
                let lw = self.style.geometry.thin_line_width;
                let horiz = view.orientation != Some(TextOrientation::Vertical);
                let mid = if horiz {
                    view.height * 0.5
                } else {
                    view.width * 0.5
                };
                if *annotation_kind == RunningAnnotationKind::Lacuna {
                    let _ = writeln!(self.stream, "[2 2] 0 d");
                }
                if horiz {
                    let _ = writeln!(
                        self.stream,
                        "{} w 0 {} m {} {} l S",
                        pdf_num(lw),
                        pdf_num(mid),
                        pdf_num(view.width),
                        pdf_num(mid)
                    );
                } else {
                    let _ = writeln!(
                        self.stream,
                        "{} w {} 0 m {} {} l S",
                        pdf_num(lw),
                        pdf_num(mid),
                        pdf_num(mid),
                        pdf_num(view.height)
                    );
                }
                if *annotation_kind == RunningAnnotationKind::Lacuna {
                    self.stream.push_str("[] 0 d\n");
                }
                return;
            }
            _ => {}
        }

        // Draw container chrome (cartouche border, philology brackets, zone frame)
        let is_cartouche = matches!(view.element, ViewElement::Cartouche { .. });
        if let ViewElement::Cartouche {
            cartouche_type,
            start_part,
            end_part,
            ..
        } = &view.element
        {
            self.draw_cartouche_frame(
                view,
                *cartouche_type,
                *start_part,
                *end_part,
                red,
            );
        }
        if let ViewElement::Philology { philology_type } = &view.element {
            self.draw_philology_brackets(view, *philology_type, red);
        }
        if let ViewElement::Zone { parameters } = &view.element {
            let has_frame = parameters
                .options
                .get("frame")
                .map(|s| s == "yes" || s == "true" || s == "1")
                .unwrap_or(false);
            if has_frame {
                self.set_color(red);
                let lw = self.style.geometry.thin_line_width;
                let _ = writeln!(
                    self.stream,
                    "{} w 0 0 {} {} re S",
                    pdf_num(lw),
                    pdf_num(view.width),
                    pdf_num(view.height)
                );
            }
        }

        // Recurse into subviews with view's scale
        let has_scale = (view.x_scale - 1.0).abs() > 1e-9 || (view.y_scale - 1.0).abs() > 1e-9;
        if has_scale {
            let _ = writeln!(
                self.stream,
                "q {} 0 0 {} 0 0 cm",
                pdf_num(view.x_scale),
                pdf_num(view.y_scale)
            );
        }
        for i in 0..view.sub_views.len() {
            let bounds = view.get_sub_view_bounds(i);
            let _ = writeln!(
                self.stream,
                "q 1 0 0 1 {} {} cm",
                pdf_num(bounds.min_x()),
                pdf_num(bounds.min_y())
            );
            self.draw_view(&view.sub_views[i], state, in_cartouche || is_cartouche);
            self.stream.push_str("Q\n");
        }
        if has_scale {
            self.stream.push_str("Q\n");
        }

        // Cadrat-level shading overlay
        if let ViewElement::Cadrat { shading, .. } = &view.element {
            if *shading != 0 {
                self.draw_quadrant_shading(view.width, view.height, *shading);
            }
        }

        // Underline red ink option
        if red && self.style.painting.underline_red && matches!(view.element, ViewElement::Cadrat { .. })
        {
            let y = view.height + self.style.geometry.small_skip * 0.5;
            let _ = writeln!(
                self.stream,
                "0.8 0 0 RG {} w 0 {} m {} {} l S",
                pdf_num(self.style.geometry.thin_line_width),
                pdf_num(y),
                pdf_num(view.width),
                pdf_num(y)
            );
        }
    }

    fn draw_hieroglyph(&mut self, h: &Hieroglyph, view: &MDCView, red: bool, _in_cartouche: bool) {
        let code = h.code.as_str();
        if code.starts_with('"') && code.ends_with('"') && code.len() >= 2 {
            let txt = &code[1..code.len() - 1];
            self.draw_text(
                txt,
                0.0,
                view.height * 0.8,
                self.style.small_text_font().size,
                red,
            );
            return;
        }
        match code {
            "." | ".." => return,
            "/" | "//" | "h/" | "v/" => {
                self.draw_shading_rect(Rect::new(0.0, 0.0, view.width, view.height));
                return;
            }
            "o" | "O" => {
                let cx = view.width * 0.5;
                let cy = view.height * 0.5;
                let r = view.width.min(view.height) * 0.42;
                let fill = code == "o";
                self.set_color(red);
                self.draw_circle(cx, cy, r, fill, self.style.geometry.thin_line_width);
                return;
            }
            _ if is_special_symbol(code) => {
                self.set_color(red);
                let lw = self.style.geometry.thin_line_width;
                let _ = writeln!(
                    self.stream,
                    "{} w {} 0 m {} {} l S",
                    pdf_num(lw),
                    pdf_num(view.width * 0.5),
                    pdf_num(view.width * 0.5),
                    pdf_num(view.height)
                );
                return;
            }
            _ => {}
        }

        if let Some(shape) = self.drawer.get_shape(code) {
            let mut segs = parse_path(&shape.d);
            if h.modifiers.angle != 0 {
                segs = transform_path(&segs, rotation(h.modifiers.angle as f64));
                let b = path_bounds(&segs);
                segs = transform_path(&segs, [1.0, 0.0, 0.0, 1.0, -b.min_x(), -b.min_y()]);
            }
            let reversed = h.modifiers.reversed != (view.direction == TextDirection::RightToLeft);
            let sx = self.base_scale * view.x_scale;
            let sy = self.base_scale * view.y_scale;
            self.stream.push_str("q\n");
            if reversed {
                let _ = writeln!(self.stream, "-1 0 0 1 {} 0 cm", pdf_num(view.width));
            }
            let _ = writeln!(self.stream, "{} 0 0 {} 0 0 cm", pdf_num(sx), pdf_num(sy));
            self.set_color(red);
            write_pdf_path(self.stream, &segs);
            if shape.even_odd.unwrap_or(false) {
                self.stream.push_str("f*\n");
            } else {
                self.stream.push_str("f\n");
            }
            self.stream.push_str("Q\n");
        } else {
            self.draw_text(
                code,
                0.0,
                view.height * 0.8,
                self.style.small_text_font().size,
                red,
            );
        }

        if h.modifiers.shading != 0 {
            self.draw_quadrant_shading(view.width, view.height, h.modifiers.shading);
        }
    }

    fn draw_cartouche_frame(
        &mut self,
        view: &MDCView,
        ctype: CartoucheType,
        start_part: u8,
        end_part: u8,
        red: bool,
    ) {
        self.set_color(red);
        let lw = self.style.geometry.cartouche_line_width;
        let pad = lw * 0.5;
        let w = (view.width - lw).max(1.0);
        let h = (view.height - lw).max(1.0);
        let _ = writeln!(self.stream, "{} w", pdf_num(lw));
        match ctype {
            CartoucheType::Cartouche | CartoucheType::CircularEnclosure => {
                let r = (h.min(w) * 0.45).max(1.0);
                self.draw_rounded_rect(pad, pad, w, h, r);
                // Knot bar at the end
                if end_part != 0 {
                    if view.orientation == Some(TextOrientation::Vertical) {
                        let _ = writeln!(
                            self.stream,
                            "0 {} m {} {} l S",
                            pdf_num(view.height - pad),
                            pdf_num(view.width),
                            pdf_num(view.height - pad)
                        );
                    } else {
                        let x = if view.direction == TextDirection::RightToLeft {
                            pad
                        } else {
                            view.width - pad
                        };
                        let _ = writeln!(
                            self.stream,
                            "{} 0 m {} {} l S",
                            pdf_num(x),
                            pdf_num(x),
                            pdf_num(view.height)
                        );
                    }
                }
            }
            CartoucheType::Serekh | CartoucheType::Hwt | CartoucheType::Castle => {
                let _ = writeln!(
                    self.stream,
                    "{} {} {} {} re S",
                    pdf_num(pad),
                    pdf_num(pad),
                    pdf_num(w),
                    pdf_num(h)
                );
                if ctype == CartoucheType::Serekh && (start_part != 0 || end_part != 0) {
                    let stripe_x = view.width * 0.8;
                    let _ = writeln!(
                        self.stream,
                        "{} {} m {} {} l S",
                        pdf_num(stripe_x),
                        pdf_num(pad),
                        pdf_num(stripe_x),
                        pdf_num(view.height - pad)
                    );
                }
            }
        }
    }

    fn draw_rounded_rect(&mut self, x: f64, y: f64, w: f64, h: f64, r: f64) {
        let r = r.min(w * 0.5).min(h * 0.5);
        let k = 0.552_284_75 * r;
        let x2 = x + w;
        let y2 = y + h;
        let _ = writeln!(
            self.stream,
            "{} {} m {} {} l {} {} {} {} {} {} c {} {} l {} {} {} {} {} {} c {} {} l {} {} {} {} {} {} c {} {} l {} {} {} {} {} {} c h S",
            pdf_num(x + r), pdf_num(y),
            pdf_num(x2 - r), pdf_num(y),
            pdf_num(x2 - r + k), pdf_num(y), pdf_num(x2), pdf_num(y + r - k), pdf_num(x2), pdf_num(y + r),
            pdf_num(x2), pdf_num(y2 - r),
            pdf_num(x2), pdf_num(y2 - r + k), pdf_num(x2 - r + k), pdf_num(y2), pdf_num(x2 - r), pdf_num(y2),
            pdf_num(x + r), pdf_num(y2),
            pdf_num(x + r - k), pdf_num(y2), pdf_num(x), pdf_num(y2 - r + k), pdf_num(x), pdf_num(y2 - r),
            pdf_num(x), pdf_num(y + r),
            pdf_num(x), pdf_num(y + r - k), pdf_num(x + r - k), pdf_num(y), pdf_num(x + r), pdf_num(y),
        );
    }

    fn draw_circle(&mut self, cx: f64, cy: f64, r: f64, fill: bool, lw: f64) {
        let k = 0.552_284_75 * r;
        let op = if fill { "f" } else { "S" };
        let _ = writeln!(
            self.stream,
            "{} w {} {} m {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c h {}",
            pdf_num(lw),
            pdf_num(cx + r), pdf_num(cy),
            pdf_num(cx + r), pdf_num(cy + k), pdf_num(cx + k), pdf_num(cy + r), pdf_num(cx), pdf_num(cy + r),
            pdf_num(cx - k), pdf_num(cy + r), pdf_num(cx - r), pdf_num(cy + k), pdf_num(cx - r), pdf_num(cy),
            pdf_num(cx - r), pdf_num(cy - k), pdf_num(cx - k), pdf_num(cy - r), pdf_num(cx), pdf_num(cy - r),
            pdf_num(cx + k), pdf_num(cy - r), pdf_num(cx + r), pdf_num(cy - k), pdf_num(cx + r), pdf_num(cy),
            op
        );
    }

    fn draw_philology_brackets(&mut self, view: &MDCView, kind: PhilologyKind, red: bool) {
        self.set_color(red);
        let bw = philology_width(kind);
        let lw = self.style.geometry.thin_line_width;
        let h = view.height;
        let w = view.width;
        let _ = writeln!(
            self.stream,
            "{} w {} 0 m 0 0 l 0 {} l {} {} l S",
            pdf_num(lw),
            pdf_num(bw),
            pdf_num(h),
            pdf_num(bw),
            pdf_num(h)
        );
        let _ = writeln!(
            self.stream,
            "{} 0 m {} 0 l {} {} l {} {} l S",
            pdf_num(w - bw),
            pdf_num(w),
            pdf_num(w),
            pdf_num(h),
            pdf_num(w - bw),
            pdf_num(h)
        );
    }

    fn draw_quadrant_shading(&mut self, w: f64, h: f64, mask: u8) {
        let hw = w * 0.5;
        let hh = h * 0.5;
        if mask & 1 != 0 {
            self.draw_shading_rect(Rect::new(0.0, 0.0, hw, hh));
        }
        if mask & 2 != 0 {
            self.draw_shading_rect(Rect::new(hw, 0.0, hw, hh));
        }
        if mask & 4 != 0 {
            self.draw_shading_rect(Rect::new(0.0, hh, hw, hh));
        }
        if mask & 8 != 0 {
            self.draw_shading_rect(Rect::new(hw, hh, hw, hh));
        }
    }

    fn draw_shading_rect(&mut self, r: Rect) {
        if self.style.painting.shading_style == ShadingMode::LineHatching {
            // Clip to rect and stroke 45-degree diagonal hatching lines
            let _ = writeln!(
                self.stream,
                "q {} {} {} {} re W n 0.45 0.45 0.45 RG 0.5 w",
                pdf_num(r.x),
                pdf_num(r.y),
                pdf_num(r.width),
                pdf_num(r.height)
            );
            let step = 3.0_f64;
            let span = r.width + r.height;
            let mut d = -r.height;
            while d <= span {
                let _ = writeln!(
                    self.stream,
                    "{} {} m {} {} l S",
                    pdf_num(r.x + d),
                    pdf_num(r.y + r.height),
                    pdf_num(r.x + d + r.height),
                    pdf_num(r.y)
                );
                d += step;
            }
            self.stream.push_str("Q\n");
        } else {
            let _ = writeln!(
                self.stream,
                "q 0.82 0.82 0.82 rg {} {} {} {} re f Q",
                pdf_num(r.x),
                pdf_num(r.y),
                pdf_num(r.width),
                pdf_num(r.height)
            );
        }
    }

    fn draw_text(&mut self, text: &str, x: f64, y: f64, size: f64, red: bool) {
        // Flip Y back locally so PDF text is upright
        self.stream.push_str("q\n");
        self.set_color(red);
        let _ = writeln!(
            self.stream,
            "1 0 0 -1 {} {} cm BT /F1 {} Tf ({}) Tj ET",
            pdf_num(x),
            pdf_num(y),
            pdf_num(size),
            escape_pdf_string(text)
        );
        self.stream.push_str("Q\n");
    }
}

/// Emits PDF path operators (`m`, `l`, `c`, `h`), elevating `QuadTo` to exact cubic Bezier.
fn write_pdf_path(out: &mut String, segs: &[PathSegment]) {
    let mut cx = 0.0_f64;
    let mut cy = 0.0_f64;
    for seg in segs {
        match *seg {
            PathSegment::MoveTo(x, y) => {
                let _ = writeln!(out, "{} {} m", pdf_num(x), pdf_num(y));
                cx = x;
                cy = y;
            }
            PathSegment::LineTo(x, y) => {
                let _ = writeln!(out, "{} {} l", pdf_num(x), pdf_num(y));
                cx = x;
                cy = y;
            }
            PathSegment::QuadTo(x1, y1, x2, y2) => {
                let c1x = cx + (2.0 / 3.0) * (x1 - cx);
                let c1y = cy + (2.0 / 3.0) * (y1 - cy);
                let c2x = x2 + (2.0 / 3.0) * (x1 - x2);
                let c2y = y2 + (2.0 / 3.0) * (y1 - y2);
                let _ = writeln!(
                    out,
                    "{} {} {} {} {} {} c",
                    pdf_num(c1x),
                    pdf_num(c1y),
                    pdf_num(c2x),
                    pdf_num(c2y),
                    pdf_num(x2),
                    pdf_num(y2)
                );
                cx = x2;
                cy = y2;
            }
            PathSegment::CubicTo(x1, y1, x2, y2, x3, y3) => {
                let _ = writeln!(
                    out,
                    "{} {} {} {} {} {} c",
                    pdf_num(x1),
                    pdf_num(y1),
                    pdf_num(x2),
                    pdf_num(y2),
                    pdf_num(x3),
                    pdf_num(y3)
                );
                cx = x3;
                cy = y3;
            }
            PathSegment::Close => {
                out.push_str("h\n");
            }
        }
    }
}

fn pdf_num(n: f64) -> String {
    if !n.is_finite() || n.abs() < 1e-6 {
        return "0".to_string();
    }
    let s = format!("{:.3}", n);
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" || trimmed.is_empty() {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

fn escape_pdf_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\n' | '\r' => out.push(' '),
            c if (c as u32) < 128 => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

/// Packages content stream into a complete 6-object PDF 1.4 binary with exact xref offsets.
fn assemble_pdf(
    page_w: f64,
    page_h: f64,
    content_stream: &str,
    title: &str,
    mdc_source: &str,
) -> Vec<u8> {
    let mut buf: Vec<u8> = Vec::with_capacity(content_stream.len() + 1024);
    buf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let mut offsets: Vec<usize> = Vec::with_capacity(6);

    // 1: Catalog
    offsets.push(buf.len());
    buf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

    // 2: Pages
    offsets.push(buf.len());
    buf.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");

    // 3: Page
    offsets.push(buf.len());
    let page_obj = format!(
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>\nendobj\n",
        pdf_num(page_w),
        pdf_num(page_h)
    );
    buf.extend_from_slice(page_obj.as_bytes());

    // 4: Standard Type1 Font
    offsets.push(buf.len());
    buf.extend_from_slice(
        b"4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n",
    );

    // 5: Content stream
    offsets.push(buf.len());
    let stream_header = format!("5 0 obj\n<< /Length {} >>\nstream\n", content_stream.len());
    buf.extend_from_slice(stream_header.as_bytes());
    buf.extend_from_slice(content_stream.as_bytes());
    buf.extend_from_slice(b"endstream\nendobj\n");

    // 6: Document Info dictionary with JSesh MdC metadata
    offsets.push(buf.len());
    let info_obj = format!(
        "6 0 obj\n<< /Title ({}) /Creator (JSesh Rust/Tauri) /Keywords ({}) >>\nendobj\n",
        escape_pdf_string(title),
        escape_pdf_string(mdc_source)
    );
    buf.extend_from_slice(info_obj.as_bytes());

    let xref_offset = buf.len();
    let xref_header = format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
    buf.extend_from_slice(xref_header.as_bytes());
    for off in &offsets {
        let entry = format!("{:010} 00000 n \n", off);
        buf.extend_from_slice(entry.as_bytes());
    }

    let trailer = format!(
        "trailer\n<< /Size {} /Root 1 0 R /Info 6 0 R >>\nstartxref\n{}\n%%EOF\n",
        offsets.len() + 1,
        xref_offset
    );
    buf.extend_from_slice(trailer.as_bytes());
    buf
}
