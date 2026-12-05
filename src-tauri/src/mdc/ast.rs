//! Literal AST of a Manuel de Codage text: faithful Rust port of `jsesh.parser.ast`
//! and `jsesh-js/packages/core/src/parser/ast.ts`.
//!
//! Each node carries `nodeType` matching the Java/TypeScript golden fixture schema.

use serde::{Deserialize, Serialize};

use crate::mdc::symbols::{
    CartouchePart, CartoucheType, InsertDirection, KerningAxis, PhilologyKind,
    RunningAnnotationKind, SignSubType, ToggleType, WordEnding,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "nodeType")]
pub enum AstOptionValue {
    Flag,
    Text { value: String },
    Int { value: i32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstOption {
    pub node_type: &'static str,
    pub name: String,
    pub value: AstOptionValue,
}

impl AstOption {
    pub fn new(name: impl Into<String>, value: AstOptionValue) -> Self {
        Self {
            node_type: "Option",
            name: name.into(),
            value,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstOptionList {
    pub node_type: &'static str,
    pub options: Vec<AstOption>,
}

impl AstOptionList {
    pub fn empty() -> Self {
        Self {
            node_type: "OptionList",
            options: Vec::new(),
        }
    }

    pub fn new(options: Vec<AstOption>) -> Self {
        Self {
            node_type: "OptionList",
            options,
        }
    }

    pub fn option_string(&self, name: &str) -> Option<&str> {
        let mut result = None;
        for o in &self.options {
            if o.name == name {
                if let AstOptionValue::Text { value } = &o.value {
                    result = Some(value.as_str());
                }
            }
        }
        result
    }

    pub fn option_int(&self, name: &str, default_value: i32) -> i32 {
        let mut result = default_value;
        for o in &self.options {
            if o.name == name {
                if let AstOptionValue::Int { value } = o.value {
                    result = value;
                }
            }
        }
        result
    }

    pub fn has_option(&self, name: &str) -> bool {
        self.options.iter().any(|o| o.name == name)
    }

    pub fn without(&self, name: &str) -> Self {
        Self::new(
            self.options
                .iter()
                .filter(|o| o.name != name)
                .cloned()
                .collect(),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstModifier {
    pub node_type: &'static str,
    pub name: String,
    pub value: Option<i32>,
}

impl AstModifier {
    pub fn new(name: impl Into<String>, value: Option<i32>) -> Self {
        Self {
            node_type: "Modifier",
            name: name.into(),
            value,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstModifierList {
    pub node_type: &'static str,
    pub modifiers: Vec<AstModifier>,
}

impl AstModifierList {
    pub fn new(modifiers: Vec<AstModifier>) -> Self {
        Self {
            node_type: "ModifierList",
            modifiers,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstHieroglyph {
    pub node_type: &'static str,
    pub is_grammar: bool,
    #[serde(rename = "type")]
    pub sign_type: SignSubType,
    pub code: String,
    pub modifiers: AstModifierList,
    pub ending_code: WordEnding,
    pub x: i32,
    pub y: i32,
    pub scale: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "nodeType")]
pub enum AstInnerGroup {
    Hieroglyph(AstHieroglyph),
    Ligature {
        hieroglyphs: Vec<AstHieroglyph>,
    },
    AbsoluteGroup {
        hieroglyphs: Vec<AstHieroglyph>,
    },
    Overwrite {
        first: AstHieroglyph,
        second: AstHieroglyph,
    },
    SubCadrat {
        content: AstBasicItemList,
    },
    Philology {
        #[serde(rename = "openingKind")]
        opening_kind: PhilologyKind,
        #[serde(rename = "closingKind")]
        closing_kind: PhilologyKind,
        content: AstBasicItemList,
    },
    Cartouche {
        #[serde(rename = "type")]
        cartouche_type: CartoucheType,
        #[serde(rename = "startPart")]
        start_part: CartouchePart,
        #[serde(rename = "endPart")]
        end_part: CartouchePart,
        content: AstBasicItemList,
        options: AstOptionList,
    },
    Insert {
        direction: InsertDirection,
        target: u8,
        options: AstOptionList,
        #[serde(rename = "firstItems")]
        first_items: AstBasicItemList,
        #[serde(rename = "secondItems")]
        second_items: AstBasicItemList,
    },
    Stack {
        #[serde(rename = "firstItems")]
        first_items: AstBasicItemList,
        #[serde(rename = "secondItems")]
        second_items: AstBasicItemList,
    },
    Kerning {
        axis: KerningAxis,
        options: AstOptionList,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "nodeType")]
pub enum AstHorizontalListElement {
    Inner(AstInnerGroup),
    ComplexLigature {
        #[serde(rename = "beforeGroup")]
        before_group: Option<Box<AstInnerGroup>>,
        hieroglyph: AstHieroglyph,
        #[serde(rename = "afterGroup")]
        after_group: Option<Box<AstInnerGroup>>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstHBox {
    pub node_type: &'static str,
    pub elements: Vec<AstHorizontalListElement>,
}

impl AstHBox {
    pub fn new(elements: Vec<AstHorizontalListElement>) -> Self {
        Self {
            node_type: "HBox",
            elements,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstCadrat {
    pub node_type: &'static str,
    pub h_boxes: Vec<AstHBox>,
    pub shading: u8,
    pub options: Option<AstOptionList>,
}

impl AstCadrat {
    pub fn new(h_boxes: Vec<AstHBox>, shading: u8, options: Option<AstOptionList>) -> Self {
        Self {
            node_type: "Cadrat",
            h_boxes,
            shading,
            options,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "nodeType")]
pub enum AstBasicItem {
    Cadrat(AstCadrat),
    AlphabeticText {
        #[serde(rename = "scriptCode")]
        script_code: String,
        text: String,
    },
    StartHieroglyphicText,
    Toggle {
        #[serde(rename = "toggleType")]
        toggle_type: ToggleType,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstBasicItemList {
    pub node_type: &'static str,
    pub items: Vec<AstBasicItem>,
}

impl AstBasicItemList {
    pub fn new(items: Vec<AstBasicItem>) -> Self {
        Self {
            node_type: "BasicItemList",
            items,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "nodeType")]
pub enum AstTopItem {
    Basic(AstBasicItem),
    Superscript {
        text: String,
    },
    LineBreak {
        skip: i32,
        options: AstOptionList,
    },
    PageBreak {
        options: AstOptionList,
    },
    AbsoluteTab {
        #[serde(rename = "stopWidth")]
        stop_width: i32,
    },
    Tab {
        options: AstOptionList,
    },
    HRule {
        #[serde(rename = "lineType")]
        line_type: String,
        #[serde(rename = "startPos")]
        start_pos: i32,
        #[serde(rename = "endPos")]
        end_pos: i32,
    },
    RunningAnnotation {
        kind: RunningAnnotationKind,
        options: AstOptionList,
    },
    Zone {
        options: AstOptionList,
        list: AstTopItemList,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstTopItemList {
    pub node_type: &'static str,
    pub items: Vec<AstTopItem>,
}

impl AstTopItemList {
    pub fn new(items: Vec<AstTopItem>) -> Self {
        Self {
            node_type: "TopItemList",
            items,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstDocument {
    pub node_type: &'static str,
    pub top_items: AstTopItemList,
}

impl AstDocument {
    pub fn new(items: Vec<AstTopItem>) -> Self {
        Self {
            node_type: "Document",
            top_items: AstTopItemList::new(items),
        }
    }
}
