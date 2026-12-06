//! Recursive-descent parser for Manuel de Codage texts.
//!
//! Port of `jsesh.parser.MDCParser` (Java) and
//! `jsesh-js/packages/core/src/parser/parser.ts`. It builds an [`AstDocument`],
//! a literal AST of the source. Use [`crate::mdcreader::parse_mdc`] for the
//! document model.
//!
//! Any syntax error aborts the parse with an [`MdcSyntaxError`]: there is no
//! error recovery.

use std::fmt;

use crate::parser::ast::*;
use crate::parser::lexer::MdcLexer;
use crate::parser::symbols::*;

/// A syntax error, with its position in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdcSyntaxError {
    /// Human-readable message, already including line, character and token.
    pub message: String,
    /// 0-based line number.
    pub line: usize,
    /// Code-point offset of the offending token in the source.
    pub char_pos: usize,
    /// Text of the offending token.
    pub token: String,
}

impl MdcSyntaxError {
    pub fn new(message: String, line: usize, char_pos: usize, token: String) -> Self {
        MdcSyntaxError {
            message,
            line,
            char_pos,
            token,
        }
    }
}

impl fmt::Display for MdcSyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for MdcSyntaxError {}

/// Parser options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MdcParserOptions {
    /// Are philological markers, such as `[[` and `]]`, considered as simple
    /// signs? If false, they work as parentheses. Defaults to true.
    pub philology_as_signs: bool,
}

impl Default for MdcParserOptions {
    fn default() -> Self {
        MdcParserOptions {
            philology_as_signs: true,
        }
    }
}

/// Hand-written recursive-descent MdC parser.
///
/// High-level entry point of the parser layer: `MDCParser` turns a Manuel de
/// Codage string into an [`AstDocument`] (the literal parse tree).
pub struct MDCParser {
    options: MdcParserOptions,
}

impl MDCParser {
    pub fn new() -> Self {
        MDCParser {
            options: MdcParserOptions::default(),
        }
    }

    pub fn with_options(options: MdcParserOptions) -> Self {
        MDCParser { options }
    }

    /// Parse an MdC string into a literal AST.
    pub fn parse(&self, mdc: &str) -> Result<AstDocument, MdcSyntaxError> {
        let mut state = ParserState::new(mdc, self.options.philology_as_signs);
        state.parse_file()
    }
}

impl Default for MDCParser {
    fn default() -> Self {
        Self::new()
    }
}

/// Parse an MdC string into a literal AST.
pub fn parse_document(mdc: &str) -> Result<AstDocument, MdcSyntaxError> {
    MDCParser::new().parse(mdc)
}

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Map a cartouche type letter to its `AstCartoucheType`.
fn cartouche_type(code: char) -> Result<AstCartoucheType, String> {
    match code.to_ascii_lowercase() {
        'c' => Ok(AstCartoucheType::Cartouche),
        's' => Ok(AstCartoucheType::Serekh),
        'h' => Ok(AstCartoucheType::Hwt),
        'f' => Ok(AstCartoucheType::Castle),
        'g' => Ok(AstCartoucheType::CircularEnclosure),
        other => Err(format!("Not a valid cartouche type code: {other}")),
    }
}

/// Map a cartouche part digit to its `AstCartouchePart`.
fn cartouche_part(digit: u8) -> Result<AstCartouchePart, String> {
    match digit {
        0 => Ok(AstCartouchePart::None),
        1 => Ok(AstCartouchePart::First),
        2 => Ok(AstCartouchePart::Second),
        3 => Ok(AstCartouchePart::Third),
        other => Err(format!("Not a valid cartouche part digit: {other}")),
    }
}

/// Map an `%insert` direction code to its `InsertDirection`.
fn insert_direction(code: &str) -> Option<InsertDirection> {
    match code {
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

/// Decode a shading marker's digits (`"1234"`) into an or-combination of the
/// shading bits (TOP_START=1, TOP_END=2, BOTTOM_START=4, BOTTOM_END=8).
fn parse_shading_digits(digits: &str) -> i32 {
    let mut sh = 0;
    for c in digits.chars() {
        match c {
            '1' => sh |= 1,
            '2' => sh |= 2,
            '3' => sh |= 4,
            '4' => sh |= 8,
            _ => {}
        }
    }
    sh
}

// ---------------------------------------------------------------------------
// Parser state
// ---------------------------------------------------------------------------

struct ParserState {
    lexer: MdcLexer,
    source: String,
    /// The current lookahead symbol.
    token: MdcSymbol,
}

impl ParserState {
    fn new(source: &str, philology_as_signs: bool) -> Self {
        let mut lexer = MdcLexer::new(source);
        lexer.philology_as_signs = philology_as_signs;
        let mut state = ParserState {
            lexer,
            source: source.to_string(),
            token: MdcSymbol {
                code: MdcSymbolCode::Eof,
                value: SymbolValue::None,
                text: String::new(),
                position: 0,
            },
        };
        state.advance();
        state
    }

    // ---- Error reporting ----------------------------------------------------

    fn line_of(&self, pos: usize) -> usize {
        let limit = pos.min(self.source.len());
        self.source[..limit].chars().filter(|c| *c == '\n').count()
    }

    fn error(&self, message: &str) -> MdcSyntaxError {
        let line = self.line_of(self.token.position);
        let char_pos = self.token.position;
        let token = self.token.text.clone();
        MdcSyntaxError::new(
            format!("{message} line {line} char {char_pos} at token '{token}'"),
            line,
            char_pos,
            token,
        )
    }

    fn value_error(&self, what: &str) -> MdcSyntaxError {
        self.error(&format!("expected {what}"))
    }

    // ---- Token handling -----------------------------------------------------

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

    /// Check that the current token has the given code, consume it, and return
    /// it (value included).
    fn expect(&mut self, code: MdcSymbolCode, what: &str) -> Result<MdcSymbol, MdcSyntaxError> {
        if self.token.code != code {
            return Err(self.error(&format!("expected {what}")));
        }
        let symbol = self.token.clone();
        self.advance();
        Ok(symbol)
    }

    fn expect_int(&mut self) -> Result<i32, MdcSyntaxError> {
        let symbol = self.expect(MdcSymbolCode::Integer, "integer")?;
        match symbol.value {
            SymbolValue::Integer(value) => Ok(value),
            _ => Err(self.value_error("integer")),
        }
    }

    fn at_hieroglyph_start(&self) -> bool {
        self.at(MdcSymbolCode::Grammar) || self.at(MdcSymbolCode::Hieroglyph)
    }

    /// Everything that can be found at the start of a cadrat.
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

    // ---- Top level ----------------------------------------------------------

    /// `mdcfile ::= topitems optSeparator EOF`
    fn parse_file(&mut self) -> Result<AstDocument, MdcSyntaxError> {
        let items = self.parse_top_items()?;
        if !self.at(MdcSymbolCode::Eof) {
            return Err(self.error("unexpected or unknown item."));
        }
        Ok(AstDocument {
            top_items: AstTopItemList { items },
        })
    }

    /// ```text
    /// topitems ::= ε | topitems optSeparator topitem
    /// topitem ::= cadrat optShading | TOGGLE | STARTHIEROGLYPHS | TEXT | TEXTSUPER
    ///           | LINEEND optionList? | PAGEEND optionList? | ABSOLUTETAB | TAB optionList?
    ///           | HRULE | zone | (HAPLOGRAPHY | LACUNA) optionList?
    /// ```
    fn parse_top_items(&mut self) -> Result<Vec<AstTopItem>, MdcSyntaxError> {
        let mut items = Vec::new();
        loop {
            self.skip_opt_separator();
            if self.at(MdcSymbolCode::Eof) {
                break;
            }
            match self.parse_top_item()? {
                Some(item) => items.push(item),
                None => break,
            }
        }
        Ok(items)
    }

    fn parse_top_item(&mut self) -> Result<Option<AstTopItem>, MdcSyntaxError> {
        let value = self.token.value.clone();
        let item = match self.token.code {
            MdcSymbolCode::Toggle => {
                self.advance();
                AstTopItem::Toggle(AstToggle {
                    toggle_type: match value {
                        SymbolValue::Toggle(t) => t,
                        _ => return Err(self.value_error("toggle")),
                    },
                })
            }
            MdcSymbolCode::StartHieroglyphs => {
                self.advance();
                AstTopItem::StartHieroglyphicText(AstStartHieroglyphicText {})
            }
            MdcSymbolCode::Text => {
                self.advance();
                match value {
                    SymbolValue::Alphabetic(t) => AstTopItem::AlphabeticText(AstAlphabeticText {
                        script_code: t.code.to_string(),
                        text: t.text,
                    }),
                    _ => return Err(self.value_error("alphabetic text")),
                }
            }
            MdcSymbolCode::TextSuper => {
                self.advance();
                match value {
                    SymbolValue::TextSuper(text) => {
                        AstTopItem::Superscript(AstSuperscript { text })
                    }
                    _ => return Err(self.value_error("superscript text")),
                }
            }
            MdcSymbolCode::LineEnd => {
                self.advance();
                let skip = match value {
                    SymbolValue::LineSkip(skip) => skip,
                    _ => 100,
                };
                AstTopItem::LineBreak(AstLineBreak {
                    skip,
                    options: self.parse_opt_option_list()?,
                })
            }
            MdcSymbolCode::PageEnd => {
                self.advance();
                AstTopItem::PageBreak(AstPageBreak {
                    options: self.parse_opt_option_list()?,
                })
            }
            MdcSymbolCode::AbsoluteTab => {
                self.advance();
                match value {
                    SymbolValue::Integer(stop_width) => {
                        AstTopItem::AbsoluteTab(AstAbsoluteTab { stop_width })
                    }
                    _ => return Err(self.value_error("absolute tab")),
                }
            }
            MdcSymbolCode::HRule => {
                self.advance();
                match value {
                    SymbolValue::HRule(rule) => AstTopItem::HRule(AstHRule {
                        line_type: rule.line_type,
                        start_pos: rule.start,
                        end_pos: rule.end,
                    }),
                    _ => return Err(self.value_error("horizontal rule")),
                }
            }
            MdcSymbolCode::Zone => AstTopItem::Zone(self.parse_zone()?),
            MdcSymbolCode::Tab => {
                self.advance();
                AstTopItem::Tab(AstTab {
                    options: self.parse_opt_option_list()?,
                })
            }
            MdcSymbolCode::Haplography => AstTopItem::RunningAnnotation(
                self.parse_running_annotation(AstRunningAnnotationKind::Haplography)?,
            ),
            MdcSymbolCode::Lacuna => AstTopItem::RunningAnnotation(
                self.parse_running_annotation(AstRunningAnnotationKind::Lacuna)?,
            ),
            _ => {
                if self.at_cadrat_start() {
                    AstTopItem::Cadrat(self.parse_cadrat_with_shading()?)
                } else {
                    return Ok(None);
                }
            }
        };
        Ok(Some(item))
    }

    /// `%haplography[...]`, `%lacuna[...]`, or the legacy `^-..-^` / `?-..-?`.
    ///
    /// The lexer gives the size of a legacy form as the value of its symbol,
    /// which is then turned into the option `size=N`, as if it had been written
    /// `%haplography[size=N]` (and no option list is read after it).
    fn parse_running_annotation(
        &mut self,
        kind: AstRunningAnnotationKind,
    ) -> Result<AstRunningAnnotation, MdcSyntaxError> {
        let value = self.token.value.clone();
        self.advance();
        let options = match value {
            SymbolValue::Size(size) => AstOptionList {
                options: vec![AstOption {
                    name: "size".to_string(),
                    value: AstOptionValue::Int { value: size },
                }],
            },
            _ => self.parse_opt_option_list()?,
        };
        Ok(AstRunningAnnotation { kind, options })
    }

    /// `optSeparator ::= ε | SEPARATOR`
    fn skip_opt_separator(&mut self) {
        if self.at(MdcSymbolCode::Separator) {
            self.advance();
        }
    }

    /// `zoneStart ::= ZONE optionList? '(' topitems ')'`
    fn parse_zone(&mut self) -> Result<AstZone, MdcSyntaxError> {
        self.expect(MdcSymbolCode::Zone, "zone")?;
        let options = if self.at(MdcSymbolCode::OpenBrace) {
            self.parse_option_list()?
        } else {
            AstOptionList::default()
        };
        self.expect(MdcSymbolCode::LParen, "'('")?;
        let items = self.parse_top_items()?;
        self.expect(MdcSymbolCode::RParen, "')'")?;
        Ok(AstZone {
            options,
            list: AstTopItemList { items },
        })
    }

    /// ```text
    /// optionList ::= OPENBRACE options CLOSEBRACE
    /// options ::= option | options COMMA option
    /// option ::= IDENTIFIER | IDENTIFIER EQUAL IDENTIFIER | IDENTIFIER EQUAL INTEGER
    /// ```
    fn parse_opt_option_list(&mut self) -> Result<AstOptionList, MdcSyntaxError> {
        if self.at(MdcSymbolCode::OpenBrace) {
            self.parse_option_list()
        } else {
            Ok(AstOptionList::default())
        }
    }

    fn parse_option_list(&mut self) -> Result<AstOptionList, MdcSyntaxError> {
        self.expect(MdcSymbolCode::OpenBrace, "'['")?;
        let mut options = Vec::new();
        loop {
            let name_symbol = self.expect(MdcSymbolCode::Identifier, "option name")?;
            let name = match name_symbol.value {
                SymbolValue::Identifier(name) => name,
                _ => return Err(self.value_error("option name")),
            };
            if self.at(MdcSymbolCode::Equal) {
                self.advance();
                let value = match self.token.code {
                    MdcSymbolCode::Identifier => match self.token.value.clone() {
                        SymbolValue::Identifier(value) => AstOptionValue::Text { value },
                        _ => return Err(self.value_error("option value")),
                    },
                    MdcSymbolCode::Integer => match self.token.value.clone() {
                        SymbolValue::Integer(value) => AstOptionValue::Int { value },
                        _ => return Err(self.value_error("option value")),
                    },
                    _ => return Err(self.error("expected option value")),
                };
                options.push(AstOption { name, value });
                self.advance();
            } else {
                options.push(AstOption {
                    name,
                    value: AstOptionValue::Flag,
                });
            }
            if !self.at(MdcSymbolCode::Comma) {
                break;
            }
            self.advance();
        }
        self.expect(MdcSymbolCode::CloseBrace, "']'")?;
        Ok(AstOptionList { options })
    }

    // ---- Cadrats ------------------------------------------------------------

    /// `cadrat optShading`, with `optShading ::= ε | SHADING`
    fn parse_cadrat_with_shading(&mut self) -> Result<AstCadrat, MdcSyntaxError> {
        let mut cadrat = self.parse_cadrat()?;
        if self.at(MdcSymbolCode::Shading) {
            if let SymbolValue::Shading(digits) = self.token.value.clone() {
                cadrat.shading = parse_shading_digits(&digits);
            }
            self.advance();
        }
        Ok(cadrat)
    }

    /// ```text
    /// cadrat ::= verticalStack
    ///          | CADRAT BPAR verticalStack EPAR
    ///          | CADRAT optionList BPAR verticalStack EPAR
    /// ```
    fn parse_cadrat(&mut self) -> Result<AstCadrat, MdcSyntaxError> {
        let mut cadrat = AstCadrat {
            h_boxes: Vec::new(),
            shading: 0,
            options: None,
        };
        if self.at(MdcSymbolCode::Quadrat) {
            self.advance();
            if self.at(MdcSymbolCode::OpenBrace) {
                cadrat.options = Some(self.parse_option_list()?);
            }
            self.expect(MdcSymbolCode::LParen, "'('")?;
            self.parse_vertical_stack(&mut cadrat)?;
            self.expect(MdcSymbolCode::RParen, "')'")?;
        } else {
            self.parse_vertical_stack(&mut cadrat)?;
        }
        Ok(cadrat)
    }

    /// `verticalStack ::= horizontalList | verticalStack COLON horizontalList`
    fn parse_vertical_stack(&mut self, cadrat: &mut AstCadrat) -> Result<(), MdcSyntaxError> {
        cadrat.h_boxes.push(self.parse_horizontal_list()?);
        while self.at(MdcSymbolCode::Colon) {
            self.advance();
            cadrat.h_boxes.push(self.parse_horizontal_list()?);
        }
        Ok(())
    }

    /// `horizontalList ::= horizontalListElement | horizontalList STAR horizontalListElement`
    fn parse_horizontal_list(&mut self) -> Result<AstHBox, MdcSyntaxError> {
        let mut elements = vec![self.parse_horizontal_list_element()?];
        while self.at(MdcSymbolCode::Star) {
            self.advance();
            elements.push(self.parse_horizontal_list_element()?);
        }
        Ok(AstHBox { elements })
    }

    /// ```text
    /// horizontalListElement ::= complexLigature | innerGroup | cartouche
    /// complexLigature ::= innerGroup LIGBEFORE hieroglyph LIGAFTER innerGroup
    ///                   | innerGroup LIGBEFORE hieroglyph
    ///                   | hieroglyph LIGAFTER innerGroup
    /// ```
    fn parse_horizontal_list_element(&mut self) -> Result<AstInnerGroup, MdcSyntaxError> {
        if self.at(MdcSymbolCode::BeginCartouche) || self.at(MdcSymbolCode::BeginOldCartouche) {
            return Ok(AstInnerGroup::Cartouche(self.parse_cartouche()?));
        }
        let first = if self.at_hieroglyph_start() {
            let h = self.parse_hieroglyph()?;
            if self.at(MdcSymbolCode::LigAfter) {
                self.advance();
                let after_group = self.parse_inner_group()?;
                return Ok(AstInnerGroup::ComplexLigature(AstComplexLigature {
                    before_group: None,
                    hieroglyph: h,
                    after_group: Some(Box::new(after_group)),
                }));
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
            return Ok(AstInnerGroup::ComplexLigature(AstComplexLigature {
                before_group: Some(Box::new(first)),
                hieroglyph: middle,
                after_group,
            }));
        }
        Ok(first)
    }

    /// ```text
    /// innerGroup ::= ligature | hieroglyph | overwrite | philology
    ///              | subgroup | absoluteGroup | insert | stack | kerning
    /// ```
    fn parse_inner_group(&mut self) -> Result<AstInnerGroup, MdcSyntaxError> {
        if self.at_hieroglyph_start() {
            let h = self.parse_hieroglyph()?;
            return self.continue_inner_group(h);
        }
        if self.at(MdcSymbolCode::BeginPhil) {
            return Ok(AstInnerGroup::Philology(self.parse_philology()?));
        }
        if self.at(MdcSymbolCode::LParen) {
            return Ok(AstInnerGroup::SubCadrat(self.parse_subgroup()?));
        }
        if self.at(MdcSymbolCode::Insert) {
            return Ok(AstInnerGroup::Insert(self.parse_insert()?));
        }
        if self.at(MdcSymbolCode::Stack) {
            return Ok(AstInnerGroup::Stack(self.parse_stack()?));
        }
        if self.at(MdcSymbolCode::HKern) || self.at(MdcSymbolCode::VKern) {
            return Ok(AstInnerGroup::Kerning(self.parse_kerning()?));
        }
        Err(self.error("unexpected or unknown item."))
    }

    /// `insert ::= INSERT optionList '(' basicitems ',' basicitems ')'`
    fn parse_insert(&mut self) -> Result<AstInsert, MdcSyntaxError> {
        self.expect(MdcSymbolCode::Insert, "insert")?;
        let options = self.parse_option_list()?;
        let dir = options
            .option_string("dir", None)
            .ok_or_else(|| self.error("insert: missing 'dir' option"))?;
        let direction = insert_direction(&dir)
            .ok_or_else(|| self.error(&format!("insert: unknown 'dir' option value: {dir}")))?;
        let target = options.option_int("target", 1);
        if target != 1 && target != 2 {
            return Err(self.error(&format!(
                "insert: 'target' option should be 1 or 2, not {target}"
            )));
        }
        self.expect(MdcSymbolCode::LParen, "'('")?;
        let first_items = self.parse_basic_items()?;
        self.expect(MdcSymbolCode::Comma, "','")?;
        let second_items = self.parse_basic_items()?;
        self.expect(MdcSymbolCode::RParen, "')'")?;
        let options = options.options_without("dir").options_without("target");
        Ok(AstInsert {
            direction,
            target: target as u8,
            options,
            first_items,
            second_items,
        })
    }

    /// `stack ::= STACK '(' basicitems ',' basicitems ')'`
    fn parse_stack(&mut self) -> Result<AstStack, MdcSyntaxError> {
        self.expect(MdcSymbolCode::Stack, "stack")?;
        self.expect(MdcSymbolCode::LParen, "'('")?;
        let first_items = self.parse_basic_items()?;
        self.expect(MdcSymbolCode::Comma, "','")?;
        let second_items = self.parse_basic_items()?;
        self.expect(MdcSymbolCode::RParen, "')'")?;
        Ok(AstStack {
            first_items,
            second_items,
        })
    }

    /// `kerning ::= (HKERN | VKERN) optionList?`
    fn parse_kerning(&mut self) -> Result<AstKerning, MdcSyntaxError> {
        let axis = if self.at(MdcSymbolCode::HKern) {
            KerningAxis::Horizontal
        } else {
            KerningAxis::Vertical
        };
        self.advance();
        let options = if self.at(MdcSymbolCode::OpenBrace) {
            self.parse_option_list()?
        } else {
            AstOptionList::default()
        };
        Ok(AstKerning { axis, options })
    }

    /// The inner groups which start with a hieroglyph, once it has been read.
    ///
    /// ```text
    /// ligature ::= hieroglyph (AMP hieroglyph)+
    /// absoluteGroup ::= hieroglyph (DOUBLEAMP hieroglyph)+
    /// overwrite ::= hieroglyph OVERWRITE hieroglyph
    /// ```
    fn continue_inner_group(
        &mut self,
        first: AstHieroglyph,
    ) -> Result<AstInnerGroup, MdcSyntaxError> {
        match self.token.code {
            MdcSymbolCode::Amp | MdcSymbolCode::DoubleAmp => {
                let separator = self.token.code;
                let mut hieroglyphs = vec![first];
                while self.at(separator) {
                    self.advance();
                    hieroglyphs.push(self.parse_hieroglyph()?);
                }
                if separator == MdcSymbolCode::Amp {
                    Ok(AstInnerGroup::Ligature(AstLigature { hieroglyphs }))
                } else {
                    Ok(AstInnerGroup::AbsoluteGroup(AstAbsoluteGroup {
                        hieroglyphs,
                    }))
                }
            }
            MdcSymbolCode::Overwrite => {
                self.advance();
                let second = self.parse_hieroglyph()?;
                Ok(AstInnerGroup::Overwrite(AstOverwrite { first, second }))
            }
            _ => Ok(AstInnerGroup::Hieroglyph(first)),
        }
    }

    /// `philology ::= BEGINPHIL basicitems optSeparator ENDPHIL`
    fn parse_philology(&mut self) -> Result<AstPhilology, MdcSyntaxError> {
        let opening = self.expect(MdcSymbolCode::BeginPhil, "philology start")?;
        let opening_kind = match opening.value {
            SymbolValue::Philology(kind) => kind,
            _ => return Err(self.value_error("philology start")),
        };
        let content = self.parse_basic_items()?;
        let closing = self.expect(MdcSymbolCode::EndPhil, "philology end")?;
        let closing_kind = match closing.value {
            SymbolValue::Philology(kind) => kind,
            _ => return Err(self.value_error("philology end")),
        };
        Ok(AstPhilology {
            opening_kind,
            closing_kind,
            content,
        })
    }

    /// `subgroup ::= BPAR basicitems optSeparator EPAR`
    fn parse_subgroup(&mut self) -> Result<AstSubCadrat, MdcSyntaxError> {
        self.expect(MdcSymbolCode::LParen, "'('")?;
        let content = self.parse_basic_items()?;
        self.expect(MdcSymbolCode::RParen, "')'")?;
        Ok(AstSubCadrat { content })
    }

    /// ```text
    /// cartouche ::= BEGINCARTOUCHE basicitems optSeparator ENDCARTOUCHE optOptionList modifiers
    ///             | BEGINOLDCARTOUCHE basicitems optSeparator ENDCARTOUCHE optOptionList
    /// ```
    fn parse_cartouche(&mut self) -> Result<AstCartouche, MdcSyntaxError> {
        if self.at(MdcSymbolCode::BeginCartouche) {
            let start = self.expect(MdcSymbolCode::BeginCartouche, "cartouche start")?;
            let start = match start.value {
                SymbolValue::Cartouche(value) => value,
                _ => return Err(self.value_error("cartouche start")),
            };
            let content = self.parse_basic_items()?;
            let end = self.expect(MdcSymbolCode::EndCartouche, "end of cartouche")?;
            let end = match end.value {
                SymbolValue::Cartouche(value) => value,
                _ => return Err(self.value_error("end of cartouche")),
            };
            let options = self.parse_opt_option_list()?;
            self.parse_modifiers()?;
            Ok(AstCartouche {
                cartouche_type: cartouche_type(start.type_code).map_err(|e| self.error(&e))?,
                start_part: cartouche_part(start.part).map_err(|e| self.error(&e))?,
                end_part: cartouche_part(end.part).map_err(|e| self.error(&e))?,
                content,
                options,
            })
        } else {
            let start = self.expect(MdcSymbolCode::BeginOldCartouche, "cartouche")?;
            let start = match start.value {
                SymbolValue::OldCartouche(value) => value,
                _ => return Err(self.value_error("cartouche")),
            };
            let content = self.parse_basic_items()?;
            self.expect(MdcSymbolCode::EndCartouche, "end of cartouche")?;
            let options = self.parse_opt_option_list()?;
            let (start_part, end_part) = match start.part.to_ascii_lowercase() {
                'b' => (AstCartouchePart::First, AstCartouchePart::None),
                'm' => (AstCartouchePart::None, AstCartouchePart::None),
                'e' => (AstCartouchePart::None, AstCartouchePart::Second),
                _ => (AstCartouchePart::First, AstCartouchePart::Second),
            };
            Ok(AstCartouche {
                cartouche_type: cartouche_type(start.code).map_err(|e| self.error(&e))?,
                start_part,
                end_part,
                content,
                options,
            })
        }
    }

    /// ```text
    /// basicitems ::= ε | basicitems optSeparator basicitem
    /// basicitem ::= cadrat optShading | TEXT | STARTHIEROGLYPHS | TOGGLE
    /// ```
    fn parse_basic_items(&mut self) -> Result<AstBasicItemList, MdcSyntaxError> {
        let mut items = Vec::new();
        loop {
            self.skip_opt_separator();
            let item = match self.token.code {
                MdcSymbolCode::Text => {
                    let value = self.token.value.clone();
                    self.advance();
                    match value {
                        SymbolValue::Alphabetic(t) => {
                            AstBasicItem::AlphabeticText(AstAlphabeticText {
                                script_code: t.code.to_string(),
                                text: t.text,
                            })
                        }
                        _ => return Err(self.value_error("alphabetic text")),
                    }
                }
                MdcSymbolCode::StartHieroglyphs => {
                    self.advance();
                    AstBasicItem::StartHieroglyphicText(AstStartHieroglyphicText {})
                }
                MdcSymbolCode::Toggle => {
                    let value = self.token.value.clone();
                    self.advance();
                    match value {
                        SymbolValue::Toggle(toggle_type) => {
                            AstBasicItem::Toggle(AstToggle { toggle_type })
                        }
                        _ => return Err(self.value_error("toggle")),
                    }
                }
                _ if self.at_cadrat_start() => {
                    AstBasicItem::Cadrat(self.parse_cadrat_with_shading()?)
                }
                _ => break,
            };
            items.push(item);
        }
        Ok(AstBasicItemList { items })
    }

    // ---- Signs --------------------------------------------------------------

    /// ```text
    /// hieroglyph ::= optGrammar HIEROGLYPH modifiers optPos optWordEnd
    /// optPos ::= ε | DOUBLELEFTCURLY INTEGER COMMA INTEGER COMMA INTEGER DOUBLERIGHTCURLY
    /// optWordEnd ::= ε | WORDEND | SENTENCEEND
    /// ```
    fn parse_hieroglyph(&mut self) -> Result<AstHieroglyph, MdcSyntaxError> {
        let mut is_grammar = false;
        if self.at(MdcSymbolCode::Grammar) {
            is_grammar = true;
            self.advance();
        }
        let sign = self.expect(MdcSymbolCode::Hieroglyph, "sign code")?;
        let sign_type = match sign.value {
            SymbolValue::Sign(subtype) => subtype,
            _ => return Err(self.value_error("sign code")),
        };
        let modifiers = self.parse_modifiers()?;
        let mut x = 0;
        let mut y = 0;
        let mut scale = 100;
        if self.at(MdcSymbolCode::DoubleLeftCurly) {
            self.advance();
            x = self.expect_int()?;
            self.expect(MdcSymbolCode::Comma, "','")?;
            y = self.expect_int()?;
            self.expect(MdcSymbolCode::Comma, "','")?;
            scale = self.expect_int()?;
            self.expect(MdcSymbolCode::DoubleRightCurly, "'}}'")?;
        }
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
            is_grammar,
            sign_type,
            code: sign.text,
            modifiers,
            ending_code,
            x,
            y,
            scale,
        })
    }

    /// `modifiers ::= ε | modifiers MODIFIER`
    fn parse_modifiers(&mut self) -> Result<AstModifierList, MdcSyntaxError> {
        let mut modifiers = Vec::new();
        while self.at(MdcSymbolCode::Modifier) {
            if let SymbolValue::Modifier(m) = self.token.value.clone() {
                modifiers.push(AstModifier {
                    name: m.name,
                    value: m.value,
                });
            }
            self.advance();
        }
        Ok(AstModifierList { modifiers })
    }
}
