//! Parallel Manuel de Codage corpus and folder search engine (`jseshSearch` port).
//!
//! Uses `rayon` to scan directories of `.gly` documents concurrently, matching
//! either:
//! 1. **Hieroglyphic Sign-Sequence Queries** (e.g. `i-mn-n`, `G5-?-A1`, `nTr-nfr`):
//!    normalizes both query and document signs to canonical Gardiner codes via
//!    `GlyphIndexProvider` (with optional Gardiner variant expansion via `SignDatabase`)
//!    and supports `?` / `_` single-sign wildcards.
//! 2. **Raw MdC / Text Substring Queries** as fallback for bibliographic or
//!    commentary text searches.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::glyphs::{GlyphIndexProvider, SignDatabase};
use crate::mdc::document::parse_gly_document;
use crate::mdcreader::parse_mdc_model;
use crate::model::{
    BasicItem, Cadrat, HBox, Hieroglyph, HieroglyphicText, HorizontalListElement, InnerGroup,
    TopItemBody,
};
use crate::writer::to_mdc;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CorpusSearchOptions {
    /// Query string (MdC sign sequence such as `i-mn:n`, `nTr-nfr`, `G5-?-A1`, or text).
    pub query: String,
    /// Match Gardiner variants (e.g., `A1A`, `A1B` when searching `A1`).
    #[serde(default)]
    pub match_variants: bool,
    /// Maximum number of hit items to return across all files.
    #[serde(default = "default_max_results")]
    pub max_results: usize,
}

fn default_max_results() -> usize {
    120
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub file: String,
    pub path: String,
    /// 1-based line number within the document.
    pub line_number: usize,
    /// Index of the first matched top-level quadrat/item in the document.
    pub item_index: usize,
    /// Matched MdC fragment (ready for `<jsesh-text>` preview).
    pub matched_mdc: String,
    /// Surrounding MdC context (up to 2 items before and after).
    pub context_mdc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CorpusSearchResponse {
    pub query: String,
    pub canonical_query: Vec<String>,
    pub files_scanned: usize,
    pub total_hits: usize,
    pub hits: Vec<SearchHit>,
}

/// Tokenizes a user search query into canonical sign tokens or wildcards (`?` / `_`).
#[derive(Debug, Clone)]
enum QueryToken {
    Wildcard,
    SignSet(HashSet<String>),
}

fn build_query_tokens(
    query: &str,
    provider: Option<&GlyphIndexProvider>,
    sign_db: Option<&SignDatabase>,
    match_variants: bool,
) -> (Vec<QueryToken>, Vec<String>) {
    let mut tokens = Vec::new();
    let mut labels = Vec::new();
    for raw in query
        .split(|c: char| matches!(c, '-' | ':' | '*' | '&' | ' ' | '\t' | '\n' | '!'))
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if raw == "?" || raw == "_" || raw == "ANY" {
            tokens.push(QueryToken::Wildcard);
            labels.push("?".to_string());
            continue;
        }
        let base = raw
            .split(|c| matches!(c, '\\' | '#' | '^'))
            .next()
            .unwrap_or(raw);
        if base.is_empty() {
            continue;
        }
        let canon = provider
            .map(|p| p.canonical_code(base))
            .unwrap_or_else(|| base.to_string());
        let mut accepted = HashSet::new();
        accepted.insert(canon.clone());
        accepted.insert(base.to_string());

        if match_variants {
            if let Some(db) = sign_db {
                for v in db.get_variants(&canon) {
                    accepted.insert(v.code);
                }
                for s in db.get_suitable_signs_for_code(&canon) {
                    accepted.insert(s);
                }
            }
        }
        labels.push(canon);
        tokens.push(QueryToken::SignSet(accepted));
    }
    (tokens, labels)
}

#[derive(Debug, Clone)]
struct IndexedSign {
    canonical_code: String,
    top_item_index: usize,
    line_number: usize,
}

fn collect_hieroglyphs_from_cadrat(
    cadrat: &Cadrat,
    top_idx: usize,
    line_no: usize,
    provider: Option<&GlyphIndexProvider>,
    out: &mut Vec<IndexedSign>,
) {
    for hbox in &cadrat.h_boxes {
        collect_hieroglyphs_from_hbox(hbox, top_idx, line_no, provider, out);
    }
}

fn collect_hieroglyphs_from_hbox(
    hbox: &HBox,
    top_idx: usize,
    line_no: usize,
    provider: Option<&GlyphIndexProvider>,
    out: &mut Vec<IndexedSign>,
) {
    for elem in &hbox.elements {
        match elem {
            HorizontalListElement::Inner(inner) => {
                collect_hieroglyphs_from_inner(inner, top_idx, line_no, provider, out);
            }
            HorizontalListElement::ComplexLigature {
                before_group,
                hieroglyph,
                after_group,
            } => {
                if let Some(before) = before_group {
                    collect_hieroglyphs_from_inner(before, top_idx, line_no, provider, out);
                }
                push_hieroglyph(hieroglyph, top_idx, line_no, provider, out);
                if let Some(after) = after_group {
                    collect_hieroglyphs_from_inner(after, top_idx, line_no, provider, out);
                }
            }
        }
    }
}

fn collect_hieroglyphs_from_basic_items(
    items: &[BasicItem],
    top_idx: usize,
    line_no: usize,
    provider: Option<&GlyphIndexProvider>,
    out: &mut Vec<IndexedSign>,
) {
    for item in items {
        if let BasicItem::Cadrat(c) = item {
            collect_hieroglyphs_from_cadrat(c, top_idx, line_no, provider, out);
        }
    }
}

fn collect_hieroglyphs_from_inner(
    inner: &InnerGroup,
    top_idx: usize,
    line_no: usize,
    provider: Option<&GlyphIndexProvider>,
    out: &mut Vec<IndexedSign>,
) {
    match inner {
        InnerGroup::Hieroglyph(h) => push_hieroglyph(h, top_idx, line_no, provider, out),
        InnerGroup::Ligature { hieroglyphs } | InnerGroup::AbsoluteGroup { hieroglyphs } => {
            for h in hieroglyphs {
                push_hieroglyph(h, top_idx, line_no, provider, out);
            }
        }
        InnerGroup::Overwrite { first, second } => {
            push_hieroglyph(first, top_idx, line_no, provider, out);
            push_hieroglyph(second, top_idx, line_no, provider, out);
        }
        InnerGroup::SubCadrat { items } | InnerGroup::Philology { items, .. } => {
            collect_hieroglyphs_from_basic_items(items, top_idx, line_no, provider, out);
        }
        InnerGroup::Cartouche(cart) => {
            collect_hieroglyphs_from_basic_items(&cart.items, top_idx, line_no, provider, out);
        }
        InnerGroup::Insert(ins) => {
            collect_hieroglyphs_from_basic_items(&ins.first, top_idx, line_no, provider, out);
            collect_hieroglyphs_from_basic_items(&ins.second, top_idx, line_no, provider, out);
        }
        InnerGroup::Stack(st) => {
            collect_hieroglyphs_from_basic_items(&st.first, top_idx, line_no, provider, out);
            collect_hieroglyphs_from_basic_items(&st.second, top_idx, line_no, provider, out);
        }
        InnerGroup::Kerning(_) => {}
    }
}

fn push_hieroglyph(
    h: &Hieroglyph,
    top_idx: usize,
    line_no: usize,
    provider: Option<&GlyphIndexProvider>,
    out: &mut Vec<IndexedSign>,
) {
    let code = h.code.trim();
    if code.is_empty()
        || matches!(code, "." | ".." | "//" | "h/" | "v/" | "/" | "o" | "O")
    {
        return;
    }
    let canonical = provider
        .map(|p| p.canonical_code(code))
        .unwrap_or_else(|| code.to_string());
    out.push(IndexedSign {
        canonical_code: canonical,
        top_item_index: top_idx,
        line_number: line_no,
    });
}

fn extract_indexed_signs(
    text: &HieroglyphicText,
    provider: Option<&GlyphIndexProvider>,
) -> Vec<IndexedSign> {
    let mut signs = Vec::new();
    let mut line_no = 1usize;
    for (idx, item) in text.items.iter().enumerate() {
        match &item.body {
            TopItemBody::LineBreak { .. } | TopItemBody::PageBreak { .. } => line_no += 1,
            TopItemBody::Basic(BasicItem::Cadrat(c)) => {
                collect_hieroglyphs_from_cadrat(c, idx, line_no, provider, &mut signs);
            }
            TopItemBody::Zone { items, .. } => {
                for child in items {
                    if let TopItemBody::Basic(BasicItem::Cadrat(c)) = &child.body {
                        collect_hieroglyphs_from_cadrat(c, idx, line_no, provider, &mut signs);
                    }
                }
            }
            _ => {}
        }
    }
    signs
}

fn slice_mdc(text: &HieroglyphicText, start: usize, end_inclusive: usize) -> String {
    let s = start.min(text.items.len());
    let e = (end_inclusive + 1).min(text.items.len());
    let sub = HieroglyphicText {
        items: text.items[s..e].to_vec(),
    };
    to_mdc(&sub)
}

/// Searches a single `.gly` document for hieroglyphic sign sequences (with raw fallback).
pub fn search_gly_content(
    file_name: &str,
    path_str: &str,
    raw_content: &str,
    tokens: &[QueryToken],
    raw_query_lower: &str,
    provider: Option<&GlyphIndexProvider>,
) -> Vec<SearchHit> {
    let doc = parse_gly_document(raw_content);
    let mut hits = Vec::new();

    if tokens.is_empty() {
        return hits;
    }

    if let Ok(model) = parse_mdc_model(&doc.mdc) {
        let signs = extract_indexed_signs(&model, provider);
        if signs.len() >= tokens.len() {
            let mut i = 0;
            while i + tokens.len() <= signs.len() {
                let matched = tokens.iter().enumerate().all(|(offset, tok)| match tok {
                    QueryToken::Wildcard => true,
                    QueryToken::SignSet(set) => set.contains(&signs[i + offset].canonical_code),
                });
                if matched {
                    let first_top = signs[i].top_item_index;
                    let last_top = signs[i + tokens.len() - 1].top_item_index;
                    let ctx_start = first_top.saturating_sub(2);
                    let ctx_end = (last_top + 2).min(model.items.len().saturating_sub(1));
                    hits.push(SearchHit {
                        file: file_name.to_string(),
                        path: path_str.to_string(),
                        line_number: signs[i].line_number,
                        item_index: first_top,
                        matched_mdc: slice_mdc(&model, first_top, last_top),
                        context_mdc: slice_mdc(&model, ctx_start, ctx_end),
                    });
                    i += tokens.len();
                } else {
                    i += 1;
                }
            }
        }
    }

    if hits.is_empty() && raw_query_lower.len() >= 2 {
        for (idx, line) in doc.mdc.lines().enumerate() {
            if line.to_lowercase().contains(raw_query_lower) {
                let trimmed = line.trim();
                let snippet: String = trimmed.chars().take(160).collect();
                hits.push(SearchHit {
                    file: file_name.to_string(),
                    path: path_str.to_string(),
                    line_number: idx + 1,
                    item_index: 0,
                    matched_mdc: snippet.clone(),
                    context_mdc: snippet,
                });
                if hits.len() >= 5 {
                    break;
                }
            }
        }
    }

    hits
}

fn collect_gly_paths(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                collect_gly_paths(&p, out);
            } else if p.is_file()
                && p.extension()
                    .and_then(|s| s.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("gly"))
                    .unwrap_or(false)
            {
                out.push(p);
            }
        }
    }
}

/// Scans all `.gly` files under `root_dir` concurrently with `rayon`.
pub fn search_directory(
    root_dir: &Path,
    options: &CorpusSearchOptions,
    provider: Option<&GlyphIndexProvider>,
    sign_db: Option<&SignDatabase>,
) -> CorpusSearchResponse {
    let (tokens, canonical_query) =
        build_query_tokens(&options.query, provider, sign_db, options.match_variants);
    let raw_query_lower = options.query.trim().to_lowercase();

    let mut files = Vec::new();
    collect_gly_paths(root_dir, &mut files);
    files.sort();
    let files_scanned = files.len();

    let mut all_hits: Vec<SearchHit> = files
        .par_iter()
        .flat_map(|path| {
            let content = match fs::read_to_string(path) {
                Ok(c) => c,
                Err(_) => return Vec::new(),
            };
            let file_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("unknown.gly");
            let path_str = path.to_string_lossy().to_string();
            search_gly_content(
                file_name,
                &path_str,
                &content,
                &tokens,
                &raw_query_lower,
                provider,
            )
        })
        .collect();

    all_hits.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then_with(|| a.line_number.cmp(&b.line_number))
            .then_with(|| a.item_index.cmp(&b.item_index))
    });

    let total_hits = all_hits.len();
    let max_results = options.max_results.max(1);
    if all_hits.len() > max_results {
        all_hits.truncate(max_results);
    }

    CorpusSearchResponse {
        query: options.query.clone(),
        canonical_query,
        files_scanned,
        total_hits,
        hits: all_hits,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_hieroglyphic_sequence_and_wildcards() {
        let mdc = "++JSesh_Info 1.0 +s\n|1-i-mn:n-Htp:t*p-!-nTr-nfr-nb-tA:N17-!";
        let (tokens, _) = build_query_tokens("i-mn-n", None, None, false);
        let hits = search_gly_content("test.gly", "/test.gly", mdc, &tokens, "i-mn-n", None);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].line_number, 1);

        let (wild, _) = build_query_tokens("nTr-?-nb", None, None, false);
        let wild_hits = search_gly_content("test.gly", "/test.gly", mdc, &wild, "nTr-?-nb", None);
        assert_eq!(wild_hits.len(), 1);
        assert_eq!(wild_hits[0].line_number, 2);
    }
}
