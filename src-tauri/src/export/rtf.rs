//! Native RTF 1.5 exporter for Word / LibreOffice / Pages.
//!
//! Embeds the rasterized hieroglyphic PNG (`\pict\pngblip`) at crisp DPI
//! alongside optional Unicode 17 hieroglyphs (`\uN?` UTF-16 escape sequences)
//! and source MdC metadata comments.

use std::fmt::Write as _;

/// Options controlling RTF output structure.
#[derive(Debug, Clone)]
pub struct RtfExportOptions {
    pub title: String,
    /// Width of the embedded graphic in points (1 pt = 20 twips).
    pub width_pt: f64,
    /// Height of the embedded graphic in points (1 pt = 20 twips).
    pub height_pt: f64,
    /// Include the Unicode 17 hieroglyphic string below the embedded graphic.
    pub include_unicode_text: bool,
    /// Include the original MdC source code in a small monospace caption.
    pub include_mdc_caption: bool,
}

impl Default for RtfExportOptions {
    fn default() -> Self {
        Self {
            title: "JSesh Hieroglyphic Document".to_string(),
            width_pt: 200.0,
            height_pt: 60.0,
            include_unicode_text: true,
            include_mdc_caption: false,
        }
    }
}

/// Builds a complete, valid RTF 1.5 document embedding `png_bytes` and optional
/// Unicode hieroglyphs / MdC source text.
pub fn build_rtf_document(
    png_bytes: Option<&[u8]>,
    unicode_text: &str,
    mdc_source: &str,
    opts: &RtfExportOptions,
) -> String {
    let mut out = String::with_capacity(2048 + png_bytes.map(|b| b.len() * 2).unwrap_or(0));

    // RTF header with font table (f0: serif, f1: Noto Sans Egyptian Hieroglyphs, f2: monospace)
    out.push_str(
        "{\\rtf1\\ansi\\ansicpg1252\\deff0\\nouicompat\n\
         {\\fonttbl\
         {\\f0\\froman\\fcharset0 Georgia;}\
         {\\f1\\fnil\\fcharset0 Noto Sans Egyptian Hieroglyphs;}\
         {\\f2\\fmodern\\fcharset0 Courier New;}}\n\
         {\\colortbl ;\\red20\\green20\\blue20;\\red204\\green0\\blue0;\\red110\\green110\\blue110;}\n",
    );

    // Document info block
    out.push_str("{\\info{\\title ");
    push_rtf_escaped(&mut out, &opts.title);
    out.push_str("}{\\generator JSesh Rust/Tauri}}\n");

    out.push_str("\\viewkind4\\uc1\\pard\\sa160\\sl276\\slmult1\\cf1\\f0\\fs24\n");

    // Embedded PNG graphic via \pict\pngblip
    if let Some(bytes) = png_bytes {
        if !bytes.is_empty() {
            let picw_twips = (opts.width_pt * 20.0).round().max(20.0) as u32;
            let pich_twips = (opts.height_pt * 20.0).round().max(20.0) as u32;
            let _ = writeln!(
                out,
                "{{\\pict\\pngblip\\picwgoal{}\\pichgoal{}",
                picw_twips, pich_twips
            );
            for (idx, &byte) in bytes.iter().enumerate() {
                let _ = write!(out, "{:02x}", byte);
                if (idx + 1) % 64 == 0 {
                    out.push('\n');
                }
            }
            out.push_str("\n}\\par\n");
        }
    }

    // Unicode 17 hieroglyphs paragraph
    if opts.include_unicode_text && !unicode_text.trim().is_empty() {
        out.push_str("\\pard\\sa120\\f1\\fs36 ");
        push_rtf_escaped(&mut out, unicode_text);
        out.push_str("\\par\n");
    }

    // Optional MdC source caption
    if opts.include_mdc_caption && !mdc_source.trim().is_empty() {
        out.push_str("\\pard\\sa80\\cf3\\f2\\fs18 MdC: ");
        push_rtf_escaped(&mut out, mdc_source);
        out.push_str("\\par\n");
    }

    out.push('}');
    out
}

/// Escapes UTF-8 text into RTF 1.5 (`\uN?` signed 16-bit UTF-16 code units,
/// including surrogate pairs for astral plane `U+13000..` hieroglyphs).
fn push_rtf_escaped(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '\n' => out.push_str("\\line "),
            '\r' => {}
            '\t' => out.push_str("\\tab "),
            c if (c as u32) < 128 => out.push(c),
            c => {
                let mut buf = [0u16; 2];
                for &unit in c.encode_utf16(&mut buf) {
                    let signed = unit as i16;
                    let _ = write!(out, "\\u{}?", signed);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_surrogate_pairs_and_pngblip() {
        let fake_png = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        let rtf = build_rtf_document(
            Some(&fake_png),
            "\u{13000}",
            "A1",
            &RtfExportOptions {
                include_mdc_caption: true,
                ..Default::default()
            },
        );
        assert!(rtf.starts_with("{\\rtf1\\ansi"));
        assert!(rtf.contains("\\pngblip"));
        assert!(rtf.contains("89504e470d0a1a0a"));
        // U+13000 encodes to UTF-16 surrogates 0xD80C (-10228) and 0xDC00 (-9216)
        assert!(rtf.contains("\\u-10228?\\u-9216?"));
        assert!(rtf.contains("MdC: A1"));
    }
}
