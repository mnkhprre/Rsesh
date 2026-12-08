//! Port of `jseshJsExport`'s `ExportGlyphData`: writes the glyph index,
//! per-glyph SVG-path JSON files, and copies the transliteration font.
//!
//! The output mirrors the Java exporter: `glyph-index.json` (sizes + ligature
//! zones + canonical map + predefined ligatures) and `glyphs/<name>.json`
//! (SVG path + fill rule).

use crate::glyphs::{HorizontalGravity, LigatureZone, VerticalGravity};
use crate::render::path::{path_bounds, scaling, transform_path, PathSegment};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub const INDEX_DECIMALS: i32 = 4;
pub const PATH_DECIMALS: i32 = 3;

#[derive(Debug)]
pub enum GlyphExportError {
    Io(std::io::Error),
    Json(serde_json::Error),
    Message(String),
}
impl std::fmt::Display for GlyphExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Json(e) => write!(f, "{e}"),
            Self::Message(e) => f.write_str(e),
        }
    }
}
impl std::error::Error for GlyphExportError {}
impl From<std::io::Error> for GlyphExportError {
    fn from(v: std::io::Error) -> Self {
        Self::Io(v)
    }
}
impl From<serde_json::Error> for GlyphExportError {
    fn from(v: serde_json::Error) -> Self {
        Self::Json(v)
    }
}
impl From<String> for GlyphExportError {
    fn from(v: String) -> Self {
        Self::Message(v)
    }
}

#[derive(Debug, Clone)]
pub struct GlyphExportConfig {
    /// Directory containing the JSesh SVG glyph sources (`A1.svg`, ...).
    pub jsesh_svg_dir: PathBuf,
    /// Directory containing Gnutrace `.bzr` font files.
    pub gnutrace_bzr_dir: PathBuf,
    /// `CharisSIL-R.woff` to copy into `fonts/`.
    pub charis_woff: PathBuf,
    /// Output directory (writes `glyph-index.json`, `glyphs/`, `fonts/`).
    pub output_dir: PathBuf,
}

#[derive(Debug, Clone)]
pub struct GlyphExportResult {
    pub glyph_count: usize,
}

/// The file name (without extension) for a sign's shape.
///
/// Mirrors `ExportGlyphData.fileNameForCode`.
pub fn file_name_for_code(code: &str) -> String {
    let mut result = String::new();
    for c in code.chars() {
        if (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') {
            result.push(c);
        } else if c >= 'A' && c <= 'Z' {
            result.push('_');
            result.push(c.to_ascii_lowercase());
        } else {
            result.push('-');
            result.push_str(&format!("{:x}", c as u32));
            result.push('-');
        }
    }
    result
}

pub fn round_decimals(d: f64, decimals: i32) -> f64 {
    let factor = 10f64.powi(decimals);
    (d * factor).round() / factor
}

fn format_path_number(d: f64) -> String {
    let r = round_decimals(d, PATH_DECIMALS);
    if r == r.round() && r.abs() < 1e15 {
        // Match Java: Long.toString((long) r) when integer-valued.
        return format!("{}", r as i64);
    }
    let s = format!("{}", r);
    if s.contains('E') || s.contains('e') {
        // Match Java's BigDecimal(r).toPlainString() fallback.
        // Rust's default formatting won't produce 'E' for these ranges, but be safe.
        return format!("{r}");
    }
    s
}

fn round_index(d: f64) -> f64 {
    round_decimals(d, INDEX_DECIMALS)
}

/// Parsed source glyph (shape as originally stored, not normalized to origin).
#[derive(Debug, Clone)]
pub struct SourceGlyph {
    pub width: f64,
    pub height: f64,
    pub path_d: String,
    pub even_odd: bool,
    /// Segments in the original coordinate system, for zone computation.
    pub segments: Vec<PathSegment>,
}

pub fn parse_jsesh_svg_glyph(svg: &str) -> Result<SourceGlyph, String> {
    // Mirror Java SVGSignSource + ShapeChar:
    // - parse raw paths (no SVG transforms)
    // - fixShape(): translate to origin using flattened bounds (flatness 0.01)
    // - if height > 60: scaleToHeight(height/100) which also calls fixShape()
    // - Java stores geometry as float (GeneralPath/Path2D.Float), so round.
    let (segments, even_odd) = crate::sign_import::extract_svg_segments_raw(svg, false)?;
    let segments = round_f32_segments(segments);
    let mut segments = fix_shape(segments);
    let bounds = flattened_bounds(&segments, 0.01);
    if bounds.is_empty() {
        return Err("SVG contains no drawable geometry".to_string());
    }
    if bounds.height > 60.0 {
        let new_height = bounds.height / 100.0;
        let scale = (new_height / bounds.height) as f32 as f64;
        segments = crate::render::path::transform_path(
            &segments,
            crate::render::path::scaling(scale, scale),
        );
        segments = round_f32_segments(segments);
        segments = fix_shape(segments);
    }
    let bounds = flattened_bounds(&segments, 0.01);
    let path_d = svg_path_string(&segments);
    Ok(SourceGlyph {
        width: bounds.width,
        height: bounds.height,
        path_d,
        even_odd,
        segments,
    })
}

fn round_f32_segments(segments: Vec<PathSegment>) -> Vec<PathSegment> {
    fn f(v: f64) -> f64 { (v as f32) as f64 }
    segments
        .into_iter()
        .map(|s| match s {
            PathSegment::M(x, y) => PathSegment::M(f(x), f(y)),
            PathSegment::L(x, y) => PathSegment::L(f(x), f(y)),
            PathSegment::Q(x1, y1, x, y) => PathSegment::Q(f(x1), f(y1), f(x), f(y)),
            PathSegment::C(x1, y1, x2, y2, x, y) => {
                PathSegment::C(f(x1), f(y1), f(x2), f(y2), f(x), f(y))
            }
            PathSegment::Z => PathSegment::Z,
        })
        .collect()
}

/// Like ShapeChar.fixShape(): translate so minX/minY become 0.
fn fix_shape(segments: Vec<PathSegment>) -> Vec<PathSegment> {
    let bounds = flattened_bounds(&segments, 0.01);
    if bounds.is_empty() {
        return segments;
    }
    round_f32_segments(crate::render::path::transform_path(
        &segments,
        crate::render::path::translation(-bounds.min_x(), -bounds.min_y()),
    ))
}

/// Bounds of a path after flattening curves with the given tolerance, like
/// Java's `Path2D.getPathIterator(null, flatness).getBounds2D()`.
fn flattened_bounds(segments: &[PathSegment], flatness: f64) -> crate::render::view::Rect {
    let polys = flatten_segments(segments, flatness);
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for contour in polys {
        for p in contour {
            if p.x < min_x { min_x = p.x; }
            if p.y < min_y { min_y = p.y; }
            if p.x > max_x { max_x = p.x; }
            if p.y > max_y { max_y = p.y; }
        }
    }
    if min_x.is_infinite() {
        crate::render::view::Rect::default()
    } else {
        crate::render::view::Rect::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }
}

fn svg_path_string(segments: &[PathSegment]) -> String {
    let mut out = String::new();
    for seg in segments {
        match *seg {
            PathSegment::M(x, y) => append_cmd(&mut out, 'M', &[x, y]),
            PathSegment::L(x, y) => append_cmd(&mut out, 'L', &[x, y]),
            PathSegment::Q(x1, y1, x, y) => append_cmd(&mut out, 'Q', &[x1, y1, x, y]),
            PathSegment::C(x1, y1, x2, y2, x, y) => {
                append_cmd(&mut out, 'C', &[x1, y1, x2, y2, x, y])
            }
            PathSegment::Z => out.push('Z'),
        }
    }
    out
}

fn append_cmd(out: &mut String, cmd: char, coords: &[f64]) {
    out.push(cmd);
    for (i, v) in coords.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(&format_path_number(*v));
    }
}

// ---------------------------------------------------------------------------
// Ligature zone computation (port of jsesh.glyphs.shape.LigatureZoneBuilder)
// ---------------------------------------------------------------------------

const MARGIN: f64 = 1.0;
const MAXHEIGHT: f64 = 18.0;

#[derive(Clone, Copy)]
struct Pt {
    x: f64,
    y: f64,
}

pub fn compute_ligature_zone(
    segments: &[PathSegment],
    bbox_h: f64,
    bbox_w: f64,
    index: usize,
    even_odd: bool,
) -> Option<LigatureZone> {
    let poly = flatten_segments(segments, 0.05);
    match index {
        0 => compute_first_area(&poly, bbox_w, bbox_h, even_odd),
        1 => compute_second_area(&poly, bbox_w, bbox_h, even_odd),
        2 => compute_third_area(&poly, bbox_w, bbox_h, even_odd),
        _ => None,
    }
}

fn compute_third_area(
    poly: &[Vec<Pt>],
    sign_w: f64,
    sign_h: f64,
    even_odd: bool,
) -> Option<LigatureZone> {
    let mut outer = Pt {
        x: sign_w / 2.0,
        y: sign_h,
    };
    let inner = Pt { x: sign_w, y: 0.0 };
    let t = find_best_zone_position(poly, outer, inner, -sign_w, sign_h, even_odd);
    if t > 0.2 {
        let p = compute_position(outer, inner, t);
        return Some(LigatureZone {
            x: 0.0,
            y: p.y,
            width: p.x,
            height: MAXHEIGHT - p.y + 1.0,
            horizontal_gravity: HorizontalGravity::Center,
            vertical_gravity: VerticalGravity::Bottom,
        });
    } else {
        outer.x = 0.0;
        let t = find_best_zone_position(poly, outer, inner, -sign_w, sign_h, even_odd);
        if t > 0.2 {
            let p = compute_position(outer, inner, t);
            // Match Java quirk: computes zones[2] then falls through to `zones[2] = null`.
            // (The Java source assigns, then unconditionally nulls it in this branch.)
            let _ = LigatureZone {
                x: 0.0,
                y: p.y,
                width: p.x,
                height: MAXHEIGHT - p.y + 1.0,
                horizontal_gravity: HorizontalGravity::Center,
                vertical_gravity: VerticalGravity::Bottom,
            };
        }
        return None;
    }
}

fn compute_first_area(
    poly: &[Vec<Pt>],
    sign_w: f64,
    sign_h: f64,
    even_odd: bool,
) -> Option<LigatureZone> {
    let y = 0.5 * sign_h;
    let mut height = sign_h / 3.0;
    let mut width = sign_w / 2.0;
    let outer = Pt { x: -width, y };
    let inner = Pt { x: 0.0, y };
    let mut t = find_best_zone_position(poly, outer, inner, width, height, even_odd);
    let mut zone = if t < 0.2 {
        height = sign_h / 4.0;
        width = sign_w / 4.0;
        t = find_best_zone_position(poly, outer, inner, width, height, even_odd);
        if t < 0.1 {
            None
        } else {
            let p = compute_position(outer, inner, t);
            Some(LigatureZone {
                x: p.x,
                y: p.y,
                width,
                height,
                horizontal_gravity: HorizontalGravity::Center,
                vertical_gravity: VerticalGravity::Center,
            })
        }
    } else {
        let p = compute_position(outer, inner, t);
        Some(LigatureZone {
            x: p.x,
            y: p.y,
            width,
            height,
            horizontal_gravity: HorizontalGravity::Center,
            vertical_gravity: VerticalGravity::Center,
        })
    };
    if let Some(z) = zone.as_mut() {
        z.horizontal_gravity = HorizontalGravity::End;
    }
    zone
}

fn compute_second_area(
    poly: &[Vec<Pt>],
    sign_w: f64,
    sign_h: f64,
    even_odd: bool,
) -> Option<LigatureZone> {
    let width = sign_w / 2.0;
    let mut height = sign_h / 2.5;
    let outer = Pt { x: sign_w, y: 0.0 };
    let inner = Pt {
        x: sign_w / 2.0,
        y: 0.0,
    };
    let mut t = find_best_zone_position(poly, outer, inner, width, height, even_odd);
    let mut zone = if t < 0.2 {
        height = sign_h / 3.0;
        t = find_best_zone_position(poly, outer, inner, width, height, even_odd);
        if t < 0.1 {
            None
        } else {
            let p = compute_position(outer, inner, t);
            Some(LigatureZone {
                x: p.x,
                y: p.y,
                width,
                height,
                horizontal_gravity: HorizontalGravity::Start,
                vertical_gravity: VerticalGravity::Top,
            })
        }
    } else {
        let p = compute_position(outer, inner, t);
        Some(LigatureZone {
            x: p.x,
            y: p.y,
            width,
            height,
            horizontal_gravity: HorizontalGravity::Start,
            vertical_gravity: VerticalGravity::Top,
        })
    };
    if let Some(z) = zone.as_mut() {
        z.horizontal_gravity = HorizontalGravity::Start;
        z.vertical_gravity = VerticalGravity::Top;
    }
    zone
}

fn compute_position(outer: Pt, inner: Pt, t: f64) -> Pt {
    Pt {
        x: outer.x + t * (inner.x - outer.x),
        y: outer.y + t * (inner.y - outer.y),
    }
}

fn find_best_zone_position(
    poly: &[Vec<Pt>],
    outer: Pt,
    inner: Pt,
    width: f64,
    height: f64,
    even_odd: bool,
) -> f64 {
    let mut inner_t = 1.0;
    let mut outer_t = 0.0;
    while f64::abs(inner_t - outer_t) > 0.01 {
        let middle_t = (inner_t + outer_t) / 2.0;
        let p = compute_position(outer, inner, middle_t);
        let mut minx = p.x - MARGIN;
        let mut miny = p.y - MARGIN;
        if width < 0.0 {
            minx += width;
        }
        if height < 0.0 {
            miny += height;
        }
        let rect = Rect {
            minx,
            miny,
            maxx: minx + width.abs() + 2.0 * MARGIN,
            maxy: miny + height.abs() + 2.0 * MARGIN,
        };
        if rect_intersects_shape(poly, rect, even_odd) {
            inner_t = middle_t;
        } else {
            outer_t = middle_t;
        }
    }
    outer_t
}

#[derive(Clone, Copy)]
struct Rect {
    minx: f64,
    miny: f64,
    maxx: f64,
    maxy: f64,
}

fn rect_intersects_shape(poly: &[Vec<Pt>], rect: Rect, even_odd: bool) -> bool {
    // 1) Any polygon edge intersects rect?
    for contour in poly {
        if contour.is_empty() {
            continue;
        }
        for i in 0..contour.len() {
            let a = contour[i];
            let b = contour[(i + 1) % contour.len()];
            if segment_intersects_rect(a, b, rect) {
                return true;
            }
        }
    }
    // 2) Any rect corner inside shape?
    let corners = [
        Pt {
            x: rect.minx,
            y: rect.miny,
        },
        Pt {
            x: rect.maxx,
            y: rect.miny,
        },
        Pt {
            x: rect.maxx,
            y: rect.maxy,
        },
        Pt {
            x: rect.minx,
            y: rect.maxy,
        },
    ];
    for c in corners {
        if point_in_shape(poly, c, even_odd) {
            return true;
        }
    }
    // 3) Any shape vertex inside rect? (covers shape fully inside rect)
    for contour in poly {
        for p in contour {
            if point_in_rect(*p, rect) {
                return true;
            }
        }
    }
    false
}

fn point_in_rect(p: Pt, r: Rect) -> bool {
    p.x >= r.minx && p.x <= r.maxx && p.y >= r.miny && p.y <= r.maxy
}

fn segment_intersects_rect(a: Pt, b: Pt, r: Rect) -> bool {
    // Liang-Barsky clip test
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let p = [-dx, dx, -dy, dy];
    let q = [a.x - r.minx, r.maxx - a.x, a.y - r.miny, r.maxy - a.y];
    let mut u1 = 0.0f64;
    let mut u2 = 1.0f64;
    for i in 0..4 {
        if p[i] == 0.0 {
            if q[i] < 0.0 {
                return false;
            }
        } else {
            let t = q[i] / p[i];
            if p[i] < 0.0 {
                if t > u2 {
                    return false;
                }
                if t > u1 {
                    u1 = t;
                }
            } else {
                if t < u1 {
                    return false;
                }
                if t < u2 {
                    u2 = t;
                }
            }
        }
    }
    u1 <= u2
}

fn point_in_shape(poly: &[Vec<Pt>], p: Pt, even_odd: bool) -> bool {
    if even_odd {
        let mut inside = false;
        for contour in poly {
            if point_in_contour_even_odd(contour, p) {
                inside = !inside;
            }
        }
        inside
    } else {
        let mut winding: i32 = 0;
        for contour in poly {
            winding += winding_number(contour, p);
        }
        winding != 0
    }
}

fn point_in_contour_even_odd(contour: &[Pt], p: Pt) -> bool {
    let mut inside = false;
    let n = contour.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let yi = contour[i].y;
        let yj = contour[j].y;
        let xi = contour[i].x;
        let xj = contour[j].x;
        if ((yi > p.y) != (yj > p.y)) && (p.x < (xj - xi) * (p.y - yi) / (yj - yi + 0.0) + xi) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn winding_number(contour: &[Pt], p: Pt) -> i32 {
    let mut wn: i32 = 0;
    let n = contour.len();
    if n < 3 {
        return 0;
    }
    for i in 0..n {
        let a = contour[i];
        let b = contour[(i + 1) % n];
        if a.y <= p.y {
            if b.y > p.y && is_left(a, b, p) > 0.0 {
                wn += 1;
            }
        } else if b.y <= p.y && is_left(a, b, p) < 0.0 {
            wn -= 1;
        }
    }
    wn
}

fn is_left(a: Pt, b: Pt, p: Pt) -> f64 {
    (b.x - a.x) * (p.y - a.y) - (p.x - a.x) * (b.y - a.y)
}

fn flatten_segments(segments: &[PathSegment], tolerance: f64) -> Vec<Vec<Pt>> {
    let mut contours: Vec<Vec<Pt>> = Vec::new();
    let mut cur: Vec<Pt> = Vec::new();
    let mut cx = 0.0;
    let mut cy = 0.0;
    let mut startx = 0.0;
    let mut starty = 0.0;
    for seg in segments {
        match *seg {
            PathSegment::M(x, y) => {
                if !cur.is_empty() {
                    contours.push(std::mem::take(&mut cur));
                }
                cur.push(Pt { x, y });
                cx = x;
                cy = y;
                startx = x;
                starty = y;
            }
            PathSegment::L(x, y) => {
                cur.push(Pt { x, y });
                cx = x;
                cy = y;
            }
            PathSegment::Q(x1, y1, x, y) => {
                flatten_quad(
                    &mut cur,
                    Pt { x: cx, y: cy },
                    Pt { x: x1, y: y1 },
                    Pt { x, y },
                    tolerance,
                );
                cx = x;
                cy = y;
            }
            PathSegment::C(x1, y1, x2, y2, x, y) => {
                flatten_cubic(
                    &mut cur,
                    Pt { x: cx, y: cy },
                    Pt { x: x1, y: y1 },
                    Pt { x: x2, y: y2 },
                    Pt { x, y },
                    tolerance,
                );
                cx = x;
                cy = y;
            }
            PathSegment::Z => {
                if !cur.is_empty() {
                    // close
                    if (cx - startx).abs() > 1e-9 || (cy - starty).abs() > 1e-9 {
                        cur.push(Pt {
                            x: startx,
                            y: starty,
                        });
                    }
                    contours.push(std::mem::take(&mut cur));
                }
                cx = startx;
                cy = starty;
            }
        }
    }
    if !cur.is_empty() {
        contours.push(cur);
    }
    contours
}

fn flatten_quad(out: &mut Vec<Pt>, p0: Pt, p1: Pt, p2: Pt, tol: f64) {
    // subdivide by midpoint deviation
    let mid = Pt {
        x: (p0.x + 2.0 * p1.x + p2.x) / 4.0,
        y: (p0.y + 2.0 * p1.y + p2.y) / 4.0,
    };
    let chord_mid = Pt {
        x: (p0.x + p2.x) / 2.0,
        y: (p0.y + p2.y) / 2.0,
    };
    let dx = mid.x - chord_mid.x;
    let dy = mid.y - chord_mid.y;
    if dx * dx + dy * dy <= tol * tol {
        out.push(p2);
        return;
    }
    let p01 = Pt {
        x: (p0.x + p1.x) / 2.0,
        y: (p0.y + p1.y) / 2.0,
    };
    let p12 = Pt {
        x: (p1.x + p2.x) / 2.0,
        y: (p1.y + p2.y) / 2.0,
    };
    let pm = Pt {
        x: (p01.x + p12.x) / 2.0,
        y: (p01.y + p12.y) / 2.0,
    };
    flatten_quad(out, p0, p01, pm, tol);
    flatten_quad(out, pm, p12, p2, tol);
}

fn flatten_cubic(out: &mut Vec<Pt>, p0: Pt, p1: Pt, p2: Pt, p3: Pt, tol: f64) {
    // flatness: max distance of control points from chord
    let ux = 3.0 * p1.x - 2.0 * p0.x - p3.x;
    let uy = 3.0 * p1.y - 2.0 * p0.y - p3.y;
    let vx = 3.0 * p2.x - 2.0 * p3.x - p0.x;
    let vy = 3.0 * p2.y - 2.0 * p3.y - p0.y;
    let mut d = ux * ux + uy * uy;
    let d2 = vx * vx + vy * vy;
    if d2 > d {
        d = d2;
    }
    if d <= 16.0 * tol * tol {
        out.push(p3);
        return;
    }
    // subdivide at t=0.5 (de Casteljau)
    let p01 = Pt {
        x: (p0.x + p1.x) / 2.0,
        y: (p0.y + p1.y) / 2.0,
    };
    let p12 = Pt {
        x: (p1.x + p2.x) / 2.0,
        y: (p1.y + p2.y) / 2.0,
    };
    let p23 = Pt {
        x: (p2.x + p3.x) / 2.0,
        y: (p2.y + p3.y) / 2.0,
    };
    let p012 = Pt {
        x: (p01.x + p12.x) / 2.0,
        y: (p01.y + p12.y) / 2.0,
    };
    let p123 = Pt {
        x: (p12.x + p23.x) / 2.0,
        y: (p12.y + p23.y) / 2.0,
    };
    let pm = Pt {
        x: (p012.x + p123.x) / 2.0,
        y: (p012.y + p123.y) / 2.0,
    };
    flatten_cubic(out, p0, p01, p012, pm, tol);
    flatten_cubic(out, pm, p123, p23, p3, tol);
}

// ---------------------------------------------------------------------------
// Index / export
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
struct GnutraceMappingEntry {
    code: String,
    font: String,
    char: u8,
}

pub fn export_glyph_data(
    config: &GlyphExportConfig,
) -> Result<GlyphExportResult, GlyphExportError> {
    let glyph_dir = config.output_dir.join("glyphs");
    std::fs::create_dir_all(&glyph_dir)?;

    let mut glyphs: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut shape_files: HashMap<String, (String, bool)> = HashMap::new(); // code -> (path_d, even_odd)

    // 1) JSesh SVG font (standard)
    load_jsesh_svg_dir(&config.jsesh_svg_dir, &mut glyphs, &mut shape_files)?;

    // 2) Gnutrace BZR fonts (only add codes not already present, like Java composite repo order)
    // Java uses buildAllEmbeddedFonts() = JSesh then Gnutrace. getCodes() iterates; but we keep
    // first shape encountered per canonical code. So JSesh wins.
    load_gnutrace(&config.gnutrace_bzr_dir, &mut glyphs, &mut shape_files)?;

    // Write shape files
    for (code, (d, even_odd)) in &shape_files {
        let mut obj = serde_json::Map::new();
        if *even_odd {
            obj.insert("evenOdd".to_owned(), serde_json::Value::Bool(true));
        }
        obj.insert("d".to_owned(), serde_json::Value::String(d.clone()));
        let file = glyph_dir.join(format!("{}.json", file_name_for_code(code)));
        std::fs::write(
            file,
            serde_json::to_string(&serde_json::Value::Object(obj))?,
        )?;
    }

    let canonical: serde_json::Value = serde_json::from_str(include_str!(
        "../resources/jsesh/signcodes/canonical-codes.json"
    ))?;
    let ligatures = read_ligatures()?;
    let a1 = glyphs.get("A1").cloned();

    // Sort glyphs by ManuelDeCodage.getCodeComparator() (Gardiner order).
    let mut glyph_entries: Vec<(String, serde_json::Value)> = glyphs.into_iter().collect();
    glyph_entries.sort_by(|(a, _), (b, _)| crate::signs::compare_mdc_codes(a, b));

    // Build JSON manually to preserve glyph key order (serde_json::Map is BTreeMap by default).
    let mut out = String::new();
    out.push_str("{\"format\":1,");
    out.push_str("\"a1\":");
    out.push_str(&serde_json::to_string(&a1)?);
    out.push_str(",\"canonical\":");
    out.push_str(&serde_json::to_string(&canonical)?);
    out.push_str(",\"ligatures\":");
    out.push_str(&serde_json::to_string(&ligatures)?);
    out.push_str(",\"glyphs\":{");
    for (i, (k, v)) in glyph_entries.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&serde_json::to_string(k)?);
        out.push(':');
        out.push_str(&serde_json::to_string(v)?);
    }
    out.push_str("}}");
    std::fs::write(config.output_dir.join("glyph-index.json"), out)?;

    // Copy font
    let fonts_dir = config.output_dir.join("fonts");
    std::fs::create_dir_all(&fonts_dir)?;
    if config.charis_woff.exists() {
        std::fs::copy(&config.charis_woff, fonts_dir.join("CharisSIL-R.woff"))?;
    }

    Ok(GlyphExportResult {
        glyph_count: glyph_entries.len(),
    })
}

fn load_jsesh_svg_dir(
    dir: &Path,
    glyphs: &mut BTreeMap<String, serde_json::Value>,
    shape_files: &mut HashMap<String, (String, bool)>,
) -> Result<(), GlyphExportError> {
    if !dir.exists() {
        return Ok(());
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("svg"))
                .unwrap_or(false)
        })
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let code = svg_file_name_to_code(name);
        if code.ends_with("_BOLD") {
            continue;
        }
        let canonical = canonical_code(&code);
        if glyphs.contains_key(&canonical) {
            continue;
        }
        let svg = std::fs::read_to_string(&path)?;
        let glyph = parse_jsesh_svg_glyph(&svg).map_err(|e| format!("{}: {e}", path.display()))?;
        let entry = make_index_entry(&glyph);
        glyphs.insert(canonical.clone(), entry);
        shape_files.insert(canonical, (glyph.path_d, glyph.even_odd));
    }
    Ok(())
}

fn load_gnutrace(
    bzr_dir: &Path,
    glyphs: &mut BTreeMap<String, serde_json::Value>,
    shape_files: &mut HashMap<String, (String, bool)>,
) -> Result<(), GlyphExportError> {
    let mapping: Vec<GnutraceMappingEntry> = serde_json::from_str(include_str!(
        "../resources/jsesh/glyphs/gnutrace-mapping.json"
    ))?;
    // Load each BZR font once
    let mut fonts: HashMap<String, HashMap<u8, crate::sign_import::BzrGlyph>> = HashMap::new();
    for entry in &mapping {
        if fonts.contains_key(&entry.font) {
            continue;
        }
        let path = bzr_dir.join(&entry.font);
        if !path.exists() {
            continue;
        }
        let bytes = std::fs::read(&path)?;
        let glyph_list = crate::sign_import::read_bzr_glyphs(&bytes)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let mut map = HashMap::new();
        for g in glyph_list {
            map.insert(g.char_code, g);
        }
        fonts.insert(entry.font.clone(), map);
    }
    for entry in &mapping {
        if entry.code.ends_with("_BOLD") {
            continue;
        }
        let canonical = canonical_code(&entry.code);
        if glyphs.contains_key(&canonical) {
            continue;
        }
        let Some(font) = fonts.get(&entry.font) else {
            continue;
        };
        let Some(g) = font.get(&entry.char) else {
            continue;
        };
        let d = svg_path_string(&g.segments);
        let glyph = SourceGlyph {
            width: g.width,
            height: g.height,
            path_d: d.clone(),
            even_odd: false,
            segments: g.segments.clone(),
        };
        let idx = make_index_entry(&glyph);
        glyphs.insert(canonical.clone(), idx);
        shape_files.insert(canonical, (d, false));
    }
    Ok(())
}

fn make_index_entry(glyph: &SourceGlyph) -> serde_json::Value {
    let mut entry = vec![
        serde_json::json!(round_index(glyph.width)),
        serde_json::json!(round_index(glyph.height)),
    ];
    let mut zones: Vec<serde_json::Value> = Vec::new();
    let mut has_zones = false;
    for i in 0..3 {
        if let Some(z) = compute_ligature_zone(
            &glyph.segments,
            glyph.height,
            glyph.width,
            i,
            glyph.even_odd,
        ) {
            let gravity = format!(
                "{}{}",
                gravity_h(z.horizontal_gravity),
                gravity_v(z.vertical_gravity)
            );
            zones.push(serde_json::json!([
                round_index(z.x),
                round_index(z.y),
                round_index(z.width),
                round_index(z.height),
                gravity
            ]));
            has_zones = true;
        } else {
            zones.push(serde_json::Value::Null);
        }
    }
    if has_zones {
        entry.push(serde_json::Value::Array(zones));
    }
    serde_json::Value::Array(entry)
}

fn gravity_h(g: HorizontalGravity) -> char {
    match g {
        HorizontalGravity::Start => 's',
        HorizontalGravity::Center => 'c',
        HorizontalGravity::End => 'e',
    }
}
fn gravity_v(g: VerticalGravity) -> char {
    match g {
        VerticalGravity::Top => 't',
        VerticalGravity::Center => 'c',
        VerticalGravity::Bottom => 'b',
    }
}

fn svg_file_name_to_code(name: &str) -> String {
    gardiner_code_for_file_name(name).unwrap_or_else(|| name.to_owned())
}

/// Mirrors `GardinerCode.getCodeForFileName` (uppercased match, then normalized code).
fn gardiner_code_for_file_name(fname: &str) -> Option<String> {
    let upper = fname.to_ascii_uppercase();
    let stop = upper.find('.').unwrap_or(upper.len());
    let code = &upper[..stop];
    if code.is_empty() {
        return None;
    }
    // Uppercase Gardiner pattern: (US([0-9]+))?([A-Z]|AA|FF|NL|NU)([0-9]+)([A-Z]*)
    let mut rest = code;
    let mut user_id: u32 = 0;
    if let Some(after) = rest.strip_prefix("US") {
        let digit_count = after.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digit_count == 0 {
            return None;
        }
        user_id = after[..digit_count].parse().ok()?;
        rest = &after[digit_count..];
    }
    let (family, after_family) = if rest.len() >= 2
        && rest.as_bytes()[0].is_ascii_uppercase()
        && rest.as_bytes()[1].is_ascii_digit()
    {
        (&rest[..1], &rest[1..])
    } else if rest.starts_with("AA") && rest.as_bytes().get(2).is_some_and(|b| b.is_ascii_digit()) {
        ("Aa", &rest[2..])
    } else if rest.starts_with("FF") && rest.as_bytes().get(2).is_some_and(|b| b.is_ascii_digit()) {
        ("Ff", &rest[2..])
    } else if rest.starts_with("NL") && rest.as_bytes().get(2).is_some_and(|b| b.is_ascii_digit()) {
        ("NL", &rest[2..])
    } else if rest.starts_with("NU") && rest.as_bytes().get(2).is_some_and(|b| b.is_ascii_digit()) {
        ("NU", &rest[2..])
    } else {
        return None;
    };
    let digit_count = after_family
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digit_count == 0 {
        return None;
    }
    let number: u32 = after_family[..digit_count].parse().ok()?;
    let variant = &after_family[digit_count..];
    if !variant.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    // Recompose using normal GardinerCode toString form.
    let mut out = String::new();
    if user_id != 0 {
        out.push_str("US");
        out.push_str(&user_id.to_string());
    }
    out.push_str(family);
    out.push_str(&number.to_string());
    out.push_str(variant);
    Some(out)
}

fn canonical_code(code: &str) -> String {
    // Use the canonical map we vendored (same data as ManuelDeCodage.canonical).
    static CANON: std::sync::OnceLock<HashMap<String, String>> = std::sync::OnceLock::new();
    let map = CANON.get_or_init(|| {
        let v: serde_json::Value = serde_json::from_str(include_str!(
            "../resources/jsesh/signcodes/canonical-codes.json"
        ))
        .unwrap_or(serde_json::Value::Null);
        let mut m = HashMap::new();
        if let Some(obj) = v.as_object() {
            for (k, val) in obj {
                if let Some(s) = val.as_str() {
                    m.insert(k.clone(), s.to_owned());
                }
            }
        }
        m
    });
    if let Some(c) = map.get(code) {
        return c.clone();
    }
    // Normalize trailing H/V like ManuelDeCodage.getCanonicalCode
    let mut fixed = code.to_owned();
    if fixed.ends_with('H') || fixed.ends_with('V') {
        let bytes = fixed.as_bytes();
        if bytes.len() > 1 && (bytes[bytes.len() - 2] as char).is_ascii_digit() {
            let last = fixed.pop().unwrap();
            fixed.push(last.to_ascii_lowercase());
        }
    }
    if let Some(c) = map.get(&fixed) {
        return c.clone();
    }
    fixed
}

fn read_ligatures() -> Result<serde_json::Value, GlyphExportError> {
    // Parse ligatures.txt like ExportGlyphData.ligatures() (TkseshLigatureCatalogue).
    let text = include_str!("../resources/jsesh/signcodes/ligatures.txt");
    let mut map: HashMap<String, (Vec<String>, Vec<serde_json::Value>)> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('|').collect();
        if parts.len() < 2 {
            continue;
        }
        let codes: Vec<String> = parts[0].split('&').map(|c| canonical_code(c)).collect();
        let key = codes.join("&");
        let pos_str = parts[1].trim();
        let pos_tokens: Vec<&str> = pos_str.split_whitespace().collect();
        let mut positions: Vec<serde_json::Value> = Vec::new();
        let mut i = 0;
        while i + 3 < pos_tokens.len() {
            // format: index x y scale  (4 tokens per group)
            let x: f64 = pos_tokens[i + 1].parse().unwrap_or(0.0);
            let y: f64 = pos_tokens[i + 2].parse().unwrap_or(0.0);
            let scale: f64 = pos_tokens[i + 3].parse().unwrap_or(1.0);
            // Keep ints as ints when possible to match Java JSON (Integer.parseInt for scale)
            let scale_val = if scale.fract() == 0.0 {
                serde_json::json!(scale as i64)
            } else {
                serde_json::json!(scale)
            };
            let x_val = if x.fract() == 0.0 {
                serde_json::json!(x as i64)
            } else {
                serde_json::json!(x)
            };
            let y_val = if y.fract() == 0.0 {
                serde_json::json!(y as i64)
            } else {
                serde_json::json!(y)
            };
            positions.push(serde_json::json!([x_val, y_val, scale_val]));
            i += 4;
        }
        if !map.contains_key(&key) {
            order.push(key.clone());
        }
        map.insert(key, (codes, positions)); // later replaces earlier
    }
    let mut result: Vec<serde_json::Value> = Vec::new();
    for key in order {
        if let Some((codes, positions)) = map.get(&key) {
            result.push(serde_json::json!([codes, positions]));
        }
    }
    Ok(serde_json::Value::Array(result))
}
