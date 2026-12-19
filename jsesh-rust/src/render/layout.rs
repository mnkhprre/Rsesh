//! Layout engine computing view sizes, positions, scales, and wrapping.
//! Port of `jsesh-js/packages/core/src/render/layout.ts`.

use std::collections::HashMap;

use uuid::Uuid;

use crate::glyphs::LigatureZone;
use crate::layout_settings::{LayoutOrientation, SettingValue};
use crate::model::{
    Cadrat, Cartouche, HBox, HieroglyphicText, LineAlignment, ModelPhilologyKind, TextDirection,
    TextOrientation, TopItem, Zone, ZoneProperties,
};
use crate::render::glyph_drawer::{scale_zone, HieroglyphDrawer, resolve_hieroglyph_info};
use crate::render::insert::{
    enlarged_frame, fit_insertion, has_kerning, kerning_of, placed_box, FitRequest,
    HorizontalSide, Kerner, KerningPacker, Outline, VerticalSide, ViewOutlineExtractor,
};
use crate::render::path::transform_path;
use crate::render::style::{
    compute_cartouche_part_length, compute_cartouche_secondary_length, philology_width,
    symbol_codes, apply_layout_settings, JSeshStyle, NO_PAGE,
};
use crate::render::text::{
    alphabetic_chars_from_mdc, display_string, is_break_after_char, TextMeasurer, TextRun,
};
use crate::render::view::{HieroglyphViewInfo, MDCView, Point, Rect, ViewModel, ViewSide};
use crate::shared_vocabulary::KerningAxis;

pub const FILL_EPSILON: f64 = 1e-2;

pub struct LayoutContext<'a> {
    pub style: &'a JSeshStyle,
    pub drawer: &'a HieroglyphDrawer<'a>,
    pub measurer: &'a dyn TextMeasurer,
}

pub fn build_view(text: &HieroglyphicText, context: &LayoutContext<'_>) -> MDCView {
    let end = text.top_items.len();
    build_view_range(text, context, 0, end)
}

pub fn build_view_range(
    text: &HieroglyphicText,
    context: &LayoutContext<'_>,
    start: usize,
    end: usize,
) -> MDCView {
    let start = start.min(text.top_items.len());
    let end = end.min(text.top_items.len()).max(start);
    let mut layout = Layout::new(context);
    build_document_view(&text.top_items[start..end], &mut layout)
}

/// What a layout of a whole text leaves for the next one, so that an edit
/// only builds the views of the top items it changed.
///
/// The views of the top items depend only on the items and on the style;
/// placing them on lines is redone every time. Used by the editor, which lays
/// out the text again after each keystroke.
#[derive(Debug, Clone, Default)]
pub struct TopItemViewReuse {
    /// The top items of the text laid out last.
    items: Vec<TopItem>,
    /// How many views of the document view each item gave.
    view_counts: Vec<usize>,
    /// The style the views were built with.
    style: JSeshStyle,
}

/// Builds the view of a whole text like [build_view], reusing the views of
/// `previous` (a view built by this function, and what it returned) for the
/// top items found unchanged at the start and the end of the text.
///
/// Gives the same view as [build_view]. Returns the record to pass to the
/// next call.
pub fn build_view_reusing(
    text: &HieroglyphicText,
    context: &LayoutContext<'_>,
    previous: Option<(MDCView, TopItemViewReuse)>,
) -> (MDCView, TopItemViewReuse) {
    let items = &text.top_items;
    let mut layout = Layout::new(context);
    let mut view = MDCView::new(ViewModel::HieroglyphicText);
    let mut view_counts = Vec::with_capacity(items.len());

    let reusable = previous.filter(|(old_view, old)| {
        old.style == *context.style
            && old.view_counts.len() == old.items.len()
            && old.view_counts.iter().sum::<usize>() == old_view.subviews.len()
    });
    if let Some((old_view, old)) = reusable {
        let max_common = old.items.len().min(items.len());
        let prefix = old
            .items
            .iter()
            .zip(items)
            .take_while(|(a, b)| a == b)
            .count();
        let suffix = old
            .items
            .iter()
            .rev()
            .zip(items.iter().rev())
            .take(max_common - prefix)
            .take_while(|(a, b)| a == b)
            .count();
        let prefix_views: usize = old.view_counts[..prefix].iter().sum();
        let suffix_views: usize = old.view_counts[old.items.len() - suffix..].iter().sum();
        let mut old_subviews = old_view.subviews;
        let tail = old_subviews.split_off(old_subviews.len() - suffix_views);
        old_subviews.truncate(prefix_views);

        view.subviews = old_subviews;
        view_counts.extend_from_slice(&old.view_counts[..prefix]);
        for item in &items[prefix..items.len() - suffix] {
            let before = view.subviews.len();
            build_top_items_into(std::slice::from_ref(item), false, false, &mut layout, &mut view.subviews);
            view_counts.push(view.subviews.len() - before);
        }
        view.subviews.extend(tail);
        view_counts.extend_from_slice(&old.view_counts[old.items.len() - suffix..]);
        layout.layout(&mut view);

        // The items kept are equal to the new ones: only the changed ones
        // are copied (copying a large text at each keystroke is slow).
        let mut kept = old.items;
        let kept_tail = kept.split_off(kept.len() - suffix);
        kept.truncate(prefix);
        kept.extend_from_slice(&items[prefix..items.len() - suffix]);
        kept.extend(kept_tail);
        return (
            view,
            TopItemViewReuse {
                items: kept,
                view_counts,
                style: old.style,
            },
        );
    } else {
        for item in items {
            let before = view.subviews.len();
            build_top_items_into(std::slice::from_ref(item), false, false, &mut layout, &mut view.subviews);
            view_counts.push(view.subviews.len() - before);
        }
    }
    layout.layout(&mut view);
    (
        view,
        TopItemViewReuse {
            items: items.clone(),
            view_counts,
            style: context.style.clone(),
        },
    )
}

pub fn zone_length_unit(style: &JSeshStyle) -> f64 {
    style.geometry.percent_unit()
}

pub fn zone_frame_padding(style: &JSeshStyle) -> f64 {
    style.geometry.cartouche_margin + style.geometry.cartouche_line_width
}

pub fn zone_fills(p: &ZoneProperties, parent_horizontal: bool) -> bool {
    p.fill && (if parent_horizontal { p.width } else { p.height }).is_none()
}

pub fn zone_scale_factor(p: &ZoneProperties) -> f64 {
    match p.scale {
        Some(s) if s > 0 && s != 100 => s as f64 / 100.0,
        _ => 1.0,
    }
}

pub fn zone_style(
    parent: &JSeshStyle,
    p: &ZoneProperties,
    forced_width: f64,
    forced_height: f64,
) -> JSeshStyle {
    let unit = zone_length_unit(parent);
    let orientation = p
        .layout_settings
        .iter()
        .rev()
        .find_map(|(k, v)| match (k.as_str(), v) {
            ("layout", SettingValue::Orientation(o)) => Some(match o {
                LayoutOrientation::Horizontal => TextOrientation::Horizontal,
                LayoutOrientation::Vertical => TextOrientation::Vertical,
            }),
            _ => None,
        })
        .unwrap_or(parent.options.text_orientation);

    let width = if !forced_width.is_nan() {
        forced_width
    } else if let Some(w) = p.width {
        w as f64 * unit
    } else {
        0.0
    };
    let height = if !forced_height.is_nan() {
        forced_height
    } else if let Some(h) = p.height {
        h as f64 * unit
    } else {
        0.0
    };

    let mut base = parent.clone();
    base.options.paged = false;
    base.options.ignore_line_alignment = false;
    base.geometry.left_margin = 0.0;
    base.geometry.top_margin = 0.0;
    base.geometry.page = NO_PAGE;
    base.geometry.wrap_width = if orientation == TextOrientation::Horizontal {
        width
    } else {
        0.0
    };
    base.geometry.column_height = if orientation != TextOrientation::Horizontal {
        height
    } else {
        0.0
    };

    apply_layout_settings(&mut base, &p.layout_settings, parent.geometry.unit);
    base
}

fn forced_inner_length(p: &ZoneProperties, outer_length: f64, parent_style: &JSeshStyle) -> f64 {
    let padding = if p.frame {
        zone_frame_padding(parent_style)
    } else {
        0.0
    };
    (outer_length - 2.0 * padding).max(0.0) / zone_scale_factor(p)
}

fn philology_symbol_code(kind: ModelPhilologyKind) -> i32 {
    match kind {
        ModelPhilologyKind::ErasedSigns => symbol_codes::ERASEDSIGNS,
        ModelPhilologyKind::EditorAddition => symbol_codes::EDITORADDITION,
        ModelPhilologyKind::EditorSuperfluous => symbol_codes::EDITORSUPERFLUOUS,
        ModelPhilologyKind::PreviouslyReadable => symbol_codes::PREVIOUSLYREADABLE,
        ModelPhilologyKind::ScribeAddition => symbol_codes::SCRIBEADDITION,
        ModelPhilologyKind::MinorAddition => symbol_codes::MINORADDITION,
        ModelPhilologyKind::Dubious => symbol_codes::DUBIOUS,
    }
}

fn option_i32(options: &[(String, String)], key: &str, default: i32) -> i32 {
    options
        .iter()
        .rfind(|(k, _)| k == key)
        .and_then(|(_, v)| v.parse::<i32>().ok())
        .unwrap_or(default)
}

fn top_item_is_inner_group(item: &TopItem) -> bool {
    matches!(
        item,
        TopItem::Hieroglyph(_)
            | TopItem::Cartouche(_)
            | TopItem::Ligature(_)
            | TopItem::AbsoluteGroup(_)
            | TopItem::Overwrite(_)
            | TopItem::Insert(_)
            | TopItem::Stack(_)
            | TopItem::Kerning(_)
            | TopItem::ComplexLigature(_)
            | TopItem::SubCadrat(_)
            | TopItem::Philology(_)
    )
}

fn normalized_cadrat(c: &Cadrat) -> Cadrat {
    if !c.h_boxes.is_empty() || c.children.is_empty() {
        c.clone()
    } else {
        let mut out = c.clone();
        out.h_boxes = vec![HBox {
            elements: c.children.clone(),
        }];
        out
    }
}

fn item_contains_only_one_sign(item: &TopItem) -> bool {
    match item {
        TopItem::Hieroglyph(_) => true,
        TopItem::AbsoluteGroup(g) => g.hieroglyphs.len() == 1,
        TopItem::SubCadrat(s) => {
            s.content.len() == 1 && item_contains_only_one_sign(&s.content[0])
        }
        TopItem::Cadrat(c) => {
            let norm = normalized_cadrat(c);
            norm.h_boxes.len() == 1
                && norm.h_boxes[0].elements.len() == 1
                && item_contains_only_one_sign(&norm.h_boxes[0].elements[0])
        }
        _ => false,
    }
}

fn cadrat_contains_only_one_sign(c: &Cadrat) -> bool {
    c.h_boxes.len() == 1
        && c.h_boxes[0].elements.len() == 1
        && item_contains_only_one_sign(&c.h_boxes[0].elements[0])
}

fn view_lone_sign(view: &MDCView) -> Option<&HieroglyphViewInfo> {
    match &view.model {
        ViewModel::Hieroglyph(h) => Some(h),
        ViewModel::AbsoluteGroup(_) if view.subviews.len() == 1 => {
            view_lone_sign(&view.subviews[0])
        }
        ViewModel::SubCadrat => {
            let list = view.subviews.first()?;
            if list.subviews.len() != 1 {
                return None;
            }
            view_lone_sign(&list.subviews[0])
        }
        ViewModel::BasicItemList if view.subviews.len() == 1 => {
            view_lone_sign(&view.subviews[0])
        }
        ViewModel::Cadrat { .. } => {
            if view.subviews.len() != 1 {
                return None;
            }
            let hbox = &view.subviews[0];
            if hbox.subviews.len() != 1 {
                return None;
            }
            view_lone_sign(&hbox.subviews[0])
        }
        _ => None,
    }
}

// ---- View construction & layout driver ----

fn build_document_view(items: &[TopItem], layout: &mut Layout<'_>) -> MDCView {
    let mut view = MDCView::new(ViewModel::HieroglyphicText);
    build_top_items_into(items, false, false, layout, &mut view.subviews);
    layout.layout(&mut view);
    view
}

fn build_zone_content_view(zone: &Zone, layout: &mut Layout<'_>) -> MDCView {
    let mut content_view = MDCView::new(ViewModel::ZoneContent(zone.clone()));
    layout.pre_layout_zone_content(zone);
    build_top_items_into(&zone.content.items, false, false, layout, &mut content_view.subviews);
    layout.layout(&mut content_view);
    layout.post_layout_zone_content();
    content_view
}

fn build_top_items_into(
    items: &[TopItem],
    in_subcadrat: bool,
    alone_in_quadrat: bool,
    layout: &mut Layout<'_>,
    out: &mut Vec<MDCView>,
) {
    for item in items {
        if top_item_is_inner_group(item) {
            let synthetic = Cadrat {
                id: Uuid::nil(),
                children: vec![item.clone()],
                size: 1.0,
                shading: 0,
                state: item.state(),
                h_boxes: vec![HBox {
                    elements: vec![item.clone()],
                }],
            };
            out.push(build_cadrat_view(&synthetic, in_subcadrat, layout));
            continue;
        }
        match item {
            TopItem::Cadrat(c) => {
                out.push(build_cadrat_view(c, in_subcadrat, layout));
            }
            TopItem::AlphabeticText(t) => {
                if t.script.as_deref() == Some("+") {
                    let mut v = MDCView::new(ViewModel::MdcComment(t.text.clone()));
                    layout.layout(&mut v);
                    out.push(v);
                } else {
                    for ch in alphabetic_chars_from_mdc(
                        t.script.as_deref().unwrap_or("l"),
                        &t.text,
                        t.state,
                    ) {
                        let mut v = MDCView::new(ViewModel::AlphabeticCharacter(ch));
                        layout.layout(&mut v);
                        out.push(v);
                    }
                }
            }
            TopItem::Superscript(s) => {
                let mut v = MDCView::new(ViewModel::Superscript(s.text.clone()));
                layout.layout(&mut v);
                out.push(v);
            }
            TopItem::LineBreak(b) => {
                let mut v = MDCView::new(ViewModel::LineBreak(*b));
                layout.layout(&mut v);
                out.push(v);
            }
            TopItem::PageBreak(b) => {
                let mut v = MDCView::new(ViewModel::PageBreak(*b));
                layout.layout(&mut v);
                out.push(v);
            }
            TopItem::AbsoluteTab(t) => {
                let mut v = MDCView::new(ViewModel::AbsoluteTab(t.stop_pos));
                layout.layout(&mut v);
                out.push(v);
            }
            TopItem::Tab(t) => {
                let mut v = MDCView::new(ViewModel::Tab(*t));
                layout.layout(&mut v);
                out.push(v);
            }
            TopItem::HRule(r) => {
                let mut v = MDCView::new(ViewModel::HRule(*r));
                layout.layout(&mut v);
                out.push(v);
            }
            TopItem::RunningAnnotation(a) => {
                let mut v = MDCView::new(ViewModel::RunningAnnotation(a.clone()));
                layout.layout(&mut v);
                out.push(v);
            }
            TopItem::Zone(zone) => {
                let mut zv = MDCView::new(ViewModel::Zone(zone.clone()));
                let cv = build_zone_content_view(zone, layout);
                zv.subviews.push(cv);
                layout.layout(&mut zv);
                out.push(zv);
            }
            TopItem::Other => {
                let _ = alone_in_quadrat;
            }
            _ => unreachable!("handled by top_item_is_inner_group"),
        }
    }
}

fn build_cadrat_view(c: &Cadrat, in_subcadrat: bool, layout: &mut Layout<'_>) -> MDCView {
    let model = normalized_cadrat(c);
    let alone = cadrat_contains_only_one_sign(&model);
    let mut subviews = Vec::with_capacity(model.h_boxes.len());
    for hbox in &model.h_boxes {
        subviews.push(build_hbox_view(hbox, in_subcadrat, alone, layout));
    }
    let mut v = MDCView::new(ViewModel::Cadrat {
        model,
        embedded: in_subcadrat,
    });
    v.subviews = subviews;
    layout.layout(&mut v);
    v
}

fn build_hbox_view(
    hbox: &HBox,
    in_subcadrat: bool,
    alone_in_quadrat: bool,
    layout: &mut Layout<'_>,
) -> MDCView {
    let mut kerning_axis = None;
    let mut all_kerning = !hbox.elements.is_empty();
    for el in &hbox.elements {
        if let TopItem::Kerning(k) = el {
            kerning_axis = Some(k.axis);
        } else {
            all_kerning = false;
        }
    }
    let effective_axis = if all_kerning { kerning_axis } else { None };
    let is_wide = hbox.elements.len() == 1
        && matches!(&hbox.elements[0], TopItem::Hieroglyph(h) if resolve_hieroglyph_info(h).is_wide);

    let mut v = MDCView::new(ViewModel::HBox {
        kerning_axis: effective_axis,
        is_wide,
    });
    for el in &hbox.elements {
        v.subviews
            .push(build_inner_group_view(el, in_subcadrat, alone_in_quadrat, layout));
    }
    layout.layout(&mut v);
    v
}

fn build_basic_item_list_view(
    items: &[TopItem],
    in_subcadrat: bool,
    layout: &mut Layout<'_>,
) -> MDCView {
    let mut v = MDCView::new(ViewModel::BasicItemList);
    build_top_items_into(items, in_subcadrat, false, layout, &mut v.subviews);
    layout.layout(&mut v);
    v
}

fn build_subcadrat_from_items(items: &[TopItem], layout: &mut Layout<'_>) -> MDCView {
    let mut v = MDCView::new(ViewModel::SubCadrat);
    v.subviews
        .push(build_basic_item_list_view(items, true, layout));
    layout.layout(&mut v);
    v
}

fn build_inner_group_view(
    item: &TopItem,
    in_subcadrat: bool,
    alone_in_quadrat: bool,
    layout: &mut Layout<'_>,
) -> MDCView {
    match item {
        TopItem::Hieroglyph(h) => {
            let info = resolve_hieroglyph_info(h);
            let mut v = MDCView::new(ViewModel::Hieroglyph(info));
            layout.layout_hieroglyph(&mut v, alone_in_quadrat);
            v
        }
        TopItem::Cartouche(c) => {
            let saved_centered = layout.center_signs;
            layout.center_signs = true;
            let mut v = MDCView::new(ViewModel::Cartouche(c.clone()));
            let list_view = build_basic_item_list_view(&c.text.top_items, in_subcadrat, layout);
            v.subviews.push(list_view);
            layout.layout(&mut v);
            let _ = saved_centered;
            v
        }
        TopItem::SubCadrat(s) => {
            let mut v = MDCView::new(ViewModel::SubCadrat);
            let list_view = build_basic_item_list_view(&s.content, true, layout);
            v.subviews.push(list_view);
            layout.layout(&mut v);
            v
        }
        TopItem::Philology(p) => {
            let code = philology_symbol_code(p.opening_kind);
            let mut v = MDCView::new(ViewModel::Philology(code));
            let list_view = build_basic_item_list_view(&p.content, in_subcadrat, layout);
            v.subviews.push(list_view);
            layout.layout(&mut v);
            v
        }
        TopItem::Ligature(l) => {
            let mut v = MDCView::new(ViewModel::Ligature);
            for h in &l.hieroglyphs {
                let info = resolve_hieroglyph_info(h);
                let mut hv = MDCView::new(ViewModel::Hieroglyph(info));
                layout.layout_hieroglyph(&mut hv, false);
                v.subviews.push(hv);
            }
            layout.layout(&mut v);
            v
        }
        TopItem::AbsoluteGroup(g) => {
            layout.in_absolute_group = true;
            // Shading signs first, then non-shading signs, preserving relative order.
            let mut ordered: Vec<(HieroglyphViewInfo, (f64, f64))> = Vec::with_capacity(g.hieroglyphs.len());
            let mut shading_end = 0usize;
            for h in &g.hieroglyphs {
                let info = resolve_hieroglyph_info(h);
                let coords = (info.explicit_x, info.explicit_y);
                if info.is_small_shading() {
                    ordered.insert(shading_end, (info, coords));
                    shading_end += 1;
                } else {
                    ordered.push((info, coords));
                }
            }
            let alone = ordered.len() == 1 && alone_in_quadrat;
            let mut coords = Vec::with_capacity(ordered.len());
            let mut subviews = Vec::with_capacity(ordered.len());
            for (info, c) in ordered {
                coords.push(c);
                let mut hv = MDCView::new(ViewModel::Hieroglyph(info));
                layout.layout_hieroglyph(&mut hv, alone);
                subviews.push(hv);
            }
            let mut v = MDCView::new(ViewModel::AbsoluteGroup(coords));
            v.subviews = subviews;
            layout.layout(&mut v);
            layout.in_absolute_group = false;
            v
        }
        TopItem::Overwrite(o) => {
            let mut v = MDCView::new(ViewModel::Overwrite);
            let mut h1 = MDCView::new(ViewModel::Hieroglyph(resolve_hieroglyph_info(&o.first)));
            layout.layout_hieroglyph(&mut h1, false);
            let mut h2 = MDCView::new(ViewModel::Hieroglyph(resolve_hieroglyph_info(&o.second)));
            layout.layout_hieroglyph(&mut h2, false);
            v.subviews.push(h1);
            v.subviews.push(h2);
            layout.layout(&mut v);
            v
        }
        TopItem::Stack(s) => {
            let mut v = MDCView::new(ViewModel::Stack);
            v.subviews
                .push(build_subcadrat_from_items(&s.first_items, layout));
            v.subviews
                .push(build_subcadrat_from_items(&s.second_items, layout));
            layout.layout(&mut v);
            v
        }
        TopItem::Insert(ins) => {
            let mut v = MDCView::new(ViewModel::Insert(ins.clone()));
            v.subviews
                .push(build_subcadrat_from_items(&ins.first_items, layout));
            v.subviews
                .push(build_subcadrat_from_items(&ins.second_items, layout));
            layout.layout(&mut v);
            v
        }
        TopItem::Kerning(k) => {
            let mut v = MDCView::new(ViewModel::Kerning(k.axis));
            layout.layout(&mut v);
            v
        }
        TopItem::ComplexLigature(cl) => {
            let has_before = cl.before_group.is_some();
            let has_after = cl.after_group.is_some();
            let mut v = MDCView::new(ViewModel::ComplexLigature {
                has_before,
                has_after,
            });
            if let Some(before) = &cl.before_group {
                v.subviews
                    .push(build_inner_group_view(before, in_subcadrat, false, layout));
            }
            let mut center = MDCView::new(ViewModel::Hieroglyph(resolve_hieroglyph_info(
                &cl.hieroglyph,
            )));
            layout.layout_hieroglyph(&mut center, false);
            v.subviews.push(center);
            if let Some(after) = &cl.after_group {
                v.subviews
                    .push(build_inner_group_view(after, in_subcadrat, false, layout));
            }
            layout.layout(&mut v);
            v
        }
        _ => build_cadrat_view(
            &Cadrat {
                id: Uuid::nil(),
                children: vec![item.clone()],
                size: 1.0,
                shading: 0,
                state: item.state(),
                h_boxes: vec![HBox {
                    elements: vec![item.clone()],
                }],
            },
            in_subcadrat,
            layout,
        ),
    }
}

// ---- Core Layout Engine ----

pub struct Layout<'a> {
    pub style: JSeshStyle,
    pub center_signs: bool,
    pub current_text_orientation: TextOrientation,
    pub current_text_direction: TextDirection,
    pub in_absolute_group: bool,
    saved_zone_styles: Vec<JSeshStyle>,
    drawer: &'a HieroglyphDrawer<'a>,
    measurer: &'a dyn TextMeasurer,
    forced_lengths: Vec<(Uuid, f64)>,
}

impl<'a> Layout<'a> {
    pub fn new(context: &LayoutContext<'a>) -> Self {
        let style = context.style.clone();
        let current_text_orientation = style.options.text_orientation;
        let current_text_direction = style.options.text_direction;
        let center_signs = style.options.small_sign_centered;
        Self {
            style,
            center_signs,
            current_text_orientation,
            current_text_direction,
            in_absolute_group: false,
            saved_zone_styles: Vec::new(),
            drawer: context.drawer,
            measurer: context.measurer,
            forced_lengths: Vec::new(),
        }
    }

    fn set_style(&mut self, style: JSeshStyle) {
        self.current_text_orientation = style.options.text_orientation;
        self.current_text_direction = style.options.text_direction;
        self.style = style;
    }

    pub fn parent_style(&self) -> Option<&JSeshStyle> {
        self.saved_zone_styles.last()
    }

    pub fn compute_scale(&self) -> f64 {
        self.drawer.scale_from_font_to_style(&self.style)
    }

    pub fn get_group_unit_scale(&self) -> f64 {
        self.drawer.get_group_unit_length() * self.compute_scale()
    }

    pub fn kerner(&self) -> Kerner<'a> {
        Kerner::new(
            self.drawer,
            self.compute_scale(),
            self.style.options.quadrat_direction(),
        )
    }

    pub fn forced_length(&self, id: Uuid) -> Option<f64> {
        self.forced_lengths
            .iter()
            .rev()
            .find(|(zid, _)| *zid == id)
            .map(|(_, len)| *len)
    }

    fn pre_layout_zone_content(&mut self, zone: &Zone) {
        self.saved_zone_styles.push(self.style.clone());
        let forced = self.forced_length(zone.id);
        let new_style = match forced {
            None => zone_style(&self.style, &zone.properties, f64::NAN, f64::NAN),
            Some(len) => {
                let inner = forced_inner_length(&zone.properties, len, &self.style);
                if self.current_text_orientation == TextOrientation::Horizontal {
                    zone_style(&self.style, &zone.properties, inner, f64::NAN)
                } else {
                    zone_style(&self.style, &zone.properties, f64::NAN, inner)
                }
            }
        };
        self.set_style(new_style);
    }

    fn post_layout_zone_content(&mut self) {
        if let Some(prev) = self.saved_zone_styles.pop() {
            self.set_style(prev);
        }
    }

    fn init_direction_and_orientation(&self, view: &mut MDCView) {
        view.direction = if view.model.follows_quadrat_direction() {
            self.style.options.quadrat_direction()
        } else {
            self.current_text_direction
        };
        view.orientation = Some(self.current_text_orientation);
    }

    pub fn filling_cartouche(model: &ViewModel) -> Option<&Cartouche> {
        let ViewModel::Cadrat { model: cadrat, .. } = model else {
            return None;
        };
        let lone = crate::render::view::CadratExt::lone_cartouche(cadrat)?;
        lone.fill.then_some(lone)
    }

    pub fn fill_zone(&mut self, view: &mut MDCView, length: f64) {
        if Self::filling_cartouche(&view.model).is_some() {
            self.fill_cartouche(view, length);
            return;
        }
        let zone = match &view.model {
            ViewModel::Zone(z) => z.clone(),
            _ => return,
        };
        let natural = view.natural_length;
        let stretched = length > natural + FILL_EPSILON;
        let saved_center = self.center_signs;
        self.center_signs = self.style.options.small_sign_centered;
        if stretched {
            self.forced_lengths.push((zone.id, length));
        }
        let rebuilt = build_zone_content_view(&zone, self);
        view.subviews[0] = rebuilt;
        self.layout(view);
        if stretched {
            self.forced_lengths.pop();
        }
        self.center_signs = saved_center;
        view.natural_length = natural;
    }

    fn fill_cartouche(&mut self, quadrat_view: &mut MDCView, length: f64) {
        let natural = quadrat_view.natural_length;
        let saved_center = self.center_signs;
        self.center_signs = self.style.options.small_sign_centered;
        let (hbox, embedded) = match &quadrat_view.model {
            ViewModel::Cadrat { model, embedded } => (model.h_boxes[0].clone(), *embedded),
            _ => return,
        };
        let rebuilt_hbox = build_hbox_view(&hbox, embedded, false, self);
        quadrat_view.subviews[0] = rebuilt_hbox;
        quadrat_view.reset();
        self.layout(quadrat_view);
        self.center_signs = saved_center;
        quadrat_view.natural_length = natural;
        if length > natural + FILL_EPSILON {
            stretch_cartouche(
                quadrat_view,
                length,
                self.current_text_orientation == TextOrientation::Horizontal,
            );
        }
    }

    pub fn layout_hieroglyph(&mut self, v: &mut MDCView, alone_in_quadrat: bool) {
        self.init_direction_and_orientation(v);
        let h = match &v.model {
            ViewModel::Hieroglyph(info) => info.clone(),
            _ => return,
        };
        let g = &self.style.geometry;
        match h.symbol_code {
            symbol_codes::SMALLTEXT => {
                let r = self
                    .measurer
                    .small_text_dimensions(&self.style.small_text_font(), &h.small_text);
                v.height = r.height;
                v.width = r.width;
            }
            symbol_codes::FULLSHADE | symbol_codes::FULLSPACE => {
                v.width = g.max_cadrat_width;
                v.height = g.max_cadrat_height;
            }
            symbol_codes::QUATERSHADE | symbol_codes::HALFSPACE => {
                v.width = g.max_cadrat_width / 2.0;
                v.height = g.max_cadrat_height / 2.0;
            }
            symbol_codes::VERTICALSHADE => {
                v.width = g.max_cadrat_width / 2.0;
                v.height = g.max_cadrat_height;
            }
            symbol_codes::HORIZONTALSHADE => {
                v.width = g.max_cadrat_width;
                v.height = g.max_cadrat_height / 2.0;
            }
            symbol_codes::BEGINERASE
            | symbol_codes::ENDERASE
            | symbol_codes::REDPOINT
            | symbol_codes::BLACKPOINT
            | symbol_codes::BEGINEDITORADDITION
            | symbol_codes::ENDEDITORADDITION
            | symbol_codes::BEGINEDITORSUPERFLUOUS
            | symbol_codes::ENDEDITORSUPERFLUOUS
            | symbol_codes::BEGINPREVIOUSLYREADABLE
            | symbol_codes::ENDPREVIOUSLYREADABLE
            | symbol_codes::BEGINMINORADDITION
            | symbol_codes::ENDMINORADDITION
            | symbol_codes::BEGINSCRIBEADDITION
            | symbol_codes::ENDSCRIBEADDITION
            | symbol_codes::BEGINDUBIOUS
            | symbol_codes::ENDDUBIOUS => {
                let fixed = h.scale != 100
                    || self.in_absolute_group
                    || alone_in_quadrat
                    || h.angle != 0;
                if !fixed {
                    v.y_stretchable = true;
                }
                if let Some(rect) = self.drawer.get_bbox(h.code(), h.angle, fixed) {
                    v.width = rect.width;
                    v.height = rect.height;
                } else {
                    v.width = 0.0;
                    v.height = 0.0;
                }
            }
            symbol_codes::MDCCODE | _ => {
                let code = h.code();
                if self.drawer.is_known(code) {
                    let s = self.drawer.get_bbox(code, h.angle, true).unwrap_or_default();
                    let sc = self.compute_scale();
                    v.height = s.height * sc;
                    v.width = s.width * sc;
                } else {
                    let r = self
                        .measurer
                        .small_text_dimensions(&self.style.small_text_font(), code);
                    v.height = r.height;
                    v.width = r.width;
                }
            }
        }
        if h.scale != 100 {
            v.re_scale(h.scale as f64 / 100.0);
        }
    }

    pub fn layout(&mut self, v: &mut MDCView) {
        self.init_direction_and_orientation(v);
        match v.model.clone() {
            ViewModel::HieroglyphicText | ViewModel::ZoneContent(_) => {
                self.layout_top_items(v);
            }
            ViewModel::BasicItemList => {
                let runs = TextRun::layout_runs(v, &self.style.fonts, self.measurer);
                let horizontal = self.style.options.text_orientation == TextOrientation::Horizontal;
                if !runs.is_empty() {
                    self.layout_with_runs(v, &runs, horizontal, self.style.geometry.small_skip);
                } else if has_kerning(v) {
                    self.layout_kerned_list(v, horizontal);
                } else if horizontal {
                    self.layout_default_list(v);
                } else {
                    v.stack_top(self.style.geometry.small_skip);
                    v.center_subview_horizontally();
                }
            }
            ViewModel::Cadrat { model, embedded } => {
                QuadratLayout {
                    style: &self.style,
                    drawer: self.drawer,
                    center_signs: self.center_signs,
                    orientation: self.current_text_orientation,
                }
                .layout(v, &model, embedded);
                if let Some(c) = crate::render::view::CadratExt::lone_cartouche(&model) {
                    if c.fill {
                        v.natural_length = if self.current_text_orientation == TextOrientation::Horizontal {
                            v.width
                        } else {
                            v.height
                        };
                    }
                }
            }
            ViewModel::HBox { .. } => {
                self.layout_hbox(v);
            }
            ViewModel::Cartouche(c) => {
                let small_dim = 2.0 * compute_cartouche_secondary_length(&self.style, c.cartouche_type);
                let d_small = compute_cartouche_secondary_length(&self.style, c.cartouche_type);
                let d_long = compute_cartouche_part_length(&self.style, c.cartouche_type, c.start_part);
                let long_dim =
                    d_long + compute_cartouche_part_length(&self.style, c.cartouche_type, c.end_part);
                let g = &self.style.geometry;
                let sub = &mut v.subviews[0];
                if self.current_text_orientation == TextOrientation::Horizontal {
                    v.width = sub.width + long_dim;
                    v.height = (sub.height + small_dim).max(g.max_cadrat_height + small_dim);
                    sub.position = Point::new(d_long, d_small);
                    v.delta_base_y = -d_small;
                    v.delta_base_x = 0.0;
                } else {
                    v.height = sub.height + long_dim;
                    v.width = if sub.width < g.max_cadrat_width + small_dim {
                        g.max_cadrat_width + small_dim
                    } else {
                        sub.width + small_dim
                    };
                    let inner_margin = (v.width - sub.width) / 2.0;
                    sub.position = Point::new(inner_margin, d_long);
                    v.delta_base_y = 0.0;
                    v.delta_base_x = -d_small;
                }
                self.center_signs = self.style.options.small_sign_centered;
            }
            ViewModel::ComplexLigature {
                has_before,
                has_after,
            } => {
                let hiero_idx = if has_before { 1 } else { 0 };
                let hiero_info = match &v.subviews[hiero_idx].model {
                    ViewModel::Hieroglyph(h) => h.clone(),
                    _ => return,
                };
                let base_scale = self.compute_scale();
                let scale1 = if hiero_info.scale != 100 {
                    base_scale * (hiero_info.scale as f64 / 100.0)
                } else {
                    base_scale
                };
                let z0 = self
                    .drawer
                    .get_ligature_zone(0, hiero_info.code())
                    .map(|z| scale_zone(&z, scale1));
                let z1 = self
                    .drawer
                    .get_ligature_zone(1, hiero_info.code())
                    .map(|z| scale_zone(&z, scale1));
                let z2 = self
                    .drawer
                    .get_ligature_zone(2, hiero_info.code())
                    .map(|z| scale_zone(&z, scale1));

                let mut idx = 0usize;
                if has_before {
                    if let Some(ref z) = z0 {
                        place_view(z, &mut v.subviews[idx]);
                    }
                    idx += 1;
                }
                idx += 1; // skip hieroglyph at 0,0
                if has_after && idx < v.subviews.len() {
                    if let Some(ref z) = z2 {
                        place_view(z, &mut v.subviews[idx]);
                    } else if let Some(ref z) = z1 {
                        place_view(z, &mut v.subviews[idx]);
                    }
                }
                v.fit_to_subviews(true);
            }
            ViewModel::Ligature => {
                let codes: Vec<String> = v
                    .subviews
                    .iter()
                    .filter_map(|sv| match &sv.model {
                        ViewModel::Hieroglyph(h) => Some(h.code().to_string()),
                        _ => None,
                    })
                    .collect();
                let code_refs: Vec<&str> = codes.iter().map(String::as_str).collect();
                if let Some(pos) = self.drawer.get_positions(&code_refs) {
                    let sign_scale = self.compute_scale();
                    let group_unit_scale = self.get_group_unit_scale();
                    for (k, pos_at_k) in pos.iter().enumerate() {
                        let subv = &mut v.subviews[k];
                        let x = pos_at_k.x * sign_scale * group_unit_scale;
                        let y = pos_at_k.y * sign_scale * group_unit_scale;
                        subv.reset_pos();
                        subv.re_scale(pos_at_k.scale / 100.0);
                        subv.position = Point::new(x, y);
                    }
                } else if v.subviews.len() == 2 {
                    let mut larger_idx = 0usize;
                    let mut smaller_idx = 1usize;
                    let mut zone_pos = 2usize;
                    if v.subviews[1].height * 0.8 > v.subviews[0].height {
                        larger_idx = 1;
                        smaller_idx = 0;
                        zone_pos = 0;
                    }
                    let larger_code = codes[larger_idx].clone();
                    if zone_pos == 2 && self.drawer.get_ligature_zone(zone_pos, &larger_code).is_none() {
                        zone_pos = 1;
                    }
                    if let Some(lz) = self.drawer.get_ligature_zone(zone_pos, &larger_code) {
                        v.subviews[larger_idx].reset_pos();
                        let scaled = scale_zone(&lz, self.compute_scale());
                        place_view(&scaled, &mut v.subviews[smaller_idx]);
                    }
                } else if v.subviews.len() == 3 {
                    let code = &codes[1];
                    let r1 = self.drawer.get_ligature_zone(0, code);
                    let r2 = self.drawer.get_ligature_zone(1, code);
                    if let (Some(z1), Some(z2)) = (r1, r2) {
                        let sc = self.compute_scale();
                        v.subviews[1].reset_pos();
                        place_view(&scale_zone(&z1, sc), &mut v.subviews[0]);
                        place_view(&scale_zone(&z2, sc), &mut v.subviews[2]);
                    }
                }
                v.fit_to_subviews(true);
            }
            ViewModel::AbsoluteGroup(coords) => {
                let gscale = self.get_group_unit_scale();
                for (i, subv) in v.subviews.iter_mut().enumerate() {
                    subv.reset_pos();
                    subv.position.x = coords[i].0 * gscale;
                    subv.position.y = coords[i].1 * gscale;
                }
                v.fit_to_subviews(false);
                self.in_absolute_group = false;
            }
            ViewModel::Overwrite => {
                v.width = v.subviews[0].width.max(v.subviews[1].width);
                v.height = v.subviews[0].height.max(v.subviews[1].height);
                v.center_subview_horizontally();
                v.center_subviews_vertically();
            }
            ViewModel::Stack => {
                let g = &self.style.geometry;
                for i in 0..2 {
                    let sub = &mut v.subviews[i];
                    let scale = if self.current_text_orientation == TextOrientation::Horizontal {
                        g.max_cadrat_height / sub.height
                    } else {
                        g.max_cadrat_width / sub.width
                    };
                    if scale < 1.0 {
                        sub.re_scale(scale);
                    }
                }
                v.width = v.subviews[0].width.max(v.subviews[1].width);
                v.height = v.subviews[0].height.max(v.subviews[1].height);
                v.center_subview_horizontally();
                v.center_subviews_vertically();
            }
            ViewModel::Insert(ins) => {
                self.layout_insert(v, &ins);
            }
            ViewModel::Kerning(_) => {
                v.width = 0.0;
                v.height = 0.0;
            }
            ViewModel::Philology(ptype) => {
                let margin = philology_width(ptype) + self.style.geometry.small_skip;
                v.subviews[0].position = Point::new(margin, 0.0);
                v.width = margin * 2.0 + v.subviews[0].width;
                v.height = v.subviews[0].height;
            }
            ViewModel::SubCadrat => {
                v.width = v.sum_of_subviews_widths();
                v.height = v.maximal_height_of_subview();
                v.distribute_horizontally();
            }
            ViewModel::Superscript(s) => {
                let dims = self
                    .measurer
                    .small_text_dimensions(&self.style.superscript_font(&s), &s);
                v.width = dims.width;
                v.height = self
                    .style
                    .geometry
                    .max_cadrat_height
                    .max(dims.height + self.style.geometry.small_skip * 2.0);
            }
            ViewModel::AlphabeticCharacter(c) => {
                let m = self
                    .measurer
                    .character_metrics(&self.style.fonts, c.script, &display_string(&c, &self.style.fonts));
                v.width = m.advance;
                v.height = m.ascent + m.descent;
                let g = &self.style.geometry;
                v.delta_base_y = (g.max_cadrat_height - g.alphabetic_text_baseline) - m.ascent;
            }
            ViewModel::MdcComment(_) => {
                v.reset();
                v.reset_pos();
            }
            ViewModel::HRule(_) => {
                let g = &self.style.geometry;
                let mut width = g.max_cadrat_width;
                if self.current_text_orientation == TextOrientation::Horizontal && g.is_wrapping() {
                    width = width.max(g.max_line_width());
                }
                v.width = width;
                v.height = g.wide_line_width;
            }
            ViewModel::RunningAnnotation(a) => {
                let g = &self.style.geometry;
                let length = if a.fill {
                    0.0
                } else {
                    a.percent as f64 * zone_length_unit(&self.style)
                };
                if self.current_text_orientation == TextOrientation::Horizontal {
                    v.width = length;
                    v.height = g.max_cadrat_height;
                } else {
                    v.width = g.max_cadrat_width;
                    v.height = length;
                }
                if a.fill {
                    v.natural_length = 0.0;
                }
            }
            ViewModel::LineBreak(_) => {
                v.width = 0.0;
                v.height = self.style.geometry.max_cadrat_height;
            }
            ViewModel::PageBreak(_) | ViewModel::AbsoluteTab(_) | ViewModel::Tab(_) => {}
            ViewModel::Zone(zone) => {
                self.layout_zone(v, &zone);
            }
            ViewModel::Hieroglyph(_) => {}
        }
    }

    fn layout_default_list(&self, v: &mut MDCView) {
        if v.subviews.is_empty() {
            return;
        }
        let n = v.subviews.len();
        if self.style.options.text_orientation == TextOrientation::Horizontal {
            v.width = v.sum_of_subviews_widths() + self.style.geometry.small_skip * (n - 1) as f64;
            v.height = v.maximal_height_of_subview();
            v.distribute_horizontally();
        } else {
            let height =
                v.sum_of_subviews_heights() + self.style.geometry.small_skip * (n - 1) as f64;
            v.width = v.maximal_width_of_subview();
            v.height = height;
            v.distribute_from_top_to_bottom();
        }
    }

    fn layout_with_runs(
        &self,
        v: &mut MDCView,
        runs: &[TextRun],
        horizontal: bool,
        skip: f64,
    ) {
        let mirrored = v.direction != TextDirection::LeftToRight;
        let n = v.subviews.len();
        let mut total_main = 0.0;
        let mut max_cross = 0.0f64;
        let mut units = 0usize;
        let mut run_index = 0usize;
        let mut i = 0usize;
        while i < n {
            let (main, cross) = if let Some(run) = runs.get(run_index).filter(|r| r.start == i) {
                run_index += 1;
                let mut h = 0.0f64;
                for rv in &v.subviews[run.start..run.end] {
                    h = h.max(rv.height);
                }
                i = run.end;
                if horizontal {
                    (run.width, h)
                } else {
                    (h, run.width)
                }
            } else {
                let sv = &v.subviews[i];
                i += 1;
                if horizontal {
                    (sv.width, sv.height)
                } else {
                    (sv.height, sv.width)
                }
            };
            total_main += main;
            max_cross = max_cross.max(cross);
            units += 1;
        }
        if units > 0 {
            total_main += skip * (units - 1) as f64;
        }
        if horizontal {
            v.width = total_main;
            v.height = max_cross;
        } else {
            v.width = max_cross;
            v.height = total_main;
        }
        let mut pos = 0.0;
        run_index = 0;
        i = 0;
        while i < n {
            if let Some(run) = runs.get(run_index).filter(|r| r.start == i) {
                run_index += 1;
                let mut line_height = 0.0f64;
                let x0 = (max_cross - run.width) / 2.0;
                for (k, rv) in v.subviews[run.start..run.end].iter_mut().enumerate() {
                    rv.reset_pos();
                    let offset = run.layout_offset(k, mirrored);
                    if horizontal {
                        rv.position = Point::new(pos + offset, 0.0);
                    } else {
                        rv.position = Point::new(x0 + offset, pos);
                    }
                    line_height = line_height.max(rv.height);
                }
                pos += if horizontal { run.width } else { line_height } + skip;
                i = run.end;
            } else {
                let sv = &mut v.subviews[i];
                i += 1;
                sv.reset_pos();
                if horizontal {
                    sv.position = Point::new(pos, 0.0);
                    pos += sv.width + skip;
                } else {
                    sv.position = Point::new((max_cross - sv.width) / 2.0, pos);
                    pos += sv.height + skip;
                }
            }
        }
    }

    fn layout_kerned_list(&self, v: &mut MDCView, horizontal: bool) {
        let cross = if horizontal {
            v.maximal_height_of_subview()
        } else {
            v.maximal_width_of_subview()
        };
        for sub in &mut v.subviews {
            sub.reset_pos();
            let is_kern = kerning_of(sub).is_some();
            if horizontal {
                sub.position.y = if is_kern { (cross - sub.height) / 2.0 } else { 0.0 };
            } else {
                sub.position.x = (cross - sub.width) / 2.0;
            }
        }
        let axis = if horizontal {
            KerningAxis::Horizontal
        } else {
            KerningAxis::Vertical
        };
        let packer = KerningPacker::new(self.kerner(), axis, self.style.geometry.small_skip);
        let length = packer.pack(v);
        v.width = if horizontal { length } else { cross };
        v.height = if horizontal { cross } else { length };
    }

    fn layout_hbox(&self, v: &mut MDCView) {
        let g = &self.style.geometry;
        let h = v.maximal_height_of_subview();
        let a1_height = self.drawer.get_height_of_a1();
        for sub in &mut v.subviews {
            if let Some(lone) = view_lone_sign(sub) {
                if sub.height > g.large_sign_size_ratio * a1_height && lone.scale == 100 {
                    sub.re_scale(h / sub.height);
                }
            }
            enlarge_view_vertically(sub, h);
        }
        let w = if v.subviews.is_empty() {
            0.0
        } else {
            v.sum_of_subviews_widths() + (v.subviews.len() - 1) as f64 * g.inner_quadrat_skip
        };
        v.height = h;
        v.width = w;
        for sub in &mut v.subviews {
            enlarge_view_vertically(sub, h);
        }
        if has_kerning(v) {
            for sub in &mut v.subviews {
                sub.position.y = if kerning_of(sub).is_some() {
                    h / 2.0
                } else {
                    h - sub.height
                };
            }
            let packer = KerningPacker::new(self.kerner(), KerningAxis::Horizontal, g.inner_quadrat_skip);
            v.width = packer.pack(v);
        }
    }

    fn layout_insert(&self, v: &mut MDCView, ins: &crate::model::Insert) {
        let main_idx = (ins.target.saturating_sub(1)) as usize;
        let ins_idx = 1usize.saturating_sub(main_idx);
        let right_to_left = v.direction == TextDirection::RightToLeft;
        let dir = ins.direction;

        let horizontal = if dir.is_horizontal() {
            if dir.is_start() {
                HorizontalSide::Left
            } else {
                HorizontalSide::Right
            }
        } else {
            HorizontalSide::Center
        };
        let vertical = if dir.is_vertical() {
            if dir.is_top() {
                VerticalSide::Top
            } else {
                VerticalSide::Bottom
            }
        } else {
            VerticalSide::Center
        };

        let outline_extractor =
            ViewOutlineExtractor::new(self.drawer, self.compute_scale(), v.direction);
        let main_width = v.subviews[main_idx].width;
        let main_height = v.subviews[main_idx].height;
        let inserted_width = v.subviews[ins_idx].width;
        let inserted_height = v.subviews[ins_idx].height;
        let main_box = Rect::new(0.0, 0.0, main_width, main_height);
        let inserted_box = Rect::new(0.0, 0.0, inserted_width, inserted_height);

        let mut main_shapes = outline_extractor.outlines(&v.subviews[main_idx]);
        let mut inserted_shapes = outline_extractor.outlines(&v.subviews[ins_idx]);
        if right_to_left {
            main_shapes = mirror_outlines(main_shapes, main_width);
            inserted_shapes = mirror_outlines(inserted_shapes, inserted_width);
        }

        let dw = option_i32(&ins.options, "dw", 0).max(0) as f64;
        let dh = option_i32(&ins.options, "dh", 0).max(0) as f64;
        let mut frame = enlarged_frame(main_box, inserted_box, horizontal, vertical, dw, dh);
        let mut placement = fit_insertion(
            &FitRequest {
                target: &main_shapes,
                frame,
                inserted: &inserted_shapes,
                inserted_box,
                horizontal,
                vertical,
            },
            crate::render::insert::MAX_RESOLUTION,
            1,
        );
        if right_to_left {
            frame = Rect::new(main_width - frame.max_x(), frame.y, frame.width, frame.height);
            placement.translate_x =
                main_width - placement.translate_x - placement.scale * inserted_width;
        }

        v.subviews[ins_idx].re_scale(placement.scale);
        let placed = placed_box(&placement, inserted_box);
        let whole = frame.union(placed);
        v.width = whole.width;
        v.height = whole.height;

        let mut main_x = main_box.x - whole.min_x();
        let mut inserted_x = placed.min_x() - whole.min_x();
        if right_to_left {
            main_x = v.width - main_x - v.subviews[main_idx].width;
            inserted_x = v.width - inserted_x - v.subviews[ins_idx].width;
        }
        v.subviews[main_idx].position = Point::new(main_x, main_box.y - whole.min_y());
        v.subviews[ins_idx].position = Point::new(inserted_x, placed.min_y() - whole.min_y());
    }

    fn layout_zone(&self, v: &mut MDCView, zone: &Zone) {
        let p = &zone.properties;
        let unit = zone_length_unit(&self.style);
        let padding = if p.frame {
            zone_frame_padding(&self.style)
        } else {
            0.0
        };
        let horizontal_parent = self.current_text_orientation == TextOrientation::Horizontal;
        let forced = self.forced_length(zone.id);
        let content = &mut v.subviews[0];

        let mut width = if let Some(w) = p.width {
            w as f64 * unit
        } else {
            content.width
        };
        let mut height = if let Some(h) = p.height {
            h as f64 * unit
        } else {
            content.height
        };
        if let Some(len) = forced {
            let inner = forced_inner_length(p, len, &self.style);
            if horizontal_parent {
                width = inner;
            } else {
                height = inner;
            }
        }
        if zone.content.items.is_empty() {
            width = width.max(self.style.geometry.max_cadrat_height);
            height = height.max(self.style.geometry.max_cadrat_height);
        }
        content.width = width;
        content.height = height;
        if p.scale.is_some() {
            content.re_scale(zone_scale_factor(p));
            width = content.width;
            height = content.height;
        }
        content.reset_pos();
        content.position = Point::new(padding, padding);
        v.width = width + 2.0 * padding;
        v.height = height + 2.0 * padding;
        if !zone_fills(p, horizontal_parent) {
            v.natural_length = f64::NAN;
        } else if forced.is_none() {
            v.natural_length = if horizontal_parent { v.width } else { v.height };
        }
        if horizontal_parent {
            v.delta_base_x = 0.0;
            v.delta_base_y = -padding;
        } else {
            v.delta_base_x = -padding;
            v.delta_base_y = 0.0;
        }
    }

    fn layout_top_items(&mut self, v: &mut MDCView) {
        let style = self.style.clone();
        let runs = TextRun::layout_runs(v, &style.fonts, self.measurer);
        let tab_gap = if let ViewModel::ZoneContent(zone) = &v.model {
            self.parent_style().map(|parent_style| {
                if let Some(tg) = zone.properties.tab_gap {
                    tg as f64 * zone_length_unit(parent_style)
                } else if self.current_text_orientation == TextOrientation::Horizontal {
                    style.geometry.small_skip
                } else {
                    style.geometry.column_quadrat_skip
                }
            })
        } else {
            None
        };

        let stretch =
            self.current_text_orientation != TextOrientation::Horizontal || !style.options.ignore_line_alignment;

        if self.current_text_orientation == TextOrientation::Horizontal {
            let mut line_layout = LineLayout::new(&style, self.kerner());
            if let Some(gap) = tab_gap {
                line_layout.enable_tabs(gap);
            }
            line_layout.enable_fill(stretch);

            v.reset();
            v.direction = line_layout.current_text_direction;
            let mut run_index = 0usize;
            let mut i = 0usize;
            let n = v.subviews.len();
            while i < n {
                if let Some(run) = runs.get(run_index).filter(|r| r.start == i) {
                    run_index += 1;
                    for rv in &mut v.subviews[run.start..run.end] {
                        rv.reset_pos();
                    }
                    line_layout.layout_text_run(v, run);
                    i = run.end;
                } else {
                    v.subviews[i].reset_pos();
                    line_layout.layout_element(v, i);
                    i += 1;
                }
            }
            line_layout.end_layout(v, self);
            v.width = line_layout.document_area.width;
            v.height = line_layout.document_area.height;
            v.separators = line_layout.separator_positions();
        } else {
            let mut col_style = style.clone();
            col_style.options.text_orientation = TextOrientation::Vertical;
            let mut col_layout = ColumnLayout::new(&col_style, self.kerner());
            if let Some(gap) = tab_gap {
                col_layout.enable_tabs(gap);
            }
            col_layout.enable_fill(stretch);

            v.reset();
            v.direction = col_layout.current_text_direction;
            let mut run_index = 0usize;
            let mut i = 0usize;
            let n = v.subviews.len();
            while i < n {
                if let Some(run) = runs.get(run_index).filter(|r| r.start == i) {
                    run_index += 1;
                    for rv in &mut v.subviews[run.start..run.end] {
                        rv.reset_pos();
                    }
                    col_layout.layout_text_run(v, run);
                    i = run.end;
                } else {
                    v.subviews[i].reset_pos();
                    col_layout.layout_element(v, i);
                    i += 1;
                }
            }
            col_layout.end_layout(v, self);
            v.width = col_layout.document_area.width;
            v.height = col_layout.document_area.height;
            v.separators = col_layout.separator_positions();
        }
    }
}

pub(crate) fn mirror_outlines(outlines: Vec<Outline>, width: f64) -> Vec<Outline> {
    outlines
        .into_iter()
        .map(|o| Outline {
            path: transform_path(&o.path, [-1.0, 0.0, 0.0, 1.0, width, 0.0]),
            even_odd: o.even_odd,
        })
        .collect()
}

fn enlarge_view_vertically(sub_view: &mut MDCView, h: f64) {
    match sub_view.model {
        ViewModel::SubCadrat => {
            if sub_view.subviews.is_empty() {
                return;
            }
            let mut changed = false;
            {
                let list = &mut sub_view.subviews[0];
                for el in &mut list.subviews {
                    if el.y_stretchable {
                        el.height = h;
                        el.distribute_from_top_to_bottom();
                        changed = true;
                    }
                }
                if changed {
                    list.fit_to_subviews(false);
                }
            }
            if changed {
                sub_view.fit_to_subviews(false);
            }
        }
        ViewModel::Hieroglyph(_) => {
            if sub_view.y_stretchable {
                sub_view.height = h;
            }
        }
        _ => {}
    }
}

fn place_view(z: &LigatureZone, sub_view: &mut MDCView) {
    sub_view.scale_to_fit_dimensions(z.width, z.height);
    let xpos = match z.horizontal_gravity {
        crate::glyphs::HorizontalGravity::Start => z.x,
        crate::glyphs::HorizontalGravity::End => z.x + z.width - sub_view.width,
        crate::glyphs::HorizontalGravity::Center => z.x + (z.width - sub_view.width) / 2.0,
    };
    let ypos = match z.vertical_gravity {
        crate::glyphs::VerticalGravity::Top => z.y,
        crate::glyphs::VerticalGravity::Bottom => z.y + z.height - sub_view.height,
        crate::glyphs::VerticalGravity::Center => z.y + (z.height - sub_view.height) / 2.0,
    };
    sub_view.position = Point::new(xpos, ypos);
}

// ---- QuadratLayout ----

struct QuadratLayout<'a> {
    style: &'a JSeshStyle,
    drawer: &'a HieroglyphDrawer<'a>,
    center_signs: bool,
    orientation: TextOrientation,
}

impl<'a> QuadratLayout<'a> {
    fn layout(&self, current_view: &mut MDCView, c: &Cadrat, embedded: bool) {
        if crate::render::view::CadratExt::get_kerning_axis(c).is_some() {
            self.layout_kerning_only(current_view, embedded);
            return;
        }
        let g = &self.style.geometry;
        current_view.y_stretchable = true;
        current_view.x_stretchable = true;
        let (honour_max_width, honour_max_height) =
            if self.orientation == TextOrientation::Horizontal {
                (false, true)
            } else {
                (true, false)
            };
        let (honour_max_width, honour_max_height) = if embedded {
            (false, false)
        } else {
            (honour_max_width, honour_max_height)
        };
        let max_width = g.max_cadrat_width;
        let wide = crate::render::view::CadratExt::is_wide(c);
        let line_count = c
            .h_boxes
            .iter()
            .filter(|b| !hbox_is_kerning_only(b))
            .count();
        let kerning_lines = line_count != c.h_boxes.len();
        let limit_width_of_hboxes = self.orientation != TextOrientation::Horizontal
            || self.style.options.honour_max_quadrat_width_in_lines;
        let limit_width =
            honour_max_width || (limit_width_of_hboxes && line_count != 1 && !wide);
        let uniform = limit_width && self.style.options.uniform_quadrat_scaling;

        if limit_width && !uniform {
            for sub in &mut current_view.subviews {
                sub.scale_for_max_width(max_width);
            }
        }
        let full_width = if uniform {
            max_width.max(current_view.maximal_width_of_subview())
        } else {
            max_width
        };
        if wide {
            let maxw = if honour_max_width {
                full_width
            } else {
                current_view.maximal_width_of_subview()
            };
            for sub in &mut current_view.subviews {
                if matches!(sub.model, ViewModel::HBox { is_wide: true, .. }) {
                    sub.scale_to_width(maxw);
                }
            }
        } else {
            let mut width = current_view.maximal_width_of_subview();
            if honour_max_width && !embedded && width < full_width {
                width = full_width;
            }
            if self.style.options.fit_lone_signs {
                self.fit_lone_signs_to_column_width(current_view, width);
            }
        }

        let mut uniform_scale = 1.0;
        if kerning_lines {
            uniform_scale = self.layout_with_kerning_lines(
                current_view,
                honour_max_width,
                honour_max_height,
                embedded,
                full_width,
                max_width,
                uniform,
            );
        } else {
            let mut h = current_view.sum_of_subviews_heights();
            if current_view.subviews.len() > 1 {
                h += (current_view.subviews.len() - 1) as f64 * g.inner_quadrat_skip;
            }
            if uniform {
                uniform_scale = self.uniform_scale(
                    current_view.maximal_width_of_subview(),
                    h,
                    honour_max_height,
                    max_width,
                );
            }
            let min_height = g.max_cadrat_height / uniform_scale;
            if honour_max_height && h < min_height {
                h = min_height;
            }
            current_view.height = h;
            let mut w = current_view.maximal_width_of_subview();
            if honour_max_width && !embedded && w < full_width {
                w = full_width;
            }
            current_view.width = w;
            if current_view.subviews.len() > 1 {
                current_view.distribute_from_top_to_bottom();
            } else if self.center_signs {
                current_view.center_subviews_vertically();
            } else {
                current_view.stick_subviews_to(ViewSide::Bottom);
            }
            self.layout_lines(current_view, w);
        }

        if uniform {
            if uniform_scale < 1.0 {
                current_view.re_scale(uniform_scale);
            }
        } else {
            let h = current_view.height;
            if honour_max_height && h > g.max_cadrat_height {
                current_view.re_scale(g.max_cadrat_height / h);
            }
        }
    }

    fn uniform_scale(
        &self,
        width: f64,
        height: f64,
        honour_max_height: bool,
        max_width: f64,
    ) -> f64 {
        let mut scale = 1.0;
        if width > max_width {
            scale = max_width / width;
        }
        let max_height = self.style.geometry.max_cadrat_height;
        if honour_max_height && height > max_height {
            scale = scale.min(max_height / height);
        }
        scale
    }

    fn layout_lines(&self, current_view: &mut MDCView, w: f64) {
        let dir = current_view.direction;
        for sub in &mut current_view.subviews {
            if sub.width < w {
                sub.width = w;
            }
            if has_kerning(sub) {
                let packer = self.packer(KerningAxis::Horizontal, dir);
                let blocks = packer.blocks(sub);
                if blocks.len() > 1 {
                    let iw = sub.internal_width();
                    packer.distribute(sub, &blocks, iw);
                } else if !blocks.is_empty() {
                    let block = &blocks[0];
                    let pos = (sub.internal_width() - packer.block_length(sub, block)) / 2.0;
                    packer.move_block_to(sub, block, pos);
                }
            } else if sub.subviews.len() == 1 {
                sub.center_subview_horizontally();
            } else {
                sub.distribute_horizontally();
                sub.stick_subviews_to(ViewSide::Bottom);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn layout_with_kerning_lines(
        &self,
        current_view: &mut MDCView,
        honour_max_width: bool,
        honour_max_height: bool,
        embedded: bool,
        full_width: f64,
        max_width: f64,
        uniform: bool,
    ) -> f64 {
        let g = &self.style.geometry;
        let natural_width = current_view.maximal_width_of_subview();
        let mut w = natural_width;
        if honour_max_width && !embedded && w < full_width {
            w = full_width;
        }
        current_view.width = w;
        self.layout_lines(current_view, w);

        for sub in &mut current_view.subviews {
            sub.position.x = 0.0;
        }
        let packer = self.packer(KerningAxis::Vertical, current_view.direction);
        let mut h = packer.pack(current_view);
        let scale = if uniform {
            self.uniform_scale(natural_width, h, honour_max_height, max_width)
        } else {
            1.0
        };
        let min_height = g.max_cadrat_height / scale;
        if honour_max_height && h < min_height {
            h = min_height;
        }
        current_view.height = h;

        let blocks = packer.blocks(current_view);
        if blocks.len() > 1 {
            let ih = current_view.internal_height();
            packer.distribute(current_view, &blocks, ih);
        } else if !blocks.is_empty() {
            let block = &blocks[0];
            let free = current_view.internal_height() - packer.block_length(current_view, block);
            packer.move_block_to(
                current_view,
                block,
                if self.center_signs { free / 2.0 } else { free },
            );
        }
        scale
    }

    fn layout_kerning_only(&self, current_view: &mut MDCView, embedded: bool) {
        let g = &self.style.geometry;
        let mut w = 0.0;
        let mut h = 0.0;
        if !embedded {
            if self.orientation == TextOrientation::Horizontal {
                h = g.max_cadrat_height;
            } else {
                w = g.max_cadrat_width;
            }
        }
        current_view.width = w;
        current_view.height = h;
        for sub in &mut current_view.subviews {
            sub.position = Point::new(w / 2.0, h / 2.0);
        }
    }

    fn packer(&self, axis: KerningAxis, direction: TextDirection) -> KerningPacker<'a> {
        KerningPacker::new(
            Kerner::new(self.drawer, self.drawer.scale_from_font_to_style(self.style), direction),
            axis,
            self.style.geometry.inner_quadrat_skip,
        )
    }

    fn fit_lone_signs_to_column_width(&self, current_view: &mut MDCView, width: f64) {
        let g = &self.style.geometry;
        let height_of_a1 = self.drawer.get_height_of_a1();
        for hbox in &mut current_view.subviews {
            if hbox.subviews.len() != 1 {
                continue;
            }
            let scale_opt = {
                let elt = &hbox.subviews[0];
                view_lone_sign(elt).and_then(|hiero| {
                    if hiero.scale == 100
                        && elt.internal_width() >= g.large_sign_size_ratio * height_of_a1
                        && elt.internal_height() <= g.small_sign_size_ratio * height_of_a1
                    {
                        Some(width / elt.width)
                    } else {
                        None
                    }
                })
            };
            if let Some(factor) = scale_opt {
                hbox.subviews[0].re_scale(factor);
                hbox.fit_to_subviews(true);
            }
        }
    }
}

fn hbox_is_kerning_only(hbox: &HBox) -> bool {
    !hbox.elements.is_empty()
        && hbox
            .elements
            .iter()
            .all(|e| matches!(e, TopItem::Kerning(_)))
}

// ---- LineAccumulator & TabLayout & FillLayout ----

#[derive(Debug, Clone)]
struct TabMark {
    unit_index: usize,
    index: usize,
    alignment: LineAlignment,
    view_idx: usize,
}

const LAST_CELL: isize = -1;

struct TabCell {
    start_tab: usize,
    end_tab: isize,
    alignment: LineAlignment,
    units: Vec<Vec<usize>>,
}

struct LineAccumulator {
    current_point: Point,
    tab_marks: Vec<TabMark>,
    zone_area: Rect,
    views: Vec<usize>,
    units: Vec<Vec<usize>>,
    column_end: Option<usize>,
}

impl LineAccumulator {
    fn new(min_width: f64, min_height: f64) -> Self {
        Self {
            current_point: Point::default(),
            tab_marks: Vec::new(),
            zone_area: Rect::new(0.0, 0.0, min_width, min_height),
            views: Vec::new(),
            units: Vec::new(),
            column_end: None,
        }
    }

    fn add(&mut self, subviews: &mut [MDCView], idx: usize) {
        let view = &mut subviews[idx];
        view.position = Point::new(
            self.current_point.x + view.delta_base_x,
            self.current_point.y + view.delta_base_y,
        );
        self.zone_area
            .add(Rect::new(view.position.x, view.position.y, view.width, view.height));
        self.views.push(idx);
        self.units.push(vec![idx]);
    }

    fn add_column_end(&mut self, subviews: &mut [MDCView], idx: usize) {
        let view = &mut subviews[idx];
        view.position = Point::new(
            self.current_point.x + view.delta_base_x,
            self.current_point.y + view.delta_base_y,
        );
        self.zone_area
            .add(Rect::new(view.position.x, view.position.y, view.width, view.height));
        self.views.push(idx);
        self.column_end = Some(idx);
    }

    fn add_kerned(&mut self, subviews: &mut [MDCView], idx: usize) {
        if self.units.is_empty() {
            self.add(subviews, idx);
            return;
        }
        let view = &mut subviews[idx];
        view.position = Point::new(
            self.current_point.x + view.delta_base_x,
            self.current_point.y + view.delta_base_y,
        );
        self.zone_area
            .add(Rect::new(view.position.x, view.position.y, view.width, view.height));
        self.views.push(idx);
        self.units.last_mut().unwrap().push(idx);
    }

    fn add_run(
        &mut self,
        subviews: &mut [MDCView],
        range: std::ops::Range<usize>,
        x_offsets: &[f64],
    ) {
        let mut unit = Vec::with_capacity(range.len());
        for (k, idx) in range.enumerate() {
            let view = &mut subviews[idx];
            view.position = Point::new(
                self.current_point.x + x_offsets[k] + view.delta_base_x,
                self.current_point.y + view.delta_base_y,
            );
            self.zone_area.add(Rect::new(
                view.position.x,
                view.position.y,
                view.width,
                view.height,
            ));
            self.views.push(idx);
            unit.push(idx);
        }
        if !unit.is_empty() {
            self.units.push(unit);
        }
    }

    fn add_tab(
        &mut self,
        subviews: &mut [MDCView],
        idx: usize,
        requested_index: usize,
        alignment: LineAlignment,
    ) -> usize {
        let previous = self.tab_marks.last().map(|m| m.index).unwrap_or(0);
        let index = if requested_index > previous {
            requested_index
        } else {
            previous + 1
        };
        let view = &mut subviews[idx];
        view.position = Point::new(
            self.current_point.x + view.delta_base_x,
            self.current_point.y + view.delta_base_y,
        );
        self.views.push(idx);
        self.tab_marks.push(TabMark {
            unit_index: self.units.len(),
            index,
            alignment,
            view_idx: idx,
        });
        index
    }

    fn has_tabs(&self) -> bool {
        !self.tab_marks.is_empty()
    }

    fn tab_cells(&self) -> Vec<TabCell> {
        let mut cells = Vec::with_capacity(self.tab_marks.len() + 1);
        let mut start_tab = 0usize;
        let mut from = 0usize;
        for m in &self.tab_marks {
            cells.push(TabCell {
                start_tab,
                end_tab: m.index as isize,
                alignment: m.alignment,
                units: self.units[from..m.unit_index].to_vec(),
            });
            start_tab = m.index;
            from = m.unit_index;
        }
        cells.push(TabCell {
            start_tab,
            end_tab: LAST_CELL,
            alignment: LineAlignment::Start,
            units: self.units[from..].to_vec(),
        });
        cells
    }

    fn place_tab_views(
        &self,
        subviews: &mut [MDCView],
        origin: f64,
        tab_positions: &[f64],
        vertical: bool,
    ) {
        for m in &self.tab_marks {
            if vertical {
                subviews[m.view_idx].position.y = origin + tab_positions[m.index];
            } else {
                subviews[m.view_idx].position.x = origin + tab_positions[m.index];
            }
        }
    }

    fn compute_new_size_with(&self, view: &MDCView) -> Rect {
        let mut area = self.zone_area;
        area.add(Rect::new(
            self.current_point.x + view.delta_base_x,
            self.current_point.y + view.delta_base_y,
            view.width,
            view.height,
        ));
        area
    }

    fn width(&self) -> f64 {
        self.zone_area.width
    }

    fn height(&self) -> f64 {
        self.zone_area.height
    }

    fn is_empty(&self) -> bool {
        self.zone_area.is_empty()
    }

    fn min_x(&self) -> f64 {
        self.zone_area.min_x()
    }

    fn min_y(&self) -> f64 {
        self.zone_area.min_y()
    }

    fn move_current_point(&mut self, dx: f64, dy: f64) {
        self.current_point.x += dx;
        self.current_point.y += dy;
    }

    fn translate_by(&self, subviews: &mut [MDCView], p: Point) {
        for &idx in &self.views {
            subviews[idx].position.x += p.x;
            subviews[idx].position.y += p.y;
        }
    }

    fn align_to(&self, subviews: &mut [MDCView], alignment: LineAlignment, start: f64, width: f64) {
        self.align_along(subviews, false, alignment, start, width);
    }

    fn align_vertically_to(
        &self,
        subviews: &mut [MDCView],
        alignment: LineAlignment,
        top: f64,
        height: f64,
    ) {
        self.align_along(subviews, true, alignment, top, height);
    }

    fn align_along(
        &self,
        subviews: &mut [MDCView],
        vertical: bool,
        alignment: LineAlignment,
        start: f64,
        length: f64,
    ) {
        match alignment {
            LineAlignment::Start => {}
            LineAlignment::End => {
                if let Some(extent) = self.visible_extent(subviews, vertical) {
                    self.shift(subviews, vertical, start + length - extent.1);
                }
            }
            LineAlignment::Center => {
                self.center_in(subviews, vertical, start, length);
            }
            LineAlignment::Justify => {
                justify_units(subviews, &self.units, vertical, start, length);
            }
        }
    }

    fn justify_view_to(
        &self,
        subviews: &mut [MDCView],
        vertical: bool,
        start: f64,
        length: f64,
    ) {
        let mut minimal_length = 0.0;
        let mut non_empty: Vec<&[usize]> = Vec::new();
        for unit in &self.units {
            let l = unit_length(subviews, unit, vertical);
            minimal_length += l;
            if l != 0.0 {
                non_empty.push(unit);
            }
        }
        if non_empty.is_empty() {
            return;
        }
        let space = length - minimal_length;
        if space <= 0.0 {
            return;
        }
        if non_empty.len() == 1 || space > 0.5 * minimal_length {
            self.center_in(subviews, vertical, start, length);
        } else {
            let skip = space / (non_empty.len() - 1) as f64;
            let mut pos = start;
            for unit in non_empty {
                move_unit_to(subviews, unit, pos, vertical);
                pos += unit_length(subviews, unit, vertical) + skip;
            }
        }
    }

    fn visible_extent(&self, subviews: &[MDCView], vertical: bool) -> Option<(f64, f64)> {
        let mut current_start = f64::INFINITY;
        let mut current_end = f64::NEG_INFINITY;
        for &idx in &self.views {
            let v = &subviews[idx];
            let l = if self.column_end == Some(idx) {
                0.0
            } else {
                view_length(v, vertical)
            };
            if l > 0.0 {
                let c = coordinate(v, vertical);
                current_start = current_start.min(c);
                current_end = current_end.max(c + l);
            }
        }
        (current_start <= current_end).then_some((current_start, current_end))
    }

    fn visible_bounds(&self, subviews: &[MDCView], min_y: f64, height: f64) -> Option<Rect> {
        let (s, e) = self.visible_extent(subviews, false)?;
        Some(Rect::new(s, min_y, e - s, height))
    }

    fn visible_vertical_bounds(
        &self,
        subviews: &[MDCView],
        min_x: f64,
        width: f64,
    ) -> Option<Rect> {
        let (s, e) = self.visible_extent(subviews, true)?;
        Some(Rect::new(min_x, s, width, e - s))
    }

    fn shift(&self, subviews: &mut [MDCView], vertical: bool, delta: f64) {
        self.translate_by(
            subviews,
            if vertical {
                Point::new(0.0, delta)
            } else {
                Point::new(delta, 0.0)
            },
        );
    }

    fn center_in(&self, subviews: &mut [MDCView], vertical: bool, start: f64, length: f64) {
        if let Some(extent) = self.visible_extent(subviews, vertical) {
            let center_margin = start + (length - (extent.1 - extent.0)) / 2.0;
            self.shift(subviews, vertical, center_margin - extent.0);
        }
    }
}

fn coordinate(v: &MDCView, vertical: bool) -> f64 {
    if vertical {
        v.position.y
    } else {
        v.position.x
    }
}

fn view_length(v: &MDCView, vertical: bool) -> f64 {
    if vertical {
        v.height
    } else {
        v.width
    }
}

fn unit_min(subviews: &[MDCView], unit: &[usize], vertical: bool) -> f64 {
    unit.iter()
        .map(|&i| coordinate(&subviews[i], vertical))
        .fold(f64::INFINITY, f64::min)
}

fn unit_length(subviews: &[MDCView], unit: &[usize], vertical: bool) -> f64 {
    if unit.len() == 1 {
        return view_length(&subviews[unit[0]], vertical);
    }
    let max_end = unit
        .iter()
        .map(|&i| {
            let v = &subviews[i];
            coordinate(v, vertical) + view_length(v, vertical)
        })
        .fold(f64::NEG_INFINITY, f64::max);
    max_end - unit_min(subviews, unit, vertical)
}

fn move_unit_to(subviews: &mut [MDCView], unit: &[usize], pos: f64, vertical: bool) {
    let delta = pos - unit_min(subviews, unit, vertical);
    for &i in unit {
        if vertical {
            subviews[i].position.y += delta;
        } else {
            subviews[i].position.x += delta;
        }
    }
}

fn justify_units(
    subviews: &mut [MDCView],
    units: &[Vec<usize>],
    vertical: bool,
    start: f64,
    length: f64,
) {
    let mut minimal_length = 0.0;
    let mut non_empty: Vec<&[usize]> = Vec::new();
    for unit in units {
        let l = unit_length(subviews, unit, vertical);
        minimal_length += l;
        if l != 0.0 {
            non_empty.push(unit);
        }
    }
    let space = length - minimal_length;
    if non_empty.len() > 1 && space > 0.0 {
        let skip = space / (non_empty.len() - 1) as f64;
        let mut pos = start;
        for unit in non_empty {
            move_unit_to(subviews, unit, pos, vertical);
            pos += unit_length(subviews, unit, vertical) + skip;
        }
    }
}

fn units_extent(subviews: &[MDCView], units: &[Vec<usize>], vertical: bool) -> Option<(f64, f64)> {
    let mut current_start = f64::INFINITY;
    let mut current_end = f64::NEG_INFINITY;
    for unit in units {
        for &idx in unit {
            let v = &subviews[idx];
            let l = view_length(v, vertical);
            if l > 0.0 {
                let c = coordinate(v, vertical);
                current_start = current_start.min(c);
                current_end = current_end.max(c + l);
            }
        }
    }
    (current_start <= current_end).then_some((current_start, current_end))
}

fn units_length(subviews: &[MDCView], units: &[Vec<usize>], vertical: bool) -> f64 {
    units_extent(subviews, units, vertical)
        .map(|(s, e)| e - s)
        .unwrap_or(0.0)
}

fn place_units(
    subviews: &mut [MDCView],
    units: &[Vec<usize>],
    alignment: LineAlignment,
    start: f64,
    length: f64,
    vertical: bool,
) {
    let Some((ex_s, ex_e)) = units_extent(subviews, units, vertical) else {
        return;
    };
    let size = ex_e - ex_s;
    let target = match alignment {
        LineAlignment::End => start + length - size,
        LineAlignment::Center => start + (length - size) / 2.0,
        _ => start,
    };
    let delta = target - ex_s;
    for unit in units {
        for &idx in unit {
            if vertical {
                subviews[idx].position.y += delta;
            } else {
                subviews[idx].position.x += delta;
            }
        }
    }
    if alignment == LineAlignment::Justify {
        justify_units(subviews, units, vertical, start, length);
    }
}

struct TabbedLine<'a> {
    line: &'a LineAccumulator,
    origin: f64,
    last_cell_alignment: LineAlignment,
}

struct TabLayout<'a, 'b> {
    vertical: bool,
    gap: f64,
    fill: Option<&'a mut FillLayout>,
    layout: &'a mut Layout<'b>,
}

impl<'a, 'b> TabLayout<'a, 'b> {
    fn apply(
        &mut self,
        subviews: &mut [MDCView],
        lines: &[TabbedLine<'_>],
        available_length: f64,
        untabbed_length: f64,
    ) {
        let cells: Vec<Vec<TabCell>> = lines.iter().map(|l| l.line.tab_cells()).collect();
        let mut max_index = 0usize;
        for line_cells in &cells {
            for c in line_cells {
                if c.end_tab > 0 {
                    max_index = max_index.max(c.end_tab as usize);
                }
            }
        }
        let tab_pos = self.tab_positions(subviews, &cells, max_index);
        let mut end = if available_length > 0.0 {
            available_length
        } else {
            untabbed_length
        };
        if available_length <= 0.0 {
            for line_cells in &cells {
                let last = line_cells.last().unwrap();
                end = end.max(tab_pos[last.start_tab] + self.size(subviews, last));
            }
        }
        for (i, l) in lines.iter().enumerate() {
            for c in &cells[i] {
                let start = tab_pos[c.start_tab];
                let is_last = c.end_tab == LAST_CELL;
                let cell_end = if is_last {
                    end
                } else {
                    tab_pos[c.end_tab as usize] - self.gap
                };
                let length = (cell_end - start).max(self.size(subviews, c));
                let alignment = if is_last {
                    l.last_cell_alignment
                } else {
                    c.alignment
                };
                let filled = self
                    .fill
                    .as_deref_mut()
                    .map(|f| f.fill_cell(subviews, &c.units, l.origin + start, length, self.layout))
                    .unwrap_or(false);
                if !filled {
                    place_units(
                        subviews,
                        &c.units,
                        alignment,
                        l.origin + start,
                        length,
                        self.vertical,
                    );
                }
            }
            l.line
                .place_tab_views(subviews, l.origin, &tab_pos, self.vertical);
        }
    }

    fn tab_positions(
        &self,
        subviews: &[MDCView],
        cells: &[Vec<TabCell>],
        max_index: usize,
    ) -> Vec<f64> {
        let mut ending_at: Vec<Vec<&TabCell>> = vec![Vec::new(); max_index + 1];
        for line_cells in cells {
            for c in line_cells {
                if c.end_tab != LAST_CELL {
                    ending_at[c.end_tab as usize].push(c);
                }
            }
        }
        let mut tab_pos = vec![0.0; max_index + 1];
        for i in 1..=max_index {
            let mut pos: f64 = tab_pos[i - 1];
            for c in &ending_at[i] {
                let sz = self.size(subviews, c);
                if sz > 0.0 {
                    pos = pos.max(tab_pos[c.start_tab] + sz + self.gap);
                }
            }
            tab_pos[i] = pos;
        }
        tab_pos
    }

    fn size(&self, subviews: &[MDCView], c: &TabCell) -> f64 {
        units_length(subviews, &c.units, self.vertical)
    }
}

pub fn stretch_cartouche(quadrat_view: &mut MDCView, length: f64, horizontal: bool) {
    let length_of = |v: &MDCView| -> f64 {
        if horizontal {
            v.width
        } else {
            v.height
        }
    };
    let mut extra = length - length_of(quadrat_view);
    if extra <= 0.0 {
        return;
    }

    // depth 0: quadrat -> depth 1: HBox -> depth 2: Cartouche -> depth 3: BasicItemList
    let mut view = quadrat_view;
    for depth in 0..4 {
        if horizontal {
            view.width += extra;
            extra /= view.x_scale;
        } else {
            view.height += extra;
            extra /= view.y_scale;
        }
        if depth < 3 {
            if view.subviews.is_empty() {
                return;
            }
            view = &mut view.subviews[0];
        }
    }
    let item_indices: Vec<usize> = view
        .subviews
        .iter()
        .enumerate()
        .filter_map(|(i, s)| (length_of(s) > 0.0).then_some(i))
        .collect();
    let count = item_indices.len();
    for (i, &idx) in item_indices.iter().enumerate() {
        let shift = if count == 1 {
            extra / 2.0
        } else {
            (extra * i as f64) / (count - 1) as f64
        };
        if horizontal {
            view.subviews[idx].position.x += shift;
        } else {
            view.subviews[idx].position.y += shift;
        }
    }
}

struct FillLayout {
    vertical: bool,
    stretches: bool,
    laid_out_lengths: HashMap<usize, f64>,
}

impl FillLayout {
    fn new(vertical: bool, stretches: bool) -> Self {
        Self {
            vertical,
            stretches,
            laid_out_lengths: HashMap::new(),
        }
    }

    fn is_filling_annotation(v: &MDCView) -> bool {
        v.is_filling() && matches!(v.model, ViewModel::RunningAnnotation(_))
    }

    fn is_filling_cartouche(v: &MDCView) -> bool {
        v.is_filling() && Layout::filling_cartouche(&v.model).is_some()
    }

    fn fills_cell(v: &MDCView) -> bool {
        Self::is_filling_annotation(v) || Self::is_filling_cartouche(v)
    }

    fn resize(&self, view: &mut MDCView, length: f64, layout: &mut Layout<'_>) {
        if matches!(view.model, ViewModel::Zone(_)) || Self::is_filling_cartouche(view) {
            layout.fill_zone(view, length);
        } else {
            self.set_length(view, length);
        }
    }

    fn overhang(&self, subviews: &[MDCView], line: &LineAccumulator) -> f64 {
        let bounds = if self.vertical {
            line.visible_vertical_bounds(subviews, 0.0, 0.0)
        } else {
            line.visible_bounds(subviews, 0.0, 0.0)
        };
        let Some(b) = bounds else {
            return 0.0;
        };
        let visible_end = if self.vertical { b.max_y() } else { b.max_x() };
        let mut overhang = 0.0f64;
        for &idx in &line.views {
            let v = &subviews[idx];
            if Self::is_filling_annotation(v) {
                let start = self.coordinate(v);
                overhang = overhang.max(start + v.natural_length - visible_end);
            }
        }
        overhang
    }

    fn fill_cell(
        &mut self,
        subviews: &mut [MDCView],
        units: &[Vec<usize>],
        start: f64,
        length: f64,
        layout: &mut Layout<'_>,
    ) -> bool {
        if !self.stretches {
            return false;
        }
        let view_indices: Vec<usize> = units.iter().flatten().copied().collect();
        let filling_indices: Vec<usize> = view_indices
            .iter()
            .copied()
            .filter(|&idx| Self::fills_cell(&subviews[idx]))
            .collect();
        if filling_indices.is_empty() {
            return false;
        }
        let mut first = f64::INFINITY;
        for &idx in &view_indices {
            first = first.min(self.coordinate(&subviews[idx]));
        }
        for &idx in &view_indices {
            self.move_view(&mut subviews[idx], start - first);
        }
        let mut end = f64::NEG_INFINITY;
        for &idx in &view_indices {
            end = end.max(self.coordinate(&subviews[idx]) + self.length(&subviews[idx]));
        }
        let share = (start + length - end).max(0.0) / filling_indices.len() as f64;
        let mut growth = 0.0;
        for &idx in &view_indices {
            if growth != 0.0 {
                self.move_view(&mut subviews[idx], growth);
            }
            if filling_indices.contains(&idx) {
                let laid_out = self.laid_out_lengths.remove(&idx);
                let natural = subviews[idx].natural_length;
                let target = natural + if share > FILL_EPSILON { share } else { 0.0 };
                if Self::is_filling_cartouche(&subviews[idx]) {
                    if laid_out.is_some() || target > natural {
                        self.resize(&mut subviews[idx], target, layout);
                    }
                } else {
                    self.set_length(&mut subviews[idx], target);
                }
                growth += target - natural;
            }
        }
        true
    }

    fn prepare(&mut self, subviews: &mut [MDCView], idx: usize) {
        let v = &mut subviews[idx];
        if !v.is_filling() {
            return;
        }
        let current = self.length(v);
        if (current - v.natural_length).abs() > FILL_EPSILON {
            self.laid_out_lengths.insert(idx, current);
            self.set_length(v, v.natural_length);
        }
    }

    fn fill_line(
        &mut self,
        subviews: &mut [MDCView],
        line: &LineAccumulator,
        free: f64,
        layout: &mut Layout<'_>,
    ) -> bool {
        let count = line
            .views
            .iter()
            .filter(|&&idx| subviews[idx].is_filling())
            .count();
        if count == 0 {
            return false;
        }
        let overhang = self.overhang(subviews, line);
        let share = (free - overhang).max(0.0) / count as f64;
        let mut growth = 0.0;
        let mut changed = false;
        for &idx in &line.views {
            if growth != 0.0 {
                self.move_view(&mut subviews[idx], growth);
            }
            if !subviews[idx].is_filling() {
                continue;
            }
            let natural = subviews[idx].natural_length;
            let target = if share > FILL_EPSILON {
                natural + share
            } else {
                natural
            };
            let laid_out = self.laid_out_lengths.remove(&idx);
            if let Some(lo) = laid_out.filter(|lo| (lo - target).abs() <= FILL_EPSILON) {
                self.set_length(&mut subviews[idx], lo);
            } else if laid_out.is_some() || target > natural {
                self.resize(&mut subviews[idx], target, layout);
            }
            let view_growth = self.length(&subviews[idx]) - natural;
            changed = changed || view_growth != 0.0;
            growth += view_growth;
        }
        changed
    }

    fn finish(&mut self, subviews: &mut [MDCView], layout: &mut Layout<'_>) {
        for idx in self.laid_out_lengths.keys().copied().collect::<Vec<_>>() {
            let nat = subviews[idx].natural_length;
            self.resize(&mut subviews[idx], nat, layout);
        }
        self.laid_out_lengths.clear();
    }

    fn length(&self, v: &MDCView) -> f64 {
        if self.vertical {
            v.height
        } else {
            v.width
        }
    }

    fn coordinate(&self, v: &MDCView) -> f64 {
        if self.vertical {
            v.position.y
        } else {
            v.position.x
        }
    }

    fn set_length(&self, v: &mut MDCView, length: f64) {
        if self.vertical {
            v.height = length;
        } else {
            v.width = length;
        }
    }

    fn move_view(&self, v: &mut MDCView, delta: f64) {
        if self.vertical {
            v.position.y += delta;
        } else {
            v.position.x += delta;
        }
    }
}

fn separators_between(extents: &[(f64, f64)]) -> Vec<f64> {
    let mut result = Vec::with_capacity(extents.len().saturating_sub(1));
    for i in 0..extents.len().saturating_sub(1) {
        result.push((extents[i].1 + extents[i + 1].0) / 2.0);
    }
    result
}

// ---- TopLevelKerning ----

struct TopLevelKerning<'a> {
    kerner: Kerner<'a>,
    axis: KerningAxis,
    skip: f64,
    kerned_group: Vec<usize>,
    pending_kerning: bool,
    kerning_views: Vec<usize>,
}

impl<'a> TopLevelKerning<'a> {
    fn new(kerner: Kerner<'a>, axis: KerningAxis, skip: f64) -> Self {
        Self {
            kerner,
            axis,
            skip,
            kerned_group: Vec::new(),
            pending_kerning: false,
            kerning_views: Vec::new(),
        }
    }

    fn reset(&mut self) {
        self.kerned_group.clear();
        self.pending_kerning = false;
        self.kerning_views.clear();
    }

    fn add(&mut self, subviews: &mut [MDCView], zone: &mut LineAccumulator, idx: usize) -> bool {
        let horizontal = self.axis == KerningAxis::Horizontal;
        if let Some(k) = kerning_of(&subviews[idx]) {
            self.pending_kerning =
                self.pending_kerning || (!self.kerned_group.is_empty() && k == self.axis);
            zone.add_kerned(subviews, idx);
            self.kerning_views.push(idx);
            return false;
        }
        if self.pending_kerning {
            let dbx = subviews[idx].delta_base_x;
            let dby = subviews[idx].delta_base_y;
            subviews[idx].position =
                Point::new(zone.current_point.x + dbx, zone.current_point.y + dby);
            let before_views: Vec<MDCView> = self
                .kerned_group
                .iter()
                .map(|&i| subviews[i].clone())
                .collect();
            let shift = self
                .kerner
                .shift(&before_views, &subviews[idx], self.axis, self.skip);
            if horizontal {
                zone.move_current_point(-shift, 0.0);
            } else {
                zone.move_current_point(0.0, -shift);
            }
            zone.add_kerned(subviews, idx);
        } else {
            zone.add(subviews, idx);
        }
        if let Some(&last_idx) = self.kerned_group.last() {
            if horizontal {
                let middle = (subviews[last_idx].position.x
                    + subviews[last_idx].width
                    + subviews[idx].position.x)
                    / 2.0;
                for &k in &self.kerning_views {
                    subviews[k].position.x = middle - subviews[k].width / 2.0;
                }
            } else {
                let middle = (subviews[last_idx].position.y
                    + subviews[last_idx].height
                    + subviews[idx].position.y)
                    / 2.0;
                for &k in &self.kerning_views {
                    subviews[k].position.y = middle - subviews[k].height / 2.0;
                }
            }
        }
        self.kerning_views.clear();
        if !self.pending_kerning {
            self.kerned_group.clear();
        }
        self.pending_kerning = false;
        self.kerned_group.push(idx);
        true
    }
}

// ---- LineLayout ----

struct PlacedLine {
    line: LineAccumulator,
    top: f64,
    height: f64,
    soft_wrapped: bool,
}

struct LineLayout<'a> {
    document_area: Rect,
    zone: LineAccumulator,
    aligned_lines: Vec<PlacedLine>,
    alignments: Vec<LineAlignment>,
    current_logical_line: Vec<PlacedLine>,
    previous_alignment: LineAlignment,
    line_extents: Vec<(f64, f64)>,
    zone_origin_position: Point,
    current_text_direction: TextDirection,
    add_top_margin: bool,
    page_index: usize,
    kerning: TopLevelKerning<'a>,
    tab_gap: f64,
    wrapped_logical_line: bool,
    tabbed_lines: Vec<bool>,
    fill_layout: Option<FillLayout>,
    style: JSeshStyle,
}

impl<'a> LineLayout<'a> {
    fn new(style: &JSeshStyle, kerner: Kerner<'a>) -> Self {
        Self {
            document_area: Rect::default(),
            zone: LineAccumulator::new(0.0, style.geometry.max_cadrat_height),
            aligned_lines: Vec::new(),
            alignments: Vec::new(),
            current_logical_line: Vec::new(),
            previous_alignment: LineAlignment::Start,
            line_extents: Vec::new(),
            zone_origin_position: Point::default(),
            current_text_direction: style.options.text_direction,
            add_top_margin: true,
            page_index: 0,
            kerning: TopLevelKerning::new(kerner, KerningAxis::Horizontal, style.geometry.small_skip),
            tab_gap: -1.0,
            wrapped_logical_line: false,
            tabbed_lines: Vec::new(),
            fill_layout: None,
            style: style.clone(),
        }
    }

    fn enable_tabs(&mut self, gap: f64) {
        self.tab_gap = gap.max(0.0);
    }

    fn tabs_enabled(&self) -> bool {
        self.tab_gap >= 0.0
    }

    fn enable_fill(&mut self, stretch: bool) {
        self.fill_layout = Some(FillLayout::new(false, stretch));
    }

    fn start_margin(&self) -> f64 {
        self.style.geometry.start_margin(self.current_text_direction)
    }

    fn max_line_width(&self) -> f64 {
        self.style.geometry.max_line_width()
    }

    fn would_overflow(&self, x: f64) -> bool {
        self.style.geometry.is_wrapping() && !self.zone.is_empty() && x > self.max_line_width()
    }

    fn wrap_line(&mut self, subviews: &mut [MDCView]) {
        self.kerning.reset();
        self.wrapped_logical_line = true;
        let vertical_skip =
            self.zone.height() + self.zone.min_y() + self.style.geometry.line_skip;
        self.flush_zone(subviews, true, true);
        self.start_next_zone(vertical_skip);
    }

    fn start_next_zone(&mut self, vertical_skip: f64) {
        self.zone = LineAccumulator::new(0.0, self.style.geometry.max_cadrat_height);
        self.zone_origin_position.y += vertical_skip;
        self.add_top_margin = false;
    }

    fn avoid_page_bottom(&mut self, marginy: f64) {
        let page = self.style.geometry.page;
        let page_top = self.page_index as f64 * page.page_stride();
        let top = self.zone_origin_position.y + marginy;
        let bottom = top + self.zone.height();
        let limit = page_top + page.page_height - page.margin_bottom;
        if bottom > limit && top > page_top + page.margin_top + 1e-3 {
            self.page_index += 1;
            self.zone_origin_position.y =
                self.page_index as f64 * page.page_stride() + page.margin_top - marginy;
        }
    }

    fn flush_zone(&mut self, subviews: &mut [MDCView], text_line: bool, soft_wrapped: bool) {
        let max_cadrat_height = self.style.geometry.max_cadrat_height;
        let top_margin = self.style.geometry.top_margin;
        let paginated = self.style.geometry.page.is_paginated();
        let marginx = self.start_margin();
        let marginy = if self.add_top_margin { top_margin } else { 0.0 };
        let minx = self.zone.min_x();
        let miny = self.zone.min_y();
        if text_line && paginated {
            self.avoid_page_bottom(marginy);
        }
        self.zone_origin_position.y = self.zone_origin_position.y + marginy - miny;
        self.zone_origin_position.x = marginx - minx;
        self.zone.translate_by(subviews, self.zone_origin_position);
        self.document_area.add(Rect::new(
            self.zone_origin_position.x + minx,
            self.zone_origin_position.y + miny,
            self.zone.width(),
            self.zone.height(),
        ));
        let top = self.zone_origin_position.y + miny;
        let h = self.zone.height();
        let finished_zone = std::mem::replace(
            &mut self.zone,
            LineAccumulator::new(0.0, max_cadrat_height),
        );
        if text_line {
            self.line_extents.push((top, top + h));
            self.current_logical_line.push(PlacedLine {
                line: finished_zone,
                top,
                height: h,
                soft_wrapped,
            });
        }
    }

    fn end_logical_line(&mut self, alignment: LineAlignment) {
        let count = self.current_logical_line.len();
        for (i, placed) in self.current_logical_line.drain(..).enumerate() {
            let mut a = alignment;
            let last_of_wrapped = i > 0 && i + 1 == count;
            if a == LineAlignment::Justify && last_of_wrapped {
                a = LineAlignment::Start;
            }
            self.aligned_lines.push(placed);
            self.alignments.push(a);
        }
    }

    fn layout_text_run(&mut self, v: &mut MDCView, run: &TextRun) {
        self.kerning.reset();
        let mirrored = self.current_text_direction != TextDirection::LeftToRight;
        let n = run.end - run.start;
        if !self.style.geometry.is_wrapping() {
            self.place_run_part(v, run, 0, n, mirrored);
            return;
        }
        let mut break_after = Vec::with_capacity(n);
        let mut space = Vec::with_capacity(n);
        for sv in &v.subviews[run.start..run.end] {
            if let ViewModel::AlphabeticCharacter(c) = &sv.model {
                break_after.push(is_break_after_char(c));
                space.push(c.is_space());
            } else {
                break_after.push(false);
                space.push(false);
            }
        }
        let mut from = 0usize;
        while from < n {
            let to = self.run_part_end(v, run, from, &break_after, &space);
            self.place_run_part(v, run, from, to, mirrored);
            from = to;
            if from < n {
                self.wrap_line(&mut v.subviews);
            }
        }
    }

    fn place_run_part(
        &mut self,
        v: &mut MDCView,
        run: &TextRun,
        from: usize,
        to: usize,
        mirrored: bool,
    ) {
        let offsets = run.layout_offsets(mirrored, from, to);
        self.zone.add_run(
            &mut v.subviews,
            (run.start + from)..(run.start + to),
            &offsets,
        );
        let width = run.part_width(from, to);
        if width != 0.0 {
            self.zone
                .move_current_point(width + self.style.geometry.small_skip, 0.0);
        }
    }

    fn run_part_end(
        &mut self,
        v: &mut MDCView,
        run: &TextRun,
        from: usize,
        break_after: &[bool],
        space: &[bool],
    ) -> usize {
        let end = self.fitting_end(run, from, break_after, space, true);
        if end > from {
            return end;
        }
        if !self.zone.is_empty() {
            self.wrap_line(&mut v.subviews);
            let end = self.fitting_end(run, from, break_after, space, true);
            if end > from {
                return end;
            }
        }
        (from + 1).max(self.fitting_end(run, from, break_after, space, false))
    }

    fn fitting_end(
        &self,
        run: &TextRun,
        from: usize,
        break_after: &[bool],
        space: &[bool],
        at_breaks_only: bool,
    ) -> usize {
        let available = self.max_line_width() - self.zone.current_point.x;
        let n = break_after.len();
        let mut best = from;
        for end in (from + 1)..=n {
            let mut visible_end = end;
            while visible_end > from + 1 && space[visible_end - 1] {
                visible_end -= 1;
            }
            if run.part_width(from, visible_end) > available {
                break;
            }
            if !at_breaks_only || end == n || break_after[end - 1] {
                best = end;
            }
        }
        best
    }

    fn layout_element(&mut self, v: &mut MDCView, idx: usize) {
        if let Some(fill) = &mut self.fill_layout {
            fill.prepare(&mut v.subviews, idx);
        }
        v.subviews[idx].position = Point::default();
        // Only breaks and tabs need their model here: copying the model of
        // every element (quadrats with all their signs) slowed down the
        // layout of large texts.
        let model = match &v.subviews[idx].model {
            m @ (ViewModel::LineBreak(_)
            | ViewModel::PageBreak(_)
            | ViewModel::AbsoluteTab(_)
            | ViewModel::Tab(_)) => Some(m.clone()),
            _ => None,
        };
        match model {
            Some(ViewModel::LineBreak(b)) => {
                self.kerning.reset();
                let mut vertical_skip =
                    self.zone.height() + self.zone.min_y() + self.style.geometry.line_skip;
                if b.spacing != 100 {
                    vertical_skip = (vertical_skip * b.spacing as f64) / 100.0;
                }
                self.zone.add(&mut v.subviews, idx);
                self.flush_zone(&mut v.subviews, true, false);
                self.end_logical_line(b.alignment);
                self.previous_alignment = b.alignment;
                self.wrapped_logical_line = false;
                self.start_next_zone(vertical_skip);
            }
            Some(ViewModel::PageBreak(b)) => {
                self.kerning.reset();
                let g = self.style.geometry.clone();
                let dh = self.zone.height();
                if g.page.is_paginated() {
                    self.zone.add(&mut v.subviews, idx);
                }
                self.flush_zone(&mut v.subviews, true, false);
                self.end_logical_line(b.alignment);
                self.previous_alignment = b.alignment;
                self.wrapped_logical_line = false;
                if g.page.is_paginated() {
                    self.page_index += 1;
                    self.zone = LineAccumulator::new(0.0, g.max_cadrat_height);
                    self.zone_origin_position.y = self.page_index as f64 * g.page.page_stride();
                } else if !self.style.options.paged {
                    self.zone = LineAccumulator::new(0.0, 0.0);
                    self.zone_origin_position.y += g.line_skip + dh;
                    v.subviews[idx].width = 32.0;
                    v.subviews[idx].height = g.line_skip;
                    self.zone.add(&mut v.subviews, idx);
                    self.flush_zone(&mut v.subviews, false, false);
                    self.zone = LineAccumulator::new(0.0, g.max_cadrat_height);
                } else {
                    self.zone = LineAccumulator::new(0.0, g.max_cadrat_height);
                    self.zone_origin_position = Point::default();
                }
                self.add_top_margin = true;
            }
            Some(ViewModel::AbsoluteTab(stop_pos)) => {
                self.kerning.reset();
                if self.tabs_enabled() && self.zone.has_tabs() {
                    self.zone.add(&mut v.subviews, idx);
                    return;
                }
                let pos = stop_pos as f64 * self.style.geometry.tab_unit_width;
                self.zone.current_point.x = pos;
                self.zone.current_point.y = 0.0;
                self.zone.add(&mut v.subviews, idx);
            }
            Some(ViewModel::Tab(tab)) => {
                self.kerning.reset();
                if self.tabs_enabled() && !self.wrapped_logical_line {
                    self.zone
                        .add_tab(&mut v.subviews, idx, tab.index as usize, tab.alignment);
                } else {
                    self.zone.add(&mut v.subviews, idx);
                }
            }
            _ => {
                let sv_w = v.subviews[idx].width;
                let sv_filling = v.subviews[idx].is_filling();
                let dx = if sv_w != 0.0 || sv_filling {
                    sv_w + self.style.geometry.small_skip
                } else {
                    0.0
                };
                let max_x = self.zone.compute_new_size_with(&v.subviews[idx]).max_x();
                if kerning_of(&v.subviews[idx]).is_none()
                    && !self.kerning.pending_kerning
                    && sv_w != 0.0
                    && self.would_overflow(max_x)
                {
                    self.wrap_line(&mut v.subviews);
                }
                if self.kerning.add(&mut v.subviews, &mut self.zone, idx) {
                    self.zone.move_current_point(dx, 0.0);
                }
            }
        }
    }

    fn end_layout(&mut self, v: &mut MDCView, layout: &mut Layout<'_>) {
        if !self.zone.is_empty() {
            self.flush_zone(&mut v.subviews, true, false);
        }
        self.end_logical_line(self.previous_alignment);
        self.tabbed_lines = vec![false; self.aligned_lines.len()];
        self.fit_rules(&mut v.subviews);
        self.layout_tabs(&mut v.subviews, layout);
        self.fill_zones(&mut v.subviews, layout);
        if !self.style.options.ignore_line_alignment {
            self.align_lines(&mut v.subviews);
        }
        let g = &self.style.geometry;
        if g.page.is_paginated() {
            self.document_area.add(Rect::new(
                0.0,
                0.0,
                g.page.page_width,
                self.page_index as f64 * g.page.page_stride() + g.page.page_height,
            ));
        }
        self.document_area.add_point(
            g.document_right(self.document_area.max_x(), self.current_text_direction),
            self.document_area.min_y() + g.top_margin,
        );
    }

    fn fit_rules(&mut self, subviews: &mut [MDCView]) {
        if self.style.geometry.is_wrapping() {
            return;
        }
        let margin = self.start_margin();
        let mut width = 0.0f64;
        let mut has_rule = false;
        for l in &self.aligned_lines {
            has_rule = has_rule
                || l.line
                    .views
                    .iter()
                    .any(|&i| matches!(subviews[i].model, ViewModel::HRule(_)));
            if let Some(bounds) = l.line.visible_bounds(subviews, 0.0, 0.0) {
                width = width.max(bounds.max_x() - margin);
            }
        }
        if !has_rule {
            return;
        }
        for l in &self.aligned_lines {
            let mut changed = false;
            for &idx in &l.line.views {
                if !matches!(subviews[idx].model, ViewModel::HRule(_)) {
                    continue;
                }
                let fitted = width - (subviews[idx].position.x - margin);
                if fitted > subviews[idx].width {
                    subviews[idx].width = fitted;
                    changed = true;
                }
            }
            if changed {
                if let Some(bounds) = l.line.visible_bounds(subviews, l.top, l.height) {
                    self.document_area.add(bounds);
                }
            }
        }
    }

    fn layout_tabs(&mut self, subviews: &mut [MDCView], layout: &mut Layout<'_>) {
        if !self.tabs_enabled() {
            return;
        }
        let margin = self.start_margin();
        let ignore_alignment = self.style.options.ignore_line_alignment;
        let mut lines: Vec<TabbedLine<'_>> = Vec::new();
        let mut untabbed_width = 0.0f64;
        for (i, placed) in self.aligned_lines.iter().enumerate() {
            if placed.line.has_tabs() {
                lines.push(TabbedLine {
                    line: &placed.line,
                    origin: margin,
                    last_cell_alignment: if ignore_alignment {
                        LineAlignment::Start
                    } else {
                        self.alignments[i]
                    },
                });
                self.tabbed_lines[i] = true;
            } else if let Some(bounds) = placed.line.visible_bounds(subviews, 0.0, 0.0) {
                untabbed_width = untabbed_width.max(bounds.max_x() - margin);
            }
        }
        if lines.is_empty() {
            return;
        }
        let available = if self.style.geometry.is_wrapping() {
            self.max_line_width()
        } else {
            0.0
        };
        TabLayout {
            vertical: false,
            gap: self.tab_gap,
            fill: self.fill_layout.as_mut(),
            layout,
        }
        .apply(subviews, &lines, available, untabbed_width);
        for (i, l) in self.aligned_lines.iter().enumerate() {
            if !self.tabbed_lines[i] {
                continue;
            }
            if let Some(bounds) = l.line.visible_bounds(subviews, l.top, l.height) {
                self.document_area.add(bounds);
            }
        }
    }

    fn fill_zones(&mut self, subviews: &mut [MDCView], layout: &mut Layout<'_>) {
        let Some(mut fill) = self.fill_layout.take() else {
            return;
        };
        if fill.stretches {
            let margin = self.start_margin();
            let mut width = 0.0f64;
            if self.style.geometry.is_wrapping() {
                width = self.max_line_width();
            } else {
                for l in &self.aligned_lines {
                    if let Some(bounds) = l.line.visible_bounds(subviews, 0.0, 0.0) {
                        width = width.max(bounds.max_x() - margin);
                    }
                }
            }
            for (i, l) in self.aligned_lines.iter().enumerate() {
                if self.tabbed_lines[i] {
                    continue;
                }
                let used = l
                    .line
                    .visible_bounds(subviews, 0.0, 0.0)
                    .map(|b| b.max_x() - margin)
                    .unwrap_or(0.0);
                if fill.fill_line(subviews, &l.line, width - used, layout) {
                    if let Some(filled) = l.line.visible_bounds(subviews, l.top, l.height) {
                        self.document_area.add(filled);
                    }
                }
            }
        }
        fill.finish(subviews, layout);
        self.fill_layout = Some(fill);
    }

    fn align_lines(&mut self, subviews: &mut [MDCView]) {
        let auto_justify = self.style.options.justified;
        if !auto_justify && !self.alignments.iter().any(|&a| a != LineAlignment::Start) {
            return;
        }
        let margin = self.start_margin();
        let wrapping = self.style.geometry.is_wrapping();
        let mut width = 0.0f64;
        if wrapping {
            width = self.max_line_width();
        } else {
            for l in &self.aligned_lines {
                if let Some(bounds) = l.line.visible_bounds(subviews, 0.0, 0.0) {
                    width = width.max(bounds.max_x() - margin);
                }
            }
        }
        let line_count = self.aligned_lines.len();
        for (i, l) in self.aligned_lines.iter().enumerate() {
            if self.tabbed_lines[i] {
                continue;
            }
            let alignment = self.alignments[i];
            if alignment != LineAlignment::Start {
                l.line.align_to(subviews, alignment, margin, width);
            } else if auto_justify {
                let line_width = l
                    .line
                    .visible_bounds(subviews, 0.0, 0.0)
                    .map(|b| b.max_x() - margin)
                    .unwrap_or(0.0);
                let should_justify = if wrapping {
                    l.soft_wrapped
                } else {
                    i + 1 < line_count || line_width >= 0.75 * width
                };
                if should_justify {
                    l.line.justify_view_to(subviews, false, margin, width);
                } else {
                    continue;
                }
            } else {
                continue;
            }
            if let Some(bounds) = l.line.visible_bounds(subviews, l.top, l.height) {
                self.document_area.add(bounds);
            }
        }
    }

    fn separator_positions(&self) -> Vec<f64> {
        separators_between(&self.line_extents)
    }
}

// ---- ColumnLayout ----

struct PlacedColumn {
    column: LineAccumulator,
    top: f64,
    left: f64,
    width: f64,
}

struct ColumnLayout<'a> {
    document_area: Rect,
    zone: LineAccumulator,
    zone_start: Point,
    style: JSeshStyle,
    current_text_direction: TextDirection,
    kerning: TopLevelKerning<'a>,
    column_extents: Vec<(f64, f64)>,
    placed_columns: Vec<PlacedColumn>,
    alignments: Vec<LineAlignment>,
    previous_alignment: LineAlignment,
    tab_gap: f64,
    tabbed_columns: Vec<bool>,
    fill_layout: Option<FillLayout>,
}

impl<'a> ColumnLayout<'a> {
    fn new(style: &JSeshStyle, kerner: Kerner<'a>) -> Self {
        let dir = style.options.text_direction;
        let start_x = style.geometry.start_margin(dir);
        Self {
            document_area: Rect::default(),
            zone: Self::create_new_zone(style),
            zone_start: Point::new(start_x, 0.0),
            style: style.clone(),
            current_text_direction: dir,
            kerning: TopLevelKerning::new(kerner, KerningAxis::Vertical, style.geometry.small_skip),
            column_extents: Vec::new(),
            placed_columns: Vec::new(),
            alignments: Vec::new(),
            previous_alignment: LineAlignment::Start,
            tab_gap: -1.0,
            tabbed_columns: Vec::new(),
            fill_layout: None,
        }
    }

    fn create_new_zone(style: &JSeshStyle) -> LineAccumulator {
        let mut z = LineAccumulator::new(0.0, 0.0);
        z.move_current_point(0.0, style.geometry.top_margin);
        z
    }

    fn enable_tabs(&mut self, gap: f64) {
        self.tab_gap = gap.max(0.0);
    }

    fn tabs_enabled(&self) -> bool {
        self.tab_gap >= 0.0
    }

    fn enable_fill(&mut self, stretch: bool) {
        self.fill_layout = Some(FillLayout::new(true, stretch));
    }

    fn layout_text_run(&mut self, v: &mut MDCView, run: &TextRun) {
        self.kerning.reset();
        let mirrored = self.current_text_direction != TextDirection::LeftToRight;
        let mut height = 0.0f64;
        for sv in &mut v.subviews[run.start..run.end] {
            sv.delta_base_y = 0.0;
            height = height.max(sv.height);
        }
        let offsets = run.layout_offsets(mirrored, 0, run.end - run.start);
        self.zone
            .add_run(&mut v.subviews, run.start..run.end, &offsets);
        if height != 0.0 {
            self.zone
                .move_current_point(0.0, height + self.style.geometry.column_quadrat_skip);
        }
    }

    fn layout_element(&mut self, v: &mut MDCView, idx: usize) {
        if let Some(fill) = &mut self.fill_layout {
            fill.prepare(&mut v.subviews, idx);
        }
        // Only breaks and tabs need their model here: copying the model of
        // every element (quadrats with all their signs) slowed down the
        // layout of large texts.
        let model = match &v.subviews[idx].model {
            m @ (ViewModel::LineBreak(_)
            | ViewModel::PageBreak(_)
            | ViewModel::AbsoluteTab(_)
            | ViewModel::Tab(_)) => Some(m.clone()),
            _ => None,
        };
        match model {
            Some(ViewModel::LineBreak(b)) => {
                self.end_column(v, idx, b.alignment);
            }
            Some(ViewModel::PageBreak(b)) => {
                if !self.style.options.paged {
                    self.end_column(v, idx, b.alignment);
                }
            }
            Some(ViewModel::Tab(t)) => {
                self.kerning.reset();
                if self.tabs_enabled() {
                    self.zone
                        .add_tab(&mut v.subviews, idx, t.index as usize, t.alignment);
                } else {
                    self.layout_default_element(&mut v.subviews, idx);
                }
            }
            _ => {
                self.layout_default_element(&mut v.subviews, idx);
            }
        }
    }

    fn layout_default_element(&mut self, subviews: &mut [MDCView], idx: usize) {
        if !self.kerning.add(subviews, &mut self.zone, idx) {
            return;
        }
        if subviews[idx].height != 0.0 || subviews[idx].is_filling() {
            self.zone.move_current_point(
                0.0,
                subviews[idx].height + self.style.geometry.column_quadrat_skip,
            );
        }
    }

    fn end_column(&mut self, v: &mut MDCView, idx: usize, alignment: LineAlignment) {
        self.kerning.reset();
        v.subviews[idx].height = 0.1;
        v.subviews[idx].width = self.style.geometry.max_cadrat_width;
        self.zone.add_column_end(&mut v.subviews, idx);
        let col_width = self.zone.width();
        self.flush_zone(&mut v.subviews, alignment);
        self.previous_alignment = alignment;
        self.zone_start.x += col_width + self.style.geometry.column_skip;
        self.zone = Self::create_new_zone(&self.style);
    }

    fn flush_zone(&mut self, subviews: &mut [MDCView], alignment: LineAlignment) {
        self.zone_start.y += -self.zone.min_y();
        self.zone_start.x += -self.zone.min_x();
        self.zone.translate_by(subviews, self.zone_start);
        let zw = self.zone.width();
        let zh = self.zone.height();
        self.column_extents
            .push((self.zone_start.x, self.zone_start.x + zw));
        let top = self.zone_start.y + self.style.geometry.top_margin;
        let left = self.zone_start.x;
        let finished = std::mem::replace(&mut self.zone, Self::create_new_zone(&self.style));
        self.placed_columns.push(PlacedColumn {
            column: finished,
            top,
            left,
            width: zw,
        });
        self.alignments.push(alignment);
        self.document_area
            .add(Rect::new(self.zone_start.x, self.zone_start.y, zw, zh));
    }

    fn end_layout(&mut self, v: &mut MDCView, layout: &mut Layout<'_>) {
        if !self.zone.is_empty() {
            self.flush_zone(&mut v.subviews, self.previous_alignment);
        }
        self.tabbed_columns = vec![false; self.placed_columns.len()];
        self.layout_tabs(&mut v.subviews, layout);
        self.fill_zones(&mut v.subviews, layout);
        self.align_columns(&mut v.subviews);
        self.document_area.add_point(
            self.style
                .geometry
                .document_right(self.document_area.max_x(), self.current_text_direction),
            self.document_area.min_y(),
        );
    }

    fn layout_tabs(&mut self, subviews: &mut [MDCView], layout: &mut Layout<'_>) {
        if !self.tabs_enabled() {
            return;
        }
        let mut columns: Vec<TabbedLine<'_>> = Vec::new();
        let mut untabbed_height = 0.0f64;
        for (i, c) in self.placed_columns.iter().enumerate() {
            if c.column.has_tabs() {
                columns.push(TabbedLine {
                    line: &c.column,
                    origin: c.top,
                    last_cell_alignment: self.alignments[i],
                });
                self.tabbed_columns[i] = true;
            } else if let Some(bounds) = c.column.visible_vertical_bounds(subviews, 0.0, 0.0) {
                untabbed_height = untabbed_height.max(bounds.max_y() - c.top);
            }
        }
        if columns.is_empty() {
            return;
        }
        let available = self.style.geometry.max_column_height();
        TabLayout {
            vertical: true,
            gap: self.tab_gap,
            fill: self.fill_layout.as_mut(),
            layout,
        }
        .apply(subviews, &columns, available, untabbed_height);
        for (i, c) in self.placed_columns.iter().enumerate() {
            if !self.tabbed_columns[i] {
                continue;
            }
            if let Some(bounds) = c.column.visible_vertical_bounds(subviews, c.left, c.width) {
                self.document_area.add(bounds);
            }
        }
    }

    fn fill_zones(&mut self, subviews: &mut [MDCView], layout: &mut Layout<'_>) {
        let Some(mut fill) = self.fill_layout.take() else {
            return;
        };
        if fill.stretches {
            let mut height = self.style.geometry.max_column_height();
            if height <= 0.0 {
                for c in &self.placed_columns {
                    if let Some(bounds) = c.column.visible_vertical_bounds(subviews, 0.0, 0.0) {
                        height = height.max(bounds.max_y() - c.top);
                    }
                }
            }
            for (i, c) in self.placed_columns.iter().enumerate() {
                if self.tabbed_columns[i] {
                    continue;
                }
                let used = c
                    .column
                    .visible_vertical_bounds(subviews, 0.0, 0.0)
                    .map(|b| b.max_y() - c.top)
                    .unwrap_or(0.0);
                if fill.fill_line(subviews, &c.column, height - used, layout) {
                    if let Some(filled) =
                        c.column.visible_vertical_bounds(subviews, c.left, c.width)
                    {
                        self.document_area.add(filled);
                    }
                }
            }
        }
        fill.finish(subviews, layout);
        self.fill_layout = Some(fill);
    }

    fn align_columns(&mut self, subviews: &mut [MDCView]) {
        let auto_justify =
            self.style.options.justified && !self.style.options.ignore_line_alignment;
        if !auto_justify && self.alignments.iter().all(|&a| a == LineAlignment::Start) {
            return;
        }
        let mut height = self.style.geometry.max_column_height();
        if height <= 0.0 {
            for c in &self.placed_columns {
                if let Some(bounds) = c.column.visible_vertical_bounds(subviews, 0.0, 0.0) {
                    height = height.max(bounds.max_y() - c.top);
                }
            }
        }
        let col_count = self.placed_columns.len();
        for (i, c) in self.placed_columns.iter().enumerate() {
            if self.tabbed_columns[i] {
                continue;
            }
            let alignment = self.alignments[i];
            if alignment != LineAlignment::Start {
                c.column
                    .align_vertically_to(subviews, alignment, c.top, height);
            } else if auto_justify {
                let col_height = c
                    .column
                    .visible_vertical_bounds(subviews, 0.0, 0.0)
                    .map(|b| b.max_y() - c.top)
                    .unwrap_or(0.0);
                if i + 1 < col_count || col_height >= 0.75 * height {
                    c.column.justify_view_to(subviews, true, c.top, height);
                } else {
                    continue;
                }
            } else {
                continue;
            }
            if let Some(bounds) = c.column.visible_vertical_bounds(subviews, c.left, c.width) {
                self.document_area.add(bounds);
            }
        }
    }

    fn separator_positions(&self) -> Vec<f64> {
        separators_between(&self.column_extents)
    }
}
