use crate::model::*;

/// SignDatabase trait
pub trait SignDatabase: Send + Sync {
    /// Get sign information by Gardiner code (e.g., "A1", "G17")
    fn get_sign_by_code(&self, code: &ManuelDeCodage) -> ModelResult<SignInfo>;

    /// Get sign information by name (e.g., "vulture", "owl")
    fn get_sign_by_name(&self, name: &str) -> ModelResult<SignInfo>;

    /// List all available signs (limited set for performance)
    fn list_signs(&self) -> ModelResult<Vec<SignInfo>>;

    /// Search signs by pattern in code or name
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
}

/// In-memory sign database implementation
#[derive(Debug)]
pub struct InMemorySignDatabase {
    /// Signs indexed by MDC code
    sign_by_code: std::collections::HashMap<ManuelDeCodage, SignInfo>,
    /// Signs indexed by lowercase name
    sign_by_name: std::collections::HashMap<String, SignInfo>,
    /// All known signs
    all_signs: Vec<SignInfo>,
    /// Sign families `(letter, name)`, from `sign-info.json`.
    families: Vec<(String, String)>,
    /// Embedded signs stored in the document header (`embedded-signs`).
    embedded: crate::embedded_signs::EmbeddedSigns,
}

impl InMemorySignDatabase {
    /// Create a new empty sign database
    pub fn new() -> Self {
        InMemorySignDatabase {
            sign_by_code: std::collections::HashMap::new(),
            sign_by_name: std::collections::HashMap::new(),
            all_signs: Vec::new(),
            families: Vec::new(),
            embedded: crate::embedded_signs::EmbeddedSigns::default(),
        }
    }

    /// Insert one sign, indexing it by code and lowercase name.
    pub fn insert_sign(&mut self, sign_info: SignInfo) {
        self.sign_by_code
            .insert(sign_info.code.clone(), sign_info.clone());
        self.sign_by_name
            .insert(sign_info.name_en.to_lowercase(), sign_info.clone());
        self.all_signs.push(sign_info);
    }

    /// Build a database from `sign-info.json`
    /// (`{format, families, signs:[{c,b,v,t,var,d}], …}`).
    ///
    /// Mapping (`name_en`/`unicode`/`category` are **not** invented; see
    /// [`SignInfoJson`]): `code=c`, `name_en=t[0]|c`, `name_fr=None`,
    /// `unicode=None`, `category=Other`, `sign_type=Determinative`,
    /// unknown fields ignored. Use [`insert_sign`] to add fully-specified
    /// [`SignInfo`] entries.
    pub fn from_sign_info_json(json: &str) -> ModelResult<Self> {
        let doc: SignInfoDoc =
            serde_json::from_str(json).map_err(|e| ModelError::ParserError(e.to_string()))?;
        let mut db = Self::new();
        db.families = doc.families;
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
        Some(SignInfo {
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
        })
    }

    /// The embedded signs of this database.
    pub fn embedded_signs(&self) -> &crate::embedded_signs::EmbeddedSigns {
        &self.embedded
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
        Ok(self.all_signs.clone())
    }

    fn list_sign_families(&self) -> ModelResult<Vec<(String, String)>> {
        Ok(self.families.clone())
    }

    fn search_signs(&self, pattern: &str) -> ModelResult<Vec<SignInfo>> {
        let pattern_lower = pattern.to_lowercase();
        let results: Vec<SignInfo> = self
            .all_signs
            .iter()
            .filter(|sig| {
                let category_str = match &sig.category {
                    SignCategory::Determinative => "determinative",
                    SignCategory::Phonetic => "phonetic",
                    SignCategory::Number => "number",
                    SignCategory::Other => "other",
                };
                sig.name_en.to_lowercase().contains(&pattern_lower)
                    || sig.code.as_str().contains(&pattern_lower)
                    || category_str.contains(&pattern_lower)
            })
            .cloned()
            .collect();
        Ok(results)
    }
}

/// Convenience function to create a sign database instance
pub fn create_sign_database() -> ModelResult<Box<dyn SignDatabase>> {
    let db = InMemorySignDatabase::from_sign_info_json(include_str!(
        "../public/glyphs-data/sign-info.json"
    ))?;
    Ok(Box::new(db))
}

/// One entry in `sign-info.json` (`@jsesh/glyphs` exported sign data).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct SignInfoJson {
    /// Gardiner code (`c`).
    #[serde(default)]
    pub c: String,
    /// family id (`b`).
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
    /// description (`d`).
    #[serde(default)]
    pub d: String,
}

impl SignInfoJson {
    fn into_sign_info(self) -> SignInfo {
        let name_en = self.t.first().cloned().unwrap_or_else(|| self.c.clone());
        SignInfo {
            code: ManuelDeCodage::parse(&self.c).unwrap_or_else(|_| ManuelDeCodage {
                code: self.c.clone(),
            }),
            name_en,
            name_fr: None,
            unicode: None,
            category: SignCategory::Other,
            sign_type: SignType::Determinative,
        }
    }
}

/// `sign-info.json` document shape; unknown fields are ignored.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct SignInfoDoc {
    #[serde(default)]
    pub format: i32,
    #[serde(default)]
    pub families: Vec<(String, String)>,
    #[serde(default)]
    pub signs: Vec<SignInfoJson>,
}
