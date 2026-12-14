use crate::model::*;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::OnceLock;

fn strip_us_prefix(code: &str) -> &str {
    let bytes = code.as_bytes();
    if bytes.len() >= 3 && bytes[0].eq_ignore_ascii_case(&b'u') && bytes[1].eq_ignore_ascii_case(&b's')
    {
        let digit_count = bytes[2..].iter().take_while(|b| b.is_ascii_digit()).count();
        if digit_count > 0 {
            return &code[2 + digit_count..];
        }
    }
    code
}

/// Extract the Gardiner family code (e.g., `"A"`, `"Aa"`, `"Ff"`, `"NL"`, `"NU"`)
/// from a sign code, skipping any leading `"US<digits>"` user-sign prefix.
pub fn gardiner_family_of(code: &str) -> Option<String> {
    let rest = strip_us_prefix(code.trim());
    for multi in ["Aa", "Ff", "NL", "NU"] {
        if rest.len() > multi.len()
            && rest[..multi.len()].eq_ignore_ascii_case(multi)
            && rest.as_bytes()[multi.len()].is_ascii_digit()
        {
            return Some(multi.to_string());
        }
    }
    let first = rest.chars().next()?;
    if first.is_ascii_alphabetic()
        && rest
            .as_bytes()
            .get(first.len_utf8())
            .is_some_and(|b| b.is_ascii_digit())
    {
        return Some(first.to_ascii_uppercase().to_string());
    }
    None
}

/// Returns true if `code` matches `^(US[0-9]+)?(Aa|Ff|NL|NU|[A-Z])[0-9]+[a-zA-Z]*$`
/// case-insensitively (`GardinerCode.isWellFormedCodeIgnoreCase`).
pub fn is_well_formed_gardiner_code(code: &str) -> bool {
    let rest = strip_us_prefix(code.trim());
    let after_family = if let Some(multi) = ["Aa", "Ff", "NL", "NU"]
        .into_iter()
        .find(|m| rest.len() > m.len() && rest[..m.len()].eq_ignore_ascii_case(m))
    {
        &rest[multi.len()..]
    } else if let Some(first) = rest.bytes().next() {
        if first.is_ascii_alphabetic() {
            &rest[1..]
        } else {
            return false;
        }
    } else {
        return false;
    };
    let digit_count = after_family
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digit_count == 0 {
        return false;
    }
    after_family[digit_count..]
        .bytes()
        .all(|b| b.is_ascii_alphabetic())
}

/// A Gardiner code parsed exactly like `jsesh.signcodes.GardinerCode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GardinerCodeParts {
    pub user_id: u32,
    pub family_index: usize,
    pub number: u32,
    pub variant: String,
}

/// Gardiner families in JSesh's sort order.
pub const GARDINER_FAMILIES: [&str; 29] = [
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z", "Aa", "Ff", "NU", "NL",
];

/// Parses a code exactly like `GardinerCode.createGardinerCode`:
/// `(US[0-9]+)?([A-Z]|Aa|Ff|NL|NU)[0-9]+[A-Za-z]*`, case-sensitive.
pub fn parse_gardiner_code_exact(code: &str) -> Option<GardinerCodeParts> {
    let mut rest = code;
    let mut user_id = 0;
    if let Some(after) = rest.strip_prefix("US") {
        let digit_count = after.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digit_count == 0 {
            return None;
        }
        user_id = after[..digit_count].parse().ok()?;
        rest = &after[digit_count..];
    }

    // The Java alternation tries `[A-Z]` first, then `Aa`, `Ff`, `NL`, `NU`.
    let family = if rest.len() >= 2
        && rest.as_bytes()[0].is_ascii_uppercase()
        && rest.as_bytes()[1].is_ascii_digit()
    {
        &rest[..1]
    } else {
        ["Aa", "Ff", "NL", "NU"]
            .into_iter()
            .find(|family| {
                rest.starts_with(family)
                    && rest
                        .as_bytes()
                        .get(family.len())
                        .is_some_and(|b| b.is_ascii_digit())
            })?
    };
    let family_index = GARDINER_FAMILIES
        .iter()
        .position(|known| *known == family)?;

    let after_family = &rest[family.len()..];
    let digit_count = after_family
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digit_count == 0 {
        return None;
    }
    let number = after_family[..digit_count].parse().ok()?;
    let variant = &after_family[digit_count..];
    if !variant.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    Some(GardinerCodeParts {
        user_id,
        family_index,
        number,
        variant: variant.to_owned(),
    })
}

/// `GardinerCode.isWellFormedGardinerCode`: the code parses as a Gardiner code.
pub fn is_well_formed_gardiner_code_exact(code: &str) -> bool {
    parse_gardiner_code_exact(code).is_some()
}

/// Compares codes like `ManuelDeCodage.compareCodes` / `GardinerCode.compareTo`.
///
/// Gardiner codes sort first (family, number, variant, user id); non-Gardiner
/// codes come after them and are compared as strings.
pub fn compare_mdc_codes(left: &str, right: &str) -> Ordering {
    match (
        parse_gardiner_code_exact(left),
        parse_gardiner_code_exact(right),
    ) {
        (Some(left_code), Some(right_code)) => left_code
            .family_index
            .cmp(&right_code.family_index)
            .then(left_code.number.cmp(&right_code.number))
            .then_with(|| {
                left_code
                    .variant
                    .to_lowercase()
                    .cmp(&right_code.variant.to_lowercase())
            })
            .then(left_code.user_id.cmp(&right_code.user_id)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => left.cmp(right),
    }
}

/// Variant types considered during sign searches (`VariantTypeForSearches`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignVariantSearchType {
    /// Only full variants (`SignVariantType::Full`) match.
    Full,
    /// Any variant relationship matches.
    Unspecified,
}

impl SignVariantSearchType {
    pub fn matches(self, variant_type: SignVariantType) -> bool {
        match self {
            Self::Unspecified => true,
            Self::Full => variant_type == SignVariantType::Full,
        }
    }
}

/// SignDatabase trait
pub trait SignDatabase: Send + Sync {
    /// Get sign information by Gardiner code (e.g., "A1", "G17")
    fn get_sign_by_code(&self, code: &ManuelDeCodage) -> ModelResult<SignInfo>;

    /// Get sign information by name (e.g., "vulture", "owl")
    fn get_sign_by_name(&self, name: &str) -> ModelResult<SignInfo>;

    /// List all available signs
    fn list_signs(&self) -> ModelResult<Vec<SignInfo>>;

    /// Search signs by pattern in code, phonetic values, tags, variants, parts or description
    fn search_signs(&self, pattern: &str) -> ModelResult<Vec<SignInfo>>;

    /// Filter signs by category (Phase 5).
    fn search_by_category(&self, category: SignCategory) -> ModelResult<Vec<SignInfo>> {
        self.list_signs()
            .map(|v| v.into_iter().filter(|s| s.category == category).collect())
    }

    /// Sign families `(letter, name)`.
    fn list_sign_families(&self) -> ModelResult<Vec<(String, String)>> {
        Ok(Vec::new())
    }

    /// Compare two sign codes in Manuel de Codage order (unknown codes sort last lexicographically).
    fn compare_codes(&self, a: &str, b: &str) -> Ordering {
        a.cmp(b)
    }

    /// Sign codes for a family (or all signs if `family` is empty).
    fn codes_for_family(&self, family: &str, include_variants: bool) -> ModelResult<Vec<String>> {
        Ok(self
            .signs_for_family(family, include_variants)?
            .into_iter()
            .map(|s| s.code.code)
            .collect())
    }

    /// Sign info entries for a family (or all signs if `family` is empty).
    fn signs_for_family(
        &self,
        family: &str,
        include_variants: bool,
    ) -> ModelResult<Vec<SignInfo>> {
        let fam = family.trim();
        Ok(self
            .list_signs()?
            .into_iter()
            .filter(|s| {
                let fam_match = fam.is_empty()
                    || s.family
                        .as_deref()
                        .or_else(|| None)
                        .is_some_and(|f| f.eq_ignore_ascii_case(fam))
                    || gardiner_family_of(s.code.as_str())
                        .is_some_and(|f| f.eq_ignore_ascii_case(fam));
                fam_match && (include_variants || s.always_displayed)
            })
            .collect())
    }

    /// Whether the sign is listed when variants are hidden (`b == 1`).
    fn is_always_displayed(&self, code: &str) -> bool {
        ManuelDeCodage::parse(code)
            .ok()
            .and_then(|c| self.get_sign_by_code(&c).ok())
            .is_some_and(|s| s.always_displayed)
    }

    /// Phonetic/semantic values recorded for `code`.
    fn values_for(&self, code: &str) -> Vec<String> {
        ManuelDeCodage::parse(code)
            .ok()
            .and_then(|c| self.get_sign_by_code(&c).ok())
            .map(|s| s.values)
            .unwrap_or_default()
    }

    /// Descriptive tags recorded for `code`.
    fn tags_for_sign(&self, code: &str) -> Vec<String> {
        ManuelDeCodage::parse(code)
            .ok()
            .and_then(|c| self.get_sign_by_code(&c).ok())
            .map(|s| s.tags)
            .unwrap_or_default()
    }

    /// Direct variants recorded for `code` (non-transitive).
    fn variants_for(&self, code: &str) -> Vec<SignVariant> {
        ManuelDeCodage::parse(code)
            .ok()
            .and_then(|c| self.get_sign_by_code(&c).ok())
            .map(|s| s.variants)
            .unwrap_or_default()
    }

    /// Direct variant codes filtered for search (`HieroglyphDatabase.getVariants(code, VariantTypeForSearches)`).
    fn variants_for_search(
        &self,
        code: &str,
        variant_type: SignVariantSearchType,
    ) -> std::collections::HashSet<String> {
        self.variants_for(code)
            .into_iter()
            .filter(|v| variant_type.matches(v.variant_type))
            .map(|v| v.code)
            .collect()
    }

    /// Transitive closure of `code` and its matching variants (`HieroglyphDatabase.getTransitiveVariants`).
    fn transitive_variants(
        &self,
        code: &str,
        variant_type: SignVariantSearchType,
    ) -> std::collections::HashSet<String> {
        let mut result = std::collections::HashSet::new();
        let mut stack = vec![code.to_string()];
        while let Some(to_expand) = stack.pop() {
            if result.insert(to_expand.clone()) {
                for variant in self.variants_for_search(&to_expand, variant_type) {
                    if !result.contains(&variant) {
                        stack.push(variant);
                    }
                }
            }
        }
        result
    }

    /// Signs contained inside `code`.
    fn signs_in(&self, code: &str) -> Vec<String> {
        ManuelDeCodage::parse(code)
            .ok()
            .and_then(|c| self.get_sign_by_code(&c).ok())
            .map(|s| s.contains)
            .unwrap_or_default()
    }

    /// Signs that contain `code` in their drawing.
    fn signs_containing(&self, _code: &str) -> Vec<String> {
        Vec::new()
    }

    /// Description of `code` in MdC (empty string if none).
    fn description_for(&self, code: &str) -> String {
        ManuelDeCodage::parse(code)
            .ok()
            .and_then(|c| self.get_sign_by_code(&c).ok())
            .map(|s| s.description)
            .unwrap_or_default()
    }

    /// Palette candidate codes for a transliteration value (`-` stripped).
    fn possibility_for(&self, _value: &str) -> Vec<String> {
        Vec::new()
    }

    /// Codes starting with `prefix` (optionally after a `USn` prefix).
    fn codes_starting_with(&self, prefix: &str) -> Vec<String> {
        self.list_signs()
            .unwrap_or_default()
            .into_iter()
            .map(|s| s.code.code)
            .filter(|c| c.starts_with(prefix) || strip_us_prefix(c).starts_with(prefix))
            .collect()
    }

    /// Gardiner-like matches for `code`, case-insensitive (exact match first).
    fn suitable_signs_for_code(&self, code: &str) -> Vec<String> {
        let lower = code.to_lowercase();
        let all = self.list_signs().unwrap_or_default();
        let mut exact = Vec::new();
        let mut variants = Vec::new();
        for s in all {
            let c = s.code.code;
            if c.to_lowercase() == lower {
                exact.push(c);
            } else {
                let unprefixed = strip_us_prefix(&c);
                if unprefixed.len() >= code.len()
                    && unprefixed[..code.len()].eq_ignore_ascii_case(code)
                    && unprefixed[code.len()..]
                        .bytes()
                        .all(|b| b.is_ascii_alphabetic())
                {
                    variants.push(c);
                }
            }
        }
        exact.extend(variants);
        exact
    }

    /// Possibility list for editor cycling (`SignDatabase.getPossibilityListFor`).
    fn possibility_list_for(&self, code: &str) -> Vec<String> {
        let found = if is_well_formed_gardiner_code(code) {
            self.suitable_signs_for_code(code)
        } else {
            self.possibility_for(code)
        };
        if found.is_empty() {
            vec![code.to_string()]
        } else {
            found
        }
    }

    fn tall_narrow_signs(&self) -> Vec<String> {
        Vec::new()
    }

    fn low_broad_signs(&self) -> Vec<String> {
        Vec::new()
    }

    fn low_narrow_signs(&self) -> Vec<String> {
        Vec::new()
    }
}

/// In-memory sign database implementation
#[derive(Debug)]
pub struct InMemorySignDatabase {
    /// Signs indexed by MDC code
    sign_by_code: HashMap<ManuelDeCodage, SignInfo>,
    /// Signs indexed by lowercase name
    sign_by_name: HashMap<String, SignInfo>,
    /// All known signs in Manuel de Codage order
    all_signs: Vec<SignInfo>,
    /// Position of each sign code in Manuel de Codage order
    order: HashMap<String, usize>,
    /// Reverse index: part code -> sign codes containing that part
    containing: HashMap<String, Vec<String>>,
    /// Sign families `(letter, name)`, from `sign-info.json`.
    families: Vec<(String, String)>,
    /// Palette candidates by phonetic/semantic value (`values` in `sign-info.json`).
    values_map: HashMap<String, Vec<String>>,
    /// Keyboard candidate lists by typed key (`keyboard` in `sign-info.json`).
    keyboard_map: HashMap<String, Vec<String>>,
    /// Shape classification lists from `sign-info.json`.
    tall_narrow: Vec<String>,
    low_broad: Vec<String>,
    low_narrow: Vec<String>,
    /// Embedded signs stored in the document header (`embedded-signs`).
    embedded: crate::embedded_signs::EmbeddedSigns,
}

impl InMemorySignDatabase {
    /// Create a new empty sign database
    pub fn new() -> Self {
        InMemorySignDatabase {
            sign_by_code: HashMap::new(),
            sign_by_name: HashMap::new(),
            all_signs: Vec::new(),
            order: HashMap::new(),
            containing: HashMap::new(),
            families: Vec::new(),
            values_map: HashMap::new(),
            keyboard_map: HashMap::new(),
            tall_narrow: Vec::new(),
            low_broad: Vec::new(),
            low_narrow: Vec::new(),
            embedded: crate::embedded_signs::EmbeddedSigns::default(),
        }
    }

    /// Insert one sign, indexing it by code, lowercase name, order, and contained parts.
    pub fn insert_sign(&mut self, sign_info: SignInfo) {
        if let Some(&idx) = self.order.get(sign_info.code.as_str()) {
            self.all_signs[idx] = sign_info.clone();
        } else {
            let idx = self.all_signs.len();
            self.order.insert(sign_info.code.code.clone(), idx);
            self.all_signs.push(sign_info.clone());
        }
        for part in &sign_info.contains {
            let list = self.containing.entry(part.clone()).or_default();
            if !list.contains(&sign_info.code.code) {
                list.push(sign_info.code.code.clone());
            }
        }
        self.sign_by_code
            .insert(sign_info.code.clone(), sign_info.clone());
        self.sign_by_name
            .entry(sign_info.name_en.to_lowercase())
            .or_insert(sign_info);
    }

    /// Build a database from `sign-info.json`
    /// (`{format, families, signs:[{c,b,v,t,var,in,d}], values, keyboard, tallNarrow, lowBroad, lowNarrow}`).
    pub fn from_sign_info_json(json: &str) -> ModelResult<Self> {
        let doc: SignInfoDoc =
            serde_json::from_str(json).map_err(|e| ModelError::ParserError(e.to_string()))?;
        let mut db = Self::new();
        db.families = doc.families;
        db.values_map = doc.values;
        db.keyboard_map = doc.keyboard;
        db.tall_narrow = doc.tall_narrow;
        db.low_broad = doc.low_broad;
        db.low_narrow = doc.low_narrow;
        db.all_signs.reserve(doc.signs.len());
        db.sign_by_code.reserve(doc.signs.len());
        db.order.reserve(doc.signs.len());
        for raw in doc.signs {
            db.insert_sign(raw.into_sign_info());
        }
        Ok(db)
    }

    /// [`from_sign_info_json`] reading a file (`sign-info.json`).
    pub fn from_sign_info_json_file(path: &str) -> ModelResult<Self> {
        let json = std::fs::read_to_string(path)
            .map_err(|e| ModelError::ParserError(format!("read {path}: {e}")))?;
        Self::from_sign_info_json(&json)
    }

    /// Set embedded signs (from a document header map; see
    /// [`crate::embedded_signs::embedded_signs_from_map`]).
    pub fn with_embedded_signs(mut self, embedded: crate::embedded_signs::EmbeddedSigns) -> Self {
        self.embedded = embedded;
        self
    }

    /// Add embedded signs from JSesh header properties.
    pub fn add_embedded_signs_from_map(mut self, properties: &[(String, String)]) -> Self {
        self.embedded = crate::embedded_signs::embedded_signs_from_map(properties);
        self
    }

    /// Embedded `signN` as a `SignInfo`, if present.
    fn embedded_sign_info(&self, code: &str) -> Option<SignInfo> {
        let id = crate::embedded_signs::embedded_sign_id(code)?;
        let sign = self
            .embedded
            .signs
            .iter()
            .find(|s| crate::embedded_signs::embedded_sign_id(&s.code) == Some(id))?;
        Some(Self::sign_info_from_embedded(sign))
    }

    fn sign_info_from_embedded(sign: &crate::embedded_signs::EmbeddedSign) -> SignInfo {
        let variants = sign
            .variant_of
            .as_ref()
            .map(|code| {
                vec![SignVariant {
                    code: code.clone(),
                    variant_type: SignVariantType::Unspecified,
                }]
            })
            .unwrap_or_default();
        SignInfo {
            code: ManuelDeCodage::parse(&sign.code).unwrap_or_else(|_| ManuelDeCodage {
                code: sign.code.clone(),
            }),
            name_en: if sign.description.is_empty() {
                sign.code.clone()
            } else {
                sign.description.clone()
            },
            name_fr: None,
            unicode: None,
            category: SignCategory::Other,
            sign_type: SignType::Determinative,
            family: None,
            always_displayed: true,
            values: Vec::new(),
            tags: Vec::new(),
            variants,
            contains: Vec::new(),
            description: sign.description.clone(),
        }
    }

    /// The embedded signs of this database.
    pub fn embedded_signs(&self) -> &crate::embedded_signs::EmbeddedSigns {
        &self.embedded
    }

    fn score_match(sig: &SignInfo, query: &str) -> Option<u8> {
        let code_lower = sig.code.as_str().to_lowercase();
        let unprefixed_lower = strip_us_prefix(sig.code.as_str()).to_lowercase();
        if code_lower == query || unprefixed_lower == query {
            return Some(0);
        }
        if sig.values.iter().any(|v| v.to_lowercase() == query) {
            return Some(1);
        }
        if code_lower.starts_with(query) || unprefixed_lower.starts_with(query) {
            return Some(2);
        }
        if sig.tags.iter().any(|t| t.to_lowercase() == query)
            || sig.name_en.to_lowercase() == query
            || sig
                .name_fr
                .as_ref()
                .is_some_and(|n| n.to_lowercase() == query)
        {
            return Some(3);
        }
        if code_lower.contains(query)
            || sig.values.iter().any(|v| v.to_lowercase().contains(query))
            || sig.tags.iter().any(|t| t.to_lowercase().contains(query))
            || sig.name_en.to_lowercase().contains(query)
            || sig
                .name_fr
                .as_ref()
                .is_some_and(|n| n.to_lowercase().contains(query))
        {
            return Some(4);
        }
        let category_str = match &sig.category {
            SignCategory::Determinative => "determinative",
            SignCategory::Phonetic => "phonetic",
            SignCategory::Number => "number",
            SignCategory::Other => "other",
        };
        if sig.description.to_lowercase().contains(query)
            || sig
                .variants
                .iter()
                .any(|v| v.code.to_lowercase().contains(query))
            || sig
                .contains
                .iter()
                .any(|c| c.to_lowercase().contains(query))
            || category_str.contains(query)
        {
            return Some(5);
        }
        None
    }
}

impl Default for InMemorySignDatabase {
    fn default() -> Self {
        Self::new()
    }
}

impl SignDatabase for InMemorySignDatabase {
    fn get_sign_by_code(&self, code: &ManuelDeCodage) -> ModelResult<SignInfo> {
        self.sign_by_code
            .get(code)
            .cloned()
            .or_else(|| self.embedded_sign_info(code.as_str()))
            .ok_or_else(|| {
                ModelError::ParserError(format!("Sign code not found: {}", code.as_str()))
            })
    }

    fn get_sign_by_name(&self, name: &str) -> ModelResult<SignInfo> {
        self.sign_by_name
            .get(&name.to_lowercase())
            .cloned()
            .ok_or_else(|| ModelError::ParserError(format!("Sign name not found: {}", name)))
    }

    fn list_signs(&self) -> ModelResult<Vec<SignInfo>> {
        let mut list = self.all_signs.clone();
        for embedded in &self.embedded.signs {
            let key = ManuelDeCodage {
                code: embedded.code.clone(),
            };
            if !self.sign_by_code.contains_key(&key) {
                list.push(Self::sign_info_from_embedded(embedded));
            }
        }
        Ok(list)
    }

    fn list_sign_families(&self) -> ModelResult<Vec<(String, String)>> {
        Ok(self.families.clone())
    }

    fn search_signs(&self, pattern: &str) -> ModelResult<Vec<SignInfo>> {
        let query = pattern.trim().to_lowercase();
        if query.is_empty() {
            return self.list_signs();
        }
        let palette_key = query.replace('-', "");
        let palette_order = self.values_map.get(&palette_key);
        let rank_key = |tier: u8, sig: &SignInfo, idx: usize| {
            let palette_rank = if tier == 1 {
                palette_order
                    .and_then(|list| list.iter().position(|c| c == sig.code.as_str()))
                    .unwrap_or(usize::MAX)
            } else {
                usize::MAX
            };
            (tier, palette_rank, !sig.always_displayed, idx)
        };
        let mut ranked: Vec<((u8, usize, bool, usize), SignInfo)> = Vec::new();
        for (idx, sig) in self.all_signs.iter().enumerate() {
            if let Some(tier) = Self::score_match(sig, &query) {
                ranked.push((rank_key(tier, sig, idx), sig.clone()));
            }
        }
        for (offset, embedded) in self.embedded.signs.iter().enumerate() {
            let key = ManuelDeCodage {
                code: embedded.code.clone(),
            };
            if self.sign_by_code.contains_key(&key) {
                continue;
            }
            let info = Self::sign_info_from_embedded(embedded);
            if let Some(tier) = Self::score_match(&info, &query) {
                let idx = self.all_signs.len() + offset;
                ranked.push((rank_key(tier, &info, idx), info));
            }
        }
        ranked.sort_by_key(|(key, _)| *key);
        Ok(ranked.into_iter().map(|(_, sig)| sig).collect())
    }

    fn compare_codes(&self, a: &str, b: &str) -> Ordering {
        let ia = self.order.get(a).copied().unwrap_or(usize::MAX);
        let ib = self.order.get(b).copied().unwrap_or(usize::MAX);
        if ia != ib {
            ia.cmp(&ib)
        } else {
            a.cmp(b)
        }
    }

    fn signs_containing(&self, code: &str) -> Vec<String> {
        self.containing.get(code).cloned().unwrap_or_default()
    }

    fn possibility_for(&self, value: &str) -> Vec<String> {
        let key = value.replace('-', "");
        self.values_map.get(&key).cloned().unwrap_or_default()
    }

    fn possibility_list_for(&self, code: &str) -> Vec<String> {
        let found = if is_well_formed_gardiner_code(code) {
            self.suitable_signs_for_code(code)
        } else {
            let key = code.replace('-', "");
            self.keyboard_map.get(&key).cloned().unwrap_or_default()
        };
        if found.is_empty() {
            vec![code.to_string()]
        } else {
            found
        }
    }

    fn tall_narrow_signs(&self) -> Vec<String> {
        self.tall_narrow.clone()
    }

    fn low_broad_signs(&self) -> Vec<String> {
        self.low_broad.clone()
    }

    fn low_narrow_signs(&self) -> Vec<String> {
        self.low_narrow.clone()
    }
}

/// One entry in the JSesh "Basic Hieroglyphs" popup menu (a Gardiner family or shape group).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BasicHieroglyphGroup {
    pub id: String,
    pub label: String,
    pub codes: Vec<String>,
}

const BASIC_GARDINER_CODES_TXT: &str =
    include_str!("../resources/jsesh/signcodes/basicGardinerCodes.txt");

fn basic_gardiner_code_map() -> &'static HashMap<String, Vec<String>> {
    static MAP: OnceLock<HashMap<String, Vec<String>>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map: HashMap<String, Vec<String>> = HashMap::new();
        for token in BASIC_GARDINER_CODES_TXT.split_whitespace() {
            let Some(parts) = parse_gardiner_code_exact(token) else {
                continue;
            };
            let family = GARDINER_FAMILIES[parts.family_index].to_string();
            map.entry(family).or_default().push(token.to_string());
        }
        for codes in map.values_mut() {
            codes.sort_by(|a, b| compare_mdc_codes(a, b));
        }
        map
    })
}

/// Basic Gardiner sign codes for a family in Manuel de Codage order
/// (`ManuelDeCodage.getBasicGardinerCodesForFamily`).
pub fn basic_gardiner_codes_for_family(family_code: &str) -> Vec<String> {
    basic_gardiner_code_map()
        .get(family_code.trim())
        .cloned()
        .unwrap_or_default()
}

/// Ordered groups for the JSesh "Basic Hieroglyphs" popup menu
/// (`JSeshViewCore.buildHieroglyphicMenus`): all Gardiner families followed by
/// Tall Narrow Signs, Low Broad Signs, and Low Narrow Signs.
pub fn basic_hieroglyph_groups(db: &dyn SignDatabase) -> ModelResult<Vec<BasicHieroglyphGroup>> {
    let families = db.list_sign_families()?;
    let mut groups = Vec::with_capacity(families.len() + 3);
    for (code, description) in families {
        let label = format!("{code}. {description}");
        let codes = basic_gardiner_codes_for_family(&code);
        groups.push(BasicHieroglyphGroup {
            id: code,
            label,
            codes,
        });
    }
    groups.push(BasicHieroglyphGroup {
        id: "TALL NARROW".to_string(),
        label: "Tall Narrow Signs".to_string(),
        codes: db.tall_narrow_signs(),
    });
    groups.push(BasicHieroglyphGroup {
        id: "LOW BROAD".to_string(),
        label: "Low Broad Signs".to_string(),
        codes: db.low_broad_signs(),
    });
    groups.push(BasicHieroglyphGroup {
        id: "LOW NARROW".to_string(),
        label: "Low Narrow Signs".to_string(),
        codes: db.low_narrow_signs(),
    });
    Ok(groups)
}

/// Convenience function to create a sign database instance
pub fn create_sign_database() -> ModelResult<Box<dyn SignDatabase>> {
    let db = InMemorySignDatabase::from_sign_info_json(include_str!(
        "../data/glyphs-data/sign-info.json"
    ))?;
    Ok(Box::new(db))
}

/// One entry in `sign-info.json` (`@jsesh/glyphs` exported sign data).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct SignInfoJson {
    /// Gardiner code (`c`).
    #[serde(default)]
    pub c: String,
    /// `1` if the sign is always displayed when variants are hidden (`b`).
    #[serde(default)]
    pub b: i32,
    /// phonetic/semantic values (`v`).
    #[serde(default)]
    pub v: Vec<String>,
    /// tags (`t`).
    #[serde(default)]
    pub t: Vec<String>,
    /// variants (`var`: `[code, kind]`).
    #[serde(default)]
    pub var: Vec<(String, String)>,
    /// signs contained in this sign (`in`).
    #[serde(default, rename = "in")]
    pub contains: Vec<String>,
    /// description (`d`).
    #[serde(default)]
    pub d: String,
}

impl SignInfoJson {
    fn into_sign_info(self) -> SignInfo {
        let name_en = self.t.first().cloned().unwrap_or_else(|| self.c.clone());
        let family = gardiner_family_of(&self.c);
        let variants = self
            .var
            .into_iter()
            .map(|(code, kind)| SignVariant {
                code,
                variant_type: SignVariantType::parse(&kind),
            })
            .collect();
        SignInfo {
            code: ManuelDeCodage::parse(&self.c).unwrap_or_else(|_| ManuelDeCodage {
                code: self.c.clone(),
            }),
            name_en,
            name_fr: None,
            unicode: None,
            category: SignCategory::Other,
            sign_type: SignType::Determinative,
            family,
            always_displayed: self.b == 1,
            values: self.v,
            tags: self.t,
            variants,
            contains: self.contains,
            description: self.d,
        }
    }
}

/// `sign-info.json` document shape; unknown fields are ignored.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInfoDoc {
    #[serde(default)]
    pub format: i32,
    #[serde(default)]
    pub families: Vec<(String, String)>,
    #[serde(default)]
    pub signs: Vec<SignInfoJson>,
    #[serde(default)]
    pub values: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub keyboard: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub tall_narrow: Vec<String>,
    #[serde(default)]
    pub low_broad: Vec<String>,
    #[serde(default)]
    pub low_narrow: Vec<String>,
}
