//! Literal AST of a Manuel de Codage text.
//!
//! Port of `jsesh.parser.ast` (Java) and
//! `jsesh-js/packages/core/src/parser/ast.ts`. This is the *literal* parse
//! tree: it shares no type with the document model (`crate::model`). The
//! [`crate::mdcreader`] layer bridges the two, as in Java.

use serde::{Deserialize, Serialize};

use crate::parser::symbols::{PhilologyKind, SignSubType, ToggleType};
pub use crate::shared_vocabulary::{
    CartouchePart as AstCartouchePart, CartoucheType as AstCartoucheType,
    InsertionDirection as InsertDirection, KerningAxis,
    RunningAnnotationKind as AstRunningAnnotationKind, WordEnding,
};

/// The value of an option in an option list (`[dir=end]`, `[fill]`, ...).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "nodeType")]
pub enum AstOptionValue {
    Flag,
    Text { value: String },
    Int { value: i32 },
}

/// One `name` or `name=value` option.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstOption {
    pub name: String,
    pub value: AstOptionValue,
}

/// The raw options given between brackets (empty if none).
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstModifier {
    pub name: String,
    #[serde(default)]
    pub value: Option<i32>,
}

/// The modifiers attached to a sign.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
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
    #[serde(serialize_with = "serialize_hieroglyph_nodes")]
    pub hieroglyphs: Vec<AstHieroglyph>,
}

/// An absolute group (`A1&&A2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstAbsoluteGroup {
    #[serde(serialize_with = "serialize_hieroglyph_nodes")]
    pub hieroglyphs: Vec<AstHieroglyph>,
}

/// Two signs drawn one over the other (`A1##A2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstOverwrite {
    #[serde(serialize_with = "serialize_hieroglyph_node")]
    pub first: AstHieroglyph,
    #[serde(serialize_with = "serialize_hieroglyph_node")]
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
    #[serde(serialize_with = "serialize_hieroglyph_node")]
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
#[derive(Debug, Clone, PartialEq, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstTopItemList {
    pub items: Vec<AstTopItem>,
}

/// A list of [`AstBasicItem`].
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstBasicItemList {
    pub items: Vec<AstBasicItem>,
}

/// The root of the literal MdC document.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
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

// ---- Java-compatible JSON for the list/option records -----------------------
// Java's `ExportFixtures` writer emits every `Ast*` record as an object whose
// `nodeType` is the record name without the `Ast` prefix, followed by the
// record components. Enums use `#[serde(tag = "nodeType")]`; the plain records
// below need the field injected explicitly.

macro_rules! ast_record_serialize {
    ($ty:ty, $node:literal, $count:literal, $($field:literal => $accessor:ident),+ $(,)?) => {
        impl serde::Serialize for $ty {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: serde::Serializer,
            {
                use serde::ser::SerializeStruct;
                let mut state = serializer.serialize_struct($node, $count)?;
                state.serialize_field("nodeType", $node)?;
                $(state.serialize_field($field, &self.$accessor)?;)+
                state.end()
            }
        }
    };
}

ast_record_serialize!(AstOption, "Option", 3, "name" => name, "value" => value);
ast_record_serialize!(AstOptionList, "OptionList", 2, "options" => options);
ast_record_serialize!(AstModifier, "Modifier", 3, "name" => name, "value" => value);
ast_record_serialize!(AstModifierList, "ModifierList", 2, "modifiers" => modifiers);
ast_record_serialize!(AstTopItemList, "TopItemList", 2, "items" => items);
ast_record_serialize!(AstBasicItemList, "BasicItemList", 2, "items" => items);
ast_record_serialize!(AstDocument, "Document", 2, "topItems" => top_items);

ast_record_serialize!(AstHBox, "HBox", 2, "elements" => elements);

/// A sign, written like Java's `Json` writer: `nodeType` first, then the
/// record components. Used when a sign is nested in another record (a
/// ligature, an overwrite group...), where the enum tag does not provide the
/// `nodeType`.
struct HieroglyphNode<'a>(&'a AstHieroglyph);

impl Serialize for HieroglyphNode<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let h = self.0;
        let mut state = serializer.serialize_struct("Hieroglyph", 9)?;
        state.serialize_field("nodeType", "Hieroglyph")?;
        state.serialize_field("isGrammar", &h.is_grammar)?;
        state.serialize_field("type", &h.sign_type)?;
        state.serialize_field("code", &h.code)?;
        state.serialize_field("modifiers", &h.modifiers)?;
        state.serialize_field("endingCode", &h.ending_code)?;
        state.serialize_field("x", &h.x)?;
        state.serialize_field("y", &h.y)?;
        state.serialize_field("scale", &h.scale)?;
        state.end()
    }
}

fn serialize_hieroglyph_node<S>(h: &AstHieroglyph, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    HieroglyphNode(h).serialize(serializer)
}

fn serialize_hieroglyph_nodes<S>(list: &[AstHieroglyph], serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    use serde::ser::SerializeSeq;
    let mut seq = serializer.serialize_seq(Some(list.len()))?;
    for h in list {
        seq.serialize_element(&HieroglyphNode(h))?;
    }
    seq.end()
}
