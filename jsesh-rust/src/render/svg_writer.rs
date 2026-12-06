//! Small helpers to write SVG as text.
//! Port of `jsesh-js/packages/core/src/render/svg-writer.ts`.

/// A number formatted with at most 3 decimals (matching JS `num()`).
pub fn num(n: f64) -> String {
    let r = (n * 1000.0).round() / 1000.0;
    if r == 0.0 {
        return "0".to_string();
    }
    let s = format!("{r:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() {
        "0".to_string()
    } else {
        s.to_string()
    }
}

/// Escapes text for XML, stripping characters forbidden by XML 1.0.
pub fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let cp = c as u32;
        if matches!(cp, 0x00..=0x08 | 0x0B | 0x0C | 0x0E..=0x1F | 0xFFFE | 0xFFFF) {
            continue;
        }
        match c {
            '&' => out.push_str("&#38;"),
            '<' => out.push_str("&#60;"),
            '>' => out.push_str("&#62;"),
            '"' => out.push_str("&#34;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Builds the `d` attribute of an SVG path.
#[derive(Debug, Default, Clone)]
pub struct PathBuilder {
    d: String,
}

impl PathBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn move_to(&mut self, x: f64, y: f64) -> &mut Self {
        self.d.push('M');
        self.d.push_str(&num(x));
        self.d.push(' ');
        self.d.push_str(&num(y));
        self
    }

    pub fn line_to(&mut self, x: f64, y: f64) -> &mut Self {
        self.d.push('L');
        self.d.push_str(&num(x));
        self.d.push(' ');
        self.d.push_str(&num(y));
        self
    }

    pub fn curve_to(
        &mut self,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        x3: f64,
        y3: f64,
    ) -> &mut Self {
        self.d.push('C');
        self.d.push_str(&num(x1));
        self.d.push(' ');
        self.d.push_str(&num(y1));
        self.d.push(' ');
        self.d.push_str(&num(x2));
        self.d.push(' ');
        self.d.push_str(&num(y2));
        self.d.push(' ');
        self.d.push_str(&num(x3));
        self.d.push(' ');
        self.d.push_str(&num(y3));
        self
    }

    pub fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) -> &mut Self {
        self.move_to(x1, y1).line_to(x2, y2)
    }

    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64) -> &mut Self {
        self.d.push('M');
        self.d.push_str(&num(x));
        self.d.push(' ');
        self.d.push_str(&num(y));
        self.d.push('h');
        self.d.push_str(&num(w));
        self.d.push('v');
        self.d.push_str(&num(h));
        self.d.push('h');
        self.d.push_str(&num(-w));
        self.d.push('Z');
        self
    }

    pub fn close_path(&mut self) -> &mut Self {
        self.d.push('Z');
        self
    }

    pub fn is_empty(&self) -> bool {
        self.d.is_empty()
    }

    pub fn as_str(&self) -> &str {
        &self.d
    }
}

/// A path drawn as a line, matching Java `BasicStroke` (square caps, miter joins).
pub fn stroked_path(d: &str, color: &str, width: f64) -> String {
    if d.is_empty() {
        return String::new();
    }
    format!(
        r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="{}" stroke-linecap="square" stroke-miterlimit="10"/>"#,
        num(width)
    )
}

pub fn filled_path(d: &str, color: &str, even_odd: bool) -> String {
    if d.is_empty() {
        return String::new();
    }
    let rule = if even_odd { r#" fill-rule="evenodd""# } else { "" };
    format!(r#"<path d="{d}" fill="{color}"{rule}/>"#)
}
