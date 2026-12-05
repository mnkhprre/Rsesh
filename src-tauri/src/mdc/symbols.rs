//! Lexer-level symbols: faithful Rust port of `jsesh.parser.lexer.symbols`
//! and `jsesh-js/packages/core/src/parser/symbols.ts`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MdcSymbolCode {
    PageEnd,
    LineEnd,
    AbsoluteTab,
    Tab,
    HRule,
    Zone,
    Quadrat,
    Insert,
    Stack,
    HKern,
    VKern,
    Haplography,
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
    LParen,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SignSubType {
    Plain(PlainSignSubType),
    Philology {
        #[serde(rename = "nodeType")]
        node_type: String,
        kind: PhilologyKind,
        begin: bool,
    },
}

impl SignSubType {
    pub fn philology(kind: PhilologyKind, begin: bool) -> Self {
        Self::Philology {
            node_type: "Philology".to_string(),
            kind,
            begin,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CartoucheType {
    Cartouche,
    Serekh,
    Hwt,
    Castle,
    CircularEnclosure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CartouchePart {
    None,
    First,
    Second,
    Third,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WordEnding {
    None,
    WordEnd,
    SentenceEnd,
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum KerningAxis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RunningAnnotationKind {
    Haplography,
    Lacuna,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SymbolValue {
    None,
    Int(i32),
    Str(String),
    Toggle(ToggleType),
    Philology(PhilologyKind),
    AlphabeticText { code: String, text: String },
    Cartouche { code: String, part: i32 },
    OldCartoucheStart { code: String, part: String },
    HRule { line_type: String, start: i32, end: i32 },
    Sign { subtype: SignSubType, text: String },
    Modifier { name: String, value: Option<i32> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MdcSymbol {
    pub code: MdcSymbolCode,
    pub value: SymbolValue,
    pub text: String,
    pub position: usize,
}
