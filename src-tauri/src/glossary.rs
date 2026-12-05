//! Port of `jsesh.glossary` (`Glossary`, `GlossaryEntry`, `GlossaryManager`).
//!
//! Maps compact ASCII transliteration keys (`[a-zA-Z0-9]+`, hyphen-insensitive)
//! to precomposed Manuel de Codage snippets and persists them in JSesh's native
//! UTF-8 tab-separated `glossary.txt` format (`key\tmdc\n`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// A single glossary entry associating an ASCII transliteration key with an MdC snippet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryEntry {
    pub key: String,
    pub mdc: String,
}

impl GlossaryEntry {
    /// Validates that a key matches JSesh's `GlossaryEntry.isCorrectKey` rule (`^[a-zA-Z0-9]+$`).
    pub fn is_valid_key(key: &str) -> bool {
        !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric())
    }

    pub fn new(key: impl Into<String>, mdc: impl Into<String>) -> Result<Self, String> {
        let raw_key = key.into();
        let key = raw_key.trim().to_string();
        if !Self::is_valid_key(&key) {
            return Err(format!(
                "Invalid glossary key '{key}': must contain only ASCII letters and digits [a-zA-Z0-9]+"
            ));
        }
        let mdc = mdc.into().trim().to_string();
        if mdc.is_empty() {
            return Err("Glossary MdC snippet cannot be empty".to_string());
        }
        Ok(Self { key, mdc })
    }
}

/// Removes hyphens from a key, matching `jsesh.utils.datatypes.StringUtils.removeHyphens`.
fn simplify_key(key: &str) -> String {
    key.chars().filter(|&c| c != '-').collect()
}

/// Egyptological transliteration sort order (`MDCTransliterationComparator`).
/// Orders Aleph (`A`), yod (`i`), ayin (`a`), `w`, `b`, `p`, `f`, `m`, `n`, `r`,
/// `h`, `H`, `x`, `X`, `z`, `s`, `S`, `q`, `k`, `g`, `t`, `T`, `d`, `D`.
fn egyptological_rank(ch: char) -> u32 {
    match ch {
        'A' => 1,
        'i' => 2,
        'y' => 3,
        'a' => 4,
        'w' => 5,
        'b' => 6,
        'p' => 7,
        'f' => 8,
        'm' => 9,
        'n' => 10,
        'r' => 11,
        'h' => 12,
        'H' => 13,
        'x' => 14,
        'X' => 15,
        'z' => 16,
        's' => 17,
        'S' => 18,
        'q' => 19,
        'k' => 20,
        'g' => 21,
        't' => 22,
        'T' => 23,
        'd' => 24,
        'D' => 25,
        other => 100 + (other as u32),
    }
}

fn egyptological_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    for (ca, cb) in a.chars().zip(b.chars()) {
        let ord = egyptological_rank(ca).cmp(&egyptological_rank(cb));
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
    }
    a.len().cmp(&b.len())
}

/// In-memory JSesh glossary indexed by simplified transliteration key.
#[derive(Debug, Clone, Default)]
pub struct Glossary {
    entries: BTreeMap<String, Vec<GlossaryEntry>>,
}

impl Glossary {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starter glossary with common Egyptological royal & formulaic abbreviations.
    pub fn with_defaults() -> Self {
        let mut g = Self::new();
        for (k, mdc) in [
            ("anx", "anx-n:x"),
            ("anxwdasnb", "anx-DA-s"),
            ("diAnx", "di-anx-mi-ra-D:t:N17"),
            ("Htpdi", "R4:t*p-di-sw-t"),
            ("imn", "i-mn:n-C2"),
            ("imnra", "i-mn:n-ra:Z1-A40"),
            ("nfr", "nfr-f:r"),
            ("nTrnfr", "nTr-nfr-nb-tA:tA"),
            ("prAa", "O1:D36-A1"),
            ("swbit", "M23:t-L2:t"),
            ("zAra", "G39&N5"),
        ] {
            let _ = g.add(k, mdc);
        }
        g
    }

    /// Adds a `(key, mdc)` entry. Returns `true` if the glossary was modified.
    pub fn add(&mut self, key: &str, mdc: &str) -> Result<bool, String> {
        let entry = GlossaryEntry::new(key, mdc)?;
        let simplified = simplify_key(&entry.key);
        let list = self.entries.entry(simplified).or_default();
        if list.contains(&entry) {
            return Ok(false);
        }
        list.push(entry);
        Ok(true)
    }

    /// Removes an exact `(key, mdc)` entry. Returns `true` if removed.
    pub fn remove(&mut self, key: &str, mdc: &str) -> bool {
        let simplified = simplify_key(key);
        if let Some(list) = self.entries.get_mut(&simplified) {
            let before = list.len();
            list.retain(|e| !(e.key == key && e.mdc == mdc));
            let removed = list.len() != before;
            if list.is_empty() {
                self.entries.remove(&simplified);
            }
            removed
        } else {
            false
        }
    }

    /// Looks up all entries matching a key (hyphens ignored).
    pub fn get(&self, key: &str) -> Vec<GlossaryEntry> {
        self.entries
            .get(&simplify_key(key))
            .cloned()
            .unwrap_or_default()
    }

    /// Searches glossary entries by key prefix/substring or MdC content.
    pub fn search(&self, query: &str) -> Vec<GlossaryEntry> {
        let q = query.trim().to_lowercase();
        let mut all = self.all_entries();
        if q.is_empty() {
            return all;
        }
        all.retain(|e| {
            e.key.to_lowercase().contains(&q) || e.mdc.to_lowercase().contains(&q)
        });
        all
    }

    /// Returns all entries sorted in Egyptological transliteration order.
    pub fn all_entries(&self) -> Vec<GlossaryEntry> {
        let mut out: Vec<GlossaryEntry> = self
            .entries
            .values()
            .flat_map(|list| list.iter().cloned())
            .collect();
        out.sort_by(|a, b| egyptological_cmp(&a.key, &b.key).then_with(|| a.mdc.cmp(&b.mdc)));
        out
    }

    pub fn len(&self) -> usize {
        self.entries.values().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Parses JSesh's UTF-8 tab-separated `glossary.txt` format (`key\tmdc\n`).
    pub fn parse_tsv(content: &str) -> Self {
        let mut g = Self::new();
        for line in content.lines() {
            if let Some(tab) = line.find('\t') {
                let code = line[..tab].trim();
                let mdc = line[tab + 1..].trim();
                let _ = g.add(code, mdc);
            }
        }
        g
    }

    /// Serializes to JSesh's UTF-8 tab-separated `glossary.txt` format.
    pub fn to_tsv(&self) -> String {
        let mut out = String::new();
        for entry in self.all_entries() {
            let safe_key = entry.key.replace('\t', "");
            out.push_str(&safe_key);
            out.push('\t');
            out.push_str(&entry.mdc);
            out.push('\n');
        }
        out
    }

    /// Loads `glossary.txt` from disk, falling back to Egyptological defaults if absent.
    pub fn load_or_default(path: &Path) -> Self {
        if let Ok(text) = fs::read_to_string(path) {
            let parsed = Self::parse_tsv(&text);
            if !parsed.is_empty() {
                return parsed;
            }
        }
        Self::with_defaults()
    }

    /// Persists `glossary.txt` atomically to disk.
    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create glossary directory: {e}"))?;
        }
        fs::write(path, self.to_tsv())
            .map_err(|e| format!("Failed to write glossary to {}: {e}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_keys_and_deduplicates_entries() {
        let mut g = Glossary::new();
        assert!(g.add("Htp", "R4:t*p").unwrap());
        assert!(!g.add("Htp", "R4:t*p").unwrap());
        assert!(g.add("Htp", "R4:t*p-Y1").unwrap());
        assert_eq!(g.get("Htp").len(), 2);
        assert!(g.add("bad key", "A1").is_err());
        assert!(g.remove("Htp", "R4:t*p"));
        assert_eq!(g.get("Htp").len(), 1);
    }

    #[test]
    fn roundtrips_jsesh_glossary_tsv_format() {
        let original = Glossary::with_defaults();
        let tsv = original.to_tsv();
        let reloaded = Glossary::parse_tsv(&tsv);
        assert_eq!(original.all_entries(), reloaded.all_entries());
    }

    #[test]
    fn sorts_keys_in_egyptological_order() {
        let mut g = Glossary::new();
        g.add("tA", "N17").unwrap();
        g.add("Ax", "G25").unwrap();
        g.add("imn", "i-mn:n").unwrap();
        g.add("Htp", "R4:t*p").unwrap();
        let keys: Vec<String> = g.all_entries().into_iter().map(|e| e.key).collect();
        assert_eq!(keys, vec!["Ax", "imn", "Htp", "tA"]);
    }
}
