/// Rendering (Phase 4 minimal): HieroglyphicText -> SVG string.
///
/// Not a full JSesh layout engine. Provides a basic flow layout with
/// hieroglyph cells, line/page breaks, cartouche framing, cadrat grouping.
/// Real glyph shapes require a GlyphProvider (JS port already renders those);
/// here we emit structured SVG + codes for Rust-side rendering.
use crate::model::*;

const CELL: f32 = 40.0;
const PADDING: f32 = 10.0;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Render a hieroglyphic text to an SVG string (basic layout).
pub fn render_to_svg(text: &HieroglyphicText) -> String {
    let mut body = String::new();
    let mut x = PADDING;
    let mut y = PADDING;
    let mut max_w = CELL;
    let line_height = CELL;

    render_items(
        &text.top_items,
        &mut body,
        &mut x,
        &mut y,
        PADDING,
        line_height,
        &mut max_w,
    );

    let width = (max_w + PADDING).max(100.0);
    let height = (y + line_height + PADDING).max(100.0);

    let mut svg = String::new();
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">",
        width, height, width, height
    ));
    svg.push_str(&format!(
        "<rect width=\"{}\" height=\"{}\" fill=\"#fafafa\" stroke=\"#ccc\" stroke-width=\"1\"/>",
        width, height
    ));
    svg.push_str(&body);
    svg.push_str("</svg>");
    svg
}

fn render_items(
    items: &[TopItem],
    out: &mut String,
    x: &mut f32,
    y: &mut f32,
    left: f32,
    line_height: f32,
    max_w: &mut f32,
) {
    for item in items {
        match item {
            TopItem::Hieroglyph(h) => {
                render_glyph(h, out, *x, *y);
                *x += CELL;
                if *x > *max_w {
                    *max_w = *x;
                }
            }
            TopItem::LineBreak(_) => {
                *x = left;
                *y += line_height;
            }
            TopItem::PageBreak(_) => {
                *x = left;
                *y += line_height * 2.0;
            }
            TopItem::Cartouche(c) => {
                let inner_w = estimate_width(&c.text.top_items);
                let cx = *x;
                let cy = *y;
                let mut inner_body = String::new();
                let mut ix = cx + 6.0;
                let mut iy = cy + 6.0;
                let mut imax = cx + inner_w;
                render_items(
                    &c.text.top_items,
                    &mut inner_body,
                    &mut ix,
                    &mut iy,
                    cx + 6.0,
                    line_height - 8.0,
                    &mut imax,
                );
                let w = (imax - cx).max(CELL) + 12.0;
                let h = line_height;
                out.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"none\" stroke=\"#7a4a12\" stroke-width=\"1.5\"/>",
                    cx, cy, w, h, h / 2.0
                ));
                out.push_str(&inner_body);
                *x += w + 4.0;
                if *x > *max_w {
                    *max_w = *x;
                }
            }
            TopItem::Cadrat(c) => {
                let inner_w = estimate_width(&c.children);
                let mut inner_body = String::new();
                let mut ix = *x + 2.0;
                let mut iy = *y + 2.0;
                let mut imax = *x + inner_w;
                render_items(
                    &c.children,
                    &mut inner_body,
                    &mut ix,
                    &mut iy,
                    *x + 2.0,
                    line_height / 2.0,
                    &mut imax,
                );
                out.push_str(&inner_body);
                *x += inner_w.max(CELL * 0.5);
                if *x > *max_w {
                    *max_w = *x;
                }
            }
            TopItem::AlphabeticText(t) => {
                out.push_str(&format!(
                    "<text x=\"{}\" y=\"{}\" font-family=\"serif\" font-size=\"16\" dominant-baseline=\"middle\">{}</text>",
                    *x + 4.0, *y + CELL / 2.0, esc(&t.text)
                ));
                *x += (t.text.len() as f32 * 8.0).max(20.0);
                if *x > *max_w {
                    *max_w = *x;
                }
            }
            TopItem::Zone(z) => {
                let inner_w = estimate_width(&z.content.items);
                let mut inner_body = String::new();
                let mut ix = *x + 4.0;
                let mut iy = *y + 4.0;
                let mut imax = *x + inner_w;
                render_items(
                    &z.content.items,
                    &mut inner_body,
                    &mut ix,
                    &mut iy,
                    *x + 4.0,
                    line_height - 8.0,
                    &mut imax,
                );
                let w = (imax - *x).max(CELL) + 8.0;
                out.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"#5a6b8c\" stroke-dasharray=\"3 2\"/>",
                    *x, *y, w, line_height
                ));
                out.push_str(&inner_body);
                *x += w + 4.0;
                if *x > *max_w {
                    *max_w = *x;
                }
            }
            TopItem::HRule(_) => {
                out.push_str(&format!(
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#333\"/>",
                    *x,
                    *y + CELL / 2.0,
                    *x + CELL,
                    *y + CELL / 2.0
                ));
                *x += CELL;
            }
            _ => { /* skip others for minimal renderer */ }
        }
    }
}

fn render_glyph(h: &Hieroglyph, out: &mut String, x: f32, y: f32) {
    let (fill, stroke) = match h.sub_type {
        HieroglyphSubType::Determinative => ("#e8f5e9", "#6aa26a"),
        HieroglyphSubType::Phonetic => ("#e3f2fd", "#6a8fc2"),
        _ => ("#fff8e1", "#999"),
    };
    let code = esc(&h.sign_code.code);
    out.push_str(&format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"3\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
        x, y, CELL - 2.0, CELL - 2.0, fill, stroke
    ));
    out.push_str(&format!(
        "<text x=\"{}\" y=\"{}\" font-size=\"10\" font-family=\"monospace\" text-anchor=\"middle\" dominant-baseline=\"middle\" fill=\"#333\">{}</text>",
        x + CELL / 2.0, y + CELL / 2.0, code
    ));
    if !h.modifiers.is_empty() {
        out.push_str(&format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"3\" fill=\"#d33\"/>",
            x + CELL - 6.0,
            y + 6.0
        ));
    }
}

fn estimate_width(items: &[TopItem]) -> f32 {
    let mut w = CELL;
    for item in items {
        match item {
            TopItem::Hieroglyph(_) => w += CELL,
            TopItem::AlphabeticText(t) => w += (t.text.len() as f32 * 8.0).max(20.0),
            TopItem::Cartouche(c) => w += estimate_width(&c.text.top_items) + 12.0,
            TopItem::Cadrat(c) => w += estimate_width(&c.children).max(CELL * 0.5),
            _ => {}
        }
    }
    w
}
