//! Hand-written recursive-descent Manuel de Codage parser: faithful Rust port of
//! `jsesh.parser.MDCParser` and `jsesh-js/packages/core/src/parser/parser.ts`.

use thiserror::Error;

use crate::mdc::ast::{
    AstBasicItem, AstBasicItemList, AstCadrat, AstDocument, AstHBox, AstHieroglyph,
    AstHorizontalListElement, AstInnerGroup, AstModifier, AstModifierList, AstOption,
    AstOptionList, AstOptionValue, AstTopItem, AstTopItemList,
};
use crate::mdc::lexer::MdcLexer;
use crate::mdc::symbols::{
    CartouchePart, CartoucheType, InsertDirection, KerningAxis, MdcSymbol, MdcSymbolCode,
    PlainSignSubType, RunningAnnotationKind, SignSubType, SymbolValue, ToggleType, WordEnding,
};

#[derive(Debug, Error)]
pub enum MdcSyntaxError {
    #[error("{message} line {line} char {char_pos} at token '{token}'")]
    Syntax {
        message: String,
        line: usize,
        char_pos: usize,
        token: String,
    },
}

pub fn parse_mdc(input: &str) -> Result<AstDocument, MdcSyntaxError> {
    parse_mdc_with_options(input, true)
}

pub fn parse_mdc_with_options(
    input: &str,
    philology_as_signs: bool,
) -> Result<AstDocument, MdcSyntaxError> {
    let mut parser = MdcParser {
        source: input,
        lexer: MdcLexer::new(input, philology_as_signs),
        token: MdcSymbol {
            code: MdcSymbolCode::Eof,
            value: SymbolValue::None,
            text: String::new(),
            position: 0,
        },
    };
    parser.advance();
    parser.parse_mdc_file()
}

struct MdcParser<'a> {
    source: &'a str,
    lexer: MdcLexer<'a>,
    token: MdcSymbol,
}

impl<'a> MdcParser<'a> {
    fn line_of(&self, pos: usize) -> usize {
        self.source[..pos.min(self.source.len())]
            .bytes()
            .filter(|&b| b == b'\n')
            .count()
    }

    fn error(&self, message: impl Into<String>) -> MdcSyntaxError {
        MdcSyntaxError::Syntax {
            message: message.into(),
            line: self.line_of(self.token.position),
            char_pos: self.token.position,
            token: self.token.text.clone(),
        }
    }

    fn advance(&mut self) {
        self.token = self.lexer.next_symbol().unwrap_or(MdcSymbol {
            code: MdcSymbolCode::Eof,
            value: SymbolValue::None,
            text: String::new(),
            position: self.lexer.position(),
        });
    }

    fn at(&self, code: MdcSymbolCode) -> bool {
        self.token.code == code
    }

    fn expect(&mut self, code: MdcSymbolCode, what: &str) -> Result<MdcSymbol, MdcSyntaxError> {
        if !self.at(code) {
            return Err(self.error(format!("expected {what}")));
        }
        let tok = self.token.clone();
        self.advance();
        Ok(tok)
    }

    fn skip_opt_separator(&mut self) {
        while self.at(MdcSymbolCode::Separator) {
            self.advance();
        }
    }

    fn at_hieroglyph_start(&self) -> bool {
        self.at(MdcSymbolCode::Grammar) || self.at(MdcSymbolCode::Hieroglyph)
    }

    fn at_cadrat_start(&self) -> bool {
        self.at_hieroglyph_start()
            || self.at(MdcSymbolCode::BeginPhil)
            || self.at(MdcSymbolCode::LParen)
            || self.at(MdcSymbolCode::BeginCartouche)
            || self.at(MdcSymbolCode::BeginOldCartouche)
            || self.at(MdcSymbolCode::Quadrat)
            || self.at(MdcSymbolCode::Insert)
            || self.at(MdcSymbolCode::Stack)
            || self.at(MdcSymbolCode::HKern)
            || self.at(MdcSymbolCode::VKern)
    }

    fn parse_mdc_file(&mut self) -> Result<AstDocument, MdcSyntaxError> {
        let items = self.parse_top_items()?;
        if !self.at(MdcSymbolCode::Eof) {
            return Err(self.error("unexpected or unknown item."));
        }
        Ok(AstDocument::new(items))
    }

    fn parse_top_items(&mut self) -> Result<Vec<AstTopItem>, MdcSyntaxError> {
        let mut items = Vec::new();
        loop {
            self.skip_opt_separator();
            let item = match self.token.code {
                MdcSymbolCode::Toggle => {
                    let toggle_type = match self.token.value {
                        SymbolValue::Toggle(t) => t,
                        _ => ToggleType::ShadingToggle,
                    };
                    self.advance();
                    Some(AstTopItem::Basic(AstBasicItem::Toggle { toggle_type }))
                }
                MdcSymbolCode::StartHieroglyphs => {
                    self.advance();
                    Some(AstTopItem::Basic(AstBasicItem::StartHieroglyphicText))
                }
                MdcSymbolCode::Text => {
                    let (script_code, text) = match &self.token.value {
                        SymbolValue::AlphabeticText { code, text } => (code.clone(), text.clone()),
                        _ => ("l".to_string(), String::new()),
                    };
                    self.advance();
                    Some(AstTopItem::Basic(AstBasicItem::AlphabeticText {
                        script_code,
                        text,
                    }))
                }
                MdcSymbolCode::TextSuper => {
                    let text = match &self.token.value {
                        SymbolValue::Str(s) => s.clone(),
                        _ => String::new(),
                    };
                    self.advance();
                    Some(AstTopItem::Superscript { text })
                }
                MdcSymbolCode::LineEnd => {
                    let skip = match self.token.value {
                        SymbolValue::Int(v) => v,
                        _ => 100,
                    };
                    self.advance();
                    let options = self.parse_opt_option_list()?;
                    Some(AstTopItem::LineBreak { skip, options })
                }
                MdcSymbolCode::PageEnd => {
                    self.advance();
                    let options = self.parse_opt_option_list()?;
                    Some(AstTopItem::PageBreak { options })
                }
                MdcSymbolCode::AbsoluteTab => {
                    let stop_width = match self.token.value {
                        SymbolValue::Int(v) => v,
                        _ => 0,
                    };
                    self.advance();
                    Some(AstTopItem::AbsoluteTab { stop_width })
                }
                MdcSymbolCode::Tab => {
                    self.advance();
                    let options = self.parse_opt_option_list()?;
                    Some(AstTopItem::Tab { options })
                }
                MdcSymbolCode::HRule => {
                    let (line_type, start_pos, end_pos) = match &self.token.value {
                        SymbolValue::HRule {
                            line_type,
                            start,
                            end,
                        } => (line_type.clone(), *start, *end),
                        _ => ("l".to_string(), 0, 100),
                    };
                    self.advance();
                    Some(AstTopItem::HRule {
                        line_type,
                        start_pos,
                        end_pos,
                    })
                }
                MdcSymbolCode::Zone => Some(self.parse_zone()?),
                MdcSymbolCode::Haplography => {
                    Some(self.parse_running_annotation(RunningAnnotationKind::Haplography)?)
                }
                MdcSymbolCode::Lacuna => {
                    Some(self.parse_running_annotation(RunningAnnotationKind::Lacuna)?)
                }
                _ if self.at_cadrat_start() => {
                    Some(AstTopItem::Basic(AstBasicItem::Cadrat(
                        self.parse_cadrat_with_shading()?,
                    )))
                }
                _ => None,
            };
            match item {
                Some(it) => items.push(it),
                None => break,
            }
        }
        Ok(items)
    }

    fn parse_basic_items(&mut self) -> Result<AstBasicItemList, MdcSyntaxError> {
        let mut items = Vec::new();
        loop {
            self.skip_opt_separator();
            let item = match self.token.code {
                MdcSymbolCode::Toggle => {
                    let toggle_type = match self.token.value {
                        SymbolValue::Toggle(t) => t,
                        _ => ToggleType::ShadingToggle,
                    };
                    self.advance();
                    Some(AstBasicItem::Toggle { toggle_type })
                }
                MdcSymbolCode::StartHieroglyphs => {
                    self.advance();
                    Some(AstBasicItem::StartHieroglyphicText)
                }
                MdcSymbolCode::Text => {
                    let (script_code, text) = match &self.token.value {
                        SymbolValue::AlphabeticText { code, text } => (code.clone(), text.clone()),
                        _ => ("l".to_string(), String::new()),
                    };
                    self.advance();
                    Some(AstBasicItem::AlphabeticText { script_code, text })
                }
                _ if self.at_cadrat_start() => {
                    Some(AstBasicItem::Cadrat(self.parse_cadrat_with_shading()?))
                }
                _ => None,
            };
            match item {
                Some(it) => items.push(it),
                None => break,
            }
        }
        Ok(AstBasicItemList::new(items))
    }

    fn parse_running_annotation(
        &mut self,
        kind: RunningAnnotationKind,
    ) -> Result<AstTopItem, MdcSyntaxError> {
        let legacy_size = match self.token.value {
            SymbolValue::Int(size) => Some(size),
            _ => None,
        };
        self.advance();
        let options = if let Some(size) = legacy_size {
            AstOptionList::new(vec![AstOption::new("size", AstOptionValue::Int { value: size })])
        } else {
            self.parse_opt_option_list()?
        };
        Ok(AstTopItem::RunningAnnotation { kind, options })
    }

    fn parse_zone(&mut self) -> Result<AstTopItem, MdcSyntaxError> {
        self.expect(MdcSymbolCode::Zone, "%zone")?;
        let options = self.parse_opt_option_list()?;
        self.expect(MdcSymbolCode::LParen, "'('")?;
        let items = self.parse_top_items()?;
        self.expect(MdcSymbolCode::RParen, "')'")?;
        Ok(AstTopItem::Zone {
            options,
            list: AstTopItemList::new(items),
        })
    }

    fn parse_opt_option_list(&mut self) -> Result<AstOptionList, MdcSyntaxError> {
        if self.at(MdcSymbolCode::OpenBrace) {
            self.parse_option_list()
        } else {
            Ok(AstOptionList::empty())
        }
    }

    fn parse_option_list(&mut self) -> Result<AstOptionList, MdcSyntaxError> {
        self.expect(MdcSymbolCode::OpenBrace, "'['")?;
        let mut options = Vec::new();
        loop {
            let name_tok = self.expect(MdcSymbolCode::Identifier, "option name")?;
            let name = match name_tok.value {
                SymbolValue::Str(s) => s,
                _ => name_tok.text,
            };
            if self.at(MdcSymbolCode::Equal) {
                self.advance();
                let value = match &self.token.value {
                    SymbolValue::Str(s) if self.at(MdcSymbolCode::Identifier) => {
                        let v = AstOptionValue::Text { value: s.clone() };
                        self.advance();
                        v
                    }
                    SymbolValue::Int(n) if self.at(MdcSymbolCode::Integer) => {
                        let v = AstOptionValue::Int { value: *n };
                        self.advance();
                        v
                    }
                    _ => return Err(self.error("expected option value")),
                };
                options.push(AstOption::new(name, value));
            } else {
                options.push(AstOption::new(name, AstOptionValue::Flag));
            }
            if !self.at(MdcSymbolCode::Comma) {
                break;
            }
            self.advance();
        }
        self.expect(MdcSymbolCode::CloseBrace, "']'")?;
        Ok(AstOptionList::new(options))
    }

    fn parse_cadrat_with_shading(&mut self) -> Result<AstCadrat, MdcSyntaxError> {
        let mut options = None;
        let h_boxes = if self.at(MdcSymbolCode::Quadrat) {
            self.advance();
            if self.at(MdcSymbolCode::OpenBrace) {
                options = Some(self.parse_option_list()?);
            }
            self.expect(MdcSymbolCode::LParen, "'('")?;
            let boxes = self.parse_vertical_stack()?;
            self.expect(MdcSymbolCode::RParen, "')'")?;
            boxes
        } else {
            self.parse_vertical_stack()?
        };

        let shading = if self.at(MdcSymbolCode::Shading) {
            let digits = match &self.token.value {
                SymbolValue::Str(s) => s.clone(),
                _ => String::new(),
            };
            self.advance();
            parse_shading_digits(&digits)
        } else {
            0
        };

        Ok(AstCadrat::new(h_boxes, shading, options))
    }

    fn parse_vertical_stack(&mut self) -> Result<Vec<AstHBox>, MdcSyntaxError> {
        let mut boxes = vec![self.parse_horizontal_list()?];
        while self.at(MdcSymbolCode::Colon) {
            self.advance();
            boxes.push(self.parse_horizontal_list()?);
        }
        Ok(boxes)
    }

    fn parse_horizontal_list(&mut self) -> Result<AstHBox, MdcSyntaxError> {
        let mut elements = vec![self.parse_horizontal_list_element()?];
        while self.at(MdcSymbolCode::Star) {
            self.advance();
            elements.push(self.parse_horizontal_list_element()?);
        }
        Ok(AstHBox::new(elements))
    }

    fn parse_horizontal_list_element(&mut self) -> Result<AstHorizontalListElement, MdcSyntaxError> {
        if self.at(MdcSymbolCode::BeginCartouche) || self.at(MdcSymbolCode::BeginOldCartouche) {
            return Ok(AstHorizontalListElement::Inner(self.parse_cartouche()?));
        }

        let first = if self.at_hieroglyph_start() {
            let h = self.parse_hieroglyph()?;
            if self.at(MdcSymbolCode::LigAfter) {
                self.advance();
                let after = self.parse_inner_group()?;
                return Ok(AstHorizontalListElement::ComplexLigature {
                    before_group: None,
                    hieroglyph: h,
                    after_group: Some(Box::new(after)),
                });
            }
            self.continue_inner_group(h)?
        } else {
            self.parse_inner_group()?
        };

        if self.at(MdcSymbolCode::LigBefore) {
            self.advance();
            let middle = self.parse_hieroglyph()?;
            let after_group = if self.at(MdcSymbolCode::LigAfter) {
                self.advance();
                Some(Box::new(self.parse_inner_group()?))
            } else {
                None
            };
            return Ok(AstHorizontalListElement::ComplexLigature {
                before_group: Some(Box::new(first)),
                hieroglyph: middle,
                after_group,
            });
        }

        Ok(AstHorizontalListElement::Inner(first))
    }

    fn parse_inner_group(&mut self) -> Result<AstInnerGroup, MdcSyntaxError> {
        if self.at_hieroglyph_start() {
            let h = self.parse_hieroglyph()?;
            return self.continue_inner_group(h);
        }
        if self.at(MdcSymbolCode::BeginPhil) {
            return self.parse_philology();
        }
        if self.at(MdcSymbolCode::LParen) {
            return self.parse_subgroup();
        }
        if self.at(MdcSymbolCode::Insert) {
            return self.parse_insert();
        }
        if self.at(MdcSymbolCode::Stack) {
            return self.parse_stack();
        }
        if self.at(MdcSymbolCode::HKern) || self.at(MdcSymbolCode::VKern) {
            return self.parse_kerning();
        }
        Err(self.error("unexpected or unknown item."))
    }

    fn continue_inner_group(&mut self, first: AstHieroglyph) -> Result<AstInnerGroup, MdcSyntaxError> {
        match self.token.code {
            MdcSymbolCode::Amp | MdcSymbolCode::DoubleAmp => {
                let sep = self.token.code;
                let mut hieroglyphs = vec![first];
                while self.at(sep) {
                    self.advance();
                    hieroglyphs.push(self.parse_hieroglyph()?);
                }
                if sep == MdcSymbolCode::Amp {
                    Ok(AstInnerGroup::Ligature { hieroglyphs })
                } else {
                    Ok(AstInnerGroup::AbsoluteGroup { hieroglyphs })
                }
            }
            MdcSymbolCode::Overwrite => {
                self.advance();
                let second = self.parse_hieroglyph()?;
                Ok(AstInnerGroup::Overwrite { first, second })
            }
            _ => Ok(AstInnerGroup::Hieroglyph(first)),
        }
    }

    fn parse_insert(&mut self) -> Result<AstInnerGroup, MdcSyntaxError> {
        self.expect(MdcSymbolCode::Insert, "%insert")?;
        let options = self.parse_option_list()?;
        let dir_str = options
            .option_string("dir")
            .ok_or_else(|| self.error("insert: missing 'dir' option"))?;
        let direction = parse_insert_direction(dir_str)
            .ok_or_else(|| self.error(format!("insert: unknown 'dir' option value: {dir_str}")))?;
        let target_i = options.option_int("target", 1);
        if target_i != 1 && target_i != 2 {
            return Err(self.error(format!("insert: 'target' option should be 1 or 2, not {target_i}")));
        }
        self.expect(MdcSymbolCode::LParen, "'('")?;
        let first_items = self.parse_basic_items()?;
        self.expect(MdcSymbolCode::Comma, "','")?;
        let second_items = self.parse_basic_items()?;
        self.expect(MdcSymbolCode::RParen, "')'")?;
        Ok(AstInnerGroup::Insert {
            direction,
            target: target_i as u8,
            options: options.without("dir").without("target"),
            first_items,
            second_items,
        })
    }

    fn parse_stack(&mut self) -> Result<AstInnerGroup, MdcSyntaxError> {
        self.expect(MdcSymbolCode::Stack, "%stack")?;
        self.expect(MdcSymbolCode::LParen, "'('")?;
        let first_items = self.parse_basic_items()?;
        self.expect(MdcSymbolCode::Comma, "','")?;
        let second_items = self.parse_basic_items()?;
        self.expect(MdcSymbolCode::RParen, "')'")?;
        Ok(AstInnerGroup::Stack {
            first_items,
            second_items,
        })
    }

    fn parse_kerning(&mut self) -> Result<AstInnerGroup, MdcSyntaxError> {
        let axis = if self.at(MdcSymbolCode::HKern) {
            KerningAxis::Horizontal
        } else {
            KerningAxis::Vertical
        };
        self.advance();
        let options = self.parse_opt_option_list()?;
        Ok(AstInnerGroup::Kerning { axis, options })
    }

    fn parse_subgroup(&mut self) -> Result<AstInnerGroup, MdcSyntaxError> {
        self.expect(MdcSymbolCode::LParen, "'('")?;
        let content = self.parse_basic_items()?;
        self.skip_opt_separator();
        self.expect(MdcSymbolCode::RParen, "')'")?;
        Ok(AstInnerGroup::SubCadrat { content })
    }

    fn parse_philology(&mut self) -> Result<AstInnerGroup, MdcSyntaxError> {
        let open_tok = self.expect(MdcSymbolCode::BeginPhil, "philology open")?;
        let opening_kind = match open_tok.value {
            SymbolValue::Philology(k) => k,
            _ => return Err(self.error("expected philology opening")),
        };
        let content = self.parse_basic_items()?;
        self.skip_opt_separator();
        let close_tok = self.expect(MdcSymbolCode::EndPhil, "philology close")?;
        let closing_kind = match close_tok.value {
            SymbolValue::Philology(k) => k,
            _ => return Err(self.error("expected philology closing")),
        };
        Ok(AstInnerGroup::Philology {
            opening_kind,
            closing_kind,
            content,
        })
    }

    fn parse_cartouche(&mut self) -> Result<AstInnerGroup, MdcSyntaxError> {
        let (cartouche_type, start_part, old_part) = if self.at(MdcSymbolCode::BeginCartouche) {
            let tok = self.token.clone();
            self.advance();
            match tok.value {
                SymbolValue::Cartouche { code, part } => (
                    parse_cartouche_type(&code),
                    parse_cartouche_part(part),
                    None,
                ),
                _ => (CartoucheType::Cartouche, CartouchePart::First, None),
            }
        } else {
            let tok = self.token.clone();
            self.advance();
            match tok.value {
                SymbolValue::OldCartoucheStart { code, part } => {
                    let sp = match part.as_str() {
                        "b" => CartouchePart::First,
                        "m" | "e" => CartouchePart::None,
                        _ => CartouchePart::First,
                    };
                    (parse_cartouche_type(&code), sp, Some(part))
                }
                _ => (CartoucheType::Cartouche, CartouchePart::First, None),
            }
        };

        let content = self.parse_basic_items()?;
        self.skip_opt_separator();

        let end_tok = self.expect(MdcSymbolCode::EndCartouche, "cartouche close '>'")?;
        let end_part = if let Some(ref p) = old_part {
            match p.as_str() {
                "b" | "m" => CartouchePart::None,
                "e" => CartouchePart::Second,
                _ => CartouchePart::Second,
            }
        } else {
            match end_tok.value {
                SymbolValue::Cartouche { part, .. } => parse_cartouche_part(part),
                _ => CartouchePart::Second,
            }
        };

        let options = self.parse_opt_option_list()?;
        Ok(AstInnerGroup::Cartouche {
            cartouche_type,
            start_part,
            end_part,
            content,
            options,
        })
    }

    fn parse_hieroglyph(&mut self) -> Result<AstHieroglyph, MdcSyntaxError> {
        let is_grammar = if self.at(MdcSymbolCode::Grammar) {
            self.advance();
            true
        } else {
            false
        };

        let tok = self.expect(MdcSymbolCode::Hieroglyph, "hieroglyph sign")?;
        let (sign_type, code) = match tok.value {
            SymbolValue::Sign { subtype, text } => (subtype, text),
            _ => (SignSubType::Plain(PlainSignSubType::MdcCode), tok.text),
        };

        let mut modifiers = Vec::new();
        while self.at(MdcSymbolCode::Modifier) {
            if let SymbolValue::Modifier { name, value } = &self.token.value {
                modifiers.push(AstModifier::new(name.clone(), *value));
            }
            self.advance();
        }

        let (x, y, scale) = if self.at(MdcSymbolCode::DoubleLeftCurly) {
            self.advance();
            let xv = self.expect_int()?;
            self.expect(MdcSymbolCode::Comma, "','")?;
            let yv = self.expect_int()?;
            self.expect(MdcSymbolCode::Comma, "','")?;
            let sv = self.expect_int()?;
            self.expect(MdcSymbolCode::DoubleRightCurly, "'}}'")?;
            (xv, yv, sv)
        } else {
            (0, 0, 100)
        };

        let ending_code = if self.at(MdcSymbolCode::WordEnd) {
            self.advance();
            WordEnding::WordEnd
        } else if self.at(MdcSymbolCode::SentenceEnd) {
            self.advance();
            WordEnding::SentenceEnd
        } else {
            WordEnding::None
        };

        Ok(AstHieroglyph {
            node_type: "Hieroglyph",
            is_grammar,
            sign_type,
            code,
            modifiers: AstModifierList::new(modifiers),
            ending_code,
            x,
            y,
            scale,
        })
    }

    fn expect_int(&mut self) -> Result<i32, MdcSyntaxError> {
        let tok = self.expect(MdcSymbolCode::Integer, "integer")?;
        match tok.value {
            SymbolValue::Int(v) => Ok(v),
            _ => Err(self.error("expected integer")),
        }
    }
}

fn parse_cartouche_type(code: &str) -> CartoucheType {
    match code.to_ascii_lowercase().as_str() {
        "s" => CartoucheType::Serekh,
        "h" => CartoucheType::Hwt,
        "f" => CartoucheType::Castle,
        "g" => CartoucheType::CircularEnclosure,
        _ => CartoucheType::Cartouche,
    }
}

fn parse_cartouche_part(digit: i32) -> CartouchePart {
    match digit {
        0 => CartouchePart::None,
        1 => CartouchePart::First,
        2 => CartouchePart::Second,
        3 => CartouchePart::Third,
        _ => CartouchePart::First,
    }
}

fn parse_insert_direction(s: &str) -> Option<InsertDirection> {
    match s {
        "s" => Some(InsertDirection::Start),
        "e" => Some(InsertDirection::End),
        "t" => Some(InsertDirection::Top),
        "b" => Some(InsertDirection::Bottom),
        "ts" => Some(InsertDirection::TopStart),
        "bs" => Some(InsertDirection::BottomStart),
        "te" => Some(InsertDirection::TopEnd),
        "be" => Some(InsertDirection::BottomEnd),
        "c" => Some(InsertDirection::Center),
        _ => None,
    }
}

fn parse_shading_digits(digits: &str) -> u8 {
    let mut mask = 0u8;
    for ch in digits.chars() {
        match ch {
            '1' => mask |= 1,
            '2' => mask |= 2,
            '3' => mask |= 4,
            '4' => mask |= 8,
            _ => {}
        }
    }
    if mask == 0 {
        15
    } else {
        mask
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_complex_mdc_constructs() {
        let input = "%zone[dir=rtl](i-mn:n-Htp:t*p-!-<-ra-mn:n-xpr->[fill]-%insert[dir=be](G17,X1)-%stack(D4,N35)-p*%hkern*q-%tab[n=2,align=end]-%haplography[size=fill]-{l0,100}-?12-|1,2-)";
        let doc = parse_mdc(input).expect("should parse all JSesh MdC constructs");
        assert_eq!(doc.node_type, "Document");
        assert_eq!(doc.top_items.items.len(), 1);
    }

    #[test]
    fn parses_complex_ligature_and_explicit_positions() {
        let input = "(Z1:Z1*Z1)^^^nTr-Ax&&&x-A1\\90{{100,-50,80}}_";
        let doc = parse_mdc(input).expect("should parse complex ligatures and explicit positions");
        assert_eq!(doc.top_items.items.len(), 3);
    }
}
