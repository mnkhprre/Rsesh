/// JSesh Rust Port - Core Model Module
///
/// This module provides the core data types for the JSesh hieroglyphic editor ported to Rust.
/// It mirrors the Java model structure from the original JSesh project, adapted for Rust idioms.
use serde::{Deserialize, Serialize};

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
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

/// MdC word-ending marker attached to a sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ModelWordEnding {
    #[default]
    None,
    WordEnd,
    SentenceEnd,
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
    /// `=` in MdC: a grammatical (philological) sign.
    #[serde(default)]
    pub is_grammar: bool,
    /// Position in the document
    pub position: HieroglyphPosition,
    /// Modifiers (rotation, shading, etc.) - Phase 1 expansion.
    #[serde(default)]
    pub modifiers: Vec<Modifier>,
    /// Word or sentence ending marker following this sign.
    #[serde(default)]
    pub ending_code: ModelWordEnding,
}

/// A top-level item in a hieroglyphic document.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TopItem {
    Hieroglyph(Hieroglyph),
    Cadrat(Cadrat),
    Cartouche(Cartouche),
    Zone(Zone),
    AbsoluteTab(u32),
    Tab(DynamicTab),
    HRule,
    LineBreak,
    PageBreak,
    AlphabeticText(AlphabeticText),
    RunningAnnotation(RunningAnnotation),
    ComplexLigature(ComplexLigature),
    // ---- Faz 2 model parity (additive) ----
    Superscript(Superscript),
    SubCadrat(SubCadrat),
    Ligature(Ligature),
    AbsoluteGroup(AbsoluteGroup),
    Overwrite(Overwrite),
    Insert(Insert),
    Stack(Stack),
    Kerning(Kerning),
    Philology(Philology),
    Other,
}

/// Alphabetic/latin text segment (Phase 1 model expansion).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AlphabeticText {
    pub text: String,
    #[serde(default)]
    pub script: Option<String>,
}

/// A superscript marker (`|text` in MdC).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Superscript {
    pub text: String,
}

/// Cartouche kind (Phase 1 model expansion).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum CartoucheKind {
    Normal,
    Serekh,
    Enclosure,
}

/// Cartouche frame type (`jsesh.model.constants.CartoucheType`, 5 kinds).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum CartoucheType {
    Cartouche,
    Serekh,
    Hwt,
    Castle,
    CircularEnclosure,
}

impl Default for CartoucheType {
    fn default() -> Self {
        CartoucheType::Cartouche
    }
}

/// Which part of a cartouche a bracket is (`jsesh.model.constants.CartouchePart`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum CartouchePart {
    None,
    First,
    Second,
    Third,
}

impl Default for CartouchePart {
    fn default() -> Self {
        CartouchePart::None
    }
}

/// Sign modifier placeholder (Phase 1 model expansion).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Modifier {
    pub name: String,
    #[serde(default)]
    pub value: Option<String>,
}

/// A complex ligature of multiple signs.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ComplexLigature {
    /// Unique identifier
    pub id: uuid::Uuid,
    /// Element placed before the central sign (`^^^`).
    pub before_group: Option<Box<TopItem>>,
    /// The central sign of the complex ligature.
    pub hieroglyph: Hieroglyph,
    /// Element placed after the central sign (`&&&`).
    pub after_group: Option<Box<TopItem>>,
}

/// A cadrat (filling block / quadrat group).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Cadrat {
    /// Unique identifier
    pub id: uuid::Uuid,
    /// Child items inside the cadrat (Phase 1: hieroglyphs; later groups/ligatures).
    #[serde(default)]
    pub children: Vec<TopItem>,
    /// Size of the cadrat
    #[serde(default = "default_cadrat_size")]
    pub size: f32,
    /// `#...` shading bitmask (TOP_START=1, TOP_END=2, BOTTOM_START=4, BOTTOM_END=8). Faz 2.
    #[serde(default)]
    pub shading: u8,
    /// `TopItemState`. Faz 2.
    #[serde(default)]
    pub state: TopItemState,
    /// `HBox` rows (`A1*A2` / `A1*A2:G17`); Faz 2 additive, `children` kept.
    #[serde(default)]
    pub h_boxes: Vec<HBox>,
}

/// One horizontal row inside a `Cadrat` (`jsesh.model.HBox`). Faz 2.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct HBox {
    pub elements: Vec<TopItem>,
}

/// `jsesh.model.TopItemState`. Faz 2 additive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct TopItemState {
    /// `$r`/`$b`: drawn in red.
    pub is_red: bool,
    /// `#`/shading toggle: shaded.
    pub is_shaded: bool,
}

fn default_cadrat_size() -> f32 {
    1.0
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
    /// Cartouche kind (normal/serekh/enclosure).
    #[serde(default = "default_cartouche_kind")]
    pub kind: CartoucheKind,
    /// Cartouche frame type (5 kinds). Faz 2 additive.
    #[serde(default)]
    pub cartouche_type: CartoucheType,
    /// Which part of a cartouche the opening bracket is. Faz 2 additive.
    #[serde(default)]
    pub start_part: CartouchePart,
    /// Which part of a cartouche the closing bracket is. Faz 2 additive.
    #[serde(default)]
    pub end_part: CartouchePart,
}

fn default_cartouche_kind() -> CartoucheKind {
    CartoucheKind::Normal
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
    /// Layout settings inherited from enclosing zones or the document.
    #[serde(default)]
    pub layout_settings: Vec<(String, crate::layout_settings::SettingValue)>,
    /// Scale of the zone contents, in percent; unset when `None`.
    #[serde(default)]
    pub scale: Option<i32>,
    /// Fixed zone dimensions, in percent; unset when `None`.
    #[serde(default)]
    pub width: Option<i32>,
    #[serde(default)]
    pub height: Option<i32>,
    /// Minimum tab cell spacing, in percent; unset when `None`.
    #[serde(default)]
    pub tab_gap: Option<i32>,
    /// Rule thickness between lines or columns, in percent; unset when `None`.
    #[serde(default)]
    pub separator: Option<i32>,
    #[serde(default)]
    pub frame: bool,
    #[serde(default)]
    pub fill: bool,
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

/// A dynamic `%tab`, including its requested stop and preceding-cell alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct DynamicTab {
    /// Requested stop index; zero means the next stop.
    #[serde(default)]
    pub index: u32,
    #[serde(default)]
    pub alignment: LineAlignment,
}

/// Alignment of the text cell preceding a dynamic tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LineAlignment {
    #[default]
    Start,
    End,
    Center,
    Justify,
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
    /// Annotation length in percent of a quadrat.
    #[serde(default = "default_running_annotation_percent")]
    pub percent: i32,
    /// Whether the annotation fills its tab cell or line.
    #[serde(default)]
    pub fill: bool,
}

fn default_running_annotation_percent() -> i32 {
    100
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
    /// Raw JSesh header properties (`++JSesh_xxx ... +s`) preserved for round-trip.
    /// Keys are stored without the leading `++` (e.g. `JSesh_page_direction`).
    #[serde(default)]
    pub header_properties: Vec<(String, String)>,
}

// ---- Faz 2 model parity (additive) ------------------------------------------

/// A parenthesised subgroup `(A1*A2)`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct SubCadrat {
    pub content: Vec<TopItem>,
}

/// A ligature `A1&A2`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct Ligature {
    pub hieroglyphs: Vec<Hieroglyph>,
}

/// An absolute group `A1&&A2`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct AbsoluteGroup {
    pub hieroglyphs: Vec<Hieroglyph>,
}

/// `A1##A2`: two signs drawn one over the other.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Overwrite {
    pub first: Hieroglyph,
    pub second: Hieroglyph,
}

/// `%insert[dir=...](a,b)`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Insert {
    pub direction: ModelInsertDirection,
    pub target: u8,
    pub options: Vec<(String, String)>,
    pub first_items: Vec<TopItem>,
    pub second_items: Vec<TopItem>,
}

/// `%insert` direction (`jsesh.model.constants.InsertDirection`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ModelInsertDirection {
    Start,
    End,
    Top,
    Bottom,
    TopStart,
    BottomStart,
    TopEnd,
    BottomEnd,
    Center,
}

/// `%stack(a,b)`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct Stack {
    pub first_items: Vec<TopItem>,
    pub second_items: Vec<TopItem>,
}

/// `%hkern` / `%vkern`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Kerning {
    pub axis: ModelKerningAxis,
    pub options: Vec<(String, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ModelKerningAxis {
    Horizontal,
    Vertical,
}

/// A philological bracket (`[[...]]` etc.).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct Philology {
    pub opening_kind: ModelPhilologyKind,
    pub closing_kind: ModelPhilologyKind,
    pub content: Vec<TopItem>,
}

/// `jsesh.model.constants.ModelPhilologyKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ModelPhilologyKind {
    #[default]
    ErasedSigns,
    EditorSuperfluous,
    PreviouslyReadable,
    ScribeAddition,
    EditorAddition,
    MinorAddition,
    Dubious,
}
