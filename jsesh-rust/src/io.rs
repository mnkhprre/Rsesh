use std::collections::HashSet;

use crate::document_preferences::{
    document_preferences_to_map, is_managed_document_header_key, DocumentPreferences,
};
use crate::embedded_signs::{embedded_signs_to_map, EmbeddedSigns};
use crate::layout_settings::is_layout_setting_name;
use crate::mdcreader::{
    parse_mdc_body_with_options, parse_mdc_structural_with_recovery, MdcDialect,
};
/// Document I/O: `.gly` / `.hie` / WinGlyph / MacScribe read/write,
/// JSesh `++JSesh_… +s` header codec, and `SignIdManager`.
use crate::model::*;

/// The prefix of a JSesh header property line.
pub const JSESH_INFO_PREFIX: &str = "++JSesh_";
/// The version written in `JSesh_Info` (matches `jsesh-js` `writeJSeshHeader`).
pub const HEADER_VERSION: &str = "2.0";
/// Sign modifier name holding a sign's unique ID (`\sid2424`).
pub const SIGN_ID_MODIFIER: &str = "sid";
/// Header property recording the highest sign ID ever given in a numbered document.
pub const SIGN_ID_MAX_KEY: &str = "JSesh_max_sign_id";

/// What [`SignIdManager`] does with sign IDs in a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SignIdPolicy {
    /// Leave sign IDs alone (default for bare editor sessions/snippets).
    #[default]
    Unmanaged,
    /// Strip sign IDs on insertion/replacement (default for unnumbered documents).
    Strip,
    /// Assign and preserve unique positive integer `\sidN` modifiers on real signs.
    Numbered,
}

/// Manages unique per-sign IDs (`\sidN`), matching `jsesh.document.SignIdManager`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SignIdManager {
    policy: SignIdPolicy,
    max_id: i32,
    numbered_in_header: bool,
}

impl SignIdManager {
    pub fn new(policy: SignIdPolicy) -> Self {
        Self {
            policy,
            max_id: 0,
            numbered_in_header: false,
        }
    }

    pub fn policy(&self) -> SignIdPolicy {
        self.policy
    }

    pub fn set_policy(&mut self, policy: SignIdPolicy) {
        self.policy = policy;
    }

    pub fn is_numbered(&self) -> bool {
        self.policy == SignIdPolicy::Numbered
    }

    pub fn max_id(&self) -> i32 {
        self.max_id
    }

    pub fn raise_max_id(&mut self, id: i32) {
        if id > self.max_id {
            self.max_id = id;
        }
    }

    pub fn set_from_header(&mut self, max: i32) {
        self.numbered_in_header = true;
        self.raise_max_id(max);
    }

    pub fn get_id(h: &Hieroglyph) -> i32 {
        h.modifiers
            .iter()
            .rfind(|m| m.name == SIGN_ID_MODIFIER)
            .and_then(|m| m.value.as_deref())
            .and_then(|v| v.trim().parse::<i32>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(0)
    }

    pub fn is_numberable(h: &Hieroglyph) -> bool {
        h.is_mdc_code
    }

    pub fn set_id(h: &mut Hieroglyph, id: i32) {
        h.modifiers.retain(|m| m.name != SIGN_ID_MODIFIER);
        if id > 0 {
            h.modifiers.push(Modifier {
                name: SIGN_ID_MODIFIER.to_string(),
                value: Some(id.to_string()),
            });
        }
    }

    /// Removes `sid` modifiers from all numberable signs in `items`.
    pub fn strip(items: &mut [TopItem]) {
        visit_numberable_hieroglyphs_mut(items, &mut |h| {
            Self::set_id(h, 0);
        });
    }

    /// Prepares items about to be inserted into the text.
    pub fn prepare_insertion(&mut self, inserted: &mut [TopItem]) {
        match self.policy {
            SignIdPolicy::Numbered => {
                visit_numberable_hieroglyphs_mut(inserted, &mut |h| {
                    self.max_id += 1;
                    Self::set_id(h, self.max_id);
                });
            }
            SignIdPolicy::Strip => Self::strip(inserted),
            SignIdPolicy::Unmanaged => {}
        }
    }

    /// Prepares items about to replace `removed` in the text.
    pub fn prepare_replacement(&mut self, removed: &[TopItem], inserted: &mut [TopItem]) {
        match self.policy {
            SignIdPolicy::Numbered => {
                let mut available = HashSet::new();
                collect_numberable_ids(removed, &mut available);
                visit_numberable_hieroglyphs_mut(inserted, &mut |h| {
                    let id = Self::get_id(h);
                    if id > 0 && available.remove(&id) {
                        self.raise_max_id(id);
                    } else {
                        self.max_id += 1;
                        Self::set_id(h, self.max_id);
                    }
                });
            }
            SignIdPolicy::Strip => Self::strip(inserted),
            SignIdPolicy::Unmanaged => {}
        }
    }

    /// Adopts a newly loaded text, fixing duplicate sign IDs and raising `max_id`.
    pub fn adopt(&mut self, text: &mut HieroglyphicText) {
        if self.policy == SignIdPolicy::Unmanaged {
            return;
        }
        let mut has_ids = false;
        let mut highest = 0i32;
        visit_numberable_hieroglyphs(&text.top_items, &mut |h| {
            let id = Self::get_id(h);
            if id > 0 {
                has_ids = true;
                highest = highest.max(id);
            }
        });
        if !has_ids && !self.numbered_in_header {
            self.policy = SignIdPolicy::Strip;
            return;
        }
        self.policy = SignIdPolicy::Numbered;
        self.numbered_in_header = false;
        self.raise_max_id(highest);

        let mut seen = HashSet::new();
        visit_numberable_hieroglyphs_mut(&mut text.top_items, &mut |h| {
            let id = Self::get_id(h);
            if id > 0 && !seen.insert(id) {
                self.max_id += 1;
                Self::set_id(h, self.max_id);
            }
        });
    }
}

/// Reads `JSesh_max_sign_id` from header properties into `manager` (`SignIdsHeaderCodec.fromHeader`).
pub fn sign_ids_from_map(properties: &[(String, String)], manager: &mut SignIdManager) {
    if let Some((_, value)) = properties.iter().find(|(k, _)| k == SIGN_ID_MAX_KEY) {
        if let Ok(max) = value.trim().parse::<i32>() {
            if max >= 0 {
                manager.set_from_header(max);
            }
        }
    }
}

/// Serializes `manager` into header properties (`SignIdsHeaderCodec.toHeader`).
pub fn sign_ids_to_map(manager: &SignIdManager) -> Vec<(String, String)> {
    if manager.is_numbered() {
        vec![(SIGN_ID_MAX_KEY.to_string(), manager.max_id().to_string())]
    } else {
        Vec::new()
    }
}

/// True for header keys managed by JSesh preference/sign-id/embedded-sign codecs.
pub fn is_managed_header_key(key: &str) -> bool {
    if key == "JSesh_Info"
        || key == SIGN_ID_MAX_KEY
        || key == "JSesh_max_embedded_sign_id"
        || key.starts_with("JSesh_embedded_sign_")
        || is_managed_document_header_key(key)
    {
        return true;
    }
    key.strip_prefix(JSESH_INFO_PREFIX)
        .is_some_and(is_layout_setting_name)
}

fn collect_numberable_ids(items: &[TopItem], out: &mut HashSet<i32>) {
    visit_numberable_hieroglyphs(items, &mut |h| {
        let id = SignIdManager::get_id(h);
        if id > 0 {
            out.insert(id);
        }
    });
}

fn visit_numberable_hieroglyphs(items: &[TopItem], visitor: &mut impl FnMut(&Hieroglyph)) {
    for item in items {
        visit_item_numberable_hieroglyphs(item, visitor);
    }
}

fn visit_item_numberable_hieroglyphs(item: &TopItem, visitor: &mut impl FnMut(&Hieroglyph)) {
    match item {
        TopItem::Hieroglyph(h) => {
            if SignIdManager::is_numberable(h) {
                visitor(h);
            }
        }
        TopItem::Cadrat(c) => {
            if !c.h_boxes.is_empty() {
                for hb in &c.h_boxes {
                    visit_numberable_hieroglyphs(&hb.elements, visitor);
                }
            } else {
                visit_numberable_hieroglyphs(&c.children, visitor);
            }
        }
        TopItem::Cartouche(c) => visit_numberable_hieroglyphs(&c.text.top_items, visitor),
        TopItem::Zone(z) => visit_numberable_hieroglyphs(&z.content.items, visitor),
        TopItem::ComplexLigature(l) => {
            if let Some(before) = &l.before_group {
                visit_item_numberable_hieroglyphs(before, visitor);
            }
            if SignIdManager::is_numberable(&l.hieroglyph) {
                visitor(&l.hieroglyph);
            }
            if let Some(after) = &l.after_group {
                visit_item_numberable_hieroglyphs(after, visitor);
            }
        }
        TopItem::SubCadrat(s) => visit_numberable_hieroglyphs(&s.content, visitor),
        TopItem::Ligature(l) => {
            for h in &l.hieroglyphs {
                if SignIdManager::is_numberable(h) {
                    visitor(h);
                }
            }
        }
        TopItem::AbsoluteGroup(g) => {
            for h in &g.hieroglyphs {
                if SignIdManager::is_numberable(h) {
                    visitor(h);
                }
            }
        }
        TopItem::Overwrite(o) => {
            if SignIdManager::is_numberable(&o.first) {
                visitor(&o.first);
            }
            if SignIdManager::is_numberable(&o.second) {
                visitor(&o.second);
            }
        }
        TopItem::Insert(i) => {
            visit_numberable_hieroglyphs(&i.first_items, visitor);
            visit_numberable_hieroglyphs(&i.second_items, visitor);
        }
        TopItem::Stack(s) => {
            visit_numberable_hieroglyphs(&s.first_items, visitor);
            visit_numberable_hieroglyphs(&s.second_items, visitor);
        }
        TopItem::Philology(p) => visit_numberable_hieroglyphs(&p.content, visitor),
        _ => {}
    }
}

fn visit_numberable_hieroglyphs_mut(
    items: &mut [TopItem],
    visitor: &mut impl FnMut(&mut Hieroglyph),
) {
    for item in items.iter_mut() {
        visit_item_numberable_hieroglyphs_mut(item, visitor);
    }
}

fn visit_item_numberable_hieroglyphs_mut(
    item: &mut TopItem,
    visitor: &mut impl FnMut(&mut Hieroglyph),
) {
    match item {
        TopItem::Hieroglyph(h) => {
            if SignIdManager::is_numberable(h) {
                visitor(h);
            }
        }
        TopItem::Cadrat(c) => {
            if !c.h_boxes.is_empty() {
                for hb in &mut c.h_boxes {
                    visit_numberable_hieroglyphs_mut(&mut hb.elements, visitor);
                }
                c.children = c
                    .h_boxes
                    .iter()
                    .flat_map(|hb| hb.elements.iter().cloned())
                    .collect();
            } else {
                visit_numberable_hieroglyphs_mut(&mut c.children, visitor);
            }
        }
        TopItem::Cartouche(c) => visit_numberable_hieroglyphs_mut(&mut c.text.top_items, visitor),
        TopItem::Zone(z) => visit_numberable_hieroglyphs_mut(&mut z.content.items, visitor),
        TopItem::ComplexLigature(l) => {
            if let Some(before) = &mut l.before_group {
                visit_item_numberable_hieroglyphs_mut(before, visitor);
            }
            if SignIdManager::is_numberable(&l.hieroglyph) {
                visitor(&mut l.hieroglyph);
            }
            if let Some(after) = &mut l.after_group {
                visit_item_numberable_hieroglyphs_mut(after, visitor);
            }
        }
        TopItem::SubCadrat(s) => visit_numberable_hieroglyphs_mut(&mut s.content, visitor),
        TopItem::Ligature(l) => {
            for h in &mut l.hieroglyphs {
                if SignIdManager::is_numberable(h) {
                    visitor(h);
                }
            }
        }
        TopItem::AbsoluteGroup(g) => {
            for h in &mut g.hieroglyphs {
                if SignIdManager::is_numberable(h) {
                    visitor(h);
                }
            }
        }
        TopItem::Overwrite(o) => {
            if SignIdManager::is_numberable(&o.first) {
                visitor(&mut o.first);
            }
            if SignIdManager::is_numberable(&o.second) {
                visitor(&mut o.second);
            }
        }
        TopItem::Insert(i) => {
            visit_numberable_hieroglyphs_mut(&mut i.first_items, visitor);
            visit_numberable_hieroglyphs_mut(&mut i.second_items, visitor);
        }
        TopItem::Stack(s) => {
            visit_numberable_hieroglyphs_mut(&mut s.first_items, visitor);
            visit_numberable_hieroglyphs_mut(&mut s.second_items, visitor);
        }
        TopItem::Philology(p) => visit_numberable_hieroglyphs_mut(&mut p.content, visitor),
        _ => {}
    }
}

/// The value of a header line `++JSesh_xxx value +s`: the text between the
/// property name and the final ` +s` (may contain spaces); a line without the
/// final ` +s` gives its first word.
fn header_value(line: &str) -> String {
    let start = line.find(' ');
    if let Some(start) = start {
        if line.ends_with(" +s") && line.len() >= start + 4 {
            return line[start + 1..line.len() - 3].to_string();
        }
    }
    line.split(' ').nth(1).unwrap_or("").to_string()
}

/// Split a JSesh file into its header properties and MdC body.
///
/// Properties are kept as strings keyed by their full name (e.g.
/// `JSesh_page_direction`). A leading byte-order mark is ignored. Port of
/// `stripJSeshHeader` in `jsesh-js/packages/core/src/document/header.ts`.
pub fn parse_jsesh_header(source: &str) -> (Vec<(String, String)>, &str) {
    let mut pos = 0;
    if let Some(rest) = source.strip_prefix('\u{feff}') {
        pos = source.len() - rest.len();
    }
    let mut properties: Vec<(String, String)> = Vec::new();
    while source[pos..].starts_with(JSESH_INFO_PREFIX) {
        let rest = &source[pos..];
        let end = rest.find(|c| c == '\n' || c == '\r').unwrap_or(rest.len());
        let line = &rest[..end];
        // key: first token after "++"
        let key = line
            .split(' ')
            .next()
            .unwrap_or("")
            .trim_start_matches("++")
            .to_string();
        let value = header_value(line);
        // `JSeshInfoReader` fills a `HashMap`: a repeated key keeps its last value.
        if let Some(existing) = properties.iter_mut().find(|(k, _)| *k == key) {
            existing.1 = value;
        } else {
            properties.push((key, value));
        }
        pos += end;
        if pos < source.len() {
            if source[pos..].starts_with("\r\n") {
                pos += 2;
            } else {
                pos += 1;
            }
        }
    }
    (properties, &source[pos..])
}

/// Write a JSesh header for `properties` (the `JSesh_Info` line first).
/// Mirrors `writeJSeshHeader`.
pub fn write_jsesh_header(properties: &[(String, String)]) -> String {
    let version = properties
        .iter()
        .find(|(k, v)| k == "JSesh_Info" && !v.trim().is_empty())
        .map(|(_, v)| v.trim())
        .unwrap_or(HEADER_VERSION);
    let mut result = format!("++JSesh_Info {version} +s\n");
    for (key, value) in properties {
        if key != "JSesh_Info" {
            result.push_str(&format!("++{key} {value} +s\n"));
        }
    }
    result
}

/// Result of loading a `.gly` / `.hie` / WinGlyph / MacScribe document.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedGlyDocument {
    pub text: HieroglyphicText,
    pub raw_text: String,
    pub header: String,
    pub body: String,
    pub properties: Vec<(String, String)>,
    pub dialect: MdcDialect,
    pub philology_is_sign: bool,
    pub encoding: String,
    pub sign_ids: SignIdManager,
    pub had_parse_errors: bool,
    pub parse_errors: Vec<String>,
}

/// Prepared save output matching `MDCDocumentWriter.prepareForSaving` and `write`.
#[derive(Debug, Clone, PartialEq)]
pub struct PreparedGlySave {
    pub extension: String,
    pub dialect: MdcDialect,
    pub encoding: String,
    pub header: String,
    pub body: String,
    pub raw_text: String,
    pub properties: Vec<(String, String)>,
    pub philology_is_sign: bool,
    pub bytes: Vec<u8>,
}

/// Decode ISO-8859-1 bytes to UTF-8 string.
pub fn decode_iso_8859_1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

/// Encode string to ISO-8859-1 bytes (replacing out-of-range characters with `?`, matching Java).
pub fn encode_iso_8859_1(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| {
            let code = c as u32;
            if code <= 0xFF {
                code as u8
            } else {
                b'?'
            }
        })
        .collect()
}

/// Replace/set a path's extension (`FileUtils.buildFileWithExtension`).
pub fn path_with_extension(path: &str, ext: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let clean_ext = ext.trim().trim_start_matches('.');
    let mut pb = std::path::PathBuf::from(trimmed);
    if !clean_ext.is_empty() {
        pb.set_extension(clean_ext);
    }
    pb.to_string_lossy().into_owned()
}

/// Decode UTF-8 exactly as Java's `new String(bytes, "UTF-8")`
/// (`String.decodeUTF8_UTF16`): malformed bytes become U+FFFD, and are lost,
/// as in JSesh. Java's replacement rules differ from
/// [`String::from_utf8_lossy`] (an encoded surrogate gives one U+FFFD, not
/// three; a truncated sequence at the end of the input stops decoding), so
/// they are ported here to get the same saved file.
pub fn decode_utf8_like_java(src: &[u8]) -> String {
    const REPL: char = '\u{FFFD}';
    fn not_cont(b: u8) -> bool {
        b & 0xC0 != 0x80
    }
    fn malformed3_2(b1: u8, b2: u8) -> bool {
        (b1 == 0xE0 && b2 & 0xE0 == 0x80) || not_cont(b2)
    }
    fn malformed4_2(b1: u8, b2: u8) -> bool {
        (b1 == 0xF0 && !(0x90..=0xBF).contains(&b2)) || (b1 == 0xF4 && b2 & 0xF0 != 0x80) || not_cont(b2)
    }
    let sl = src.len();
    let mut out = String::with_capacity(sl);
    let mut sp = 0usize;
    while sp < sl {
        let b1 = src[sp];
        sp += 1;
        if b1 < 0x80 {
            out.push(b1 as char);
        } else if b1 >> 5 == 0b110 && b1 & 0x1E != 0 {
            // Two bytes (not overlong).
            if sp < sl {
                let b2 = src[sp];
                sp += 1;
                if not_cont(b2) {
                    out.push(REPL);
                    sp -= 1;
                } else {
                    let c = (((b1 as u32) & 0x1F) << 6) | ((b2 as u32) & 0x3F);
                    out.push(char::from_u32(c).unwrap_or(REPL));
                }
                continue;
            }
            out.push(REPL);
            break;
        } else if b1 >> 4 == 0b1110 {
            // Three bytes.
            if sp + 1 < sl {
                let b2 = src[sp];
                let b3 = src[sp + 1];
                sp += 2;
                if malformed3_2(b1, b2) || not_cont(b3) {
                    out.push(REPL);
                    sp -= 3;
                    // `malformed3`: skip one byte, or two if the second was valid.
                    sp += if malformed3_2(b1, b2) { 1 } else { 2 };
                } else {
                    let c = (((b1 as u32) & 0x0F) << 12)
                        | (((b2 as u32) & 0x3F) << 6)
                        | ((b3 as u32) & 0x3F);
                    // An encoded surrogate is one malformed sequence.
                    out.push(char::from_u32(c).unwrap_or(REPL));
                }
                continue;
            }
            if sp < sl && malformed3_2(b1, src[sp]) {
                out.push(REPL);
                continue;
            }
            out.push(REPL);
            break;
        } else if b1 >> 3 == 0b11110 {
            // Four bytes (0xF0-0xF7).
            if sp + 2 < sl {
                let (b2, b3, b4) = (src[sp], src[sp + 1], src[sp + 2]);
                sp += 3;
                let uc = (((b1 as u32) & 0x07) << 18)
                    | (((b2 as u32) & 0x3F) << 12)
                    | (((b3 as u32) & 0x3F) << 6)
                    | ((b4 as u32) & 0x3F);
                if not_cont(b2) || not_cont(b3) || not_cont(b4) || !(0x10000..=0x10FFFF).contains(&uc) {
                    out.push(REPL);
                    sp -= 4;
                    // `malformed4`.
                    let (m1, m2) = (src[sp], src[sp + 1]);
                    sp += if m1 > 0xF4 || malformed4_2(m1, m2) {
                        1
                    } else if not_cont(src[sp + 2]) {
                        2
                    } else {
                        3
                    };
                } else {
                    out.push(char::from_u32(uc).unwrap_or(REPL));
                }
                continue;
            }
            if b1 > 0xF4 || (sp < sl && malformed4_2(b1, src[sp])) {
                out.push(REPL);
                continue;
            }
            sp += 1;
            out.push(REPL);
            if sp < sl && not_cont(src[sp]) {
                continue;
            }
            break;
        } else {
            out.push(REPL);
        }
    }
    out
}

fn decode_utf8_lossy(bytes: &[u8]) -> String {
    decode_utf8_like_java(bytes)
}

fn next_line_start(text: &str, pos: usize) -> usize {
    let rest = &text[pos..];
    let Some(end) = rest.find(|c| c == '\n' || c == '\r') else {
        return text.len();
    };
    let mut next = pos + end;
    if text[next..].starts_with("\r\n") {
        next += 2;
    } else {
        next += 1;
    }
    next
}

struct DecodedHeaderSplit {
    raw_text: String,
    header: String,
    body: String,
    properties: Vec<(String, String)>,
    dialect: MdcDialect,
    philology_is_sign: bool,
    encoding: String,
}

fn decode_and_split_document(bytes: &[u8], file_name: Option<&str>) -> DecodedHeaderSplit {
    let (bom_utf8, slice) = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        (true, &bytes[3..])
    } else {
        (false, bytes)
    };
    // Case-sensitive, as `MDCDocumentReader.guessEncodingAndDialect`
    // (`f.getName().endsWith(".hie")`): `X.HIE` is read as plain JSesh.
    let is_hie = file_name.is_some_and(|name| name.ends_with(".hie"));

    let (dialect, encoding, raw_text) = if is_hie {
        let enc = if bom_utf8 { "UTF-8" } else { "ISO-8859-1" };
        let decoded = if bom_utf8 {
            decode_utf8_lossy(slice)
        } else {
            decode_iso_8859_1(slice)
        };
        (MdcDialect::Tksesh, enc.to_string(), decoded)
    } else if slice.starts_with(b"@") {
        let enc = if bom_utf8 { "UTF-8" } else { "Windows-1252" };
        let decoded = if bom_utf8 {
            decode_utf8_lossy(slice)
        } else {
            decode_windows_1252(slice)
        };
        (MdcDialect::Winglyph, enc.to_string(), decoded)
    } else if slice.starts_with(b"++Created by: MacScribe") {
        let enc = if bom_utf8 { "UTF-8" } else { "MacRoman" };
        let decoded = if bom_utf8 {
            decode_utf8_lossy(slice)
        } else {
            decode_mac_roman(slice)
        };
        (MdcDialect::Macscribe, enc.to_string(), decoded)
    } else if slice.starts_with(b"++JSesh_Info") {
        (
            MdcDialect::Jsesh1,
            "UTF-8".to_string(),
            decode_utf8_lossy(slice),
        )
    } else {
        // Java uses the JVM default encoding here (`file.encoding`), which is
        // UTF-8 since Java 18.
        (
            MdcDialect::Jsesh,
            "UTF-8".to_string(),
            decode_utf8_lossy(slice),
        )
    };

    let raw_text = raw_text.strip_prefix('\u{feff}').unwrap_or(&raw_text).to_string();

    let (properties, body_start) = match dialect {
        MdcDialect::Macscribe => {
            let mut pos = 0usize;
            while pos < raw_text.len()
                && (raw_text[pos..].starts_with("++") || raw_text[pos..].starts_with("+O"))
            {
                pos = next_line_start(&raw_text, pos);
            }
            (Vec::new(), pos)
        }
        MdcDialect::Winglyph => {
            let pos = if raw_text.starts_with('@') {
                next_line_start(&raw_text, 0)
            } else {
                0
            };
            (Vec::new(), pos)
        }
        MdcDialect::Jsesh1 => {
            let (props, body) = parse_jsesh_header(&raw_text);
            (props, raw_text.len() - body.len())
        }
        // Only a file starting with `++JSesh_Info` has a header (JSESH1).
        // Elsewhere, `++JSesh_xxx … +s` lines are ordinary MdC comments of
        // the body, as in `MDCDocumentReader.readHeader`.
        MdcDialect::Jsesh | MdcDialect::Tksesh | MdcDialect::Other => (Vec::new(), 0),
    };

    let header = raw_text[..body_start].to_string();
    let body = raw_text[body_start..].to_string();
    let philology_is_sign = dialect.philology_as_signs();

    DecodedHeaderSplit {
        raw_text,
        header,
        body,
        properties,
        dialect,
        philology_is_sign,
        encoding,
    }
}

/// Decode raw `.gly`/`.hie`/WinGlyph/MacScribe bytes to a UTF-8 string.
pub fn decode_gly_bytes(bytes: &[u8]) -> String {
    decode_and_split_document(bytes, None).raw_text
}

/// Read a `.gly`/`.hie`/WinGlyph/MacScribe document from bytes using Java's
/// `MDCDocumentReader` dialect detection, encoding decoding, header stripping,
/// line-by-line syntax-error recovery, and `SignIdManager` adoption.
pub fn read_gly_bytes_with_name(bytes: &[u8], file_name: Option<&str>) -> LoadedGlyDocument {
    let split = decode_and_split_document(bytes, file_name);
    let recovered =
        parse_mdc_structural_with_recovery(&split.body, split.dialect, split.philology_is_sign);
    let mut text = recovered.text;
    text.metadata.header_properties = split.properties.clone();

    let mut sign_ids = SignIdManager::new(SignIdPolicy::Strip);
    sign_ids_from_map(&split.properties, &mut sign_ids);
    sign_ids.adopt(&mut text);

    LoadedGlyDocument {
        text,
        raw_text: split.raw_text,
        header: split.header,
        body: split.body,
        properties: split.properties,
        dialect: split.dialect,
        philology_is_sign: split.philology_is_sign,
        encoding: split.encoding,
        sign_ids,
        had_parse_errors: recovered.had_errors,
        parse_errors: recovered.errors,
    }
}

/// Read a `.gly`/MDC file into a structural model (JSesh header tolerant).
///
/// Header properties are preserved in [`ModelMetadata::header_properties`] so a
/// later write can re-emit them. Unlike [`crate::mdcreader::parse_mdc`], this
/// path retains supported cadrat and inner-group structure.
pub fn read_gly(path: &str) -> ModelResult<HieroglyphicText> {
    let bytes =
        std::fs::read(path).map_err(|e| ModelError::ParserError(format!("read {path}: {e}")))?;
    let split = decode_and_split_document(&bytes, Some(path));
    let mut doc = parse_mdc_body_with_options(&split.body, split.dialect, split.philology_is_sign)?;
    doc.metadata.header_properties = split.properties.clone();
    let mut sign_ids = SignIdManager::new(SignIdPolicy::Strip);
    sign_ids_from_map(&split.properties, &mut sign_ids);
    sign_ids.adopt(&mut doc);
    Ok(doc)
}

/// Normalize and serialize a document for saving, matching `MDCDocumentWriter.prepareForSaving`.
///
/// `_existing_properties` (the header of the loaded file) is not written: as
/// in Java, the header holds only `preferences`, `sign_ids` and
/// `embedded_signs`, and unknown properties are dropped.
pub fn prepare_gly_save(
    text: &HieroglyphicText,
    preferences: &DocumentPreferences,
    embedded_signs: &EmbeddedSigns,
    sign_ids: &SignIdManager,
    philology_is_sign: bool,
    _existing_properties: &[(String, String)],
) -> PreparedGlySave {
    if !philology_is_sign
        && !preferences.has_page()
        && embedded_signs.max_id == 0
        && !sign_ids.is_numbered()
    {
        // `MDCDocumentWriter` writes every dialect with a default
        // `MdCModelWriter`, whose output dialect is JSESH1: editorial marks
        // are written as signs (`([[-A1-]])`) even in a `.hie` file.
        let body = crate::writer::to_mdc_with_options(text, true);
        let bytes = encode_iso_8859_1(&body);
        return PreparedGlySave {
            extension: "hie".to_string(),
            dialect: MdcDialect::Tksesh,
            encoding: "ISO-8859-1".to_string(),
            header: String::new(),
            body: body.clone(),
            raw_text: body,
            properties: Vec::new(),
            philology_is_sign: false,
            bytes,
        };
    }

    let mut header_entries = document_preferences_to_map(preferences);
    header_entries.extend(sign_ids_to_map(sign_ids));
    header_entries.extend(embedded_signs_to_map(embedded_signs));
    // Like `MDCDocumentWriter.writeHeader`, only the properties of the three
    // codecs are written: other header properties of the loaded file are
    // dropped.

    let header = write_jsesh_header(&header_entries);
    let mut properties = Vec::with_capacity(header_entries.len() + 1);
    properties.push(("JSesh_Info".to_string(), HEADER_VERSION.to_string()));
    properties.extend(header_entries);

    let body = crate::writer::to_mdc_with_options(text, true);
    let raw_text = format!("{header}{body}");
    let bytes = raw_text.as_bytes().to_vec();

    PreparedGlySave {
        extension: "gly".to_string(),
        dialect: MdcDialect::Jsesh1,
        encoding: "UTF-8".to_string(),
        header,
        body,
        raw_text,
        properties,
        philology_is_sign: true,
        bytes,
    }
}

/// Prepare a save as JSesh 7.11 writes it (`MDCDocument.saveTo`): a
/// `JSesh_Info 1.0` header with the 12 properties of 7.11, and the body 7.11
/// would write ([`crate::mdc711`]). `source` is the text the document was
/// read from, if any.
///
/// A document whose editorial marks are not signs is saved as `.hie`,
/// without header, in ISO-8859-1, as by 7.11 — unless it has something a
/// `.hie` file can't hold (page, embedded signs, numbered signs). What 7.11
/// doesn't know (embedded signs, sign ids, the settings it didn't have) is
/// written after its properties, which it ignores.
pub fn prepare_gly_save_711(
    text: &HieroglyphicText,
    preferences: &DocumentPreferences,
    embedded_signs: &EmbeddedSigns,
    sign_ids: &SignIdManager,
    philology_is_sign: bool,
    source: Option<&crate::mdc711::Source711>,
) -> PreparedGlySave {
    use crate::mdc711::{document_body_711, document_header_values_711, extra_header_properties_711, header_711};
    let body = document_body_711(text, source)
        .unwrap_or_else(|| crate::writer::to_mdc_with_options(text, true));
    if !philology_is_sign
        && !preferences.has_page()
        && embedded_signs.max_id == 0
        && !sign_ids.is_numbered()
    {
        let bytes = encode_iso_8859_1(&body);
        return PreparedGlySave {
            extension: "hie".to_string(),
            dialect: MdcDialect::Tksesh,
            encoding: "ISO-8859-1".to_string(),
            header: String::new(),
            body: body.clone(),
            raw_text: body,
            properties: Vec::new(),
            philology_is_sign: false,
            bytes,
        };
    }
    let original = source.map(|s| s.properties.as_slice()).unwrap_or(&[]);
    let values = document_header_values_711(original, preferences);
    let mut extra = extra_header_properties_711(original, &values, preferences);
    extra.extend(sign_ids_to_map(sign_ids));
    extra.extend(embedded_signs_to_map(embedded_signs));
    let header = header_711(&values, &extra);
    let mut properties = vec![("JSesh_Info".to_string(), "1.0".to_string())];
    properties.extend(values);
    properties.extend(extra);
    let raw_text = format!("{header}{body}");
    let bytes = raw_text.as_bytes().to_vec();
    PreparedGlySave {
        extension: "gly".to_string(),
        dialect: MdcDialect::Jsesh1,
        encoding: "UTF-8".to_string(),
        header,
        body,
        raw_text,
        properties,
        philology_is_sign: true,
        bytes,
    }
}

/// Decode classic **MacRoman** bytes to a UTF-8 string.
///
/// 0x00–0x7F is ASCII; 0x80–0xFF maps to the MacRoman supplementary block
/// (`kCFStringEncodingMacRoman`). No external crate.
pub fn decode_mac_roman(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if b < 0x80 {
            out.push(b as char);
        } else {
            out.push(MAC_ROMAN[(b - 0x80) as usize]);
        }
    }
    out
}

/// Decode a Windows-1252 (Latin-1 superset) byte string.
pub fn decode_windows_1252(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if b < 0x80 {
            out.push(b as char);
        } else {
            out.push(WINDOWS_1252[(b - 0x80) as usize]);
        }
    }
    out
}

/// MacRoman 0x80–0xFF mapping (Unicode scalar values).
const MAC_ROMAN: [char; 128] = [
    '\u{00C4}', '\u{00C5}', '\u{00C7}', '\u{00C9}', '\u{00D1}', '\u{00D6}', '\u{00DC}',
    '\u{00E1}', // 80
    '\u{00E0}', '\u{00E2}', '\u{00E4}', '\u{00E3}', '\u{00E5}', '\u{00E7}', '\u{00E9}',
    '\u{00E8}', // 88
    '\u{00EA}', '\u{00EB}', '\u{00ED}', '\u{00EC}', '\u{00EE}', '\u{00EF}', '\u{00F1}',
    '\u{00F3}', // 90
    '\u{00F2}', '\u{00F4}', '\u{00F6}', '\u{00F5}', '\u{00FA}', '\u{00F9}', '\u{00FB}',
    '\u{00FC}', // 98
    '\u{2020}', '\u{00B0}', '\u{00A2}', '\u{00A3}', '\u{00A7}', '\u{2022}', '\u{00B6}',
    '\u{00DF}', // A0
    '\u{00AE}', '\u{00A9}', '\u{2122}', '\u{00B4}', '\u{00A8}', '\u{2260}', '\u{00C6}',
    '\u{00D8}', // A8
    '\u{221E}', '\u{00B1}', '\u{2264}', '\u{2265}', '\u{00A5}', '\u{00B5}', '\u{2202}',
    '\u{2211}', // B0
    '\u{220F}', '\u{03C0}', '\u{222B}', '\u{00AA}', '\u{00BA}', '\u{03A9}', '\u{00E6}',
    '\u{00F8}', // B8
    '\u{00BF}', '\u{00A1}', '\u{00AC}', '\u{221A}', '\u{0192}', '\u{2248}', '\u{2206}',
    '\u{00AB}', // C0
    '\u{00BB}', '\u{2026}', '\u{00A0}', '\u{00C0}', '\u{00C3}', '\u{00D5}', '\u{0152}',
    '\u{0153}', // C8
    '\u{2013}', '\u{2014}', '\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}', '\u{00F7}',
    '\u{25CA}', // D0
    '\u{00FF}', '\u{0178}', '\u{2044}', '\u{20AC}', '\u{2039}', '\u{203A}', '\u{FB01}',
    '\u{FB02}', // D8
    '\u{2021}', '\u{00B7}', '\u{201A}', '\u{201E}', '\u{2030}', '\u{00C2}', '\u{00CA}',
    '\u{00C1}', // E0
    '\u{00CB}', '\u{00C8}', '\u{00CD}', '\u{00CE}', '\u{00CF}', '\u{00CC}', '\u{00D3}',
    '\u{00D4}', // E8
    '\u{F8FF}', '\u{00D2}', '\u{00DA}', '\u{00DB}', '\u{00D9}', '\u{0131}', '\u{02C6}',
    '\u{02DC}', // F0
    '\u{00AF}', '\u{02D8}', '\u{02D9}', '\u{02DA}', '\u{00B8}', '\u{02DD}', '\u{02DB}',
    '\u{02C7}', // F8
];

/// Windows-1252 0x80–0xFF mapping (Unicode scalar values).
const WINDOWS_1252: [char; 128] = [
    '\u{20AC}', '\u{FFFD}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}',
    '\u{2021}', // 80
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{FFFD}', '\u{017D}',
    '\u{FFFD}', // 88
    '\u{FFFD}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}',
    '\u{2014}', // 90
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{FFFD}', '\u{017E}',
    '\u{0178}', // 98
    '\u{00A0}', '\u{00A1}', '\u{00A2}', '\u{00A3}', '\u{00A4}', '\u{00A5}', '\u{00A6}',
    '\u{00A7}', // A0
    '\u{00A8}', '\u{00A9}', '\u{00AA}', '\u{00AB}', '\u{00AC}', '\u{00AD}', '\u{00AE}',
    '\u{00AF}', // A8
    '\u{00B0}', '\u{00B1}', '\u{00B2}', '\u{00B3}', '\u{00B4}', '\u{00B5}', '\u{00B6}',
    '\u{00B7}', // B0
    '\u{00B8}', '\u{00B9}', '\u{00BA}', '\u{00BB}', '\u{00BC}', '\u{00BD}', '\u{00BE}',
    '\u{00BF}', // B8
    '\u{00C0}', '\u{00C1}', '\u{00C2}', '\u{00C3}', '\u{00C4}', '\u{00C5}', '\u{00C6}',
    '\u{00C7}', // C0
    '\u{00C8}', '\u{00C9}', '\u{00CA}', '\u{00CB}', '\u{00CC}', '\u{00CD}', '\u{00CE}',
    '\u{00CF}', // C8
    '\u{00D0}', '\u{00D1}', '\u{00D2}', '\u{00D3}', '\u{00D4}', '\u{00D5}', '\u{00D6}',
    '\u{00D7}', // D0
    '\u{00D8}', '\u{00D9}', '\u{00DA}', '\u{00DB}', '\u{00DC}', '\u{00DD}', '\u{00DE}',
    '\u{00DF}', // D8
    '\u{00E0}', '\u{00E1}', '\u{00E2}', '\u{00E3}', '\u{00E4}', '\u{00E5}', '\u{00E6}',
    '\u{00E7}', // E0
    '\u{00E8}', '\u{00E9}', '\u{00EA}', '\u{00EB}', '\u{00EC}', '\u{00ED}', '\u{00EE}',
    '\u{00EF}', // E8
    '\u{00F0}', '\u{00F1}', '\u{00F2}', '\u{00F3}', '\u{00F4}', '\u{00F5}', '\u{00F6}',
    '\u{00F7}', // F0
    '\u{00F8}', '\u{00F9}', '\u{00FA}', '\u{00FB}', '\u{00FC}', '\u{00FD}', '\u{00FE}',
    '\u{00FF}', // F8
];

/// Write a model to a `.gly` file with a JSesh header + minimal MDC body.
pub fn write_gly(path: &str, text: &HieroglyphicText) -> ModelResult<()> {
    std::fs::write(path, crate::writer::to_mdc_document(text))
        .map_err(|e| ModelError::ParserError(format!("write {path}: {e}")))
}
