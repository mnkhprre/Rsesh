//! Port of `jseshJsExport`'s `ExportSignInfo`: writes the sign database used by
//! the palette (`sign-info.json`).
//!
//! The output mirrors the Java exporter byte for byte: signs are listed in
//! Manuel de Codage order, and the `values` lists reproduce the iteration order
//! of JSesh's `HashMap` (see [`java_hashmap_order`]).

use crate::glyphs::GlyphIndex;
use crate::sign_info_editor::SignInfoModel;
use crate::sign_info_xml::{sign_info_model_from_xml, SignDescriptionXmlError};
use crate::signs::{compare_mdc_codes, is_well_formed_gardiner_code_exact};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Gardiner families, in JSesh's order (`DefaultHieroglyphDatabase`).
pub const FAMILIES: &[(&str, &str)] = &[
    ("A", "Man and his occupations"),
    ("B", "Woman and her occupations"),
    ("C", "Anthropomorphic Deities"),
    ("D", "Parts of the human body"),
    ("E", "Mammals"),
    ("F", "Parts of Mammals"),
    ("G", "Birds"),
    ("H", "Parts of Birds"),
    ("I", "Amphibious animals, reptiles, etc."),
    ("K", "Fishes and parts of fishes"),
    ("L", "Invertebrata and lesser animals"),
    ("M", "Trees and plants"),
    ("N", "Sky, earth, water"),
    ("O", "Buildings, parts of buildings, etc."),
    ("P", "Ships and parts of ships"),
    ("Q", "Domestic and funerary furniture"),
    ("R", "Temple furniture and sacred emblems"),
    ("S", "Crowns, Dress, Staves, etc."),
    ("T", "Warfare, hunting, butchery"),
    ("U", "Agriculture, crafts, and professions"),
    ("V", "Rope, Fibre, baskets, bags, etc."),
    ("W", "Vessels of stone and earthenware"),
    ("X", "Loaves and cakes"),
    ("Y", "Writings, games, music"),
    ("Z", "Strokes"),
    ("Aa", "Unclassified (J)"),
    ("Ff", "Hieratic signs, Gardiner, JEA 15 (&)"),
    ("NU", "Upper Egypt Nomes"),
    ("NL", "Lower Egypt Nomes"),
];

/// Gardiner's tall and narrow signs (`ManuelDeCodage#getTallNarrowSigns`).
pub const TALL_NARROW: &[&str] = &[
    "M40", "Aa28", "Aa29", "P11", "D16", "T34", "T35", "U28", "U29", "U32", "U33", "S43", "U36",
    "T8", "T8A", "M13", "M17", "H6", "H6A", "M4", "M12", "S29", "M29", "M30", "S37", "R14", "R15",
    "R16", "R17", "P6", "S40", "R19", "S41", "F10", "F11", "F12", "S38", "S39", "T14", "T15",
    "T13", "Aa26", "O30", "Aa21", "U39", "F45", "O44", "Aa27", "R8", "R9", "T7A", "T3", "T4",
    "V24", "V25", "U23", "S42", "U34", "S36", "F28", "U26", "U27", "U24", "U25", "Y8", "F35",
    "F36", "U41", "W19", "P8", "T22", "T23", "Z11", "S44", "Aa25", "M44", "V38", "Aa31", "Aa30",
    "Aa20", "V36", "F31", "M32", "L7", "V17", "V18", "V49A", "S34", "V39", "Q7", "T18", "T19",
    "T20", "R21", "R11", "O28", "O11", "O36", "Aa32", "V28", "V29",
];

/// Gardiner's low and broad signs (`ManuelDeCodage#getLowBroadSigns`).
pub const LOW_BROAD: &[&str] = &[
    "N1", "N37", "N38", "N39", "S32", "N18", "X4", "X5", "N17", "N16", "N20", "Aa10", "Aa11",
    "Aa12", "Aa13", "Aa14", "Aa15", "N35", "Aa8", "Aa9", "V26", "V27", "R24", "W8", "V32", "Y1",
    "Y2", "R4", "N11", "N12", "F42", "D24", "D25", "D13", "D15", "F20", "Z6", "F33", "T2", "T7",
    "F30", "V22", "V23", "R5", "R6", "O34", "V2", "V3", "S24", "R22", "R23", "T11", "O29", "T1",
    "T21", "U20", "U19", "U21", "D17", "U31", "T9", "T9A", "T10", "F32", "V13", "V14", "F46",
    "F47", "F48", "F49", "M11", "U17", "U18", "U14", "Aa7", "F18", "D51", "U15", "U16", "Aa24",
    "N31", "O31", "N36", "D14", "D21", "D22", "T30", "T31", "T33", "D48", "V30", "V31", "V31A",
    "W3", "S12", "N30", "O42", "O43", "V16",
];

/// Gardiner's low and narrow signs (`ManuelDeCodage#getLowNarrowSigns`).
pub const LOW_NARROW: &[&str] = &[
    "Q3", "O39", "Z8", "O47", "N22", "N21", "N23", "N29", "X7", "O45", "O46", "Y6", "M35", "X3",
    "X2", "X1", "N28", "Aa17", "I6", "W10", "W10A", "Aa4", "R7", "M39", "M36", "F43", "F41", "N34",
    "U30", "W11", "W12", "W13", "T28", "N41", "N42", "V37", "M31", "F34", "W6", "W7", "W21", "W20",
    "V6", "V33", "V34", "V7", "V8", "S20", "V20", "V19", "Aa19", "Aa2", "Aa3", "N32", "F52", "V35",
    "H8", "M41", "F51", "D11", "K6", "L6", "F21", "D26", "N33", "D12", "S21", "N5", "N9", "N10",
    "Aa1", "O50", "O49", "O48", "X6", "V9", "S10", "N6", "N8", "S11", "N15", "M42", "F38", "V1",
    "Z7", "Aa16", "Z9", "Z10",
];

/// Errors raised while building `sign-info.json`.
#[derive(Debug)]
pub enum SignInfoExportError {
    Xml(SignDescriptionXmlError),
    Json(serde_json::Error),
}

impl std::fmt::Display for SignInfoExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Xml(error) => write!(f, "{error}"),
            Self::Json(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for SignInfoExportError {}

impl From<SignDescriptionXmlError> for SignInfoExportError {
    fn from(value: SignDescriptionXmlError) -> Self {
        Self::Xml(value)
    }
}

impl From<serde_json::Error> for SignInfoExportError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}

/// Result of [`export_sign_info`].
#[derive(Debug, Clone)]
pub struct ExportedSignInfo {
    /// The serialized `sign-info.json` document.
    pub json: String,
    /// Number of exported signs.
    pub sign_count: usize,
}

/// Builds the `sign-info.json` document from the sign descriptions XML and the
/// glyph index (port of `ExportSignInfo.main`).
pub fn export_sign_info(
    xml: &str,
    index: &GlyphIndex,
) -> Result<ExportedSignInfo, SignInfoExportError> {
    let model = sign_info_model_from_xml(xml, false)?;
    let (insertion_order, records) = collect_records(&model, index);
    let keyboard = collect_keyboard(&model, &records, index);
    let hash_order = java_hashmap_order(&insertion_order);
    let variants = collect_variants(&records);

    let mut glyph_codes: Vec<String> = index
        .glyphs
        .keys()
        .filter(|code| is_well_formed_gardiner_code_exact(code))
        .cloned()
        .collect();
    glyph_codes.sort_by(|left, right| compare_mdc_codes(left, right));

    let mut values: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut keyboard_out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut signs = Vec::with_capacity(glyph_codes.len());

    for code in &glyph_codes {
        let record = records.get(code).cloned().unwrap_or_default();
        let mut entry = SignEntry {
            c: code.clone(),
            b: None,
            v: Vec::new(),
            t: Vec::new(),
            var: Vec::new(),
            r#in: Vec::new(),
            d: None,
        };
        if record.always_display || !record.is_variant {
            entry.b = Some(1);
        }
        entry.v = record
            .transliterations
            .iter()
            .map(|(value, _)| value.clone())
            .collect();
        entry.t = record.tags.iter().cloned().collect();

        if let Some(list) = variants.get(code) {
            let mut list = list.clone();
            list.sort_by(|left, right| {
                compare_mdc_codes(&left.0, &right.0)
                    .then_with(|| variant_rank(&left.1).cmp(&variant_rank(&right.1)))
            });
            list.dedup();
            entry.var = list
                .into_iter()
                .map(|(code, degree)| [code, degree])
                .collect();
        }

        let mut parts = record.parts.clone();
        parts.sort_by(|left, right| compare_mdc_codes(left, right));
        parts.dedup();
        entry.r#in = parts;

        let description = record.description.trim();
        if !description.is_empty() {
            entry.d = Some(description.to_owned());
        }

        for (value, _) in &record.transliterations {
            values.entry(value.clone()).or_insert_with(|| {
                palette_signs(value, &keyboard, &index.canonical, &hash_order, &records)
            });

            let key = value.replace('-', "");
            if !keyboard_out.contains_key(&key) {
                let normalized = normalize_value(value);
                let typed = keyboard
                    .get(&normalized)
                    .cloned()
                    .unwrap_or_else(|| initial_signs_for_value(&normalized, index));
                if !typed.is_empty() {
                    keyboard_out.insert(key, typed);
                }
            }
        }

        signs.push(entry);
    }

    let sign_count = signs.len();
    let document = SignInfoFile {
        format: 1,
        families: FAMILIES.to_vec(),
        signs,
        values,
        keyboard: keyboard_out,
        tall_narrow: TALL_NARROW.to_vec(),
        low_broad: LOW_BROAD.to_vec(),
        low_narrow: LOW_NARROW.to_vec(),
    };
    Ok(ExportedSignInfo {
        json: serde_json::to_string(&document)?,
        sign_count,
    })
}

/// Sign data extracted from the XML model.
#[derive(Clone, Default)]
struct SignRecord {
    /// `(value, use)` pairs, in document order.
    transliterations: Vec<(String, String)>,
    tags: BTreeSet<String>,
    /// `(base sign, degree)` of the sign's own `variantOf` entries.
    variants: Vec<(String, String)>,
    /// Part codes of the sign's `contains` entries.
    parts: Vec<String>,
    description: String,
    always_display: bool,
    is_variant: bool,
}

/// Collects records and the insertion order of JSesh's `signInfoMap`.
fn collect_records(
    model: &SignInfoModel,
    index: &GlyphIndex,
) -> (Vec<String>, HashMap<String, SignRecord>) {
    let mut order: Vec<String> = model.creation_order().to_vec();
    let mut records: HashMap<String, SignRecord> = HashMap::new();
    for code in &order {
        records.entry(code.clone()).or_default();
    }
    for code in model.creation_order() {
        let Some(sign) = model.sign(code) else {
            continue;
        };
        let record = records.entry(code.clone()).or_default();
        record.always_display = sign.is_always_display();
        for property in sign.property_list() {
            match property.name() {
                "hasTransliteration" => {
                    let value = property
                        .attribute("transliteration")
                        .unwrap_or_default()
                        .to_owned();
                    let use_kind = property.attribute("use").unwrap_or_default().to_owned();
                    record.transliterations.push((value, use_kind));
                }
                "hasTag" => {
                    if let Some(tag) = property.attribute("tag") {
                        record.tags.insert(tag.to_owned());
                    }
                }
                "variantOf" => {
                    let base = property
                        .attribute("baseSign")
                        .unwrap_or_default()
                        .to_owned();
                    let degree = property
                        .attribute("linguistic")
                        .filter(|degree| !degree.is_empty())
                        .unwrap_or("unspecified")
                        .to_ascii_uppercase();
                    record.variants.push((base, degree));
                    record.is_variant = true;
                }
                "contains" => {
                    if let Some(part) = property.attribute("partCode") {
                        record.parts.push(part.to_owned());
                    }
                }
                "signDescription" => {
                    record.description = property.content().to_owned();
                }
                _ => {}
            }
        }
    }

    let mut glyph_codes: Vec<String> = index
        .glyphs
        .keys()
        .filter(|code| is_well_formed_gardiner_code_exact(code))
        .cloned()
        .collect();
    glyph_codes.sort_by(|left, right| compare_mdc_codes(left, right));
    for code in glyph_codes {
        if !records.contains_key(&code) {
            order.push(code.clone());
            records.insert(code, SignRecord::default());
        }
    }
    (order, records)
}

/// Keyboard candidate lists, keyed by normalized value.
fn collect_keyboard(
    model: &SignInfoModel,
    records: &HashMap<String, SignRecord>,
    index: &GlyphIndex,
) -> HashMap<String, Vec<String>> {
    let mut keyboard: HashMap<String, Vec<String>> = HashMap::new();
    for code in model.document_order() {
        let Some(record) = records.get(code) else {
            continue;
        };
        for (value, use_kind) in &record.transliterations {
            if use_kind != "keyboard" {
                continue;
            }
            let normalized = normalize_value(value);
            let list = keyboard
                .entry(normalized.clone())
                .or_insert_with(|| initial_signs_for_value(&normalized, index));
            if !list.contains(code) {
                list.push(code.clone());
            }
        }
    }
    keyboard
}

/// Variants in both directions (`HieroglyphDatabase#addVariant`).
fn collect_variants(
    records: &HashMap<String, SignRecord>,
) -> HashMap<String, Vec<(String, String)>> {
    let mut variants: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for (code, record) in records {
        for (base, degree) in &record.variants {
            variants
                .entry(code.clone())
                .or_default()
                .push((base.clone(), degree.clone()));
            variants
                .entry(base.clone())
                .or_default()
                .push((code.clone(), degree.clone()));
        }
    }
    variants
}

/// The signs proposed by the palette for a value
/// (`PalettePresenter.selectFromTransliterationOrCode`).
fn palette_signs(
    value: &str,
    keyboard: &HashMap<String, Vec<String>>,
    canonical: &HashMap<String, String>,
    hash_order: &[String],
    records: &HashMap<String, SignRecord>,
) -> Vec<String> {
    let normalized = normalize_value(value);
    let mut candidates = keyboard.get(&normalized).cloned().unwrap_or_else(|| {
        if canonical.contains_key(&normalized) {
            vec![normalized.clone()]
        } else {
            Vec::new()
        }
    });
    for code in hash_order {
        let Some(record) = records.get(code) else {
            continue;
        };
        for (candidate, use_kind) in &record.transliterations {
            if use_kind == "palette" && normalize_value(candidate) == normalized {
                candidates.push(code.clone());
            }
        }
    }
    let mut result = Vec::new();
    for code in candidates {
        if is_well_formed_gardiner_code_exact(&code) && !result.contains(&code) {
            result.push(code);
        }
    }
    result
}

/// The initial candidate list for a value: the value itself when it is a known
/// Manuel de Codage code (`DefaultHieroglyphDatabase#initialSignsForValue`).
fn initial_signs_for_value(normalized: &str, index: &GlyphIndex) -> Vec<String> {
    if index.canonical.contains_key(normalized) {
        vec![normalized.to_owned()]
    } else {
        Vec::new()
    }
}

/// Removes every non-letter and non-digit character
/// (`StringUtils#removeHyphens`).
fn normalize_value(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_alphabetic() || c.is_numeric())
        .collect()
}

/// JSesh's variant-type order (`SignVariantType`).
fn variant_rank(degree: &str) -> u8 {
    match degree {
        "FULL" => 0,
        "PARTIAL" => 1,
        "OTHER" => 2,
        "UNSPECIFIED" => 3,
        "NO" => 4,
        _ => 3,
    }
}

/// Iterates a Java `HashMap<String, _>` in its iteration order, given the keys
/// in insertion order.
///
/// `HashMap` walks its buckets from 0 to `capacity - 1`; inside a bucket, keys
/// keep insertion order. The capacity is the smallest power of two (at least
/// 16) whose load factor (0.75) still fits every key.
fn java_hashmap_order(insertion_order: &[String]) -> Vec<String> {
    let mut capacity = 16usize;
    while insertion_order.len() * 4 > capacity * 3 {
        capacity *= 2;
    }
    let mut buckets: Vec<Vec<String>> = vec![Vec::new(); capacity];
    for key in insertion_order {
        let hash = java_string_hash(key);
        let spread = hash ^ (hash >> 16);
        buckets[(spread as usize) & (capacity - 1)].push(key.clone());
    }
    buckets.into_iter().flatten().collect()
}

/// Java's `String.hashCode`, over UTF-16 code units.
fn java_string_hash(value: &str) -> u32 {
    let mut hash: i32 = 0;
    for unit in value.encode_utf16() {
        hash = hash.wrapping_mul(31).wrapping_add(unit as i32);
    }
    hash as u32
}

#[derive(Serialize)]
struct SignInfoFile {
    format: i32,
    families: Vec<(&'static str, &'static str)>,
    signs: Vec<SignEntry>,
    values: BTreeMap<String, Vec<String>>,
    keyboard: BTreeMap<String, Vec<String>>,
    #[serde(rename = "tallNarrow")]
    tall_narrow: Vec<&'static str>,
    #[serde(rename = "lowBroad")]
    low_broad: Vec<&'static str>,
    #[serde(rename = "lowNarrow")]
    low_narrow: Vec<&'static str>,
}

#[derive(Serialize)]
struct SignEntry {
    c: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    b: Option<u8>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    v: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    t: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    var: Vec<[String; 2]>,
    #[serde(rename = "in", skip_serializing_if = "Vec::is_empty")]
    r#in: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    d: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_hashmap_order_matches_known_layout() {
        // With a capacity of 16, "a", "b" and "c" hash to buckets 1, 2 and 3.
        let keys = vec!["b".to_owned(), "a".to_owned(), "c".to_owned()];
        assert_eq!(
            java_hashmap_order(&keys),
            vec!["a".to_owned(), "b".to_owned(), "c".to_owned()]
        );
    }

    #[test]
    fn normalize_value_removes_punctuation() {
        assert_eq!(normalize_value("Hwt-Hr"), "HwtHr");
        assert_eq!(normalize_value("Hwt_Hr"), "HwtHr");
    }
}
