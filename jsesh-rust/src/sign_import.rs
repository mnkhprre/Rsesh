//! External sign importers (`.svg`, `.bzr`, `.tml`, `.ttf`) and SVG path normalization.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::glyphs::GlyphShape;
use crate::render::path::{
    concatenate, path_bounds, path_to_string, rotation, scaling, transform_path, translation,
    Matrix, PathSegment, IDENTITY,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportedSignCandidate {
    pub suggested_code: String,
    pub svg: String,
    pub width: f64,
    pub height: f64,
    pub even_odd: bool,
}

pub fn is_valid_glyph_code(code: &str) -> bool {
    let trimmed = code.trim();
    if trimmed.is_empty() || trimmed != code || trimmed.contains("..") {
        return false;
    }
    trimmed.chars().all(|c| {
        !c.is_whitespace()
            && c != '/'
            && c != '\\'
            && c != ':'
            && c != '*'
            && c != '?'
            && c != '"'
            && c != '<'
            && c != '>'
            && c != '|'
    })
}

pub fn build_normalized_svg(width: f64, height: f64, d: &str, even_odd: bool) -> String {
    let w = format_coord(width.max(0.1));
    let h = format_coord(height.max(0.1));
    let rule = if even_odd { "evenodd" } else { "nonzero" };
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\"><path d=\"{d}\" fill=\"#000000\" fill-rule=\"{rule}\"/></svg>"
    )
}

fn format_coord(v: f64) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    if r == 0.0 {
        "0".to_string()
    } else if r.fract() == 0.0 {
        format!("{r:.0}")
    } else {
        format!("{r}")
    }
}

/// Normalize path segments into JSesh's standard unit height (~18 units for oversized SVGs)
/// and translate origin to `(0, 0)`.
fn normalize_segments(segments: &[PathSegment]) -> Result<(Vec<PathSegment>, f64, f64), String> {
    let bounds = path_bounds(segments);
    if bounds.is_empty() || !bounds.width.is_finite() || !bounds.height.is_finite() {
        return Err("SVG contains no drawable geometry".to_string());
    }
    let scale = if bounds.height > 60.0 || bounds.width > 60.0 {
        if bounds.height > 1e-6 {
            18.0 / bounds.height
        } else {
            18.0 / bounds.width.max(1e-6)
        }
    } else {
        1.0
    };
    let matrix = concatenate(
        scaling(scale, scale),
        translation(-bounds.min_x(), -bounds.min_y()),
    );
    let normalized = transform_path(segments, matrix);
    let nb = path_bounds(&normalized);
    let w = nb.width.max(0.1);
    let h = nb.height.max(0.1);
    Ok((normalized, w, h))
}

fn contour_signed_area(segments: &[PathSegment]) -> f64 {
    let mut points = Vec::new();
    let mut current = (0.0, 0.0);
    let mut start = (0.0, 0.0);

    for segment in segments {
        match *segment {
            PathSegment::M(x, y) => {
                current = (x, y);
                start = current;
                points.push(current);
            }
            PathSegment::L(x, y) => {
                current = (x, y);
                points.push(current);
            }
            PathSegment::Q(cx, cy, x, y) => {
                let origin = current;
                for step in 1..=16 {
                    let t = step as f64 / 16.0;
                    let inv = 1.0 - t;
                    points.push((
                        inv * inv * origin.0 + 2.0 * inv * t * cx + t * t * x,
                        inv * inv * origin.1 + 2.0 * inv * t * cy + t * t * y,
                    ));
                }
                current = (x, y);
            }
            PathSegment::C(c1x, c1y, c2x, c2y, x, y) => {
                let origin = current;
                for step in 1..=16 {
                    let t = step as f64 / 16.0;
                    let inv = 1.0 - t;
                    points.push((
                        inv.powi(3) * origin.0
                            + 3.0 * inv.powi(2) * t * c1x
                            + 3.0 * inv * t.powi(2) * c2x
                            + t.powi(3) * x,
                        inv.powi(3) * origin.1
                            + 3.0 * inv.powi(2) * t * c1y
                            + 3.0 * inv * t.powi(2) * c2y
                            + t.powi(3) * y,
                    ));
                }
                current = (x, y);
            }
            PathSegment::Z => {
                if current != start {
                    points.push(start);
                }
                current = start;
            }
        }
    }

    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .take(points.len())
        .map(|(a, b)| a.0 * b.1 - b.0 * a.1)
        .sum::<f64>()
        * 0.5
}

fn reverse_contour(segments: &[PathSegment]) -> Vec<PathSegment> {
    let Some(PathSegment::M(start_x, start_y)) = segments.first() else {
        return segments.to_vec();
    };
    let start = (*start_x, *start_y);
    let mut current = start;
    let mut commands = Vec::new();

    for segment in segments.iter().skip(1) {
        match *segment {
            PathSegment::L(x, y) => {
                commands.push((PathSegment::L(x, y), current));
                current = (x, y);
            }
            PathSegment::Q(cx, cy, x, y) => {
                commands.push((PathSegment::Q(cx, cy, x, y), current));
                current = (x, y);
            }
            PathSegment::C(c1x, c1y, c2x, c2y, x, y) => {
                commands.push((PathSegment::C(c1x, c1y, c2x, c2y, x, y), current));
                current = (x, y);
            }
            PathSegment::Z => {}
            PathSegment::M(_, _) => return segments.to_vec(),
        }
    }

    let mut reversed = vec![PathSegment::M(start.0, start.1)];
    if current != start {
        reversed.push(PathSegment::L(current.0, current.1));
    }
    for (command, origin) in commands.into_iter().rev() {
        reversed.push(match command {
            PathSegment::L(_, _) => PathSegment::L(origin.0, origin.1),
            PathSegment::Q(cx, cy, _, _) => PathSegment::Q(cx, cy, origin.0, origin.1),
            PathSegment::C(c1x, c1y, c2x, c2y, _, _) => {
                PathSegment::C(c2x, c2y, c1x, c1y, origin.0, origin.1)
            }
            PathSegment::M(_, _) | PathSegment::Z => unreachable!(),
        });
    }
    reversed.push(PathSegment::Z);
    reversed
}

fn orient_contour(segments: &mut Vec<PathSegment>, positive: bool) {
    let area = contour_signed_area(segments);
    if area.abs() > 1e-9 && (area > 0.0) != positive {
        *segments = reverse_contour(segments);
    }
}

/// Parse an SVG file into a normalized `GlyphShape` and `(width, height)`.
pub fn svg_bytes_to_shape_and_size(svg: &[u8]) -> Result<(GlyphShape, f64, f64), String> {
    let raw = std::str::from_utf8(svg).map_err(|e| format!("SVG is not valid UTF-8: {e}"))?;
    let text = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let (segments, even_odd) = extract_svg_segments(text)?;
    let (normalized, w, h) = normalize_segments(&segments)?;
    Ok((
        GlyphShape {
            d: path_to_string(&normalized),
            even_odd,
        },
        w,
        h,
    ))
}

/// Parse SVG into a `ShapeChar`-style normalized shape using Java scaling.
///
/// Unlike [`svg_bytes_to_shape_and_size`], this does **not** normalize height
/// to 18. It mirrors `ShapeChar.fixShape` + `SVGSignSource`: translate to the
/// bounding-box origin; if original height > 60, scale uniformly by `0.01`.
pub fn svg_bytes_to_shape_and_size_java(svg: &[u8]) -> Result<(GlyphShape, f64, f64), String> {
    let raw = std::str::from_utf8(svg).map_err(|e| format!("SVG is not valid UTF-8: {e}"))?;
    let text = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let (segments, even_odd) = extract_svg_segments(text)?;
    let (normalized, w, h) = normalize_segments_java_shape_char(&segments)?;
    Ok((
        GlyphShape {
            d: path_to_string(&normalized),
            even_odd,
        },
        w,
        h,
    ))
}

fn normalize_segments_java_shape_char(
    segments: &[PathSegment],
) -> Result<(Vec<PathSegment>, f64, f64), String> {
    let bounds = path_bounds(segments);
    if bounds.is_empty() || !bounds.width.is_finite() || !bounds.height.is_finite() {
        return Err("SVG contains no drawable geometry".to_string());
    }
    let original_height = bounds.height;
    let scale = if original_height > 60.0 { 0.01 } else { 1.0 };
    let matrix = concatenate(
        scaling(scale, scale),
        translation(-bounds.min_x(), -bounds.min_y()),
    );
    let normalized = transform_path(segments, matrix);
    let normalized_bounds = path_bounds(&normalized);
    let w = normalized_bounds.width.max(0.1);
    let h = normalized_bounds.height.max(0.1);
    Ok((normalized, w, h))
}

pub fn inspect_svg_bytes(
    svg: &[u8],
    default_code: &str,
) -> Result<Vec<ImportedSignCandidate>, String> {
    let (shape, w, h) = svg_bytes_to_shape_and_size(svg)?;
    let clean_svg = build_normalized_svg(w, h, &shape.d, shape.even_odd);
    let code = if is_valid_glyph_code(default_code) {
        default_code.to_string()
    } else {
        "custom1".to_string()
    };
    Ok(vec![ImportedSignCandidate {
        suggested_code: code,
        svg: clean_svg,
        width: w,
        height: h,
        even_odd: shape.even_odd,
    }])
}

pub fn inspect_sign_file(path: &Path) -> Result<Vec<ImportedSignCandidate>, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("custom1");
    let bytes = std::fs::read(path).map_err(|e| format!("Failed to read sign file: {e}"))?;
    match ext.as_str() {
        "svg" => inspect_svg_bytes(&bytes, stem),
        "bzr" => inspect_bzr_bytes(&bytes),
        "ttf" => inspect_ttf_bytes(&bytes),
        "tml" | "tcl" => {
            let text = String::from_utf8_lossy(&bytes);
            inspect_tml_str(&text)
        }
        other => Err(format!("Unsupported sign file extension: .{other}")),
    }
}

pub fn inspect_ttf_bytes(bytes: &[u8]) -> Result<Vec<ImportedSignCandidate>, String> {
    let font = crate::unicode_catalogue::TrueTypeFont::from_bytes(bytes.to_vec())?;
    inspect_ttf_font(&font)
}

pub(crate) fn inspect_ttf_font(
    font: &crate::unicode_catalogue::TrueTypeFont,
) -> Result<Vec<ImportedSignCandidate>, String> {
    let mut candidates = Vec::new();

    for codepoint in 0..=u16::MAX as u32 {
        let Some(character) = char::from_u32(codepoint) else {
            continue;
        };
        let Some(glyph_id) = font.glyph_id(character) else {
            continue;
        };

        let outline = font.glyph_outline(glyph_id);
        if outline.is_empty() {
            continue;
        }
        let Ok((normalized, width, height)) = normalize_segments(&outline) else {
            continue;
        };
        let code = format!("TTF{codepoint:04X}");
        let path = path_to_string(&normalized);
        candidates.push(ImportedSignCandidate {
            suggested_code: code,
            svg: build_normalized_svg(width, height, &path, false),
            width,
            height,
            even_odd: false,
        });
    }

    if candidates.is_empty() {
        return Err(format!(
            "No drawable glyphs found in TrueType font '{}'",
            font.font_name()
        ));
    }
    Ok(candidates)
}

pub fn save_user_glyph_svg(user_dir: &Path, code: &str, svg: &str) -> Result<PathBuf, String> {
    if !is_valid_glyph_code(code) {
        return Err(format!("Invalid glyph code: '{code}'"));
    }
    let (shape, w, h) = svg_bytes_to_shape_and_size(svg.as_bytes())?;
    let normalized_svg = build_normalized_svg(w, h, &shape.d, shape.even_odd);
    std::fs::create_dir_all(user_dir)
        .map_err(|e| format!("Unable to create user glyph directory: {e}"))?;
    let target = user_dir.join(format!("{code}.svg"));
    std::fs::write(&target, normalized_svg.as_bytes())
        .map_err(|e| format!("Unable to write user glyph SVG: {e}"))?;
    Ok(target)
}

// ============================================================
// Full SVG Path & Basic Shape Parser
// ============================================================

pub fn parse_full_svg_path(d: &str) -> Vec<PathSegment> {
    let bytes = d.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut out = Vec::new();

    let mut cx = 0.0f64;
    let mut cy = 0.0f64;
    let mut sx = 0.0f64;
    let mut sy = 0.0f64;
    let mut last_cubic_cp: Option<(f64, f64)> = None;
    let mut last_quad_cp: Option<(f64, f64)> = None;
    let mut cmd: Option<u8> = None;

    while i < len {
        skip_sep(bytes, &mut i);
        if i >= len {
            break;
        }
        let b = bytes[i];
        if b.is_ascii_alphabetic() {
            cmd = Some(b);
            i += 1;
            if b == b'Z' || b == b'z' {
                out.push(PathSegment::Z);
                cx = sx;
                cy = sy;
                last_cubic_cp = None;
                last_quad_cp = None;
                cmd = None;
            }
            continue;
        }
        let Some(c) = cmd else {
            i += 1;
            continue;
        };
        let is_rel = c.is_ascii_lowercase();
        let upper = c.to_ascii_uppercase();
        match upper {
            b'M' => {
                let (Some(x), Some(y)) = (read_svg_num(d, &mut i), read_svg_num(d, &mut i)) else {
                    break;
                };
                let (nx, ny) = if is_rel { (cx + x, cy + y) } else { (x, y) };
                out.push(PathSegment::M(nx, ny));
                cx = nx;
                cy = ny;
                sx = nx;
                sy = ny;
                last_cubic_cp = None;
                last_quad_cp = None;
                cmd = Some(if is_rel { b'l' } else { b'L' });
            }
            b'L' => {
                let (Some(x), Some(y)) = (read_svg_num(d, &mut i), read_svg_num(d, &mut i)) else {
                    break;
                };
                let (nx, ny) = if is_rel { (cx + x, cy + y) } else { (x, y) };
                out.push(PathSegment::L(nx, ny));
                cx = nx;
                cy = ny;
                last_cubic_cp = None;
                last_quad_cp = None;
            }
            b'H' => {
                let Some(x) = read_svg_num(d, &mut i) else {
                    break;
                };
                let nx = if is_rel { cx + x } else { x };
                out.push(PathSegment::L(nx, cy));
                cx = nx;
                last_cubic_cp = None;
                last_quad_cp = None;
            }
            b'V' => {
                let Some(y) = read_svg_num(d, &mut i) else {
                    break;
                };
                let ny = if is_rel { cy + y } else { y };
                out.push(PathSegment::L(cx, ny));
                cy = ny;
                last_cubic_cp = None;
                last_quad_cp = None;
            }
            b'C' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                    read_svg_num(d, &mut i),
                    read_svg_num(d, &mut i),
                    read_svg_num(d, &mut i),
                    read_svg_num(d, &mut i),
                    read_svg_num(d, &mut i),
                    read_svg_num(d, &mut i),
                ) else {
                    break;
                };
                let (ax1, ay1, ax2, ay2, ax, ay) = if is_rel {
                    (cx + x1, cy + y1, cx + x2, cy + y2, cx + x, cy + y)
                } else {
                    (x1, y1, x2, y2, x, y)
                };
                out.push(PathSegment::C(ax1, ay1, ax2, ay2, ax, ay));
                last_cubic_cp = Some((ax2, ay2));
                last_quad_cp = None;
                cx = ax;
                cy = ay;
            }
            b'S' => {
                let (Some(x2), Some(y2), Some(x), Some(y)) = (
                    read_svg_num(d, &mut i),
                    read_svg_num(d, &mut i),
                    read_svg_num(d, &mut i),
                    read_svg_num(d, &mut i),
                ) else {
                    break;
                };
                let (ax1, ay1) = match last_cubic_cp {
                    Some((px, py)) => (2.0 * cx - px, 2.0 * cy - py),
                    None => (cx, cy),
                };
                let (ax2, ay2, ax, ay) = if is_rel {
                    (cx + x2, cy + y2, cx + x, cy + y)
                } else {
                    (x2, y2, x, y)
                };
                out.push(PathSegment::C(ax1, ay1, ax2, ay2, ax, ay));
                last_cubic_cp = Some((ax2, ay2));
                last_quad_cp = None;
                cx = ax;
                cy = ay;
            }
            b'Q' => {
                let (Some(x1), Some(y1), Some(x), Some(y)) = (
                    read_svg_num(d, &mut i),
                    read_svg_num(d, &mut i),
                    read_svg_num(d, &mut i),
                    read_svg_num(d, &mut i),
                ) else {
                    break;
                };
                let (ax1, ay1, ax, ay) = if is_rel {
                    (cx + x1, cy + y1, cx + x, cy + y)
                } else {
                    (x1, y1, x, y)
                };
                out.push(PathSegment::Q(ax1, ay1, ax, ay));
                last_quad_cp = Some((ax1, ay1));
                last_cubic_cp = None;
                cx = ax;
                cy = ay;
            }
            b'T' => {
                let (Some(x), Some(y)) = (read_svg_num(d, &mut i), read_svg_num(d, &mut i)) else {
                    break;
                };
                let (ax1, ay1) = match last_quad_cp {
                    Some((px, py)) => (2.0 * cx - px, 2.0 * cy - py),
                    None => (cx, cy),
                };
                let (ax, ay) = if is_rel { (cx + x, cy + y) } else { (x, y) };
                out.push(PathSegment::Q(ax1, ay1, ax, ay));
                last_quad_cp = Some((ax1, ay1));
                last_cubic_cp = None;
                cx = ax;
                cy = ay;
            }
            b'A' => {
                let (Some(rx), Some(ry), Some(rot), Some(large), Some(sweep), Some(x), Some(y)) = (
                    read_svg_num(d, &mut i),
                    read_svg_num(d, &mut i),
                    read_svg_num(d, &mut i),
                    read_svg_flag(d, &mut i),
                    read_svg_flag(d, &mut i),
                    read_svg_num(d, &mut i),
                    read_svg_num(d, &mut i),
                ) else {
                    break;
                };
                let (ax, ay) = if is_rel { (cx + x, cy + y) } else { (x, y) };
                arc_to_cubics(
                    cx,
                    cy,
                    rx,
                    ry,
                    rot,
                    large != 0,
                    sweep != 0,
                    ax,
                    ay,
                    &mut out,
                );
                cx = ax;
                cy = ay;
                last_cubic_cp = None;
                last_quad_cp = None;
            }
            _ => break,
        }
    }
    out
}

fn skip_sep(bytes: &[u8], i: &mut usize) {
    while *i < bytes.len() && (bytes[*i].is_ascii_whitespace() || bytes[*i] == b',') {
        *i += 1;
    }
}

fn read_svg_flag(s: &str, i: &mut usize) -> Option<u8> {
    let bytes = s.as_bytes();
    skip_sep(bytes, i);
    if *i >= bytes.len() {
        return None;
    }
    match bytes[*i] {
        b'0' => {
            *i += 1;
            Some(0)
        }
        b'1' => {
            *i += 1;
            Some(1)
        }
        _ => None,
    }
}

fn read_svg_num(s: &str, i: &mut usize) -> Option<f64> {
    let bytes = s.as_bytes();
    skip_sep(bytes, i);
    let len = bytes.len();
    if *i >= len {
        return None;
    }
    let start = *i;
    if bytes[*i] == b'+' || bytes[*i] == b'-' {
        *i += 1;
    }
    let mut has_digit = false;
    while *i < len && bytes[*i].is_ascii_digit() {
        has_digit = true;
        *i += 1;
    }
    if *i < len && bytes[*i] == b'.' {
        *i += 1;
        while *i < len && bytes[*i].is_ascii_digit() {
            has_digit = true;
            *i += 1;
        }
    }
    if !has_digit {
        *i = start;
        return None;
    }
    if *i < len && (bytes[*i] == b'e' || bytes[*i] == b'E') {
        let exp_pos = *i;
        *i += 1;
        if *i < len && (bytes[*i] == b'+' || bytes[*i] == b'-') {
            *i += 1;
        }
        let exp_digits_start = *i;
        while *i < len && bytes[*i].is_ascii_digit() {
            *i += 1;
        }
        if *i == exp_digits_start {
            *i = exp_pos;
        }
    }
    s[start..*i].parse::<f64>().ok()
}

#[allow(clippy::too_many_arguments)]
fn arc_to_cubics(
    x1: f64,
    y1: f64,
    mut rx: f64,
    mut ry: f64,
    phi_deg: f64,
    large_arc: bool,
    sweep: bool,
    x2: f64,
    y2: f64,
    out: &mut Vec<PathSegment>,
) {
    if (x1 - x2).abs() < 1e-9 && (y1 - y2).abs() < 1e-9 {
        return;
    }
    rx = rx.abs();
    ry = ry.abs();
    if rx < 1e-9 || ry < 1e-9 {
        out.push(PathSegment::L(x2, y2));
        return;
    }
    let phi = phi_deg.to_radians();
    let (sin_p, cos_p) = phi.sin_cos();
    let dx2 = (x1 - x2) * 0.5;
    let dy2 = (y1 - y2) * 0.5;
    let x1p = cos_p * dx2 + sin_p * dy2;
    let y1p = -sin_p * dx2 + cos_p * dy2;

    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }

    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let x1p2 = x1p * x1p;
    let y1p2 = y1p * y1p;
    let denom = rx2 * y1p2 + ry2 * x1p2;
    let num = (rx2 * ry2 - denom).max(0.0);
    let factor = if denom > 1e-12 {
        (num / denom).sqrt() * if large_arc == sweep { -1.0 } else { 1.0 }
    } else {
        0.0
    };
    let cxp = factor * (rx * y1p) / ry;
    let cyp = factor * -(ry * x1p) / rx;

    let cx = cos_p * cxp - sin_p * cyp + (x1 + x2) * 0.5;
    let cy = sin_p * cxp + cos_p * cyp + (y1 + y2) * 0.5;

    let vec_angle = |ux: f64, uy: f64, vx: f64, vy: f64| -> f64 {
        let dot = ux * vx + uy * vy;
        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt();
        let cos_a = if len > 1e-12 {
            (dot / len).clamp(-1.0, 1.0)
        } else {
            1.0
        };
        let sign = if ux * vy - uy * vx < 0.0 { -1.0 } else { 1.0 };
        sign * cos_a.acos()
    };

    let theta1 = vec_angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut dtheta = vec_angle(
        (x1p - cxp) / rx,
        (y1p - cyp) / ry,
        (-x1p - cxp) / rx,
        (-y1p - cyp) / ry,
    );
    if !sweep && dtheta > 0.0 {
        dtheta -= std::f64::consts::TAU;
    } else if sweep && dtheta < 0.0 {
        dtheta += std::f64::consts::TAU;
    }

    let segs = (dtheta.abs() / std::f64::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let delta = dtheta / segs as f64;
    let alpha = (4.0 / 3.0) * (delta * 0.25).tan();

    let map_pt = |px: f64, py: f64| -> (f64, f64) {
        (
            cos_p * (rx * px) - sin_p * (ry * py) + cx,
            sin_p * (rx * px) + cos_p * (ry * py) + cy,
        )
    };

    for k in 0..segs {
        let t1 = theta1 + k as f64 * delta;
        let t2 = t1 + delta;
        let (s1, c1) = t1.sin_cos();
        let (s2, c2) = t2.sin_cos();
        let (cp1x, cp1y) = map_pt(c1 - alpha * s1, s1 + alpha * c1);
        let (cp2x, cp2y) = map_pt(c2 + alpha * s2, s2 - alpha * c2);
        let (ex, ey) = map_pt(c2, s2);
        out.push(PathSegment::C(cp1x, cp1y, cp2x, cp2y, ex, ey));
    }
}

pub fn extract_svg_segments(xml: &str) -> Result<(Vec<PathSegment>, bool), String> {
    extract_svg_segments_impl(xml, true)
}

/// Like [`extract_svg_segments`] but optionally ignoring SVG `transform` attributes
/// (matches Java SVGSignSource, which does not apply transforms).
pub fn extract_svg_segments_raw(
    xml: &str,
    apply_transforms: bool,
) -> Result<(Vec<PathSegment>, bool), String> {
    extract_svg_segments_impl(xml, apply_transforms)
}

fn extract_svg_segments_impl(
    xml: &str,
    apply_transforms: bool,
) -> Result<(Vec<PathSegment>, bool), String> {
    let mut segments = Vec::new();
    let mut even_odd = false;
    let mut group_stack: Vec<Matrix> = vec![IDENTITY];
    let mut skip_depth = 0usize;

    let bytes = xml.as_bytes();
    let mut pos = 0usize;
    while pos < bytes.len() {
        let Some(rel_lt) = bytes[pos..].iter().position(|&b| b == b'<') else {
            break;
        };
        let lt = pos + rel_lt;
        if xml[lt..].starts_with("<!--") {
            if let Some(end) = xml[lt + 4..].find("-->") {
                pos = lt + 4 + end + 3;
                continue;
            }
            break;
        }
        if xml[lt..].starts_with("<![CDATA[") {
            if let Some(end) = xml[lt + 9..].find("]]>") {
                pos = lt + 9 + end + 3;
                continue;
            }
            break;
        }
        if xml[lt..].starts_with("<!")
            && xml[lt + 2..]
                .get(..7)
                .is_some_and(|s| s.eq_ignore_ascii_case("doctype"))
        {
            if let Some(end) = find_doctype_end(bytes, lt + 2) {
                pos = end + 1;
                continue;
            }
            break;
        }
        if xml[lt..].starts_with("<?") || xml[lt..].starts_with("<!") {
            if let Some(end) = find_tag_end(bytes, lt + 2) {
                pos = end + 1;
                continue;
            }
            break;
        }
        let Some(rel_gt) = find_tag_end(bytes, lt + 1) else {
            break;
        };
        let tag_inner = xml[lt + 1..rel_gt].trim();
        pos = rel_gt + 1;
        if tag_inner.is_empty() {
            continue;
        }
        if let Some(closing) = tag_inner.strip_prefix('/') {
            let tag_name = closing
                .split_whitespace()
                .next()
                .unwrap_or("")
                .rsplit(':')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if skip_depth > 0 {
                if matches!(
                    tag_name.as_str(),
                    "defs" | "clippath" | "mask" | "metadata" | "title" | "desc" | "style"
                ) {
                    skip_depth -= 1;
                }
                continue;
            }
            if tag_name == "g" && group_stack.len() > 1 {
                group_stack.pop();
            }
            continue;
        }

        let self_closing = tag_inner.ends_with('/');
        let body = if self_closing {
            tag_inner[..tag_inner.len() - 1].trim()
        } else {
            tag_inner
        };
        let mut split = body.splitn(2, |c: char| c.is_ascii_whitespace());
        let raw_name = split.next().unwrap_or("");
        let tag_name = raw_name
            .rsplit(':')
            .next()
            .unwrap_or(raw_name)
            .to_ascii_lowercase();
        let attrs_str = split.next().unwrap_or("");

        if matches!(
            tag_name.as_str(),
            "defs" | "clippath" | "mask" | "metadata" | "title" | "desc" | "style"
        ) {
            if !self_closing {
                skip_depth += 1;
            }
            continue;
        }
        if skip_depth > 0 {
            continue;
        }

        let attrs = parse_xml_attrs(attrs_str);
        let parent_m = *group_stack.last().unwrap_or(&IDENTITY);
        let local_m = attrs
            .get("transform")
            .map(|t| parse_svg_transform(t))
            .unwrap_or(IDENTITY);
        let ctm = if apply_transforms {
            concatenate(parent_m, local_m)
        } else {
            IDENTITY
        };

        if tag_name == "g" {
            if !self_closing {
                group_stack.push(ctm);
            }
            continue;
        }

        if is_hidden_element(&attrs) {
            continue;
        }

        if attrs
            .get("fill-rule")
            .map(String::as_str)
            .or_else(|| style_prop(&attrs, "fill-rule"))
            .is_some_and(|v| v.eq_ignore_ascii_case("evenodd"))
        {
            even_odd = true;
        }

        let shape_segs: Vec<PathSegment> = match tag_name.as_str() {
            "path" => attrs
                .get("d")
                .map(|d| parse_full_svg_path(d))
                .unwrap_or_default(),
            "rect" => {
                let x = attr_num(&attrs, "x").unwrap_or(0.0);
                let y = attr_num(&attrs, "y").unwrap_or(0.0);
                let w = attr_num(&attrs, "width").unwrap_or(0.0);
                let h = attr_num(&attrs, "height").unwrap_or(0.0);
                if w > 0.0 && h > 0.0 {
                    vec![
                        PathSegment::M(x, y),
                        PathSegment::L(x + w, y),
                        PathSegment::L(x + w, y + h),
                        PathSegment::L(x, y + h),
                        PathSegment::Z,
                    ]
                } else {
                    Vec::new()
                }
            }
            "polygon" | "polyline" => {
                let mut pts = Vec::new();
                if let Some(pstr) = attrs.get("points") {
                    let mut idx = 0usize;
                    while let (Some(x), Some(y)) =
                        (read_svg_num(pstr, &mut idx), read_svg_num(pstr, &mut idx))
                    {
                        if pts.is_empty() {
                            pts.push(PathSegment::M(x, y));
                        } else {
                            pts.push(PathSegment::L(x, y));
                        }
                    }
                    if tag_name == "polygon" && !pts.is_empty() {
                        pts.push(PathSegment::Z);
                    }
                }
                pts
            }
            "line" => {
                let x1 = attr_num(&attrs, "x1").unwrap_or(0.0);
                let y1 = attr_num(&attrs, "y1").unwrap_or(0.0);
                let x2 = attr_num(&attrs, "x2").unwrap_or(0.0);
                let y2 = attr_num(&attrs, "y2").unwrap_or(0.0);
                vec![PathSegment::M(x1, y1), PathSegment::L(x2, y2)]
            }
            "circle" => {
                let cx = attr_num(&attrs, "cx").unwrap_or(0.0);
                let cy = attr_num(&attrs, "cy").unwrap_or(0.0);
                let r = attr_num(&attrs, "r").unwrap_or(0.0);
                ellipse_segments(cx, cy, r, r)
            }
            "ellipse" => {
                let cx = attr_num(&attrs, "cx").unwrap_or(0.0);
                let cy = attr_num(&attrs, "cy").unwrap_or(0.0);
                let rx = attr_num(&attrs, "rx").unwrap_or(0.0);
                let ry = attr_num(&attrs, "ry").unwrap_or(0.0);
                ellipse_segments(cx, cy, rx, ry)
            }
            _ => Vec::new(),
        };

        if !shape_segs.is_empty() {
            segments.extend(transform_path(&shape_segs, ctm));
        }
    }

    if segments.is_empty() {
        return Err("No SVG path or shape elements found".to_string());
    }
    Ok((segments, even_odd))
}

fn ellipse_segments(cx: f64, cy: f64, rx: f64, ry: f64) -> Vec<PathSegment> {
    if rx <= 0.0 || ry <= 0.0 {
        return Vec::new();
    }
    let k = 0.5522847498307936;
    let kx = rx * k;
    let ky = ry * k;
    vec![
        PathSegment::M(cx + rx, cy),
        PathSegment::C(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry),
        PathSegment::C(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy),
        PathSegment::C(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry),
        PathSegment::C(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy),
        PathSegment::Z,
    ]
}

fn find_doctype_end(bytes: &[u8], mut i: usize) -> Option<usize> {
    let mut quote: Option<u8> = None;
    let mut bracket_depth = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if bracket_depth > 0 && bytes[i..].starts_with(b"<!--") {
            if let Some(end) = bytes[i + 4..].windows(3).position(|w| w == b"-->") {
                i += 4 + end + 3;
                continue;
            }
            return None;
        }
        match b {
            b'"' | b'\'' => quote = Some(b),
            b'[' => bracket_depth += 1,
            b']' => bracket_depth = bracket_depth.saturating_sub(1),
            b'>' if bracket_depth == 0 => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}

fn find_tag_end(bytes: &[u8], mut i: usize) -> Option<usize> {
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'>' {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn parse_xml_attrs(s: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let len = bytes.len();
    while i < len {
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let name_start = i;
        while i < len && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        if i == name_start {
            break;
        }
        let key = s[name_start..i].to_ascii_lowercase();
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len {
            break;
        }
        let q = bytes[i];
        let val = if q == b'"' || q == b'\'' {
            i += 1;
            let vs = i;
            while i < len && bytes[i] != q {
                i += 1;
            }
            let out = decode_xml_entities(&s[vs..i]);
            if i < len {
                i += 1;
            }
            out
        } else {
            let vs = i;
            while i < len && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            decode_xml_entities(&s[vs..i])
        };
        map.insert(key, val);
    }
    map
}

fn decode_xml_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    s.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn style_prop<'a>(attrs: &'a HashMap<String, String>, prop: &str) -> Option<&'a str> {
    let style = attrs.get("style")?;
    for decl in style.split(';') {
        if let Some((k, v)) = decl.split_once(':') {
            if k.trim().eq_ignore_ascii_case(prop) {
                return Some(v.trim());
            }
        }
    }
    None
}

fn is_hidden_element(attrs: &HashMap<String, String>) -> bool {
    let display = attrs
        .get("display")
        .map(String::as_str)
        .or_else(|| style_prop(attrs, "display"));
    if display.is_some_and(|v| v.eq_ignore_ascii_case("none")) {
        return true;
    }
    let visibility = attrs
        .get("visibility")
        .map(String::as_str)
        .or_else(|| style_prop(attrs, "visibility"));
    if visibility.is_some_and(|v| v.eq_ignore_ascii_case("hidden")) {
        return true;
    }
    let fill = attrs
        .get("fill")
        .map(String::as_str)
        .or_else(|| style_prop(attrs, "fill"));
    let stroke = attrs
        .get("stroke")
        .map(String::as_str)
        .or_else(|| style_prop(attrs, "stroke"));
    fill.is_some_and(|v| v.eq_ignore_ascii_case("none"))
        && stroke.is_none_or(|v| v.eq_ignore_ascii_case("none"))
}

fn attr_num(attrs: &HashMap<String, String>, key: &str) -> Option<f64> {
    let v = attrs.get(key)?;
    let mut i = 0;
    read_svg_num(v, &mut i)
}

fn parse_svg_transform(spec: &str) -> Matrix {
    let mut ctm = IDENTITY;
    let mut rest = spec;
    while let Some(open) = rest.find('(') {
        let name = rest[..open]
            .trim()
            .trim_start_matches(',')
            .trim()
            .to_ascii_lowercase();
        let after = &rest[open + 1..];
        let Some(close) = after.find(')') else {
            break;
        };
        let args_str = &after[..close];
        rest = &after[close + 1..];
        let mut nums = Vec::new();
        let mut idx = 0usize;
        while let Some(v) = read_svg_num(args_str, &mut idx) {
            nums.push(v);
        }
        let m = match name.as_str() {
            "matrix" if nums.len() >= 6 => [nums[0], nums[1], nums[2], nums[3], nums[4], nums[5]],
            "translate" if !nums.is_empty() => {
                translation(nums[0], nums.get(1).copied().unwrap_or(0.0))
            }
            "scale" if !nums.is_empty() => {
                let sx = nums[0];
                let sy = nums.get(1).copied().unwrap_or(sx);
                scaling(sx, sy)
            }
            "rotate" if !nums.is_empty() => {
                let deg = nums[0];
                if nums.len() >= 3 {
                    let (cx, cy) = (nums[1], nums[2]);
                    concatenate(
                        translation(cx, cy),
                        concatenate(rotation(deg), translation(-cx, -cy)),
                    )
                } else {
                    rotation(deg)
                }
            }
            "skewx" if !nums.is_empty() => [1.0, 0.0, nums[0].to_radians().tan(), 1.0, 0.0, 0.0],
            "skewy" if !nums.is_empty() => [1.0, nums[0].to_radians().tan(), 0.0, 1.0, 0.0, 0.0],
            _ => IDENTITY,
        };
        ctm = concatenate(ctm, m);
    }
    ctm
}

// ============================================================
// BZR Binary Font Reader (`jsesh.glyphs.bzr.*`)
// ============================================================

struct BzrCursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> BzrCursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn read_u8(&mut self) -> Result<u8, String> {
        let &b = self
            .data
            .get(self.pos)
            .ok_or_else(|| "Unexpected end of BZR file".to_string())?;
        self.pos += 1;
        Ok(b)
    }

    fn skip_nops(&mut self) -> Result<u8, String> {
        loop {
            let b = self.read_u8()?;
            if b != b'x' {
                return Ok(b);
            }
        }
    }

    fn read_bdouble(&mut self) -> Result<f64, String> {
        const MAX_REAL: f64 = 255.0 + 255.0 / 256.0 + 255.0 / 65536.0;
        let b0 = self.read_u8()?;
        let b1 = self.read_u8()?;
        let b2 = self.read_u8()?;
        let mut d = (b0 as f64) + (b1 as f64) / 256.0 + (b2 as f64) / 65536.0;
        if (b0 & 0x80) != 0 {
            d -= MAX_REAL;
        }
        Ok(d)
    }

    fn read_sdouble(&mut self) -> Result<f64, String> {
        let b0 = self.read_u8()?;
        let b1 = self.read_u8()?;
        let mut d = (b0 as f64) / 256.0 + (b1 as f64) / 65536.0;
        if (b0 & 0x80) != 0 {
            d -= 1.0;
        }
        Ok(d)
    }

    fn read_string(&mut self) -> Result<String, String> {
        let len = self.read_u8()? as usize;
        if self.pos + len > self.data.len() {
            return Err("Unexpected end of BZR string".to_string());
        }
        let s: String = self.data[self.pos..self.pos + len]
            .iter()
            .map(|&b| b as char)
            .collect();
        self.pos += len;
        Ok(s)
    }
}

/// A glyph read from a BZR font, in the font's original coordinate system.
#[derive(Debug, Clone)]
pub struct BzrGlyph {
    pub char_code: u8,
    /// Path segments in the original BZR coordinate system (y already flipped).
    pub segments: Vec<PathSegment>,
    /// Bounding box as stored in the BZR char record.
    pub width: f64,
    pub height: f64,
    pub bbox_x: f64,
    pub bbox_y: f64,
}

pub fn read_bzr_glyphs(bytes: &[u8]) -> Result<Vec<BzrGlyph>, String> {
    let mut cur = BzrCursor::new(bytes);
    let size = cur.read_bdouble()?;
    if !size.is_finite() || size <= 0.0 {
        return Err("Invalid BZR font size".to_string());
    }
    let _font_name = cur.read_string()?;

    let mut out = Vec::new();
    loop {
        let mut op = cur.skip_nops()?;
        if op == b'P' {
            break;
        }
        if op != b'b' && op != b'B' {
            return Err(format!(
                "Unexpected BZR opcode 0x{op:02x} expecting char start"
            ));
        }
        let char_code = cur.read_u8()?;
        let (width, llx, lly, urx, ury) = if op == b'B' {
            let width = cur.read_sdouble()? * size;
            let llx = cur.read_sdouble()? * size;
            let lly = cur.read_sdouble()? * size;
            let urx = cur.read_sdouble()? * size;
            let ury = cur.read_sdouble()? * size;
            (width, llx, lly, urx, ury)
        } else {
            let width = cur.read_bdouble()? * size;
            let llx = cur.read_bdouble()? * size;
            let lly = cur.read_bdouble()? * size;
            let urx = cur.read_bdouble()? * size;
            let ury = cur.read_bdouble()? * size;
            (width, llx, lly, urx, ury)
        };

        let mut segments = Vec::new();
        op = cur.skip_nops()?;
        while op != b'e' {
            let path_type = op;
            if !matches!(path_type, b'p' | b't' | b'O') {
                return Err(format!("Unsupported BZR path type 0x{path_type:02x}"));
            }
            let p1x = cur.read_bdouble()? * size;
            let p1y = cur.read_bdouble()? * size;
            let record_path = path_type == b'p';
            if record_path {
                segments.push(PathSegment::M(p1x, ury - p1y));
            }
            loop {
                op = cur.skip_nops()?;
                match op {
                    b'p' | b't' | b'O' | b'e' => break,
                    b'l' => {
                        let x = cur.read_bdouble()? * size;
                        let y = cur.read_bdouble()? * size;
                        if record_path {
                            segments.push(PathSegment::L(x, ury - y));
                        }
                    }
                    b'L' => {
                        let x = cur.read_sdouble()? * size;
                        let y = cur.read_sdouble()? * size;
                        if record_path {
                            segments.push(PathSegment::L(x, ury - y));
                        }
                    }
                    b's' => {
                        let c1x = cur.read_bdouble()? * size;
                        let c1y = cur.read_bdouble()? * size;
                        let c2x = cur.read_bdouble()? * size;
                        let c2y = cur.read_bdouble()? * size;
                        let x = cur.read_bdouble()? * size;
                        let y = cur.read_bdouble()? * size;
                        if record_path {
                            segments.push(PathSegment::C(
                                c1x,
                                ury - c1y,
                                c2x,
                                ury - c2y,
                                x,
                                ury - y,
                            ));
                        }
                    }
                    b'S' => {
                        let c1x = cur.read_sdouble()? * size;
                        let c1y = cur.read_sdouble()? * size;
                        let c2x = cur.read_sdouble()? * size;
                        let c2y = cur.read_sdouble()? * size;
                        let x = cur.read_sdouble()? * size;
                        let y = cur.read_sdouble()? * size;
                        if record_path {
                            segments.push(PathSegment::C(
                                c1x,
                                ury - c1y,
                                c2x,
                                ury - c2y,
                                x,
                                ury - y,
                            ));
                        }
                    }
                    other => {
                        return Err(format!("Unexpected BZR segment opcode 0x{other:02x}"));
                    }
                }
            }
            if record_path {
                segments.push(PathSegment::Z);
            }
        }

        out.push(BzrGlyph {
            char_code,
            segments,
            width: (urx - llx).abs(),
            height: (ury - lly).abs(),
            bbox_x: llx,
            bbox_y: lly,
        });
        let _ = width;
    }
    Ok(out)
}

pub fn inspect_bzr_bytes(bytes: &[u8]) -> Result<Vec<ImportedSignCandidate>, String> {
    let glyphs = read_bzr_glyphs(bytes)?;
    let mut out = Vec::new();
    for glyph in glyphs {
        if let Ok((normalized, w, h)) = normalize_segments(&glyph.segments) {
            let d = path_to_string(&normalized);
            let code_name = if (glyph.char_code as char).is_ascii_alphanumeric() {
                format!("bzr_{}", glyph.char_code as char)
            } else {
                format!("bzr_{:03}", glyph.char_code)
            };
            out.push(ImportedSignCandidate {
                suggested_code: code_name,
                svg: build_normalized_svg(w, h, &d, false),
                width: w,
                height: h,
                even_odd: false,
            });
        }
    }
    if out.is_empty() {
        return Err("No drawable glyphs found in BZR file".to_string());
    }
    Ok(out)
}

// ============================================================
// TML / Tcl Sign Importer (`TclImporter.java` + `TmlSignsImporter.java`)
// ============================================================

#[derive(Debug, Clone)]
enum TclVal {
    Atom(String),
    List(Vec<TclVal>),
}

impl TclVal {
    fn as_str(&self) -> Option<&str> {
        match self {
            Self::Atom(s) => Some(s.as_str()),
            Self::List(_) => None,
        }
    }

    fn as_f64(&self) -> Option<f64> {
        self.as_str()?.parse::<f64>().ok()
    }

    fn as_java_int(&self) -> Option<i32> {
        Some(self.as_f64()? as i32)
    }

    fn as_list(&self) -> Option<&[TclVal]> {
        match self {
            Self::List(items) => Some(items.as_slice()),
            Self::Atom(_) => None,
        }
    }
}

fn parse_tcl_list(src: &str) -> Result<Vec<TclVal>, String> {
    let bytes = src.as_bytes();
    let mut pos = 0usize;
    parse_tcl_seq(src, bytes, &mut pos, false)
}

fn parse_tcl_seq(
    src: &str,
    bytes: &[u8],
    pos: &mut usize,
    stop_at_brace: bool,
) -> Result<Vec<TclVal>, String> {
    let mut items = Vec::new();
    let len = bytes.len();
    while *pos < len {
        while *pos < len && bytes[*pos].is_ascii_whitespace() {
            *pos += 1;
        }
        if *pos >= len {
            break;
        }
        let b = bytes[*pos];
        if stop_at_brace && b == b'}' {
            *pos += 1;
            return Ok(items);
        }
        if b == b'#' && !stop_at_brace {
            while *pos < len && bytes[*pos] != b'\n' {
                *pos += 1;
            }
            continue;
        }
        if b == b'{' {
            *pos += 1;
            let sub = parse_tcl_seq(src, bytes, pos, true)?;
            items.push(TclVal::List(sub));
            continue;
        }
        if b == b'"' {
            *pos += 1;
            let start = *pos;
            while *pos < len && bytes[*pos] != b'"' {
                if bytes[*pos] == b'\\' && *pos + 1 < len {
                    *pos += 2;
                } else {
                    *pos += 1;
                }
            }
            let s = src[start..*pos].to_string();
            if *pos < len {
                *pos += 1;
            }
            items.push(TclVal::Atom(s));
            continue;
        }
        let start = *pos;
        while *pos < len
            && !bytes[*pos].is_ascii_whitespace()
            && (!stop_at_brace || bytes[*pos] != b'}')
        {
            *pos += 1;
        }
        if *pos > start {
            items.push(TclVal::Atom(src[start..*pos].to_string()));
        }
    }
    if stop_at_brace {
        return Err("Unclosed '{' in TML file".to_string());
    }
    Ok(items)
}

pub fn inspect_tml_str(input: &str) -> Result<Vec<ImportedSignCandidate>, String> {
    let top = parse_tcl_list(input)?;
    let mut code_map: HashMap<String, String> = HashMap::new();
    let mut glyphs: Vec<(String, &[TclVal])> = Vec::new();

    for val in &top {
        let Some(elt) = val.as_list() else {
            continue;
        };
        let Some(head) = elt.first().and_then(TclVal::as_str) else {
            continue;
        };
        if head == "HasCode" && elt.len() >= 10 {
            if let (Some(u), Some(m), Some(id), Some(mdc)) = (
                elt[6].as_java_int(),
                elt[7].as_java_int(),
                elt[8].as_java_int(),
                elt[9].as_str(),
            ) {
                code_map.insert(format!("UG{u}M{m}N{id}"), mdc.to_string());
            }
        } else if head == "Glyph" && elt.len() >= 7 {
            if let (Some(u), Some(m), Some(id), Some(g)) = (
                elt[1].as_java_int(),
                elt[2].as_java_int(),
                elt[3].as_java_int(),
                elt[6].as_list(),
            ) {
                glyphs.push((format!("UG{u}M{m}N{id}"), g));
            }
        }
    }

    let mut out = Vec::new();
    for (std_code, glyph_elt) in glyphs {
        let mut segments = Vec::new();
        for contour_val in glyph_elt.iter().skip(6) {
            let Some(contour) = contour_val.as_list() else {
                continue;
            };
            if contour.len() < 4 {
                continue;
            }
            let (Some(sx), Some(sy)) = (contour[2].as_f64(), contour[3].as_f64()) else {
                continue;
            };
            let mut contour_segments = vec![PathSegment::M(sx, -sy)];
            let mut idx = 4usize;
            while idx < contour.len() {
                if let Some(sub) = contour[idx].as_list() {
                    if let Some(op) = sub.first().and_then(TclVal::as_str) {
                        if op == "s" && sub.len() >= 7 {
                            if let (Some(c1x), Some(c1y), Some(c2x), Some(c2y), Some(x), Some(y)) = (
                                sub[1].as_f64(),
                                sub[2].as_f64(),
                                sub[3].as_f64(),
                                sub[4].as_f64(),
                                sub[5].as_f64(),
                                sub[6].as_f64(),
                            ) {
                                contour_segments.push(PathSegment::C(c1x, -c1y, c2x, -c2y, x, -y));
                            }
                        } else if op == "l" && sub.len() >= 3 {
                            if let (Some(x), Some(y)) = (sub[1].as_f64(), sub[2].as_f64()) {
                                contour_segments.push(PathSegment::L(x, -y));
                            }
                        }
                    }
                    idx += 1;
                } else if let Some(op) = contour[idx].as_str() {
                    if op == "s" && idx + 6 < contour.len() {
                        if let (Some(c1x), Some(c1y), Some(c2x), Some(c2y), Some(x), Some(y)) = (
                            contour[idx + 1].as_f64(),
                            contour[idx + 2].as_f64(),
                            contour[idx + 3].as_f64(),
                            contour[idx + 4].as_f64(),
                            contour[idx + 5].as_f64(),
                            contour[idx + 6].as_f64(),
                        ) {
                            contour_segments.push(PathSegment::C(c1x, -c1y, c2x, -c2y, x, -y));
                        }
                        idx += 7;
                    } else if op == "l" && idx + 2 < contour.len() {
                        if let (Some(x), Some(y)) =
                            (contour[idx + 1].as_f64(), contour[idx + 2].as_f64())
                        {
                            contour_segments.push(PathSegment::L(x, -y));
                        }
                        idx += 3;
                    } else {
                        idx += 1;
                    }
                } else {
                    idx += 1;
                }
            }
            contour_segments.push(PathSegment::Z);
            let positive = contour[1].as_str() == Some("P");
            orient_contour(&mut contour_segments, positive);
            segments.extend(contour_segments);
        }

        if let Ok((normalized, w, h)) = normalize_segments(&segments) {
            let d = path_to_string(&normalized);
            let code = code_map.get(&std_code).cloned().unwrap_or(std_code);
            out.push(ImportedSignCandidate {
                suggested_code: code,
                svg: build_normalized_svg(w, h, &d, false),
                width: w,
                height: h,
                even_odd: false,
            });
        }
    }

    if out.is_empty() {
        return Err("No drawable glyphs found in TML file".to_string());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_relative_svg_paths_arcs_and_shapes() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 180 180">
            <g transform="translate(10, 10)">
                <path d="M0 0 h100 v100 l-50 20 q-25 -10 -50 0 s-10 -20 0 -40 z" fill-rule="evenodd"/>
                <circle cx="50" cy="50" r="10"/>
            </g>
        </svg>"#;
        let (shape, w, h) = svg_bytes_to_shape_and_size(svg).unwrap();
        assert!(shape.even_odd);
        assert!((h - 18.0).abs() < 1e-3);
        assert!(w > 0.0 && w <= 20.0);
        assert!(shape.d.contains('C'));
        assert!(shape.d.contains('Q'));
    }

    #[test]
    fn converts_svg_arc_command() {
        let segs = parse_full_svg_path("M 0 10 A 10 10 0 0 1 20 10 Z");
        assert!(segs.iter().any(|s| matches!(s, PathSegment::C(..))));
    }

    #[test]
    fn raw_svg_extraction_can_ignore_transforms() {
        let svg = r#"<svg><g transform="translate(10 20)"><path d="M1 2 L3 4"/></g></svg>"#;
        let (raw, _) = extract_svg_segments_raw(svg, false).unwrap();
        let (transformed, _) = extract_svg_segments_raw(svg, true).unwrap();

        assert!(matches!(raw.first(), Some(PathSegment::M(x, y)) if *x == 1.0 && *y == 2.0));
        assert!(matches!(
            transformed.first(),
            Some(PathSegment::M(x, y)) if *x == 11.0 && *y == 22.0
        ));
    }

    #[test]
    fn parses_synthetic_bzr_font() {
        let mut bzr = Vec::new();
        // header size = 10.0, font_name = "T"
        bzr.extend_from_slice(&[10, 0, 0]);
        bzr.push(1);
        bzr.push(b'T');
        // BOC 'b', char_code = 65 ('A'), width=1, llx=0, lly=0, urx=1, ury=2
        bzr.push(b'b');
        bzr.push(b'A');
        bzr.extend_from_slice(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 2, 0, 0]);
        // START_PATH (0, 0) -> LINE (1, 0) -> LINE (1, 2) -> LINE (0, 2) -> EOC
        bzr.push(b'p');
        bzr.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        bzr.push(b'l');
        bzr.extend_from_slice(&[1, 0, 0, 0, 0, 0]);
        bzr.push(b'l');
        bzr.extend_from_slice(&[1, 0, 0, 2, 0, 0]);
        bzr.push(b'l');
        bzr.extend_from_slice(&[0, 0, 0, 2, 0, 0]);
        bzr.push(b'e');
        // POST + bbox (0,0,1,2)
        bzr.push(b'P');
        bzr.extend_from_slice(&[0, 0, 0, 0, 0, 0, 1, 0, 0, 2, 0, 0]);

        let candidates = inspect_bzr_bytes(&bzr).unwrap();
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].suggested_code, "bzr_A");
        assert!((candidates[0].width - 10.0).abs() < 1e-3);
        assert!((candidates[0].height - 20.0).abs() < 1e-3);
    }

    #[test]
    fn parses_synthetic_tml_font() {
        let tml = r#"
            {HasCode 0 0 0 0 0 1.0 2.0 3.0 Z99}
            {Glyph 1.0 2.0 3.0 0 0 { 0 0 0 0 0 0 { 0 P 0 0 {l 10 0} {l 10 18} {l 0 18} } }}
        "#;
        let candidates = inspect_tml_str(tml).unwrap();
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].suggested_code, "Z99");
        assert!(!candidates[0].even_odd);
        assert!((candidates[0].width - 10.0).abs() < 1e-3);
        assert!((candidates[0].height - 18.0).abs() < 1e-3);
    }

    #[test]
    fn tml_positive_and_negative_contours_use_opposite_winding() {
        let tml = r#"
            {Glyph 1 2 3 0 0 { 0 0 0 0 0 0
                { 0 P 0 0 {l 20 0} {l 20 20} {l 0 20} }
                { 0 N 5 5 {l 10 0} {l 10 10} {l 0 10} }
            }}
        "#;
        let candidate = inspect_tml_str(tml).unwrap().remove(0);
        let (segments, even_odd) = extract_svg_segments(&candidate.svg).unwrap();
        let mut contours = Vec::new();
        let mut contour = Vec::new();
        for segment in segments {
            if matches!(segment, PathSegment::M(..)) && !contour.is_empty() {
                contours.push(std::mem::take(&mut contour));
            }
            contour.push(segment);
        }
        if !contour.is_empty() {
            contours.push(contour);
        }

        assert!(!even_odd);
        assert_eq!(contours.len(), 2);
        assert!(contour_signed_area(&contours[0]) * contour_signed_area(&contours[1]) < 0.0);
    }

    #[test]
    fn saves_user_glyph_svg_to_directory() {
        let dir = std::env::temp_dir().join(format!("jsesh_sign_import_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let raw_svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 18"><rect x="0" y="0" width="10" height="18"/></svg>"#;
        let saved = save_user_glyph_svg(&dir, "Z99", raw_svg).unwrap();
        assert!(saved.exists());
        assert_eq!(saved.file_name().and_then(|s| s.to_str()), Some("Z99.svg"));
        assert!(save_user_glyph_svg(&dir, "../bad", raw_svg).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn external_entity_and_dtd_paths_are_not_resolved() {
        let dir = std::env::temp_dir().join(format!("jsesh_svg_sec_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let secret = dir.join("secret.txt");
        std::fs::write(&secret, "<path d='M 0 0 L 999 999 Z'/>SECRET-CONTENT").unwrap();
        let uri = format!("file://{}", secret.display());
        let svg = format!(
            "<?xml version='1.0'?>\n\
             <!DOCTYPE svg [\
             <!ENTITY x SYSTEM '{uri}'>\
             <!ENTITY injected \"<path d='M 0 0 L 500 500 Z'/>\">\
             ]>\n\
             <svg xmlns='http://www.w3.org/2000/svg' width='1000' height='1800'>\
             <desc>&x;&injected;</desc>\
             <path d='M 0 0 L 1000 0 L 1000 1800 L 0 1800 Z'/>\
             </svg>"
        );
        let (shape, w, h) = svg_bytes_to_shape_and_size_java(svg.as_bytes()).unwrap();
        assert!((w - 10.0).abs() < 1e-3);
        assert!((h - 18.0).abs() < 1e-3);
        assert!(!shape.d.contains("5 5"), "DTD entity path leaked into shape: {}", shape.d);
        assert!(!shape.d.contains("9.99"), "External entity leaked into shape: {}", shape.d);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn entity_expansion_bomb_is_bounded_and_fast() {
        let mut svg = String::from("<?xml version='1.0'?>\n<!DOCTYPE svg [<!ENTITY a0 'aaaaaaaaaa'>");
        for i in 1..=12 {
            svg.push_str(&format!("<!ENTITY a{i} '"));
            for _ in 0..10 {
                svg.push_str(&format!("&a{};", i - 1));
            }
            svg.push_str("'>");
        }
        svg.push_str(
            "]>\n<svg xmlns='http://www.w3.org/2000/svg'><desc>&a12;</desc>\
             <path d='M 0 0 L 1000 0 L 1000 1800 L 0 1800 Z'/></svg>",
        );
        let start = std::time::Instant::now();
        let (shape, w, h) = svg_bytes_to_shape_and_size_java(svg.as_bytes()).unwrap();
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
        assert!(!shape.d.is_empty());
        assert!((w - 10.0).abs() < 1e-3);
        assert!((h - 18.0).abs() < 1e-3);
    }

    #[test]
    fn plain_svg_with_cdata_or_doctype_still_works() {
        let svg = "<?xml version='1.0'?>\n\
                   <!DOCTYPE svg PUBLIC '-//W3C//DTD SVG 1.1//EN' 'http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd'>\n\
                   <svg xmlns='http://www.w3.org/2000/svg' width='1000' height='1800'>\
                   <![CDATA[<path d='M 0 0 L 5 5'/>]]>\
                   <path d='M 0 0 L 1000 0 L 1000 1800 L 0 1800 Z'/>\
                   </svg>";
        let (shape, w, h) = svg_bytes_to_shape_and_size_java(svg.as_bytes()).unwrap();
        assert!(!shape.d.is_empty());
        assert!((w - 10.0).abs() < 1e-3);
        assert!((h - 18.0).abs() < 1e-3);
    }
}
