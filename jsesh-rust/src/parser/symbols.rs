//! MdC lexer symbols and sign-code helpers.
//!
//! Mirror of `jsesh.parser.lexer.symbols` (Java) and
//! `jsesh-js/packages/core/src/parser/symbols.ts`: the public symbol codes and
//! value types produced by the full [`crate::parser::lexer::MdcLexer`].
//!
//! The codes travel through the parser layer as plain strings so that the
//! lexer/parser stay free of any document-model dependency.

use serde::{Deserialize, Serialize};

/// Characters that separate a compound MdC sign token into several signs
/// (legacy simple tokenizer; e.g. the compound `A1-A2-G17`).
pub const COMPOUND_SEPARATORS: &[char] = &['-', '*', ':', '&'];

/// Split a compound sign token into its constituent sign codes.
///
/// Example: `"A1-A2-G17"` -> `["A1", "A2", "G17"]`.
pub fn split_compound(token: &str) -> Vec<String> {
    token
        .split(COMPOUND_SEPARATORS)
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty())
        .collect()
}

/// A lexer-level MdC symbol code (`jsesh.parser.lexer.symbols.MdcSymbolCode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MdcSymbolCode {
    PageEnd,
    LineEnd,
    AbsoluteTab,
    Tab,
    #[serde(rename = "HRULE")]
    HRule,
    Zone,
    Quadrat,
    Insert,
    Stack,
    #[serde(rename = "HKERN")]
    HKern,
    #[serde(rename = "VKERN")]
    VKern,
    /// `%haplography`, or the legacy `^-..-^` (the value is then its size).
    Haplography,
    /// `%lacuna`, or the legacy `?-..-?` (the value is then its size).
    Lacuna,
    StartHieroglyphs,
    TextSuper,
    WordEnd,
    SentenceEnd,
    Separator,
    Toggle,
    Shading,
    Colon,
    Star,
    OpenBrace,
    BeginOldCartouche,
    BeginCartouche,
    EndCartouche,
    BeginPhil,
    EndPhil,
    #[serde(rename = "LPAREN")]
    LParen,
    #[serde(rename = "RPAREN")]
    RParen,
    Overwrite,
    Amp,
    Grammar,
    Modifier,
    Hieroglyph,
    DoubleAmp,
    LigAfter,
    LigBefore,
    DoubleLeftCurly,
    DoubleRightCurly,
    CloseBrace,
    Comma,
    Equal,
    Integer,
    Identifier,
    Text,
    Unknown,
    Eof,
}

/// The kind of a philological bracket (`[[...]]` and friends).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PhilologyKind {
    ErasedSigns,
    EditorSuperfluous,
    PreviouslyReadable,
    ScribeAddition,
    EditorAddition,
    MinorAddition,
    Dubious,
}

/// A one-character toggle such as `$r`, `#b`, `?` or `^`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ToggleType {
    ShadingToggle,
    ShadingOn,
    ShadingOff,
    Red,
    Black,
    BlackRed,
    Lacuna,
    LineLacuna,
    Omit,
}

/// The plain sign subtypes (`SignSubType.Plain` in Java).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PlainSignSubType {
    MdcCode,
    RedPoint,
    BlackPoint,
    SmallText,
    HalfSpace,
    FullSpace,
    FullShade,
    VerticalShade,
    QuarterShade,
    HorizontalShade,
}

/// The `Philology` sign subtype (`SignSubType.Philology` in Java).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhilologySignSubType {
    /// Always `"Philology"`, kept so the JSON matches the Java/TypeScript AST.
    #[serde(rename = "nodeType", default = "philology_node_type")]
    pub node_type: String,
    pub kind: PhilologyKind,
    pub begin: bool,
}

fn philology_node_type() -> String {
    "Philology".to_string()
}

/// The subtype of a sign symbol: either a plain sign or a philological bracket
/// read as a sign when `philology_as_signs` is enabled (`SignSubType.Philology`
/// in Java).
///
/// Serialized like the TypeScript/Java AST: a plain subtype is a bare string
/// (`"MDC_CODE"`), a philology subtype is an object tagged `Philology`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SignSubType {
    Plain(PlainSignSubType),
    Philology(PhilologySignSubType),
}

impl SignSubType {
    /// Is this a plain MdC sign code (as opposed to a point, a space, ...)?
    pub fn is_mdc_code(&self) -> bool {
        matches!(self, SignSubType::Plain(PlainSignSubType::MdcCode))
    }
}

/// An `\name[value]` sign modifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModifierValue {
    pub name: String,
    #[serde(default)]
    pub value: Option<i32>,
}

/// A `{l<start>,<end>}` / `{L<start>,<end>}` horizontal rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HRuleValue {
    /// `l` (thin) or `L` (wide). Named `line_type` because `type` is reserved.
    #[serde(rename = "type")]
    pub line_type: char,
    pub start: i32,
    pub end: i32,
}

/// A cartouche start (`<c1`, `<c`, `<1`...) or end (`>`, `c1>`, `1>`...) part.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CartoucheValue {
    /// The cartouche type letter (`c`, `s`, `h`, `f`, `g`). Named `type_code`
    /// because `type` is reserved in Rust.
    #[serde(rename = "type")]
    pub type_code: char,
    pub part: u8,
}

/// A legacy cartouche start (`<`, `<S`, `<Sb`...).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OldCartoucheValue {
    pub code: char,
    pub part: char,
}

/// An alphabetic text block (`+btext`, `+ttext`, `++...`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlphabeticTextValue {
    pub code: char,
    pub text: String,
}

/// The value carried by an [`MdcSymbol`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SymbolValue {
    None,
    Integer(i32),
    /// Alphabetic text block (`+b...`) with its script code.
    Alphabetic(AlphabeticTextValue),
    /// Superscript text (`|...`), with the leading bar removed.
    TextSuper(String),
    Identifier(String),
    Sign(SignSubType),
    Toggle(ToggleType),
    Shading(String),
    Modifier(ModifierValue),
    HRule(HRuleValue),
    Cartouche(CartoucheValue),
    OldCartouche(OldCartoucheValue),
    Philology(PhilologyKind),
    /// Percentage of normal line skip (`!=150%`), defaulting to 100.
    LineSkip(i32),
    /// Size of a legacy running annotation, in percents of a quadrat.
    Size(i32),
    /// Unknown single character (the token could not be interpreted).
    Unknown(String),
}

/// One symbol produced by the full MdC scanner.
///
/// `position` is the code-point offset of the symbol in the source (the Java
/// version counts code points; Rust `char` indices are code points too).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MdcSymbol {
    pub code: MdcSymbolCode,
    pub value: SymbolValue,
    pub text: String,
    pub position: usize,
}
