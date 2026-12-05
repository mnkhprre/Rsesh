//! Pure-Rust supersampled anti-aliased PNG rasterizer for `MDCView`.
//!
//! Renders vector hieroglyph outlines, cartouches, horizontal rules, and shading
//! onto an RGBA framebuffer using 4×4 subpixel scanline anti-aliasing, then
//! encodes a standards-compliant PNG (RFC 2083 + RFC 1950/1951 zlib + IEEE CRC32)
//! with zero external C or image crate dependencies.

use crate::mdc::symbols::CartoucheType;
use crate::model::{Hieroglyph, TopItemState};
use crate::render::glyphs::{is_special_symbol, HieroglyphDrawer};
use crate::render::insert::shape_mask::flatten_path;
use crate::render::path::{
    concatenate, parse_path, path_bounds, rotation, scaling, transform_path, translation, Matrix,
    PathSegment, IDENTITY,
};
use crate::render::style::JSeshStyle;
use crate::render::view::{MDCView, TextDirection, TextOrientation, ViewElement};

const SUBPIXEL: usize = 4;

#[derive(Debug, Clone)]
pub struct PngExportOptions {
    /// Pixel scale multiplier (e.g. `3.0` ≈ 216 DPI).
    pub scale: f64,
    /// Fill opaque white background (false = transparent PNG).
    pub opaque_background: bool,
}

impl Default for PngExportOptions {
    fn default() -> Self {
        Self {
            scale: 3.0,
            opaque_background: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RenderedPng {
    pub bytes: Vec<u8>,
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Rasterizes a laid-out `MDCView` into an anti-aliased RGBA PNG byte buffer.
pub fn draw_png(
    view: &MDCView,
    style: &JSeshStyle,
    drawer: &HieroglyphDrawer<'_>,
    opts: &PngExportOptions,
) -> RenderedPng {
    let scale = if opts.scale > 0.0 { opts.scale } else { 2.0 };
    let width = ((view.width * scale).ceil().max(1.0) as u32).min(4096);
    let height = ((view.height * scale).ceil().max(1.0) as u32).min(4096);

    let mut canvas = Canvas::new(width as usize, height as usize, opts.opaque_background);
    let mut ctx = PngContext {
        style,
        drawer,
        base_scale: drawer.scale_from_font_to_style(style),
        canvas: &mut canvas,
    };
    ctx.draw_view(view, scaling(scale, scale), TopItemState::default());

    let bytes = encode_png_rgba(width, height, &canvas.pixels);
    RenderedPng {
        bytes,
        rgba: canvas.pixels,
        width,
        height,
    }
}

struct PngContext<'a> {
    style: &'a JSeshStyle,
    drawer: &'a HieroglyphDrawer<'a>,
    base_scale: f64,
    canvas: &'a mut Canvas,
}

impl<'a> PngContext<'a> {
    fn draw_view(&mut self, view: &MDCView, to_px: Matrix, inherited: TopItemState) {
        let mut state = view.state.unwrap_or(inherited);
        if let ViewElement::Cadrat { state: cs, .. } = &view.element {
            state = *cs;
        }
        let color = if state.red {
            [204, 0, 0, 255]
        } else {
            [18, 18, 18, 255]
        };

        match &view.element {
            ViewElement::Hieroglyph(h) => {
                self.draw_hieroglyph(h, view, to_px, color);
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
                self.canvas.fill_rect_transformed(
                    x1,
                    y - lw * 0.5,
                    (x2 - x1).max(0.0),
                    lw,
                    to_px,
                    color,
                );
                return;
            }
            ViewElement::Cartouche {
                cartouche_type,
                end_part,
                ..
            } => {
                self.draw_cartouche_outline(view, *cartouche_type, *end_part, to_px, color);
            }
            ViewElement::Zone { parameters } => {
                let has_frame = parameters
                    .options
                    .get("frame")
                    .map(|s| s == "yes" || s == "true" || s == "1")
                    .unwrap_or(false);
                if has_frame {
                    let lw = self.style.geometry.thin_line_width;
                    self.stroke_rect_border(0.0, 0.0, view.width, view.height, lw, to_px, color);
                }
            }
            _ => {}
        }

        let inner = concatenate(to_px, scaling(view.x_scale, view.y_scale));
        for i in 0..view.sub_views.len() {
            let b = view.get_sub_view_bounds(i);
            let child_m = concatenate(inner, translation(b.min_x(), b.min_y()));
            self.draw_view(&view.sub_views[i], child_m, state);
        }

        if let ViewElement::Cadrat { shading, .. } = &view.element {
            if *shading != 0 {
                self.draw_quadrant_shading(view.width, view.height, *shading, to_px);
            }
        }
    }

    fn draw_hieroglyph(&mut self, h: &Hieroglyph, view: &MDCView, to_px: Matrix, color: [u8; 4]) {
        let code = h.code.as_str();
        match code {
            "." | ".." => return,
            "/" | "//" | "h/" | "v/" => {
                self.canvas.fill_rect_transformed(
                    0.0,
                    0.0,
                    view.width,
                    view.height,
                    to_px,
                    [160, 160, 160, 96],
                );
                return;
            }
            _ if code.starts_with('"') || is_special_symbol(code) => {
                let lw = self.style.geometry.thin_line_width;
                self.canvas.fill_rect_transformed(
                    view.width * 0.5 - lw * 0.5,
                    0.0,
                    lw,
                    view.height,
                    to_px,
                    color,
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
                segs = transform_path(&segs, translation(-b.min_x(), -b.min_y()));
            }
            let reversed = h.modifiers.reversed != (view.direction == TextDirection::RightToLeft);
            let mirror: Matrix = [-1.0, 0.0, 0.0, 1.0, view.width, 0.0];
            let glyph_m = concatenate(
                concatenate(
                    if reversed { mirror } else { IDENTITY },
                    scaling(self.base_scale, self.base_scale),
                ),
                scaling(view.x_scale, view.y_scale),
            );
            let full_m = concatenate(to_px, glyph_m);
            self.canvas
                .fill_path(&segs, full_m, shape.even_odd.unwrap_or(false), color);
        }

        if h.modifiers.shading != 0 {
            self.draw_quadrant_shading(view.width, view.height, h.modifiers.shading, to_px);
        }
    }

    fn draw_cartouche_outline(
        &mut self,
        view: &MDCView,
        _ctype: CartoucheType,
        end_part: u8,
        to_px: Matrix,
        color: [u8; 4],
    ) {
        let lw = self.style.geometry.cartouche_line_width;
        self.stroke_rect_border(0.0, 0.0, view.width, view.height, lw, to_px, color);
        if end_part != 0 {
            if view.orientation == Some(TextOrientation::Vertical) {
                self.canvas.fill_rect_transformed(
                    0.0,
                    (view.height - lw).max(0.0),
                    view.width,
                    lw,
                    to_px,
                    color,
                );
            } else {
                let x = if view.direction == TextDirection::RightToLeft {
                    0.0
                } else {
                    (view.width - lw).max(0.0)
                };
                self.canvas
                    .fill_rect_transformed(x, 0.0, lw, view.height, to_px, color);
            }
        }
    }

    fn stroke_rect_border(
        &mut self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        lw: f64,
        to_px: Matrix,
        color: [u8; 4],
    ) {
        self.canvas
            .fill_rect_transformed(x, y, w, lw, to_px, color);
        self.canvas
            .fill_rect_transformed(x, (y + h - lw).max(y), w, lw, to_px, color);
        self.canvas
            .fill_rect_transformed(x, y, lw, h, to_px, color);
        self.canvas
            .fill_rect_transformed((x + w - lw).max(x), y, lw, h, to_px, color);
    }

    fn draw_quadrant_shading(&mut self, w: f64, h: f64, mask: u8, to_px: Matrix) {
        let shade = [160, 160, 160, 92];
        let hw = w * 0.5;
        let hh = h * 0.5;
        if mask & 1 != 0 {
            self.canvas.fill_rect_transformed(0.0, 0.0, hw, hh, to_px, shade);
        }
        if mask & 2 != 0 {
            self.canvas.fill_rect_transformed(hw, 0.0, hw, hh, to_px, shade);
        }
        if mask & 4 != 0 {
            self.canvas.fill_rect_transformed(0.0, hh, hw, hh, to_px, shade);
        }
        if mask & 8 != 0 {
            self.canvas.fill_rect_transformed(hw, hh, hw, hh, to_px, shade);
        }
    }
}

struct Canvas {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

impl Canvas {
    fn new(width: usize, height: usize, opaque_white: bool) -> Self {
        let mut pixels = vec![0u8; width * height * 4];
        if opaque_white {
            pixels.fill(255);
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    fn fill_rect_transformed(
        &mut self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        m: Matrix,
        color: [u8; 4],
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let segs = [
            PathSegment::MoveTo(x, y),
            PathSegment::LineTo(x + w, y),
            PathSegment::LineTo(x + w, y + h),
            PathSegment::LineTo(x, y + h),
            PathSegment::Close,
        ];
        self.fill_path(&segs, m, false, color);
    }

    /// 4×4 supersampled scanline rasterizer for arbitrary Bezier paths.
    fn fill_path(&mut self, path: &[PathSegment], m: Matrix, even_odd: bool, color: [u8; 4]) {
        let edges = flatten_path(path, m, 0.25);
        let edge_count = edges.len() / 4;
        if edge_count == 0 {
            return;
        }

        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let mut i = 0;
        while i + 3 < edges.len() {
            min_y = min_y.min(edges[i + 1]).min(edges[i + 3]);
            max_y = max_y.max(edges[i + 1]).max(edges[i + 3]);
            i += 4;
        }

        let row_start = (min_y.floor() as isize).max(0) as usize;
        let row_end = ((max_y.ceil() as isize).min(self.height as isize)).max(0) as usize;
        if row_start >= row_end {
            return;
        }

        let mut xs = vec![0.0_f64; edge_count];
        let mut dirs = vec![0_i8; edge_count];
        let mut coverage = vec![0u8; self.width];

        for py in row_start..row_end {
            coverage.fill(0);
            for sy in 0..SUBPIXEL {
                let y = (py as f64) + ((sy as f64) + 0.5) / (SUBPIXEL as f64);
                let n = scan_crossings(&edges, y, &mut xs, &mut dirs);
                if n < 2 {
                    continue;
                }
                let mut winding: i32 = 0;
                for k in 0..(n - 1) {
                    if even_odd {
                        winding = if winding == 0 { 1 } else { 0 };
                    } else {
                        winding += dirs[k] as i32;
                    }
                    if winding != 0 {
                        let x0 = xs[k];
                        let x1 = xs[k + 1];
                        let c0 = (x0.floor() as isize).max(0) as usize;
                        let c1 = ((x1.ceil() as isize).min(self.width as isize)).max(0) as usize;
                        for px in c0..c1 {
                            for sx in 0..SUBPIXEL {
                                let sample_x =
                                    (px as f64) + ((sx as f64) + 0.5) / (SUBPIXEL as f64);
                                if sample_x >= x0 && sample_x < x1 {
                                    coverage[px] = coverage[px].saturating_add(1);
                                }
                            }
                        }
                    }
                }
            }

            let row_offset = py * self.width * 4;
            for (px, &cov) in coverage.iter().enumerate() {
                if cov == 0 {
                    continue;
                }
                let src_a = ((cov as f64) / ((SUBPIXEL * SUBPIXEL) as f64))
                    * ((color[3] as f64) / 255.0);
                let idx = row_offset + px * 4;
                let dst_a = (self.pixels[idx + 3] as f64) / 255.0;
                let out_a = src_a + dst_a * (1.0 - src_a);
                if out_a > 1e-6 {
                    for ch in 0..3 {
                        let s = color[ch] as f64;
                        let d = self.pixels[idx + ch] as f64;
                        let blended = (s * src_a + d * dst_a * (1.0 - src_a)) / out_a;
                        self.pixels[idx + ch] = blended.round().clamp(0.0, 255.0) as u8;
                    }
                    self.pixels[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

fn scan_crossings(edges: &[f64], y: f64, xs: &mut [f64], dirs: &mut [i8]) -> usize {
    let mut n = 0usize;
    let mut e = 0usize;
    while e + 3 < edges.len() {
        let x0 = edges[e];
        let y0 = edges[e + 1];
        let x1 = edges[e + 2];
        let y1 = edges[e + 3];
        e += 4;
        if y0 == y1 {
            continue;
        }
        let dir: i8 = if y1 > y0 { 1 } else { -1 };
        let low = y0.min(y1);
        let high = y0.max(y1);
        if y < low || y >= high {
            continue;
        }
        let x = x0 + ((y - y0) * (x1 - x0)) / (y1 - y0);
        let mut i = n;
        n += 1;
        while i > 0 && xs[i - 1] > x {
            xs[i] = xs[i - 1];
            dirs[i] = dirs[i - 1];
            i -= 1;
        }
        xs[i] = x;
        dirs[i] = dir;
    }
    n
}

// ---------------------------------------------------------------------------
// Minimal RFC 2083 PNG + RFC 1950/1951 Stored-DEFLATE encoder
// ---------------------------------------------------------------------------

fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let stride = (width as usize) * 4;
    let mut raw = Vec::with_capacity((stride + 1) * (height as usize));
    for y in 0..(height as usize) {
        raw.push(0); // PNG filter type 0 (None)
        raw.extend_from_slice(&rgba[y * stride..(y + 1) * stride]);
    }

    let zlib_data = wrap_zlib_stored(&raw);

    let mut out = Vec::with_capacity(zlib_data.len() + 64);
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // color type RGBA
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    write_png_chunk(&mut out, *b"IHDR", &ihdr);
    write_png_chunk(&mut out, *b"IDAT", &zlib_data);
    write_png_chunk(&mut out, *b"IEND", &[]);
    out
}

fn wrap_zlib_stored(data: &[u8]) -> Vec<u8> {
    let max_block = 65535usize;
    let block_count = data.len().div_ceil(max_block).max(1);
    let mut out = Vec::with_capacity(data.len() + block_count * 5 + 6);
    // Zlib header: CMF=0x78 (DEFLATE, 32K window), FLG=0x01 (check bits)
    out.push(0x78);
    out.push(0x01);

    let mut pos = 0usize;
    loop {
        let remaining = data.len() - pos;
        let len = remaining.min(max_block);
        let is_final = pos + len >= data.len();
        out.push(if is_final { 0x01 } else { 0x00 });
        let len16 = len as u16;
        let nlen16 = !len16;
        out.extend_from_slice(&len16.to_le_bytes());
        out.extend_from_slice(&nlen16.to_le_bytes());
        out.extend_from_slice(&data[pos..pos + len]);
        pos += len;
        if is_final {
            break;
        }
    }

    let adler = adler32(data);
    out.extend_from_slice(&adler.to_be_bytes());
    out
}

fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + byte as u32) % MOD_ADLER;
        b = (b + a) % MOD_ADLER;
    }
    (b << 16) | a
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: [u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&chunk_type);
    out.extend_from_slice(data);
    let crc = crc32_chunk(&chunk_type, data);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn crc32_chunk(chunk_type: &[u8; 4], data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in chunk_type.iter().chain(data.iter()) {
        crc ^= b as u32;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}
