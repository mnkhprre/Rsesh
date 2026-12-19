use crate::shared_vocabulary::{
    CartouchePart as SharedCartouchePart, CartoucheType as SharedCartoucheType, InsertionDirection,
    KerningAxis, LineAlignment as SharedLineAlignment,
    RunningAnnotationKind as SharedRunningAnnotationKind, WordEnding,
};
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
    /// Gardiner family code (e.g., "A", "Aa", "Ff", "NL", "NU").
    #[serde(default)]
    pub family: Option<String>,
    /// Listed when variants are hidden (`b == 1` in `sign-info.json`).
    #[serde(default)]
    pub always_displayed: bool,
    /// Phonetic or semantic values (`v` in `sign-info.json`).
    #[serde(default)]
    pub values: Vec<String>,
    /// Descriptive tags (`t` in `sign-info.json`).
    #[serde(default)]
    pub tags: Vec<String>,
    /// Directly recorded variants (`var` in `sign-info.json`).
    #[serde(default)]
    pub variants: Vec<SignVariant>,
    /// Codes of signs contained within this sign (`in` in `sign-info.json`).
    #[serde(default)]
    pub contains: Vec<String>,
    /// MdC sign description (`d` in `sign-info.json`).
    #[serde(default)]
    pub description: String,
}

/// How much a variant shares the uses of its base sign (`SignVariantType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SignVariantType {
    Full,
    Partial,
    Other,
    No,
    #[default]
    Unspecified,
}

impl SignVariantType {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_uppercase().as_str() {
            "FULL" => Self::Full,
            "PARTIAL" => Self::Partial,
            "OTHER" => Self::Other,
            "NO" => Self::No,
            _ => Self::Unspecified,
        }
    }
}

/// A sign variant recorded for a `SignInfo` (`[code, type]`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SignVariant {
    pub code: String,
    #[serde(rename = "type")]
    pub variant_type: SignVariantType,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

/// Legacy model name for the shared MdC word-ending vocabulary.
pub type ModelWordEnding = WordEnding;

fn default_true() -> bool {
    true
}

/// A new random (version 4) identifier for a model element.
///
/// `Uuid::new_v4` asks the system for 16 random bytes each time, which made
/// reading a long text spend much of its time in system calls. Only the seed
/// of each thread comes from the system; the following identifiers come from
/// a SplitMix64 generator, which is enough for identifiers (they need not be
/// unpredictable, only distinct).
pub fn new_element_id() -> uuid::Uuid {
    use std::cell::Cell;
    thread_local! {
        static STATE: Cell<u64> = Cell::new({
            let seed = uuid::Uuid::new_v4().as_u128();
            (seed as u64) ^ ((seed >> 64) as u64)
        });
    }
    fn split_mix(state: &Cell<u64>) -> u64 {
        let s = state.get().wrapping_add(0x9E37_79B9_7F4A_7C15);
        state.set(s);
        let mut z = s;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    let bits = STATE.with(|state| ((split_mix(state) as u128) << 64) | split_mix(state) as u128);
    uuid::Builder::from_random_bytes(bits.to_be_bytes()).into_uuid()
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
    /// Whether this sign is a plain MdC code (numberable by `SignIdManager`).
    #[serde(default = "default_true")]
    pub is_mdc_code: bool,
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
    #[serde(default)]
    pub state: TopItemState,
}

/// A top-level item in a hieroglyphic document.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TopItem {
    Hieroglyph(Hieroglyph),
    Cadrat(Cadrat),
    Cartouche(Cartouche),
    Zone(Zone),
    AbsoluteTab(AbsoluteTab),
    Tab(DynamicTab),
    HRule(HRule),
    LineBreak(LineBreak),
    PageBreak(PageBreak),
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

impl TopItem {
    /// Returns true if this item breaks a line or page.
    pub fn is_break(&self) -> bool {
        matches!(self, TopItem::LineBreak(_) | TopItem::PageBreak(_))
    }

    /// Returns the red/shaded toggle state applied to this item in a sequence.
    ///
    /// Zones, line breaks, and page breaks carry no toggle state of their own.
    pub fn state(&self) -> TopItemState {
        match self {
            TopItem::Hieroglyph(x) => x.state,
            TopItem::Cadrat(x) => x.state,
            TopItem::Cartouche(x) => x.state,
            TopItem::Zone(_) | TopItem::LineBreak(_) | TopItem::PageBreak(_) | TopItem::Other => {
                TopItemState::default()
            }
            TopItem::AbsoluteTab(x) => x.state,
            TopItem::Tab(x) => x.state,
            TopItem::HRule(x) => x.state,
            TopItem::AlphabeticText(x) => x.state,
            TopItem::RunningAnnotation(x) => x.state,
            TopItem::ComplexLigature(x) => x.state,
            TopItem::Superscript(x) => x.state,
            TopItem::SubCadrat(x) => x.state,
            TopItem::Ligature(x) => x.state,
            TopItem::AbsoluteGroup(x) => x.state,
            TopItem::Overwrite(x) => x.state,
            TopItem::Insert(x) => x.state,
            TopItem::Stack(x) => x.state,
            TopItem::Kerning(x) => x.state,
            TopItem::Philology(x) => x.state,
        }
    }

    pub fn set_state(&mut self, state: TopItemState) {
        match self {
            TopItem::Hieroglyph(x) => x.state = state,
            TopItem::Cadrat(x) => x.state = state,
            TopItem::Cartouche(x) => x.state = state,
            TopItem::Zone(_) | TopItem::Other => {}
            TopItem::AbsoluteTab(x) => x.state = state,
            TopItem::Tab(x) => x.state = state,
            TopItem::HRule(x) => x.state = state,
            TopItem::LineBreak(x) => x.state = state,
            TopItem::PageBreak(x) => x.state = state,
            TopItem::AlphabeticText(x) => x.state = state,
            TopItem::RunningAnnotation(x) => x.state = state,
            TopItem::ComplexLigature(x) => x.state = state,
            TopItem::Superscript(x) => x.state = state,
            TopItem::SubCadrat(x) => x.state = state,
            TopItem::Ligature(x) => x.state = state,
            TopItem::AbsoluteGroup(x) => x.state = state,
            TopItem::Overwrite(x) => x.state = state,
            TopItem::Insert(x) => x.state = state,
            TopItem::Stack(x) => x.state = state,
            TopItem::Kerning(x) => x.state = state,
            TopItem::Philology(x) => x.state = state,
        }
    }
}

/// Alphabetic/latin text segment (Phase 1 model expansion).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AlphabeticText {
    pub text: String,
    #[serde(default)]
    pub script: Option<String>,
    #[serde(default)]
    pub state: TopItemState,
}

/// A superscript marker (`|text` in MdC).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Superscript {
    pub text: String,
    #[serde(default)]
    pub state: TopItemState,
}

/// `?NN` absolute tab stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AbsoluteTab {
    pub stop_pos: u32,
    #[serde(default)]
    pub state: TopItemState,
}

/// `{lA,B}` (thin) or `{LA,B}` (wide) horizontal rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HRule {
    pub line_type: char,
    pub start_pos: i32,
    pub end_pos: i32,
    #[serde(default)]
    pub state: TopItemState,
}

impl Default for HRule {
    fn default() -> Self {
        HRule {
            line_type: 'l',
            start_pos: 0,
            end_pos: 100,
            state: TopItemState::default(),
        }
    }
}

/// `!`, `!=NN%`, or `![align=...]` line break.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineBreak {
    #[serde(default = "default_line_spacing")]
    pub spacing: i32,
    #[serde(default)]
    pub alignment: LineAlignment,
    #[serde(default)]
    pub state: TopItemState,
}

fn default_line_spacing() -> i32 {
    100
}

impl Default for LineBreak {
    fn default() -> Self {
        LineBreak {
            spacing: 100,
            alignment: LineAlignment::Start,
            state: TopItemState::default(),
        }
    }
}

/// `!!` or `!![align=...]` page break.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PageBreak {
    #[serde(default)]
    pub alignment: LineAlignment,
    #[serde(default)]
    pub state: TopItemState,
}

/// Cartouche kind (Phase 1 model expansion).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum CartoucheKind {
    Normal,
    Serekh,
    Enclosure,
}

/// Cartouche frame type (`jsesh.model.constants.CartoucheType`, 5 kinds).
pub type CartoucheType = SharedCartoucheType;

/// Which part of a cartouche a bracket is (`jsesh.model.constants.CartouchePart`).
pub type CartouchePart = SharedCartouchePart;

/// Sign modifier placeholder (Phase 1 model expansion).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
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
    #[serde(default)]
    pub state: TopItemState,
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

impl Cadrat {
    pub fn contains_kerning(&self) -> bool {
        self.h_boxes
            .iter()
            .any(|hbox| hbox.elements.iter().any(|e| matches!(e, TopItem::Kerning(_))))
    }

    fn useless_sub_cadrat_content(&self) -> Option<Cadrat> {
        if self.h_boxes.len() != 1 || self.h_boxes[0].elements.len() != 1 {
            return None;
        }
        let TopItem::SubCadrat(sub) = &self.h_boxes[0].elements[0] else {
            return None;
        };
        if sub.content.len() != 1 {
            return None;
        }
        let TopItem::Cadrat(inner) = &sub.content[0] else {
            return None;
        };
        if self.shading != 0 && inner.shading != 0 && self.shading != inner.shading {
            return None;
        }
        let mut result = inner.clone();
        if inner.shading == 0 {
            result.shading = self.shading;
        }
        Some(result.useless_sub_cadrat_content().unwrap_or(result))
    }

    fn flattenable_content(element: &TopItem) -> Option<Cadrat> {
        let TopItem::SubCadrat(sub) = element else {
            return None;
        };
        if sub.content.len() != 1 {
            return None;
        }
        match &sub.content[0] {
            TopItem::Cadrat(inner) => {
                if inner.shading != 0 || inner.contains_kerning() {
                    return None;
                }
                Some(
                    inner
                        .without_useless_sub_cadrats()
                        .unwrap_or_else(|| inner.clone()),
                )
            }
            TopItem::Kerning(_) | TopItem::AlphabeticText(_) => None,
            TopItem::SubCadrat(_) => {
                if let Some(nested) = Self::flattenable_content(&sub.content[0]) {
                    return Some(nested);
                }
                let item = sub.content[0].clone();
                Some(Cadrat {
                    id: new_element_id(),
                    children: vec![item.clone()],
                    size: 1.0,
                    shading: 0,
                    state: TopItemState::default(),
                    h_boxes: vec![HBox {
                        elements: vec![item],
                    }],
                })
            }
            other => {
                let item = other.clone();
                Some(Cadrat {
                    id: new_element_id(),
                    children: vec![item.clone()],
                    size: 1.0,
                    shading: 0,
                    state: TopItemState::default(),
                    h_boxes: vec![HBox {
                        elements: vec![item],
                    }],
                })
            }
        }
    }

    /// Returns a simplified copy of this cadrat with redundant sub-cadrats
    /// removed, mirroring `Cadrat.withoutUselessSubCadrats` in JSesh.
    pub fn without_useless_sub_cadrats(&self) -> Option<Cadrat> {
        let current = self.useless_sub_cadrat_content();
        let current_ref = current.as_ref().unwrap_or(self);
        let mut changed = current.is_some();
        let mut new_h_boxes = Vec::with_capacity(current_ref.h_boxes.len());

        for row in &current_ref.h_boxes {
            let mut elements = Some(Vec::with_capacity(row.elements.len()));
            for element in &row.elements {
                if let Some(content) = Self::flattenable_content(element) {
                    if row.elements.len() == 1 {
                        changed = true;
                        new_h_boxes.extend(content.h_boxes);
                        elements = None;
                        break;
                    } else if content.h_boxes.len() == 1 {
                        changed = true;
                        if let Some(elems) = &mut elements {
                            elems.extend(content.h_boxes[0].elements.iter().cloned());
                        }
                        continue;
                    }
                }
                if let Some(elems) = &mut elements {
                    elems.push(element.clone());
                }
            }
            if let Some(elems) = elements {
                new_h_boxes.push(HBox { elements: elems });
            }
        }

        if !changed {
            return None;
        }
        let children = new_h_boxes
            .iter()
            .flat_map(|hbox| hbox.elements.iter().cloned())
            .collect();
        Some(Cadrat {
            id: current_ref.id,
            children,
            size: current_ref.size,
            shading: current_ref.shading,
            state: current_ref.state,
            h_boxes: new_h_boxes,
        })
    }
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
    #[serde(default)]
    pub fill: bool,
    #[serde(default)]
    pub state: TopItemState,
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

/// Value for [`DynamicTab::index`] when the tab follows the previous stop automatically.
pub const TAB_AUTO: u32 = 0;

/// A dynamic `%tab`, including its requested stop and preceding-cell alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct DynamicTab {
    /// Requested stop index; zero means the next stop.
    #[serde(default)]
    pub index: u32,
    #[serde(default)]
    pub alignment: LineAlignment,
    #[serde(default)]
    pub state: TopItemState,
}

impl DynamicTab {
    /// The stop index a tab jumps to when the previous tab of the line is at `previous`.
    pub fn resolve_index(index: u32, previous: u32) -> u32 {
        if index > previous {
            index
        } else {
            previous + 1
        }
    }

    pub fn has_explicit_index(&self) -> bool {
        self.index != TAB_AUTO
    }

    pub fn with_index(&self, index: u32) -> Self {
        Self { index, ..*self }
    }

    pub fn with_alignment(&self, alignment: LineAlignment) -> Self {
        Self { alignment, ..*self }
    }
}

/// Alignment of the text cell preceding a dynamic tab.
pub type LineAlignment = SharedLineAlignment;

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
    #[serde(default)]
    pub state: TopItemState,
}

fn default_running_annotation_percent() -> i32 {
    100
}

/// Legacy model name for the shared running-annotation vocabulary.
pub type RunningAnnotationKind = SharedRunningAnnotationKind;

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
    #[serde(default)]
    pub state: TopItemState,
}

/// A ligature `A1&A2`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct Ligature {
    pub hieroglyphs: Vec<Hieroglyph>,
    #[serde(default)]
    pub state: TopItemState,
}

/// An absolute group `A1**A2`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct AbsoluteGroup {
    pub hieroglyphs: Vec<Hieroglyph>,
    #[serde(default)]
    pub state: TopItemState,
}

/// `A1##A2`: two signs drawn one over the other.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Overwrite {
    pub first: Hieroglyph,
    pub second: Hieroglyph,
    #[serde(default)]
    pub state: TopItemState,
}

/// `%insert[dir=...](a,b)`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Insert {
    pub direction: InsertionDirection,
    pub target: u8,
    pub options: Vec<(String, String)>,
    pub first_items: Vec<TopItem>,
    pub second_items: Vec<TopItem>,
    #[serde(default)]
    pub state: TopItemState,
}

/// Legacy model name for the shared insertion-direction vocabulary.
pub type ModelInsertDirection = InsertionDirection;

/// `%stack(a,b)`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct Stack {
    pub first_items: Vec<TopItem>,
    pub second_items: Vec<TopItem>,
    #[serde(default)]
    pub state: TopItemState,
}

/// `%hkern` / `%vkern`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Kerning {
    pub axis: KerningAxis,
    pub options: Vec<(String, String)>,
    #[serde(default)]
    pub state: TopItemState,
}

/// Legacy model name for the shared kerning-axis vocabulary.
pub type ModelKerningAxis = KerningAxis;

/// A philological bracket (`[[...]]` etc.).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct Philology {
    pub opening_kind: ModelPhilologyKind,
    pub closing_kind: ModelPhilologyKind,
    pub content: Vec<TopItem>,
    #[serde(default)]
    pub state: TopItemState,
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
