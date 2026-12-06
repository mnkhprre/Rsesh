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

use uuid::Uuid;

use crate::layout_settings::{is_layout_setting_name, parse_flag, parse_layout_setting};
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
    Ok(AstModelBuilder::new().build_flat(&ast))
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
        let mut text = HieroglyphicText::default();
        for item in &ast.top_items.items {
            append_preserving_top_item(&mut text.top_items, item);
        }
        text
    }

    /// Build a [`HieroglyphicText`] from a literal [`AstDocument`], **flattened**.
    ///
    /// The current coarse model; used by [`parse_mdc`]. See [`crate::mdcreader`].
    pub fn build_flat(&self, ast: &AstDocument) -> HieroglyphicText {
        self.build_top_items(&ast.top_items)
    }

    /// Build a [`HieroglyphicText`] from an [`AstTopItemList`], flattened.
    pub fn build_top_items(&self, list: &AstTopItemList) -> HieroglyphicText {
        build_text(list)
    }

    /// Flattened alias of [`build_flat`].
    pub fn build_text(&self, list: &AstTopItemList) -> HieroglyphicText {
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
        AstTopItem::Superscript(s) => out.push(TopItem::Superscript(Superscript {
            text: s.text.clone(),
        })),
        AstTopItem::LineBreak(_) => out.push(TopItem::LineBreak),
        AstTopItem::PageBreak(_) => out.push(TopItem::PageBreak),
        AstTopItem::AbsoluteTab(tab) => {
            out.push(TopItem::AbsoluteTab(tab.stop_width.max(0) as u32))
        }
        AstTopItem::Tab(tab) => out.push(TopItem::Tab(build_tab(tab))),
        AstTopItem::HRule(_) => out.push(TopItem::HRule),
        AstTopItem::Zone(zone) => out.push(TopItem::Zone(build_zone(zone))),
        AstTopItem::RunningAnnotation(a) => {
            let (percent, fill) = running_annotation_size(&a.options);
            out.push(TopItem::RunningAnnotation(RunningAnnotation {
                id: Uuid::new_v4(),
                text: String::new(),
                annotation_kind: match a.kind {
                    AstRunningAnnotationKind::Haplography => RunningAnnotationKind::Haplography,
                    AstRunningAnnotationKind::Lacuna => RunningAnnotationKind::Lacuna,
                },
                position: AnnotationPosition::Full,
                percent,
                fill,
            }))
        }
    }
}

fn build_tab(tab: &AstTab) -> DynamicTab {
    let alignment = match tab.options.option_string("align", None).as_deref() {
        Some("end") => LineAlignment::End,
        Some("center") => LineAlignment::Center,
        Some("justify") => LineAlignment::Justify,
        _ => LineAlignment::Start,
    };
    DynamicTab {
        index: tab.options.option_int("n", 0).max(0) as u32,
        alignment,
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
        properties: build_zone_properties(&zone.options),
    }
}

fn append_preserving_top_item(out: &mut Vec<TopItem>, item: &AstTopItem) {
    match item {
        AstTopItem::Cadrat(cadrat) => out.extend(build_cadrat_items(cadrat)),
        AstTopItem::Zone(zone) => out.push(TopItem::Zone(build_zone_preserving(zone))),
        _ => append_top_item(out, item),
    }
}

fn build_cadrat_items(cadrat: &AstCadrat) -> Vec<TopItem> {
    let h_boxes: Vec<HBox> = cadrat
        .h_boxes
        .iter()
        .map(|hbox| HBox {
            elements: hbox.elements.iter().flat_map(convert_inner_group).collect(),
        })
        .collect();
    let children: Vec<TopItem> = h_boxes
        .iter()
        .flat_map(|hbox| hbox.elements.iter().cloned())
        .collect();

    if children.len() == 1 && cadrat.shading == 0 && cadrat.options.is_none() {
        return children;
    }
    if children.is_empty() && cadrat.shading == 0 && cadrat.options.is_none() {
        return Vec::new();
    }

    vec![TopItem::Cadrat(Cadrat {
        id: Uuid::new_v4(),
        children,
        size: 1.0,
        shading: cadrat.shading.clamp(0, 255) as u8,
        state: TopItemState {
            is_red: false,
            is_shaded: cadrat.shading != 0,
        },
        h_boxes,
    })]
}

fn build_zone_preserving(zone: &AstZone) -> Zone {
    let mut items = Vec::new();
    for item in &zone.list.items {
        append_preserving_top_item(&mut items, item);
    }
    Zone {
        id: Uuid::new_v4(),
        name: zone
            .options
            .option_string("name", Some(""))
            .unwrap_or_default(),
        orientation: TextOrientation::Horizontal,
        content: ZoneContent { items },
        properties: build_zone_properties(&zone.options),
    }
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

fn convert_inner_group(group: &AstInnerGroup) -> Vec<TopItem> {
    match group {
        AstInnerGroup::Hieroglyph(h) => vec![TopItem::Hieroglyph(to_model_hieroglyph(h))],
        AstInnerGroup::Cartouche(c) => vec![build_cartouche(c)],
        AstInnerGroup::Ligature(l) => vec![TopItem::Ligature(Ligature {
            hieroglyphs: l.hieroglyphs.iter().map(to_model_hieroglyph).collect(),
        })],
        AstInnerGroup::AbsoluteGroup(g) => vec![TopItem::AbsoluteGroup(AbsoluteGroup {
            hieroglyphs: g.hieroglyphs.iter().map(to_model_hieroglyph).collect(),
        })],
        AstInnerGroup::Overwrite(o) => vec![TopItem::Overwrite(Overwrite {
            first: to_model_hieroglyph(&o.first),
            second: to_model_hieroglyph(&o.second),
        })],
        AstInnerGroup::SubCadrat(s) => vec![TopItem::SubCadrat(SubCadrat {
            content: basic_items_to_top_items_preserving(&s.content),
        })],
        AstInnerGroup::Philology(p) => vec![TopItem::Philology(Philology {
            opening_kind: map_philology_kind(p.opening_kind),
            closing_kind: map_philology_kind(p.closing_kind),
            content: basic_items_to_top_items_preserving(&p.content),
        })],
        AstInnerGroup::Insert(i) => vec![TopItem::Insert(Insert {
            direction: map_insert_direction(i.direction),
            target: i.target,
            options: ast_options_to_pairs(&i.options),
            first_items: basic_items_to_top_items_preserving(&i.first_items),
            second_items: basic_items_to_top_items_preserving(&i.second_items),
        })],
        AstInnerGroup::Stack(s) => vec![TopItem::Stack(Stack {
            first_items: basic_items_to_top_items_preserving(&s.first_items),
            second_items: basic_items_to_top_items_preserving(&s.second_items),
        })],
        AstInnerGroup::Kerning(k) => vec![TopItem::Kerning(Kerning {
            axis: map_kerning_axis(k.axis),
            options: ast_options_to_pairs(&k.options),
        })],
        AstInnerGroup::ComplexLigature(c) => {
            vec![TopItem::ComplexLigature(ComplexLigature {
                id: Uuid::new_v4(),
                before_group: c
                    .before_group
                    .as_deref()
                    .map(convert_single_inner_group)
                    .map(Box::new),
                hieroglyph: to_model_hieroglyph(&c.hieroglyph),
                after_group: c
                    .after_group
                    .as_deref()
                    .map(convert_single_inner_group)
                    .map(Box::new),
            })]
        }
    }
}

fn convert_single_inner_group(group: &AstInnerGroup) -> TopItem {
    match convert_inner_group(group).as_slice() {
        [item] => item.clone(),
        _ => unreachable!("an inner group must map to exactly one model item"),
    }
}

fn basic_items_to_top_items_preserving(list: &AstBasicItemList) -> Vec<TopItem> {
    let mut out = Vec::new();
    for item in &list.items {
        match item {
            AstBasicItem::Cadrat(cadrat) => out.extend(build_cadrat_items(cadrat)),
            AstBasicItem::AlphabeticText(t) => out.push(TopItem::AlphabeticText(AlphabeticText {
                text: t.text.clone(),
                script: Some(t.script_code.clone()),
            })),
            AstBasicItem::StartHieroglyphicText(_) | AstBasicItem::Toggle(_) => {}
        }
    }
    out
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
            AstBasicItem::AlphabeticText(t) => out.push(TopItem::AlphabeticText(AlphabeticText {
                text: t.text.clone(),
                script: Some(t.script_code.clone()),
            })),
            AstBasicItem::StartHieroglyphicText(_) | AstBasicItem::Toggle(_) => {}
        }
    }
}

fn flatten_inner_group(out: &mut Vec<TopItem>, group: &AstInnerGroup) {
    match group {
        AstInnerGroup::Hieroglyph(h) => out.push(TopItem::Hieroglyph(to_model_hieroglyph(h))),
        AstInnerGroup::Cartouche(c) => flatten_basic_items(out, &c.content),
        AstInnerGroup::Ligature(l) => out.push(TopItem::Ligature(Ligature {
            hieroglyphs: l.hieroglyphs.iter().map(to_model_hieroglyph).collect(),
        })),
        AstInnerGroup::AbsoluteGroup(g) => out.push(TopItem::AbsoluteGroup(AbsoluteGroup {
            hieroglyphs: g.hieroglyphs.iter().map(to_model_hieroglyph).collect(),
        })),
        AstInnerGroup::Overwrite(o) => out.push(TopItem::Overwrite(Overwrite {
            first: to_model_hieroglyph(&o.first),
            second: to_model_hieroglyph(&o.second),
        })),
        AstInnerGroup::SubCadrat(s) => out.push(TopItem::SubCadrat(SubCadrat {
            content: basic_items_to_top_items(&s.content),
        })),
        AstInnerGroup::Philology(p) => out.push(TopItem::Philology(Philology {
            opening_kind: map_philology_kind(p.opening_kind),
            closing_kind: map_philology_kind(p.closing_kind),
            content: basic_items_to_top_items(&p.content),
        })),
        AstInnerGroup::Insert(i) => out.push(TopItem::Insert(Insert {
            direction: map_insert_direction(i.direction),
            target: i.target,
            options: ast_options_to_pairs(&i.options),
            first_items: basic_items_to_top_items(&i.first_items),
            second_items: basic_items_to_top_items(&i.second_items),
        })),
        AstInnerGroup::Stack(s) => out.push(TopItem::Stack(Stack {
            first_items: basic_items_to_top_items(&s.first_items),
            second_items: basic_items_to_top_items(&s.second_items),
        })),
        AstInnerGroup::Kerning(k) => out.push(TopItem::Kerning(Kerning {
            axis: map_kerning_axis(k.axis),
            options: ast_options_to_pairs(&k.options),
        })),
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

fn build_cartouche(c: &AstCartouche) -> TopItem {
    let inner = basic_items_to_top_items_preserving(&c.content);
    let cartouche_type = map_cartouche_type(c.cartouche_type);
    let kind = match cartouche_type {
        CartoucheType::Serekh => CartoucheKind::Serekh,
        CartoucheType::Cartouche => CartoucheKind::Normal,
        _ => CartoucheKind::Enclosure,
    };
    TopItem::Cartouche(Cartouche {
        id: Uuid::new_v4(),
        text: HieroglyphicText {
            top_items: inner,
            metadata: ModelMetadata::default(),
        },
        orientation: TextOrientation::Horizontal,
        decoration: None,
        kind,
        cartouche_type,
        start_part: map_cartouche_part(c.start_part),
        end_part: map_cartouche_part(c.end_part),
    })
}

fn map_cartouche_type(t: AstCartoucheType) -> CartoucheType {
    match t {
        AstCartoucheType::Cartouche => CartoucheType::Cartouche,
        AstCartoucheType::Serekh => CartoucheType::Serekh,
        AstCartoucheType::Hwt => CartoucheType::Hwt,
        AstCartoucheType::Castle => CartoucheType::Castle,
        AstCartoucheType::CircularEnclosure => CartoucheType::CircularEnclosure,
    }
}

fn map_cartouche_part(p: AstCartouchePart) -> CartouchePart {
    match p {
        AstCartouchePart::None => CartouchePart::None,
        AstCartouchePart::First => CartouchePart::First,
        AstCartouchePart::Second => CartouchePart::Second,
        AstCartouchePart::Third => CartouchePart::Third,
    }
}

fn basic_items_to_top_items(list: &AstBasicItemList) -> Vec<TopItem> {
    let mut out = Vec::new();
    for item in &list.items {
        match item {
            AstBasicItem::Cadrat(c) => flatten_cadrat(&mut out, c),
            AstBasicItem::AlphabeticText(t) => out.push(TopItem::AlphabeticText(AlphabeticText {
                text: t.text.clone(),
                script: Some(t.script_code.clone()),
            })),
            AstBasicItem::StartHieroglyphicText(_) | AstBasicItem::Toggle(_) => {}
        }
    }
    out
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

fn map_insert_direction(d: InsertDirection) -> ModelInsertDirection {
    match d {
        InsertDirection::Start => ModelInsertDirection::Start,
        InsertDirection::End => ModelInsertDirection::End,
        InsertDirection::Top => ModelInsertDirection::Top,
        InsertDirection::Bottom => ModelInsertDirection::Bottom,
        InsertDirection::TopStart => ModelInsertDirection::TopStart,
        InsertDirection::BottomStart => ModelInsertDirection::BottomStart,
        InsertDirection::TopEnd => ModelInsertDirection::TopEnd,
        InsertDirection::BottomEnd => ModelInsertDirection::BottomEnd,
        InsertDirection::Center => ModelInsertDirection::Center,
    }
}

fn map_kerning_axis(axis: KerningAxis) -> ModelKerningAxis {
    match axis {
        KerningAxis::Horizontal => ModelKerningAxis::Horizontal,
        KerningAxis::Vertical => ModelKerningAxis::Vertical,
    }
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

fn to_model_hieroglyph(h: &AstHieroglyph) -> Hieroglyph {
    let sign_code = ManuelDeCodage::parse(&h.code).unwrap_or_else(|_| ManuelDeCodage {
        code: h.code.clone(),
    });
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
        ending_code: match h.ending_code {
            WordEnding::None => ModelWordEnding::None,
            WordEnding::WordEnd => ModelWordEnding::WordEnd,
            WordEnding::SentenceEnd => ModelWordEnding::SentenceEnd,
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
