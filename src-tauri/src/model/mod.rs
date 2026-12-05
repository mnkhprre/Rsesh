//! Interpreted JSesh document model: faithful Rust port of `jsesh.model`
//! and `jsesh-js/packages/core/src/model/model.ts`.
//!
//! Shares no types with `mdc::ast` except the pure leaf vocabulary enums
//! (`CartoucheType`, `InsertDirection`, `KerningAxis`, `WordEnding`, etc.).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::mdc::symbols::{
    CartoucheType, InsertDirection, KerningAxis, PhilologyKind, RunningAnnotationKind, WordEnding,
};

pub const TAB_AUTO: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LineAlignment {
    Start,
    Center,
    End,
    Justify,
}

impl LineAlignment {
    pub fn from_mdc(code: &str) -> Option<Self> {
        match code {
            "start" | "left" => Some(Self::Start),
            "center" => Some(Self::Center),
            "end" | "right" => Some(Self::End),
            "justify" => Some(Self::Justify),
            _ => None,
        }
    }

    pub fn to_mdc(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Center => "center",
            Self::End => "end",
            Self::Justify => "justify",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopItemState {
    pub is_red: bool,
    pub is_shaded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Modifier {
    pub name: String,
    pub value: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModifiersList {
    pub reversed: bool,
    pub scale: i32,
    pub angle: i32,
    pub modifiers: Vec<Modifier>,
}

impl Default for ModifiersList {
    fn default() -> Self {
        Self {
            reversed: false,
            scale: 100,
            angle: 0,
            modifiers: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hieroglyph {
    pub code: String,
    pub grammar: bool,
    pub modifiers: ModifiersList,
    pub ending_code: WordEnding,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cartouche {
    #[serde(rename = "type")]
    pub cartouche_type: CartoucheType,
    pub start_part: u8,
    pub end_part: u8,
    pub fill: bool,
    pub items: Vec<BasicItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Insert {
    pub direction: InsertDirection,
    pub target: u8,
    pub dw: i32,
    pub dh: i32,
    pub first: Vec<BasicItem>,
    pub second: Vec<BasicItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stack {
    pub first: Vec<BasicItem>,
    pub second: Vec<BasicItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kerning {
    pub axis: KerningAxis,
    pub options: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum InnerGroup {
    Hieroglyph(Hieroglyph),
    Ligature {
        hieroglyphs: Vec<Hieroglyph>,
    },
    AbsoluteGroup {
        hieroglyphs: Vec<Hieroglyph>,
    },
    Overwrite {
        first: Hieroglyph,
        second: Hieroglyph,
    },
    SubCadrat {
        items: Vec<BasicItem>,
    },
    Philology {
        philology_type: PhilologyKind,
        items: Vec<BasicItem>,
    },
    Cartouche(Cartouche),
    Insert(Insert),
    Stack(Stack),
    Kerning(Kerning),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum HorizontalListElement {
    Inner(InnerGroup),
    ComplexLigature {
        before_group: Option<Box<InnerGroup>>,
        hieroglyph: Hieroglyph,
        after_group: Option<Box<InnerGroup>>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HBox {
    pub elements: Vec<HorizontalListElement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cadrat {
    pub h_boxes: Vec<HBox>,
    pub shading: u8,
}

impl Cadrat {
    /// Unwraps trivial single-item sub-cadrats (`i-(mn:n)` → `i-mn:n`), matching `Cadrat#withoutUselessSubCadrats`.
    pub fn without_useless_sub_cadrats(self) -> Self {
        if self.shading == 0 && self.h_boxes.len() == 1 && self.h_boxes[0].elements.len() == 1 {
            if let HorizontalListElement::Inner(InnerGroup::SubCadrat { items }) =
                &self.h_boxes[0].elements[0]
            {
                if items.len() == 1 {
                    if let BasicItem::Cadrat(inner) = &items[0] {
                        return inner.clone().without_useless_sub_cadrats();
                    }
                }
            }
        }
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum BasicItem {
    Cadrat(Cadrat),
    AlphabeticText {
        script_code: String,
        text: String,
    },
    Comment {
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoneParameters {
    pub options: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum TopItemBody {
    Basic(BasicItem),
    Superscript {
        text: String,
    },
    LineBreak {
        spacing: i32,
        alignment: Option<LineAlignment>,
    },
    PageBreak {
        alignment: Option<LineAlignment>,
    },
    AbsoluteTab {
        stop_width: i32,
    },
    Tab {
        stop: i32,
        alignment: Option<LineAlignment>,
    },
    HRule {
        line_type: String,
        start_pos: i32,
        end_pos: i32,
    },
    RunningAnnotation {
        annotation_kind: RunningAnnotationKind,
        percent: Option<i32>,
        fill: bool,
    },
    Zone {
        parameters: ZoneParameters,
        items: Vec<TopItem>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopItem {
    pub state: TopItemState,
    pub body: TopItemBody,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HieroglyphicText {
    pub items: Vec<TopItem>,
}

impl HieroglyphicText {
    pub fn new(items: Vec<TopItem>) -> Self {
        Self { items }
    }
}
