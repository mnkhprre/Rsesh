//! Manuel de Codage to Unicode (including Unicode 17 Egyptian Hieroglyph Format Controls / UAX #57).
//!
//! Port of `jsesh.model.unicode.{MdCToUnicodeConverter, UnicodeFormatRenderer, UnicodeHieroglyphControls, MdcUnicodeTable, UnikemetData}`.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::mdcreader::parse_mdc_structural;
use crate::model::{
    Cadrat, HBox, Hieroglyph, HieroglyphicText, Insert, ModelResult, Overwrite, Stack,
    TextDirection, TopItem,
};
use crate::render::default_glyph_provider;
use crate::render::glyph_drawer::{resolve_hieroglyph_info, symbol_code_for_code};
use crate::render::style::{shading_code, symbol_codes};
use crate::shared_vocabulary::InsertionDirection;

/// Egyptian Hieroglyph Format Controls (Unicode 17, block U+13430..U+1345F) and
/// variation selectors used for rotations.
pub mod controls {
    use super::*;

    pub const VERTICAL_JOINER: char = '\u{13430}';
    pub const HORIZONTAL_JOINER: char = '\u{13431}';
    pub const INSERT_AT_TOP_START: char = '\u{13432}';
    pub const INSERT_AT_BOTTOM_START: char = '\u{13433}';
    pub const INSERT_AT_TOP_END: char = '\u{13434}';
    pub const INSERT_AT_BOTTOM_END: char = '\u{13435}';
    pub const OVERLAY_MIDDLE: char = '\u{13436}';
    pub const BEGIN_SEGMENT: char = '\u{13437}';
    pub const END_SEGMENT: char = '\u{13438}';
    pub const INSERT_AT_MIDDLE: char = '\u{13439}';
    pub const INSERT_AT_TOP: char = '\u{1343A}';
    pub const INSERT_AT_BOTTOM: char = '\u{1343B}';
    pub const BEGIN_ENCLOSURE: char = '\u{1343C}';
    pub const END_ENCLOSURE: char = '\u{1343D}';
    pub const BEGIN_WALLED_ENCLOSURE: char = '\u{1343E}';
    pub const END_WALLED_ENCLOSURE: char = '\u{1343F}';
    pub const MIRROR_HORIZONTALLY: char = '\u{13440}';
    pub const FULL_BLANK: char = '\u{13441}';
    pub const HALF_BLANK: char = '\u{13442}';
    pub const LOST_SIGN: char = '\u{13443}';
    pub const HALF_LOST_SIGN: char = '\u{13444}';
    pub const TALL_LOST_SIGN: char = '\u{13445}';
    pub const WIDE_LOST_SIGN: char = '\u{13446}';

    pub const MODIFIER_DAMAGED_FIRST: u32 = 0x13447;
    pub const MODIFIER_DAMAGED: char = '\u{13455}';

    pub const VS1_ROTATE_90: char = '\u{FE00}';
    pub const VS2_ROTATE_180: char = '\u{FE01}';
    pub const VS3_ROTATE_270: char = '\u{FE02}';
    pub const VS4_ROTATE_15_75: char = '\u{FE03}';
    pub const VS7_ROTATE_285_345: char = '\u{FE06}';

    /// Format control inserting a sign at the given position, or `None` for `Start`/`End`.
    pub fn insertion_control(direction: InsertionDirection) -> Option<char> {
        match direction {
            InsertionDirection::TopStart => Some(INSERT_AT_TOP_START),
            InsertionDirection::BottomStart => Some(INSERT_AT_BOTTOM_START),
            InsertionDirection::TopEnd => Some(INSERT_AT_TOP_END),
            InsertionDirection::BottomEnd => Some(INSERT_AT_BOTTOM_END),
            InsertionDirection::Center => Some(INSERT_AT_MIDDLE),
            InsertionDirection::Top => Some(INSERT_AT_TOP),
            InsertionDirection::Bottom => Some(INSERT_AT_BOTTOM),
            InsertionDirection::Start | InsertionDirection::End => None,
        }
    }

    /// Damage modifier (`U+13447..U+13455`) for a `shading_code` mask.
    pub fn damage_modifier(shading: u8) -> Option<char> {
        let mut mask = 0u32;
        if (shading & shading_code::TOP_START) != 0 {
            mask |= 1;
        }
        if (shading & shading_code::BOTTOM_START) != 0 {
            mask |= 2;
        }
        if (shading & shading_code::TOP_END) != 0 {
            mask |= 4;
        }
        if (shading & shading_code::BOTTOM_END) != 0 {
            mask |= 8;
        }
        if mask == 0 {
            None
        } else {
            char::from_u32(MODIFIER_DAMAGED_FIRST - 1 + mask)
        }
    }

    /// Variation selector for a clockwise rotation angle in `[0, 360)`.
    pub fn rotation_selector(clockwise_angle: i32) -> Option<char> {
        let a = clockwise_angle.rem_euclid(360);
        match a {
            90 => Some(VS1_ROTATE_90),
            180 => Some(VS2_ROTATE_180),
            270 => Some(VS3_ROTATE_270),
            15..=75 => Some(VS4_ROTATE_15_75),
            285..=345 => Some(VS7_ROTATE_285_345),
            _ => None,
        }
    }
}

const MDC2UNICODE_DATA: &str =
    include_str!("../../jsesh/src/main/resources/jsesh/model/unicode/mdc2unicode.txt");
const NAMEMDC_DATA: &str =
    include_str!("../../jsesh/src/main/resources/jsesh/model/unicode/namemdc.csv");
const NAMEMDC_STATUS_DATA: &str =
    include_str!("../../jsesh/src/main/resources/jsesh/model/unicode/namemdc-status.csv");
const ROTATION_VARIANTS_DATA: &str =
    include_str!("../../jsesh/src/main/resources/jsesh/model/unicode/rotation-variants.txt");

/// Standardized rotation variation sequences from Unikemet (UAX #57).
pub struct UnikemetData {
    variants: HashSet<u64>,
}

impl UnikemetData {
    pub fn global() -> &'static Self {
        static INSTANCE: OnceLock<UnikemetData> = OnceLock::new();
        INSTANCE.get_or_init(Self::load)
    }

    fn key(cp: u32, vs: u32) -> u64 {
        ((cp as u64) << 32) | (vs as u64)
    }

    fn load() -> Self {
        let mut variants = HashSet::new();
        for line in ROTATION_VARIANTS_DATA.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.split('\t');
            let (Some(cp_hex), Some(vs_hex)) = (parts.next(), parts.next()) else {
                continue;
            };
            if let (Ok(cp), Ok(vs)) = (
                u32::from_str_radix(cp_hex, 16),
                u32::from_str_radix(vs_hex, 16),
            ) {
                variants.insert(Self::key(cp, vs));
            }
        }
        Self { variants }
    }

    pub fn has_variation_sequence(&self, code_point: char, selector: char) -> bool {
        self.variants
            .contains(&Self::key(code_point as u32, selector as u32))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EntryStatus {
    Confirmed,
    Approximate,
    Composite,
    Unknown,
}

impl EntryStatus {
    fn parse(s: &str) -> Self {
        match s.trim().to_ascii_uppercase().as_str() {
            "CONFIRMED" => Self::Confirmed,
            "APPROXIMATE" => Self::Approximate,
            "COMPOSITE" => Self::Composite,
            _ => Self::Unknown,
        }
    }
}

/// Mapping table between Manuel de Codage sign codes and Unicode characters.
pub struct MdcUnicodeTable {
    exact_map: HashMap<String, String>,
    approximate_map: HashMap<String, String>,
    supplementary_count: usize,
}

impl MdcUnicodeTable {
    pub fn global() -> &'static Self {
        static INSTANCE: OnceLock<MdcUnicodeTable> = OnceLock::new();
        INSTANCE.get_or_init(Self::load)
    }

    fn canonical(sign_code: &str) -> String {
        default_glyph_provider().canonical_code(sign_code)
    }

    fn load() -> Self {
        let mut exact_map = HashMap::new();
        for line in MDC2UNICODE_DATA.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() < 3 {
                continue;
            }
            let hex = fields[2].strip_prefix("0x").unwrap_or(fields[2]);
            if let Ok(cp) = u32::from_str_radix(hex, 16) {
                if let Some(ch) = char::from_u32(cp) {
                    exact_map.insert(fields[0].to_string(), ch.to_string());
                }
            }
        }

        let mut statuses = HashMap::new();
        for line in NAMEMDC_STATUS_DATA.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once(',') {
                statuses.insert(k.to_string(), EntryStatus::parse(v));
            }
        }

        let mut approximate_map = HashMap::new();
        let mut supplementary_count = 0usize;
        for line in NAMEMDC_DATA.lines() {
            let line = line.trim();
            let Some((raw_code, unicode)) = line.split_once(',') else {
                continue;
            };
            if raw_code.is_empty() || unicode.is_empty() {
                continue;
            }
            let status = statuses
                .get(raw_code)
                .copied()
                .unwrap_or(EntryStatus::Unknown);
            if status == EntryStatus::Composite || unicode.chars().count() != 1 {
                continue;
            }
            let code = Self::canonical(raw_code);
            if exact_map.contains_key(&code) {
                continue;
            }
            if status == EntryStatus::Confirmed {
                exact_map.insert(code.clone(), unicode.to_string());
                approximate_map.remove(&code);
                supplementary_count += 1;
            } else {
                approximate_map
                    .entry(code)
                    .or_insert_with(|| unicode.to_string());
            }
        }

        Self {
            exact_map,
            approximate_map,
            supplementary_count,
        }
    }

    pub fn supplementary_count(&self) -> usize {
        self.supplementary_count
    }

    pub fn approximate_count(&self) -> usize {
        self.approximate_map.len()
    }

    pub fn get_unicode_for(&self, sign_code: &str, include_approximations: bool) -> String {
        let code = Self::canonical(sign_code);
        if let Some(u) = self.exact_map.get(&code) {
            return u.clone();
        }
        if include_approximations {
            if let Some(u) = self.approximate_map.get(&code) {
                return u.clone();
            }
        }
        sign_code.to_string()
    }

    pub fn has_unicode(&self, sign_code: &str, include_approximations: bool) -> bool {
        let code = Self::canonical(sign_code);
        self.exact_map.contains_key(&code)
            || (include_approximations && self.approximate_map.contains_key(&code))
    }

    pub fn is_approximate(&self, sign_code: &str) -> bool {
        let code = Self::canonical(sign_code);
        !self.exact_map.contains_key(&code) && self.approximate_map.contains_key(&code)
    }
}

/// Options controlling MdC to Unicode conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MdCToUnicodeOptions {
    pub include_format_control_chars: bool,
    pub include_approximations: bool,
    pub text_direction: TextDirection,
}

impl Default for MdCToUnicodeOptions {
    fn default() -> Self {
        Self {
            include_format_control_chars: false,
            include_approximations: false,
            text_direction: TextDirection::LeftToRight,
        }
    }
}

/// Converter from Manuel de Codage to Unicode 17 (`MdCToUnicodeConverter`).
#[derive(Debug, Clone, Default)]
pub struct MdCToUnicodeConverter {
    pub options: MdCToUnicodeOptions,
}

impl MdCToUnicodeConverter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_options(options: MdCToUnicodeOptions) -> Self {
        Self { options }
    }

    pub fn set_include_format_control_chars(&mut self, value: bool) {
        self.options.include_format_control_chars = value;
    }

    pub fn set_include_approximations(&mut self, value: bool) {
        self.options.include_approximations = value;
    }

    pub fn set_text_direction(&mut self, direction: TextDirection) {
        self.options.text_direction = direction;
    }

    pub fn convert_to_unicode(&self, text: &HieroglyphicText) -> String {
        let mut out = String::new();
        self.write_top_items(&text.top_items, &mut out);
        out
    }

    pub fn convert_mdc_to_unicode(&self, mdc: &str) -> ModelResult<String> {
        let doc = parse_mdc_structural(mdc)?;
        Ok(self.convert_to_unicode(&doc))
    }

    fn write_top_items(&self, items: &[TopItem], out: &mut String) {
        for item in items {
            self.write_top_item(item, out);
        }
    }

    fn write_top_item(&self, item: &TopItem, out: &mut String) {
        match item {
            TopItem::Hieroglyph(h) => {
                if self.options.include_format_control_chars {
                    let renderer = UnicodeFormatRenderer {
                        text_direction: self.options.text_direction,
                        include_approximations: self.options.include_approximations,
                    };
                    out.push_str(&renderer.render_hieroglyph(h).text);
                } else {
                    out.push_str(&self.plain_hieroglyph(h));
                }
            }
            TopItem::Cadrat(c) => {
                if self.options.include_format_control_chars {
                    let renderer = UnicodeFormatRenderer {
                        text_direction: self.options.text_direction,
                        include_approximations: self.options.include_approximations,
                    };
                    out.push_str(&renderer.render_cadrat(c).text);
                } else {
                    self.write_cadrat_plain(c, out);
                }
            }
            TopItem::Insert(ins) if self.options.include_format_control_chars => {
                let renderer = UnicodeFormatRenderer {
                    text_direction: self.options.text_direction,
                    include_approximations: self.options.include_approximations,
                };
                out.push_str(&renderer.render_insert(ins).text);
            }
            TopItem::Overwrite(ow) if self.options.include_format_control_chars => {
                let renderer = UnicodeFormatRenderer {
                    text_direction: self.options.text_direction,
                    include_approximations: self.options.include_approximations,
                };
                out.push_str(&renderer.render_overwrite(ow).text);
            }
            TopItem::Stack(st) if self.options.include_format_control_chars => {
                let renderer = UnicodeFormatRenderer {
                    text_direction: self.options.text_direction,
                    include_approximations: self.options.include_approximations,
                };
                out.push_str(&renderer.render_stack(st).text);
            }
            TopItem::Insert(ins) => {
                self.write_top_items(&ins.first_items, out);
                self.write_top_items(&ins.second_items, out);
            }
            TopItem::Overwrite(ow) => {
                out.push_str(&self.plain_hieroglyph(&ow.first));
                out.push_str(&self.plain_hieroglyph(&ow.second));
            }
            TopItem::Stack(st) => {
                self.write_top_items(&st.first_items, out);
                self.write_top_items(&st.second_items, out);
            }
            TopItem::Cartouche(c) => self.write_top_items(&c.text.top_items, out),
            TopItem::Zone(z) => self.write_top_items(&z.content.items, out),
            TopItem::SubCadrat(s) => self.write_top_items(&s.content, out),
            TopItem::Philology(p) => self.write_top_items(&p.content, out),
            TopItem::Ligature(l) => {
                for h in &l.hieroglyphs {
                    out.push_str(&self.plain_hieroglyph(h));
                }
            }
            TopItem::AbsoluteGroup(g) => {
                for h in &g.hieroglyphs {
                    out.push_str(&self.plain_hieroglyph(h));
                }
            }
            TopItem::ComplexLigature(cl) => {
                if let Some(b) = &cl.before_group {
                    self.write_top_item(b, out);
                }
                out.push_str(&self.plain_hieroglyph(&cl.hieroglyph));
                if let Some(a) = &cl.after_group {
                    self.write_top_item(a, out);
                }
            }
            TopItem::LineBreak(_) | TopItem::PageBreak(_) => out.push('\n'),
            TopItem::AlphabeticText(_)
            | TopItem::AbsoluteTab(_)
            | TopItem::Tab(_)
            | TopItem::HRule(_)
            | TopItem::RunningAnnotation(_)
            | TopItem::Superscript(_)
            | TopItem::Kerning(_)
            | TopItem::Other => {}
        }
    }

    fn write_cadrat_plain(&self, c: &Cadrat, out: &mut String) {
        if c.h_boxes.is_empty() {
            self.write_top_items(&c.children, out);
        } else {
            for hbox in &c.h_boxes {
                self.write_top_items(&hbox.elements, out);
            }
        }
    }

    fn plain_hieroglyph(&self, h: &Hieroglyph) -> String {
        let code_type = symbol_code_for_code(&h.sign_code.code);
        match code_type {
            symbol_codes::MDCCODE => MdcUnicodeTable::global()
                .get_unicode_for(&h.sign_code.code, self.options.include_approximations),
            symbol_codes::SMALLTEXT => h.sign_code.code.clone(),
            _ => string_for_philology(code_type).to_string(),
        }
    }
}

// ---- UnicodeFormatRenderer ----

const ATOM: u8 = 0;
const INSERTION: u8 = 1;
const OVERLAY: u8 = 2;
const HJ: u8 = 3;
const VJ: u8 = 4;
const SEQUENCE: u8 = 5;

#[derive(Clone)]
struct Expr {
    text: String,
    level: u8,
    encoded: bool,
    first_sign: Option<char>,
}

impl Expr {
    fn empty() -> Self {
        Self {
            text: String::new(),
            level: ATOM,
            encoded: true,
            first_sign: None,
        }
    }
}

struct UnicodeFormatRenderer {
    text_direction: TextDirection,
    include_approximations: bool,
}

impl UnicodeFormatRenderer {
    fn render_item(&self, item: &TopItem) -> Expr {
        match item {
            TopItem::Hieroglyph(h) => self.render_hieroglyph(h),
            TopItem::Cadrat(c) => self.render_cadrat(c),
            TopItem::Insert(i) => self.render_insert(i),
            TopItem::Overwrite(o) => self.render_overwrite(o),
            TopItem::Stack(s) => self.render_stack(s),
            TopItem::SubCadrat(s) => self.render_items(&s.content),
            TopItem::Philology(p) => self.render_items(&p.content),
            TopItem::Ligature(l) => {
                let items: Vec<Expr> = l
                    .hieroglyphs
                    .iter()
                    .map(|h| self.render_hieroglyph(h))
                    .collect();
                self.sequence(items)
            }
            TopItem::AbsoluteGroup(g) => {
                let items: Vec<Expr> = g
                    .hieroglyphs
                    .iter()
                    .map(|h| self.render_hieroglyph(h))
                    .collect();
                self.sequence(items)
            }
            TopItem::ComplexLigature(cl) => {
                let mut items = Vec::new();
                if let Some(b) = &cl.before_group {
                    items.push(self.render_item(b));
                }
                items.push(self.render_hieroglyph(&cl.hieroglyph));
                if let Some(a) = &cl.after_group {
                    items.push(self.render_item(a));
                }
                self.sequence(items)
            }
            TopItem::Cartouche(c) => self.render_items(&c.text.top_items),
            TopItem::Zone(z) => self.render_items(&z.content.items),
            TopItem::LineBreak(_) | TopItem::PageBreak(_) => Expr {
                text: "\n".to_string(),
                level: ATOM,
                encoded: true,
                first_sign: None,
            },
            _ => Expr::empty(),
        }
    }

    fn render_items(&self, items: &[TopItem]) -> Expr {
        let exprs: Vec<Expr> = items.iter().map(|i| self.render_item(i)).collect();
        self.sequence(exprs)
    }

    fn sequence(&self, items: Vec<Expr>) -> Expr {
        if items.is_empty() {
            return Expr::empty();
        }
        if items.len() == 1 {
            return items.into_iter().next().unwrap();
        }
        let first_sign = items[0].first_sign;
        let mut text = String::new();
        let mut encoded = true;
        for x in items {
            text.push_str(&x.text);
            encoded &= x.encoded;
        }
        Expr {
            text,
            level: SEQUENCE,
            encoded,
            first_sign,
        }
    }

    fn render_cadrat(&self, cadrat: &Cadrat) -> Expr {
        let mut result = if cadrat.h_boxes.is_empty() {
            let items: Vec<Expr> = cadrat
                .children
                .iter()
                .map(|c| self.render_item(c))
                .collect();
            self.join(&items, controls::VERTICAL_JOINER, VJ)
        } else {
            let items: Vec<Expr> = cadrat
                .h_boxes
                .iter()
                .map(|hb| self.render_hbox(hb))
                .collect();
            self.join(&items, controls::VERTICAL_JOINER, VJ)
        };
        if let Some(damage) = controls::damage_modifier(cadrat.shading) {
            if result.encoded && !result.text.is_empty() {
                let atom = self.group(result, ATOM);
                result = Expr {
                    text: format!("{}{}", atom.text, damage),
                    level: ATOM,
                    encoded: true,
                    first_sign: atom.first_sign,
                };
            }
        }
        result
    }

    fn render_hbox(&self, hbox: &HBox) -> Expr {
        let items: Vec<Expr> = hbox
            .elements
            .iter()
            .map(|e| self.render_item(e))
            .collect();
        self.join(&items, controls::HORIZONTAL_JOINER, HJ)
    }

    fn join(&self, items: &[Expr], joiner: char, level: u8) -> Expr {
        let non_empty: Vec<&Expr> = items.iter().filter(|x| !x.text.is_empty()).collect();
        if non_empty.is_empty() {
            return Expr::empty();
        }
        if non_empty.len() == 1 {
            return non_empty[0].clone();
        }
        let mut text = String::new();
        let mut encoded = true;
        for (i, &raw) in non_empty.iter().enumerate() {
            if i > 0 {
                text.push(joiner);
            }
            let item = self.group(raw.clone(), level);
            text.push_str(&item.text);
            encoded &= item.encoded;
        }
        Expr {
            text,
            level,
            encoded,
            first_sign: non_empty[0].first_sign,
        }
    }

    fn group(&self, e: Expr, max_level: u8) -> Expr {
        if e.level <= max_level {
            e
        } else {
            Expr {
                text: format!("{}{}{}", controls::BEGIN_SEGMENT, e.text, controls::END_SEGMENT),
                level: ATOM,
                encoded: e.encoded,
                first_sign: e.first_sign,
            }
        }
    }

    fn render_insert(&self, ins: &Insert) -> Expr {
        let (main_items, inserted_items) = if ins.target <= 1 {
            (&ins.first_items, &ins.second_items)
        } else {
            (&ins.second_items, &ins.first_items)
        };
        let main = self.render_items(main_items);
        let inserted = self.render_items(inserted_items);
        let control = controls::insertion_control(ins.direction);
        if control.is_none()
            || !main.encoded
            || !inserted.encoded
            || main.text.is_empty()
            || inserted.text.is_empty()
        {
            return self.sequence(vec![
                self.render_items(&ins.first_items),
                self.render_items(&ins.second_items),
            ]);
        }
        let container = self.group(main, INSERTION);
        let contained = self.group(inserted, ATOM);
        Expr {
            text: format!("{}{}{}", container.text, control.unwrap(), contained.text),
            level: INSERTION,
            encoded: true,
            first_sign: container.first_sign,
        }
    }

    fn render_overwrite(&self, ow: &Overwrite) -> Expr {
        self.render_overlay(vec![
            self.render_hieroglyph(&ow.first),
            self.render_hieroglyph(&ow.second),
        ])
    }

    fn render_overlay(&self, elements: Vec<Expr>) -> Expr {
        if elements.iter().any(|x| !x.encoded || x.text.is_empty()) {
            return self.sequence(elements);
        }
        let first_sign = elements.first().and_then(|e| e.first_sign);
        let mut text = String::new();
        for (i, el) in elements.into_iter().enumerate() {
            let x = if i == 0 {
                self.group(el, OVERLAY)
            } else {
                self.group(el, ATOM)
            };
            if i > 0 {
                text.push(controls::OVERLAY_MIDDLE);
            }
            text.push_str(&x.text);
        }
        Expr {
            text,
            level: OVERLAY,
            encoded: true,
            first_sign,
        }
    }

    fn render_stack(&self, stack: &Stack) -> Expr {
        if let (Some(f), Some(s)) = (
            single_sign(&stack.first_items),
            single_sign(&stack.second_items),
        ) {
            return self.render_overlay(vec![self.render_hieroglyph(f), self.render_hieroglyph(s)]);
        }
        self.render_overlay(vec![
            self.render_items(&stack.first_items),
            self.render_items(&stack.second_items),
        ])
    }

    fn render_hieroglyph(&self, h: &Hieroglyph) -> Expr {
        let code_type = symbol_code_for_code(&h.sign_code.code);
        if code_type == symbol_codes::SMALLTEXT {
            return Expr {
                text: h.sign_code.code.clone(),
                level: ATOM,
                encoded: true,
                first_sign: None,
            };
        }
        if code_type != symbol_codes::MDCCODE {
            return Expr {
                text: string_for_philology(code_type).to_string(),
                level: ATOM,
                encoded: true,
                first_sign: None,
            };
        }
        let table = MdcUnicodeTable::global();
        let unicode = table.get_unicode_for(&h.sign_code.code, self.include_approximations);
        if !table.has_unicode(&h.sign_code.code, self.include_approximations) {
            return Expr {
                text: unicode,
                level: ATOM,
                encoded: false,
                first_sign: None,
            };
        }
        let info = resolve_hieroglyph_info(h);
        let first = unicode.chars().next();
        let mut text = unicode;
        if text.chars().count() == 1 {
            if let Some(cp) = first {
                let a = if self.text_direction == TextDirection::LeftToRight {
                    info.angle
                } else {
                    (360 - info.angle).rem_euclid(360)
                };
                if let Some(vs) = controls::rotation_selector(a) {
                    if UnikemetData::global().has_variation_sequence(cp, vs) {
                        text.push(vs);
                    }
                }
            }
        }
        if info.is_reversed {
            text.push(controls::MIRROR_HORIZONTALLY);
        }
        if let Some(shading_str) = h
            .modifiers
            .iter()
            .find(|m| m.name == "shading")
            .and_then(|m| m.value.as_deref())
        {
            if shading_str.parse::<i32>().is_ok() {
                if let Some(damage) = controls::damage_modifier(parse_shading_digits(shading_str))
                {
                    text.push(damage);
                }
            }
        }
        Expr {
            text,
            level: ATOM,
            encoded: true,
            first_sign: first,
        }
    }
}

fn single_sign(items: &[TopItem]) -> Option<&Hieroglyph> {
    let mut leaves = Vec::new();
    if !collect_signs_and_spaces(items, &mut leaves) {
        return None;
    }
    let mut found: Option<&Hieroglyph> = None;
    for h in leaves {
        let code_type = symbol_code_for_code(&h.sign_code.code);
        if code_type == symbol_codes::HALFSPACE || code_type == symbol_codes::FULLSPACE {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = Some(h);
    }
    found
}

fn collect_signs_and_spaces<'a>(items: &'a [TopItem], out: &mut Vec<&'a Hieroglyph>) -> bool {
    for item in items {
        match item {
            TopItem::Hieroglyph(h) => out.push(h),
            TopItem::SubCadrat(s) => {
                if !collect_signs_and_spaces(&s.content, out) {
                    return false;
                }
            }
            TopItem::Cadrat(c) => {
                if c.h_boxes.is_empty() {
                    if !collect_signs_and_spaces(&c.children, out) {
                        return false;
                    }
                } else {
                    for hb in &c.h_boxes {
                        if !collect_signs_and_spaces(&hb.elements, out) {
                            return false;
                        }
                    }
                }
            }
            _ => return false,
        }
    }
    true
}

fn parse_shading_digits(s: &str) -> u8 {
    let mut result = 0u8;
    for c in s.chars() {
        match c {
            '1' => result |= shading_code::TOP_START,
            '2' => result |= shading_code::TOP_END,
            '3' => result |= shading_code::BOTTOM_START,
            '4' => result |= shading_code::BOTTOM_END,
            _ => {}
        }
    }
    result
}

pub fn string_for_philology(symbol_code: i32) -> &'static str {
    match symbol_code {
        symbol_codes::BEGINERASE => "[",
        symbol_codes::ENDERASE => "]",
        symbol_codes::BEGINEDITORADDITION => "<",
        symbol_codes::ENDEDITORADDITION => ">",
        symbol_codes::BEGINEDITORSUPERFLUOUS => "{",
        symbol_codes::ENDEDITORSUPERFLUOUS => "}",
        symbol_codes::BEGINPREVIOUSLYREADABLE => "[|",
        symbol_codes::ENDPREVIOUSLYREADABLE => "|]",
        symbol_codes::BEGINSCRIBEADDITION | symbol_codes::ENDSCRIBEADDITION => "'",
        symbol_codes::BLACKPOINT => "●",
        symbol_codes::REDPOINT => "○",
        symbol_codes::FULLSHADE
        | symbol_codes::HORIZONTALSHADE
        | symbol_codes::VERTICALSHADE
        | symbol_codes::QUATERSHADE => "▨",
        symbol_codes::FULLSPACE => " ",
        symbol_codes::HALFSPACE => "\u{2009}",
        _ => "??",
    }
}
