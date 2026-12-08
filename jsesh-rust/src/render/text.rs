//! Alphabetic text runs, transliteration rendering, and text measurement.
//! Port of `jsesh-js/packages/core/src/render/text.ts` and `measurers.ts`.

use crate::model::TopItemState;
use crate::render::style::{
    FontDescription, FontSpecification, JSeshStyle, PageTextPosition, ScriptCode, YodChoice,
};
use crate::render::view::{AlphabeticChar, MDCView, ViewModel};

#[derive(Debug, Clone, PartialEq)]
pub struct RunMeasure {
    pub offsets: Vec<f64>,
    pub widths: Vec<f64>,
    pub width: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmallTextDimensions {
    pub width: f64,
    pub height: f64,
    pub ascent: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CharacterMetrics {
    pub advance: f64,
    pub ascent: f64,
    pub descent: f64,
}

pub trait TextMeasurer {
    fn measure_run(
        &self,
        fonts: &FontSpecification,
        script: ScriptCode,
        pieces: &[String],
        right_to_left: bool,
    ) -> RunMeasure;

    fn character_metrics(
        &self,
        fonts: &FontSpecification,
        script: ScriptCode,
        text: &str,
    ) -> CharacterMetrics;

    fn small_text_dimensions(&self, font: &FontDescription, text: &str) -> SmallTextDimensions;
}

pub fn measure_run_with<F>(pieces: &[String], right_to_left: bool, mut width: F) -> RunMeasure
where
    F: FnMut(&str) -> f64,
{
    let mut prefixes = Vec::with_capacity(pieces.len() + 1);
    prefixes.push(0.0);
    let mut s = String::new();
    for p in pieces {
        s.push_str(p);
        prefixes.push(width(&s));
    }
    let total = *prefixes.last().unwrap_or(&0.0);
    let widths: Vec<f64> = (0..pieces.len())
        .map(|k| (prefixes[k + 1] - prefixes[k]).max(0.0))
        .collect();
    let offsets: Vec<f64> = (0..pieces.len())
        .map(|k| {
            if right_to_left {
                total - prefixes[k + 1]
            } else {
                prefixes[k]
            }
        })
        .collect();
    RunMeasure {
        offsets,
        widths,
        width: total,
    }
}

/// Rough fallback text measurer when no native/canvas font metrics are supplied.
#[derive(Debug, Default, Clone, Copy)]
pub struct ApproximateTextMeasurer;

impl ApproximateTextMeasurer {
    fn width(&self, font: &FontDescription, text: &str) -> f64 {
        let mut w = 0.0;
        for c in text.chars() {
            // Use proportional widths for Latin characters (approximate em-units)
            let factor = if c.is_ascii_alphabetic() || c.is_ascii_digit() || " \t
".contains(c) {
                // Rough proportional factors for Latin letters/digits/space
                match c {
                    ' ' | '\t' | '\n' => 0.25,
                    'i' | 'l' => 0.30,
                    'I' | 'I' => 0.40,
                    'a' | 'c' | 'e' | 'm' | 'n' | 'o' | 's' | 'u' => 0.50,
                    'b' | 'd' | 'h' | 'k' | 'p' => 0.55,
                    'g' => 0.60,
                    'w' => 0.85,
                    'm' => 1.00,
                    'W' => 1.20,
                    '0' | '1' | '.' | ',' => 0.30,
                    '2' | '3' | '9' => 0.45,
                    '4' | '5' | '6' | '7' | '8' => 0.50,
                    _ if c.is_ascii_uppercase() => 0.55,
                    _ => 0.5,
                }
            } else {
                0.5 // fallback for non-Latin
            };
            w += font.size * factor;
        }
        w
    }
}

impl TextMeasurer for ApproximateTextMeasurer {
    fn measure_run(
        &self,
        fonts: &FontSpecification,
        script: ScriptCode,
        pieces: &[String],
        right_to_left: bool,
    ) -> RunMeasure {
        let font = fonts.for_script(script);
        measure_run_with(pieces, right_to_left, |s| self.width(font, s))
    }

    fn character_metrics(
        &self,
        fonts: &FontSpecification,
        script: ScriptCode,
        text: &str,
    ) -> CharacterMetrics {
        let font = fonts.for_script(script);
        CharacterMetrics {
            advance: self.width(font, text),
            ascent: font.size * 0.9,
            descent: font.size * 0.22,
        }
    }

    fn small_text_dimensions(&self, font: &FontDescription, text: &str) -> SmallTextDimensions {
        SmallTextDimensions {
            width: self.width(font, text),
            height: font.size * 1.15,
            ascent: Some(font.size * 0.9),
        }
    }
}

fn is_rtl_script_char(ch: char) -> bool {
    let cp = ch as u32;
    matches!(
        cp,
        0x0590..=0x05FF // Hebrew
            | 0x0600..=0x06FF // Arabic
            | 0x0700..=0x074F // Syriac
            | 0x0750..=0x077F // Arabic Supplement
            | 0x0780..=0x07BF // Thaana
            | 0x07C0..=0x07FF // NKo
            | 0x08A0..=0x08FF // Arabic Extended-A
            | 0xFB1D..=0xFB4F // Hebrew Presentation Forms
            | 0xFB50..=0xFDFF // Arabic Presentation Forms-A
            | 0xFE70..=0xFEFF // Arabic Presentation Forms-B
    )
}

pub fn is_run_right_to_left(pieces: &[String]) -> bool {
    for piece in pieces {
        for ch in piece.chars() {
            if is_rtl_script_char(ch) {
                return true;
            }
            if ch.is_alphabetic() {
                return false;
            }
        }
    }
    false
}

pub fn convert_windows_transliteration(entry: &str) -> String {
    entry
        .replace('!', "^h")
        .replace('@', "^H")
        .replace('#', "^x")
        .replace('£', "^X")
        .replace('%', "^s")
        .replace('&', "^t")
        .replace('ß', "^T")
        .replace('*', "^T")
        .replace('"', "^d")
        .replace('c', "s")
}

/// Egyptological ordering key mirroring `jsesh.mdc.utils.TransliterationUtilities.getOrderingForm`.
pub fn transliteration_ordering_form(entry: &str) -> String {
    const ORDER: &[char] = &[
        ' ', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'A', 'i', 'a', 'w', 'b', 'p', 'f',
        'm', 'n', 'r', 'l', 'h', 'H', 'x', 'X', 'z', 's', 'S', 'q', 'k', 'g', 't', 'T', 'd', 'D',
        '[', ']', '/', '-',
    ];
    let normalized = convert_windows_transliteration(entry);
    let mut out = String::with_capacity(normalized.len());
    for ch in normalized.chars() {
        if ch == '^' || ch == '\u{0313}' || ch == '\u{0486}' {
            continue;
        }
        if matches!(ch, 'y' | 'Y') {
            let i_code = char::from_u32(32 + 12).unwrap_or('i');
            out.push(i_code);
            out.push(i_code);
            continue;
        }
        let mapped = match ch {
            '\u{A722}' | '\u{A723}' => 'A',
            '\u{A7BC}' | '\u{A7BD}' | 'I' | 'j' | 'J' => 'i',
            '\u{A724}' | '\u{A725}' => 'a',
            'Ḥ' | 'ḥ' => 'H',
            'Ḫ' | 'ḫ' => 'x',
            'ẖ' => 'X',
            'Š' | 'š' => 'S',
            'Ḳ' | 'ḳ' | 'Q' => 'q',
            'Ṯ' | 'ṯ' => 'T',
            'Ḏ' | 'ḏ' => 'D',
            'W' | 'B' | 'P' | 'F' | 'M' | 'N' | 'R' | 'L' | 'Z' | 'K' | 'G' => {
                ch.to_ascii_lowercase()
            }
            other => other,
        };
        if let Some(pos) = ORDER.iter().position(|&c| c == mapped) {
            out.push(char::from_u32((32 + pos) as u32).unwrap_or(mapped));
        } else {
            out.push(char::from_u32(128 + (mapped as u32)).unwrap_or(mapped));
        }
    }
    out
}

pub fn compare_transliterations(a: &str, b: &str) -> std::cmp::Ordering {
    transliteration_ordering_form(a)
        .cmp(&transliteration_ordering_form(b))
        .then_with(|| a.cmp(b))
}

pub fn alphabetic_chars_from_mdc(
    mdc_script_code: &str,
    text: &str,
    state: TopItemState,
) -> Vec<AlphabeticChar> {
    let script = ScriptCode::from_mdc_code(mdc_script_code);
    let transliteration = script == ScriptCode::Transliteration;
    let normalized;
    let src = if transliteration {
        normalized = convert_windows_transliteration(text);
        normalized.as_str()
    } else {
        text
    };
    let mut result = Vec::new();
    let mut next_is_upper = false;
    for ch in src.chars() {
        if transliteration && ch == '^' {
            next_is_upper = true;
            continue;
        }
        let cp = if ch == '\n' || ch == '\r' || ch == '\t' {
            32
        } else {
            ch as u32
        };
        result.push(AlphabeticChar {
            mdc_script_code: mdc_script_code.to_string(),
            script,
            code_point: cp,
            uppercase: next_is_upper && transliteration,
            state,
        });
        next_is_upper = false;
    }
    result
}

pub fn display_string(c: &AlphabeticChar, fonts: &FontSpecification) -> String {
    if c.script == ScriptCode::Transliteration && c.code_point < 0x10000 {
        if let Some(ch) = char::from_u32(c.code_point) {
            return transliteration_string(ch, c.uppercase, fonts);
        }
    }
    char::from_u32(c.code_point)
        .map(|ch| ch.to_string())
        .unwrap_or_default()
}

pub fn transliteration_string(c: char, upper: bool, fonts: &FontSpecification) -> String {
    if !fonts.translit_unicode {
        return c.to_string();
    }
    let (up, down): (&str, &str) = match c {
        'A' => ("\u{A722}", "\u{A723}"),
        'i' => match fonts.yod_choice {
            YodChoice::U0313 => ("I\u{0313}", "i\u{0313}"),
            YodChoice::Ua7bd => ("\u{A7BC}", "\u{A7BD}"),
            YodChoice::U0486 => ("I\u{0486}", "i\u{0486}"),
            YodChoice::PlainJ => ("J", "j"),
        },
        'a' => ("\u{A724}", "\u{A725}"),
        'H' => ("Ḥ", "ḥ"),
        'x' => ("Ḫ", "ḫ"),
        'X' => ("H̱", "ẖ"),
        'S' => ("Š", "š"),
        'q' => {
            if fonts.gardiner_qof_used {
                ("Ḳ", "ḳ")
            } else {
                ("Q", "q")
            }
        }
        'T' => ("Ṯ", "ṯ"),
        'D' => ("Ḏ", "ḏ"),
        _ => {
            return if upper {
                c.to_uppercase().to_string()
            } else {
                c.to_string()
            };
        }
    };
    if upper { up } else { down }.to_string()
}

/// Dash, closing and final-quote, and other punctuation (`Character.getType` Pd/Pe/Pf/Po).
pub fn is_break_after_char(c: &AlphabeticChar) -> bool {
    if c.is_space() {
        return true;
    }
    let Some(ch) = char::from_u32(c.code_point) else {
        return false;
    };
    matches!(
        ch,
        '-' | '\u{2010}'..='\u{2015}'
            | '\u{2212}'
            | ')' | ']' | '}' | '\u{2019}' | '\u{201D}' | '\u{00BB}' | '\u{203A}'
            | '!' | '"' | '#' | '%' | '&' | '\'' | '*' | ',' | '.' | '/' | ':' | ';' | '?' | '@' | '\\'
            | '\u{00A1}' | '\u{00A7}' | '\u{00B6}' | '\u{00B7}' | '\u{00BF}'
            | '\u{2020}'..='\u{2027}' | '\u{2030}'..='\u{2038}'
    )
}

#[derive(Debug, Clone)]
pub struct TextRun {
    pub start: usize,
    pub end: usize,
    pub offsets: Vec<f64>,
    pub widths: Vec<f64>,
    pub width: f64,
}

impl TextRun {
    pub fn layout_offset(&self, k: usize, mirrored: bool) -> f64 {
        if mirrored {
            self.width - self.offsets[k] - self.widths[k]
        } else {
            self.offsets[k]
        }
    }

    fn min_x(&self, from: usize, to: usize) -> f64 {
        let mut m = f64::INFINITY;
        for k in from..to {
            m = m.min(self.offsets[k]);
        }
        m
    }

    pub fn part_width(&self, from: usize, to: usize) -> f64 {
        let mut max_x = f64::NEG_INFINITY;
        for k in from..to {
            max_x = max_x.max(self.offsets[k] + self.widths[k]);
        }
        max_x - self.min_x(from, to)
    }

    pub fn layout_offsets(&self, mirrored: bool, from: usize, to: usize) -> Vec<f64> {
        let min_x = self.min_x(from, to);
        let width = self.part_width(from, to);
        let mut result = Vec::with_capacity(to.saturating_sub(from));
        for k in from..to {
            let x = self.offsets[k] - min_x;
            result.push(if mirrored {
                width - x - self.widths[k]
            } else {
                x
            });
        }
        result
    }

    pub fn layout_runs(
        parent: &mut MDCView,
        fonts: &FontSpecification,
        measurer: &dyn TextMeasurer,
    ) -> Vec<TextRun> {
        let mut runs = Vec::new();
        let n = parent.subviews.len();
        let mut i = 0;
        while i < n {
            let first = match &parent.subviews[i].model {
                ViewModel::AlphabeticCharacter(c) => c.clone(),
                _ => {
                    i += 1;
                    continue;
                }
            };
            let mut end = i + 1;
            while end < n {
                match &parent.subviews[end].model {
                    ViewModel::AlphabeticCharacter(c) if c.is_same_script_as(&first) => {
                        end += 1;
                    }
                    _ => break,
                }
            }
            let mut pieces = Vec::with_capacity(end - i);
            for k in i..end {
                if let ViewModel::AlphabeticCharacter(c) = &parent.subviews[k].model {
                    pieces.push(display_string(c, fonts));
                }
            }
            let m = measurer.measure_run(
                fonts,
                first.script,
                &pieces,
                is_run_right_to_left(&pieces),
            );
            let run = TextRun {
                start: i,
                end,
                offsets: m.offsets,
                widths: m.widths,
                width: m.width,
            };
            for k in i..end {
                parent.subviews[k].width = run.widths[k - i];
            }
            runs.push(run);
            i = end;
        }
        runs
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageDecorationText {
    pub text: String,
    pub x: f64,
    pub y: f64,
}

pub fn layout_page_decorations(
    style: &JSeshStyle,
    measurer: &dyn TextMeasurer,
    page_number: usize,
    page_top: f64,
) -> Vec<PageDecorationText> {
    let page = &style.geometry.page;
    let decoration = &style.geometry.page_decoration;
    if !page.is_paginated() || !decoration.is_defined() {
        return Vec::new();
    }
    let metrics = measurer.character_metrics(&style.fonts, ScriptCode::Latin, "Ag");
    let ascent = metrics.ascent;
    let descent = metrics.descent;
    let mut out = Vec::new();
    for position in PageTextPosition::ALL {
        let Some(text) = decoration.text_at(position, page_number) else {
            continue;
        };
        let width = measurer
            .character_metrics(&style.fonts, ScriptCode::Latin, &text)
            .advance;
        let x = if position.is_left() {
            page.margin_left
        } else if position.is_right() {
            page.page_width - page.margin_right - width
        } else {
            page.margin_left + (page.usable_width() - width) / 2.0
        };
        let y = if position.is_top() {
            (page.margin_top / 2.0 + (ascent - descent) / 2.0).max(ascent)
        } else {
            (page.page_height - page.margin_bottom / 2.0 + (ascent - descent) / 2.0)
                .min(page.page_height - descent)
        };
        out.push(PageDecorationText {
            text,
            x,
            y: page_top + y,
        });
    }
    out
}

#[cfg(test)]
mod transliteration_order_tests {
    use super::*;
    use std::cmp::Ordering;

    #[test]
    fn compares_egyptological_transliteration_order() {
        let mut words = vec!["D", "d", "t", "T", "s", "S", "H", "h", "a", "i", "A"];
        words.sort_by(|a, b| compare_transliterations(a, b));
        assert_eq!(
            words,
            vec!["A", "i", "a", "h", "H", "s", "S", "t", "T", "d", "D"]
        );
        assert_eq!(compare_transliterations("Ax", "anx"), Ordering::Less);
        assert_eq!(compare_transliterations("ya", "iib"), Ordering::Less);
        assert_eq!(compare_transliterations("ḥtp", "xpr"), Ordering::Less);
    }
}
