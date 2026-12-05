//! AST -> document model bridge for the MdC parser (`mdcreader` layer).
//!
//! The parser layer produces an [`crate::parser::ast::AstDocument`] (literal
//! parse tree). This layer maps that AST onto the document model
//! ([`crate::model`]) and provides the high-level `parse_mdc` entry point used
//! by the API, writer, I/O and Tauri layers.
//!
//! The Rust model is still coarser than the Java one (a cadrat has no explicit
//! rows yet), so the bridge flattens the nested AST groups into a sequence of
//! [`TopItem::Hieroglyph`] values, keeping the top-level structural items
//! (breaks, tabs, rules, zones, running annotations). This is a placeholder
//! until the model gains the full `Cadrat`/`HBox` structure.

use uuid::Uuid;

use crate::model::*;
use crate::parser::ast::*;
use crate::parser::parser::parse_document;
use crate::parser::symbols::SignSubType;

/// Parse a Manuel de Codage string into a [`HieroglyphicText`] document.
///
/// A leading JSesh `++JSesh_xxx value +s` header (as found in `.gly` files) is
/// stripped first; the parser itself only sees the MdC body.
pub fn parse_mdc(mdc: &str) -> ModelResult<HieroglyphicText> {
    let body = strip_jsesh_header(mdc);
    let ast = parse_document(body).map_err(|e| ModelError::ParserError(e.to_string()))?;
    Ok(AstModelBuilder::new().build(&ast))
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

    /// Build a [`HieroglyphicText`] from a literal [`AstDocument`].
    pub fn build(&self, ast: &AstDocument) -> HieroglyphicText {
        self.build_top_items(&ast.top_items)
    }

    /// Build a [`HieroglyphicText`] from an [`AstTopItemList`].
    pub fn build_top_items(&self, list: &AstTopItemList) -> HieroglyphicText {
        build_text(list)
    }
}

/// Strip a leading JSesh header (`++JSesh_xxx value +s` lines) from a `.gly`
/// file, returning the MdC body.
///
/// Port of `stripJSeshHeader` in `jsesh-js/packages/core/src/document/header.ts`
/// and of `jsesh.io.document.JSeshInfoReader`.
pub fn strip_jsesh_header(source: &str) -> &str {
    let mut pos = 0;
    if let Some(rest) = source.strip_prefix('\u{feff}') {        pos = source.len() - rest.len();
    }
    while source[pos..].starts_with("++JSesh_") {
        let rest = &source[pos..];
        let end = rest
            .find(|c| c == '\n' || c == '\r')
            .unwrap_or(rest.len());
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

fn build_text(list: &AstTopItemList) -> HieroglyphicText {
    let mut text = HieroglyphicText::default();
    for item in &list.items {
        append_top_item(&mut text.top_items, item);
    }
    text
}

fn append_top_item(out: &mut Vec<TopItem>, item: &AstTopItem) {
    match item {
        AstTopItem::Cadrat(cadrat) => flatten_cadrat(out, cadrat),
        AstTopItem::AlphabeticText(t) => out.push(TopItem::AlphabeticText(AlphabeticText {
            text: t.text.clone(),
            script: Some(t.script_code.clone()),
        })),
        AstTopItem::StartHieroglyphicText(_) | AstTopItem::Toggle(_) => {
            // The current model has no place for these markers.
        }
        AstTopItem::Superscript(s) => out.push(TopItem::AlphabeticText(AlphabeticText {
            text: s.text.clone(),
            script: None,
        })),
        AstTopItem::LineBreak(_) => out.push(TopItem::LineBreak),
        AstTopItem::PageBreak(_) => out.push(TopItem::PageBreak),
        AstTopItem::AbsoluteTab(tab) => {
            out.push(TopItem::AbsoluteTab(tab.stop_width.max(0) as u32))
        }
        AstTopItem::Tab(_) => out.push(TopItem::Tab(None)),
        AstTopItem::HRule(_) => out.push(TopItem::HRule),
        AstTopItem::Zone(zone) => out.push(TopItem::Zone(build_zone(zone))),
        AstTopItem::RunningAnnotation(a) => {
            out.push(TopItem::RunningAnnotation(RunningAnnotation {
                id: Uuid::new_v4(),
                text: String::new(),
                annotation_kind: match a.kind {
                    AstRunningAnnotationKind::Haplography => RunningAnnotationKind::Haplography,
                    AstRunningAnnotationKind::Lacuna => RunningAnnotationKind::Lacuna,
                },
                position: AnnotationPosition::Full,
            }))
        }
    }
}

fn build_zone(zone: &AstZone) -> Zone {
    let mut items = Vec::new();
    for item in &zone.list.items {
        append_top_item(&mut items, item);
    }
    Zone {
        id: Uuid::new_v4(),
        name: zone
            .options
            .option_string("name", Some(""))
            .unwrap_or_default(),
        orientation: TextOrientation::Horizontal,
        content: ZoneContent { items },
        properties: ZoneProperties {
            tab_stops: Vec::new(),
            line_break: TextOrientation::Horizontal,
        },
    }
}

fn flatten_cadrat(out: &mut Vec<TopItem>, cadrat: &AstCadrat) {
    for hbox in &cadrat.h_boxes {
        for element in &hbox.elements {
            flatten_inner_group(out, element);
        }
    }
}

fn flatten_basic_items(out: &mut Vec<TopItem>, list: &AstBasicItemList) {
    for item in &list.items {
        match item {
            AstBasicItem::Cadrat(cadrat) => flatten_cadrat(out, cadrat),
            AstBasicItem::AlphabeticText(t) => {
                out.push(TopItem::AlphabeticText(AlphabeticText {
                    text: t.text.clone(),
                    script: Some(t.script_code.clone()),
                }))
            }
            AstBasicItem::StartHieroglyphicText(_) | AstBasicItem::Toggle(_) => {}
        }
    }
}

fn flatten_inner_group(out: &mut Vec<TopItem>, group: &AstInnerGroup) {
    match group {
        AstInnerGroup::Hieroglyph(h) => out.push(TopItem::Hieroglyph(to_model_hieroglyph(h))),
        AstInnerGroup::Cartouche(c) => flatten_basic_items(out, &c.content),
        AstInnerGroup::Ligature(l) => {
            for h in &l.hieroglyphs {
                out.push(TopItem::Hieroglyph(to_model_hieroglyph(h)));
            }
        }
        AstInnerGroup::AbsoluteGroup(g) => {
            for h in &g.hieroglyphs {
                out.push(TopItem::Hieroglyph(to_model_hieroglyph(h)));
            }
        }
        AstInnerGroup::Overwrite(o) => {
            out.push(TopItem::Hieroglyph(to_model_hieroglyph(&o.first)));
            out.push(TopItem::Hieroglyph(to_model_hieroglyph(&o.second)));
        }
        AstInnerGroup::SubCadrat(s) => flatten_basic_items(out, &s.content),
        AstInnerGroup::Philology(p) => flatten_basic_items(out, &p.content),
        AstInnerGroup::Insert(i) => {
            flatten_basic_items(out, &i.first_items);
            flatten_basic_items(out, &i.second_items);
        }
        AstInnerGroup::Stack(s) => {
            flatten_basic_items(out, &s.first_items);
            flatten_basic_items(out, &s.second_items);
        }
        AstInnerGroup::Kerning(_) => {}
        AstInnerGroup::ComplexLigature(c) => {
            if let Some(before) = &c.before_group {
                flatten_inner_group(out, before);
            }
            out.push(TopItem::Hieroglyph(to_model_hieroglyph(&c.hieroglyph)));
            if let Some(after) = &c.after_group {
                flatten_inner_group(out, after);
            }
        }
    }
}

fn to_model_hieroglyph(h: &AstHieroglyph) -> Hieroglyph {
    let sign_code = ManuelDeCodage::parse(&h.code)
        .unwrap_or_else(|_| ManuelDeCodage { code: h.code.clone() });
    let sub_type = match &h.sign_type {
        SignSubType::Plain(_) | SignSubType::Philology(_) => HieroglyphSubType::Regular,
    };
    Hieroglyph {
        id: Uuid::new_v4(),
        sign_code,
        sub_type,
        orientation: TextOrientation::Horizontal,
        size: h.scale as f32 / 100.0,
        in_ligature: false,
        is_grammar: h.is_grammar,
        position: HieroglyphPosition::Absolute {
            x: h.x as f32,
            y: h.y as f32,
        },
        modifiers: h
            .modifiers
            .modifiers
            .iter()
            .map(|m| Modifier {
                name: m.name.clone(),
                value: m.value.map(|v| v.to_string()),
            })
            .collect(),
    }
}
