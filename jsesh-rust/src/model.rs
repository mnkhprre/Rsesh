/// JSesh Rust Port - Core Model Types
///
/// This module provides the core data types for the JSesh hieroglyphic editor ported to Rust.
/// It mirrors the Java model structure from the original JSesh project, adapted for Rust idioms.

use std::collections::HashMap;
use uuid::Uuid;

// ============================================================
// Model Error Types
// ============================================================

/// Model result type used throughout the library.
pub type ModelResult<T> = std::result::Result<T, ModelError>;

/// Model error types.
#[derive(Debug)]
pub enum ModelError {
    ParserError(String),
    InvalidMdCCode(String),
    ObserverNotFound,
}

// ============================================================
// Sign Database Types
// ============================================================

/// Information about an Egyptian sign.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SignInfo {
    /// The Gardiner code (e.g., "A1")
    pub code: ManuelDeCodage,
    /// The sign name in English
    pub name_en: String,
    /// The sign name in French (if available)
    pub name_fr: Option<String>,
    /// The Unicode code point(s)
    pub unicode: Option<String>,
    /// The sign category/classification
    pub category: SignCategory,
    /// Whether the sign is a determinative, phonetic, etc.
    pub sign_type: SignType,
}

/// The category of an Egyptian sign.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SignCategory {
    /// Determinative sign
    Determinative,
    /// Phonetic sign (uniliteral, biliteral, etc.)
    Phonetic,
    /// Number sign
    Number,
    /// Other sign category
    Other,
}

/// The type of an Egyptian sign.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SignType {
    Uniliteral,
    Biliteral,
    Triliteral,
    Quadriletteral,
    Determinative,
    Number,
}

/// Manuel de Codage sign code.
///
/// The MDC encoding standard used by JSesh for Egyptian hieroglyphs.
/// Examples: "A1", "G17", "F35", etc.
///
/// Corresponds to `ManuelDeCodage` / `GardinerCode` in the Java port.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct ManuelDeCodage {
    /// The code string
    pub code: String,
}

impl ManuelDeCodage {
    /// Create a new ManuelDeCodage from a string
    ///
    /// # Arguments
    /// * `code` - The MDC code string (e.g., "A1", "G17")
    ///
    /// # Returns
    /// * `ModelResult<ManuelDeCodage>` - The sign code or an error
    pub fn parse(code: &str) -> ModelResult<ManuelDeCodage> {
        if code.is_empty() {
            return Err(ModelError::InvalidMdCCode(code.to_string()));
        }
        Ok(ManuelDeCodage {
            code: code.to_string(),
        })
    }

    /// Get the code as a string
    pub fn as_str(&self) -> &str {
        &self.code
    }

    /// Check if the code is valid
    pub fn is_valid(&self) -> bool {
        !self.code.is_empty()
    }
}

/// Text orientation for the document.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TextOrientation {
    Horizontal,
    Vertical,
}

/// Justification mode for document content.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum JustificationMode {
    None,
    Full,
    Interword,
}

/// Text direction for the document.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TextDirection {
    LeftToRight,
    RightToLeft,
}

/// Hieroglyph position information.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum HieroglyphPosition {
    Absolute { x: f32, y: f32 },
    Relative { dx: f32, dy: f32 },
}

/// Hieroglyph sub-type classification.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum HieroglyphSubType {
    Regular,
    Determinative,
    Phonetic,
}

/// A single Egyptian hieroglyph.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Hieroglyph {
    /// Unique identifier
    pub id: uuid::Uuid,
    /// The Gardiner sign code (e.g., "A1", "G17")
    pub sign_code: ManuelDeCodage,
    /// The sign sub-type
    pub sub_type: HieroglyphSubType,
    /// Text orientation
    pub orientation: TextOrientation,
    /// Size scaling factor
    pub size: f32,
    /// Whether the glyph is part of a ligature
    pub in_ligature: bool,
    /// Position in the document
    pub position: HieroglyphPosition,
}

// ============================================================
// Top-Level Item Types
// ============================================================

/// A top-level item in a hieroglyphic document.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TopItem {
    Hieroglyph(Hieroglyph),
    Cadrat(Cadrat),
    Cartouche(Cartouche),
    Zone(Zone),
    AbsoluteTab(AbsoluteTab),
    Tab(Option<TabStop>),
    HRule,
    LineBreak,
    RunningAnnotation(RunningAnnotation),
    ComplexLigature(ComplexLigature),
    Other,
}

/// Properties of a complex ligature.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ComplexLigatureProperties {
    /// Text orientation
    pub orientation: TextOrientation,
    /// Spacing factor
    pub spacing: f32,
    /// Whether the ligature is composite (multiple signs)
    pub is_composite: bool,
}

/// A complex ligature of multiple signs.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ComplexLigature {
    /// Unique identifier
    pub id: uuid::Uuid,
    /// The individual sign codes
    pub signs: Vec<String>,
    /// The resulting code representation
    pub result_code: ManuelDeCodage,
    /// Properties of the ligature
    pub properties: ComplexLigatureProperties,
}

/// A cadrat (filling block).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Cadrat {
    /// Unique identifier
    pub id: uuid::Uuid,
    /// Size of the cadrat
    pub size: f32,
}

/// A cartouche (oval frame) containing hieroglyphs.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Cartouche {
    /// Unique identifier
    pub id: uuid::Uuid,
    /// The text inside the cartouche
    pub text: HieroglyphicText,
    /// Text orientation
    pub orientation: TextOrientation,
    /// Optional decoration
    pub decoration: Option<String>,
}

/// A zone with its own layout area.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Zone {
    /// Unique identifier
    pub id: uuid::Uuid,
    /// Name of the zone
    pub name: String,
    /// Text orientation
    pub orientation: TextOrientation,
    /// Content of the zone
    pub content: ZoneContent,
    /// Zone properties
    pub properties: ZoneProperties,
}

/// Zone content containing items.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ZoneContent {
    /// Items within the zone
    pub items: Vec<TopItem>,
}

/// Zone properties.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ZoneProperties {
    /// Tab stops
    pub tab_stops: Vec<TabStop>,
    /// Line break configuration
    pub line_break: Option<LineBreak>,
}

/// A tab stop in a zone.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TabStop {
    /// Position of the tab stop
    pub position: u32,
    /// Alignment
    pub alignment: TabAlignment,
}

/// Tab alignment.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TabAlignment {
    Left,
    Center,
    Right,
}

/// A running annotation (haplography or lacuna).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RunningAnnotation {
    /// Unique identifier
    pub id: uuid::Uuid,
    /// The annotation text
    pub text: String,
    /// Kind of annotation
    pub annotation_kind: RunningAnnotationKind,
    /// Position type
    pub position: AnnotationPosition,
}

/// Kind of running annotation.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum RunningAnnotationKind {
    Haplography,
    Lacuna,
    Other,
}

/// Annotation position type.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum AnnotationPosition {
    Full,
    Partial,
}

// ============================================================
// Convenience Functions for Sign Database
// ============================================================

/// In-memory sign database implementation
pub struct InMemorySignDatabase {
    /// Signs indexed by MDC code
    sign_by_code: HashMap<ManuelDeCodage, SignInfo>,
    /// Signs indexed by lowercase name
    sign_by_name: HashMap<String, SignInfo>,
    /// All known signs
    all_signs: Vec<SignInfo>,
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
            let mdc_code = ManuelDeCodage::parse(&code).unwrap();
            let sign_info = SignInfo {
                code: mdc_code,
                name_en,
                name_fr: Some(name_fr),
                unicode,
                category: match category.as_str() {
                    "Determinative" => SignCategory::Determinative,
                    "Phonetic" => SignCategory::Phonetic,
                    "Number" => SignCategory::Number,
                    _ => SignCategory::Other,
                },
                sign_type: match sign_type.as_str() {
                    "Determinative" => SignType::Determinative,
                    "Biliteral" => SignType::Biliteral,
                    "Uniliteral" => SignType::Uniliteral,
                    _ => SignType::Determinative,
                },
            };

            self.sign_by_code.insert(sign_info.code.clone(), sign_info.clone());
            self.sign_by_name.insert(name_en.to_lowercase(), sign_info.clone());
            self.all_signs.push(sign_info);
        }
    }
}

impl SignDatabase for InMemorySignDatabase {
    fn get_sign_by_code(&self, code: &ManuelDeCodage) -> ModelResult<SignInfo> {
        self.sign_by_code.get(code)
            .cloned()
            .ok_or_else(|| ModelError::ParserError(format!("Sign code not found: {}", code.as_str())))
    }

    fn get_sign_by_name(&self, name: &str) -> ModelResult<SignInfo> {
        self.sign_by_name.get(&name.to_lowercase())
            .cloned()
            .ok_or_else(|| ModelError::ParserError(format!("Sign name not found: {}", name)))
    }

    fn list_signs(&self) -> ModelResult<Vec<SignInfo>> {
        Ok(self.all_signs.clone())
    }

    fn search_signs(&self, pattern: &str) -> ModelResult<Vec<SignInfo>> {
        let pattern_lower = pattern.to_lowercase();
        let results: Vec<SignInfo> = self.all_signs.iter()
            .filter(|sig| {
                let category_str = match &sig.category {
                    SignCategory::Determinative => "determinative",
                    SignCategory::Phonetic => "phonetic",
                    SignCategory::Number => "number",
                    SignCategory::Other => "other",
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
pub fn create_sign_database() -> ModelResult<Box<dyn SignDatabase>> {
    let mut db = InMemorySignDatabase::new();
    db.load_sample_data();
    Ok(Box::new(db))
}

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
}

// ============================================================
// Convenience Functions
// ============================================================

/// Parse an MDC string into a HieroglyphicText model.
///
/// # Arguments
/// * `mdc` - The MDC string to parse
///
/// # Returns
/// * `ModelResult<HieroglyphicText>` - The parsed document model
pub fn parse_mdc(mdc: &str) -> ModelResult<HieroglyphicText> {
    use crate::parser::MdcParser;
    let mut parser = MdcParser::new(mdc);
    parser.parse_mdc()
}