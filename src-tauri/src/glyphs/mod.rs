//! Hieroglyphic glyph provider and Gardiner sign database.
//!
//! Faithful Rust port of `@jsesh/glyphs` (`glyph-files.ts`, `provider.ts`,
//! `sign-database.ts`) and the core `GlyphProvider` types from `@jsesh/core`,
//! reading the JSON data exported by `./gradlew :jseshJsExport:exportGlyphData`
//! and `./gradlew :jseshJsExport:exportSignInfo` (`glyph-index.json`,
//! `sign-info.json`, and `glyphs/*.json`).

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum GlyphError {
    #[error("failed to read glyph file {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse glyph JSON {path}: {source}")]
    Json {
        path: String,
        #[source]
        source: serde_json::Error,
    },
}

/// The file name (without `.json` extension) of a sign's shape in the `glyphs`
/// directory.
///
/// Mirrors `jsesh.jsexport.ExportGlyphData.fileNameForCode` and
/// `@jsesh/glyphs/src/glyph-files.ts`:
/// - lowercase ASCII letters and digits are kept as-is
/// - uppercase ASCII letters become `_` + lowercase letter
/// - any other code unit becomes `-<hex>-`
pub fn file_name_for_code(code: &str) -> String {
    let mut result = String::with_capacity(code.len() + 4);
    for ch in code.chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            result.push(ch);
        } else if ch.is_ascii_uppercase() {
            result.push('_');
            result.push(ch.to_ascii_lowercase());
        } else {
            result.push('-');
            result.push_str(&format!("{:x}", ch as u32));
            result.push('-');
        }
    }
    result
}

// ---------------------------------------------------------------------------
// Core glyph geometry & provider types (mirrors @jsesh/core/src/render/glyphs.ts)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum HorizontalGravity {
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum VerticalGravity {
    Top,
    Center,
    Bottom,
}

/// Where a sign can receive another one in a ligature
/// (`jsesh.glyphs.shape.LigatureZone`), in the sign's own font coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LigatureZone {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub horizontal_gravity: HorizontalGravity,
    pub vertical_gravity: VerticalGravity,
}

impl LigatureZone {
    pub fn scaled(&self, scale: f64) -> Self {
        Self {
            x: self.x * scale,
            y: self.y * scale,
            width: self.width * scale,
            height: self.height * scale,
            horizontal_gravity: self.horizontal_gravity,
            vertical_gravity: self.vertical_gravity,
        }
    }
}

/// A sign's place in a predefined ligature (`ExplicitPosition`): position in
/// group units (thousandths of the height of A1) and scale in percent.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ExplicitPosition {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

/// The outline of a sign, as an SVG path whose bounding box starts at `0,0`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignShape {
    pub d: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub even_odd: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GlyphSize {
    pub width: f64,
    pub height: f64,
}

// ---------------------------------------------------------------------------
// glyph-index.json schema & GlyphIndexProvider (mirrors provider.ts)
// ---------------------------------------------------------------------------

/// A zone tuple in `glyph-index.json`: `[x, y, width, height, gravity]`
/// where `gravity` is 2 chars: (`s`/`c`/`e`, then `t`/`c`/`b`).
pub type ZoneEntry = (f64, f64, f64, f64, String);

/// A sign entry in `glyph-index.json`: `[width, height]` or
/// `[width, height, [zone0, zone1, zone2]]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum GlyphEntry {
    WithZones(f64, f64, Vec<Option<ZoneEntry>>),
    Basic(f64, f64),
}

impl GlyphEntry {
    pub fn size(&self) -> GlyphSize {
        match self {
            GlyphEntry::WithZones(w, h, _) | GlyphEntry::Basic(w, h) => GlyphSize {
                width: *w,
                height: *h,
            },
        }
    }

    pub fn zones(&self) -> Option<&[Option<ZoneEntry>]> {
        match self {
            GlyphEntry::WithZones(_, _, zones) => Some(zones.as_slice()),
            GlyphEntry::Basic(_, _) => None,
        }
    }
}

/// The content of `glyph-index.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlyphIndexData {
    pub format: u32,
    /// Canonical Gardiner code for phonetic / alias codes.
    #[serde(default)]
    pub canonical: HashMap<String, String>,
    /// Predefined ligatures: `[canonicalCodes, [[x, y, scale], ...]]`.
    #[serde(default)]
    pub ligatures: Vec<(Vec<String>, Vec<(f64, f64, f64)>)>,
    /// Signs keyed by canonical code.
    #[serde(default)]
    pub glyphs: HashMap<String, GlyphEntry>,
}

/// Source of sign sizes, ligature zones, predefined ligatures, and SVG outlines.
#[derive(Debug, Clone)]
pub struct GlyphIndexProvider {
    index: GlyphIndexData,
    glyphs_dir: Option<PathBuf>,
    ligatures: HashMap<String, Vec<ExplicitPosition>>,
    shapes: HashMap<String, SignShape>,
}

impl GlyphIndexProvider {
    /// Creates a provider from an in-memory index and an optional `glyphs/`
    /// directory for lazy shape loading.
    pub fn from_index(index: GlyphIndexData, glyphs_dir: Option<PathBuf>) -> Self {
        let mut ligatures = HashMap::with_capacity(index.ligatures.len());
        for (codes, positions) in &index.ligatures {
            let key = codes.join("\0");
            let mapped = positions
                .iter()
                .map(|&(x, y, scale)| ExplicitPosition { x, y, scale })
                .collect();
            ligatures.insert(key, mapped);
        }
        Self {
            index,
            glyphs_dir,
            ligatures,
            shapes: HashMap::new(),
        }
    }

    /// Loads `glyph-index.json` from `data_dir` and configures lazy loading
    /// from `data_dir/glyphs/`.
    pub fn load_from_dir(data_dir: &Path) -> Result<Self, GlyphError> {
        let index_path = data_dir.join("glyph-index.json");
        let content = fs::read_to_string(&index_path).map_err(|source| GlyphError::Io {
            path: index_path.display().to_string(),
            source,
        })?;
        let index: GlyphIndexData =
            serde_json::from_str(&content).map_err(|source| GlyphError::Json {
                path: index_path.display().to_string(),
                source,
            })?;
        Ok(Self::from_index(index, Some(data_dir.join("glyphs"))))
    }

    /// All canonical sign codes in the index.
    pub fn codes(&self) -> Vec<String> {
        let mut list: Vec<String> = self.index.glyphs.keys().cloned().collect();
        list.sort();
        list
    }

    /// `ManuelDeCodage.getCanonicalCode`: the Gardiner code for a phonetic
    /// code; a trailing `H` or `V` after a digit is lowercased.
    pub fn canonical_code(&self, code: &str) -> String {
        if let Some(found) = self.index.canonical.get(code) {
            return found.clone();
        }
        let bytes = code.as_bytes();
        let fixed = if bytes.len() > 1
            && (bytes[bytes.len() - 1] == b'H' || bytes[bytes.len() - 1] == b'V')
            && bytes[bytes.len() - 2].is_ascii_digit()
        {
            let mut s = code[..code.len() - 1].to_string();
            s.push((bytes[bytes.len() - 1] as char).to_ascii_lowercase());
            s
        } else {
            code.to_string()
        };
        self.index
            .canonical
            .get(&fixed)
            .cloned()
            .unwrap_or(fixed)
    }

    /// The size of a sign in font units (expects canonical code).
    pub fn size(&self, code: &str) -> Option<GlyphSize> {
        self.index.glyphs.get(code).map(GlyphEntry::size)
    }

    /// Ligature zone `i` (0: before, 1: after, 2: below) of a sign, if any.
    pub fn ligature_zone(&self, code: &str, i: usize) -> Option<LigatureZone> {
        let zones = self.index.glyphs.get(code)?.zones()?;
        let (x, y, width, height, gravity) = zones.get(i)?.as_ref()?;
        let mut chars = gravity.chars();
        let horizontal_gravity = match chars.next()? {
            's' => HorizontalGravity::Start,
            'c' => HorizontalGravity::Center,
            'e' => HorizontalGravity::End,
            _ => return None,
        };
        let vertical_gravity = match chars.next()? {
            't' => VerticalGravity::Top,
            'c' => VerticalGravity::Center,
            'b' => VerticalGravity::Bottom,
            _ => return None,
        };
        Some(LigatureZone {
            x: *x,
            y: *y,
            width: *width,
            height: *height,
            horizontal_gravity,
            vertical_gravity,
        })
    }

    /// Predefined ligature positions for a sequence of canonical codes, if any.
    pub fn ligature_positions(&self, codes: &[&str]) -> Option<&[ExplicitPosition]> {
        let key = codes.join("\0");
        self.ligatures.get(&key).map(Vec::as_slice)
    }

    /// Returns a cached shape if already loaded.
    pub fn shape(&self, code: &str) -> Option<&SignShape> {
        self.shapes.get(code)
    }

    /// Inserts an in-memory shape (useful for tests or embedded glyphs).
    pub fn insert_shape(&mut self, code: impl Into<String>, shape: SignShape) {
        self.shapes.insert(code.into(), shape);
    }

    /// Loads (or returns cached) shape for a canonical code from `glyphs/<file>.json`.
    pub fn load_shape(&mut self, code: &str) -> Result<Option<SignShape>, GlyphError> {
        if let Some(cached) = self.shapes.get(code) {
            return Ok(Some(cached.clone()));
        }
        if !self.index.glyphs.contains_key(code) {
            return Ok(None);
        }
        let Some(ref dir) = self.glyphs_dir else {
            return Ok(None);
        };
        let path = dir.join(format!("{}.json", file_name_for_code(code)));
        if !path.is_file() {
            return Ok(None);
        }
        let content = fs::read_to_string(&path).map_err(|source| GlyphError::Io {
            path: path.display().to_string(),
            source,
        })?;
        let shape: SignShape =
            serde_json::from_str(&content).map_err(|source| GlyphError::Json {
                path: path.display().to_string(),
                source,
            })?;
        self.shapes.insert(code.to_string(), shape.clone());
        Ok(Some(shape))
    }

    /// Batch-loads shapes for an iterator of canonical codes, skipping unknown ones.
    pub fn load_shapes<'a>(&mut self, codes: impl IntoIterator<Item = &'a str>) {
        for code in codes {
            let _ = self.load_shape(code);
        }
    }
}

// ---------------------------------------------------------------------------
// sign-info.json schema & SignDatabase (mirrors sign-database.ts)
// ---------------------------------------------------------------------------

/// How much a variant shares the uses of its sign (`SignVariantType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SignVariantType {
    Full,
    Partial,
    Other,
    No,
    Unspecified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignVariant {
    pub code: String,
    #[serde(rename = "type")]
    pub variant_type: SignVariantType,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HieroglyphFamily {
    /// Gardiner family code (`A`, `B`... `Aa`, `Ff`, `NU`, `NL`).
    pub code: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignEntry {
    /// Gardiner code.
    pub c: String,
    /// `Some(1)` if the sign is listed when variants are hidden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b: Option<u8>,
    /// Transliteration / phonetic values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub v: Vec<String>,
    /// Semantic tags.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub t: Vec<String>,
    /// Direct variants: `(code, variant_type)`.
    #[serde(rename = "var", default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<(String, SignVariantType)>,
    /// Signs this sign contains in its drawing.
    #[serde(rename = "in", default, skip_serializing_if = "Vec::is_empty")]
    pub contained: Vec<String>,
    /// Description in MdC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub d: Option<String>,
}

/// The data of `sign-info.json` (`jsesh.jsexport.ExportSignInfo`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInfoData {
    pub format: u32,
    #[serde(default)]
    pub families: Vec<(String, String)>,
    #[serde(default)]
    pub signs: Vec<SignEntry>,
    #[serde(default)]
    pub values: HashMap<String, Vec<String>>,
    /// Signs typed for each value at the keyboard (`getPossibilityListFor`).
    #[serde(default)]
    pub keyboard: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub tall_narrow: Vec<String>,
    #[serde(default)]
    pub low_broad: Vec<String>,
    #[serde(default)]
    pub low_narrow: Vec<String>,
}

/// Rich sign record returned by Tauri search commands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignSearchResult {
    pub code: String,
    pub always_displayed: bool,
    pub values: Vec<String>,
    pub tags: Vec<String>,
    pub description: String,
    pub variants: Vec<SignVariant>,
}

/// Read-only Gardiner sign database for palettes and keyboard completion.
/// Port of `jsesh.glyphs.signdata.HieroglyphDatabase` and `@jsesh/glyphs`'s
/// `SignDatabase`.
#[derive(Debug, Clone)]
pub struct SignDatabase {
    data: SignInfoData,
    signs: HashMap<String, usize>,
    containing: HashMap<String, Vec<String>>,
    families: Vec<HieroglyphFamily>,
}

impl SignDatabase {
    pub fn new(data: SignInfoData) -> Self {
        let mut signs = HashMap::with_capacity(data.signs.len());
        let mut containing: HashMap<String, Vec<String>> = HashMap::new();
        for (idx, sign) in data.signs.iter().enumerate() {
            signs.insert(sign.c.clone(), idx);
            for part in &sign.contained {
                containing
                    .entry(part.clone())
                    .or_default()
                    .push(sign.c.clone());
            }
        }
        let families = data
            .families
            .iter()
            .map(|(code, description)| HieroglyphFamily {
                code: code.clone(),
                description: description.clone(),
            })
            .collect();
        Self {
            data,
            signs,
            containing,
            families,
        }
    }

    /// Loads `sign-info.json` from `data_dir`.
    pub fn load_from_dir(data_dir: &Path) -> Result<Self, GlyphError> {
        let path = data_dir.join("sign-info.json");
        let content = fs::read_to_string(&path).map_err(|source| GlyphError::Io {
            path: path.display().to_string(),
            source,
        })?;
        let data: SignInfoData =
            serde_json::from_str(&content).map_err(|source| GlyphError::Json {
                path: path.display().to_string(),
                source,
            })?;
        Ok(Self::new(data))
    }

    /// Compares codes in Manuel de Codage order (`ManuelDeCodage.compareCodes`
    /// for known signs; unknown codes come last, sorted lexicographically).
    pub fn compare_codes(&self, a: &str, b: &str) -> Ordering {
        let ia = self.signs.get(a).copied().unwrap_or(usize::MAX);
        let ib = self.signs.get(b).copied().unwrap_or(usize::MAX);
        ia.cmp(&ib).then_with(|| a.cmp(b))
    }

    /// All codes in Manuel de Codage order.
    pub fn get_codes_set(&self) -> Vec<String> {
        self.data.signs.iter().map(|s| s.c.clone()).collect()
    }

    pub fn get_families(&self) -> &[HieroglyphFamily] {
        &self.families
    }

    /// The codes of a family (all codes if `family` is empty), with or without
    /// variants.
    pub fn get_codes_for_family(&self, family: &str, include_variants: bool) -> Vec<String> {
        self.data
            .signs
            .iter()
            .filter(|s| {
                (family.is_empty() || matches_family(&s.c, family))
                    && (include_variants || s.b == Some(1))
            })
            .map(|s| s.c.clone())
            .collect()
    }

    pub fn is_always_displayed(&self, code: &str) -> bool {
        self.entry(code).and_then(|s| s.b) == Some(1)
    }

    pub fn get_values_for(&self, code: &str) -> &[String] {
        self.entry(code).map(|s| s.v.as_slice()).unwrap_or(&[])
    }

    pub fn get_tags_for_sign(&self, code: &str) -> &[String] {
        self.entry(code).map(|s| s.t.as_slice()).unwrap_or(&[])
    }

    pub fn get_variants(&self, code: &str) -> Vec<SignVariant> {
        self.entry(code)
            .map(|s| {
                s.variants
                    .iter()
                    .map(|(c, vt)| SignVariant {
                        code: c.clone(),
                        variant_type: *vt,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn get_signs_containing(&self, code: &str) -> &[String] {
        self.containing
            .get(code)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn get_signs_in(&self, code: &str) -> &[String] {
        self.entry(code)
            .map(|s| s.contained.as_slice())
            .unwrap_or(&[])
    }

    pub fn get_description_for(&self, code: &str) -> &str {
        self.entry(code)
            .and_then(|s| s.d.as_deref())
            .unwrap_or("")
    }

    /// The signs a palette proposes for a phonetic value.
    pub fn get_possibility_for(&self, value: &str) -> &[String] {
        let normalized = value.replace('-', "");
        self.data
            .values
            .get(&normalized)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Codes starting with `prefix` (optionally after a `US<digits>` prefix).
    pub fn get_codes_starting_with(&self, prefix: &str) -> Vec<String> {
        self.data
            .signs
            .iter()
            .filter(|s| strip_us_prefix(&s.c).starts_with(prefix))
            .map(|s| s.c.clone())
            .collect()
    }

    /// Codes matching a Gardiner code typed by the user (case-insensitive):
    /// exact matches first, then variants by name (`A1A`, `US1A1`, ...).
    pub fn get_suitable_signs_for_code(&self, code: &str) -> Vec<String> {
        let lower = code.to_ascii_lowercase();
        let mut exact = Vec::new();
        let mut others = Vec::new();
        for s in &self.data.signs {
            if s.c.eq_ignore_ascii_case(code) {
                exact.push(s.c.clone());
            } else {
                let tail = strip_us_prefix(&s.c);
                if tail.len() >= lower.len()
                    && tail[..lower.len()].eq_ignore_ascii_case(&lower)
                    && tail[lower.len()..].chars().all(|c| c.is_ascii_alphabetic())
                {
                    others.push(s.c.clone());
                }
            }
        }
        exact.extend(others);
        exact
    }

    /// The signs a user typing `code` can cycle through at the keyboard.
    pub fn get_possibility_list_for(&self, code: &str) -> Vec<String> {
        let found = if is_gardiner_code(code) {
            self.get_suitable_signs_for_code(code)
        } else {
            let normalized = code.replace('-', "");
            self.data
                .keyboard
                .get(&normalized)
                .or_else(|| self.data.values.get(&normalized))
                .cloned()
                .unwrap_or_default()
        };
        if found.is_empty() {
            vec![code.to_string()]
        } else {
            found
        }
    }

    pub fn get_tall_narrow_signs(&self) -> &[String] {
        &self.data.tall_narrow
    }

    pub fn get_low_broad_signs(&self) -> &[String] {
        &self.data.low_broad
    }

    pub fn get_low_narrow_signs(&self) -> &[String] {
        &self.data.low_narrow
    }

    /// Full-text search across code, phonetic values, tags, and description,
    /// optionally filtered by Gardiner family.
    pub fn search_signs(
        &self,
        query: &str,
        family: Option<&str>,
        include_variants: bool,
    ) -> Vec<SignSearchResult> {
        let q = query.trim().to_ascii_lowercase();
        let fam = family.unwrap_or("").trim();
        self.data
            .signs
            .iter()
            .filter(|s| {
                (fam.is_empty() || matches_family(&s.c, fam))
                    && (include_variants || s.b == Some(1))
                    && (q.is_empty()
                        || s.c.to_ascii_lowercase().contains(&q)
                        || s.v.iter().any(|v| v.to_ascii_lowercase().contains(&q))
                        || s.t.iter().any(|t| t.to_ascii_lowercase().contains(&q))
                        || s.d
                            .as_deref()
                            .map(|d| d.to_ascii_lowercase().contains(&q))
                            .unwrap_or(false))
            })
            .map(|s| SignSearchResult {
                code: s.c.clone(),
                always_displayed: s.b == Some(1),
                values: s.v.clone(),
                tags: s.t.clone(),
                description: s.d.clone().unwrap_or_default(),
                variants: s
                    .variants
                    .iter()
                    .map(|(c, vt)| SignVariant {
                        code: c.clone(),
                        variant_type: *vt,
                    })
                    .collect(),
            })
            .collect()
    }

    fn entry(&self, code: &str) -> Option<&SignEntry> {
        let &idx = self.signs.get(code)?;
        self.data.signs.get(idx)
    }
}

/// Strips an optional `US<digits>` prefix (case-insensitive).
fn strip_us_prefix(code: &str) -> &str {
    let bytes = code.as_bytes();
    if bytes.len() > 2
        && bytes[0].eq_ignore_ascii_case(&b'u')
        && bytes[1].eq_ignore_ascii_case(&b's')
    {
        let mut i = 2;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i > 2 {
            return &code[i..];
        }
    }
    code
}

/// Checks `^(US[0-9]+)?<family>[0-9]+[a-zA-Z]*$`.
fn matches_family(code: &str, family: &str) -> bool {
    let tail = strip_us_prefix(code);
    let Some(rest) = tail.strip_prefix(family) else {
        return false;
    };
    let bytes = rest.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 {
        return false;
    }
    bytes[i..].iter().all(|b| b.is_ascii_alphabetic())
}

/// Matches `^(US[0-9]+)?(Aa|Ff|NL|NU|[A-Z])[0-9]+[a-z]*$` case-insensitively
/// (`GardinerCode.isWellFormedCodeIgnoreCase`).
pub fn is_gardiner_code(code: &str) -> bool {
    let tail = strip_us_prefix(code);
    if tail.len() < 2 {
        return false;
    }
    let bytes = tail.as_bytes();
    let fam_len = if tail.len() >= 3 {
        let two = &tail[..2];
        if two.eq_ignore_ascii_case("aa")
            || two.eq_ignore_ascii_case("ff")
            || two.eq_ignore_ascii_case("nl")
            || two.eq_ignore_ascii_case("nu")
        {
            2
        } else if bytes[0].is_ascii_alphabetic() {
            1
        } else {
            return false;
        }
    } else if bytes[0].is_ascii_alphabetic() {
        1
    } else {
        return false;
    };

    let rest = &bytes[fam_len..];
    let mut i = 0;
    while i < rest.len() && rest[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 {
        return false;
    }
    rest[i..].iter().all(|b| b.is_ascii_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_glyph_file_names() {
        assert_eq!(file_name_for_code("A1"), "_a1");
        assert_eq!(file_name_for_code("Aa11"), "_aa11");
        assert_eq!(file_name_for_code("NL1"), "_n_l1");
        assert_eq!(file_name_for_code("A1a"), "_a1a");
        assert_eq!(file_name_for_code("D21_1"), "_d21-5f-1");
    }

    #[test]
    fn canonical_code_resolves_phonetics_and_hv_variants() {
        let mut canonical = HashMap::new();
        canonical.insert("r".into(), "D21".into());
        canonical.insert("Z15h".into(), "Z15H_CANON".into());
        let mut glyphs = HashMap::new();
        glyphs.insert("D21".into(), GlyphEntry::Basic(1200.0, 450.0));
        glyphs.insert(
            "G1".into(),
            GlyphEntry::WithZones(
                1400.0,
                1760.0,
                vec![Some((100.0, 200.0, 300.0, 400.0, "st".into())), None, None],
            ),
        );
        let provider = GlyphIndexProvider::from_index(
            GlyphIndexData {
                format: 1,
                canonical,
                ligatures: vec![(
                    vec!["D21".into(), "X1".into()],
                    vec![(0.0, 0.0, 100.0), (100.0, 400.0, 80.0)],
                )],
                glyphs,
            },
            None,
        );

        assert_eq!(provider.canonical_code("r"), "D21");
        assert_eq!(provider.canonical_code("Z15H"), "Z15H_CANON");
        assert_eq!(
            provider.size("D21"),
            Some(GlyphSize {
                width: 1200.0,
                height: 450.0
            })
        );
        let zone = provider.ligature_zone("G1", 0).unwrap();
        assert_eq!(zone.horizontal_gravity, HorizontalGravity::Start);
        assert_eq!(zone.vertical_gravity, VerticalGravity::Top);
        assert!(provider.ligature_positions(&["D21", "X1"]).is_some());
    }

    #[test]
    fn sign_database_queries_families_and_possibilities() {
        let mut values = HashMap::new();
        values.insert("r".into(), vec!["D21".into()]);
        let mut keyboard = HashMap::new();
        keyboard.insert("r".into(), vec!["D21".into(), "D21A".into()]);

        let db = SignDatabase::new(SignInfoData {
            format: 1,
            families: vec![
                ("A".into(), "Man and his occupations".into()),
                ("D".into(), "Parts of the human body".into()),
            ],
            signs: vec![
                SignEntry {
                    c: "A1".into(),
                    b: Some(1),
                    v: vec!["i".into()],
                    t: vec!["man".into()],
                    variants: vec![("A1A".into(), SignVariantType::Full)],
                    contained: vec![],
                    d: Some("seated man".into()),
                },
                SignEntry {
                    c: "A1A".into(),
                    b: None,
                    v: vec![],
                    t: vec![],
                    variants: vec![],
                    contained: vec!["A1".into()],
                    d: None,
                },
                SignEntry {
                    c: "D21".into(),
                    b: Some(1),
                    v: vec!["r".into()],
                    t: vec!["mouth".into()],
                    variants: vec![],
                    contained: vec![],
                    d: Some("mouth".into()),
                },
            ],
            values,
            keyboard,
            tall_narrow: vec![],
            low_broad: vec!["D21".into()],
            low_narrow: vec![],
        });

        assert!(is_gardiner_code("A1"));
        assert!(is_gardiner_code("Aa11"));
        assert!(is_gardiner_code("US1A1a"));
        assert!(!is_gardiner_code("nfr"));
        assert_eq!(db.get_codes_for_family("A", false), vec!["A1"]);
        assert_eq!(db.get_codes_for_family("A", true), vec!["A1", "A1A"]);
        assert_eq!(db.get_signs_containing("A1"), &["A1A".to_string()]);
        assert_eq!(db.get_suitable_signs_for_code("a1"), vec!["A1", "A1A"]);
        assert_eq!(db.get_possibility_list_for("r"), vec!["D21", "D21A"]);
        assert_eq!(db.search_signs("mouth", Some("D"), false).len(), 1);
    }
}
