//! AST -> document model bridge for the MdC parser (`mdcreader` layer).
//!
//! The parser layer produces an [`crate::parser::ast::AstDocument`] (literal
//! parse tree). This layer maps that AST onto the document model
//! ([`crate::model`]) and provides the high-level `parse_mdc` entry point used
//! by the API, writer, I/O and Tauri layers.
//!
//! The bridge offers both a structural [`AstModelBuilder::build`] path and a
//! flattened [`AstModelBuilder::build_flat`] path. The structural path keeps
//! cadrats, rows, cartouches, zones, and supported inner groups; `parse_mdc`
//! retains the older flattened entry point.


use crate::layout_settings::{is_layout_setting_name, parse_flag, parse_layout_setting};
use crate::model::*;
use crate::parser::ast::*;
use crate::parser::parser::{parse_document, MDCParser, MdcParserOptions};
use crate::parser::symbols::{SignSubType, ToggleType};

/// Manuel de Codage file dialect (`jsesh.model.constants.Dialect`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MdcDialect {
    #[default]
    Jsesh,
    Jsesh1,
    Tksesh,
    Macscribe,
    Winglyph,
    Other,
}

impl MdcDialect {
    pub fn philology_as_signs(self) -> bool {
        self != Self::Tksesh
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Jsesh => "JSESH",
            Self::Jsesh1 => "JSESH1",
            Self::Tksesh => "TKSESH",
            Self::Macscribe => "MACSCRIBE",
            Self::Winglyph => "WINGLYPH",
            Self::Other => "OTHER",
        }
    }
}

/// Result of parsing an MdC document with JSesh's line-by-line syntax error recovery.
#[derive(Debug, Clone, PartialEq)]
pub struct RecoveredParseResult {
    pub text: HieroglyphicText,
    pub had_errors: bool,
    pub errors: Vec<String>,
}

/// Parse a Manuel de Codage string into a [`HieroglyphicText`] document.
///
/// A leading JSesh `++JSesh_xxx value +s` header (as found in `.gly` files) is
/// stripped first; the parser itself only sees the MdC body.
pub fn parse_mdc(mdc: &str) -> ModelResult<HieroglyphicText> {
    let body = strip_jsesh_header(mdc);
    let ast = parse_document(body).map_err(|e| ModelError::ParserError(e.to_string()))?;
    Ok(AstModelBuilder::new().build_flat(&ast))
}

/// Parse a Manuel de Codage string into a structural [`HieroglyphicText`] document
/// preserving cadrats, rows, cartouches, zones, and inner groups (matching
/// [`AstModelBuilder::build`] and `read_gly`).
pub fn parse_mdc_structural(mdc: &str) -> ModelResult<HieroglyphicText> {
    parse_mdc_structural_with_options(mdc, MdcDialect::Other, true)
}

/// Parse a Manuel de Codage body (header already stripped) into a structural [`HieroglyphicText`].
pub fn parse_mdc_body_with_options(
    body: &str,
    dialect: MdcDialect,
    philology_as_signs: bool,
) -> ModelResult<HieroglyphicText> {
    let parser = MDCParser::with_options(MdcParserOptions { philology_as_signs });
    let ast = parser
        .parse(body)
        .map_err(|e| ModelError::ParserError(e.to_string()))?;
    Ok(AstModelBuilder::new().build_with_dialect(&ast, dialect))
}

/// Parse a Manuel de Codage string into a structural [`HieroglyphicText`] with
/// explicit dialect and `philology_as_signs` handling.
pub fn parse_mdc_structural_with_options(
    mdc: &str,
    dialect: MdcDialect,
    philology_as_signs: bool,
) -> ModelResult<HieroglyphicText> {
    let (properties, body) = crate::io::parse_jsesh_header(mdc);
    let mut text = parse_mdc_body_with_options(body, dialect, philology_as_signs)?;
    text.metadata.header_properties = properties;
    Ok(text)
}

fn split_mdc_lines(source: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0usize;
    let bytes = source.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\r' => {
                lines.push(&source[start..i]);
                if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                    i += 2;
                } else {
                    i += 1;
                }
                start = i;
            }
            b'\n' => {
                lines.push(&source[start..i]);
                i += 1;
                start = i;
            }
            _ => i += 1,
        }
    }
    if start < source.len() {
        lines.push(&source[start..]);
    }
    lines
}

/// Parse an MdC body (header already stripped) with JSesh's line-by-line syntax-error recovery.
///
/// Mirrors `MDCDocumentReader.extractDocumentFrom`: if full parsing fails, splits by line
/// breaks and parses line-by-line; lines with syntax errors are replaced by a bold error notice
/// (`+bError in file: ...+s`), a line break, the raw line (`+l...+s`), and another line break.
pub fn parse_mdc_structural_with_recovery(
    body: &str,
    dialect: MdcDialect,
    philology_as_signs: bool,
) -> RecoveredParseResult {
    let parser = MDCParser::with_options(MdcParserOptions { philology_as_signs });
    if let Ok(ast) = parser.parse(body) {
        return RecoveredParseResult {
            text: AstModelBuilder::new().build_with_dialect(&ast, dialect),
            had_errors: false,
            errors: Vec::new(),
        };
    }

    let mut combined = HieroglyphicText::default();
    let mut had_errors = false;
    let mut errors = Vec::new();
    for line in split_mdc_lines(body) {
        match parser.parse(line) {
            Ok(ast) => {
                let parsed = AstModelBuilder::new().build_with_dialect(&ast, dialect);
                combined.top_items.extend(parsed.top_items);
            }
            Err(err) => {
                let message = err.to_string();
                had_errors = true;
                errors.push(message.clone());
                combined
                    .top_items
                    .push(TopItem::AlphabeticText(AlphabeticText {
                        text: format!("Error in file: {message}"),
                        script: Some("b".to_string()),
                        state: TopItemState::default(),
                    }));
                combined
                    .top_items
                    .push(TopItem::LineBreak(LineBreak::default()));
                combined
                    .top_items
                    .push(TopItem::AlphabeticText(AlphabeticText {
                        text: normalize_alphabetic_text("l", line),
                        script: Some("l".to_string()),
                        state: TopItemState::default(),
                    }));
                combined
                    .top_items
                    .push(TopItem::LineBreak(LineBreak::default()));
            }
        }
    }

    RecoveredParseResult {
        text: combined,
        had_errors,
        errors,
    }
}

/// AST -> document model bridge (`jsesh.mdcreader.AstModelBuilder`).
///
/// Bounded scope: the current model is coarse, so nested AST groups are
/// flattened; see [`crate::mdcreader`] docs. `is_grammar`, `sub_type`,
/// modifiers, `scale`, `x`/`y`, structural items are preserved.
#[derive(Debug, Default, Clone, Copy)]
pub struct AstModelBuilder;

impl AstModelBuilder {
    pub fn new() -> Self {
        AstModelBuilder
    }

    /// Build a [`HieroglyphicText`] from a literal [`AstDocument`], preserving
    /// supported nested model structure. A single-sign, unshaded, option-less
    /// cadrat simplifies to its child, as in JSesh.
    pub fn build(&self, ast: &AstDocument) -> HieroglyphicText {
        self.build_with_dialect(ast, MdcDialect::Other)
    }

    /// Build a structural [`HieroglyphicText`] using dialect-specific normalization
    /// (such as MacScribe `\r` -> `\R`).
    pub fn build_with_dialect(&self, ast: &AstDocument, dialect: MdcDialect) -> HieroglyphicText {
        let mut state = BuilderState {
            current_state: TopItemState::default(),
            dialect,
        };
        HieroglyphicText {
            top_items: state.build_top_items(&ast.top_items, true),
            metadata: ModelMetadata::default(),
        }
    }

    /// Build a [`HieroglyphicText`] from a literal [`AstDocument`], **flattened**.
    ///
    /// The current coarse model; used by [`parse_mdc`]. See [`crate::mdcreader`].
    pub fn build_flat(&self, ast: &AstDocument) -> HieroglyphicText {
        self.build_top_items(&ast.top_items)
    }

    /// Build a [`HieroglyphicText`] from an [`AstTopItemList`], flattened.
    pub fn build_top_items(&self, list: &AstTopItemList) -> HieroglyphicText {
        let mut state = BuilderState::default();
        HieroglyphicText {
            top_items: state.build_top_items(list, false),
            metadata: ModelMetadata::default(),
        }
    }

    /// Flattened alias of [`build_flat`].
    pub fn build_text(&self, list: &AstTopItemList) -> HieroglyphicText {
        self.build_top_items(list)
    }
}

/// Strip a leading JSesh header (`++JSesh_xxx value +s` lines) from a `.gly`
/// file, returning the MdC body.
///
/// Port of `stripJSeshHeader` in `jsesh-js/packages/core/src/document/header.ts`
/// and of `jsesh.io.document.JSeshInfoReader`.
pub fn strip_jsesh_header(source: &str) -> &str {
    let mut pos = 0;
    if let Some(rest) = source.strip_prefix('\u{feff}') {
        pos = source.len() - rest.len();
    }
    while source[pos..].starts_with("++JSesh_") {
        let rest = &source[pos..];
        let end = rest.find(|c| c == '\n' || c == '\r').unwrap_or(rest.len());
        pos += end;
        if pos < source.len() {
            if source[pos..].starts_with("\r\n") {
                pos += 2;
            } else {
                pos += 1;
            }
        }
    }
    &source[pos..]
}

struct BuilderState {
    current_state: TopItemState,
    dialect: MdcDialect,
}

impl Default for BuilderState {
    fn default() -> Self {
        Self {
            current_state: TopItemState::default(),
            dialect: MdcDialect::Other,
        }
    }
}

impl BuilderState {
    fn apply_toggle(&mut self, toggle: ToggleType) {
        match toggle {
            ToggleType::Black => self.current_state.is_red = false,
            ToggleType::BlackRed => self.current_state.is_red = !self.current_state.is_red,
            ToggleType::Red => self.current_state.is_red = true,
            ToggleType::ShadingOff => self.current_state.is_shaded = false,
            ToggleType::ShadingOn => self.current_state.is_shaded = true,
            ToggleType::ShadingToggle => {
                self.current_state.is_shaded = !self.current_state.is_shaded
            }
            ToggleType::Lacuna | ToggleType::LineLacuna | ToggleType::Omit => {}
        }
    }

    fn build_top_items(&mut self, list: &AstTopItemList, preserve_structure: bool) -> Vec<TopItem> {
        let mut out = Vec::new();
        for item in &list.items {
            let mut built = Vec::new();
            if preserve_structure {
                self.append_preserving_top_item(&mut built, item);
            } else {
                self.append_top_item(&mut built, item);
            }
            if !matches!(item, AstTopItem::Zone(_)) {
                for top_item in &mut built {
                    top_item.set_state(self.current_state);
                }
            }
            out.extend(built);
        }
        out
    }

    fn append_top_item(&mut self, out: &mut Vec<TopItem>, item: &AstTopItem) {
        match item {
            AstTopItem::Cadrat(cadrat) => self.flatten_cadrat(out, cadrat),
            AstTopItem::AlphabeticText(t) => out.push(TopItem::AlphabeticText(AlphabeticText {
                text: normalize_alphabetic_text(&t.script_code, &t.text),
                script: Some(t.script_code.clone()),
                state: TopItemState::default(),
            })),
            AstTopItem::StartHieroglyphicText(_) => {}
            AstTopItem::Toggle(t) => self.apply_toggle(t.toggle_type),
            AstTopItem::Superscript(s) => out.push(TopItem::Superscript(Superscript {
                text: unescape_superscript(&s.text),
                state: TopItemState::default(),
            })),
            AstTopItem::LineBreak(b) => out.push(TopItem::LineBreak(LineBreak {
                spacing: b.skip,
                alignment: line_alignment_of(&b.options),
                state: TopItemState::default(),
            })),
            AstTopItem::PageBreak(b) => out.push(TopItem::PageBreak(PageBreak {
                alignment: line_alignment_of(&b.options),
                state: TopItemState::default(),
            })),
            AstTopItem::AbsoluteTab(tab) => out.push(TopItem::AbsoluteTab(AbsoluteTab {
                stop_pos: tab.stop_width.max(0) as u32,
                state: TopItemState::default(),
            })),
            AstTopItem::Tab(tab) => out.push(TopItem::Tab(build_tab(tab))),
            AstTopItem::HRule(rule) => out.push(TopItem::HRule(HRule {
                line_type: rule.line_type,
                start_pos: rule.start_pos,
                end_pos: rule.end_pos,
                state: TopItemState::default(),
            })),
            AstTopItem::Zone(zone) => out.push(TopItem::Zone(self.build_zone(zone, false))),
            AstTopItem::RunningAnnotation(a) => {
                let (percent, fill) = running_annotation_size(&a.options);
                out.push(TopItem::RunningAnnotation(RunningAnnotation {
                    id: crate::model::new_element_id(),
                    text: String::new(),
                    annotation_kind: a.kind,
                    position: AnnotationPosition::Full,
                    percent,
                    fill,
                    state: TopItemState::default(),
                }))
            }
        }
    }

    fn append_preserving_top_item(&mut self, out: &mut Vec<TopItem>, item: &AstTopItem) {
        match item {
            AstTopItem::Cadrat(cadrat) => out.extend(self.build_cadrat_items(cadrat)),
            AstTopItem::Zone(zone) => out.push(TopItem::Zone(self.build_zone(zone, true))),
            _ => self.append_top_item(out, item),
        }
    }

    fn build_zone(&mut self, zone: &AstZone, preserve_structure: bool) -> Zone {
        let items = self.build_top_items(&zone.list, preserve_structure);
        Zone {
            id: crate::model::new_element_id(),
            name: zone
                .options
                .option_string("name", Some(""))
                .unwrap_or_default(),
            orientation: TextOrientation::Horizontal,
            content: ZoneContent { items },
            properties: build_zone_properties(&zone.options),
        }
    }

    fn build_cadrat_items(&mut self, cadrat: &AstCadrat) -> Vec<TopItem> {
        let h_boxes: Vec<HBox> = cadrat
            .h_boxes
            .iter()
            .map(|hbox| HBox {
                elements: hbox
                    .elements
                    .iter()
                    .flat_map(|element| self.convert_inner_group(element))
                    .collect(),
            })
            .collect();
        let children: Vec<TopItem> = h_boxes
            .iter()
            .flat_map(|hbox| hbox.elements.iter().cloned())
            .collect();
        let built = Cadrat {
            id: crate::model::new_element_id(),
            children,
            size: 1.0,
            shading: cadrat.shading.clamp(0, 255) as u8,
            state: TopItemState::default(),
            h_boxes,
        };
        let simplified = built.without_useless_sub_cadrats();
        let cadrat_model = simplified.unwrap_or(built);

        if cadrat_model.children.len() == 1
            && cadrat_model.shading == 0
            && cadrat.options.is_none()
        {
            return cadrat_model.children;
        }
        if cadrat_model.children.is_empty()
            && cadrat_model.shading == 0
            && cadrat.options.is_none()
        {
            return Vec::new();
        }

        vec![TopItem::Cadrat(cadrat_model)]
    }

    fn convert_inner_group(&mut self, group: &AstInnerGroup) -> Vec<TopItem> {
        let dialect = self.dialect;
        match group {
            AstInnerGroup::Hieroglyph(h) => {
                vec![TopItem::Hieroglyph(to_model_hieroglyph(h, dialect))]
            }
            AstInnerGroup::Cartouche(c) => vec![self.build_cartouche(c)],
            AstInnerGroup::Ligature(l) => vec![TopItem::Ligature(Ligature {
                hieroglyphs: l
                    .hieroglyphs
                    .iter()
                    .map(|h| to_model_hieroglyph(h, dialect))
                    .collect(),
                state: TopItemState::default(),
            })],
            AstInnerGroup::AbsoluteGroup(g) => vec![TopItem::AbsoluteGroup(AbsoluteGroup {
                hieroglyphs: g
                    .hieroglyphs
                    .iter()
                    .map(|h| to_model_hieroglyph(h, dialect))
                    .collect(),
                state: TopItemState::default(),
            })],
            AstInnerGroup::Overwrite(o) => vec![TopItem::Overwrite(Overwrite {
                first: to_model_hieroglyph(&o.first, dialect),
                second: to_model_hieroglyph(&o.second, dialect),
                state: TopItemState::default(),
            })],
            AstInnerGroup::SubCadrat(s) => vec![TopItem::SubCadrat(SubCadrat {
                content: self.basic_items_to_top_items_preserving(&s.content),
                state: TopItemState::default(),
            })],
            AstInnerGroup::Philology(p) => vec![TopItem::Philology(Philology {
                opening_kind: map_philology_kind(p.opening_kind),
                closing_kind: map_philology_kind(p.closing_kind),
                content: self.basic_items_to_top_items_preserving(&p.content),
                state: TopItemState::default(),
            })],
            AstInnerGroup::Insert(i) => vec![TopItem::Insert(Insert {
                direction: i.direction,
                target: i.target,
                options: ast_options_to_pairs(&i.options),
                first_items: self.basic_items_to_top_items_preserving(&i.first_items),
                second_items: self.basic_items_to_top_items_preserving(&i.second_items),
                state: TopItemState::default(),
            })],
            AstInnerGroup::Stack(s) => vec![TopItem::Stack(Stack {
                first_items: self.basic_items_to_top_items_preserving(&s.first_items),
                second_items: self.basic_items_to_top_items_preserving(&s.second_items),
                state: TopItemState::default(),
            })],
            AstInnerGroup::Kerning(k) => vec![TopItem::Kerning(Kerning {
                axis: k.axis,
                options: ast_options_to_pairs(&k.options),
                state: TopItemState::default(),
            })],
            AstInnerGroup::ComplexLigature(c) => {
                vec![TopItem::ComplexLigature(ComplexLigature {
                    id: crate::model::new_element_id(),
                    before_group: c
                        .before_group
                        .as_deref()
                        .map(|group| self.convert_single_inner_group(group))
                        .map(Box::new),
                    hieroglyph: to_model_hieroglyph(&c.hieroglyph, dialect),
                    after_group: c
                        .after_group
                        .as_deref()
                        .map(|group| self.convert_single_inner_group(group))
                        .map(Box::new),
                    state: TopItemState::default(),
                })]
            }
        }
    }

    fn convert_single_inner_group(&mut self, group: &AstInnerGroup) -> TopItem {
        match self.convert_inner_group(group).as_slice() {
            [item] => item.clone(),
            _ => unreachable!("an inner group must map to exactly one model item"),
        }
    }

    fn basic_items_to_top_items_preserving(&mut self, list: &AstBasicItemList) -> Vec<TopItem> {
        let mut out = Vec::new();
        for item in &list.items {
            match item {
                AstBasicItem::Cadrat(cadrat) => out.extend(self.build_cadrat_items(cadrat)),
                AstBasicItem::AlphabeticText(t) => out.push(TopItem::AlphabeticText(AlphabeticText {
                    text: normalize_alphabetic_text(&t.script_code, &t.text),
                    script: Some(t.script_code.clone()),
                    state: TopItemState::default(),
                })),
                AstBasicItem::StartHieroglyphicText(_) => {}
                AstBasicItem::Toggle(t) => self.apply_toggle(t.toggle_type),
            }
        }
        out
    }

    fn flatten_cadrat(&mut self, out: &mut Vec<TopItem>, cadrat: &AstCadrat) {
        for hbox in &cadrat.h_boxes {
            for element in &hbox.elements {
                self.flatten_inner_group(out, element);
            }
        }
    }

    fn flatten_basic_items(&mut self, out: &mut Vec<TopItem>, list: &AstBasicItemList) {
        for item in &list.items {
            match item {
                AstBasicItem::Cadrat(cadrat) => self.flatten_cadrat(out, cadrat),
                AstBasicItem::AlphabeticText(t) => out.push(TopItem::AlphabeticText(AlphabeticText {
                    text: normalize_alphabetic_text(&t.script_code, &t.text),
                    script: Some(t.script_code.clone()),
                    state: TopItemState::default(),
                })),
                AstBasicItem::StartHieroglyphicText(_) => {}
                AstBasicItem::Toggle(t) => self.apply_toggle(t.toggle_type),
            }
        }
    }

    fn flatten_inner_group(&mut self, out: &mut Vec<TopItem>, group: &AstInnerGroup) {
        let dialect = self.dialect;
        match group {
            AstInnerGroup::Hieroglyph(h) => {
                out.push(TopItem::Hieroglyph(to_model_hieroglyph(h, dialect)))
            }
            AstInnerGroup::Cartouche(c) => self.flatten_basic_items(out, &c.content),
            AstInnerGroup::Ligature(l) => out.push(TopItem::Ligature(Ligature {
                hieroglyphs: l
                    .hieroglyphs
                    .iter()
                    .map(|h| to_model_hieroglyph(h, dialect))
                    .collect(),
                state: TopItemState::default(),
            })),
            AstInnerGroup::AbsoluteGroup(g) => out.push(TopItem::AbsoluteGroup(AbsoluteGroup {
                hieroglyphs: g
                    .hieroglyphs
                    .iter()
                    .map(|h| to_model_hieroglyph(h, dialect))
                    .collect(),
                state: TopItemState::default(),
            })),
            AstInnerGroup::Overwrite(o) => out.push(TopItem::Overwrite(Overwrite {
                first: to_model_hieroglyph(&o.first, dialect),
                second: to_model_hieroglyph(&o.second, dialect),
                state: TopItemState::default(),
            })),
            AstInnerGroup::SubCadrat(s) => out.push(TopItem::SubCadrat(SubCadrat {
                content: self.basic_items_to_top_items(&s.content),
                state: TopItemState::default(),
            })),
            AstInnerGroup::Philology(p) => out.push(TopItem::Philology(Philology {
                opening_kind: map_philology_kind(p.opening_kind),
                closing_kind: map_philology_kind(p.closing_kind),
                content: self.basic_items_to_top_items(&p.content),
                state: TopItemState::default(),
            })),
            AstInnerGroup::Insert(i) => out.push(TopItem::Insert(Insert {
                direction: i.direction,
                target: i.target,
                options: ast_options_to_pairs(&i.options),
                first_items: self.basic_items_to_top_items(&i.first_items),
                second_items: self.basic_items_to_top_items(&i.second_items),
                state: TopItemState::default(),
            })),
            AstInnerGroup::Stack(s) => out.push(TopItem::Stack(Stack {
                first_items: self.basic_items_to_top_items(&s.first_items),
                second_items: self.basic_items_to_top_items(&s.second_items),
                state: TopItemState::default(),
            })),
            AstInnerGroup::Kerning(k) => out.push(TopItem::Kerning(Kerning {
                axis: k.axis,
                options: ast_options_to_pairs(&k.options),
                state: TopItemState::default(),
            })),
            AstInnerGroup::ComplexLigature(c) => {
                if let Some(before) = &c.before_group {
                    self.flatten_inner_group(out, before);
                }
                out.push(TopItem::Hieroglyph(to_model_hieroglyph(
                    &c.hieroglyph,
                    dialect,
                )));
                if let Some(after) = &c.after_group {
                    self.flatten_inner_group(out, after);
                }
            }
        }
    }

    fn build_cartouche(&mut self, c: &AstCartouche) -> TopItem {
        let inner = self.basic_items_to_top_items_preserving(&c.content);
        let cartouche_type = c.cartouche_type;
        let kind = match cartouche_type {
            CartoucheType::Serekh => CartoucheKind::Serekh,
            CartoucheType::Cartouche => CartoucheKind::Normal,
            _ => CartoucheKind::Enclosure,
        };
        TopItem::Cartouche(Cartouche {
            id: crate::model::new_element_id(),
            text: HieroglyphicText {
                top_items: inner,
                metadata: ModelMetadata::default(),
            },
            orientation: TextOrientation::Horizontal,
            decoration: None,
            kind,
            cartouche_type,
            start_part: c.start_part,
            end_part: c.end_part,
            fill: flag_of(&c.options, "fill"),
            state: TopItemState::default(),
        })
    }

    fn basic_items_to_top_items(&mut self, list: &AstBasicItemList) -> Vec<TopItem> {
        let mut out = Vec::new();
        for item in &list.items {
            match item {
                AstBasicItem::Cadrat(c) => self.flatten_cadrat(&mut out, c),
                AstBasicItem::AlphabeticText(t) => out.push(TopItem::AlphabeticText(AlphabeticText {
                    text: normalize_alphabetic_text(&t.script_code, &t.text),
                    script: Some(t.script_code.clone()),
                    state: TopItemState::default(),
                })),
                AstBasicItem::StartHieroglyphicText(_) => {}
                AstBasicItem::Toggle(t) => self.apply_toggle(t.toggle_type),
            }
        }
        out
    }
}

/// Alphabetic text as Java's `AlphabeticCharacter.fromMdcText` stores it:
/// newlines, carriage returns and tabs become spaces (they have no character
/// of their own in the model). Transliteration case markers (`^x`) stay in
/// the text, as the writer re-emits them.
fn normalize_alphabetic_text(script_code: &str, text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let transliteration = script_code == "t";
    // In transliteration, `^` marks the next letter as uppercase and is not
    // itself text. Runs of `^` set the same flag; a trailing run has no letter
    // to mark and disappears (as in `AlphabeticCharacter.fromMdcText`).
    let mut uppercase_next = false;
    for c in text.chars() {
        let c = if matches!(c, '\n' | '\r' | '\t') { ' ' } else { c };
        if transliteration && c == '^' {
            uppercase_next = true;
            continue;
        }
        if uppercase_next {
            result.push('^');
            uppercase_next = false;
        }
        result.push(c);
    }
    result
}

fn line_alignment_of(options: &AstOptionList) -> LineAlignment {
    LineAlignment::from_mdc(
        options
            .option_string("align", None)
            .as_deref()
            .unwrap_or(""),
    )
}

fn flag_of(options: &AstOptionList, name: &str) -> bool {
    options
        .options
        .iter()
        .rfind(|option| option.name == name)
        .map(|option| match &option.value {
            AstOptionValue::Flag => true,
            AstOptionValue::Text { value } => parse_flag(value).unwrap_or(false),
            AstOptionValue::Int { value } => parse_flag(&value.to_string()).unwrap_or(false),
        })
        .unwrap_or(false)
}

fn unescape_superscript(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(&next) = chars.peek() {
                if next == '\\' || next == '-' {
                    out.push(next);
                    chars.next();
                    continue;
                }
            }
        }
        out.push(c);
    }
    out
}

fn build_tab(tab: &AstTab) -> DynamicTab {
    DynamicTab {
        index: tab.options.option_int("n", 0).max(0) as u32,
        alignment: line_alignment_of(&tab.options),
        state: TopItemState::default(),
    }
}

fn running_annotation_size(options: &AstOptionList) -> (i32, bool) {
    let mut percent = 100;
    let mut fill = false;
    for option in &options.options {
        if option.name != "size" {
            continue;
        }
        match &option.value {
            AstOptionValue::Int { value } => {
                percent = if *value > 0 { *value } else { 100 };
                fill = false;
            }
            AstOptionValue::Text { value } => {
                percent = 100;
                fill = value == "fill";
            }
            AstOptionValue::Flag => {
                percent = 100;
                fill = false;
            }
        }
    }
    (percent, fill)
}

fn build_zone_properties(options: &AstOptionList) -> ZoneProperties {
    let mut layout_settings = Vec::new();
    let mut fill = false;
    for option in &options.options {
        if option.name == "fill" {
            fill = match &option.value {
                AstOptionValue::Flag => true,
                AstOptionValue::Text { value } => parse_flag(value).unwrap_or(false),
                AstOptionValue::Int { value } => parse_flag(&value.to_string()).unwrap_or(false),
            };
        }
        if !is_layout_setting_name(&option.name) {
            continue;
        }
        let value = match &option.value {
            AstOptionValue::Flag => continue,
            AstOptionValue::Text { value } => value.clone(),
            AstOptionValue::Int { value } => value.to_string(),
        };
        if let Some(setting) = parse_layout_setting(&option.name, &value) {
            if let Some((_, current)) = layout_settings
                .iter_mut()
                .find(|(name, _)| name == &option.name)
            {
                *current = setting;
            } else {
                layout_settings.push((option.name.clone(), setting));
            }
        }
    }
    let scale = positive_zone_option(options, "scale").filter(|value| *value != 100);

    ZoneProperties {
        tab_stops: Vec::new(),
        line_break: TextOrientation::Horizontal,
        layout_settings,
        scale,
        width: positive_zone_option(options, "width"),
        height: positive_zone_option(options, "height"),
        tab_gap: non_negative_zone_option(options, "tabgap"),
        separator: positive_zone_option(options, "separator"),
        frame: options.has_option("frame"),
        fill,
    }
}

fn positive_zone_option(options: &AstOptionList, name: &str) -> Option<i32> {
    let value = options.option_int(name, -1);
    (value > 0).then_some(value)
}

fn non_negative_zone_option(options: &AstOptionList, name: &str) -> Option<i32> {
    let value = options.option_int(name, -1);
    (value >= 0).then_some(value)
}

fn ast_options_to_pairs(opts: &AstOptionList) -> Vec<(String, String)> {
    opts.options
        .iter()
        .map(|o| {
            let value = match &o.value {
                AstOptionValue::Flag => String::new(),
                AstOptionValue::Text { value } => value.clone(),
                AstOptionValue::Int { value } => value.to_string(),
            };
            (o.name.clone(), value)
        })
        .collect()
}

fn map_philology_kind(kind: crate::parser::symbols::PhilologyKind) -> ModelPhilologyKind {
    match kind {
        crate::parser::symbols::PhilologyKind::ErasedSigns => ModelPhilologyKind::ErasedSigns,
        crate::parser::symbols::PhilologyKind::EditorSuperfluous => {
            ModelPhilologyKind::EditorSuperfluous
        }
        crate::parser::symbols::PhilologyKind::PreviouslyReadable => {
            ModelPhilologyKind::PreviouslyReadable
        }
        crate::parser::symbols::PhilologyKind::ScribeAddition => ModelPhilologyKind::ScribeAddition,
        crate::parser::symbols::PhilologyKind::EditorAddition => ModelPhilologyKind::EditorAddition,
        crate::parser::symbols::PhilologyKind::MinorAddition => ModelPhilologyKind::MinorAddition,
        crate::parser::symbols::PhilologyKind::Dubious => ModelPhilologyKind::Dubious,
    }
}

fn normalize_sign_code(code: &str) -> String {
    if let Some(rest) = code.strip_prefix('J') {
        format!("Aa{rest}")
    } else if code == "Ff2" {
        "V49A".to_string()
    } else if code == "`" {
        "Ff1".to_string()
    } else {
        code.to_string()
    }
}

fn to_model_hieroglyph(h: &AstHieroglyph, dialect: MdcDialect) -> Hieroglyph {
    let normalized = normalize_sign_code(&h.code);
    let sign_code = ManuelDeCodage::parse(&normalized).unwrap_or(ManuelDeCodage { code: normalized });
    let sub_type = match &h.sign_type {
        SignSubType::Plain(_) | SignSubType::Philology(_) => HieroglyphSubType::Regular,
    };
    let is_mdc_code = h.sign_type.is_mdc_code();
    Hieroglyph {
        id: crate::model::new_element_id(),
        sign_code,
        sub_type,
        is_mdc_code,
        orientation: TextOrientation::Horizontal,
        size: h.scale as f32 / 100.0,
        in_ligature: false,
        is_grammar: h.is_grammar,
        position: HieroglyphPosition::Absolute {
            x: h.x as f32,
            y: h.y as f32,
        },
        ending_code: h.ending_code,
        modifiers: h
            .modifiers
            .modifiers
            .iter()
            .map(|m| {
                let name = if dialect == MdcDialect::Macscribe && m.name == "r" {
                    "R".to_string()
                } else {
                    m.name.clone()
                };
                Modifier {
                    name,
                    value: m.value.map(|v| v.to_string()),
                }
            })
            .collect(),
        state: TopItemState::default(),
    }
}
