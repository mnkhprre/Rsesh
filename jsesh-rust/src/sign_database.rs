/// Sign Database Abstraction
///
/// Corresponds to `jsesh.glyphs.signdata.HieroglyphDatabase` in the Java port.
/// Provides querying capabilities for the ~6500 Egyptian sign inventory.
use std::collections::HashMap;

/// SignDatabase trait
pub trait SignDatabase: Send + Sync {
    /// Get sign information by Gardiner code (e.g., "A1", "G17")
    fn get_sign_by_code(&self, code: &crate::model::ManuelDeCodage) -> crate::model::ModelResult<crate::model::SignInfo>;

    /// Get sign information by name (e.g., "vulture", "owl")
    fn get_sign_by_name(&self, name: &str) -> crate::model::ModelResult<crate::model::SignInfo>;

    /// List all available signs (limited set for performance)
    fn list_signs(&self) -> crate::model::ModelResult<Vec<crate::model::SignInfo>>;

    /// Search signs by pattern in code or name
    fn search_signs(&self, pattern: &str) -> crate::model::ModelResult<Vec<crate::model::SignInfo>>;
}

/// In-memory sign database implementation
#[derive(Debug)]
pub struct InMemorySignDatabase {
    /// Signs indexed by MDC code
    sign_by_code: HashMap<crate::model::ManuelDeCodage, crate::model::SignInfo>,
    /// Signs indexed by lowercase name
    sign_by_name: HashMap<String, crate::model::SignInfo>,
    /// All known signs
    all_signs: Vec<crate::model::SignInfo>,
}

impl InMemorySignDatabase {
    /// Create a new empty sign database
    pub fn new() -> Self {
        InMemorySignDatabase {
            sign_by_code: HashMap::new(),
            sign_by_name: HashMap::new(),
            all_signs: Vec::new(),
        }
    }

    /// Load sign data from a simplified format
    ///
    /// In production, this would load from XML/CSV files.
    /// For now, populates with a few example signs.
    pub fn load_sample_data(&mut self) {
        // Example signs from the JSesh sign base
        let signs: Vec<(String, String, String, String, String, String)> = vec![
            // code, name_en, name_fr, unicode, category, sign_type
            ("A1".to_string(), "vulture".to_string(), "hieracitherium".to_string(), "U+13000".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("A2".to_string(), "ibis".to_string(), "ibis".to_string(), "U+13021".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("G17".to_string(), "window-bolt".to_string(), "window-bolt".to_string(), "U+132E0".to_string(), "Phonetic".to_string(), "Biliteral".to_string()),
            ("F35".to_string(), "bee".to_string(), "bee".to_string(), "U+132F5".to_string(), "Phonetic".to_string(), "Uniliteral".to_string()),
            ("D21".to_string(), "jar".to_string(), "jar".to_string(), "U+13341".to_string(), "Number".to_string(), "Number".to_string()),
        ];

        for (code, name_en, name_fr, unicode, category, sign_type) in signs {
            let mdc_code = crate::model::ManuelDeCodage::parse(&code).unwrap();
            let sign_info = crate::model::SignInfo {
                code: mdc_code,
                name_en,
                name_fr: Some(name_fr),
                unicode,
                category: match category.as_str() {
                    "Determinative" => crate::model::SignCategory::Determinative,
                    "Phonetic" => crate::model::SignCategory::Phonetic,
                    "Number" => crate::model::SignCategory::Number,
                    _ => crate::model::SignCategory::Other,
                },
                sign_type: match sign_type.as_str() {
                    "Determinative" => crate::model::SignType::Determinative,
                    "Biliteral" => crate::model::SignType::Biliteral,
                    "Uniliteral" => crate::model::SignType::Uniliteral,
                    _ => crate::model::SignType::Determinative,
                },
            };

            self.sign_by_code.insert(sign_info.code.clone(), sign_info.clone());
            self.sign_by_name.insert(name_en.to_lowercase(), sign_info.clone());
            self.all_signs.push(sign_info);
        }
    }
}

impl SignDatabase for InMemorySignDatabase {
    fn get_sign_by_code(&self, code: &crate::model::ManuelDeCodage) -> crate::model::ModelResult<crate::model::SignInfo> {
        self.sign_by_code.get(code)
            .cloned()
            .ok_or_else(|| crate::model::ModelError::ParserError(format!("Sign code not found: {}", code.as_str())))
    }

    fn get_sign_by_name(&self, name: &str) -> crate::model::ModelResult<crate::model::SignInfo> {
        self.sign_by_name.get(&name.to_lowercase())
            .cloned()
            .ok_or_else(|| crate::model::ModelError::ParserError(format!("Sign name not found: {}", name)))
    }

    fn list_signs(&self) -> crate::model::ModelResult<Vec<crate::model::SignInfo>> {
        Ok(self.all_signs.clone())
    }

    fn search_signs(&self, pattern: &str) -> crate::model::ModelResult<Vec<crate::model::SignInfo>> {
        let pattern_lower = pattern.to_lowercase();
        let results: Vec<crate::model::SignInfo> = self.all_signs.iter()
            .filter(|sig| {
                let category_str = match &sig.category {
                    crate::model::SignCategory::Determinative => "determinative",
                    crate::model::SignCategory::Phonetic => "phonetic",
                    crate::model::SignCategory::Number => "number",
                    crate::model::SignCategory::Other => "other",
                };
                sig.name_en.to_lowercase().contains(&pattern_lower) ||
                    sig.code.as_str().contains(&pattern_lower) ||
                    category_str.contains(&pattern_lower)
            })
            .cloned()
            .collect();
        Ok(results)
    }
}

/// Convenience function to create a sign database instance
pub fn create_sign_database() -> crate::model::ModelResult<Box<dyn SignDatabase>> {
    let mut db = InMemorySignDatabase::new();
    db.load_sample_data();
    Ok(Box::new(db))
}