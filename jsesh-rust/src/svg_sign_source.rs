//! Port of the Java chain that turns an SVG file into the `rendering` data
//! of an embedded sign: `jsesh.glyphs.signsource.SVGSignSource`,
//! `jsesh.glyphs.shape.ShapeChar` (`setShape`/`fixShape`/`scaleToHeight`,
//! `getSignArea`, `writeSVGPath`), `jsesh.glyphs.shape.LigatureZoneBuilder`
//! and `jsesh.document.embeddedsigns.EmbeddedSignShapes.renderingData`.
//!
//! The geometry goes through [`crate::awt_geom`], a port of the OpenJDK
//! classes Java uses (`Area`, `BasicStroke`, `GeneralPath`...), so that the
//! JSON written in a `.gly` header is the same, byte for byte, as JSesh's.
//!
//! Java's quirks are kept on purpose: transforms are ignored, an arc's `y`
//! uses `ry` twice, a degree angle is
//! used as radians, the third automatic zone is always dropped, and any
//! error while reading the SVG gives a 14×14 square.
//!
//! Known limits: the SVG must be UTF-8, UTF-16 (with a byte order mark),
//! ISO-8859-1, windows-1252, US-ASCII, or only ASCII bytes; Java would
//! also read non-ASCII text in other declared encodings.
//! Numbers in hexadecimal floating-point notation are refused, which Java
//! would read.

use crate::awt_geom::area::Area;
use crate::awt_geom::curve::{SEG_CLOSE, SEG_CUBICTO, SEG_LINETO, SEG_MOVETO, SEG_QUADTO};
use crate::awt_geom::path::{flatten, Path2D, Segment, WIND_NON_ZERO};
use crate::awt_geom::java_math as sm;
use crate::awt_geom::stroker::{create_stroked_shape, CAP_SQUARE, JOIN_MITER};

const INKSCAPE_NAMESPACE: &str = "http://www.inkscape.org/namespaces/inkscape";

/// A ligature zone (`jsesh.glyphs.shape.LigatureZone`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JavaZone {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// `s`, `c` or `e`.
    pub horizontal: char,
    /// `t`, `c` or `b`.
    pub vertical: char,
}

impl JavaZone {
    fn new(x: f64, y: f64, w: f64, h: f64) -> JavaZone {
        JavaZone {
            x,
            y,
            w,
            h,
            horizontal: 'c',
            vertical: 'c',
        }
    }
}

/// `jsesh.glyphs.shape.ShapeChar`, the parts used for embedded signs.
#[derive(Debug, Clone)]
pub struct ShapeChar {
    /// A `Path2D.Double` once set.
    pub shape: Path2D,
    /// x, y, width, height.
    pub bbox: [f64; 4],
    pub zones: Option<[Option<JavaZone>; 3]>,
}

impl ShapeChar {
    fn new() -> ShapeChar {
        ShapeChar {
            shape: Path2D::new_double(WIND_NON_ZERO),
            bbox: [0.0; 4],
            zones: None,
        }
    }

    fn set_zone(&mut self, i: usize, z: Option<JavaZone>) {
        let zones = self.zones.get_or_insert([None, None, None]);
        zones[i] = z;
    }

    fn set_shape(&mut self, shape: Path2D) {
        self.shape = shape;
        self.fix_shape();
    }

    fn fix_shape(&mut self) {
        let as_double = self.shape.map_coords(false, |x, y| (x, y));
        let flat = flatten(&as_double.segments(), 0.01, 10);
        let mut p = Path2D::new_double(WIND_NON_ZERO);
        // The flattened path always starts with a move.
        let _ = p.append(&flat, false);
        let r = path_bounds(&p.segments());
        let (min_x, min_y) = (r[0], r[1]);
        let max_x = r[0] + r[2];
        let max_y = r[1] + r[3];
        let tx = -min_x;
        let ty = -min_y;
        self.shape = if tx != 0.0 || ty != 0.0 {
            self.shape.map_coords(false, |x, y| (x + tx, y + ty))
        } else {
            self.shape.map_coords(false, |x, y| (x, y))
        };
        if let Some(zones) = &mut self.zones {
            for z in zones.iter_mut().flatten() {
                z.x -= min_x;
                z.y -= min_y;
            }
        }
        // setBBox(0, maxY - minY, maxX - minX, 0)
        let urx = max_x - min_x;
        let lly = max_y - min_y;
        self.bbox = [0.0, 0.0, urx - 0.0, lly - 0.0];
    }

    fn scale_to_height(&mut self, h: f64) {
        let s = h / self.bbox[3];
        self.scale_glyph(s);
    }

    fn scale_glyph(&mut self, scale: f64) {
        if let Some(zones) = &mut self.zones {
            for z in zones.iter_mut().flatten() {
                z.x *= scale;
                z.y *= scale;
                z.w *= scale;
                z.h *= scale;
            }
        }
        let shape = if scale != 1.0 {
            self.shape.map_coords(false, |x, y| (scale * x, scale * y))
        } else {
            self.shape.map_coords(false, |x, y| (x, y))
        };
        self.set_shape(shape);
    }

    /// `getSignArea(0, 0, 1, 1, 0)`: the union of the areas of each
    /// subpath.
    fn sign_area(&self) -> Result<Area, String> {
        let mut s1 = Area::new();
        let mut current: Option<Path2D> = None;
        for seg in self.shape.segments() {
            let c = seg.coords;
            match seg.kind {
                SEG_CLOSE => {
                    let mut cur = current.take().ok_or("close without a path")?;
                    cur.close_path()?;
                    s1.add(&Area::from_segments(&cur.segments(), cur.winding_rule)?)?;
                }
                SEG_CUBICTO => current
                    .as_mut()
                    .ok_or("curve without a path")?
                    .curve_to(c[0], c[1], c[2], c[3], c[4], c[5])?,
                SEG_LINETO => current
                    .as_mut()
                    .ok_or("line without a path")?
                    .line_to(c[0], c[1])?,
                SEG_MOVETO => {
                    if let Some(cur) = current.take() {
                        s1.add(&Area::from_segments(&cur.segments(), cur.winding_rule)?)?;
                    }
                    let mut cur = Path2D::new_double(self.shape.winding_rule);
                    cur.move_to(c[0], c[1]);
                    current = Some(cur);
                }
                SEG_QUADTO => current
                    .as_mut()
                    .ok_or("quad without a path")?
                    .quad_to(c[0], c[1], c[2], c[3])?,
                _ => {}
            }
        }
        if let Some(cur) = current {
            s1.add(&Area::from_segments(&cur.segments(), cur.winding_rule)?)?;
        }
        Ok(s1)
    }

    /// `writeSVGPath(out, precision 4)`.
    pub fn svg_path(&self) -> String {
        let mut out = String::new();
        for seg in self.shape.segments() {
            let n = match seg.kind {
                SEG_CLOSE => {
                    out.push_str(" Z ");
                    continue;
                }
                SEG_CUBICTO => {
                    out.push_str(" C ");
                    6
                }
                SEG_LINETO => {
                    out.push_str(" L ");
                    2
                }
                SEG_MOVETO => {
                    out.push_str(" M ");
                    2
                }
                SEG_QUADTO => {
                    out.push_str(" Q ");
                    4
                }
                _ => 0,
            };
            for v in &seg.coords[..n] {
                out.push_str(&decimal_format_4(*v));
                out.push(' ');
            }
        }
        java_trim(&out).to_string()
    }
}

/// `Path2D.getBounds2D()` of a path of lines: x, y, width, height.
fn path_bounds(segments: &[Segment]) -> [f64; 4] {
    let mut bounds: Option<[f64; 4]> = None;
    let (mut start_x, mut start_y) = (0.0, 0.0);
    for s in segments {
        let (end_x, end_y);
        match s.kind {
            SEG_MOVETO => {
                if bounds.is_none() {
                    bounds = Some([s.coords[0], s.coords[0], s.coords[1], s.coords[1]]);
                }
                start_x = s.coords[0];
                start_y = s.coords[1];
                end_x = start_x;
                end_y = start_y;
            }
            SEG_LINETO => {
                end_x = s.coords[0];
                end_y = s.coords[1];
            }
            SEG_CLOSE => {
                end_x = start_x;
                end_y = start_y;
            }
            // Only lines here: the path is flattened.
            _ => continue,
        }
        if let Some(b) = &mut bounds {
            if end_x < b[0] {
                b[0] = end_x;
            }
            if end_x > b[1] {
                b[1] = end_x;
            }
            if end_y < b[2] {
                b[2] = end_y;
            }
            if end_y > b[3] {
                b[3] = end_y;
            }
        }
    }
    match bounds {
        Some(b) => [b[0], b[2], b[1] - b[0], b[3] - b[2]],
        None => [0.0; 4],
    }
}

/// Java's `String.trim()`: removes the characters up to U+0020 at both ends.
fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// Java's `Double.toString(v)`.
pub fn java_double_to_string(v: f64) -> String {
    if v.is_nan() {
        return "NaN".to_string();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0.0" } else { "0.0" }.to_string();
    }
    let (mut digits, e) = shortest_digits(v);
    while digits.len() > 1 && digits.last() == Some(&0) {
        digits.pop();
    }
    let ds: String = digits.iter().map(|d| char::from(b'0' + d)).collect();
    let n = ds.len() as i32;
    let sign = if v < 0.0 { "-" } else { "" };
    let m = v.abs();
    if (1e-3..1e7).contains(&m) {
        if e <= 0 {
            format!("{sign}0.{}{ds}", "0".repeat((-e) as usize))
        } else if e >= n {
            format!("{sign}{ds}{}.0", "0".repeat((e - n) as usize))
        } else {
            format!("{sign}{}.{}", &ds[..e as usize], &ds[e as usize..])
        }
    } else {
        let rest = if n > 1 { &ds[1..] } else { "0" };
        format!("{sign}{}.{rest}E{}", &ds[..1], e - 1)
    }
}

/// The digits of `|v|` that `Double.toString` uses, and the exponent `e`
/// such that `|v|` = 0.d1d2d3... × 10^e (`v` finite, not zero).
///
/// Java's rule: among the decimals of minimal length that read back as `v`
/// (of length 1 or 2 when that length is 1), the closest to `v`, or the one
/// with an even last digit if two are as close.
fn shortest_digits(v: f64) -> (Vec<u8>, i32) {
    let m = v.abs();
    let reads_back = |sig: u64, q: i32| format!("{sig}e{q}").parse::<f64>() == Ok(m);
    // The decimal of `len` digits closest to m (ties to even), as sig × 10^q.
    let closest = |len: usize| -> (u64, i32) {
        let e = format!("{:.*e}", len - 1, m);
        let (mantissa, exp) = e.split_once('e').expect("float exponent");
        let exp: i32 = exp.parse().expect("float exponent");
        let sig: u64 = mantissa.replace('.', "").parse().expect("digits");
        (sig, exp - (len as i32 - 1))
    };
    let find = |len: usize| -> Option<(u64, i32)> {
        let (sig, q) = closest(len);
        if reads_back(sig, q) {
            return Some((sig, q));
        }
        // The closest one is outside the rounding interval: the nearest on
        // the other side of m may still be inside.
        [sig.wrapping_sub(1), sig + 1]
            .into_iter()
            .filter(|s| *s != 0 && *s != u64::MAX)
            .find(|s| reads_back(*s, q))
            .map(|s| (s, q))
    };
    let mut found = None;
    for len in 1..=17 {
        if let Some(c) = find(len) {
            found = Some(if len == 1 { find(2).unwrap_or(c) } else { c });
            break;
        }
    }
    let (mut sig, mut q) = found.unwrap_or_else(|| closest(17));
    while sig % 10 == 0 && sig != 0 {
        sig /= 10;
        q += 1;
    }
    let digits: Vec<u8> = sig.to_string().bytes().map(|c| c - b'0').collect();
    let e = q + digits.len() as i32;
    (digits, e)
}

/// Compares the decimal 0.`digits` × 10^`exp` with `|v|`, exactly.
fn compare_decimal_with(digits: &[u8], exp: i32, v: f64) -> std::cmp::Ordering {
    // 800 significant digits hold any double exactly.
    let exact = format!("{:.800e}", v.abs());
    let (mantissa, e) = exact.split_once('e').expect("float exponent");
    let e: i32 = e.parse::<i32>().expect("float exponent") + 1;
    if exp != e {
        return exp.cmp(&e);
    }
    let exact_digits: Vec<u8> = mantissa.bytes().filter(|c| *c != b'.').map(|c| c - b'0').collect();
    let n = exact_digits.len().max(digits.len());
    for i in 0..n {
        let a = digits.get(i).copied().unwrap_or(0);
        let b = exact_digits.get(i).copied().unwrap_or(0);
        if a != b {
            return a.cmp(&b);
        }
    }
    std::cmp::Ordering::Equal
}

/// `new DecimalFormat("#.####")` with `.` and `-`, rounding half-even, as
/// `java.text.DigitList` does it: from the shortest digits of the value
/// (so a large number ends with zeros, like `Double.toString`'s digits),
/// knowing whether those digits are exact or were rounded up.
pub fn decimal_format_4(v: f64) -> String {
    const MAX_FRACTION: i32 = 4;
    if v.is_nan() {
        return "NaN".to_string();
    }
    let negative = v.is_sign_negative();
    if v.is_infinite() {
        return if negative { "-\u{221e}" } else { "\u{221e}" }.to_string();
    }
    let mut digits: Vec<u8>;
    let mut decimal_at: i32;
    if v == 0.0 {
        digits = Vec::new();
        decimal_at = 0;
    } else {
        let (d, e) = shortest_digits(v);
        let ord = compare_decimal_with(&d, e, v);
        let exact = ord == std::cmp::Ordering::Equal;
        let rounded_up = ord == std::cmp::Ordering::Greater;
        digits = d;
        decimal_at = e;
        while digits.len() > 1 && digits[digits.len() - 1] == 0 {
            digits.pop();
        }
        // shouldRoundUp(maximumDigits) for HALF_EVEN.
        let should_round_up = |digits: &[u8], max: usize| -> bool {
            if max >= digits.len() {
                return false;
            }
            match digits[max] {
                d if d > 5 => true,
                5 => {
                    if max == digits.len() - 1 {
                        if exact {
                            max > 0 && digits[max - 1] % 2 != 0
                        } else {
                            !rounded_up
                        }
                    } else {
                        digits[max + 1..].iter().any(|d| *d != 0)
                    }
                }
                _ => false,
            }
        };
        if -decimal_at > MAX_FRACTION {
            digits.clear();
        } else if -decimal_at == MAX_FRACTION {
            if should_round_up(&digits, 0) {
                digits = vec![1];
                decimal_at += 1;
            } else {
                digits.clear();
            }
        } else {
            let max = MAX_FRACTION + decimal_at;
            if max >= 0 && (max as usize) < digits.len() {
                let mut max = max as usize;
                if should_round_up(&digits, max) {
                    // roundUp
                    loop {
                        if max == 0 {
                            digits[0] = 1;
                            decimal_at += 1;
                            max = 1;
                            break;
                        }
                        max -= 1;
                        if digits[max] != 9 {
                            digits[max] += 1;
                            max += 1;
                            break;
                        }
                    }
                }
                digits.truncate(max);
                while digits.len() > 1 && digits[digits.len() - 1] == 0 {
                    digits.pop();
                }
            }
        }
        if digits.iter().all(|d| *d == 0) {
            digits.clear();
        }
    }
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    if digits.is_empty() {
        out.push('0');
        return out;
    }
    // Integer part.
    if decimal_at <= 0 {
        out.push('0');
    } else {
        for i in 0..decimal_at as usize {
            out.push((b'0' + digits.get(i).copied().unwrap_or(0)) as char);
        }
    }
    // Fraction part.
    let first_fraction = decimal_at.max(0);
    if (first_fraction as usize) < digits.len() || decimal_at < 0 {
        let mut frac = String::new();
        let mut i = decimal_at;
        while i < 0 {
            frac.push('0');
            i += 1;
        }
        for d in &digits[first_fraction as usize..] {
            frac.push((b'0' + d) as char);
        }
        let frac = frac.trim_end_matches('0');
        if !frac.is_empty() {
            out.push('.');
            out.push_str(frac);
        }
    }
    out
}

/// `BigDecimal.valueOf(v).setScale(4, HALF_UP).stripTrailingZeros()
/// .toPlainString()`: rounds `Double.toString(v)`'s digits, not the binary
/// value.
pub fn big_decimal_number(v: f64) -> Result<String, String> {
    if !v.is_finite() {
        return Err("Infinite or NaN".to_string());
    }
    if v == 0.0 {
        return Ok("0".to_string());
    }
    // Double.toString's digits: value = 0.d1d2d3... * 10^point.
    let (digit_values, point) = shortest_digits(v);
    let digits: String = digit_values.iter().map(|d| (b'0' + d) as char).collect();
    let negative = v < 0.0;
    // Digits up to 4 decimals, and the first dropped digit.
    let keep = point + 4;
    let digit_at = |i: i32| -> u32 {
        if i < 0 || i as usize >= digits.len() {
            0
        } else {
            digits.as_bytes()[i as usize] as u32 - '0' as u32
        }
    };
    // Integer made of all the kept digits (scale 4).
    let mut kept: Vec<u32> = Vec::new();
    if keep > 0 {
        for i in 0..keep {
            kept.push(digit_at(i));
        }
    }
    let round_up = keep >= 0 && digit_at(keep) >= 5 || (keep < 0 && false);
    if round_up {
        let mut i = kept.len();
        let mut carry = true;
        while carry && i > 0 {
            i -= 1;
            if kept[i] == 9 {
                kept[i] = 0;
            } else {
                kept[i] += 1;
                carry = false;
            }
        }
        if carry {
            kept.insert(0, 1);
        }
    }
    // Split into integer and 4 fraction digits.
    while kept.len() < 5 {
        kept.insert(0, 0);
    }
    let split = kept.len() - 4;
    let int_part: String = kept[..split]
        .iter()
        .map(|d| char::from_digit(*d, 10).unwrap())
        .collect();
    let int_part = int_part.trim_start_matches('0');
    let int_part = if int_part.is_empty() { "0" } else { int_part };
    let frac: String = kept[split..]
        .iter()
        .map(|d| char::from_digit(*d, 10).unwrap())
        .collect();
    let frac = frac.trim_end_matches('0');
    let is_zero = int_part == "0" && frac.is_empty();
    let mut out = String::new();
    if negative && !is_zero {
        out.push('-');
    }
    out.push_str(int_part);
    if !frac.is_empty() {
        out.push('.');
        out.push_str(frac);
    }
    Ok(out)
}

// ---------------------------------------------------------------------
// Java number parsing
// ---------------------------------------------------------------------

/// `Float.parseFloat` / `Double.parseDouble` for decimal notation.
fn java_parse_float_str(s: &str) -> Result<f64, String> {
    let t = java_trim(s);
    let err = || format!("For input string: \"{s}\"");
    let (sign, body) = match t.as_bytes().first() {
        Some(b'+') => ("", &t[1..]),
        Some(b'-') => ("-", &t[1..]),
        _ => ("", t),
    };
    if body == "NaN" {
        return Ok(f64::NAN);
    }
    if body == "Infinity" {
        return Ok(if sign == "-" {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        });
    }
    let body = body
        .strip_suffix(['f', 'F', 'd', 'D'])
        .unwrap_or(body);
    if body.is_empty()
        || !body
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
        || !body.starts_with(|c: char| c.is_ascii_digit() || c == '.')
    {
        return Err(err());
    }
    Ok(f64::NAN).and_then(|_: f64| {
        let full = format!("{sign}{body}");
        full.parse::<f64>().map_err(|_| err())
    })
}

fn java_parse_float(s: &str) -> Result<f32, String> {
    java_parse_float_str(s)?;
    let t = java_trim(s);
    let (sign, body) = match t.as_bytes().first() {
        Some(b'+') => ("", &t[1..]),
        Some(b'-') => ("-", &t[1..]),
        _ => ("", t),
    };
    if body == "NaN" {
        return Ok(f32::NAN);
    }
    if body == "Infinity" {
        return Ok(if sign == "-" {
            f32::NEG_INFINITY
        } else {
            f32::INFINITY
        });
    }
    let body = body
        .strip_suffix(['f', 'F', 'd', 'D'])
        .unwrap_or(body);
    format!("{sign}{body}")
        .parse::<f32>()
        .map_err(|_| format!("For input string: \"{s}\""))
}

fn java_parse_double(s: &str) -> Result<f64, String> {
    java_parse_float_str(s)
}

fn java_parse_int(s: &str) -> Result<i32, String> {
    s.parse::<i32>()
        .map_err(|_| format!("For input string: \"{s}\""))
}

/// `String.split` with a literal separator: trailing empty strings removed.
fn java_split<'a>(s: &'a str, sep: &str) -> Vec<&'a str> {
    if !s.contains(sep) {
        return vec![s];
    }
    let mut v: Vec<&str> = s.split(sep).collect();
    while v.last() == Some(&"") {
        v.pop();
    }
    v
}

/// `label.split("; *")`.
fn java_split_semicolon_spaces(s: &str) -> Vec<String> {
    if !s.contains(';') {
        return vec![s.to_string()];
    }
    let mut v: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == ';' {
            v.push(std::mem::take(&mut cur));
            while chars.peek() == Some(&' ') {
                chars.next();
            }
        } else {
            cur.push(c);
        }
    }
    v.push(cur);
    while v.last().map(String::is_empty) == Some(true) {
        v.pop();
    }
    v
}

// ---------------------------------------------------------------------
// SVG reading (SVGSignSource.SVGReader)
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct Style {
    black_paint: bool,
    filled: bool,
    outlined: bool,
    stroke_width: f32,
}

impl Style {
    fn root() -> Style {
        Style {
            black_paint: true,
            filled: true,
            outlined: false,
            stroke_width: 0.0,
        }
    }

    fn new(parent: Option<&Style>, node: &roxmltree::Node) -> Result<Style, String> {
        let mut s = parent.copied().unwrap_or_else(Style::root);
        if let Some(style_def) = attr(node, "style") {
            s.parse_style_def(style_def)?;
        }
        s.parse_attributes(node)?;
        Ok(s)
    }

    fn parse_attributes(&mut self, node: &roxmltree::Node) -> Result<(), String> {
        if let Some(fill) = attr(node, "fill") {
            if fill == "none" {
                self.filled = false;
            } else {
                self.black_paint = fill.starts_with("#000000")
                    || fill == "black"
                    || fill.starts_with("rgb(0,0,0")
                    || fill.starts_with("currentColor");
            }
        }
        match attr(node, "stroke") {
            Some("none") => self.outlined = false,
            Some(_) => self.outlined = true,
            None => {}
        }
        if let Some(w) = attr(node, "stroke-width") {
            let chars: Vec<char> = w.chars().collect();
            if chars.is_empty() {
                self.stroke_width = 0.0;
            } else {
                let mut end = chars.len() as isize - 1;
                while end >= 0 && !chars[end as usize].is_ascii_digit() {
                    end -= 1;
                }
                let sub: String = chars[..(end + 1) as usize].iter().collect();
                self.stroke_width = java_parse_float(&sub)?;
            }
        }
        Ok(())
    }

    fn parse_style_def(&mut self, style_def: &str) -> Result<(), String> {
        if style_def.contains("fill:none") {
            self.filled = false;
        } else if style_def.contains("fill:") {
            self.filled = true;
            self.black_paint = style_def.contains("fill:#000000")
                || style_def.contains("fill:rgb(0,0,0)")
                || style_def.contains("fill:black");
        }
        if style_def.contains("stroke:none") {
            self.outlined = false;
        } else if style_def.contains("stroke:") {
            self.outlined = true;
        }
        let chars: Vec<char> = style_def.chars().collect();
        if let Some(i) = find_chars(&chars, "stroke-width:", 0) {
            let mut i = find_chars(&chars, ":", i).ok_or("no colon")? + 1;
            let mut end = match find_chars(&chars, ";", i) {
                Some(e) => e as isize,
                None => chars.len() as isize - 1,
            };
            loop {
                if end < 0 || end as usize >= chars.len() {
                    return Err("String index out of range".to_string());
                }
                if chars[end as usize].is_ascii_digit() {
                    break;
                }
                end -= 1;
            }
            if (end + 1) < i as isize {
                return Err("begin > end".to_string());
            }
            if i > chars.len() {
                i = chars.len();
            }
            let width_def: String = chars[i..(end + 1) as usize].iter().collect();
            self.stroke_width = java_parse_float(&width_def)?;
        }
        Ok(())
    }
}

fn find_chars(chars: &[char], pat: &str, from: usize) -> Option<usize> {
    let p: Vec<char> = pat.chars().collect();
    if p.is_empty() || from > chars.len() {
        return None;
    }
    (from..=chars.len().saturating_sub(p.len())).find(|&i| i + p.len() <= chars.len() && chars[i..i + p.len()] == p[..])
}

/// `attributes.getValue("", name)` (or `getValue(name)`): an attribute
/// without namespace.
fn attr<'a>(node: &roxmltree::Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attributes()
        .find(|a| a.namespace().is_none() && a.name() == name)
        .map(|a| a.value())
}

struct SvgReader {
    zone_name: Option<String>,
    zones: Option<[Option<JavaZone>; 2]>,
    area: Area,
    in_pattern: bool,
    clip_path_depth: i32,
}

impl SvgReader {
    fn element(&mut self, node: roxmltree::Node, parent_style: Option<&Style>) -> Result<(), String> {
        let style = Style::new(parent_style, &node)?;
        let local = node.tag_name().name();
        match local {
            "a" => {
                self.zone_name = node
                    .attributes()
                    .find(|a| a.name() == "title")
                    .map(|a| a.value().to_string());
            }
            "rect" => {
                if attr(&node, "id").is_some_and(|id| id.starts_with("zone")) {
                    self.zone_name = attr(&node, "id").map(str::to_string);
                    self.define_zone(&node)?;
                    self.zone_name = None;
                } else if self.zone_name.is_some() {
                    self.define_zone(&node)?;
                }
            }
            "path" => {
                let d = attr(&node, "d").ok_or("path without d")?;
                if let Some(sub_path) = parse_path(d)? {
                    self.add_path_to_area(&style, &sub_path)?;
                }
            }
            "polygon" => {
                if let Some(points) = attr(&node, "points") {
                    let mut sub_path = Path2D::new_float(WIND_NON_ZERO);
                    let mut complete = true;
                    for (i, p) in java_split(points, " ").iter().enumerate() {
                        let coords = java_split(p, ",");
                        if coords.len() != 2 {
                            complete = false;
                            break;
                        }
                        let x = java_parse_float(coords[0])? as f64;
                        let y = java_parse_float(coords[1])? as f64;
                        if i == 0 {
                            sub_path.move_to(x, y);
                        } else {
                            sub_path.line_to(x, y)?;
                        }
                    }
                    if complete {
                        if !style.outlined {
                            sub_path.close_path()?;
                        }
                        self.add_path_to_area(&style, &sub_path)?;
                    }
                }
            }
            "pattern" => self.in_pattern = true,
            "clipPath" => self.clip_path_depth += 1,
            _ => {}
        }
        for child in node.children().filter(|c| c.is_element()) {
            self.element(child, Some(&style))?;
        }
        match local {
            "a" => self.zone_name = None,
            "pattern" => self.in_pattern = false,
            "clipPath" => self.clip_path_depth -= 1,
            _ => {}
        }
        Ok(())
    }

    fn add_path_to_area(&mut self, style: &Style, sub_path: &Path2D) -> Result<(), String> {
        if self.in_pattern || self.clip_path_depth > 0 {
            return Ok(());
        }
        if style.outlined {
            if style.stroke_width < 0.0 {
                return Err("negative width".to_string());
            }
            let stroked = create_stroked_shape(
                &sub_path.segments(),
                style.stroke_width,
                CAP_SQUARE,
                JOIN_MITER,
                10.0,
            );
            self.area
                .add(&Area::from_segments(&stroked.segments(), stroked.winding_rule)?)?;
        }
        if style.filled {
            let a = Area::from_segments(&sub_path.segments(), sub_path.winding_rule)?;
            if style.black_paint {
                self.area.add(&a)?;
            } else {
                self.area.subtract(&a)?;
            }
        }
        Ok(())
    }

    fn define_zone(&mut self, node: &roxmltree::Node) -> Result<(), String> {
        let zone_id = if self.zone_name.as_deref() == Some("zone2") {
            1
        } else {
            0
        };
        let zones = self.zones.get_or_insert([None, None]);
        let mut values = [0.0f64; 4];
        for (i, name) in ["x", "y", "width", "height"].iter().enumerate() {
            let v = attr(node, name).ok_or("missing zone attribute")?;
            // A NumberFormatException is caught (the value stays 0).
            if let Ok(d) = java_parse_double(v) {
                values[i] = d;
            }
        }
        let mut zone = JavaZone::new(values[0], values[1], values[2], values[3]);
        let label = attr(node, "label").or_else(|| {
            node.attributes()
                .find(|a| a.namespace() == Some(INKSCAPE_NAMESPACE) && a.name() == "label")
                .map(|a| a.value())
        });
        if let Some(label) = label {
            for data in java_split_semicolon_spaces(label) {
                let args = java_split(&data, ":");
                if args.len() == 2 && args[0] == "gravity" {
                    for c in args[1].chars() {
                        match c {
                            't' => zone.vertical = 't',
                            'b' => zone.vertical = 'b',
                            's' => zone.horizontal = 's',
                            'e' => zone.horizontal = 'e',
                            _ => {}
                        }
                    }
                }
            }
        }
        zones[zone_id] = Some(zone);
        Ok(())
    }
}

/// `drawArc`, in doubles, appending cubics to `result`.
#[allow(clippy::too_many_arguments)]
fn draw_arc(
    result: &mut Path2D,
    x1: f64,
    y1: f64,
    rx: f64,
    ry: f64,
    rot: f64,
    large_arc: bool,
    sweep: bool,
    x2: f64,
    y2: f64,
) -> Result<(), String> {
    if rx == 0.0 || ry == 0.0 || (x1 == x2 && y1 == y2) {
        return result.line_to(x2, y2);
    }
    let mut rx = rx.abs();
    let mut ry = ry.abs();
    let dx = (x1 - x2) / 2.0;
    let dy = (y1 - y2) / 2.0;
    let x1p = sm::cos(rot) * dx + sm::sin(rot) * dy;
    let y1p = -sm::sin(rot) * dx + sm::cos(rot) * dy;
    let sign: f64 = if large_arc == sweep { -1.0 } else { 1.0 };
    let mut rx2 = rx * rx;
    let mut ry2 = ry * ry;
    let lambda = x1p * x1p / rx2 + y1p * y1p / ry2;
    if lambda > 1.0 {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
        rx2 = rx * rx;
        ry2 = ry * ry;
    }
    let d = (rx2 * ry2) / (rx2 * y1p * y1p + ry2 * x1p * x1p) - 1.0;
    let root = if d > 0.0 { d.sqrt() } else { 0.0 };
    let cxp = sign * root * rx * y1p / ry;
    let cyp = -sign * root * ry * x1p / rx;
    let cx = sm::cos(rot) * cxp - sm::sin(rot) * cyp + (x1 + x2) / 2.0;
    let cy = sm::sin(rot) * cxp + sm::cos(rot) * cyp + (y1 + y2) / 2.0;
    let theta1 = angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut delta_theta = angle(
        (x1p - cxp) / rx,
        (y1p - cyp) / ry,
        -(x1p + cxp) / rx,
        -(y1p + cyp) / ry,
    );
    if !sweep && delta_theta > 0.0 {
        delta_theta -= std::f64::consts::PI * 2.0;
    }
    if sweep && delta_theta < 0.0 {
        delta_theta += 2.0 * std::f64::consts::PI;
    }
    let mut on_curve = [[0.0f64; 2]; 5];
    on_curve[0] = [x1, y1];
    for (i, oc) in on_curve.iter_mut().enumerate().take(4).skip(1) {
        let a = theta1 + delta_theta * i as f64 / 4.0;
        oc[0] = cx + rx * sm::cos(rot) * sm::cos(a) - ry * sm::sin(rot) * sm::sin(a);
        // Sic: ry twice.
        oc[1] = cy + ry * sm::sin(rot) * sm::cos(a) + ry * sm::cos(rot) * sm::sin(a);
    }
    on_curve[4] = [x2, y2];
    let mut derivate = [[0.0f64; 2]; 5];
    for (i, dv) in derivate.iter_mut().enumerate() {
        let a = theta1 + delta_theta * i as f64 / 4.0;
        let mut factor = 1.0 / (2.0 * std::f64::consts::PI);
        factor = factor * delta_theta.abs() / 4.0;
        dv[0] = (-rx * sm::cos(rot) * sm::sin(a) - ry * sm::sin(rot) * sm::cos(a)) * factor;
        dv[1] = (-rx * sm::sin(rot) * sm::sin(a) + ry * sm::cos(rot) * sm::cos(a)) * factor;
        if delta_theta < 0.0 {
            dv[0] = -dv[0];
            dv[1] = -dv[1];
        }
    }
    for i in 0..4 {
        let c1x = on_curve[i][0] + derivate[i][0];
        let c1y = on_curve[i][1] + derivate[i][1];
        let c2x = on_curve[i + 1][0] - derivate[i + 1][0];
        let c2y = on_curve[i + 1][1] - derivate[i + 1][1];
        result.curve_to(c1x, c1y, c2x, c2y, on_curve[i + 1][0], on_curve[i + 1][1])?;
    }
    Ok(())
}

fn angle(x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let n1 = (x1 * x1 + y1 * y1).sqrt();
    let n2 = (x2 * x2 + y2 * y2).sqrt();
    let mut cos = (x1 * x2 + y1 * y2) / (n1 * n2);
    if cos < -1.0 {
        cos = -1.0;
    } else if cos > 1.0 {
        cos = 1.0;
    }
    let mut angle = sm::acos(cos);
    if x1 * y2 - y1 * x2 < 0.0 {
        angle = -angle;
    }
    angle
}

/// `pathToList`: the tokens of the regex
/// `[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?|[aAtTQqSsCcVvHhLlZzMm]`.
fn path_to_list(d: &str) -> Vec<String> {
    let b: Vec<char> = d.chars().collect();
    let n = b.len();
    let digits = |mut i: usize| -> usize {
        while i < n && b[i].is_ascii_digit() {
            i += 1;
        }
        i
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        // Try a number at i.
        let mut j = i;
        if j < n && (b[j] == '-' || b[j] == '+') {
            j += 1;
        }
        let mut end_num: Option<usize> = None;
        // \d*\.\d+
        let k = digits(j);
        if k < n && b[k] == '.' {
            let k2 = digits(k + 1);
            if k2 > k + 1 {
                end_num = Some(k2);
            }
        }
        // \d+\.?
        if end_num.is_none() && k > j {
            end_num = Some(if k < n && b[k] == '.' { k + 1 } else { k });
        }
        if let Some(mut e) = end_num {
            // (?:[eE][-+]?\d+)?
            if e < n && (b[e] == 'e' || b[e] == 'E') {
                let mut f = e + 1;
                if f < n && (b[f] == '-' || b[f] == '+') {
                    f += 1;
                }
                let g = digits(f);
                if g > f {
                    e = g;
                }
            }
            out.push(b[i..e].iter().collect());
            i = e;
            continue;
        }
        if "aAtTQqSsCcVvHhLlZzMm".contains(b[i]) {
            out.push(b[i].to_string());
        }
        i += 1;
    }
    out
}

fn fix_args(args: &mut [f32], current: &mut (f32, f32), relative: bool) {
    let mut i = 0;
    while i < args.len() {
        if relative {
            args[i] += current.0;
            args[i + 1] += current.1;
        }
        i += 2;
    }
    *current = (args[i - 2], args[i - 1]);
}

/// `parsePath`: a `GeneralPath` (float coordinates).
fn parse_path(path_data: &str) -> Result<Option<Path2D>, String> {
    let mut result = Path2D::new_float(WIND_NON_ZERO);
    let l = path_to_list(path_data);
    let get = |i: isize| -> Result<&str, String> {
        if i < 0 || i as usize >= l.len() {
            Err(format!("Index {i} out of bounds for length {}", l.len()))
        } else {
            Ok(l[i as usize].as_str())
        }
    };
    let pf = |i: isize| -> Result<f32, String> { java_parse_float(get(i)?) };
    let mut current_pos: (f32, f32) = (0.0, 0.0);
    let mut prev_cubic: Option<(f32, f32)> = None;
    let mut prev_quad: Option<(f32, f32)> = None;
    let mut path_start: (f32, f32) = (0.0, 0.0);
    let mut command = 'M';
    let mut i: isize = 0;
    while (i as usize) < l.len() {
        let first = l[i as usize].chars().next().unwrap_or(' ');
        if first.is_alphabetic() {
            command = first;
        } else {
            i -= 1;
        }
        let relative = command.is_lowercase();
        match command {
            'm' | 'M' => {
                i += 1;
                let a0 = pf(i)?;
                i += 1;
                let a1 = pf(i)?;
                let mut args = [a0, a1];
                fix_args(&mut args, &mut current_pos, relative);
                result.move_to(args[0] as f64, args[1] as f64);
                path_start = (args[0], args[1]);
                command = if command == 'm' { 'l' } else { 'L' };
            }
            'l' | 'L' => {
                let mut args = [pf(i + 1)?, pf(i + 2)?];
                i += 2;
                fix_args(&mut args, &mut current_pos, relative);
                result.line_to(args[0] as f64, args[1] as f64)?;
            }
            'c' | 'C' => {
                let mut args = [
                    pf(i + 1)?,
                    pf(i + 2)?,
                    pf(i + 3)?,
                    pf(i + 4)?,
                    pf(i + 5)?,
                    pf(i + 6)?,
                ];
                i += 6;
                fix_args(&mut args, &mut current_pos, relative);
                result.curve_to(
                    args[0] as f64,
                    args[1] as f64,
                    args[2] as f64,
                    args[3] as f64,
                    args[4] as f64,
                    args[5] as f64,
                )?;
                prev_cubic = Some((args[2], args[3]));
            }
            's' | 'S' => {
                let mut args = [pf(i + 1)?, pf(i + 2)?, pf(i + 3)?, pf(i + 4)?];
                i += 4;
                let (cx, cy) = match prev_cubic {
                    Some((px, py)) => (2.0 * current_pos.0 - px, 2.0 * current_pos.1 - py),
                    None => current_pos,
                };
                fix_args(&mut args, &mut current_pos, relative);
                result.curve_to(
                    cx as f64,
                    cy as f64,
                    args[0] as f64,
                    args[1] as f64,
                    args[2] as f64,
                    args[3] as f64,
                )?;
                prev_cubic = Some((args[0], args[1]));
            }
            'q' | 'Q' => {
                let mut args = [pf(i + 1)?, pf(i + 2)?, pf(i + 3)?, pf(i + 4)?];
                i += 4;
                fix_args(&mut args, &mut current_pos, relative);
                result.quad_to(args[0] as f64, args[1] as f64, args[2] as f64, args[3] as f64)?;
                prev_quad = Some((args[0], args[1]));
            }
            't' | 'T' => {
                let mut args = [pf(i + 1)?, pf(i + 2)?];
                i += 2;
                let (cx, cy) = match prev_quad {
                    Some((px, py)) => (2.0 * current_pos.0 - px, 2.0 * current_pos.1 - py),
                    None => current_pos,
                };
                fix_args(&mut args, &mut current_pos, relative);
                result.quad_to(cx as f64, cy as f64, args[0] as f64, args[1] as f64)?;
                prev_quad = Some((cx, cy));
            }
            'a' | 'A' => {
                let (startx, starty) = current_pos;
                let rx = pf(i + 1)?;
                let ry = pf(i + 2)?;
                let rot = pf(i + 3)?;
                let large_arc = java_parse_int(get(i + 4)?)?;
                let sweep = java_parse_int(get(i + 5)?)?;
                let mut args = [pf(i + 6)?, pf(i + 7)?];
                i += 7;
                fix_args(&mut args, &mut current_pos, relative);
                draw_arc(
                    &mut result,
                    startx as f64,
                    starty as f64,
                    rx as f64,
                    ry as f64,
                    rot as f64,
                    large_arc != 0,
                    sweep != 0,
                    args[0] as f64,
                    args[1] as f64,
                )?;
            }
            'z' | 'Z' => {
                result.close_path()?;
                current_pos = path_start;
            }
            'h' => {
                i += 1;
                let dx = pf(i)?;
                result.line_to((dx + current_pos.0) as f64, current_pos.1 as f64)?;
                current_pos.0 += dx;
            }
            'H' => {
                i += 1;
                let newx = pf(i)?;
                result.line_to(newx as f64, current_pos.1 as f64)?;
                current_pos.0 = newx;
            }
            'v' => {
                i += 1;
                let dy = pf(i)?;
                result.line_to(current_pos.0 as f64, (dy + current_pos.1) as f64)?;
                current_pos.1 += dy;
            }
            'V' => {
                i += 1;
                let newy = pf(i)?;
                result.line_to(current_pos.0 as f64, newy as f64)?;
                current_pos.1 = newy;
            }
            _ => return Ok(None),
        }
        let lc = command.to_ascii_lowercase();
        if lc != 'c' && lc != 's' {
            prev_cubic = None;
        }
        if lc != 'q' && lc != 't' {
            prev_quad = None;
        }
        i += 1;
    }
    Ok(Some(result))
}

/// windows-1252 characters 0x80..0x9F (U+FFFD for the undefined ones).
const WINDOWS_1252_HIGH: [char; 32] = [
    '\u{20ac}', '\u{fffd}', '\u{201a}', '\u{0192}',
    '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02c6}', '\u{2030}', '\u{0160}', '\u{2039}',
    '\u{0152}', '\u{fffd}', '\u{017d}', '\u{fffd}',
    '\u{fffd}', '\u{2018}', '\u{2019}', '\u{201c}',
    '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02dc}', '\u{2122}', '\u{0161}', '\u{203a}',
    '\u{0153}', '\u{fffd}', '\u{017e}', '\u{0178}',
];

/// The text of the SVG bytes, as the XML parser would decode them.
fn decode_xml(bytes: &[u8]) -> Result<String, String> {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8(rest.to_vec()).map_err(|e| e.to_string());
    }
    let utf16 = |rest: &[u8], le: bool| -> Result<String, String> {
        if rest.len() % 2 != 0 {
            return Err("odd UTF-16 length".to_string());
        }
        let units: Vec<u16> = rest
            .chunks(2)
            .map(|c| {
                if le {
                    u16::from_le_bytes([c[0], c[1]])
                } else {
                    u16::from_be_bytes([c[0], c[1]])
                }
            })
            .collect();
        String::from_utf16(&units).map_err(|e| e.to_string())
    };
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, false);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, true);
    }
    // The encoding declared in the XML declaration, if any.
    let head: String = bytes
        .iter()
        .take(200)
        .take_while(|b| **b != b'>')
        .map(|b| *b as char)
        .collect();
    let encoding = if head.starts_with("<?xml") {
        head.find("encoding").and_then(|p| {
            let rest = &head[p + "encoding".len()..];
            let rest = rest.trim_start().strip_prefix('=')?.trim_start();
            let quote = rest.chars().next()?;
            if quote != '"' && quote != '\'' {
                return None;
            }
            let rest = &rest[1..];
            rest.find(quote).map(|e| rest[..e].to_ascii_uppercase())
        })
    } else {
        None
    };
    match encoding.as_deref() {
        None | Some("UTF-8") | Some("UTF8") => {
            String::from_utf8(bytes.to_vec()).map_err(|e| e.to_string())
        }
        Some("ISO-8859-1") | Some("ISO8859-1") | Some("ISO8859_1") | Some("LATIN1") => {
            Ok(bytes.iter().map(|b| *b as char).collect())
        }
        Some("WINDOWS-1252") | Some("CP1252") => Ok(bytes
            .iter()
            .map(|b| match *b {
                0x80..=0x9F => WINDOWS_1252_HIGH[(*b - 0x80) as usize],
                b => b as char,
            })
            .collect()),
        Some("US-ASCII") | Some("ASCII") => {
            if bytes.is_ascii() {
                Ok(bytes.iter().map(|b| *b as char).collect())
            } else {
                Err("invalid US-ASCII".to_string())
            }
        }
        // Another encoding which can be read as ASCII, since its declaration
        // could be: with ASCII bytes only, it decodes as ASCII.
        Some(_) if bytes.is_ascii() => Ok(bytes.iter().map(|b| *b as char).collect()),
        Some(other) => Err(format!("unsupported encoding {other}")),
    }
}

fn read_svg(svg: &[u8]) -> Result<ShapeChar, String> {
    let text = decode_xml(svg)?;
    let resolver = |_public: Option<&str>, _uri: &str| -> Result<Option<&str>, String> { Ok(Some("")) };
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        entity_resolver: Some(&resolver),
        ..roxmltree::ParsingOptions::default()
    };
    let doc = roxmltree::Document::parse_with_options(&text, options).map_err(|e| e.to_string())?;
    let mut reader = SvgReader {
        zone_name: None,
        zones: None,
        area: Area::new(),
        in_pattern: false,
        clip_path_depth: 0,
    };
    reader.element(doc.root_element(), None)?;
    let mut shape = ShapeChar::new();
    if let Some(zones) = reader.zones {
        for (i, z) in zones.iter().enumerate() {
            shape.set_zone(i, *z);
        }
    }
    // getGeneralPath: the area appended to a GeneralPath (floats).
    let mut general_path = Path2D::new_float(WIND_NON_ZERO);
    general_path.append(&reader.area.segments(), false)?;
    shape.set_shape(general_path);
    if shape.bbox[3] > 60.0 {
        let new_height = shape.bbox[3] / 100.0;
        shape.scale_to_height(new_height);
    }
    Ok(shape)
}

/// `new SVGSignSource(code, in).getCurrentShape()`: the sign drawn in `svg`,
/// or a 14×14 square if it can't be read (`processError`). The second value
/// tells whether reading failed.
pub fn svg_sign_shape(svg: &[u8]) -> (ShapeChar, bool) {
    match read_svg(svg) {
        Ok(shape) => (shape, false),
        Err(_) => {
            let mut shape = ShapeChar::new();
            let mut rect = Path2D::new_double(WIND_NON_ZERO);
            let _ = rect.append(&crate::awt_geom::area::rect_segments(0.0, 0.0, 14.0, 14.0), false);
            shape.set_shape(rect);
            (shape, true)
        }
    }
}

// ---------------------------------------------------------------------
// LigatureZoneBuilder
// ---------------------------------------------------------------------

const MARGIN: f64 = 1.0;
const MAXHEIGHT: f64 = 18.0;

struct LigatureZoneBuilder<'a> {
    shape: &'a ShapeChar,
    sign_area: Area,
}

impl LigatureZoneBuilder<'_> {
    fn width(&self) -> f64 {
        self.shape.bbox[2]
    }

    fn height(&self) -> f64 {
        self.shape.bbox[3]
    }

    fn compute_position(outer: (f64, f64), inner: (f64, f64), t: f64) -> (f64, f64) {
        (outer.0 + t * (inner.0 - outer.0), outer.1 + t * (inner.1 - outer.1))
    }

    fn find_best_zone_position(
        &self,
        outer: (f64, f64),
        inner: (f64, f64),
        width: f64,
        height: f64,
    ) -> Result<f64, String> {
        let mut inner_t = 1.0f64;
        let mut outer_t = 0.0f64;
        while (inner_t - outer_t).abs() > 0.01 {
            let middle_t = (inner_t + outer_t) / 2.0;
            let p = Self::compute_position(outer, inner, middle_t);
            let mut minx = p.0 - MARGIN;
            let mut miny = p.1 - MARGIN;
            if width < 0.0 {
                minx += width;
            }
            if height < 0.0 {
                miny += height;
            }
            let mut intersect = Area::from_rect(
                minx,
                miny,
                width.abs() + 2.0 * MARGIN,
                height.abs() + 2.0 * MARGIN,
            )?;
            intersect.intersect(&self.sign_area)?;
            if intersect.is_empty() {
                outer_t = middle_t;
            } else {
                inner_t = middle_t;
            }
        }
        Ok(outer_t)
    }

    fn first_area(&self) -> Result<Option<JavaZone>, String> {
        let y = 0.5 * self.height();
        let mut height = self.height() / 3.0;
        let mut width = self.width() / 2.0;
        let outer = (-width, y);
        let inner = (0.0, y);
        let mut t = self.find_best_zone_position(outer, inner, width, height)?;
        let mut zone = None;
        if t < 0.2 {
            height = self.height() / 4.0;
            width = self.width() / 4.0;
            t = self.find_best_zone_position(outer, inner, width, height)?;
            if t >= 0.1 {
                let p = Self::compute_position(outer, inner, t);
                zone = Some(JavaZone::new(p.0, p.1, width, height));
            }
        } else {
            let p = Self::compute_position(outer, inner, t);
            zone = Some(JavaZone::new(p.0, p.1, width, height));
        }
        if let Some(z) = &mut zone {
            z.horizontal = 'e';
        }
        Ok(zone)
    }

    fn second_area(&self) -> Result<Option<JavaZone>, String> {
        let width = self.width() / 2.0;
        let mut height = self.height() / 2.5;
        let outer = (self.width(), 0.0);
        let inner = (self.width() / 2.0, 0.0);
        let mut t = self.find_best_zone_position(outer, inner, width, height)?;
        let mut zone = None;
        if t < 0.2 {
            height = self.height() / 3.0;
            t = self.find_best_zone_position(outer, inner, width, height)?;
            if t >= 0.1 {
                let p = Self::compute_position(outer, inner, t);
                zone = Some(JavaZone::new(p.0, p.1, width, height));
            }
        } else {
            let p = Self::compute_position(outer, inner, t);
            zone = Some(JavaZone::new(p.0, p.1, width, height));
        }
        if let Some(z) = &mut zone {
            z.horizontal = 's';
            z.vertical = 't';
        }
        Ok(zone)
    }

    fn third_area(&self) -> Result<Option<JavaZone>, String> {
        let sign_height = self.height();
        let sign_width = self.width();
        let mut outer = (sign_width / 2.0, sign_height);
        let inner = (sign_width, 0.0);
        let t = self.find_best_zone_position(outer, inner, -sign_width, sign_height)?;
        if t > 0.2 {
            let p = Self::compute_position(outer, inner, t);
            let mut z = JavaZone::new(0.0, p.1, p.0, MAXHEIGHT - p.1 + 1.0);
            z.vertical = 'b';
            Ok(Some(z))
        } else {
            outer.0 = 0.0;
            // Computed, then dropped: Java sets the zone to null anyway.
            self.find_best_zone_position(outer, inner, -sign_width, sign_height)?;
            Ok(None)
        }
    }
}

/// `EmbeddedSignShapes.renderingData(code, svg)`: the JSON JSesh stores,
/// base64-encoded, as the last field of an embedded sign's header line.
pub fn rendering_data(svg: &[u8]) -> Result<String, String> {
    let (mut shape, _) = svg_sign_shape(svg);
    if shape.zones.is_none() {
        let builder = LigatureZoneBuilder {
            shape: &shape,
            sign_area: shape.sign_area()?,
        };
        let zones = [
            builder.first_area()?,
            builder.second_area()?,
            builder.third_area()?,
        ];
        shape.zones = Some(zones);
    }
    let d = shape.svg_path();
    let mut b = String::new();
    b.push_str("{\"w\":");
    b.push_str(&big_decimal_number(shape.bbox[2])?);
    b.push_str(",\"h\":");
    b.push_str(&big_decimal_number(shape.bbox[3])?);
    b.push_str(",\"d\":\"");
    b.push_str(&d);
    b.push_str("\",\"zones\":[");
    let zones = shape.zones.unwrap_or([None, None, None]);
    for (i, z) in zones.iter().enumerate() {
        if i > 0 {
            b.push(',');
        }
        match z {
            None => b.push_str("null"),
            Some(z) => {
                b.push('[');
                b.push_str(&big_decimal_number(z.x)?);
                b.push(',');
                b.push_str(&big_decimal_number(z.y)?);
                b.push(',');
                b.push_str(&big_decimal_number(z.w)?);
                b.push(',');
                b.push_str(&big_decimal_number(z.h)?);
                b.push_str(",\"");
                b.push(z.horizontal);
                b.push(z.vertical);
                b.push_str("\"]");
            }
        }
    }
    b.push_str("]}");
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_formats_match_java() {
        assert_eq!(decimal_format_4(0.0), "0");
        assert_eq!(decimal_format_4(-0.0), "-0");
        assert_eq!(decimal_format_4(-0.00001), "-0");
        assert_eq!(decimal_format_4(0.03125), "0.0312");
        assert_eq!(decimal_format_4(12.00005), "12");
        assert_eq!(decimal_format_4(1e20), "100000000000000000000");
        assert_eq!(decimal_format_4(1.0000000150474662e30), "1000000015047466200000000000000");
        assert_eq!(decimal_format_4(0.99996), "1");
        assert_eq!(decimal_format_4(-9.99996), "-10");
        assert_eq!(decimal_format_4(0.00006), "0.0001");
        assert_eq!(decimal_format_4(0.00004), "0");
        assert_eq!(decimal_format_4(0.5), "0.5");
        assert_eq!(big_decimal_number(0.03125).unwrap(), "0.0313");
        assert_eq!(big_decimal_number(12.00005).unwrap(), "12.0001");
        assert_eq!(big_decimal_number(0.00015).unwrap(), "0.0002");
        assert_eq!(big_decimal_number(-0.00001).unwrap(), "0");
        assert_eq!(big_decimal_number(-0.5).unwrap(), "-0.5");
        assert_eq!(big_decimal_number(18.0).unwrap(), "18");
        assert_eq!(big_decimal_number(1e20).unwrap(), "100000000000000000000");
        assert_eq!(big_decimal_number(1234567.123456).unwrap(), "1234567.1235");
        assert_eq!(big_decimal_number(0.99996).unwrap(), "1");
    }

    #[test]
    fn path_tokens_follow_the_java_regex() {
        assert_eq!(
            path_to_list("M1.5.5L-2e3,4 z"),
            vec!["M", "1.5", ".5", "L", "-2e3", "4", "z"]
        );
        assert_eq!(path_to_list("a1 1 0 01 5 5"), vec!["a", "1", "1", "0", "01", "5", "5"]);
        assert_eq!(path_to_list("1.e5"), vec!["1.e5"]);
    }

    #[test]
    fn triangle_rendering_matches_java() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><path d="M 8 0 L 16 18 L 0 18 Z"/></svg>"#;
        let json = rendering_data(svg).unwrap();
        assert!(json.starts_with("{\"w\":16,\"h\":18,\"d\":\"M 8 0  L 0 18  L 16 18  L 8 0  Z\""), "{json}");
    }
}
