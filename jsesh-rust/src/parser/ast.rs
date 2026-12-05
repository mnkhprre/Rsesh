//! Literal AST of a Manuel de Codage text.
//!
//! Port of `jsesh.parser.ast` (Java) and
//! `jsesh-js/packages/core/src/parser/ast.ts`. This is the *literal* parse
//! tree: it shares no type with the document model (`crate::model`). The
//! [`crate::mdcreader`] layer bridges the two, as in Java.

use serde::{Deserialize, Serialize};

use crate::parser::symbols::{PhilologyKind, SignSubType, ToggleType};

/// The kind of frame drawn around a cartouche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AstCartoucheType {
    Cartouche,
    Serekh,
    Hwt,
    Castle,
    CircularEnclosure,
}

/// Which part of a cartouche a bracket is (`<c1`, `1>`, ...).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AstCartouchePart {
    None,
    First,
    Second,
    Third,
}

/// How a sign ends a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WordEnding {
    None,
    WordEnd,
    SentenceEnd,
}

/// Where `%insert` puts its first argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InsertDirection {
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

/// Whether a running annotation is a haplography or a lacuna.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AstRunningAnnotationKind {
    Haplography,
    Lacuna,
}

/// The axis of a `%hkern` / `%vkern` operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum KerningAxis {
    Horizontal,
    Vertical,
}

/// The value of an option in an option list (`[dir=end]`, `[fill]`, ...).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "nodeType")]
pub enum AstOptionValue {
    Flag,
    Text { value: String },
    Int { value: i32 },
}

/// One `name` or `name=value` option.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstOption {
    pub name: String,
    pub value: AstOptionValue,
}

/// The raw options given between brackets (empty if none).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstOptionList {
    pub options: Vec<AstOption>,
}

impl AstOptionList {
    pub fn is_empty(&self) -> bool {
        self.options.is_empty()
    }
}

/// An `\name` or `\name123` sign modifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstModifier {
    pub name: String,
    #[serde(default)]
    pub value: Option<i32>,
}

/// The modifiers attached to a sign.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstModifierList {
    pub modifiers: Vec<AstModifier>,
}

/// A single hieroglyph sign as written in the source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstHieroglyph {
    pub is_grammar: bool,
    /// The sign subtype (MdC code, point, space, philological bracket, ...).
    #[serde(rename = "type")]
    pub sign_type: SignSubType,
    /// The MdC code (or the raw token text for points, spaces and small text).
    pub code: String,
    pub modifiers: AstModifierList,
    pub ending_code: WordEnding,
    pub x: i32,
    pub y: i32,
    pub scale: i32,
}

/// A ligature of several signs (`A1&A2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstLigature {
    pub hieroglyphs: Vec<AstHieroglyph>,
}

/// An absolute group (`A1&&A2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstAbsoluteGroup {
    pub hieroglyphs: Vec<AstHieroglyph>,
}

/// Two signs drawn one over the other (`A1##A2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstOverwrite {
    pub first: AstHieroglyph,
    pub second: AstHieroglyph,
}

/// A parenthesised subgroup (`(A1*A2)`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstSubCadrat {
    pub content: AstBasicItemList,
}

/// A philological bracket (`[[...]]` and friends).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstPhilology {
    pub opening_kind: PhilologyKind,
    pub closing_kind: PhilologyKind,
    pub content: AstBasicItemList,
}

/// A cartouche (oval frame) and its content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstCartouche {
    #[serde(rename = "type")]
    pub cartouche_type: AstCartoucheType,
    pub start_part: AstCartouchePart,
    pub end_part: AstCartouchePart,
    pub content: AstBasicItemList,
    pub options: AstOptionList,
}

/// `%insert[dir=...](first,second)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstInsert {
    pub direction: InsertDirection,
    /// Which argument is the target: `1` (the default) or `2`.
    pub target: u8,
    /// The other options; `dir` and `target` are not among them.
    pub options: AstOptionList,
    pub first_items: AstBasicItemList,
    pub second_items: AstBasicItemList,
}

/// `%stack(first,second)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstStack {
    pub first_items: AstBasicItemList,
    pub second_items: AstBasicItemList,
}

/// A `%hkern` / `%vkern` operator.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstKerning {
    pub axis: KerningAxis,
    pub options: AstOptionList,
}

/// A complex ligature (`A1^^A2&&&A3`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstComplexLigature {
    pub before_group: Option<Box<AstInnerGroup>>,
    pub hieroglyph: AstHieroglyph,
    pub after_group: Option<Box<AstInnerGroup>>,
}

/// Everything that can appear inside an `AstHBox` (an inner group or a
/// complex ligature).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "nodeType")]
pub enum AstInnerGroup {
    Hieroglyph(AstHieroglyph),
    Cartouche(AstCartouche),
    Ligature(AstLigature),
    SubCadrat(AstSubCadrat),
    Overwrite(AstOverwrite),
    Philology(AstPhilology),
    AbsoluteGroup(AstAbsoluteGroup),
    Insert(AstInsert),
    Stack(AstStack),
    Kerning(AstKerning),
    ComplexLigature(AstComplexLigature),
}

/// A horizontal row of signs (`A1*A2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstHBox {
    pub elements: Vec<AstInnerGroup>,
}

/// A quadrat: one or more horizontal rows (`A1*A2:G17`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstCadrat {
    pub h_boxes: Vec<AstHBox>,
    pub shading: i32,
    pub options: Option<AstOptionList>,
}

/// A block of alphabetic text (`+btext`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstAlphabeticText {
    pub script_code: String,
    pub text: String,
}

/// `+s`: switches back to hieroglyphic text.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AstStartHieroglyphicText {}

/// A `$r`, `$b`, `?`, `^`... toggle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstToggle {
    pub toggle_type: ToggleType,
}

/// A superscript (`|text`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstSuperscript {
    pub text: String,
}

/// A line break (`!`, `!=200%`, `![align=center]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstLineBreak {
    pub skip: i32,
    pub options: AstOptionList,
}

/// A page break (`!!`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstPageBreak {
    pub options: AstOptionList,
}

/// `?N`: an absolute tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstAbsoluteTab {
    pub stop_width: i32,
}

/// `%tab` with its options.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstTab {
    pub options: AstOptionList,
}

/// `{l10,20}` / `{L10,20}`: a horizontal rule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstHRule {
    pub line_type: char,
    pub start_pos: i32,
    pub end_pos: i32,
}

/// `%haplography`, `%lacuna`, or their legacy forms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstRunningAnnotation {
    pub kind: AstRunningAnnotationKind,
    pub options: AstOptionList,
}

/// `%zone[options](content)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstZone {
    pub options: AstOptionList,
    pub list: AstTopItemList,
}

/// Items which can appear at the top level of a document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "nodeType")]
pub enum AstTopItem {
    Cadrat(AstCadrat),
    AlphabeticText(AstAlphabeticText),
    StartHieroglyphicText(AstStartHieroglyphicText),
    Toggle(AstToggle),
    Superscript(AstSuperscript),
    LineBreak(AstLineBreak),
    PageBreak(AstPageBreak),
    AbsoluteTab(AstAbsoluteTab),
    Tab(AstTab),
    HRule(AstHRule),
    Zone(AstZone),
    RunningAnnotation(AstRunningAnnotation),
}

/// Items which can appear inside a cartouche, a subgroup or a zone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "nodeType")]
pub enum AstBasicItem {
    Cadrat(AstCadrat),
    AlphabeticText(AstAlphabeticText),
    StartHieroglyphicText(AstStartHieroglyphicText),
    Toggle(AstToggle),
}

/// A list of [`AstTopItem`].
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstTopItemList {
    pub items: Vec<AstTopItem>,
}

/// A list of [`AstBasicItem`].
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstBasicItemList {
    pub items: Vec<AstBasicItem>,
}

/// The root of the literal MdC document.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstDocument {
    pub top_items: AstTopItemList,
}

// ---- Helpers on option lists (methods of the Java record) -------------------

impl AstOptionList {
    /// The last `Text` option called `name`, or `default`.
    pub fn option_string(&self, name: &str, default: Option<&str>) -> Option<String> {
        let mut result = default.map(str::to_string);
        for option in &self.options {
            if option.name == name {
                if let AstOptionValue::Text { value } = &option.value {
                    result = Some(value.clone());
                }
            }
        }
        result
    }

    /// The last `Int` option called `name`, or `default`.
    pub fn option_int(&self, name: &str, default: i32) -> i32 {
        let mut result = default;
        for option in &self.options {
            if option.name == name {
                if let AstOptionValue::Int { value } = option.value {
                    result = value;
                }
            }
        }
        result
    }

    pub fn has_option(&self, name: &str) -> bool {
        self.options.iter().any(|o| o.name == name)
    }

    /// A copy of this list without the options called `name`.
    pub fn options_without(&self, name: &str) -> AstOptionList {
        AstOptionList {
            options: self
                .options
                .iter()
                .filter(|o| o.name != name)
                .cloned()
                .collect(),
        }
    }
}
