/// JSesh Rust Port - Core Model Module
///
/// This module provides the core data types for the JSesh hieroglyphic editor ported to Rust.
/// It mirrors the Java model structure from the original JSesh project, adapted for Rust idioms.

pub mod model;
pub mod parser;
pub mod sign_database;
pub mod operations;

// ============================================================
// Model Types (re-exported from model module)
// ============================================================

/// Egyptian hieroglyphic text document
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HieroglyphicText {
    pub top_items: Vec<crate::model::TopItem>,
    pub metadata: crate::model::ModelMetadata,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ModelMetadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub creation_date: Option<String>,
    pub commentary: Option<String>,
}

// ============================================================
// Convenience Functions
// ============================================================

/// Convenience function to create a basic empty document
pub fn create_empty_document() -> HieroglyphicText {
    HieroglyphicText {
        top_items: Vec::new(),
        metadata: ModelMetadata {
            title: None,
            author: None,
            creation_date: None,
            commentary: None,
        },
    }
}

/// Convenience function to parse an MDC string into a HieroglyphicText model
pub fn parse_mdc(mdc: &str) -> crate::model::ModelResult<HieroglyphicText> {
    use crate::parser::MdcParser;
    let mut parser = MdcParser::new(mdc);
    parser.parse_mdc()
}

/// Convenience function to create a simple hierarch glyph
pub fn create_hieroglyph(code: &str) -> crate::model::ModelResult<crate::model::Hieroglyph> {
    let mdc = crate::model::ManuelDeCodage::parse(code)?;
    Ok(crate::model::Hieroglyph {
        id: uuid::Uuid::new_v4(),
        sign_code: mdc,
        sub_type: crate::model::HieroglyphSubType::Regular,
        orientation: crate::model::TextOrientation::Horizontal,
        size: 1.0,
        in_ligature: false,
        position: crate::model::HieroglyphPosition::Absolute { x: 0.0, y: 0.0 },
    })
}

/// Convenience function to add a hierarch glyph to a document
pub fn add_hieroglyph_to_document(
    text: &mut HieroglyphicText,
    code: &str,
) -> crate::model::ModelResult<()> {
    let hieroglyph = create_hieroglyph(code)?;
    // Simplified: just push a top item
    use crate::model::TopItem::Hieroglyph as HieroglyphTopItem;
    text.top_items.push(HieroglyphTopItem(hieroglyph));
    Ok(())
}

/// Convenience function to remove a hierarch glyph by ID
pub fn remove_hieroglyph_by_id(text: &mut HieroglyphicText, hierarchoglyph_id: &uuid::Uuid) -> crate::model::ModelResult<()> {
    let original_len = text.top_items.len();
    text.top_items.retain(|item| {
        if let crate::model::TopItem::Hieroglyph(h) = item {
            h.id != *hieroglyph_id
        } else {
            true
        }
    });
    if text.top_items.len() < original_len {
        Ok(())
    } else {
        Err(crate::model::ModelError::ObserverNotFound)
    }
}

/// Convenience function to get sign database
pub fn get_sign_database() -> crate::model::ModelResult<Box<dyn sign_database::SignDatabase>> {
    sign_database::create_sign_database()
}

/// Convenience function to create a document state with undo/redo support
pub fn create_document_state() -> crate::model::DocumentState {
    crate::model::DocumentState::new()
}

/// Convenience function to add a hierarch glyph with undo support
pub fn add_hieroglyph_with_undo(
    state: &mut crate::model::DocumentState,
    code: &str,
) -> crate::model::ModelResult<()> {
    let mut text = state.document_mut().to_owned();
    let result = add_hieroglyph_to_document(&mut text, code)?;
    // Record the change for undo
    if let Some(hieroglyph) = text.top_items.first().and_then(|item| {
        if let crate::model::TopItem::Hieroglyph(h) = item {
            Some(h.clone())
        } else {
            None
        }
    }) {
        state.observer_mut().record_add(hieroglyph, 0);
    }
    state.document_mut().insert(0, text);
    Ok(())
}

/// Convenience function to remove a hierarch glyph with undo support
pub fn remove_hieroglyph_with_undo(
    state: &mut crate::model::DocumentState,
    hierarchoglyph_id: &uuid::Uuid,
) -> crate::model::ModelResult<()> {
    let mut text = state.document_mut().to_owned();
    let result = remove_hieroglyph_by_id(&mut text, hierarchoglyph_id)?;
    // Record the change for undo
    state.observer_mut().record_remove(*hieroglyph_id, 0);
    state.document_mut().insert(0, text);
    Ok()
}

// ============================================================
// Model Types
// ============================================================

/// Information about an Egyptian sign.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SignInfo {
    /// The Gardiner code (e.g., "A1")
    pub code: crate::model::ManuelDeCodage,
    /// The sign name in English
    pub name_en: String,
    /// The sign name in French (if available)
    pub name_fr: Option<String>,
    /// The Unicode code point(s)
    pub unicode: Option<String>,
    /// The sign category/classification
    pub category: crate::model::SignCategory,
    /// Whether the sign is a determinative, phonetic, etc.
    pub sign_type: crate::model::SignType,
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
    pub fn parse(code: &str) -> crate::model::ModelResult<ManuelDeCodage> {
        if code.is_empty() {
            return Err(crate::model::ModelError::InvalidMdCCode(code.to_string()));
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

/// A top-level item in a hieroglyphic document.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TopItem {
    Hieroglyph(Hieroglyph),
    Cadrat(Cadrat),
    Cartouche(Cartouche),
    Zone(crate::model::Zone),
    AbsoluteTab(crate::model::AbsoluteTab),
    Tab(Option<crate::model::TabStop>),
    HRule,
    LineBreak,
    RunningAnnotation(crate::model::RunningAnnotation),
    ComplexLigature(crate::model::ComplexLigature),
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
    pub text: crate::model::HieroglyphicText,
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
    pub content: crate::model::ZoneContent,
    /// Zone properties
    pub properties: crate::model::ZoneProperties,
}

/// Zone content containing items.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ZoneContent {
    /// Items within the zone
    pub items: Vec<crate::model::TopItem>,
}

/// Zone properties.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ZoneProperties {
    /// Tab stops
    pub tab_stops: Vec<crate::model::TabStop>,
    /// Line break configuration
    pub line_break: Option<crate::model::LineBreak>,
}

/// A tab stop in a zone.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TabStop {
    /// Position of the tab stop
    pub position: u32,
    /// Alignment
    pub alignment: crate::model::TabAlignment,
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
    pub annotation_kind: crate::model::RunningAnnotationKind,
    /// Position type
    pub position: crate::model::AnnotationPosition,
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

/// Horizontal rule.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HRule;

// ============================================================
// Model Error Types
// ============================================================

#[derive(Debug)]
pub enum ModelError {
    ParserError(String),
    InvalidMdCCode(String),
    ObserverNotFound,
}

// ============================================================
// Document State with Undo/Redo
// ============================================================

/// Document state that supports undo/redo operations.
#[derive(Debug, Default)]
pub struct DocumentState {
    /// The current document model
    text: HieroglyphicText,
    /// Change observer for undo/redo history
    observer: operations::ChangeObserver,
}

impl DocumentState {
    /// Create a new empty document state
    pub fn new() -> Self {
        DocumentState {
            text: create_empty_document(),
            observer: operations::ChangeObserver::new(50),
        }
    }

    /// Get a reference to the current document
    pub fn document(&self) -> &HieroglyphicText {
        &self.text
    }

    /// Get a mutable reference to the current document
    pub fn document_mut(&mut self) -> &mut HieroglyphicText {
        &mut self.text
    }

    /// Get the change observer
    pub fn observer(&self) -> &operations::ChangeObserver {
        &self.observer
    }

    /// Get the change observer mutable
    pub fn observer_mut(&mut self) -> &mut operations::ChangeObserver {
        &mut self.observer
    }
}

// ============================================================
// DocumentOperations Trait
// ============================================================

pub trait DocumentOperations: Send + Sync {
    /// Undo the last change.
    fn undo(&mut self) -> crate::model::ModelResult<()>;

    /// Redo the undone change.
    fn redo(&mut self) -> crate::model::ModelResult<()>;

    /// Get whether undo is available.
    fn can_undo(&self) -> bool;

    /// Get whether redo is available.
    fn can_redo(&self) -> bool;
}

impl DocumentOperations for DocumentState {
    fn undo(&mut self) -> crate::model::ModelResult<()> {
        operations::undo_change(&mut self.text, &mut self.observer)
    }

    fn redo(&mut self) -> crate::model::ModelResult<()> {
        operations::redo_change(&mut self.text, &mut self.observer)
    }

    fn can_undo(&self) -> bool {
        self.observer.can_undo()
    }

    fn can_redo(&self) -> bool {
        self.observer.can_redo()
    }
}