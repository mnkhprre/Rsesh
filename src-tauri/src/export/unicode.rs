//! Unicode 17 / UAX #57 Egyptian Hieroglyph Format Controls exporter.
//!
//! Converts a JSesh `HieroglyphicText` model into a standard Unicode string
//! using the Egyptian Hieroglyphs block (`U+13000..U+1342F`) and the
//! Egyptian Hieroglyph Format Controls block (`U+13430..U+13455`).

use serde::{Deserialize, Serialize};

use crate::glyphs::GlyphIndexProvider;
use crate::mdc::symbols::{CartoucheType, InsertDirection, PhilologyKind};
use crate::model::{
    BasicItem, Cadrat, Cartouche, HBox, Hieroglyph, HieroglyphicText, HorizontalListElement,
    InnerGroup, Insert, Stack, TopItem, TopItemBody,
};
use crate::export::gardiner_unicode::lookup_gardiner_unicode;

// Unicode Egyptian Hieroglyph Format Controls (U+13430..U+13455)
const VERTICAL_JOINER: char = '\u{13430}'; // :
const HORIZONTAL_JOINER: char = '\u{13431}'; // *
const INSERT_TOP_START: char = '\u{13432}';
const INSERT_BOTTOM_START: char = '\u{13433}';
const INSERT_TOP_END: char = '\u{13434}';
const INSERT_BOTTOM_END: char = '\u{13435}';
const OVERLAY_MIDDLE: char = '\u{13436}'; // ##
const BEGIN_SEGMENT: char = '\u{13437}'; // (
const END_SEGMENT: char = '\u{13438}'; // )
const INSERT_MIDDLE: char = '\u{13439}';
const INSERT_TOP: char = '\u{1343A}';
const INSERT_BOTTOM: char = '\u{1343B}';
const BEGIN_ENCLOSURE: char = '\u{1343C}';
const END_ENCLOSURE: char = '\u{1343D}';
const BEGIN_WALLED_ENCLOSURE: char = '\u{1343E}';
const END_WALLED_ENCLOSURE: char = '\u{1343F}';
const MIRROR_HORIZONTALLY: char = '\u{13440}';
const FULL_BLANK: char = '\u{13441}'; // ..
const HALF_BLANK: char = '\u{13442}'; // .
const LOST_SIGN: char = '\u{13443}'; // //
const HALF_LOST_SIGN: char = '\u{13444}'; // /
const TALL_LOST_SIGN: char = '\u{13445}'; // v/
const WIDE_LOST_SIGN: char = '\u{13446}'; // h/

/// Output of Unicode 17 export, including any JSesh extended signs not present in U+13000..U+1342F.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnicodeExportResult {
    pub text: String,
    pub mapped_signs: usize,
    pub unmapped_codes: Vec<String>,
}

/// Converts a parsed `HieroglyphicText` into Unicode Egyptian Hieroglyphs with UAX #57 controls.
pub fn export_to_unicode(
    text: &HieroglyphicText,
    provider: Option<&GlyphIndexProvider>,
) -> UnicodeExportResult {
    let mut ctx = UnicodeWriter {
        provider,
        out: String::new(),
        mapped_signs: 0,
        unmapped_codes: Vec::new(),
    };
    ctx.write_top_items(&text.items);
    UnicodeExportResult {
        text: ctx.out,
        mapped_signs: ctx.mapped_signs,
        unmapped_codes: ctx.unmapped_codes,
    }
}

struct UnicodeWriter<'a> {
    provider: Option<&'a GlyphIndexProvider>,
    out: String,
    mapped_signs: usize,
    unmapped_codes: Vec<String>,
}

impl<'a> UnicodeWriter<'a> {
    fn write_top_items(&mut self, items: &[TopItem]) {
        let mut need_sep = false;
        for item in items {
            match &item.body {
                TopItemBody::Basic(basic) => {
                    if matches!(basic, BasicItem::Comment { .. }) {
                        continue;
                    }
                    if need_sep && !self.out.ends_with('\n') && !self.out.ends_with(' ') {
                        self.out.push(' ');
                    }
                    self.write_basic_item(basic);
                    need_sep = true;
                }
                TopItemBody::LineBreak { .. } | TopItemBody::PageBreak { .. } => {
                    self.out.push('\n');
                    need_sep = false;
                }
                TopItemBody::Superscript { text } => {
                    if need_sep {
                        self.out.push(' ');
                    }
                    self.out.push('[');
                    self.out.push_str(text);
                    self.out.push(']');
                    need_sep = true;
                }
                TopItemBody::Tab { .. } | TopItemBody::AbsoluteTab { .. } => {
                    self.out.push('\t');
                    need_sep = false;
                }
                TopItemBody::HRule { .. } => {
                    if !self.out.is_empty() && !self.out.ends_with('\n') {
                        self.out.push('\n');
                    }
                    self.out.push_str("────────\n");
                    need_sep = false;
                }
                TopItemBody::RunningAnnotation { .. } => {
                    if need_sep {
                        self.out.push(' ');
                    }
                    self.out.push(LOST_SIGN);
                    need_sep = true;
                }
                TopItemBody::Zone { items, .. } => {
                    self.write_top_items(items);
                    need_sep = true;
                }
            }
        }
    }

    fn write_basic_item_list(&mut self, items: &[BasicItem]) {
        let mut first = true;
        for item in items {
            if matches!(item, BasicItem::Comment { .. }) {
                continue;
            }
            if !first {
                self.out.push(HORIZONTAL_JOINER);
            }
            self.write_basic_item(item);
            first = false;
        }
    }

    fn write_basic_item(&mut self, item: &BasicItem) {
        match item {
            BasicItem::Cadrat(c) => self.write_cadrat(c, false),
            BasicItem::AlphabeticText { text, .. } => {
                self.out.push_str(text);
            }
            BasicItem::Comment { .. } => {}
        }
    }

    fn write_cadrat(&mut self, c: &Cadrat, segmented: bool) {
        let non_empty: Vec<&HBox> = c
            .h_boxes
            .iter()
            .filter(|hb| {
                hb.elements
                    .iter()
                    .any(|e| !matches!(e, HorizontalListElement::Inner(InnerGroup::Kerning(_))))
            })
            .collect();
        if non_empty.is_empty() {
            return;
        }
        let wrap = segmented && non_empty.len() > 1;
        if wrap {
            self.out.push(BEGIN_SEGMENT);
        }
        for (i, hb) in non_empty.iter().enumerate() {
            if i > 0 {
                self.out.push(VERTICAL_JOINER);
            }
            self.write_hbox(hb, non_empty.len() > 1);
        }
        if wrap {
            self.out.push(END_SEGMENT);
        }
        if let Some(mod_ch) = shading_modifier(c.shading) {
            self.out.push(mod_ch);
        }
    }

    fn write_hbox(&mut self, hb: &HBox, in_vertical_stack: bool) {
        let elts: Vec<&HorizontalListElement> = hb
            .elements
            .iter()
            .filter(|e| !matches!(e, HorizontalListElement::Inner(InnerGroup::Kerning(_))))
            .collect();
        if elts.is_empty() {
            return;
        }
        let wrap = in_vertical_stack && elts.len() > 1;
        if wrap {
            self.out.push(BEGIN_SEGMENT);
        }
        for (i, elt) in elts.iter().enumerate() {
            if i > 0 {
                self.out.push(HORIZONTAL_JOINER);
            }
            self.write_horizontal_element(elt);
        }
        if wrap {
            self.out.push(END_SEGMENT);
        }
    }

    fn write_horizontal_element(&mut self, elt: &HorizontalListElement) {
        match elt {
            HorizontalListElement::Inner(group) => self.write_inner_group(group),
            HorizontalListElement::ComplexLigature {
                before_group,
                hieroglyph,
                after_group,
            } => {
                if let Some(bg) = before_group {
                    self.write_inner_group(bg);
                    self.out.push(INSERT_TOP_START);
                }
                self.write_hieroglyph(hieroglyph);
                if let Some(ag) = after_group {
                    self.out.push(INSERT_BOTTOM_END);
                    self.write_inner_group(ag);
                }
            }
        }
    }

    fn write_inner_group(&mut self, group: &InnerGroup) {
        match group {
            InnerGroup::Hieroglyph(h) => self.write_hieroglyph(h),
            InnerGroup::Ligature { hieroglyphs } => {
                for (i, h) in hieroglyphs.iter().enumerate() {
                    if i > 0 {
                        self.out.push(INSERT_BOTTOM_END);
                    }
                    self.write_hieroglyph(h);
                }
            }
            InnerGroup::AbsoluteGroup { hieroglyphs } => {
                for (i, h) in hieroglyphs.iter().enumerate() {
                    if i > 0 {
                        self.out.push(HORIZONTAL_JOINER);
                    }
                    self.write_hieroglyph(h);
                }
            }
            InnerGroup::Overwrite { first, second } => {
                self.write_hieroglyph(first);
                self.out.push(OVERLAY_MIDDLE);
                self.write_hieroglyph(second);
            }
            InnerGroup::SubCadrat { items } => {
                self.out.push(BEGIN_SEGMENT);
                self.write_basic_item_list(items);
                self.out.push(END_SEGMENT);
            }
            InnerGroup::Philology {
                philology_type,
                items,
            } => {
                let (open, close) = match philology_type {
                    PhilologyKind::EditorAddition => ('[', ']'),
                    PhilologyKind::Erase => ('[', ']'),
                    PhilologyKind::Previous => ('⟦', '⟧'),
                    PhilologyKind::Scribe => ('⟨', '⟩'),
                    PhilologyKind::EditorSuperfluous => ('{', '}'),
                    PhilologyKind::Dubious => ('⸢', '⸣'),
                    PhilologyKind::MinorAddition => ('(', ')'),
                };
                self.out.push(open);
                self.write_basic_item_list(items);
                self.out.push(close);
            }
            InnerGroup::Cartouche(c) => self.write_cartouche(c),
            InnerGroup::Insert(ins) => self.write_insert(ins),
            InnerGroup::Stack(st) => self.write_stack(st),
            InnerGroup::Kerning(_) => {}
        }
    }

    fn write_cartouche(&mut self, c: &Cartouche) {
        let walled = matches!(
            c.cartouche_type,
            CartoucheType::Serekh | CartoucheType::Castle | CartoucheType::Hwt
        );
        if c.start_part != 0 {
            self.out.push(if walled {
                BEGIN_WALLED_ENCLOSURE
            } else {
                BEGIN_ENCLOSURE
            });
        }
        for (i, item) in c.items.iter().enumerate() {
            if i > 0 {
                self.out.push(' ');
            }
            self.write_basic_item(item);
        }
        if c.end_part != 0 {
            self.out.push(if walled {
                END_WALLED_ENCLOSURE
            } else {
                END_ENCLOSURE
            });
        }
    }

    fn write_insert(&mut self, ins: &Insert) {
        let ctrl = match ins.direction {
            InsertDirection::TopStart => INSERT_TOP_START,
            InsertDirection::BottomStart => INSERT_BOTTOM_START,
            InsertDirection::TopEnd => INSERT_TOP_END,
            InsertDirection::BottomEnd => INSERT_BOTTOM_END,
            InsertDirection::Top => INSERT_TOP,
            InsertDirection::Bottom => INSERT_BOTTOM,
            InsertDirection::Center => INSERT_MIDDLE,
            InsertDirection::Start => INSERT_BOTTOM_START,
            InsertDirection::End => INSERT_BOTTOM_END,
        };
        let (target_items, ins_items) = if ins.target == 2 {
            (&ins.second, &ins.first)
        } else {
            (&ins.first, &ins.second)
        };
        self.write_basic_item_list(target_items);
        self.out.push(ctrl);
        if ins_items.len() > 1 {
            self.out.push(BEGIN_SEGMENT);
            self.write_basic_item_list(ins_items);
            self.out.push(END_SEGMENT);
        } else {
            self.write_basic_item_list(ins_items);
        }
    }

    fn write_stack(&mut self, st: &Stack) {
        self.write_basic_item_list(&st.first);
        self.out.push(OVERLAY_MIDDLE);
        self.write_basic_item_list(&st.second);
    }

    fn write_hieroglyph(&mut self, h: &Hieroglyph) {
        let code = h.code.as_str();
        if code.starts_with('"') && code.ends_with('"') && code.len() >= 2 {
            self.out.push_str(&code[1..code.len() - 1]);
            return;
        }
        match code {
            ".." => {
                self.out.push(FULL_BLANK);
                return;
            }
            "." => {
                self.out.push(HALF_BLANK);
                return;
            }
            "//" => {
                self.out.push(LOST_SIGN);
                return;
            }
            "/" => {
                self.out.push(HALF_LOST_SIGN);
                return;
            }
            "v/" => {
                self.out.push(TALL_LOST_SIGN);
                return;
            }
            "h/" => {
                self.out.push(WIDE_LOST_SIGN);
                return;
            }
            "o" => {
                self.out.push('●');
                return;
            }
            "O" => {
                self.out.push('○');
                return;
            }
            "[[" | "[?" | "[&" | "[{" | "[\"" | "['" | "[(" => {
                self.out.push('[');
                return;
            }
            "]]" | "?]" | "&]" | "}]" | "\"]" | "']" | ")]" => {
                self.out.push(']');
                return;
            }
            _ => {}
        }

        let canonical = self
            .provider
            .map(|p| p.canonical_code(code))
            .unwrap_or_else(|| code.to_string());

        if let Some(ch) = lookup_gardiner_unicode(&canonical)
            .or_else(|| lookup_gardiner_unicode(code))
        {
            self.out.push(ch);
            self.mapped_signs += 1;
            if h.modifiers.reversed {
                self.out.push(MIRROR_HORIZONTALLY);
            }
            if let Some(dmg) = shading_modifier(h.modifiers.shading) {
                self.out.push(dmg);
            }
        } else {
            self.unmapped_codes.push(canonical.clone());
            self.out.push('⟨');
            self.out.push_str(&canonical);
            self.out.push('⟩');
        }
    }
}

/// Maps JSesh 4-bit quadrant shading mask (`bit0=TL, bit1=TR, bit2=BL, bit3=BR`)
/// to Unicode `U+13447..U+13455` (`EGYPTIAN HIEROGLYPH MODIFIER DAMAGED AT ...`).
fn shading_modifier(mask: u8) -> Option<char> {
    let m = mask & 0x0F;
    if m == 0 {
        return None;
    }
    // Unicode ordering (U+13447..U+13455):
    // 1:TS, 2:BS, 3:S, 4:TE, 5:T, 6:TS+BE, 7:S+TE, 8:BE, 9:TS+BE(alt), ...
    let cp = match m {
        0b0001 => 0x13447, // TOP START
        0b0100 => 0x13448, // BOTTOM START
        0b0101 => 0x13449, // START
        0b0010 => 0x1344A, // TOP END
        0b0011 => 0x1344B, // TOP
        0b1000 => 0x1344C, // BOTTOM END
        0b1100 => 0x1344D, // BOTTOM
        0b1010 => 0x1344E, // END
        0b1001 => 0x1344F, // TOP START AND BOTTOM END
        0b0110 => 0x13450, // BOTTOM START AND TOP END
        0b0111 => 0x13451, // START AND TOP
        0b1101 => 0x13452, // START AND BOTTOM
        0b1011 => 0x13453, // TOP AND END
        0b1110 => 0x13454, // BOTTOM AND END
        0b1111 => 0x13455, // FULL
        _ => return None,
    };
    char::from_u32(cp)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::glyphs::{GlyphEntry, GlyphIndexData};
    use crate::mdcreader::parse_mdc_model;

    #[test]
    fn converts_classic_mdc_to_unicode_17_with_format_controls() {
        let mut canonical = HashMap::new();
        canonical.insert("Htp".into(), "R4".into());
        canonical.insert("t".into(), "X1".into());
        canonical.insert("p".into(), "Q3".into());
        canonical.insert("ra".into(), "N5".into());
        let provider = GlyphIndexProvider::from_index(
            GlyphIndexData {
                format: 1,
                canonical,
                ligatures: vec![],
                glyphs: HashMap::from([("A1".into(), GlyphEntry::Basic(13.0, 18.0))]),
            },
            None,
        );
        let model = parse_mdc_model("Htp:t*p-<-ra->").unwrap();
        let res = export_to_unicode(&model, Some(&provider));
        assert_eq!(res.mapped_signs, 4);
        assert!(res.unmapped_codes.is_empty());
        assert!(res.text.contains(VERTICAL_JOINER));
        assert!(res.text.contains(HORIZONTAL_JOINER));
        assert!(res.text.contains(BEGIN_ENCLOSURE));
        assert!(res.text.contains(END_ENCLOSURE));
    }
}
