//! Embedded signs stored in a document's JSesh header.
//!
//! Port of `jsesh-js/packages/core/src/document/embedded-signs.ts`
//! (`jsesh.document.embeddedsigns.EmbeddedSignList` +
//! `jsesh.io.document.EmbeddedSignsHeaderCodec`).
//!
//! Each sign is a header property
//! `JSesh_embedded_sign_signN <variantOf|-> v0 <base64(description)|-> <svg> <rendering>`
//! where `v0` is the storage format version; `JSesh_max_embedded_sign_id` is
//! the highest number ever used. `svg` and `rendering` are base64-encoded,
//! not compressed; `rendering` decodes to `EmbeddedSignRendering` JSON.
//!
//! Wired into sign lookup via `FileGlyphProvider` and `EmbeddedGlyphOverlay`.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::mdcreader::{parse_mdc_structural_with_options, MdcDialect};
use crate::model::{HieroglyphicText, TopItem};
use crate::writer::to_mdc_with_options;

const CODE_PREFIX: &str = "sign";
const MAX_ID: &str = "JSesh_max_embedded_sign_id";
const SIGN_PREFIX: &str = "JSesh_embedded_sign_";
const NONE: &str = "-";
/// The version of the storage format of a sign; a sign in another version is skipped.
pub const EMBEDDED_SIGN_FORMAT_VERSION: &str = "v0";

/// One embedded sign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmbeddedSign {
    /// `sign1`, `sign2`...
    pub code: String,
    /// The Gardiner code the sign is a variant of, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_of: Option<String>,
    /// A description, possibly empty.
    pub description: String,
    /// The user's SVG file, base64-encoded, as in the header.
    pub svg: String,
    /// The drawing as JSesh reads it (`EmbeddedSignRendering` JSON, base64).
    pub rendering: String,
}

/// The embedded signs of a document.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct EmbeddedSigns {
    /// The highest number ever given to a sign (numbers are not reused).
    pub max_id: u32,
    /// The signs, by increasing number.
    pub signs: Vec<EmbeddedSign>,
}

/// The drawing of an embedded sign (`EmbeddedSignRendering`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmbeddedSignRendering {
    pub w: f64,
    pub h: f64,
    pub d: String,
    /// x, y, width, height and gravity (`s/c/e` then `t/c/b`), as in `@jsesh/glyphs`.
    pub zones: Vec<Option<(f64, f64, f64, f64, String)>>,
}

/// The `renderingData` JSON of a sign drawn in `svg_bytes`, byte for byte as
/// Java JSesh writes it (`EmbeddedSignShapes.renderingData`). Like Java, an
/// SVG which can't be read gives a 14×14 square; see [`check_svg`].
///
/// The result only depends on the SVG, and is computed at each save, so it
/// is kept in memory.
pub fn rendering_json_from_svg(svg_bytes: &[u8]) -> Result<String, String> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<Vec<u8>, String>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(json) = cache.lock().ok().and_then(|c| c.get(svg_bytes).cloned()) {
        return Ok(json);
    }
    let json = crate::svg_sign_source::rendering_data(svg_bytes)?;
    if let Ok(mut c) = cache.lock() {
        if c.len() >= 512 {
            c.clear();
        }
        c.insert(svg_bytes.to_vec(), json.clone());
    }
    Ok(json)
}

/// Build a `renderingData` cache from SVG bytes, as Java JSesh does.
pub fn rendering_data_from_svg(svg_bytes: &[u8]) -> Result<EmbeddedSignRendering, String> {
    let json = rendering_json_from_svg(svg_bytes)?;
    serde_json::from_str(&json).map_err(|e| format!("Bad embedded sign rendering: {e}"))
}

/// Checks that some SVG data holds a sign drawing
/// (`EmbeddedSignShapes.checkSvg`): it must be readable, and its drawing
/// must have a width and a height.
pub fn check_svg(svg_bytes: &[u8]) -> Result<(), String> {
    let (shape, failed) = crate::svg_sign_source::svg_sign_shape(svg_bytes);
    if failed || !(shape.bbox[2] > 0.0) || !(shape.bbox[3] > 0.0) {
        return Err("Can't read a sign drawing in this SVG file".to_string());
    }
    Ok(())
}

/// The number of an embedded sign code (`12` for `sign12`), if it is one.
pub fn embedded_sign_id(code: &str) -> Option<u32> {
    let num = code.strip_prefix(CODE_PREFIX)?;
    // `[1-9][0-9]{0,8}`
    if num.is_empty() || num.len() > 9 || !num.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if num.starts_with('0') {
        return None;
    }
    num.parse::<u32>().ok()
}

/// Is `code` of the form `sign<n>`?
pub fn is_embedded_sign_code(code: &str) -> bool {
    embedded_sign_id(code).is_some()
}

fn map_get<'a>(map: &'a [(String, String)], key: &str) -> Option<&'a str> {
    map.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// Reads embedded signs from header properties. Malformed signs and signs in an
/// unknown format version are skipped. Encoded data is not checked.
pub fn embedded_signs_from_map(properties: &[(String, String)]) -> EmbeddedSigns {
    let mut by_id: Vec<(u32, EmbeddedSign)> = Vec::new();
    let mut max_id = 0u32;
    for (key, value) in properties {
        if !key.starts_with(SIGN_PREFIX) {
            continue;
        }
        let code = key[SIGN_PREFIX.len()..].to_string();
        let Some(id) = embedded_sign_id(&code) else {
            continue;
        };
        let parts: Vec<&str> = value.trim().split_whitespace().collect();
        let malformed = parts.len() != 5 || parts[1] != EMBEDDED_SIGN_FORMAT_VERSION;
        if malformed {
            continue; // (reference warns; we skip silently)
        }
        let description = if parts[2] == NONE {
            String::new()
        } else {
            crate::base64::decode_to_string(parts[2]).unwrap_or_default()
        };
        let sign = EmbeddedSign {
            code,
            variant_of: if parts[0] == NONE {
                None
            } else {
                Some(parts[0].to_string())
            },
            description,
            svg: parts[3].to_string(),
            rendering: parts[4].to_string(),
        };
        by_id.push((id, sign));
        max_id = max_id.max(id);
    }
    let declared = map_get(properties, MAX_ID)
        .and_then(|s| s.trim().parse::<u32>().ok())
        .unwrap_or(0);
    max_id = max_id.max(declared);
    by_id.sort_by_key(|(id, _)| *id);
    EmbeddedSigns {
        max_id,
        signs: by_id.into_iter().map(|(_, s)| s).collect(),
    }
}

/// The header properties of embedded signs (empty if there has never been
/// one), in the order Java JSesh writes them.
pub fn embedded_signs_to_map(signs: &EmbeddedSigns) -> Vec<(String, String)> {
    let mut result: Vec<(String, String)> = Vec::new();
    if signs.max_id > 0 {
        result.push((MAX_ID.to_string(), signs.max_id.to_string()));
    }
    for s in &signs.signs {
        let description = if s.description.is_empty() {
            NONE.to_string()
        } else {
            crate::base64::encode(s.description.as_bytes())
        };
        let variant_of = s.variant_of.clone().unwrap_or_else(|| NONE.to_string());
        // Like Java, the rendering is computed again from the SVG at each save.
        let (svg, rendering) = match crate::base64::decode(&s.svg) {
            Some(svg_bytes) => (
                crate::base64::encode(&svg_bytes),
                rendering_json_from_svg(&svg_bytes)
                    .map(|json| crate::base64::encode(json.as_bytes()))
                    .unwrap_or_else(|_| s.rendering.clone()),
            ),
            None => (s.svg.clone(), s.rendering.clone()),
        };
        result.push((
            format!("{SIGN_PREFIX}{}", s.code),
            format!("{variant_of} {EMBEDDED_SIGN_FORMAT_VERSION} {description} {svg} {rendering}"),
        ));
    }
    // `EmbeddedSignsHeaderCodec.toHeader` returns a `TreeMap`: by key, so
    // `sign10` comes before `sign2`, and the maximum id after the signs.
    result.sort_by(|a, b| a.0.cmp(&b.0));
    result
}

/// The code the next sign added to `signs` would get.
pub fn next_embedded_sign_code(signs: &EmbeddedSigns) -> String {
    format!("{CODE_PREFIX}{}", signs.max_id + 1)
}

/// The user's SVG file of a sign, byte for byte.
pub fn embedded_sign_svg(sign: &EmbeddedSign) -> Vec<u8> {
    crate::base64::decode(&sign.svg).unwrap_or_default()
}

/// The drawing of a sign, as JSesh reads it.
pub fn embedded_sign_rendering(sign: &EmbeddedSign) -> Option<EmbeddedSignRendering> {
    let json = crate::base64::decode_to_string(&sign.rendering)?;
    serde_json::from_str(&json).ok()
}

pub fn is_valid_variant_of(code: &str) -> bool {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return true;
    }
    trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn same_embedded_svg(a: &EmbeddedSign, b: &EmbeddedSign) -> bool {
    if a.svg == b.svg {
        return true;
    }
    let a_bytes = embedded_sign_svg(a);
    let b_bytes = embedded_sign_svg(b);
    !a_bytes.is_empty() && a_bytes == b_bytes
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddedSignImport {
    pub expected_max_id: u32,
    pub renaming: HashMap<String, String>,
    pub added: Vec<EmbeddedSign>,
}

impl EmbeddedSignImport {
    pub fn commit(&self, target: &mut EmbeddedSigns) -> Result<(), String> {
        if target.max_id != self.expected_max_id {
            return Err("The embedded sign list changed since the import was planned".to_string());
        }
        for sign in &self.added {
            target.put(sign.clone());
        }
        Ok(())
    }
}

impl EmbeddedSigns {
    pub fn get(&self, code: &str) -> Option<&EmbeddedSign> {
        self.signs.iter().find(|s| s.code == code)
    }

    pub fn put(&mut self, sign: EmbeddedSign) {
        let Some(id) = embedded_sign_id(&sign.code) else {
            return;
        };
        if let Some(existing) = self.signs.iter_mut().find(|s| s.code == sign.code) {
            *existing = sign;
        } else {
            self.signs.push(sign);
        }
        self.signs.sort_by_key(|s| embedded_sign_id(&s.code).unwrap_or(u32::MAX));
        self.max_id = self.max_id.max(id);
    }

    pub fn restricted_to(&self, codes: &[String]) -> EmbeddedSigns {
        let wanted: HashSet<&str> = codes.iter().map(String::as_str).collect();
        let signs = self
            .signs
            .iter()
            .filter(|s| wanted.contains(s.code.as_str()))
            .cloned()
            .collect();
        EmbeddedSigns {
            max_id: self.max_id,
            signs,
        }
    }

    pub fn plan_import(&self, incoming: &[EmbeddedSign]) -> EmbeddedSignImport {
        let mut renaming = HashMap::new();
        let mut added: Vec<EmbeddedSign> = Vec::new();
        let mut next = self.max_id;

        for sign in incoming {
            let same = self
                .get(&sign.code)
                .filter(|t| same_embedded_svg(t, sign))
                .or_else(|| self.signs.iter().find(|t| same_embedded_svg(t, sign)))
                .or_else(|| added.iter().find(|t| same_embedded_svg(t, sign)));

            let assigned_code = if let Some(existing) = same {
                existing.code.clone()
            } else {
                next += 1;
                let new_code = format!("{CODE_PREFIX}{next}");
                let mut rendering = sign.rendering.clone();
                if rendering.is_empty() {
                    let svg_bytes = embedded_sign_svg(sign);
                    if !svg_bytes.is_empty() {
                        if let Ok(json) = rendering_json_from_svg(&svg_bytes) {
                            rendering = crate::base64::encode(json.as_bytes());
                        }
                    }
                }
                added.push(EmbeddedSign {
                    code: new_code.clone(),
                    variant_of: sign.variant_of.clone(),
                    description: sign.description.clone(),
                    svg: sign.svg.clone(),
                    rendering,
                });
                new_code
            };

            if assigned_code != sign.code {
                renaming.insert(sign.code.clone(), assigned_code);
            }
        }

        EmbeddedSignImport {
            expected_max_id: self.max_id,
            renaming,
            added,
        }
    }

    pub fn add_sign_from_svg(
        &mut self,
        svg_bytes: &[u8],
        variant_of: Option<&str>,
        description: &str,
    ) -> Result<EmbeddedSign, String> {
        let cleaned_variant = variant_of
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(ref v) = cleaned_variant {
            if !is_valid_variant_of(v) {
                return Err(format!("Invalid base Gardiner code: '{v}'"));
            }
        }
        check_svg(svg_bytes)?;
        let rendering_json = rendering_json_from_svg(svg_bytes)?;
        let code = next_embedded_sign_code(self);
        self.max_id += 1;
        let sign = EmbeddedSign {
            code,
            variant_of: cleaned_variant,
            description: description.trim().to_string(),
            svg: crate::base64::encode(svg_bytes),
            rendering: crate::base64::encode(rendering_json.as_bytes()),
        };
        self.signs.push(sign.clone());
        Ok(sign)
    }

    pub fn update_sign(
        &mut self,
        code: &str,
        variant_of: Option<&str>,
        description: &str,
    ) -> Result<(), String> {
        let cleaned_variant = variant_of
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(ref v) = cleaned_variant {
            if !is_valid_variant_of(v) {
                return Err(format!("Invalid base Gardiner code: '{v}'"));
            }
        }
        let Some(sign) = self.signs.iter_mut().find(|s| s.code == code) else {
            return Err(format!("Embedded sign '{code}' not found"));
        };
        sign.variant_of = cleaned_variant;
        sign.description = description.trim().to_string();
        Ok(())
    }

    pub fn remove_sign(&mut self, code: &str) -> bool {
        let before = self.signs.len();
        self.signs.retain(|s| s.code != code);
        self.signs.len() != before
    }
}

fn push_unique_code(list: &mut Vec<String>, code: &str) {
    if !list.iter().any(|existing| existing == code) {
        list.push(code.to_string());
    }
}

fn canonical_variant_key(code: &str) -> String {
    let bytes = code.as_bytes();
    if bytes.len() > 1
        && matches!(bytes[bytes.len() - 1], b'H' | b'V')
        && bytes[bytes.len() - 2].is_ascii_digit()
    {
        let mut normalized = code[..bytes.len() - 1].to_string();
        normalized.push((bytes[bytes.len() - 1] as char).to_ascii_lowercase());
        normalized
    } else {
        code.to_string()
    }
}

fn codes_match_variant(candidate: &str, variant_of: &str) -> bool {
    candidate.eq_ignore_ascii_case(variant_of)
        || canonical_variant_key(candidate).eq_ignore_ascii_case(&canonical_variant_key(variant_of))
}

/// Extends a base possibility list with the document's embedded signs
/// (`EmbeddedSignPossibilityRepository.getPossibilityListFor`).
///
/// An embedded sign whose `variant_of` is `X` is proposed when the user types
/// `X` itself or when any candidate already in the list matches `X`.
pub fn extend_possibilities_with_embedded(
    base_list: Vec<String>,
    code: &str,
    embedded: &EmbeddedSigns,
) -> Vec<String> {
    if embedded.signs.is_empty() {
        return base_list;
    }
    let mut result = base_list;
    if embedded.signs.iter().any(|s| s.code == code) {
        push_unique_code(&mut result, code);
    }
    for sign in &embedded.signs {
        let Some(ref variant_of) = sign.variant_of else {
            continue;
        };
        let matches_typed = codes_match_variant(code, variant_of);
        let matches_candidate = result
            .iter()
            .any(|candidate| codes_match_variant(candidate, variant_of));
        if matches_typed || matches_candidate {
            push_unique_code(&mut result, &sign.code);
        }
    }
    result
}

fn visit_items_hieroglyphs(items: &[TopItem], visitor: &mut impl FnMut(&crate::model::Hieroglyph)) {
    for item in items {
        visit_item_hieroglyphs(item, visitor);
    }
}

fn visit_item_hieroglyphs(item: &TopItem, visitor: &mut impl FnMut(&crate::model::Hieroglyph)) {
    match item {
        TopItem::Hieroglyph(h) => visitor(h),
        TopItem::Cadrat(c) => {
            if !c.h_boxes.is_empty() {
                for b in &c.h_boxes {
                    visit_items_hieroglyphs(&b.elements, visitor);
                }
            } else {
                visit_items_hieroglyphs(&c.children, visitor);
            }
        }
        TopItem::Cartouche(c) => visit_items_hieroglyphs(&c.text.top_items, visitor),
        TopItem::Zone(z) => visit_items_hieroglyphs(&z.content.items, visitor),
        TopItem::ComplexLigature(l) => {
            if let Some(before) = &l.before_group {
                visit_item_hieroglyphs(before, visitor);
            }
            visitor(&l.hieroglyph);
            if let Some(after) = &l.after_group {
                visit_item_hieroglyphs(after, visitor);
            }
        }
        TopItem::SubCadrat(s) => visit_items_hieroglyphs(&s.content, visitor),
        TopItem::Ligature(l) => {
            for h in &l.hieroglyphs {
                visitor(h);
            }
        }
        TopItem::AbsoluteGroup(g) => {
            for h in &g.hieroglyphs {
                visitor(h);
            }
        }
        TopItem::Overwrite(o) => {
            visitor(&o.first);
            visitor(&o.second);
        }
        TopItem::Insert(i) => {
            visit_items_hieroglyphs(&i.first_items, visitor);
            visit_items_hieroglyphs(&i.second_items, visitor);
        }
        TopItem::Stack(s) => {
            visit_items_hieroglyphs(&s.first_items, visitor);
            visit_items_hieroglyphs(&s.second_items, visitor);
        }
        TopItem::Philology(p) => visit_items_hieroglyphs(&p.content, visitor),
        _ => {}
    }
}

fn visit_items_hieroglyphs_mut(
    items: &mut [TopItem],
    visitor: &mut impl FnMut(&mut crate::model::Hieroglyph),
) {
    for item in items.iter_mut() {
        visit_item_hieroglyphs_mut(item, visitor);
    }
}

fn visit_item_hieroglyphs_mut(
    item: &mut TopItem,
    visitor: &mut impl FnMut(&mut crate::model::Hieroglyph),
) {
    match item {
        TopItem::Hieroglyph(h) => visitor(h),
        TopItem::Cadrat(c) => {
            if !c.h_boxes.is_empty() {
                for b in &mut c.h_boxes {
                    visit_items_hieroglyphs_mut(&mut b.elements, visitor);
                }
                c.children = c
                    .h_boxes
                    .iter()
                    .flat_map(|b| b.elements.iter().cloned())
                    .collect();
            } else {
                visit_items_hieroglyphs_mut(&mut c.children, visitor);
            }
        }
        TopItem::Cartouche(c) => visit_items_hieroglyphs_mut(&mut c.text.top_items, visitor),
        TopItem::Zone(z) => visit_items_hieroglyphs_mut(&mut z.content.items, visitor),
        TopItem::ComplexLigature(l) => {
            if let Some(before) = &mut l.before_group {
                visit_item_hieroglyphs_mut(before, visitor);
            }
            visitor(&mut l.hieroglyph);
            if let Some(after) = &mut l.after_group {
                visit_item_hieroglyphs_mut(after, visitor);
            }
        }
        TopItem::SubCadrat(s) => visit_items_hieroglyphs_mut(&mut s.content, visitor),
        TopItem::Ligature(l) => {
            for h in &mut l.hieroglyphs {
                visitor(h);
            }
        }
        TopItem::AbsoluteGroup(g) => {
            for h in &mut g.hieroglyphs {
                visitor(h);
            }
        }
        TopItem::Overwrite(o) => {
            visitor(&mut o.first);
            visitor(&mut o.second);
        }
        TopItem::Insert(i) => {
            visit_items_hieroglyphs_mut(&mut i.first_items, visitor);
            visit_items_hieroglyphs_mut(&mut i.second_items, visitor);
        }
        TopItem::Stack(s) => {
            visit_items_hieroglyphs_mut(&mut s.first_items, visitor);
            visit_items_hieroglyphs_mut(&mut s.second_items, visitor);
        }
        TopItem::Philology(p) => visit_items_hieroglyphs_mut(&mut p.content, visitor),
        _ => {}
    }
}

pub fn count_embedded_sign_uses(text: &HieroglyphicText, code: &str) -> usize {
    let mut total = 0usize;
    visit_items_hieroglyphs(&text.top_items, &mut |h| {
        if h.sign_code.code == code {
            total += 1;
        }
    });
    total
}

pub fn used_embedded_sign_codes_in_items(items: &[TopItem]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut codes = Vec::new();
    visit_items_hieroglyphs(items, &mut |h| {
        if is_embedded_sign_code(&h.sign_code.code) && seen.insert(h.sign_code.code.clone()) {
            codes.push(h.sign_code.code.clone());
        }
    });
    codes
}

pub fn used_embedded_sign_codes(text: &HieroglyphicText) -> Vec<String> {
    used_embedded_sign_codes_in_items(&text.top_items)
}

pub fn rename_sign_codes_in_items(items: &mut [TopItem], renaming: &HashMap<String, String>) {
    if renaming.is_empty() {
        return;
    }
    visit_items_hieroglyphs_mut(items, &mut |h| {
        if let Some(next) = renaming.get(&h.sign_code.code) {
            h.sign_code.code = next.clone();
        }
    });
}

pub fn rename_sign_codes_in_text(
    text: &mut HieroglyphicText,
    renaming: &HashMap<String, String>,
) {
    rename_sign_codes_in_items(&mut text.top_items, renaming);
}

pub fn strip_sid_in_items(items: &mut [TopItem]) {
    visit_items_hieroglyphs_mut(items, &mut |h| {
        h.modifiers.retain(|m| m.name != "sid");
    });
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JSeshFragment {
    pub mdc: String,
    #[serde(default = "default_true")]
    pub philology_is_sign: bool,
    #[serde(default)]
    pub signs: Vec<EmbeddedSign>,
}

impl JSeshFragment {
    pub fn from_items(
        items: &[TopItem],
        philology_is_sign: bool,
        source_signs: &EmbeddedSigns,
    ) -> Self {
        let mut cleaned = items.to_vec();
        strip_sid_in_items(&mut cleaned);
        let mdc = to_mdc_with_options(
            &HieroglyphicText {
                top_items: cleaned,
                ..Default::default()
            },
            philology_is_sign,
        );
        let used = used_embedded_sign_codes_in_items(items);
        let signs = source_signs.restricted_to(&used).signs;
        Self {
            mdc,
            philology_is_sign,
            signs,
        }
    }

    pub fn from_text(
        text: &HieroglyphicText,
        philology_is_sign: bool,
        source_signs: &EmbeddedSigns,
    ) -> Self {
        Self::from_items(&text.top_items, philology_is_sign, source_signs)
    }

    pub fn items(&self) -> Result<Vec<TopItem>, String> {
        let parsed =
            parse_mdc_structural_with_options(&self.mdc, MdcDialect::Other, self.philology_is_sign)
                .map_err(|e| format!("Failed to parse JSesh fragment MdC: {e:?}"))?;
        Ok(parsed.top_items)
    }

    pub fn adapt_to(
        &self,
        target: &EmbeddedSigns,
    ) -> Result<(Vec<TopItem>, EmbeddedSignImport), String> {
        let mut items = self.items()?;
        let plan = target.plan_import(&self.signs);
        if !plan.renaming.is_empty() {
            rename_sign_codes_in_items(&mut items, &plan.renaming);
        }
        Ok((items, plan))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mdcreader::parse_mdc_structural;

    #[test]
    fn adds_updates_counts_and_removes_embedded_signs() {
        let mut signs = EmbeddedSigns::default();
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 18"><path d="M0 0 L12 0 L12 18 L0 18 Z"/></svg>"#;
        let added = signs
            .add_sign_from_svg(svg, Some("A1"), "Custom seated man")
            .unwrap();
        assert_eq!(added.code, "sign1");
        assert_eq!(signs.max_id, 1);
        let r = embedded_sign_rendering(&added).unwrap();
        assert!((r.w - 12.0).abs() < 1e-3);
        assert!((r.h - 18.0).abs() < 1e-3);

        signs.update_sign("sign1", Some("A2"), "Updated").unwrap();
        assert_eq!(signs.signs[0].variant_of.as_deref(), Some("A2"));
        assert_eq!(signs.signs[0].description, "Updated");

        let doc = parse_mdc_structural("sign1-A1*sign1-G17").unwrap();
        assert_eq!(count_embedded_sign_uses(&doc, "sign1"), 2);
        assert_eq!(count_embedded_sign_uses(&doc, "sign2"), 0);

        assert!(signs.remove_sign("sign1"));
        assert!(!signs.remove_sign("sign1"));
        assert_eq!(signs.max_id, 1);
        assert_eq!(next_embedded_sign_code(&signs), "sign2");
    }

    #[test]
    fn rendering_data_from_svg_matches_java_embedded_signs() {
        let triangle = r#"<svg xmlns='http://www.w3.org/2000/svg' width='1600' height='1800'><path d='M 0 1800 L 800 0 L 1600 1800 Z'/></svg>"#;
        let rendering = rendering_data_from_svg(triangle.as_bytes()).expect("rendering");
        assert_eq!(rendering.w, 16.0);
        assert_eq!(rendering.h, 18.0);
        let first = rendering.zones[0].as_ref().expect("first zone");
        let second = rendering.zones[1].as_ref().expect("second zone");
        assert_eq!((first.0, first.1, first.2, first.3), (-3.5, 9.0, 4.0, 4.5));
        assert_eq!(first.4, "ec");
        assert_eq!(
            (second.0, second.1, second.2, second.3),
            (12.6875, 0.0, 8.0, 7.2)
        );
        assert_eq!(second.4, "st");
        assert!(rendering.zones[2].is_none());

        let hole = r#"<svg xmlns='http://www.w3.org/2000/svg' width='500' height='1200'><path d='M 0 0 L 500 0 L 500 1200 L 0 1200 Z M 100 100 L 100 1100 L 400 1100 L 400 100 Z'/></svg>"#;
        let rendering = rendering_data_from_svg(hole.as_bytes()).expect("rendering with hole");
        assert_eq!(rendering.w, 5.0);
        assert_eq!(rendering.h, 12.0);
        assert!(rendering.zones.iter().all(Option::is_none));
    }

    #[test]
    fn rendering_d_contour_geometry_matches_java_even_when_order_differs() {
        use crate::render::geometry::{contours_equal, contours_from_path};
        use i_overlay::core::fill_rule::FillRule;

        let triangle = r#"<svg xmlns='http://www.w3.org/2000/svg' width='1600' height='1800'><path d='M 0 1800 L 800 0 L 1600 1800 Z'/></svg>"#;
        let rendering = rendering_data_from_svg(triangle.as_bytes()).expect("triangle rendering");
        let actual = contours_from_path(&rendering.d);
        let java = vec![vec![(8.0, 0.0), (0.0, 18.0), (16.0, 18.0)]];
        assert!(contours_equal(&actual, &java, FillRule::NonZero));

        let hole = r#"<svg xmlns='http://www.w3.org/2000/svg' width='500' height='1200'><path d='M 0 0 L 500 0 L 500 1200 L 0 1200 Z M 100 100 L 100 1100 L 400 1100 L 400 100 Z'/></svg>"#;
        let rendering = rendering_data_from_svg(hole.as_bytes()).expect("hole rendering");
        let actual = contours_from_path(&rendering.d);
        let java = vec![
            vec![(4.0, 1.0), (4.0, 11.0), (1.0, 11.0), (1.0, 1.0)],
            vec![(0.0, 0.0), (0.0, 12.0), (5.0, 12.0), (5.0, 0.0)],
        ];
        assert!(contours_equal(&actual, &java, FillRule::NonZero));
    }

    #[test]
    fn extends_possibility_list_with_embedded_variants_and_transitive_signs() {
        let mut signs = EmbeddedSigns::default();
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 18"><path d="M0 0 L12 0 L12 18 L0 18 Z"/></svg>"#;
        signs
            .add_sign_from_svg(svg, Some("Y5"), "Custom mn")
            .unwrap();
        signs
            .add_sign_from_svg(svg, Some("sign1"), "Variant of sign1")
            .unwrap();

        assert_eq!(
            extend_possibilities_with_embedded(vec!["Y5".into()], "Y5", &signs),
            vec!["Y5", "sign1", "sign2"]
        );
        assert_eq!(
            extend_possibilities_with_embedded(vec!["Y5".into(), "M17".into()], "mn", &signs),
            vec!["Y5", "M17", "sign1", "sign2"]
        );
        assert_eq!(
            extend_possibilities_with_embedded(vec!["sign1".into()], "sign1", &signs),
            vec!["sign1", "sign2"]
        );
        assert_eq!(
            extend_possibilities_with_embedded(vec!["A1".into()], "A1", &signs),
            vec!["A1"]
        );
    }

    #[test]
    fn renamer_is_simultaneous_and_sees_ligatures_cartouches_zones_and_cadrats() {
        let mut text = parse_mdc_structural(
            "sign1-sign2&&A1-<-sign1:sign2->-%zone[dir=rtl](sign1*sign2)-A1",
        )
        .unwrap();
        let renaming = HashMap::from([
            ("sign1".to_string(), "sign2".to_string()),
            ("sign2".to_string(), "sign3".to_string()),
        ]);
        rename_sign_codes_in_text(&mut text, &renaming);
        let result = to_mdc_with_options(&text, true);
        assert!(result.contains("sign2-sign3**A1") || result.contains("sign2-sign3&&A1"), "got: {result}");
        assert!(result.contains("sign2:sign3"), "got: {result}");
        assert!(result.contains("sign2*sign3"), "got: {result}");
        assert!(!result.contains("sign1"), "got: {result}");
    }

    #[test]
    fn restricted_to_keeps_used_signs_and_preserves_max_id() {
        let mut signs = EmbeddedSigns::default();
        let svg_a = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 18"><path d="M0 0 L12 0 L12 18 L0 18 Z"/></svg>"#;
        let svg_b = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M0 0 L10 0 L10 10 L0 10 Z"/></svg>"#;
        signs.add_sign_from_svg(svg_a, Some("A1"), "first").unwrap();
        signs.add_sign_from_svg(svg_b, None, "").unwrap();
        signs.add_sign_from_svg(svg_a, None, "unused").unwrap();

        let restricted = signs.restricted_to(&["sign2".to_string()]);
        assert_eq!(restricted.max_id, 3);
        assert_eq!(restricted.signs.len(), 1);
        assert_eq!(restricted.signs[0].code, "sign2");
    }

    #[test]
    fn plan_import_deduplicates_allocates_fresh_ids_and_detects_concurrent_conflict() {
        let svg_a = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 18"><path d="M0 0 L12 0 L12 18 L0 18 Z"/></svg>"#;
        let svg_b = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M0 0 L10 0 L10 10 L0 10 Z"/></svg>"#;

        let mut source = EmbeddedSigns::default();
        source.add_sign_from_svg(svg_a, Some("A1"), "a").unwrap(); // sign1
        source.add_sign_from_svg(svg_b, None, "").unwrap(); // sign2
        source.add_sign_from_svg(svg_a, None, "dup").unwrap(); // sign3 (same SVG as sign1)

        let mut target = EmbeddedSigns::default();
        target.add_sign_from_svg(svg_b, None, "mine").unwrap(); // sign1
        target.add_sign_from_svg(svg_b, None, "").unwrap(); // sign2
        assert!(target.remove_sign("sign2")); // max_id is still 2

        let plan = target.plan_import(&source.signs);
        assert_eq!(plan.renaming.get("sign1").map(String::as_str), Some("sign3"));
        assert_eq!(plan.renaming.get("sign2").map(String::as_str), Some("sign1"));
        assert_eq!(plan.renaming.get("sign3"), None); // sign3 stays sign3
        assert_eq!(plan.added.len(), 1);
        assert_eq!(plan.added[0].code, "sign3");

        // Concurrent change to target causes commit() to fail safely.
        let mut stale_target = target.clone();
        stale_target.add_sign_from_svg(svg_a, None, "concurrent").unwrap();
        assert!(plan.commit(&mut stale_target).is_err());

        plan.commit(&mut target).unwrap();
        assert_eq!(target.max_id, 3);
        assert_eq!(target.signs.len(), 2);
        assert_eq!(target.get("sign1").unwrap().description, "mine");
        assert_eq!(target.get("sign3").unwrap().variant_of.as_deref(), Some("A1"));
    }

    #[test]
    fn jsesh_fragment_copy_and_paste_in_another_document() {
        let svg_a = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 18"><path d="M0 0 L12 0 L12 18 L0 18 Z"/></svg>"#;
        let svg_b = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M0 0 L10 0 L10 10 L0 10 Z"/></svg>"#;

        let mut source = EmbeddedSigns::default();
        source.add_sign_from_svg(svg_a, Some("A1"), "a").unwrap(); // sign1
        source.add_sign_from_svg(svg_b, None, "").unwrap(); // sign2
        source.add_sign_from_svg(svg_a, None, "unused").unwrap(); // sign3

        let copied = parse_mdc_structural("A1-sign1\\sid4-sign2&&A1-<-sign1:sign2->").unwrap();
        let fragment = JSeshFragment::from_text(&copied, true, &source);
        let codes: Vec<&str> = fragment.signs.iter().map(|s| s.code.as_str()).collect();
        assert_eq!(codes, vec!["sign1", "sign2"]);
        assert!(!fragment.mdc.contains("\\sid"));

        let roundtrip: JSeshFragment =
            serde_json::from_str(&serde_json::to_string(&fragment).unwrap()).unwrap();

        let mut target = EmbeddedSigns::default();
        target.add_sign_from_svg(svg_b, None, "mine").unwrap(); // sign1
        target.add_sign_from_svg(svg_b, None, "").unwrap(); // sign2
        assert!(target.remove_sign("sign2"));

        let mut session = crate::editor::EditorSession::new();
        assert!(session.set_mdc("sign1", false));
        let (items, plan) = roundtrip.adapt_to(&target).unwrap();
        let (inserted, _) = session.insert_items(&items);
        assert!(inserted);
        plan.commit(&mut target).unwrap();

        assert_eq!(
            plan.renaming,
            HashMap::from([
                ("sign1".to_string(), "sign3".to_string()),
                ("sign2".to_string(), "sign1".to_string()),
            ])
        );
        let mdc = session.state().mdc;
        assert!(
            mdc.starts_with("sign1-A1-sign3-sign1**A1-<-sign3:sign1->")
                || mdc.starts_with("sign1-A1-sign3-sign1&&A1-<-sign3:sign1->"),
            "unexpected mdc: {mdc}"
        );
        assert_eq!(target.signs.len(), 2);
        assert_eq!(embedded_sign_svg(target.get("sign3").unwrap()), svg_a);
        assert_eq!(target.get("sign3").unwrap().variant_of.as_deref(), Some("A1"));
        assert_eq!(target.get("sign1").unwrap().description, "mine");
    }
}
