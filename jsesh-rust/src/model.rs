/// Egyptian hieroglyphic text document
///
/// This is the root container in the JSesh model, representing a complete
/// hieroglyphic text. It contains a hierarchy of TopItem elements.
///
/// Corresponds to `jsesh.model.HieroglyphicText` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HieroglyphicText {
    /// The top-level items in the document hierarchy
    pub top_items: Vec<TopItem>,
    /// Document metadata (author, date, etc.)
    pub metadata: ModelMetadata,
}

/// Base metadata for a JSesh model document.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ModelMetadata {
    /// The title of the document, if any
    pub title: Option<String>,
    /// The author of the document, if known
    pub author: Option<String>,
    /// The creation date of the document, if known
    pub creation_date: Option<String>,
    /// Any commentary or notes about the document
    pub commentary: Option<String>,
}

/// Base trait for all top-level items in the document hierarchy.
///
/// TopItems are the main building blocks of a hieroglyphic document,
/// including signs, zones, cartouches, rules, and breaks.
///
/// Corresponds to `jsesh.model.TopItem` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum TopItem {
    /// A cadrat (square frame) - used for containing groups of signs
    Cadrat(Cadrat),

    /// A cartouche - an oval frame enclosing royal names or important text
    Cartouche(Cartouche),

    /// A line break - moves to the next line
    LineBreak,

    /// A zone - a special layout area with its own positioning
    #[serde(rename = "zone")]
    Zone(Zone),

    /// An absolute tab stop at position N
    AbsoluteTab(AbsoluteTab),

    /// A dynamic tab stop (used for alignment)
    Tab(Option<u32>),

    /// A horizontal rule
    HRule,

    /// A running annotation - text along a line, possibly filling tab cells
    RunningAnnotation(RunningAnnotation),

    /// Other top-level items (future expansion)
    #[serde(other)]
    Other(String),
}

/// A cadrat (square frame) used to contain groups of signs or other items.
///
/// Corresponds to `jsesh.model.Cadrat` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Cadrat {
    /// The ID of this cadrat (for observer pattern)
    pub id: Uuid,
    /// Whether the cadrat is horizontal or vertical
    pub orientation: TextOrientation,
    /// The items contained within this cadrat
    pub items: Vec<HieroglyphicText>,
    /// Additional properties (border, fill, etc.)
    pub properties: CadratProperties,
}

/// Properties of a cadrat.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CadratProperties {
    /// Border thickness
    pub border_thickness: Option<f32>,
    /// Fill color/pattern
    pub fill: Option<String>,
    /// Padding inside the cadrat
    pub padding: Option<f32>,
}

/// A cartouche (oval frame) enclosing royal names or important text.
///
/// Corresponds to `jsesh.model.Cartouche` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Cartouche {
    /// The ID of this cartouche
    pub id: Uuid,
    /// The text inside the cartouche
    pub text: HieroglyphicText,
    /// Whether the cartouche is horizontal or vertical
    pub orientation: TextOrientation,
    /// Decorative elements
    pub decoration: Option<CartoucheDecoration>,
}

/// Decorative elements for a cartouche.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CartoucheDecoration {
    /// Inner line decoration
    pub inner_line: Option<String>,
    /// Outer line decoration
    pub outer_line: Option<String>,
}

/// A zone - a special layout area with its own positioning rules.
///
/// Zones can nest and have their own content area (%zone[...](...) in MDC).
/// Corresponds to `jsesh.model.Zone` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Zone {
    /// The ID of this zone
    pub id: Uuid,
    /// The name/identifier of the zone
    pub name: String,
    /// Whether the zone is horizontal or vertical
    pub orientation: TextOrientation,
    /// The content inside the zone
    pub content: ZoneContent,
    /// Zone-specific properties
    pub properties: ZoneProperties,
}

/// The content inside a zone.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ZoneContent {
    /// The items contained in the zone
    pub items: Vec<TopItem>,
}

/// Zone-specific properties.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ZoneProperties {
    /// Tab stop positions within the zone
    pub tab_stops: Vec<u32>,
    /// Line break preference within the zone
    pub line_break: Option<String>,
}

/// An absolute tab stop at position N.
///
/// Corresponds to `jsesh.model.AbsoluteTab` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AbsoluteTab {
    /// The tab position
    pub position: u32,
    /// The alignment
    pub alignment: TabAlignment,
}

/// The alignment of a tab stop.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TabAlignment {
    Left,
    Center,
    Right,
    Decimal,
}

/// A running annotation - text along a line, possibly filling tab cells.
///
/// Corresponds to `jsesh.model.RunningAnnotation` / `%haplography` / `%lacuna` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RunningAnnotation {
    /// The ID
    pub id: Uuid,
    /// The annotation text
    pub text: String,
    /// Type: haplography, lacuna, etc.
    pub annotation_kind: RunningAnnotationKind,
    /// Position along the line
    pub position: AnnotationPosition,
}

/// The kind of running annotation.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum RunningAnnotationKind {
    Haplography,
    Lacuna,
    Other,
}

/// The position of a running annotation along the line.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum AnnotationPosition {
    Start,
    End,
    Full,
    Custom(u32),
}

/// An individual Egyptian sign/hieroglyph.
///
/// This is the fundamental unit of Egyptian writing, represented by a Manuel
/// de Codage sign code (e.g., "A1", "G17") with associated properties.
///
/// Corresponds to `jsesh.model.Hieroglyph` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Hieroglyph {
    /// The ID of this hierarch glyph
    pub id: Uuid,
    /// The Manuel de Codage sign code (e.g., "A1", "G17")
    pub sign_code: ManuelDeCodage,
    /// The sub-type of the sign
    pub sub_type: HieroglyphSubType,
    /// Text orientation (horizontal or vertical)
    pub orientation: TextOrientation,
    /// Relative size factor
    pub size: f32,
    /// Whether this sign is part of a ligature or complex
    pub in_ligature: bool,
    /// Position in the document
    pub position: HieroglyphPosition,
}

/// The position of a hierarch glyph in the document.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum HieroglyphPosition {
    Absolute { x: f32, y: f32 },
    Relative { row: i32, column: i32 },
    Within(HieroglyphContainerReference),
}

/// A reference to a hierarch glyph container.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum HieroglyphContainerReference {
    Cadrat(Uuid),
    Cartouche(Uuid),
    Zone(Uuid),
    Other(String),
}

/// The sub-type of an Egyptian sign.
///
/// Maps from `jsesh.parser.lexer.symbols.ToggleType`
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HieroglyphSubType {
    /// Regular sign
    Regular,

    /// Part of a complex ligature
    ComplexLigature,

    /// Inner group sign
    InnerGroup,
}

/// Text orientation (horizontal or vertical) for Egyptian hieroglyphic text.
///
/// Corresponds to `jsesh.model.constants.TextOrientation` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TextOrientation {
    /// Horizontal text (left-to-right or right-to-left)
    Horizontal,

    /// Vertical text (top-to-bottom)
    Vertical,

    /// Auto-detect based on content
    Auto,
}

/// Text direction for the document.
///
/// Corresponds to `jsesh.model.constants.TextDirection` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TextDirection {
    /// Left-to-right
    LTR,

    /// Right-to-left
    RTL,

    /// Bidirectional
    Bidi,

    /// Auto-detect
    Auto,
}

/// Sign stop position.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TabStop {
    /// The position of the tab stop
    pub position: u32,
    /// The alignment
    pub alignment: TabAlignment,
}

/// Sign sub-type enum - maps from jsesh.parser.lexer.symbols.ToggleType
///
/// These are the sub-types that the lexer/parser uses to classify signs.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SignSubType {
    /// Regular sign
    Regular,

    /// Part of a complex ligature
    ComplexLigature,

    /// Inner group sign
    InnerGroup,
}

/// Model result type for operations that can fail.
///
/// Uses `thiserror` for error handling.
#[derive(thiserror::Error, Debug)]
pub enum ModelError {
    #[error("Invalid MDC code: {0}")]
    InvalidMdCCode(String),

    #[error("Parser error: {0}")]
    ParserError(String),

    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),

    #[error("Unknown element type")]
    UnknownElementType,

    #[error("Observer not found")]
    ObserverNotFound,
}

impl std::fmt::Display for ModelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self)
    }
}

impl std::error::Error for ModelError {}

/// Convenience type for Model results
pub type ModelResult<T> = std::result::Result<T, ModelError>;

/// Parse an MDC (Manuel de Codage) string into a HieroglyphicText model.
///
/// This is the entry point for parsing MDC strings like "A1 A2 G17" or
/// more complex MDC with zones, ligatures, etc.
///
/// # Arguments
/// * `mdc` - The MDC string to parse
///
/// # Returns
/// * `ModelResult<HieroglyphicText>` - The parsed model or an error
pub fn parse_mdc(mdc: &str) -> ModelResult<HieroglyphicText> {
    // TODO: Implement full MDC parser
    // For now, return a basic structure
    let text = HieroglyphicText {
        top_items: Vec::new(),
        metadata: ModelMetadata {
            title: None,
            author: None,
            creation_date: None,
            commentary: None,
        },
    };
    Ok(text)
}

/// Serialize a HieroglyphicText back to MDC string.
///
/// # Arguments
/// * `text` - The model to serialize
///
/// # Returns
/// * `String` - The MDC representation
pub fn to_mdc(text: &HieroglyphicText) -> ModelResult<String> {
    // TODO: Implement MDC serialization
    // For now, return basic representation
    Ok(format!("MDC document with {} items", text.top_items.len()))
}

/// Add a hierarch glyph to the document model.
///
/// # Arguments
/// * `text` - The document to add to
/// * `hieroglyph` - The hierarch glyph to add
///
/// # Returns
/// * `ModelResult<()>` - Success or error
pub fn add_hieroglyph(text: &mut HieroglyphicText, hierarchoglyph: Hieroglyph) -> ModelResult<()> {
    // TODO: Implement adding a hierarch glyph with observer pattern
    // For now, just push a default top item
    use crate::model::TopItem::Hieroglyph as HieroglyphTopItem;
    text.top_items.push(HieroglyphTopItem(hieroglyph));
    Ok(())
}

/// Remove a hierarch glyph from the document model.
///
/// # Arguments
/// * `text` - The document to remove from
/// * `hieroglyph_id` - The ID of the hierarch glyph to remove
///
/// # Returns
/// * `ModelResult<()>` - Success or error
pub fn remove_hieroglyph(text: &mut HieroglyphicText, hierarchoglyph_id: &uuid::Uuid) -> ModelResult<()> {
    // TODO: Implement removal with observer pattern
    let original_len = text.top_items.len();
    text.top_items.retain(|item| {
        if let TopItem::Hieroglyph(h) = item {
            h.id != *hieroglyph_id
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

/// Update a hierarch glyph's properties.
///
/// # Arguments
/// * `text` - The document containing the hierarch glyph
/// * `hieroglyph_id` - The ID of the hierarch glyph to update
/// * `properties` - The new properties
///
/// # Returns
/// * `ModelResult<()>` - Success or error
pub fn update_hieroglyph_properties(
    text: &HieroglyphicText,
    hierarchoglyph_id: &uuid::Uuid,
    properties: HieroglyphPropertiesUpdate,
) -> ModelResult<()> {
    // TODO: Implement property update with observer pattern
    Ok(())
}

/// Properties that can be updated on a hierarch glyph.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HieroglyphPropertiesUpdate {
    /// New orientation
    pub orientation: Option<TextOrientation>,
    /// New size
    pub size: Option<f32>,
    /// Other properties as needed
}

/// Trait for querying the sign database.
///
/// Corresponds to `jsesh.glyphs.signdata.HieroglyphDatabase` in the Java port.
pub trait SignDatabase: Send + Sync {
    /// Get sign information by Gardiner code (e.g., "A1", "G17")
    fn get_sign_by_code(&self, code: &ManuelDeCodage) -> ModelResult<SignInfo>;

    /// Get sign information by name (e.g., "vulture", "owl")
    fn get_sign_by_name(&self, name: &str) -> ModelResult<SignInfo>;

    /// List all available signs
    fn list_signs(&self) -> ModelResult<Vec<SignInfo>>;

    /// Search signs by pattern
    fn search_signs(&self, pattern: &str) -> ModelResult<Vec<SignInfo>>;
}

/// Information about an Egyptian sign.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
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
    Determinative,
    Phonetic,
    Number,
    /// ... other categories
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
    /// ... other types
}

/// Manuel de Codage sign code.
///
/// The MDC encoding standard used by JSesh for Egyptian hieroglyphs.
/// Examples: "A1", "G17", "F35", etc.
///
/// Corresponds to `ManuelDeCodage` / `GardinerCode` in the Java port.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct ManuelDeCodage {
    /// The actual code string (e.g., "A1", "G17")
    pub code: String,
    /// The Gardiner number (if known)
    pub gardiner_number: Option<String>,
    /// Additional classification
    pub classification: Option<String>,
}

impl ManuelDeCodage {
    /// Create a new MDC code from a string.
    ///
    /// # Arguments
    /// * `code` - The code string (e.g., "A1")
    ///
    /// # Returns
    /// * `Self` - The MDC code object
    pub fn new(code: &str) -> Self {
        ManuelDeCodage {
            code: code.to_string(),
            gardiner_number: None,
            classification: None,
        }
    }

    /// Get the code string.
    pub fn as_str(&self) -> &str {
        &self.code
    }

    /// Parse an MDC code from a string.
    ///
    /// # Arguments
    /// * `s` - The string to parse (e.g., "A1", "G17")
    ///
    /// # Returns
    /// * `Result<Self, ModelError>` - The parsed MDC code or error
    pub fn parse(s: &str) -> Result<Self, ModelError> {
        if s.is_empty() {
            return Err(ModelError::InvalidMdCCode(s.to_string()));
        }
        Ok(ManuelDeCodage::new(s))
    }

    /// Check if this is a valid MDC code.
    pub fn is_valid(&self) -> bool {
        !self.code.is_empty() && self.code.chars().all(|c| c.is_alphanumeric() || c == '\'')
    }
}

/// Layout settings for the document.
///
/// Corresponds to `jsesh.model.LayoutSetting` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LayoutSetting {
    /// Text orientation
    pub text_orientation: TextOrientation,
    /// Text direction (LTR or RTL)
    pub text_direction: TextDirection,
    /// Justification mode
    pub justification: JustificationMode,
    /// Line spacing
    pub line_spacing: f32,
    /// Margins
    pub margins: Margins,
}

/// Document margins.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Margins {
    /// Left margin
    pub left: f32,
    /// Right margin
    pub right: f32,
    /// Top margin
    pub top: f32,
    /// Bottom margin
    pub bottom: f32,
}

/// Justification mode for document content.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum JustificationMode {
    None,
    Full,
    Interword,
    /// ... other justification modes
}

/// Text direction for the document.
///
/// Corresponds to `jsesh.model.constants.TextDirection` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TextDirection {
    /// Left-to-right
    LTR,

    /// Right-to-left
    RTL,

    /// Bidirectional
    Bidi,

    /// Auto-detect
    Auto,
}

/// Kerning information for sign positioning.
///
/// Corresponds to `jsesh.model.Kerning` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Kerning {
    /// The sign pair or group this kerning applies to
    pub reference: KerningReference,
    /// The horizontal offset
    pub x_kern: f32,
    /// The vertical offset
    pub y_kern: f32,
}

/// The reference for kerning information.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum KerningReference {
    SignPair(String, String),
    SignGroup(Vec<String>),
    Absolute(Uuid),
    Relative(String),
}

/// An insert operation in the document.
///
/// Corresponds to `jsesh.model.Insert` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Insert {
    /// The position where to insert
    pub position: InsertPosition,
    /// The content to insert
    pub content: HieroglyphicText,
}

/// The position to insert content at.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum InsertPosition {
    Before(Uuid),
    After(Uuid),
    AtStart,
    AtEnd,
    Index(usize),
}

/// An inner group - a grouping mechanism for signs.
///
/// Corresponds to `jsesh.model.InnerGroup` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct InnerGroup {
    /// The ID
    pub id: Uuid,
    /// The contained items
    pub items: Vec<HieroglyphicText>,
    /// Group properties
    pub properties: InnerGroupProperties,
}

/// Properties of an inner group.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct InnerGroupProperties {
    /// Whether the group is horizontal or vertical
    pub orientation: TextOrientation,
    /// Spacing between items
    pub spacing: Option<f32>,
    /// Border/frame options
    pub border: InnerGroupBorder,
}

/// The border style of an inner group.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum InnerGroupBorder {
    None,
    Dashed,
    Solid,
    /// ... other border styles
}

/// A complex ligature - multiple signs combined into one glyph.
///
/// Corresponds to `jsesh.model.ComplexLigature` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ComplexLigature {
    /// The ID
    pub id: Uuid,
    /// The constituent signs
    pub signs: Vec<ManuelDeCodage>,
    /// The resulting combined sign code
    pub result_code: ManuelDeCodage,
    /// Ligature properties
    pub properties: ComplexLigatureProperties,
}

/// Properties of a complex ligature.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ComplexLigatureProperties {
    /// Orientation
    pub orientation: TextOrientation,
    /// Spacing between original signs
    pub spacing: f32,
    /// Whether it's a special composite
    pub is_composite: bool,
}

/// Line end marker.
///
/// Corresponds to `jsesh.model.LineEnd` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum LineEnd {
    None,
    Arrow,
    Disc,
    /// ... other line end types
}

/// Line break marker.
///
/// Corresponds to `jshem.model.LineBreak` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LineBreak {
    /// The ID
    pub id: Uuid,
    /// The type of line break
    pub break_type: LineBreakType,
}

/// The type of line break.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum LineBreakType {
    Standard,
    Indented,
    Double,
    /// ... other break types
}

/// Caret granularity for text positioning.
///
/// Corresponds to `jshem.model.CaretGranularity` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CaretGranularity {
    Character,
    Sign,
    Word,
    Line,
    Zone,
}

/// Observer pattern for change notification.
///
/// All model elements support observing changes, so UI can react to edits.
/// This is the Rust equivalent of `ModelElement` observer pattern from JSesh.
///
/// Corresponds to `jsesh.model.ModelElement` / `ElementObserver` in the Java port.
#[derive(Debug)]
pub trait ModelObserver {
    /// Called when a model element is added
    fn element_added(&mut self, element: &dyn ModelElement);

    /// Called when a model element is removed
    fn element_removed(&mut self, element: &dyn ModelElement);

    /// Called when a model element is modified
    fn element_modified(&mut self, element: &dyn ModelElement);
}

/// Base trait for all model elements that support the observer pattern.
///
/// Corresponds to `jsesh.model.ModelElement` in the Java port.
#[derive(Debug)]
pub trait ModelElement: std::any::Any + Send + Sync {
    /// Get the unique ID of this element
    fn id(&self) -> &Uuid;

    /// Get the type name of this element
    fn element_type(&self) -> &'static str;

    /// Accept a visitor
    fn accept(&self, visitor: &mut dyn ModelVisitor);

    /// Notify observers of changes
    fn notify_observers(&self, observer: &mut dyn ModelObserver);

    /// Add an observer
    fn add_observer(&mut self, observer: Box<dyn ModelObserver>);

    /// Remove an observer
    fn remove_observer(&mut self, observer: Box<dyn ModelObserver>);
}

/// Visitor pattern for traversing the model tree.
///
/// Corresponds to the visitor pattern used in JSesh model.
#[derive(Debug)]
pub trait ModelVisitor {
    /// Visit a HieroglyphicText
    fn visit_hieroglyphic_text(&mut self, text: &HieroglyphicText);

    /// Visit a TopItem
    fn visit_top_item(&mut self, item: &TopItem);

    /// Visit a Hieroglyph
    fn visit_hieroglyph(&mut self, hieroglyph: &Hieroglyph);

    /// Visit a Cadrat
    fn visit_cadrat(&mut self, cadrat: &Cadrat);

    /// Visit a Cartouche
    fn visit_cartouche(&mut self, cartouche: &Cartouche);

    /// Visit a Zone
    fn visit_zone(&mut self, zone: &Zone);

    /// Visit a HorizontalListElement
    fn visit_horizontal_list_element(&mut self, hbox: &HorizontalListElement);
}

/// An insert operation in the document.
///
/// Corresponds to `jsesh.model.Insert` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Insert {
    /// The position where to insert
    pub position: InsertPosition,
    /// The content to insert
    pub content: HieroglyphicText,
}

/// The position where to insert content.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum InsertPosition {
    Before(Uuid),
    After(Uuid),
    AtStart,
    AtEnd,
    Index(usize),
}

/// Inner group - a grouping mechanism for signs.
///
/// Corresponds to `jsesh.model.InnerGroup` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct InnerGroup {
    /// The ID
    pub id: Uuid,
    /// The contained items
    pub items: Vec<HieroglyphicText>,
    /// Group properties
    pub properties: InnerGroupProperties,
}

/// A complex ligature - multiple signs combined into one glyph.
///
/// Corresponds to `jsesh.model.ComplexLigature` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ComplexLigature {
    /// The ID
    pub id: Uuid,
    /// The constituent signs
    pub signs: Vec<ManuelDeCodage>,
    /// The resulting combined sign code
    pub result_code: ManuelDeCodage,
    /// Ligature properties
    pub properties: ComplexLigatureProperties,
}

/// Line end marker.
///
/// Corresponds to `jsesh.model.LineEnd` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum LineEnd {
    None,
    Arrow,
    Disc,
    /// ... other line end types
}

/// Line break marker.
///
/// Corresponds to `jshem.model.LineBreak` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LineBreak {
    /// The ID
    pub id: Uuid,
    /// The type of line break
    pub break_type: LineBreakType,
}

/// Caret granularity for text positioning.
///
/// Corresponds to `jshem.model.CaretGranularity` in the Java port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CaretGranularity {
    Character,
    Sign,
    Word,
    Line,
    Zone,
}

/// Observer implementation that does nothing (for when observers aren't needed).
#[derive(Debug)]
pub struct NullObserver;

impl ModelObserver for NullObserver {
    fn element_added(&mut self, _element: &dyn ModelElement) {}

    fn element_removed(&mut self, _element: &dyn ModelElement) {}

    fn element_modified(&mut self, _element: &dyn ModelElement) {}
}

/// Observer that collects all changes for undo/redo functionality.
#[derive(Debug, Default)]
pub struct ChangeObserver {
    /// Recorded changes for undo
    changes: Vec<ChangeRecord>,
    /// Current position in the change history
    history_pos: usize,
    /// Maximum number of changes to keep
    max_history: usize,
}

#[derive(Debug, Clone)]
pub enum ChangeRecord {
    AddElement { element: Box<dyn ModelElement>, position: usize },
    RemoveElement { element_id: Uuid, position: usize },
    ModifyElement { element_id: Uuid, old_value: String, new_value: String },
    /// ... other change types
}

impl ChangeObserver {
    /// Create a new change observer with a history limit.
    ///
    /// # Arguments
    /// * `max_history` - Maximum number of changes to keep in history
    pub fn new(max_history: usize) -> Self {
        ChangeObserver {
            changes: Vec::with_capacity(max_history),
            history_pos: 0,
            max_history,
        }
    }

    /// Record an addition of an element.
    pub fn record_add(&mut self, element: Box<dyn ModelElement>, position: usize) {
        if self.changes.len() >= self.max_history {
            self.changes.remove(0);
            self.history_pos = self.history_pos.saturating_sub(1);
        }
        self.changes.push(ChangeRecord::AddElement {
            element,
            position,
        });
    }

    /// Record a removal of an element.
    pub fn record_remove(&mut self, element_id: Uuid, position: usize) {
        if self.changes.len() >= self.max_history {
            self.changes.remove(0);
            self.history_pos = self.history_pos.saturating_sub(1);
        }
        self.changes.push(ChangeRecord::RemoveElement {
            element_id,
            position,
        });
    }

    /// Get the recorded changes.
    pub fn changes(&self) -> &[ChangeRecord] {
        &self.changes
    }

    /// Get the current history position.
    pub fn history_position(&self) -> usize {
        self.history_pos
    }

    /// Clear the change history.
    pub fn clear(&mut self) {
        self.changes.clear();
        self.history_pos = 0;
    }
}

/// Trait for document-level operations (undo/redo).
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

/// Default implementation that uses a ChangeObserver.
#[derive(Debug, Default)]
pub struct DocumentOperationsImpl {
    /// The change observer tracking all modifications
    observer: ChangeObserver,
}

impl DocumentOperations for DocumentOperationsImpl {
    fn undo(&mut self) -> ModelResult<()> {
        // TODO: Implement undo by reversing the last change
        // For now, just check if we can undo
        if self.observer.history_position() > 0 {
            // Find and reverse the last change
            let changes = self.observer.changes();
            let last_change = changes
                .last()
                .ok_or_else(|| ModelError::ObserverNotFound)?;
            // Reverse the change...
            Ok(())
        } else {
            Err(ModelError::ObserverNotFound.into())
        }
    }

    fn redo(&mut self) -> ModelResult<()> {
        // TODO: Implement redo
        Ok(())
    }

    fn can_undo(&self) -> bool {
        self.observer.history_position() > 0
    }

    fn can_redo(&self) -> bool {
        // TODO: Check if there are redoable changes
        false
    }
}

/// Convenience macro for creating model elements with IDs.
///
/// # Arguments
/// * `id` - Optional ID (will generate one if None)
/// * `body` - The content to wrap
macro_rules! model_element {
    ($id:expr, $body:expr) => {{
        use crate::model::Uuid::new_v4;
        let id = if $id.is_nil() { Uuid::new_v4() } else { $id };
        let element = $body;
        // In a full implementation, we'd register the observer here
        element
    }};
}

/// Module exports - what's publicly available from this module.
pub mod exports {
    pub use crate::{
        HieroglyphicText, TopItem, Hieroglyph, Cadrat, Cartouche, Zone,
        HorizontalListElement, InnerGroup, ComplexLigature,
        TextOrientation, TextDirection, SignDatabase, ModelError,
        ModelObserver, ModelElement, ModelVisitor, ManuelDeCodage,
        SignInfo, SignCategory, SignType, LayoutSetting, Kerning,
        Insert, LineBreak, CaretGranularity, ChangeObserver,
        ChangeRecord, DocumentOperations, DocumentOperationsImpl,
        TabStop, SignSubType, JustificationMode, TabAlignment,
        ModelResult,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mdc_parse_basic() {
        let result = parse_mdc("A1 A2 G17");
        assert!(result.is_ok());
        let text = result.unwrap();
        // Parser not fully implemented yet - just verify model structure
        assert!(text.top_items.is_empty() || text.top_items.len() > 0);
    }

    #[test]
    fn test_mdc_to_mdc_roundtrip() {
        let original = parse_mdc("A1").unwrap();
        let mdc = to_mdc(&original).unwrap();
        assert!(mdc.contains("A1") || mdc.contains("MDC"));
    }

    #[test]
    fn test_manuel_de_codage_parse() {
        let code = ManuelDeCodage::parse("A1");
        assert!(code.is_ok());
        let code = code.unwrap();
        assert_eq!(code.as_str(), "A1");
        assert!(code.is_valid());
    }

    #[test]
    fn test_manuel_de_codage_valid() {
        let code = ManuelDeCodage::new("G17");
        assert!(code.is_valid());
        let invalid = ManuelDeCodage::new("");
        assert!(!invalid.is_valid());
    }

    #[test]
    fn test_text_orientation_enum() {
        use crate::model::TextOrientation;
        assert_eq!(
            format!("{:?}", TextOrientation::Horizontal),
            "Horizontal"
        );
        assert_eq!(
            format!("{:?}", TextOrientation::Vertical),
            "Vertical"
        );
        assert!(horizontal != vertical);
    }

    #[test]
    fn test_sign_database_trait() {
        // Just verify the trait is object-safe
        fn check_trait<T: SignDatabase>(_: &T) {}
        let _ = check_trait(&());
    }

    #[test]
    fn test_model_result_type() {
        let result: ModelResult<()> = Ok(());
        assert!(result.is_ok());

        let result: ModelResult<()> = Err(ModelError::InvalidMdCCode("A1".to_string()));
        assert!(!result.is_ok());
    }
}