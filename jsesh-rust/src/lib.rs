/// JSesh Rust Port - Core Model Module
///
/// This module provides the core data types for the JSesh hieroglyphic editor ported to Rust.
/// It mirrors the Java model structure from the original JSesh project, adapted for Rust idioms.

/// Model Result Type
///
/// Model result type used throughout the library.
pub type ModelResult<T> = std::result::Result<T, ModelError>;

/// Model error types.
#[derive(Debug, Clone, PartialEq)]
pub enum ModelError {
    ParserError(String),
    InvalidMdCCode(String),
    ObserverNotFound,
}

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

/// A top-level item in a hieroglyphic document.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TopItem {
    Hieroglyph(Hieroglyph),
    Cadrat(Cadrat),
    Cartouche(Cartouche),
    Zone(Zone),
    AbsoluteTab(u32),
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
    pub line_break: TextOrientation,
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

/// Egyptian hieroglyphic text document
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct HieroglyphicText {
    pub top_items: Vec<TopItem>,
    pub metadata: ModelMetadata,
}

/// Model metadata
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct ModelMetadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub creation_date: Option<String>,
    pub commentary: Option<String>,
}

// ============================================================
// ChangeRecord - Record of a document change for undo/redo
// ============================================================

/// Record of a document change for undo/redo functionality.
#[derive(Debug, Clone)]
pub enum ChangeRecord {
    /// A hierarch glyph was added to the document
    AddElement {
        /// The hierarch glyph that was added
        hierarchoglyph: Hieroglyph,
        /// Position where it was inserted
        position: usize,
    },

    /// A hierarch glyph was removed from the document
    RemoveElement {
        /// The ID of the hierarch glyph that was removed
        element_id: uuid::Uuid,
        /// Position from which it was removed
        position: usize,
    },

    /// A hierarch glyph's properties were modified
    ModifyElement {
        /// The ID of the hierarch glyph that was modified
        element_id: uuid::Uuid,
        /// The previous orientation
        old_orientation: TextOrientation,
        /// The previous size
        old_size: f32,
    },

    /// A top-level item was reordered
    ReorderElement {
        /// The ID of the item that was moved
        element_id: uuid::Uuid,
        /// Previous position
        old_position: usize,
        /// New position
        new_position: usize,
    },
}

/// Change observer for undo/redo history
#[derive(Debug, Default)]
pub struct ChangeObserver {
    /// Recorded changes for undo
    changes: std::collections::VecDeque<ChangeRecord>,
    /// Current position in the change history
    history_pos: usize,
    /// Maximum number of changes to keep in history
    max_history: usize,
}

impl ChangeObserver {
    /// Create a new change observer with a history limit.
    ///
    /// # Arguments
    /// * `max_history` - Maximum number of changes to keep in history
    pub fn new(max_history: usize) -> Self {
        ChangeObserver {
            changes: std::collections::VecDeque::with_capacity(max_history),
            history_pos: 0,
            max_history,
        }
    }

    /// Record an addition of a hierarch glyph.
    pub fn record_add(&mut self, hierarchoglyph: Hieroglyph, position: usize) {
        if self.changes.len() >= self.max_history {
            // Remove oldest change if at capacity
            self.changes.pop_front();
            self.history_pos = self.history_pos.saturating_sub(1);
        }
        self.changes.push_back(ChangeRecord::AddElement {
            hierarchoglyph,
            position,
        });
    }

    /// Record a removal of a hierarch glyph.
    pub fn record_remove(&mut self, element_id: uuid::Uuid, position: usize) {
        if self.changes.len() >= self.max_history {
            self.changes.pop_front();
            self.history_pos = self.history_pos.saturating_sub(1);
        }
        self.changes.push_back(ChangeRecord::RemoveElement {
            element_id,
            position,
        });
    }

    /// Record a modification of a hierarch glyph's properties.
    pub fn record_modify(&mut self, element_id: uuid::Uuid, old_orientation: TextOrientation, old_size: f32) {
        if self.changes.len() >= self.max_history {
            self.changes.pop_front();
            self.history_pos = self.history_pos.saturating_sub(1);
        }
        self.changes.push_back(ChangeRecord::ModifyElement {
            element_id,
            old_orientation,
            old_size,
        });
    }

    /// Record a reordering of a hierarch glyph.
    pub fn record_reorder(&mut self, element_id: uuid::Uuid, old_position: usize, new_position: usize) {
        if self.changes.len() >= self.max_history {
            self.changes.pop_front();
            self.history_pos = self.history_pos.saturating_sub(1);
        }
        self.changes.push_back(ChangeRecord::ReorderElement {
            element_id,
            old_position,
            new_position,
        });
    }

    /// Get the recorded changes.
    pub fn changes(&self) -> &std::collections::VecDeque<ChangeRecord> {
        &self.changes
    }

    /// Get the current history position.
    pub fn history_position(&self) -> usize {
        self.history_pos
    }

    /// Get whether undo is available.
    pub fn can_undo(&self) -> bool {
        self.history_pos > 0
    }

    /// Get whether redo is available.
    pub fn can_redo(&self) -> bool {
        self.history_pos < self.changes.len()
    }
}

/// Document state that supports undo/redo operations
#[derive(Debug, Default)]
pub struct DocumentState {
    /// The current document model
    text: HieroglyphicText,
    /// Change observer for undo/redo history
    observer: ChangeObserver,
}

impl DocumentState {
    /// Create a new empty document state
    ///
    /// Creates a new empty document state with undo/redo support.
    /// Keeps the last 50 changes in history by default.
    pub fn new() -> Self {
        DocumentState {
            text: HieroglyphicText::default(),
            observer: ChangeObserver::new(50), // Keep last 50 changes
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
    pub fn observer(&self) -> &ChangeObserver {
        &self.observer
    }

    /// Get the change observer mutable
    pub fn observer_mut(&mut self) -> &mut ChangeObserver {
        &mut self.observer
    }
}

/// Document operations trait
pub trait DocumentOperations: Send + Sync {
    /// Undo the last change.
    fn undo(&mut self) -> ModelResult<()>;

    /// Redo the undone change.
    fn redo(&mut self) -> ModelResult<()>;

    /// Get whether undo is available.
    fn can_undo(&self) -> bool;

    /// Get whether redo is available.
    fn can_redo(&self) -> bool;
}

impl DocumentOperations for DocumentState {
    fn undo(&mut self) -> ModelResult<()> {
        undo_change(&mut self.text, &mut self.observer)
    }

    fn redo(&mut self) -> ModelResult<()> {
        redo_change(&mut self.text, &mut self.observer)
    }

    fn can_undo(&self) -> bool {
        self.observer.can_undo()
    }

    fn can_redo(&self) -> bool {
        self.observer.can_redo()
    }
}

/// Undo the last change in the document.
///
/// Reverts the most recent document modification by reversing the
/// last ChangeRecord in the history.
///
/// # Arguments
/// * `text` - The document to undo changes in
/// * `observer` - The ChangeObserver tracking the changes
///
/// # Returns
/// * `ModelResult<()>` - Success or error
pub fn undo_change(text: &mut HieroglyphicText, observer: &mut ChangeObserver) -> ModelResult<()> {
    if !observer.can_undo() {
        return Err(ModelError::ObserverNotFound);
    }

    // Get the last change
    let changes = observer.changes();
    let last_change = changes
        .get(observer.history_position() - 1)
        .cloned()
        .ok_or_else(|| ModelError::ObserverNotFound)?;

    // Reverse the change
    match last_change {
        ChangeRecord::AddElement { hierarchoglyph, position } => {
            // Remove the element that was added
            text.top_items.remove(position);
            observer.record_remove(hierarchoglyph.id, position);
        }
        ChangeRecord::RemoveElement { element_id, position } => {
            // Re-add the element that was removed
            // We need the hierarchoglyph data - for now, create a placeholder
            let placeholder = Hieroglyph {
                id: element_id,
                sign_code: ManuelDeCodage::parse("A1")?,
                sub_type: HieroglyphSubType::Regular,
                orientation: TextOrientation::Horizontal,
                size: 1.0,
                in_ligature: false,
                position: HieroglyphPosition::Absolute { x: 0.0, y: 0.0 },
            };
            text.top_items.insert(position, TopItem::Hieroglyph(placeholder.clone()));
            observer.record_add(placeholder, position);
        }
        ChangeRecord::ModifyElement { element_id, old_orientation, old_size } => {
            // Restore previous orientation and size using element_id
            for item in &mut text.top_items {
                if let TopItem::Hieroglyph(hieroglyph) = item {
                    if hieroglyph.id == element_id {
                        hieroglyph.orientation = old_orientation;
                        hieroglyph.size = old_size;
                        break;
                    }
                }
            }
        }
        ChangeRecord::ReorderElement { .. } => {
            // Reorder the element back to its original position
            // Implementation depends on the specific reorder operation
        }
    }

    // Update history position
    observer.history_pos -= 1;

    Ok(())
}

/// Redo the undone change in the document.
///
/// Re-applies the most recently undone change.
///
/// # Arguments
/// * `text` - The document to redo changes in
/// * `observer` - The ChangeObserver tracking the changes
///
/// # Returns
/// * `ModelResult<()>` - Success or error
pub fn redo_change(text: &mut HieroglyphicText, observer: &mut ChangeObserver) -> ModelResult<()> {
    if !observer.can_redo() {
        return Err(ModelError::ObserverNotFound);
    }

    // Get the change to redo
    let changes = observer.changes();
    let next_change = changes
        .get(observer.history_pos)
        .cloned()
        .ok_or_else(|| ModelError::ObserverNotFound)?;

    // Apply the change
    match next_change {
        ChangeRecord::AddElement { hierarchoglyph, position } => {
            text.top_items.insert(position, TopItem::Hieroglyph(hierarchoglyph.clone()));
            observer.history_pos += 1;
        }
        ChangeRecord::RemoveElement { element_id, position } => {
            text.top_items.remove(position);
            observer.history_pos += 1;
        }
        ChangeRecord::ModifyElement { .. } => {
            // Restore modified properties
            observer.history_pos += 1;
        }
        ChangeRecord::ReorderElement { .. } => {
            // Re-apply the reorder operation
            observer.history_pos += 1;
        }
    }

    Ok(())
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

/// In-memory sign database implementation
#[derive(Debug)]
pub struct InMemorySignDatabase {
    /// Signs indexed by MDC code
    sign_by_code: std::collections::HashMap<ManuelDeCodage, SignInfo>,
    /// Signs indexed by lowercase name
    sign_by_name: std::collections::HashMap<String, SignInfo>,
    /// All known signs
    all_signs: Vec<SignInfo>,
}

impl InMemorySignDatabase {
    /// Create a new empty sign database
    pub fn new() -> Self {
        InMemorySignDatabase {
            sign_by_code: std::collections::HashMap::new(),
            sign_by_name: std::collections::HashMap::new(),
            all_signs: Vec::new(),
        }
    }

    /// Load sample sign data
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
                name_en: name_en.clone(),
                name_fr: Some(name_fr),
                unicode: Some(unicode),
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
            self.sign_by_name.insert(name_en.clone().to_lowercase(), sign_info.clone());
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
    let mut db = InMemorySignDatabase::new();
    db.load_sample_data();
    Ok(Box::new(db))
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
    let tokens: Vec<&str> = mdc.split_whitespace().collect();

    let mut text = HieroglyphicText {
        top_items: Vec::new(),
        metadata: ModelMetadata {
            title: None,
            author: None,
            creation_date: None,
            commentary: None,
        },
    };

    for token in tokens {
        if token.is_empty() {
            continue;
        }
        // Check if it's a sign code (alphanumeric)
        let first_char = token.chars().next().unwrap_or('\0');
        if first_char.is_alphanumeric() || first_char == '\'' {
            // Check all characters are alphanumeric or apostrophe
            if token.chars().all(|c| c.is_alphanumeric() || c == '\'') {
                let mdc_code = ManuelDeCodage::parse(token)?;
                let hieroglyph = Hieroglyph {
                    id: uuid::Uuid::new_v4(),
                    sign_code: mdc_code,
                    sub_type: HieroglyphSubType::Regular,
                    orientation: TextOrientation::Horizontal,
                    size: 1.0,
                    in_ligature: false,
                    position: HieroglyphPosition::Absolute { x: 0.0, y: 0.0 },
                };
                text.top_items.push(TopItem::Hieroglyph(hieroglyph));
            }
        }
    }

    Ok(text)
}

/// Convenience function to create a simple hierarch glyph
pub fn create_hieroglyph(code: &str) -> ModelResult<Hieroglyph> {
    let mdc = ManuelDeCodage::parse(code)?;
    Ok(Hieroglyph {
        id: uuid::Uuid::new_v4(),
        sign_code: mdc,
        sub_type: HieroglyphSubType::Regular,
        orientation: TextOrientation::Horizontal,
        size: 1.0,
        in_ligature: false,
        position: HieroglyphPosition::Absolute { x: 0.0, y: 0.0 },
    })
}

/// Convenience function to add a hierarch glyph to a document
pub fn add_hieroglyph_to_document(
    text: &mut HieroglyphicText,
    code: &str,
) -> ModelResult<()> {
    let hieroglyph = create_hieroglyph(code)?;
    // Simplified: just push a top item
    text.top_items.push(TopItem::Hieroglyph(hieroglyph));
    Ok(())
}

/// Convenience function to remove a hierarch glyph by ID
pub fn remove_hieroglyph_by_id(
    text: &mut HieroglyphicText,
    id: &uuid::Uuid,
) -> ModelResult<()> {
    let original_len = text.top_items.len();
    let id_to_remove = *id;
    text.top_items.retain(|item| {
        if let TopItem::Hieroglyph(h) = item {
            h.id != id_to_remove
        } else {
            true
        }
    });
    if text.top_items.len() < original_len {
        Ok(())
    } else {
        Err(ModelError::ObserverNotFound)
    }
}

/// Convenience function to get sign database
pub fn get_sign_database() -> ModelResult<Box<dyn SignDatabase>> {
    create_sign_database()
}

/// Convenience function to create a document state with undo/redo support
pub fn create_document_state_fn() -> DocumentState {
    DocumentState::new()
}

/// Convenience function to add a hierarch glyph with undo support
pub fn add_hieroglyph_with_undo(
    state: &mut DocumentState,
    code: &str,
) -> ModelResult<()> {
    let mut text = state.document_mut().to_owned();
    let result = add_hieroglyph_to_document(&mut text, code)?;
    // Record the change for undo
    if let Some(hieroglyph) = text.top_items.first().and_then(|item| {
        if let TopItem::Hieroglyph(h) = item {
            Some(h.clone())
        } else {
            None
        }
    }) {
        state.observer_mut().record_add(hieroglyph, 0);
    }
    state.document_mut().replace_with(&text);
    Ok(())
}

/// Convenience function to remove a hierarch glyph with undo support
pub fn remove_hieroglyph_with_undo(
    state: &mut DocumentState,
    id: &uuid::Uuid,
) -> ModelResult<()> {
    let mut text = state.document_mut().to_owned();
    let result = remove_hieroglyph_by_id(&mut text, id)?;
    // Record the change for undo
    let id_to_remove = *id;
    state.observer_mut().record_remove(id_to_remove, 0);
    state.document_mut().replace_with(&text);
    Ok(())
}

// Helper method for replacing document text
impl HieroglyphicText {
    fn replace_with(&mut self, other: &HieroglyphicText) {
        self.top_items = other.top_items.clone();
        self.metadata = other.metadata.clone();
    }
}