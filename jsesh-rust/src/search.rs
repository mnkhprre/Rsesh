//! Structural MdC & corpus search engine (`jseshSearch` + `jsesh.model.tools`).
//!
//! Ports:
//! - `MDCNormalizer` (`normalize_hieroglyphic_text`)
//! - `SignCodeRenamer` (`rename_sign_codes`)
//! - `HieroglyphCodesExtractor` (`extract_hieroglyph_codes`, `extract_hieroglyph_lines`)
//! - `HieroglyphOccurrence` / `OccurrenceStringBuilder` (`build_occurrences`)
//! - `QuadratSearchQuery`
//! - `SignStringSearchQuery`
//! - `WildCardQuery` (`VariantLevelForSearch`)
//! - `PlainTextSearchQuery`
//! - `CorpusSearch` (`search_corpus_dir`)

use crate::embedded_signs::{embedded_signs_from_map, EmbeddedSigns};
use crate::io::{decode_gly_bytes, parse_jsesh_header};
use crate::mdcreader::parse_mdc_structural;
use crate::model::*;
use crate::shared_vocabulary::WordEnding;
use crate::signs::{SignDatabase, SignVariantSearchType};
use crate::writer::to_mdc;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

pub const QUERY_SET_BEGIN: &str = "QUERYSETB";
pub const QUERY_SET_END: &str = "QUERYSETE";
pub const QUERY_SKIP: &str = "QUERYSKIP";

/// Canonicalizes a single MdC sign code (e.g. `"xpr"` -> `"L1"`, `"r"` -> `"D21"`).
pub fn canonical_sign_code(code: &str) -> String {
    crate::render::default_glyph_provider().canonical_code(code)
}

/// Builds an embedded-sign-code -> canonical-Gardiner-equivalent map (`EmbeddedSignList.getGardinerEquivalents`).
pub fn embedded_gardiner_equivalents(embedded: &EmbeddedSigns) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for sign in &embedded.signs {
        if let Some(variant_of) = &sign.variant_of {
            let trimmed = variant_of.trim();
            if !trimmed.is_empty() {
                map.insert(sign.code.clone(), canonical_sign_code(trimmed));
            }
        }
    }
    map
}

fn visit_top_item_hieroglyphs_mut<F>(item: &mut TopItem, f: &mut F)
where
    F: FnMut(&mut Hieroglyph),
{
    match item {
        TopItem::Hieroglyph(h) => f(h),
        TopItem::Cadrat(c) => {
            for hbox in &mut c.h_boxes {
                for el in &mut hbox.elements {
                    visit_top_item_hieroglyphs_mut(el, f);
                }
            }
            for child in &mut c.children {
                visit_top_item_hieroglyphs_mut(child, f);
            }
        }
        TopItem::Cartouche(c) => {
            for child in &mut c.text.top_items {
                visit_top_item_hieroglyphs_mut(child, f);
            }
        }
        TopItem::Zone(z) => {
            for child in &mut z.content.items {
                visit_top_item_hieroglyphs_mut(child, f);
            }
        }
        TopItem::ComplexLigature(cl) => {
            if let Some(before) = &mut cl.before_group {
                visit_top_item_hieroglyphs_mut(before, f);
            }
            f(&mut cl.hieroglyph);
            if let Some(after) = &mut cl.after_group {
                visit_top_item_hieroglyphs_mut(after, f);
            }
        }
        TopItem::SubCadrat(s) => {
            for child in &mut s.content {
                visit_top_item_hieroglyphs_mut(child, f);
            }
        }
        TopItem::Ligature(l) => {
            for h in &mut l.hieroglyphs {
                f(h);
            }
        }
        TopItem::AbsoluteGroup(a) => {
            for h in &mut a.hieroglyphs {
                f(h);
            }
        }
        TopItem::Overwrite(o) => {
            f(&mut o.first);
            f(&mut o.second);
        }
        TopItem::Insert(i) => {
            for child in &mut i.first_items {
                visit_top_item_hieroglyphs_mut(child, f);
            }
            for child in &mut i.second_items {
                visit_top_item_hieroglyphs_mut(child, f);
            }
        }
        TopItem::Stack(s) => {
            for child in &mut s.first_items {
                visit_top_item_hieroglyphs_mut(child, f);
            }
            for child in &mut s.second_items {
                visit_top_item_hieroglyphs_mut(child, f);
            }
        }
        TopItem::Philology(p) => {
            for child in &mut p.content {
                visit_top_item_hieroglyphs_mut(child, f);
            }
        }
        TopItem::AbsoluteTab(_)
        | TopItem::Tab(_)
        | TopItem::HRule(_)
        | TopItem::LineBreak(_)
        | TopItem::PageBreak(_)
        | TopItem::AlphabeticText(_)
        | TopItem::RunningAnnotation(_)
        | TopItem::Superscript(_)
        | TopItem::Kerning(_)
        | TopItem::Other => {}
    }
}

enum VisitEvent<'a> {
    Glyph(&'a Hieroglyph),
    Break,
}

fn visit_top_item_events<F>(item: &TopItem, f: &mut F)
where
    F: FnMut(VisitEvent<'_>),
{
    match item {
        TopItem::Hieroglyph(h) => f(VisitEvent::Glyph(h)),
        TopItem::Cadrat(c) => {
            if !c.h_boxes.is_empty() {
                for hbox in &c.h_boxes {
                    for el in &hbox.elements {
                        visit_top_item_events(el, f);
                    }
                }
            } else {
                for child in &c.children {
                    visit_top_item_events(child, f);
                }
            }
        }
        TopItem::Cartouche(c) => {
            for child in &c.text.top_items {
                visit_top_item_events(child, f);
            }
        }
        TopItem::Zone(z) => {
            for child in &z.content.items {
                visit_top_item_events(child, f);
            }
        }
        TopItem::ComplexLigature(cl) => {
            if let Some(before) = &cl.before_group {
                visit_top_item_events(before, f);
            }
            f(VisitEvent::Glyph(&cl.hieroglyph));
            if let Some(after) = &cl.after_group {
                visit_top_item_events(after, f);
            }
        }
        TopItem::SubCadrat(s) => {
            for child in &s.content {
                visit_top_item_events(child, f);
            }
        }
        TopItem::Ligature(l) => {
            for h in &l.hieroglyphs {
                f(VisitEvent::Glyph(h));
            }
        }
        TopItem::AbsoluteGroup(a) => {
            for h in &a.hieroglyphs {
                f(VisitEvent::Glyph(h));
            }
        }
        TopItem::Overwrite(o) => {
            f(VisitEvent::Glyph(&o.first));
            f(VisitEvent::Glyph(&o.second));
        }
        TopItem::Insert(i) => {
            for child in &i.first_items {
                visit_top_item_events(child, f);
            }
            for child in &i.second_items {
                visit_top_item_events(child, f);
            }
        }
        TopItem::Stack(s) => {
            for child in &s.first_items {
                visit_top_item_events(child, f);
            }
            for child in &s.second_items {
                visit_top_item_events(child, f);
            }
        }
        TopItem::Philology(p) => {
            for child in &p.content {
                visit_top_item_events(child, f);
            }
        }
        TopItem::LineBreak(_) | TopItem::PageBreak(_) => f(VisitEvent::Break),
        TopItem::AbsoluteTab(_)
        | TopItem::Tab(_)
        | TopItem::HRule(_)
        | TopItem::AlphabeticText(_)
        | TopItem::RunningAnnotation(_)
        | TopItem::Superscript(_)
        | TopItem::Kerning(_)
        | TopItem::Other => {}
    }
}

/// Replaces every hieroglyph code in `text` with its canonical Gardiner code (`MDCNormalizer`).
pub fn normalize_hieroglyphic_text(text: &mut HieroglyphicText) {
    for item in &mut text.top_items {
        visit_top_item_hieroglyphs_mut(item, &mut |h| {
            h.sign_code.code = canonical_sign_code(h.sign_code.as_str());
        });
    }
}

/// Simultaneously renames sign codes in `text` according to `renaming` (`SignCodeRenamer`).
pub fn rename_sign_codes(text: &mut HieroglyphicText, renaming: &HashMap<String, String>) {
    if renaming.is_empty() {
        return;
    }
    for item in &mut text.top_items {
        visit_top_item_hieroglyphs_mut(item, &mut |h| {
            if let Some(new_code) = renaming.get(h.sign_code.as_str()) {
                h.sign_code.code = new_code.clone();
            }
        });
    }
}

fn is_alphanumeric_sign_code(code: &str) -> bool {
    !code.is_empty() && code.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Extracts alphanumeric hieroglyph codes from `text`, optionally normalized to Gardiner codes (`HieroglyphCodesExtractor`).
pub fn extract_hieroglyph_codes(text: &HieroglyphicText, normalise: bool) -> Vec<String> {
    let mut result = Vec::new();
    for item in &text.top_items {
        visit_top_item_events(item, &mut |event| {
            if let VisitEvent::Glyph(h) = event {
                let code = if normalise {
                    canonical_sign_code(h.sign_code.as_str())
                } else {
                    h.sign_code.as_str().to_owned()
                };
                if is_alphanumeric_sign_code(&code) {
                    result.push(code);
                }
            }
        });
    }
    result
}

/// Extracts alphanumeric hieroglyph codes per line/page from `text` (`HieroglyphCodesExtractor.extractHieroglyphLines`).
pub fn extract_hieroglyph_lines(text: &HieroglyphicText, normalise: bool) -> Vec<Vec<String>> {
    let mut lines = vec![Vec::new()];
    for item in &text.top_items {
        visit_top_item_events(item, &mut |event| match event {
            VisitEvent::Glyph(h) => {
                let code = if normalise {
                    canonical_sign_code(h.sign_code.as_str())
                } else {
                    h.sign_code.as_str().to_owned()
                };
                if is_alphanumeric_sign_code(&code) {
                    if let Some(line) = lines.last_mut() {
                        line.push(code);
                    }
                }
            }
            VisitEvent::Break => lines.push(Vec::new()),
        });
    }
    lines
}

/// A canonicalized sign occurrence paired with its top-level item index (`HieroglyphOccurrence`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HieroglyphOccurrence {
    pub code: String,
    pub gardiner_equivalent: Option<String>,
    pub position: usize,
}

impl HieroglyphOccurrence {
    pub fn new(
        code: impl Into<String>,
        gardiner_equivalent: Option<String>,
        position: usize,
    ) -> Self {
        Self {
            code: code.into(),
            gardiner_equivalent,
            position,
        }
    }

    pub fn has_code(&self, code: &str) -> bool {
        self.code == code
            || self
                .gardiner_equivalent
                .as_deref()
                .is_some_and(|eq| eq == code)
    }

    pub fn matches_any(&self, codes: &HashSet<String>) -> bool {
        codes.contains(&self.code)
            || self
                .gardiner_equivalent
                .as_ref()
                .is_some_and(|eq| codes.contains(eq))
    }
}

/// Extracts linearized sign occurrences with their top-level positions (`OccurrenceStringBuilder`).
pub fn build_occurrences(
    text: &HieroglyphicText,
    embedded: &EmbeddedSigns,
) -> Vec<HieroglyphOccurrence> {
    let equivalents = embedded_gardiner_equivalents(embedded);
    let mut out = Vec::new();
    for (pos, item) in text.top_items.iter().enumerate() {
        visit_top_item_events(item, &mut |event| {
            if let VisitEvent::Glyph(h) = event {
                let code = canonical_sign_code(h.sign_code.as_str());
                let eq = equivalents.get(h.sign_code.as_str()).cloned();
                out.push(HieroglyphOccurrence::new(code, eq, pos));
            }
        });
    }
    out
}

/// A matched top-level item span (`start_pos..=end_pos`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchMatch {
    pub start_pos: usize,
    pub end_pos: usize,
}

impl SearchMatch {
    pub fn span(self) -> usize {
        self.end_pos.saturating_sub(self.start_pos) + 1
    }
}

/// Structural equality between two `Hieroglyph` items ignoring `id` (`Uuid`).
fn hieroglyph_eq_ignore_id(a: &Hieroglyph, b: &Hieroglyph, query_mode: bool) -> bool {
    let ending_matches = if query_mode && a.ending_code == WordEnding::None {
        true
    } else {
        a.ending_code == b.ending_code
    };
    a.sign_code == b.sign_code
        && a.sub_type == b.sub_type
        && a.orientation == b.orientation
        && a.size == b.size
        && a.in_ligature == b.in_ligature
        && a.is_grammar == b.is_grammar
        && a.position == b.position
        && a.modifiers == b.modifiers
        && ending_matches
        && a.state == b.state
}

fn top_item_slice_eq_ignore_id(a: &[TopItem], b: &[TopItem], query_mode: bool) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| top_item_eq_ignore_id_inner(x, y, query_mode))
}

/// Structural equality between two `TopItem` nodes ignoring `id` (`Uuid`) (`TopItem.equalsIgnoreId`).
pub fn top_item_eq_ignore_id(a: &TopItem, b: &TopItem) -> bool {
    top_item_eq_ignore_id_inner(a, b, false)
}

fn top_item_matches_query_ignore_id(query_item: &TopItem, target_item: &TopItem) -> bool {
    top_item_eq_ignore_id_inner(query_item, target_item, true)
}

fn top_item_eq_ignore_id_inner(a: &TopItem, b: &TopItem, query_mode: bool) -> bool {
    match (a, b) {
        (TopItem::Hieroglyph(x), TopItem::Hieroglyph(y)) => {
            hieroglyph_eq_ignore_id(x, y, query_mode)
        }
        (TopItem::Cadrat(x), TopItem::Cadrat(y)) => {
            let hbox_eq = if !x.h_boxes.is_empty() || !y.h_boxes.is_empty() {
                x.h_boxes.len() == y.h_boxes.len()
                    && x.h_boxes.iter().zip(y.h_boxes.iter()).all(|(hb1, hb2)| {
                        top_item_slice_eq_ignore_id(&hb1.elements, &hb2.elements, query_mode)
                    })
            } else {
                top_item_slice_eq_ignore_id(&x.children, &y.children, query_mode)
            };
            hbox_eq && x.size == y.size && x.shading == y.shading && x.state == y.state
        }
        (TopItem::Cartouche(x), TopItem::Cartouche(y)) => {
            top_item_slice_eq_ignore_id(&x.text.top_items, &y.text.top_items, query_mode)
                && x.orientation == y.orientation
                && x.decoration == y.decoration
                && x.kind == y.kind
                && x.cartouche_type == y.cartouche_type
                && x.start_part == y.start_part
                && x.end_part == y.end_part
                && x.fill == y.fill
                && x.state == y.state
        }
        (TopItem::Zone(x), TopItem::Zone(y)) => {
            x.name == y.name
                && x.orientation == y.orientation
                && top_item_slice_eq_ignore_id(&x.content.items, &y.content.items, query_mode)
                && x.properties == y.properties
        }
        (TopItem::ComplexLigature(x), TopItem::ComplexLigature(y)) => {
            let before_eq = match (&x.before_group, &y.before_group) {
                (Some(bx), Some(by)) => top_item_eq_ignore_id_inner(bx, by, query_mode),
                (None, None) => true,
                _ => false,
            };
            let after_eq = match (&x.after_group, &y.after_group) {
                (Some(ax), Some(ay)) => top_item_eq_ignore_id_inner(ax, ay, query_mode),
                (None, None) => true,
                _ => false,
            };
            before_eq
                && hieroglyph_eq_ignore_id(&x.hieroglyph, &y.hieroglyph, query_mode)
                && after_eq
                && x.state == y.state
        }
        (TopItem::SubCadrat(x), TopItem::SubCadrat(y)) => {
            top_item_slice_eq_ignore_id(&x.content, &y.content, query_mode) && x.state == y.state
        }
        (TopItem::Ligature(x), TopItem::Ligature(y)) => {
            x.hieroglyphs.len() == y.hieroglyphs.len()
                && x.hieroglyphs
                    .iter()
                    .zip(y.hieroglyphs.iter())
                    .all(|(h1, h2)| hieroglyph_eq_ignore_id(h1, h2, query_mode))
                && x.state == y.state
        }
        (TopItem::AbsoluteGroup(x), TopItem::AbsoluteGroup(y)) => {
            x.hieroglyphs.len() == y.hieroglyphs.len()
                && x.hieroglyphs
                    .iter()
                    .zip(y.hieroglyphs.iter())
                    .all(|(h1, h2)| hieroglyph_eq_ignore_id(h1, h2, query_mode))
                && x.state == y.state
        }
        (TopItem::Overwrite(x), TopItem::Overwrite(y)) => {
            hieroglyph_eq_ignore_id(&x.first, &y.first, query_mode)
                && hieroglyph_eq_ignore_id(&x.second, &y.second, query_mode)
                && x.state == y.state
        }
        (TopItem::Insert(x), TopItem::Insert(y)) => {
            x.direction == y.direction
                && x.target == y.target
                && x.options == y.options
                && top_item_slice_eq_ignore_id(&x.first_items, &y.first_items, query_mode)
                && top_item_slice_eq_ignore_id(&x.second_items, &y.second_items, query_mode)
                && x.state == y.state
        }
        (TopItem::Stack(x), TopItem::Stack(y)) => {
            top_item_slice_eq_ignore_id(&x.first_items, &y.first_items, query_mode)
                && top_item_slice_eq_ignore_id(&x.second_items, &y.second_items, query_mode)
                && x.state == y.state
        }
        (TopItem::Philology(x), TopItem::Philology(y)) => {
            x.opening_kind == y.opening_kind
                && x.closing_kind == y.closing_kind
                && top_item_slice_eq_ignore_id(&x.content, &y.content, query_mode)
                && x.state == y.state
        }
        (TopItem::RunningAnnotation(x), TopItem::RunningAnnotation(y)) => {
            x.text == y.text
                && x.annotation_kind == y.annotation_kind
                && x.position == y.position
                && x.percent == y.percent
                && x.fill == y.fill
                && x.state == y.state
        }
        (TopItem::AbsoluteTab(x), TopItem::AbsoluteTab(y)) => x == y,
        (TopItem::Tab(x), TopItem::Tab(y)) => x == y,
        (TopItem::HRule(x), TopItem::HRule(y)) => x == y,
        (TopItem::LineBreak(x), TopItem::LineBreak(y)) => x == y,
        (TopItem::PageBreak(x), TopItem::PageBreak(y)) => x == y,
        (TopItem::AlphabeticText(x), TopItem::AlphabeticText(y)) => x == y,
        (TopItem::Superscript(x), TopItem::Superscript(y)) => x == y,
        (TopItem::Kerning(x), TopItem::Kerning(y)) => x == y,
        (TopItem::Other, TopItem::Other) => true,
        _ => false,
    }
}

/// Exact structural quadrat search (`QuadratSearchQuery`).
#[derive(Debug, Clone)]
pub struct QuadratSearchQuery {
    search: HieroglyphicText,
}

impl QuadratSearchQuery {
    pub fn from_text(search: &HieroglyphicText) -> Self {
        let mut copy = search.clone();
        normalize_hieroglyphic_text(&mut copy);
        Self { search: copy }
    }

    pub fn parse(mdc: &str) -> ModelResult<Self> {
        let text = parse_mdc_structural(mdc)?;
        Ok(Self::from_text(&text))
    }

    pub fn is_empty(&self) -> bool {
        self.search.top_items.is_empty()
    }

    pub fn search_matches(
        &self,
        items: &HieroglyphicText,
        embedded: &EmbeddedSigns,
    ) -> Vec<SearchMatch> {
        let m = self.search.top_items.len();
        if m == 0 || items.top_items.len() < m {
            return Vec::new();
        }
        let mut normalized_items = items.clone();
        normalize_hieroglyphic_text(&mut normalized_items);

        let equivalents = embedded_gardiner_equivalents(embedded);
        let with_equivalents = if equivalents.is_empty() {
            None
        } else {
            let mut copy = normalized_items.clone();
            rename_sign_codes(&mut copy, &equivalents);
            Some(copy)
        };

        let mut results = Vec::new();
        for pos in 0..=normalized_items.top_items.len() - m {
            let mut matched = true;
            for i in 0..m {
                let searched = &self.search.top_items[i];
                let direct_eq = top_item_matches_query_ignore_id(
                    searched,
                    &normalized_items.top_items[pos + i],
                );
                let equiv_eq = with_equivalents.as_ref().is_some_and(|alt| {
                    top_item_matches_query_ignore_id(searched, &alt.top_items[pos + i])
                });
                if !direct_eq && !equiv_eq {
                    matched = false;
                    break;
                }
            }
            if matched {
                results.push(SearchMatch {
                    start_pos: pos,
                    end_pos: pos + m - 1,
                });
            }
        }
        results
    }

    pub fn do_search(&self, items: &HieroglyphicText, embedded: &EmbeddedSigns) -> Vec<usize> {
        self.search_matches(items, embedded)
            .into_iter()
            .map(|m| m.start_pos)
            .collect()
    }
}

/// Sequential canonical sign-code search ignoring quadrat grouping (`SignStringSearchQuery`).
#[derive(Debug, Clone)]
pub struct SignStringSearchQuery {
    search: Vec<String>,
}

impl SignStringSearchQuery {
    pub fn new<I, S>(codes: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let search = codes
            .into_iter()
            .map(|raw| canonical_sign_code(raw.as_ref()))
            .filter(|c| !c.is_empty())
            .collect();
        Self { search }
    }

    pub fn from_text(text: &HieroglyphicText) -> Self {
        Self {
            search: extract_hieroglyph_codes(text, true),
        }
    }

    pub fn search_matches(
        &self,
        items: &HieroglyphicText,
        embedded: &EmbeddedSigns,
    ) -> Vec<SearchMatch> {
        if self.search.is_empty() {
            return Vec::new();
        }
        let occurrences = build_occurrences(items, embedded);
        let len = self.search.len();
        if occurrences.len() < len {
            return Vec::new();
        }
        let mut results = Vec::new();
        for i in 0..=occurrences.len() - len {
            if self
                .search
                .iter()
                .enumerate()
                .all(|(j, code)| occurrences[i + j].has_code(code))
            {
                results.push(SearchMatch {
                    start_pos: occurrences[i].position,
                    end_pos: occurrences[i + len - 1].position,
                });
            }
        }
        results
    }

    pub fn do_search(&self, items: &HieroglyphicText, embedded: &EmbeddedSigns) -> Vec<usize> {
        self.search_matches(items, embedded)
            .into_iter()
            .map(|m| m.start_pos)
            .collect()
    }
}

/// Variant expansion level (`VariantLevelForSearch`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VariantLevelForSearch {
    ExactSearch,
    ExtendedVariants,
}

#[derive(Debug, Clone)]
enum WildCardToken {
    Exact(String),
    CodeSet(HashSet<String>),
    Skip { max_len: Option<usize> },
}

/// Wildcard & variant-aware sign search (`WildCardQuery`).
#[derive(Debug, Clone)]
pub struct WildCardQuery {
    tokens: Vec<WildCardToken>,
    correct: bool,
}

impl WildCardQuery {
    pub fn from_text(
        items: &HieroglyphicText,
        max_length: usize,
        db: &dyn SignDatabase,
        variant_level: VariantLevelForSearch,
    ) -> Self {
        if items.top_items.is_empty() {
            return Self {
                tokens: Vec::new(),
                correct: false,
            };
        }
        let codes = extract_hieroglyph_codes(items, true);
        Self::from_codes(&codes, max_length, db, variant_level)
    }

    pub fn parse(
        mdc: &str,
        max_length: usize,
        db: &dyn SignDatabase,
        variant_level: VariantLevelForSearch,
    ) -> ModelResult<Self> {
        let text = parse_mdc_structural(mdc)?;
        Ok(Self::from_text(&text, max_length, db, variant_level))
    }

    pub fn from_codes(
        codes: &[String],
        max_length: usize,
        db: &dyn SignDatabase,
        variant_level: VariantLevelForSearch,
    ) -> Self {
        if codes.is_empty() {
            return Self {
                tokens: Vec::new(),
                correct: false,
            };
        }
        let mut tokens = Vec::new();
        let mut idx = 0;
        while idx < codes.len() {
            match codes[idx].as_str() {
                QUERY_SKIP => {
                    tokens.push(WildCardToken::Skip {
                        max_len: if max_length == 0 {
                            None
                        } else {
                            Some(max_length)
                        },
                    });
                    idx += 1;
                }
                QUERY_SET_BEGIN => {
                    idx += 1;
                    let mut set = HashSet::new();
                    while idx < codes.len() && codes[idx] != QUERY_SET_END {
                        let c = canonical_sign_code(&codes[idx]);
                        if variant_level == VariantLevelForSearch::ExtendedVariants {
                            set.extend(db.transitive_variants(&c, SignVariantSearchType::Unspecified));
                        } else {
                            set.insert(c);
                        }
                        idx += 1;
                    }
                    if idx >= codes.len() {
                        return Self {
                            tokens: Vec::new(),
                            correct: false,
                        };
                    }
                    idx += 1; // skip QUERYSETE
                    if set.is_empty() {
                        return Self {
                            tokens: Vec::new(),
                            correct: false,
                        };
                    }
                    tokens.push(WildCardToken::CodeSet(set));
                }
                QUERY_SET_END => {
                    return Self {
                        tokens: Vec::new(),
                        correct: false,
                    };
                }
                raw => {
                    let code = canonical_sign_code(raw);
                    match variant_level {
                        VariantLevelForSearch::ExactSearch => {
                            tokens.push(WildCardToken::Exact(code));
                        }
                        VariantLevelForSearch::ExtendedVariants => {
                            let variants =
                                db.transitive_variants(&code, SignVariantSearchType::Unspecified);
                            tokens.push(WildCardToken::CodeSet(variants));
                        }
                    }
                    idx += 1;
                }
            }
        }
        let correct = !tokens.is_empty();
        Self { tokens, correct }
    }

    pub fn is_correct(&self) -> bool {
        self.correct
    }

    fn expand_epsilon(&self, states: &BTreeSet<(usize, usize)>) -> BTreeSet<(usize, usize)> {
        let mut closure = states.clone();
        let mut stack: Vec<(usize, usize)> = states.iter().copied().collect();
        while let Some((tok_idx, _used)) = stack.pop() {
            if let Some(WildCardToken::Skip { .. }) = self.tokens.get(tok_idx) {
                let next = (tok_idx + 1, 0);
                if closure.insert(next) {
                    stack.push(next);
                }
            }
        }
        closure
    }

    fn shortest_match_from(&self, occurrences: &[HieroglyphOccurrence], start: usize) -> Option<usize> {
        let mut init = BTreeSet::new();
        init.insert((0usize, 0usize));
        let mut active = self.expand_epsilon(&init);
        if active.iter().any(|(tok_idx, _)| *tok_idx == self.tokens.len()) {
            return Some(start);
        }

        for (end_idx, occ) in occurrences.iter().enumerate().skip(start) {
            let mut next_states = BTreeSet::new();
            for &(tok_idx, used) in &active {
                let Some(token) = self.tokens.get(tok_idx) else {
                    continue;
                };
                match token {
                    WildCardToken::Exact(code) => {
                        if occ.has_code(code) {
                            next_states.insert((tok_idx + 1, 0));
                        }
                    }
                    WildCardToken::CodeSet(set) => {
                        if occ.matches_any(set) {
                            next_states.insert((tok_idx + 1, 0));
                        }
                    }
                    WildCardToken::Skip { max_len } => {
                        if max_len.is_none_or(|limit| used < limit) {
                            next_states.insert((tok_idx, used + 1));
                        }
                    }
                }
            }
            if next_states.is_empty() {
                return None;
            }
            active = self.expand_epsilon(&next_states);
            if active.iter().any(|(tok_idx, _)| *tok_idx == self.tokens.len()) {
                return Some(end_idx);
            }
        }
        None
    }

    pub fn search_matches(
        &self,
        items: &HieroglyphicText,
        embedded: &EmbeddedSigns,
    ) -> Vec<SearchMatch> {
        if !self.correct || self.tokens.is_empty() {
            return Vec::new();
        }
        let occurrences = build_occurrences(items, embedded);
        let mut results = Vec::new();
        let mut start = 0;
        while start < occurrences.len() {
            if let Some(end_idx) = self.shortest_match_from(&occurrences, start) {
                results.push(SearchMatch {
                    start_pos: occurrences[start].position,
                    end_pos: occurrences[end_idx].position,
                });
                start = end_idx + 1;
            } else {
                start += 1;
            }
        }
        results
    }

    pub fn do_search(&self, items: &HieroglyphicText, embedded: &EmbeddedSigns) -> Vec<usize> {
        self.search_matches(items, embedded)
            .into_iter()
            .map(|m| m.start_pos)
            .collect()
    }
}

struct TextAndPosition {
    start_pos: usize,
    limits: Vec<usize>,
    content_lower: String,
}

impl TextAndPosition {
    fn from_chunks(start_pos: usize, chunks: &[&str]) -> Self {
        let mut content_lower = String::new();
        let mut limits = Vec::with_capacity(chunks.len());
        for chunk in chunks {
            content_lower.push_str(&chunk.to_lowercase());
            limits.push(content_lower.len());
        }
        Self {
            start_pos,
            limits,
            content_lower,
        }
    }

    fn convert_byte_offset_to_pos(&self, byte_offset: usize) -> usize {
        for (i, &limit) in self.limits.iter().enumerate() {
            if byte_offset < limit {
                return self.start_pos + i;
            }
        }
        self.start_pos + self.limits.len().saturating_sub(1)
    }

    fn match_query(&self, needle_lower: &str) -> Vec<SearchMatch> {
        if needle_lower.is_empty() || self.content_lower.is_empty() {
            return Vec::new();
        }
        let mut matches = Vec::new();
        let mut search_from = 0usize;
        while let Some(rel) = self.content_lower[search_from..].find(needle_lower) {
            let start_byte = search_from + rel;
            let end_byte = start_byte + needle_lower.len() - 1;
            let start_pos = self.convert_byte_offset_to_pos(start_byte);
            let end_pos = self.convert_byte_offset_to_pos(end_byte);
            matches.push(SearchMatch { start_pos, end_pos });
            let step = self.content_lower[start_byte..]
                .chars()
                .next()
                .map(char::len_utf8)
                .unwrap_or(1);
            search_from = start_byte + step;
        }
        matches
    }
}

/// Case-insensitive search over non-hieroglyphic text items (`PlainTextSearchQuery`).
#[derive(Debug, Clone)]
pub struct PlainTextSearchQuery {
    search_text: String,
}

impl PlainTextSearchQuery {
    pub fn new(search_text: impl Into<String>) -> Self {
        Self {
            search_text: search_text.into(),
        }
    }

    fn extract_item_text(item: &TopItem) -> Option<&str> {
        match item {
            TopItem::AlphabeticText(a) if !a.text.is_empty() => Some(&a.text),
            TopItem::Superscript(s) if !s.text.is_empty() => Some(&s.text),
            TopItem::RunningAnnotation(r) if !r.text.is_empty() => Some(&r.text),
            _ => None,
        }
    }

    pub fn search_matches(&self, items: &HieroglyphicText) -> Vec<SearchMatch> {
        let needle_lower = self.search_text.to_lowercase();
        if needle_lower.is_empty() {
            return Vec::new();
        }

        let mut runs: Vec<TextAndPosition> = Vec::new();
        let mut current_start: Option<usize> = None;
        let mut current_chunks: Vec<&str> = Vec::new();

        for (pos, item) in items.top_items.iter().enumerate() {
            if let Some(chunk) = Self::extract_item_text(item) {
                if current_start.is_none() {
                    current_start = Some(pos);
                }
                current_chunks.push(chunk);
            } else if let Some(start) = current_start.take() {
                runs.push(TextAndPosition::from_chunks(start, &current_chunks));
                current_chunks.clear();
            }
        }
        if let Some(start) = current_start {
            runs.push(TextAndPosition::from_chunks(start, &current_chunks));
        }

        runs.into_iter()
            .flat_map(|run| run.match_query(&needle_lower))
            .collect()
    }

    pub fn do_search(&self, items: &HieroglyphicText) -> Vec<usize> {
        self.search_matches(items)
            .into_iter()
            .map(|m| m.start_pos)
            .collect()
    }
}

/// Supported search query strategies exposed to editor and corpus search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchQueryMode {
    /// Tries exact quadrat match, then exact wildcard sign sequence, then plain text,
    /// falling back to raw MdC substring match when `query` is a partial MdC fragment.
    Auto,
    Quadrat,
    Signs,
    WildcardExact,
    WildcardVariants,
    PlainText,
    RawMdc,
}

impl SearchQueryMode {
    pub fn parse(mode: Option<&str>) -> Self {
        match mode
            .unwrap_or("auto")
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "quadrat" => Self::Quadrat,
            "signs" | "signstring" => Self::Signs,
            "wildcard" | "wildcard-exact" | "exact" => Self::WildcardExact,
            "variants" | "wildcard-variants" | "extended" => Self::WildcardVariants,
            "text" | "plaintext" | "plain-text" => Self::PlainText,
            "raw" | "raw-mdc" => Self::RawMdc,
            _ => Self::Auto,
        }
    }
}

fn format_model_error(err: ModelError) -> String {
    match err {
        ModelError::ParserError(msg) => msg,
        ModelError::InvalidMdCCode(code) => format!("Invalid MdC code: {code}"),
        ModelError::ObserverNotFound => "Observer not found".to_owned(),
    }
}

/// Runs a document search according to `mode`.
pub fn run_document_search(
    text: &HieroglyphicText,
    embedded: &EmbeddedSigns,
    db: &dyn SignDatabase,
    query: &str,
    mode: SearchQueryMode,
) -> Result<Vec<SearchMatch>, String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    match mode {
        SearchQueryMode::Quadrat => {
            let parsed = parse_mdc_structural(trimmed).map_err(format_model_error)?;
            Ok(QuadratSearchQuery::from_text(&parsed).search_matches(text, embedded))
        }
        SearchQueryMode::Signs => {
            let tokens: Vec<String> = if let Ok(parsed) = parse_mdc_structural(trimmed) {
                let extracted = extract_hieroglyph_codes(&parsed, true);
                if extracted.is_empty() {
                    trimmed
                        .split(|c: char| c.is_whitespace() || c == '-')
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect()
                } else {
                    extracted
                }
            } else {
                trimmed
                    .split(|c: char| c.is_whitespace() || c == '-')
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect()
            };
            Ok(SignStringSearchQuery::new(tokens).search_matches(text, embedded))
        }
        SearchQueryMode::WildcardExact => {
            let parsed = parse_mdc_structural(trimmed).map_err(format_model_error)?;
            let wc =
                WildCardQuery::from_text(&parsed, 0, db, VariantLevelForSearch::ExactSearch);
            if !wc.is_correct() {
                return Err(format!("Invalid wildcard query: \"{trimmed}\""));
            }
            Ok(wc.search_matches(text, embedded))
        }
        SearchQueryMode::WildcardVariants => {
            let parsed = parse_mdc_structural(trimmed).map_err(format_model_error)?;
            let wc = WildCardQuery::from_text(
                &parsed,
                0,
                db,
                VariantLevelForSearch::ExtendedVariants,
            );
            if !wc.is_correct() {
                return Err(format!("Invalid wildcard query: \"{trimmed}\""));
            }
            Ok(wc.search_matches(text, embedded))
        }
        SearchQueryMode::PlainText => {
            Ok(PlainTextSearchQuery::new(trimmed).search_matches(text))
        }
        SearchQueryMode::RawMdc => Ok(search_raw_mdc_items(text, trimmed)),
        SearchQueryMode::Auto => {
            if let Ok(parsed) = parse_mdc_structural(trimmed) {
                let has_wildcard = parsed.top_items.iter().any(|item| {
                    let mut found = false;
                    visit_top_item_events(item, &mut |event| {
                        if let VisitEvent::Glyph(h) = event {
                            let c = h.sign_code.as_str();
                            if c == QUERY_SKIP || c == QUERY_SET_BEGIN || c == QUERY_SET_END {
                                found = true;
                            }
                        }
                    });
                    found
                });
                if has_wildcard {
                    let wc = WildCardQuery::from_text(
                        &parsed,
                        0,
                        db,
                        VariantLevelForSearch::ExactSearch,
                    );
                    if wc.is_correct() {
                        return Ok(wc.search_matches(text, embedded));
                    }
                }
                let q = QuadratSearchQuery::from_text(&parsed).search_matches(text, embedded);
                if !q.is_empty() {
                    return Ok(q);
                }
                let wc = WildCardQuery::from_text(
                    &parsed,
                    0,
                    db,
                    VariantLevelForSearch::ExactSearch,
                );
                if wc.is_correct() {
                    let wc_matches = wc.search_matches(text, embedded);
                    if !wc_matches.is_empty() {
                        return Ok(wc_matches);
                    }
                }
            }
            let plain = PlainTextSearchQuery::new(trimmed).search_matches(text);
            if !plain.is_empty() {
                return Ok(plain);
            }
            Ok(search_raw_mdc_items(text, trimmed))
        }
    }
}

fn search_raw_mdc_items(text: &HieroglyphicText, query: &str) -> Vec<SearchMatch> {
    let needle = query.trim().to_ascii_lowercase();
    if needle.is_empty() || text.top_items.is_empty() {
        return Vec::new();
    }
    let item_mdcs: Vec<String> = text
        .top_items
        .iter()
        .map(|it| {
            to_mdc(&HieroglyphicText {
                top_items: vec![it.clone()],
                ..Default::default()
            })
            .to_ascii_lowercase()
        })
        .collect();

    let mut results = Vec::new();
    for idx in 0..text.top_items.len() {
        let max_span = 8.min(text.top_items.len() - idx);
        let mut combined = String::new();
        for span in 1..=max_span {
            if span > 1 {
                combined.push('-');
            }
            let part = item_mdcs[idx + span - 1].trim_end_matches('-');
            combined.push_str(part);
            if combined.contains(&needle) && (span == 1 || !part.contains(&needle)) {
                results.push(SearchMatch {
                    start_pos: idx,
                    end_pos: idx + span - 1,
                });
                break;
            }
        }
    }
    results
}

/// One corpus search hit (`CorpusSearchHit`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpusSearchMatch {
    pub path: PathBuf,
    pub file_name: String,
    pub position: usize,
    pub span: usize,
    pub line_number: usize,
    pub snippet: String,
}

fn line_number_at_position(text: &HieroglyphicText, pos: usize) -> usize {
    let mut line = 1usize;
    for item in text.top_items.iter().take(pos) {
        if matches!(item, TopItem::LineBreak(_) | TopItem::PageBreak(_)) {
            line += 1;
        }
    }
    line
}

fn snippet_around(text: &HieroglyphicText, m: SearchMatch) -> String {
    let from = m.start_pos.saturating_sub(2);
    let to = (m.end_pos + 3).min(text.top_items.len());
    let slice = HieroglyphicText {
        top_items: text.top_items[from..to].to_vec(),
        ..Default::default()
    };
    let mdc = to_mdc(&slice);
    mdc.chars().take(180).collect()
}

/// Searches `.gly`, `.hie`, `.mdc` (and `.txt` in `RawMdc`/`PlainText`) files under `root` (`CorpusSearch`).
pub fn search_corpus_dir(
    root: &Path,
    query: &str,
    mode: SearchQueryMode,
    db: &dyn SignDatabase,
    max_results: usize,
) -> Result<Vec<CorpusSearchMatch>, String> {
    let needle = query.trim();
    if needle.is_empty() {
        return Ok(Vec::new());
    }
    if !root.is_dir() {
        return Err(format!("Not a directory: {}", root.display()));
    }

    // Validate structured query upfront so invalid wildcard syntax surfaces clearly.
    if matches!(
        mode,
        SearchQueryMode::Quadrat | SearchQueryMode::WildcardExact | SearchQueryMode::WildcardVariants
    ) {
        let empty = HieroglyphicText::default();
        let _ = run_document_search(&empty, &EmbeddedSigns::default(), db, needle, mode)?;
    }

    let mut hits = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut sorted: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        sorted.sort();
        for path in sorted {
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if !matches!(ext.as_str(), "gly" | "hie" | "mdc" | "txt") {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let decoded = decode_gly_bytes(&bytes);
            let file_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();

            if ext == "txt" {
                let needle_lower = needle.to_ascii_lowercase();
                for (idx, line) in decoded.lines().enumerate() {
                    if line.to_ascii_lowercase().contains(&needle_lower) {
                        hits.push(CorpusSearchMatch {
                            path: path.clone(),
                            file_name: file_name.clone(),
                            position: 0,
                            span: 1,
                            line_number: idx + 1,
                            snippet: line.chars().take(180).collect(),
                        });
                        if hits.len() >= max_results {
                            return Ok(hits);
                        }
                    }
                }
                continue;
            }

            let (properties, body) = parse_jsesh_header(&decoded);
            let embedded = embedded_signs_from_map(&properties);
            let Ok(doc) = parse_mdc_structural(body) else {
                // Skip unparseable files in structural mode, or match raw lines in RawMdc/Auto.
                if matches!(mode, SearchQueryMode::RawMdc | SearchQueryMode::Auto) {
                    let needle_lower = needle.to_ascii_lowercase();
                    for (idx, line) in body.lines().enumerate() {
                        if line.to_ascii_lowercase().contains(&needle_lower) {
                            hits.push(CorpusSearchMatch {
                                path: path.clone(),
                                file_name: file_name.clone(),
                                position: 0,
                                span: 1,
                                line_number: idx + 1,
                                snippet: line.chars().take(180).collect(),
                            });
                            if hits.len() >= max_results {
                                return Ok(hits);
                            }
                        }
                    }
                }
                continue;
            };

            let Ok(matches) = run_document_search(&doc, &embedded, db, needle, mode) else {
                continue;
            };
            for m in matches {
                hits.push(CorpusSearchMatch {
                    path: path.clone(),
                    file_name: file_name.clone(),
                    position: m.start_pos,
                    span: m.span(),
                    line_number: line_number_at_position(&doc, m.start_pos),
                    snippet: snippet_around(&doc, m),
                });
                if hits.len() >= max_results {
                    return Ok(hits);
                }
            }
        }
    }
    Ok(hits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embedded_signs::EmbeddedSign;

    fn test_db() -> Box<dyn SignDatabase> {
        crate::signs::create_sign_database().expect("sign-info.json loads")
    }

    fn embedded_fixture() -> EmbeddedSigns {
        EmbeddedSigns {
            max_id: 2,
            signs: vec![
                EmbeddedSign {
                    code: "sign1".to_owned(),
                    variant_of: Some("A5".to_owned()),
                    description: String::new(),
                    svg: String::new(),
                    rendering: String::new(),
                },
                EmbeddedSign {
                    code: "sign2".to_owned(),
                    variant_of: None,
                    description: String::new(),
                    svg: String::new(),
                    rendering: String::new(),
                },
            ],
        }
    }

    #[test]
    fn normalizer_and_extractor_match_java_tools() {
        let mut text = parse_mdc_structural("xpr-r:a!-t").unwrap();
        assert_eq!(extract_hieroglyph_codes(&text, false), vec!["xpr", "r", "a", "t"]);
        assert_eq!(extract_hieroglyph_codes(&text, true), vec!["L1", "D21", "D36", "X1"]);
        assert_eq!(
            extract_hieroglyph_lines(&text, true),
            vec![vec!["L1", "D21", "D36"], vec!["X1"]]
        );
        normalize_hieroglyphic_text(&mut text);
        assert_eq!(extract_hieroglyph_codes(&text, false), vec!["L1", "D21", "D36", "X1"]);
    }

    #[test]
    fn quadrat_search_matches_java_tests() {
        let embedded = EmbeddedSigns::default();
        let text = parse_mdc_structural("i-w-r:a-C1-r-ir:t").unwrap();
        assert_eq!(
            QuadratSearchQuery::parse("D21").unwrap().do_search(&text, &embedded),
            vec![4]
        );

        let no_match = parse_mdc_structural("i-w-r:a-C1-Hr:r-ir:t").unwrap();
        assert!(QuadratSearchQuery::parse("D21")
            .unwrap()
            .do_search(&no_match, &embedded)
            .is_empty());
    }

    #[test]
    fn sign_string_search_matches_java_tests() {
        let embedded = EmbeddedSigns::default();
        let text = parse_mdc_structural("i-w-r:a-C1-r-ir:t").unwrap();
        assert_eq!(
            SignStringSearchQuery::new(["D21"]).do_search(&text, &embedded),
            vec![2, 4]
        );
        assert_eq!(
            SignStringSearchQuery::new(["r"]).do_search(&text, &embedded),
            vec![2, 4]
        );
        assert_eq!(
            SignStringSearchQuery::new(["r", "ir"]).do_search(&text, &embedded),
            vec![4]
        );
        assert!(SignStringSearchQuery::new(["r", "C1"])
            .do_search(&text, &embedded)
            .is_empty());

        let in_quadrat = parse_mdc_structural("i-n:n:n:k:w-m").unwrap();
        assert_eq!(
            SignStringSearchQuery::new(["n", "n", "k"]).do_search(&in_quadrat, &embedded),
            vec![1]
        );

        let long_seq = parse_mdc_structural("i-w-r:a#12-C1-r-ir:t").unwrap();
        assert_eq!(
            SignStringSearchQuery::new(["r", "a", "C1", "r", "ir"])
                .do_search(&long_seq, &embedded),
            vec![2]
        );
    }

    #[test]
    fn wildcard_query_matches_skip_set_and_transitive_variants() {
        let db = test_db();
        let embedded = EmbeddedSigns::default();

        let skip_text = parse_mdc_structural("m-m-n:r-s-g-p").unwrap();
        let q = WildCardQuery::parse("n-QUERYSKIP-g", 0, &*db, VariantLevelForSearch::ExactSearch)
            .unwrap();
        assert!(q.is_correct());
        assert_eq!(q.do_search(&skip_text, &embedded), vec![2]);

        let bounded =
            WildCardQuery::parse("n-QUERYSKIP-g", 1, &*db, VariantLevelForSearch::ExactSearch)
                .unwrap();
        assert!(bounded.do_search(&skip_text, &embedded).is_empty());

        let set_text = parse_mdc_structural("i-C2-m").unwrap();
        let set_q = WildCardQuery::parse(
            "QUERYSETB-C1-C2-QUERYSETE-m",
            0,
            &*db,
            VariantLevelForSearch::ExactSearch,
        )
        .unwrap();
        assert_eq!(set_q.do_search(&set_text, &embedded), vec![1]);

        let unclosed = WildCardQuery::parse(
            "QUERYSETB-C1",
            0,
            &*db,
            VariantLevelForSearch::ExactSearch,
        )
        .unwrap();
        assert!(!unclosed.is_correct());

        // Transitive variants: C1 <-> C2 <-> C268, C1 <-> C1B
        let approx1 = parse_mdc_structural("m-C1B").unwrap();
        assert_eq!(
            WildCardQuery::parse("C1", 0, &*db, VariantLevelForSearch::ExtendedVariants)
                .unwrap()
                .do_search(&approx1, &embedded),
            vec![1]
        );

        let approx2 = parse_mdc_structural("m-C268").unwrap();
        assert_eq!(
            WildCardQuery::parse("C1", 0, &*db, VariantLevelForSearch::ExtendedVariants)
                .unwrap()
                .do_search(&approx2, &embedded),
            vec![1]
        );

        let approx_rev = parse_mdc_structural("m-C1").unwrap();
        assert_eq!(
            WildCardQuery::parse("C268", 0, &*db, VariantLevelForSearch::ExtendedVariants)
                .unwrap()
                .do_search(&approx_rev, &embedded),
            vec![1]
        );
    }

    #[test]
    fn embedded_signs_match_their_gardiner_equivalents() {
        let db = test_db();
        let embedded = embedded_fixture();

        let text = parse_mdc_structural("n-i-sign1-i-A5").unwrap();
        assert_eq!(
            WildCardQuery::parse("i-A5", 0, &*db, VariantLevelForSearch::ExactSearch)
                .unwrap()
                .do_search(&text, &embedded),
            vec![1, 3]
        );

        let text_ext = parse_mdc_structural("n-i-sign1").unwrap();
        assert_eq!(
            WildCardQuery::parse("i-A5", 0, &*db, VariantLevelForSearch::ExtendedVariants)
                .unwrap()
                .do_search(&text_ext, &embedded),
            vec![1]
        );
        assert_eq!(
            SignStringSearchQuery::new(["i", "A5"]).do_search(&text_ext, &embedded),
            vec![1]
        );

        let text_quad = parse_mdc_structural("i-sign1:Z1-A5:Z1").unwrap();
        assert_eq!(
            QuadratSearchQuery::parse("A5:Z1")
                .unwrap()
                .do_search(&text_quad, &embedded),
            vec![1, 2]
        );
        assert_eq!(
            QuadratSearchQuery::parse("sign1:Z1")
                .unwrap()
                .do_search(&text_quad, &embedded),
            vec![1]
        );

        let text_none = parse_mdc_structural("sign2:Z1").unwrap();
        assert!(QuadratSearchQuery::parse("A5:Z1")
            .unwrap()
            .do_search(&text_none, &embedded)
            .is_empty());
    }

    #[test]
    fn plain_text_search_spans_consecutive_latin_chunks() {
        let text = parse_mdc_structural("A1-+lHello+s-+l world+s-G17").unwrap();
        let matches = PlainTextSearchQuery::new("hello world").search_matches(&text);
        assert_eq!(matches, vec![SearchMatch { start_pos: 1, end_pos: 2 }]);
    }

    #[test]
    fn corpus_search_finds_canonical_and_embedded_hits_in_folder() {
        let db = test_db();
        let dir = std::env::temp_dir().join(format!("jsesh_search_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("sample.gly"),
            "++JSesh_Info 2.0 +s\nA1-!\ni-w-r:a\n",
        )
        .unwrap();

        let hits = search_corpus_dir(&dir, "D21", SearchQueryMode::Signs, &*db, 50).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].file_name, "sample.gly");
        assert_eq!(hits[0].line_number, 2);

        let trailing_newline_doc = parse_mdc_structural("A1-G17-Htp:t*p\n").unwrap();
        assert_eq!(
            QuadratSearchQuery::parse("R4:X1*Q3")
                .unwrap()
                .do_search(&trailing_newline_doc, &EmbeddedSigns::default()),
            vec![2]
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
