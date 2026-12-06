//! User glossary entries: transliteration keys associated with MdC texts.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlossaryEntry {
    pub key: String,
    pub mdc: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Glossary {
    entries: Vec<GlossaryEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlossaryError {
    InvalidKey,
}

impl std::fmt::Display for GlossaryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidKey => write!(
                f,
                "Glossary keys must contain only ASCII letters and digits"
            ),
        }
    }
}

impl std::error::Error for GlossaryError {}

impl Glossary {
    pub fn entries(&self) -> &[GlossaryEntry] {
        &self.entries
    }

    pub fn add(&mut self, key: &str, mdc: &str) -> Result<bool, GlossaryError> {
        if key.is_empty() || !key.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            return Err(GlossaryError::InvalidKey);
        }
        let entry = GlossaryEntry {
            key: key.to_string(),
            mdc: mdc.to_string(),
        };
        if self.entries.contains(&entry) {
            return Ok(false);
        }
        self.entries.push(entry);
        self.entries.sort_by(|left, right| {
            left.key
                .to_ascii_lowercase()
                .cmp(&right.key.to_ascii_lowercase())
        });
        Ok(true)
    }

    pub fn remove(&mut self, key: &str, mdc: &str) -> bool {
        let Some(index) = self
            .entries
            .iter()
            .position(|entry| entry.key == key && entry.mdc == mdc)
        else {
            return false;
        };
        self.entries.remove(index);
        true
    }

    /// Reads the UTF-8 `key<TAB>MdC` format used by JSesh's glossary file.
    pub fn from_tsv(source: &str) -> Result<Self, GlossaryError> {
        let mut glossary = Self::default();
        for line in source.lines() {
            let Some((key, mdc)) = line.split_once('\t') else {
                continue;
            };
            glossary.add(key.trim(), mdc.trim())?;
        }
        Ok(glossary)
    }

    /// Writes the UTF-8 `key<TAB>MdC` format used by JSesh's glossary file.
    pub fn to_tsv(&self) -> String {
        let mut result = String::new();
        for entry in &self.entries {
            result.push_str(&entry.key);
            result.push('\t');
            result.push_str(&entry.mdc);
            result.push('\n');
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_keys_and_keeps_distinct_entries_with_the_same_key() {
        let mut glossary = Glossary::default();
        assert!(glossary.add("nfr", "F35").unwrap());
        assert!(!glossary.add("nfr", "F35").unwrap());
        assert!(glossary.add("nfr", "F35-G17").unwrap());
        assert!(glossary.add("anx2", "S34").unwrap());
        assert_eq!(glossary.entries().len(), 3);
        assert_eq!(glossary.add("n-fr", "F35"), Err(GlossaryError::InvalidKey));
        assert_eq!(glossary.add("é", "F35"), Err(GlossaryError::InvalidKey));
    }

    #[test]
    fn reads_and_writes_jsesh_tsv_entries() {
        let glossary = Glossary::from_tsv(" nfr \t F35 \ninvalid\nnfr\tF35-G17\n").unwrap();
        assert_eq!(glossary.entries().len(), 2);
        assert_eq!(glossary.to_tsv(), "nfr\tF35\nnfr\tF35-G17\n");
        assert!(Glossary::from_tsv("bad key\tA1").is_err());
    }

    #[test]
    fn removes_only_the_matching_entry() {
        let mut glossary = Glossary::default();
        glossary.add("nfr", "F35").unwrap();
        glossary.add("nfr", "G17").unwrap();
        assert!(glossary.remove("nfr", "F35"));
        assert!(!glossary.remove("nfr", "F35"));
        assert_eq!(glossary.entries()[0].mdc, "G17");
    }
}
