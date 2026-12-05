//! Builds the interpreted `HieroglyphicText` model from the literal `AstDocument`:
//! faithful Rust port of `jsesh.mdcreader.AstModelBuilder` and
//! `jsesh-js/packages/core/src/mdcreader/builder.ts`.

use std::collections::BTreeMap;

use crate::mdc::ast::{
    AstBasicItem, AstBasicItemList, AstDocument, AstHieroglyph, AstHorizontalListElement,
    AstInnerGroup, AstOptionList, AstOptionValue, AstTopItem, AstTopItemList,
};
use crate::mdc::parser::{parse_mdc, MdcSyntaxError};
use crate::mdc::symbols::{CartouchePart, ToggleType};
use crate::model::{
    BasicItem, Cadrat, Cartouche, HBox, Hieroglyph, HieroglyphicText, HorizontalListElement,
    InnerGroup, Insert, Kerning, LineAlignment, Modifier, ModifiersList, Stack, TopItem,
    TopItemBody, TopItemState, ZoneParameters, TAB_AUTO,
};

/// Parses an MdC string into an interpreted `HieroglyphicText` model.
pub fn parse_mdc_model(mdc: &str) -> Result<HieroglyphicText, MdcSyntaxError> {
    let ast = parse_mdc(mdc)?;
    Ok(build_model(&ast))
}

/// Converts a parsed `AstDocument` into a `HieroglyphicText` model.
pub fn build_model(doc: &AstDocument) -> HieroglyphicText {
    let mut builder = AstModelBuilder::default();
    HieroglyphicText::new(builder.build_top_items(&doc.top_items))
}

#[derive(Default)]
struct AstModelBuilder {
    current_state: TopItemState,
}

impl AstModelBuilder {
    fn build_top_items(&mut self, list: &AstTopItemList) -> Vec<TopItem> {
        let mut out = Vec::new();
        for item in &list.items {
            let is_zone = matches!(item, AstTopItem::Zone { .. });
            for body in self.build_top_item(item) {
                let state = if is_zone {
                    TopItemState::default()
                } else {
                    self.current_state
                };
                out.push(TopItem { state, body });
            }
        }
        out
    }

    fn build_top_item(&mut self, item: &AstTopItem) -> Vec<TopItemBody> {
        match item {
            AstTopItem::Superscript { text } => {
                let unescaped = text.replace("\\\\", "\\").replace("\\-", "-");
                vec![TopItemBody::Superscript { text: unescaped }]
            }
            AstTopItem::LineBreak { skip, options } => vec![TopItemBody::LineBreak {
                spacing: *skip,
                alignment: line_alignment_of(options),
            }],
            AstTopItem::PageBreak { options } => vec![TopItemBody::PageBreak {
                alignment: line_alignment_of(options),
            }],
            AstTopItem::AbsoluteTab { stop_width } => vec![TopItemBody::AbsoluteTab {
                stop_width: *stop_width,
            }],
            AstTopItem::Tab { options } => vec![TopItemBody::Tab {
                stop: options.option_int("n", TAB_AUTO),
                alignment: line_alignment_of(options),
            }],
            AstTopItem::HRule {
                line_type,
                start_pos,
                end_pos,
            } => vec![TopItemBody::HRule {
                line_type: line_type.clone(),
                start_pos: *start_pos,
                end_pos: *end_pos,
            }],
            AstTopItem::RunningAnnotation { kind, options } => {
                let is_fill = options.option_string("size") == Some("fill");
                let percent = if is_fill {
                    None
                } else {
                    Some(options.option_int("size", 100))
                };
                vec![TopItemBody::RunningAnnotation {
                    annotation_kind: *kind,
                    percent,
                    fill: is_fill,
                }]
            }
            AstTopItem::Zone { options, list } => {
                let params = zone_parameters_of(options);
                let items = self.build_top_items(list);
                vec![TopItemBody::Zone {
                    parameters: params,
                    items,
                }]
            }
            AstTopItem::Basic(basic) => self
                .build_basic_item(basic)
                .into_iter()
                .map(TopItemBody::Basic)
                .collect(),
        }
    }

    fn build_basic_list(&mut self, list: &AstBasicItemList) -> Vec<BasicItem> {
        let mut out = Vec::new();
        for item in &list.items {
            out.extend(self.build_basic_item(item));
        }
        out
    }

    fn build_basic_item(&mut self, item: &AstBasicItem) -> Vec<BasicItem> {
        match item {
            AstBasicItem::Cadrat(c) => {
                let h_boxes = c
                    .h_boxes
                    .iter()
                    .map(|b| HBox {
                        elements: b.elements.iter().map(|e| self.build_element(e)).collect(),
                    })
                    .collect();
                let cadrat = Cadrat {
                    h_boxes,
                    shading: c.shading,
                }
                .without_useless_sub_cadrats();
                vec![BasicItem::Cadrat(cadrat)]
            }
            AstBasicItem::AlphabeticText { script_code, text } => {
                if script_code == "+" {
                    vec![BasicItem::Comment { text: text.clone() }]
                } else {
                    vec![BasicItem::AlphabeticText {
                        script_code: script_code.clone(),
                        text: text.clone(),
                    }]
                }
            }
            AstBasicItem::Toggle { toggle_type } => {
                self.apply_toggle(*toggle_type);
                Vec::new()
            }
            AstBasicItem::StartHieroglyphicText => Vec::new(),
        }
    }

    fn apply_toggle(&mut self, toggle: ToggleType) {
        match toggle {
            ToggleType::Red => self.current_state.is_red = true,
            ToggleType::Black => self.current_state.is_red = false,
            ToggleType::BlackRed => self.current_state.is_red = !self.current_state.is_red,
            ToggleType::ShadingOn => self.current_state.is_shaded = true,
            ToggleType::ShadingOff => self.current_state.is_shaded = false,
            ToggleType::ShadingToggle => {
                self.current_state.is_shaded = !self.current_state.is_shaded
            }
            ToggleType::Lacuna | ToggleType::LineLacuna | ToggleType::Omit => {}
        }
    }

    fn build_element(&mut self, el: &AstHorizontalListElement) -> HorizontalListElement {
        match el {
            AstHorizontalListElement::Inner(inner) => {
                HorizontalListElement::Inner(self.build_inner_group(inner))
            }
            AstHorizontalListElement::ComplexLigature {
                before_group,
                hieroglyph,
                after_group,
            } => HorizontalListElement::ComplexLigature {
                before_group: before_group
                    .as_ref()
                    .map(|g| Box::new(self.build_inner_group(g))),
                hieroglyph: build_hieroglyph(hieroglyph),
                after_group: after_group
                    .as_ref()
                    .map(|g| Box::new(self.build_inner_group(g))),
            },
        }
    }

    fn build_inner_group(&mut self, group: &AstInnerGroup) -> InnerGroup {
        match group {
            AstInnerGroup::Hieroglyph(h) => InnerGroup::Hieroglyph(build_hieroglyph(h)),
            AstInnerGroup::Ligature { hieroglyphs } => InnerGroup::Ligature {
                hieroglyphs: hieroglyphs.iter().map(build_hieroglyph).collect(),
            },
            AstInnerGroup::AbsoluteGroup { hieroglyphs } => InnerGroup::AbsoluteGroup {
                hieroglyphs: hieroglyphs.iter().map(build_hieroglyph).collect(),
            },
            AstInnerGroup::Overwrite { first, second } => InnerGroup::Overwrite {
                first: build_hieroglyph(first),
                second: build_hieroglyph(second),
            },
            AstInnerGroup::SubCadrat { content } => InnerGroup::SubCadrat {
                items: self.build_basic_list(content),
            },
            AstInnerGroup::Philology {
                opening_kind,
                content,
                ..
            } => InnerGroup::Philology {
                philology_type: *opening_kind,
                items: self.build_basic_list(content),
            },
            AstInnerGroup::Cartouche {
                cartouche_type,
                start_part,
                end_part,
                content,
                options,
            } => InnerGroup::Cartouche(Cartouche {
                cartouche_type: *cartouche_type,
                start_part: cartouche_part_num(*start_part),
                end_part: cartouche_part_num(*end_part),
                fill: options.has_option("fill"),
                items: self.build_basic_list(content),
            }),
            AstInnerGroup::Insert {
                direction,
                target,
                options,
                first_items,
                second_items,
            } => InnerGroup::Insert(Insert {
                direction: *direction,
                target: *target,
                dw: options.option_int("dw", 0),
                dh: options.option_int("dh", 0),
                first: self.build_basic_list(first_items),
                second: self.build_basic_list(second_items),
            }),
            AstInnerGroup::Stack {
                first_items,
                second_items,
            } => InnerGroup::Stack(Stack {
                first: self.build_basic_list(first_items),
                second: self.build_basic_list(second_items),
            }),
            AstInnerGroup::Kerning { axis, options } => InnerGroup::Kerning(Kerning {
                axis: *axis,
                options: format_raw_options(options),
            }),
        }
    }
}

fn build_hieroglyph(h: &AstHieroglyph) -> Hieroglyph {
    let mut modifiers = ModifiersList {
        scale: h.scale,
        ..ModifiersList::default()
    };

    for m in &h.modifiers.modifiers {
        if m.name.is_empty() && m.value.is_none() {
            modifiers.reversed = true;
        } else if m.name.is_empty() {
            if let Some(scale) = m.value {
                modifiers.scale = scale;
            }
        } else if m.name == "R" {
            if let Some(angle) = m.value {
                modifiers.angle = angle;
            }
        } else if m.name == "r" {
            if let Some(quarter) = m.value {
                modifiers.angle = (quarter * 90) % 360;
            }
        } else {
            modifiers.modifiers.push(Modifier {
                name: m.name.clone(),
                value: m.value,
            });
        }
    }

    Hieroglyph {
        code: h.code.clone(),
        grammar: h.is_grammar,
        modifiers,
        ending_code: h.ending_code,
        x: h.x,
        y: h.y,
    }
}

fn cartouche_part_num(part: CartouchePart) -> u8 {
    match part {
        CartouchePart::None => 0,
        CartouchePart::First => 1,
        CartouchePart::Second => 2,
        CartouchePart::Third => 3,
    }
}

fn line_alignment_of(options: &AstOptionList) -> Option<LineAlignment> {
    options
        .option_string("align")
        .and_then(LineAlignment::from_mdc)
}

fn zone_parameters_of(options: &AstOptionList) -> ZoneParameters {
    let mut map = BTreeMap::new();
    for o in &options.options {
        let val = match &o.value {
            AstOptionValue::Flag => "true".to_string(),
            AstOptionValue::Text { value } => value.clone(),
            AstOptionValue::Int { value } => value.to_string(),
        };
        map.insert(o.name.clone(), val);
    }
    ZoneParameters { options: map }
}

fn format_raw_options(options: &AstOptionList) -> String {
    options
        .options
        .iter()
        .map(|o| match &o.value {
            AstOptionValue::Flag => o.name.clone(),
            AstOptionValue::Text { value } => format!("{}={value}", o.name),
            AstOptionValue::Int { value } => format!("{}={value}", o.name),
        })
        .collect::<Vec<_>>()
        .join(",")
}
