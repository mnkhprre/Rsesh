//! Where things are in a laid-out text, in CSS pixels (`jsesh-editor` geometry).

use serde::{Deserialize, Serialize};

use crate::editor::session::{
    collect_all_stops, is_virtual_cadrat_item, CaretGranularity, EditorSession,
};
use crate::model::{HieroglyphicText, TextDirection, TextOrientation, TopItem};
use crate::render::style::JSeshStyle;
use crate::render::text::{alphabetic_chars_from_mdc, is_run_right_to_left};
use crate::render::view::{MDCView, Rect, ViewModel};
use crate::render::LaidOutText;

/// A rectangle, in pixels, from the top left corner of the picture.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A cursor line segment in CSS pixels (`CursorShape` in `CursorLocator`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaretLine {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub wide: bool,
}

/// How the text flows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextFlow {
    pub vertical: bool,
    pub right_to_left: bool,
}

/// Thickness of the cursor, in pixels.
pub const CARET_THICKNESS: f64 = 2.0;

#[derive(Debug, Clone, Copy)]
struct ViewTransform {
    ox: f64,
    oy: f64,
    sx: f64,
    sy: f64,
}

impl ViewTransform {
    fn child_area_and_transform(&self, parent: &MDCView, idx: usize) -> (Area, ViewTransform) {
        let b = parent.get_subview_bounds(idx);
        let sx = self.sx * parent.x_scale;
        let sy = self.sy * parent.y_scale;
        let area = Area {
            x: self.ox + b.x * sx,
            y: self.oy + b.y * sy,
            width: b.width * sx,
            height: b.height * sy,
        };
        (
            area,
            ViewTransform {
                ox: area.x,
                oy: area.y,
                sx,
                sy,
            },
        )
    }

    fn container_area(&self, view: &MDCView) -> Area {
        let sx = self.sx * view.x_scale;
        let sy = self.sy * view.y_scale;
        Area {
            x: self.ox,
            y: self.oy,
            width: view.width * sx / view.x_scale.max(1e-9),
            height: view.height * sy / view.y_scale.max(1e-9),
        }
    }
}

fn scaled_bounds(root_bounds: Rect, x_scale: f64, y_scale: f64, scale: f64) -> Area {
    Area {
        x: root_bounds.x * x_scale * scale,
        y: root_bounds.y * y_scale * scale,
        width: root_bounds.width * x_scale * scale,
        height: root_bounds.height * y_scale * scale,
    }
}

fn flow_for_view(view: &MDCView, fallback: TextFlow) -> TextFlow {
    TextFlow {
        vertical: match view.orientation {
            Some(TextOrientation::Vertical) => true,
            Some(TextOrientation::Horizontal) => false,
            None => fallback.vertical,
        },
        right_to_left: view.direction == TextDirection::RightToLeft,
    }
}

/// The area of each subview of the laid-out root view, in pixels, for quadrats of `cadrat_height` pixels.
pub fn item_areas(laid_out: &LaidOutText<'_>, cadrat_height: f64) -> Vec<Area> {
    let scale = cadrat_height / laid_out.style.geometry.standard_sign_height;
    let root = &laid_out.view;
    (0..root.subviews.len())
        .map(|i| scaled_bounds(root.get_subview_bounds(i), root.x_scale, root.y_scale, scale))
        .collect()
}

fn scope_items_areas_and_views<'a>(
    items: &[TopItem],
    container: &'a MDCView,
    tr: ViewTransform,
) -> Vec<(Area, Option<(&'a MDCView, ViewTransform)>)> {
    let total_subviews = container.subviews.len();
    let mut subview_idx = 0usize;
    let mut result = Vec::with_capacity(items.len());
    let sx = tr.sx * container.x_scale;
    let sy = tr.sy * container.y_scale;

    for item in items {
        match item {
            TopItem::AlphabeticText(t) if t.script.as_deref() != Some("+") => {
                let count = alphabetic_chars_from_mdc(
                    t.script.as_deref().unwrap_or("l"),
                    &t.text,
                    t.state,
                )
                .len();
                let mut combined: Option<Rect> = None;
                for _ in 0..count {
                    if subview_idx < total_subviews {
                        let b = container.get_subview_bounds(subview_idx);
                        combined = Some(match combined {
                            None => b,
                            Some(acc) => acc.union(b),
                        });
                        subview_idx += 1;
                    }
                }
                let area = match combined {
                    Some(rect) => Area {
                        x: tr.ox + rect.x * sx,
                        y: tr.oy + rect.y * sy,
                        width: rect.width * sx,
                        height: rect.height * sy,
                    },
                    None => Area {
                        x: 0.0,
                        y: 0.0,
                        width: 0.0,
                        height: 0.0,
                    },
                };
                result.push((area, None));
            }
            TopItem::Other => {
                result.push((
                    Area {
                        x: 0.0,
                        y: 0.0,
                        width: 0.0,
                        height: 0.0,
                    },
                    None,
                ));
            }
            _ => {
                if subview_idx < total_subviews {
                    let (area, sub_tr) = tr.child_area_and_transform(container, subview_idx);
                    result.push((area, Some((&container.subviews[subview_idx], sub_tr))));
                    subview_idx += 1;
                } else {
                    result.push((
                        Area {
                            x: 0.0,
                            y: 0.0,
                            width: 0.0,
                            height: 0.0,
                        },
                        None,
                    ));
                }
            }
        }
    }
    result
}

/// The area of each `TopItem` in `text`, aligned 1-to-1 with `text.top_items`.
///
/// Multi-character alphabetic runs emit multiple `AlphabeticCharacter` subviews in
/// `build_top_items_into`; this helper unions their bounds into one `Area` so
/// caret and selection indices always match `text.top_items`.
pub fn item_areas_for_text(
    text: &HieroglyphicText,
    laid_out: &LaidOutText<'_>,
    cadrat_height: f64,
) -> Vec<Area> {
    let scale = cadrat_height / laid_out.style.geometry.standard_sign_height;
    let tr = ViewTransform {
        ox: 0.0,
        oy: 0.0,
        sx: scale,
        sy: scale,
    };
    scope_items_areas_and_views(&text.top_items, &laid_out.view, tr)
        .into_iter()
        .map(|(area, _)| area)
        .collect()
}

fn unwrap_to_cadrat_view<'a>(view: &'a MDCView, tr: ViewTransform) -> (&'a MDCView, ViewTransform) {
    (view, tr)
}

fn unwrap_synthetic_element_view<'a>(
    view: &'a MDCView,
    tr: ViewTransform,
) -> Option<(&'a MDCView, ViewTransform)> {
    if !matches!(view.model, ViewModel::Cadrat { .. }) || view.subviews.is_empty() {
        return None;
    }
    let (_, hbox_tr) = tr.child_area_and_transform(view, 0);
    let hbox_view = &view.subviews[0];
    if hbox_view.subviews.is_empty() {
        return None;
    }
    let (_, el_tr) = hbox_tr.child_area_and_transform(hbox_view, 0);
    Some((&hbox_view.subviews[0], el_tr))
}

fn unwrap_to_cartouche_content_view<'a>(
    item: &TopItem,
    view: &'a MDCView,
    tr: ViewTransform,
) -> Option<(&'a MDCView, ViewTransform)> {
    match item {
        TopItem::Zone(_) => {
            if matches!(view.model, ViewModel::Zone(_)) && !view.subviews.is_empty() {
                let (_, sub_tr) = tr.child_area_and_transform(view, 0);
                Some((&view.subviews[0], sub_tr))
            } else {
                None
            }
        }
        TopItem::Cartouche(_) => {
            if matches!(view.model, ViewModel::Cadrat { .. }) && !view.subviews.is_empty() {
                let (_, hbox_tr) = tr.child_area_and_transform(view, 0);
                let hbox_view = &view.subviews[0];
                if !hbox_view.subviews.is_empty() {
                    let (_, cart_tr) = hbox_tr.child_area_and_transform(hbox_view, 0);
                    let cart_view = &hbox_view.subviews[0];
                    if matches!(cart_view.model, ViewModel::Cartouche(_))
                        && !cart_view.subviews.is_empty()
                    {
                        let (_, list_tr) = cart_tr.child_area_and_transform(cart_view, 0);
                        return Some((&cart_view.subviews[0], list_tr));
                    }
                }
            } else if matches!(view.model, ViewModel::Cartouche(_)) && !view.subviews.is_empty() {
                let (_, list_tr) = tr.child_area_and_transform(view, 0);
                return Some((&view.subviews[0], list_tr));
            }
            None
        }
        _ => None,
    }
}

fn resolve_scope_view<'a>(
    text: &'a HieroglyphicText,
    scope_path: &[usize],
    root_view: &'a MDCView,
    standard_sign_height: f64,
    cadrat_height: f64,
    base_flow: TextFlow,
) -> Option<(&'a [TopItem], &'a MDCView, ViewTransform, TextFlow)> {
    let scale = cadrat_height / standard_sign_height;
    let mut items: &[TopItem] = &text.top_items;
    let mut view: &MDCView = root_view;
    let mut tr = ViewTransform {
        ox: 0.0,
        oy: 0.0,
        sx: scale,
        sy: scale,
    };
    let mut flow = flow_for_view(view, base_flow);
    let mut idx = 0usize;
    while idx < scope_path.len() {
        let item_idx = scope_path[idx];
        let item = items.get(item_idx)?;
        let entries = scope_items_areas_and_views(items, view, tr);
        let (_, Some((item_view, item_tr))) = entries.get(item_idx)? else {
            return None;
        };
        idx += 1;
        match item {
            TopItem::Zone(z) => {
                if *scope_path.get(idx)? != 0 {
                    return None;
                }
                idx += 1;
                let (zc_view, zc_tr) = unwrap_to_cartouche_content_view(item, item_view, *item_tr)?;
                items = &z.content.items;
                view = zc_view;
                tr = zc_tr;
                flow = flow_for_view(view, flow);
            }
            TopItem::Cartouche(c) => {
                if *scope_path.get(idx)? != 0 {
                    return None;
                }
                idx += 1;
                let (list_view, list_tr) =
                    unwrap_to_cartouche_content_view(item, item_view, *item_tr)?;
                items = &c.text.top_items;
                view = list_view;
                tr = list_tr;
                flow = flow_for_view(view, flow);
            }
            TopItem::SubCadrat(s) => {
                if scope_path.get(idx..idx + 3) != Some(&[0, 0, 0]) {
                    return None;
                }
                idx += 3;
                let (el_view, el_tr) = unwrap_synthetic_element_view(item_view, *item_tr)?;
                if !matches!(el_view.model, ViewModel::SubCadrat) || el_view.subviews.is_empty() {
                    return None;
                }
                let (_, list_tr) = el_tr.child_area_and_transform(el_view, 0);
                items = &s.content;
                view = &el_view.subviews[0];
                tr = list_tr;
                flow = flow_for_view(view, flow);
            }
            TopItem::Philology(p) => {
                if scope_path.get(idx..idx + 3) != Some(&[0, 0, 0]) {
                    return None;
                }
                idx += 3;
                let (el_view, el_tr) = unwrap_synthetic_element_view(item_view, *item_tr)?;
                if !matches!(el_view.model, ViewModel::Philology(_)) || el_view.subviews.is_empty()
                {
                    return None;
                }
                let (_, list_tr) = el_tr.child_area_and_transform(el_view, 0);
                items = &p.content;
                view = &el_view.subviews[0];
                tr = list_tr;
                flow = flow_for_view(view, flow);
            }
            TopItem::Insert(ins) => {
                let Some(&[0, 0, slot]) = scope_path.get(idx..idx + 3) else {
                    return None;
                };
                if slot >= 2 {
                    return None;
                }
                idx += 3;
                let (el_view, el_tr) = unwrap_synthetic_element_view(item_view, *item_tr)?;
                let sub_view = el_view.subviews.get(slot)?;
                let (_, sub_tr) = el_tr.child_area_and_transform(el_view, slot);
                let list_view = sub_view.subviews.first()?;
                let (_, list_tr) = sub_tr.child_area_and_transform(sub_view, 0);
                items = if slot == 0 {
                    &ins.first_items
                } else {
                    &ins.second_items
                };
                view = list_view;
                tr = list_tr;
                flow = flow_for_view(view, flow);
            }
            TopItem::Stack(st) => {
                let Some(&[0, 0, slot]) = scope_path.get(idx..idx + 3) else {
                    return None;
                };
                if slot >= 2 {
                    return None;
                }
                idx += 3;
                let (el_view, el_tr) = unwrap_synthetic_element_view(item_view, *item_tr)?;
                let sub_view = el_view.subviews.get(slot)?;
                let (_, sub_tr) = el_tr.child_area_and_transform(el_view, slot);
                let list_view = sub_view.subviews.first()?;
                let (_, list_tr) = sub_tr.child_area_and_transform(sub_view, 0);
                items = if slot == 0 {
                    &st.first_items
                } else {
                    &st.second_items
                };
                view = list_view;
                tr = list_tr;
                flow = flow_for_view(view, flow);
            }
            TopItem::Cadrat(c) => {
                let r = *scope_path.get(idx)?;
                let e = *scope_path.get(idx + 1)?;
                let slot = *scope_path.get(idx + 2)?;
                idx += 3;
                let el = if !c.h_boxes.is_empty() {
                    c.h_boxes.get(r)?.elements.get(e)?
                } else if r == 0 {
                    c.children.get(e)?
                } else {
                    return None;
                };
                let (cad_view, cad_tr) = unwrap_to_cadrat_view(item_view, *item_tr);
                let hbox_view = cad_view.subviews.get(r)?;
                let (_, hbox_tr) = cad_tr.child_area_and_transform(cad_view, r);
                let el_view = hbox_view.subviews.get(e)?;
                let (_, el_tr) = hbox_tr.child_area_and_transform(hbox_view, e);
                match el {
                    TopItem::Cartouche(cart) if slot == 0 && !el_view.subviews.is_empty() => {
                        let (_, list_tr) = el_tr.child_area_and_transform(el_view, 0);
                        items = &cart.text.top_items;
                        view = &el_view.subviews[0];
                        tr = list_tr;
                        flow = flow_for_view(view, flow);
                    }
                    TopItem::SubCadrat(sub) if slot == 0 && !el_view.subviews.is_empty() => {
                        let (_, list_tr) = el_tr.child_area_and_transform(el_view, 0);
                        items = &sub.content;
                        view = &el_view.subviews[0];
                        tr = list_tr;
                        flow = flow_for_view(view, flow);
                    }
                    TopItem::Philology(p) if slot == 0 && !el_view.subviews.is_empty() => {
                        let (_, list_tr) = el_tr.child_area_and_transform(el_view, 0);
                        items = &p.content;
                        view = &el_view.subviews[0];
                        tr = list_tr;
                        flow = flow_for_view(view, flow);
                    }
                    TopItem::Insert(ins) if slot < 2 && el_view.subviews.len() > slot => {
                        let (_, sub_tr) = el_tr.child_area_and_transform(el_view, slot);
                        let sub_view = &el_view.subviews[slot];
                        let (_, list_tr) = sub_tr.child_area_and_transform(sub_view, 0);
                        items = if slot == 0 {
                            &ins.first_items
                        } else {
                            &ins.second_items
                        };
                        view = &sub_view.subviews[0];
                        tr = list_tr;
                        flow = flow_for_view(view, flow);
                    }
                    TopItem::Stack(st) if slot < 2 && el_view.subviews.len() > slot => {
                        let (_, sub_tr) = el_tr.child_area_and_transform(el_view, slot);
                        let sub_view = &el_view.subviews[slot];
                        let (_, list_tr) = sub_tr.child_area_and_transform(sub_view, 0);
                        items = if slot == 0 {
                            &st.first_items
                        } else {
                            &st.second_items
                        };
                        view = &sub_view.subviews[0];
                        tr = list_tr;
                        flow = flow_for_view(view, flow);
                    }
                    _ => return None,
                }
            }
            _ => return None,
        }
    }
    Some((items, view, tr, flow))
}

/// Item areas for an arbitrary editing scope using a cached root `MDCView`.
pub fn item_areas_for_scope_with_view(
    text: &HieroglyphicText,
    scope_path: &[usize],
    root_view: &MDCView,
    standard_sign_height: f64,
    cadrat_height: f64,
) -> Vec<Area> {
    let base_flow = TextFlow::default();
    let Some((items, view, tr, _)) = resolve_scope_view(
        text,
        scope_path,
        root_view,
        standard_sign_height,
        cadrat_height,
        base_flow,
    ) else {
        return Vec::new();
    };
    scope_items_areas_and_views(items, view, tr)
        .into_iter()
        .map(|(a, _)| a)
        .collect()
}

/// Item areas for an arbitrary editing scope (top-level or nested Zone/Cartouche).
pub fn item_areas_for_scope(
    text: &HieroglyphicText,
    scope_path: &[usize],
    laid_out: &LaidOutText<'_>,
    cadrat_height: f64,
) -> Vec<Area> {
    item_areas_for_scope_with_view(
        text,
        scope_path,
        &laid_out.view,
        laid_out.style.geometry.standard_sign_height,
        cadrat_height,
    )
}

fn is_comment_item(item: &TopItem) -> bool {
    matches!(item, TopItem::AlphabeticText(t) if t.script.as_deref() == Some("+"))
}

fn is_non_layout_item(item: &TopItem, area: Area) -> bool {
    matches!(item, TopItem::Other)
        || is_comment_item(item)
        || (area.width <= 0.0 && area.height <= 0.0)
}

fn is_non_highlight_item(item: &TopItem, area: Area) -> bool {
    item.is_break()
        || matches!(item, TopItem::Tab(_) | TopItem::AbsoluteTab(_) | TopItem::Other)
        || is_comment_item(item)
        || area.width <= 0.0
        || area.height <= 0.0
}

fn same_row_or_column(a: Area, b: Area, vertical: bool) -> bool {
    if vertical {
        a.x.max(b.x) < (a.x + a.width).min(b.x + b.width)
    } else {
        a.y.max(b.y) < (a.y + a.height).min(b.y + b.height)
    }
}

fn union_area(a: Area, b: Area) -> Area {
    let x1 = a.x.min(b.x);
    let y1 = a.y.min(b.y);
    let x2 = (a.x + a.width).max(b.x + b.width);
    let y2 = (a.y + a.height).max(b.y + b.height);
    Area {
        x: x1,
        y: y1,
        width: x2 - x1,
        height: y2 - y1,
    }
}

/// Selection highlight boxes for the active session scope using a cached root `MDCView`.
pub fn selection_boxes_for_view(
    session: &EditorSession,
    root_view: &MDCView,
    standard_sign_height: f64,
    cadrat_height: f64,
) -> Vec<Area> {
    let (scope_path, start, end) = session.effective_scope_selection();
    if end <= start {
        return Vec::new();
    }
    let base_flow = TextFlow {
        vertical: session.is_vertical(),
        right_to_left: session.is_right_to_left(),
    };
    let Some((items, scope_view, scope_tr, scope_flow)) = resolve_scope_view(
        session.text(),
        &scope_path,
        root_view,
        standard_sign_height,
        cadrat_height,
        base_flow,
    ) else {
        return Vec::new();
    };
    if start >= items.len() {
        return Vec::new();
    }
    let entries = scope_items_areas_and_views(items, scope_view, scope_tr);
    let last = end.min(items.len()).min(entries.len());
    let mut result = Vec::new();
    let mut current: Option<Area> = None;
    for i in start..last {
        let area = entries[i].0;
        if is_non_highlight_item(&items[i], area) {
            continue;
        }
        match current {
            Some(acc) if same_row_or_column(acc, area, scope_flow.vertical) => {
                current = Some(union_area(acc, area));
            }
            Some(acc) => {
                result.push(acc);
                current = Some(area);
            }
            None => current = Some(area),
        }
    }
    if let Some(acc) = current {
        result.push(acc);
    }
    result
}

/// Selection highlight boxes for the active session scope.
pub fn selection_boxes_for_session(
    session: &EditorSession,
    laid_out: &LaidOutText<'_>,
    cadrat_height: f64,
) -> Vec<Area> {
    selection_boxes_for_view(
        session,
        &laid_out.view,
        laid_out.style.geometry.standard_sign_height,
        cadrat_height,
    )
}

/// The cursor position (a number of top items) closest to a point of the picture:
/// before or after the nearest quadrat.
pub fn position_at(areas: &[Area], x: f64, y: f64, flow: TextFlow) -> usize {
    if areas.is_empty() {
        return 0;
    }
    let mut best = 0usize;
    let mut best_distance = f64::INFINITY;
    for (i, a) in areas.iter().enumerate() {
        let dx = (a.x - x).max(0.0).max(x - (a.x + a.width));
        let dy = (a.y - y).max(0.0).max(y - (a.y + a.height));
        // Being on the right line matters more than being near the quadrat.
        let distance = if flow.vertical {
            dx * 4.0 + dy
        } else {
            dy * 4.0 + dx
        };
        if distance < best_distance {
            best_distance = distance;
            best = i;
        }
    }
    let a = areas[best];
    let after = if flow.vertical {
        y > a.y + a.height / 2.0
    } else if flow.right_to_left {
        x < a.x + a.width / 2.0
    } else {
        x > a.x + a.width / 2.0
    };
    if after {
        best + 1
    } else {
        best
    }
}

fn point_in_area(a: Area, x: f64, y: f64) -> bool {
    x >= a.x && x <= a.x + a.width && y >= a.y && y <= a.y + a.height
}

/// Returns whether `(x, y)` in CSS pixels falls inside any area in `areas`.
pub fn point_in_areas(areas: &[Area], x: f64, y: f64) -> bool {
    areas.iter().any(|&area| point_in_area(area, x, y))
}

/// Returns whether `(x, y)` in CSS pixels falls inside the active selection using a cached root `MDCView`.
pub fn point_in_selection_for_view(
    session: &EditorSession,
    root_view: &MDCView,
    standard_sign_height: f64,
    cadrat_height: f64,
    x: f64,
    y: f64,
) -> bool {
    let boxes = selection_boxes_for_view(session, root_view, standard_sign_height, cadrat_height);
    point_in_areas(&boxes, x, y)
}

fn point_to_area_dist_sq(a: Area, x: f64, y: f64) -> f64 {
    let cx = x.clamp(a.x, a.x + a.width);
    let cy = y.clamp(a.y, a.y + a.height);
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy
}

fn is_alphabetic_rtl(t: &crate::model::AlphabeticText) -> bool {
    let chars = alphabetic_chars_from_mdc(t.script.as_deref().unwrap_or("l"), &t.text, t.state);
    let pieces: Vec<String> = chars
        .iter()
        .filter_map(|c| char::from_u32(c.code_point).map(|ch| ch.to_string()))
        .collect();
    is_run_right_to_left(&pieces)
}

fn column_gap(
    items: &[TopItem],
    areas: &[Area],
    x: f64,
    y: f64,
    small_skip_px: f64,
) -> Option<usize> {
    let count = items.len().min(areas.len());
    let mut start = 0usize;
    while start < count {
        let mut end = start;
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut has_visible = false;
        while end < count && !items[end].is_break() {
            if !is_non_layout_item(&items[end], areas[end]) {
                let b = areas[end];
                min_x = min_x.min(b.x);
                max_x = max_x.max(b.x + b.width + small_skip_px);
                has_visible = true;
            }
            end += 1;
        }
        if has_visible && x >= min_x && x < max_x {
            for j in start..end {
                if !is_non_layout_item(&items[j], areas[j]) && areas[j].y > y {
                    return Some(j);
                }
            }
            return Some(end);
        }
        start = end + 1;
    }
    None
}

fn gap_nearest(items: &[TopItem], areas: &[Area], x: f64, y: f64, flow: TextFlow) -> usize {
    let mut gap = 0usize;
    for (i, a) in areas.iter().enumerate() {
        if items.get(i).is_some_and(|it| is_non_layout_item(it, *a)) {
            continue;
        }
        let cx = a.x + a.width / 2.0;
        let cy = a.y + a.height / 2.0;
        let before = if flow.vertical {
            cy < y
        } else if !flow.right_to_left {
            cx < x
        } else {
            cx > x
        };
        if before {
            gap = i + 1;
        }
    }
    gap
}

fn gap_on_item(item: &TopItem, area: Area, i: usize, x: f64, y: f64, flow: TextFlow) -> usize {
    let (horizontal, left_to_right) = match item {
        TopItem::AlphabeticText(t) if t.script.as_deref() != Some("+") => {
            (true, !is_alphabetic_rtl(t))
        }
        _ => (!flow.vertical, !flow.right_to_left),
    };
    if horizontal {
        let first_half = x < area.x + area.width / 2.0;
        if first_half == left_to_right {
            i
        } else {
            i + 1
        }
    } else if y < area.y + area.height / 2.0 {
        i
    } else {
        i + 1
    }
}

fn position_at_in_scope(
    text: &HieroglyphicText,
    items: &[TopItem],
    scope_prefix: &[usize],
    view: &MDCView,
    tr: ViewTransform,
    x: f64,
    y: f64,
    flow: TextFlow,
    root_view: &MDCView,
    standard_sign_height: f64,
    cadrat_height: f64,
    origin: f64,
    inner_cursor: bool,
) -> Vec<usize> {
    if items.is_empty() {
        let mut p = scope_prefix.to_vec();
        p.push(0);
        return p;
    }
    let nested = !scope_prefix.is_empty()
        && !matches!(
            view.model,
            ViewModel::HieroglyphicText | ViewModel::ZoneContent(_)
        );
    let unit_px = tr.sx * view.x_scale * (standard_sign_height / 18.0);
    let unit_py = tr.sy * view.y_scale * (standard_sign_height / 18.0);
    let small_skip_px = 2.0 * unit_px;
    let small_skip_py = 2.0 * unit_py;
    let max_cadrat_width_px = 22.0 * unit_px;

    let entries = scope_items_areas_and_views(items, view, tr);
    let areas: Vec<Area> = entries.iter().map(|(a, _)| *a).collect();
    let in_column = if !nested && flow.vertical {
        column_gap(items, &areas, x, y, small_skip_px)
    } else {
        None
    };

    for i in 0..items.len() {
        let a = areas[i];
        let item = &items[i];
        if !item.is_break()
            && !is_non_layout_item(item, a)
            && x >= a.x
            && y >= a.y
            && x < a.x + a.width + small_skip_px
            && y < a.y + a.height + small_skip_py
        {
            if let Some((_, Some((item_view, item_tr)))) = entries.get(i) {
                match item {
                    TopItem::Zone(z) => {
                        if let Some((zc_view, zc_tr)) =
                            unwrap_to_cartouche_content_view(item, item_view, *item_tr)
                        {
                            let inner_area = zc_tr.container_area(zc_view);
                            if point_in_area(inner_area, x, y) {
                                let mut next_prefix = scope_prefix.to_vec();
                                next_prefix.push(i);
                                next_prefix.push(0);
                                let z_flow = flow_for_view(zc_view, flow);
                                return position_at_in_scope(
                                    text,
                                    &z.content.items,
                                    &next_prefix,
                                    zc_view,
                                    zc_tr,
                                    x,
                                    y,
                                    z_flow,
                                    root_view,
                                    standard_sign_height,
                                    cadrat_height,
                                    origin,
                                    inner_cursor,
                                );
                            }
                        }
                    }
                    TopItem::Cartouche(c) => {
                        if let Some((list_view, list_tr)) =
                            unwrap_to_cartouche_content_view(item, item_view, *item_tr)
                        {
                            let inner_area = list_tr.container_area(list_view);
                            if point_in_area(inner_area, x, y) {
                                let mut next_prefix = scope_prefix.to_vec();
                                next_prefix.push(i);
                                next_prefix.push(0);
                                let c_flow = flow_for_view(list_view, flow);
                                return position_at_in_scope(
                                    text,
                                    &c.text.top_items,
                                    &next_prefix,
                                    list_view,
                                    list_tr,
                                    x,
                                    y,
                                    c_flow,
                                    root_view,
                                    standard_sign_height,
                                    cadrat_height,
                                    origin,
                                    inner_cursor,
                                );
                            }
                        }
                    }
                    TopItem::Cadrat(c) if !inner_cursor => {
                        if matches!(item_view.model, ViewModel::Cadrat { .. }) {
                            for (r, hbox_view) in item_view.subviews.iter().enumerate() {
                                let (_, hbox_tr) = item_tr.child_area_and_transform(item_view, r);
                                for (e, el_view) in hbox_view.subviews.iter().enumerate() {
                                    let el = if !c.h_boxes.is_empty() {
                                        c.h_boxes.get(r).and_then(|hb| hb.elements.get(e))
                                    } else if r == 0 {
                                        c.children.get(e)
                                    } else {
                                        None
                                    };
                                    if let Some(TopItem::Cartouche(cart)) = el {
                                        if matches!(el_view.model, ViewModel::Cartouche(_))
                                            && !el_view.subviews.is_empty()
                                        {
                                            let (_, el_tr) =
                                                hbox_tr.child_area_and_transform(hbox_view, e);
                                            let (_, list_tr) =
                                                el_tr.child_area_and_transform(el_view, 0);
                                            let list_view = &el_view.subviews[0];
                                            if point_in_area(list_tr.container_area(list_view), x, y)
                                            {
                                                let mut next_prefix = scope_prefix.to_vec();
                                                next_prefix.extend_from_slice(&[i, r, e, 0]);
                                                let c_flow = flow_for_view(list_view, flow);
                                                return position_at_in_scope(
                                                    text,
                                                    &cart.text.top_items,
                                                    &next_prefix,
                                                    list_view,
                                                    list_tr,
                                                    x,
                                                    y,
                                                    c_flow,
                                                    root_view,
                                                    standard_sign_height,
                                                    cadrat_height,
                                                    origin,
                                                    inner_cursor,
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    other
                        if inner_cursor
                            && (matches!(other, TopItem::Cadrat(_))
                                || is_virtual_cadrat_item(other))
                            && point_in_area(a, x, y) =>
                    {
                        let mut item_prefix = scope_prefix.to_vec();
                        item_prefix.push(i);
                        let stops = collect_all_stops(text, CaretGranularity::Inner);
                        let mut best_stop: Option<Vec<usize>> = None;
                        let mut best_d = f64::INFINITY;
                        for stop in stops {
                            if stop.starts_with(&item_prefix)
                                || (stop == item_prefix)
                                || (stop.len() == scope_prefix.len() + 1
                                    && stop.starts_with(scope_prefix)
                                    && (stop[scope_prefix.len()] == i
                                        || stop[scope_prefix.len()] == i + 1))
                            {
                                let c_area = caret_area_for_path_with_view(
                                    text,
                                    &stop,
                                    root_view,
                                    standard_sign_height,
                                    flow,
                                    cadrat_height,
                                    origin,
                                );
                                let d = point_to_area_dist_sq(c_area, x, y);
                                if d < best_d {
                                    best_d = d;
                                    best_stop = Some(stop);
                                }
                            }
                        }
                        if let Some(stop) = best_stop {
                            return stop;
                        }
                    }
                    _ => {}
                }
            }
            let mut out = scope_prefix.to_vec();
            out.push(gap_on_item(item, a, i, x, y, flow));
            return out;
        } else if !nested && in_column.is_none() {
            if item.is_break() {
                if !flow.vertical
                    && matches!(item, TopItem::LineBreak(_))
                    && a.height > 0.0
                    && y >= a.y
                    && y < a.y + a.height + small_skip_py
                    && ((!flow.right_to_left && x >= a.x) || (flow.right_to_left && x <= a.x))
                {
                    let mut out = scope_prefix.to_vec();
                    out.push(i);
                    return out;
                }
            } else if !is_non_layout_item(item, a) {
                if !flow.vertical {
                    if a.y > y {
                        let pos = if i > 0 && items[i - 1].is_break() {
                            i - 1
                        } else {
                            i
                        };
                        let mut out = scope_prefix.to_vec();
                        out.push(pos);
                        return out;
                    }
                    if y >= a.y
                        && y < a.y + a.height + small_skip_py
                        && ((!flow.right_to_left && x < a.x)
                            || (flow.right_to_left && x >= a.x + a.width + small_skip_px))
                    {
                        let mut out = scope_prefix.to_vec();
                        out.push(i);
                        return out;
                    }
                } else if !flow.right_to_left {
                    if a.x > x {
                        let mut out = scope_prefix.to_vec();
                        out.push(i);
                        return out;
                    }
                } else if a.x + max_cadrat_width_px < x {
                    let mut out = scope_prefix.to_vec();
                    out.push(i);
                    return out;
                }
            }
        }
    }

    let pos = if let Some(c) = in_column {
        c
    } else if nested {
        gap_nearest(items, &areas, x, y, flow)
    } else {
        items.len()
    };
    let mut out = scope_prefix.to_vec();
    out.push(pos);
    out
}

/// Resolves a click `(x, y)` in CSS pixels into a hierarchical cursor path using a cached root `MDCView`.
pub fn position_at_for_view(
    text: &HieroglyphicText,
    root_view: &MDCView,
    standard_sign_height: f64,
    x: f64,
    y: f64,
    flow: TextFlow,
    cadrat_height: f64,
    origin: f64,
    inner_cursor: bool,
) -> Vec<usize> {
    let scale = cadrat_height / standard_sign_height;
    let tr = ViewTransform {
        ox: 0.0,
        oy: 0.0,
        sx: scale,
        sy: scale,
    };
    let root_flow = flow_for_view(root_view, flow);
    position_at_in_scope(
        text,
        &text.top_items,
        &[],
        root_view,
        tr,
        x,
        y,
        root_flow,
        root_view,
        standard_sign_height,
        cadrat_height,
        origin,
        inner_cursor,
    )
}

/// Resolves a click `(x, y)` in CSS pixels into a hierarchical cursor path.
pub fn position_at_for_text(
    text: &HieroglyphicText,
    laid_out: &LaidOutText<'_>,
    x: f64,
    y: f64,
    flow: TextFlow,
    cadrat_height: f64,
    origin: f64,
    inner_cursor: bool,
) -> Vec<usize> {
    position_at_for_view(
        text,
        &laid_out.view,
        laid_out.style.geometry.standard_sign_height,
        x,
        y,
        flow,
        cadrat_height,
        origin,
        inner_cursor,
    )
}

/// The area of the cursor when it stands after `caret` top items.
///
/// `cadrat_height` is the height of a quadrat in pixels; `origin` is where the text
/// starts (the margin) in pixels, used when the text is empty.
pub fn caret_area(
    areas: &[Area],
    caret: usize,
    flow: TextFlow,
    cadrat_height: f64,
    origin: f64,
) -> Area {
    let size = cadrat_height;
    let thickness = CARET_THICKNESS;
    let next = areas.get(caret).copied();
    let last = caret.checked_sub(1).and_then(|idx| areas.get(idx).copied());
    let Some(a) = next.or(last) else {
        return if flow.vertical {
            Area {
                x: origin,
                y: origin,
                width: size,
                height: thickness,
            }
        } else {
            Area {
                x: origin,
                y: origin,
                width: thickness,
                height: size,
            }
        };
    };

    if flow.vertical {
        return Area {
            x: a.x,
            y: if next.is_some() {
                a.y - thickness
            } else {
                a.y + a.height
            },
            width: a.width.max(size / 2.0),
            height: thickness,
        };
    }

    let start_side = next.is_some();
    // In right-to-left lines, the start of an item is its right side.
    let x = if start_side != flow.right_to_left {
        a.x - thickness
    } else {
        a.x + a.width
    };
    Area {
        x,
        y: a.y,
        width: thickness,
        height: a.height.max(size / 2.0),
    }
}

fn caret_line_to_area(line: CaretLine, min_len: f64) -> Area {
    if (line.x1 - line.x2).abs() <= 1e-6 {
        let y = line.y1.min(line.y2);
        let h = (line.y2 - line.y1).abs().max(min_len * 0.5);
        Area {
            x: line.x1 - CARET_THICKNESS / 2.0,
            y,
            width: CARET_THICKNESS,
            height: h,
        }
    } else {
        let x = line.x1.min(line.x2);
        let w = (line.x2 - line.x1).abs().max(min_len * 0.5);
        Area {
            x,
            y: line.y1 - CARET_THICKNESS / 2.0,
            width: w,
            height: CARET_THICKNESS,
        }
    }
}

fn in_gap(c: f64, min1: f64, max1: f64, min2: f64, max2: f64) -> bool {
    let eps = 1e-6;
    if max1 <= min2 + eps {
        return c >= max1 - eps && c <= min2 + eps;
    }
    if max2 <= min1 + eps {
        return c >= max2 - eps && c <= min1 + eps;
    }
    true
}

fn overlap(a1: f64, a2: f64, b1: f64, b2: f64) -> bool {
    a1.min(a2).max(b1.min(b2)) < a1.max(a2).min(b1.max(b2))
}

fn is_vertical_line(l: CaretLine) -> bool {
    (l.x1 - l.x2).abs() <= 1e-9
}

fn is_horizontal_line(l: CaretLine) -> bool {
    (l.y1 - l.y2).abs() <= 1e-9
}

fn merged_line(end: CaretLine, start: CaretLine, end_bounds: Area, start_bounds: Area) -> Option<CaretLine> {
    if is_vertical_line(end) && is_vertical_line(start) {
        if !in_gap(
            end.x1,
            end_bounds.x,
            end_bounds.x + end_bounds.width,
            start_bounds.x,
            start_bounds.x + start_bounds.width,
        ) || !in_gap(
            start.x1,
            end_bounds.x,
            end_bounds.x + end_bounds.width,
            start_bounds.x,
            start_bounds.x + start_bounds.width,
        ) {
            return None;
        }
        if !overlap(end.y1, end.y2, start.y1, start.y2) {
            return None;
        }
        let x = (end.x1 + start.x1) / 2.0;
        return Some(CaretLine {
            x1: x,
            y1: end.y1.min(start.y1),
            x2: x,
            y2: end.y2.max(start.y2),
            wide: end.wide,
        });
    }
    if is_horizontal_line(end) && is_horizontal_line(start) {
        if !in_gap(
            end.y1,
            end_bounds.y,
            end_bounds.y + end_bounds.height,
            start_bounds.y,
            start_bounds.y + start_bounds.height,
        ) || !in_gap(
            start.y1,
            end_bounds.y,
            end_bounds.y + end_bounds.height,
            start_bounds.y,
            start_bounds.y + start_bounds.height,
        ) {
            return None;
        }
        if !overlap(end.x1, end.x2, start.x1, start.x2) {
            return None;
        }
        let y = (end.y1 + start.y1) / 2.0;
        return Some(CaretLine {
            x1: end.x1.min(start.x1),
            y1: y,
            x2: end.x2.max(start.x2),
            y2: y,
            wide: end.wide,
        });
    }
    None
}

fn line_next_to_item(
    item: &TopItem,
    area: Area,
    after: bool,
    flow: TextFlow,
    max_cadrat_height_px: f64,
    max_cadrat_width_px: f64,
) -> CaretLine {
    let (horizontal_cursor, left_to_right, cursor_height) = match item {
        TopItem::AlphabeticText(t) if t.script.as_deref() != Some("+") => {
            (true, !is_alphabetic_rtl(t), area.height)
        }
        _ => (!flow.vertical, !flow.right_to_left, max_cadrat_height_px),
    };
    if horizontal_cursor {
        let x = if after == left_to_right {
            area.x + area.width
        } else {
            area.x
        };
        CaretLine {
            x1: x,
            y1: area.y,
            x2: x,
            y2: area.y + cursor_height,
            wide: true,
        }
    } else {
        let y = if after {
            area.y + area.height
        } else {
            area.y
        };
        CaretLine {
            x1: area.x,
            y1: y,
            x2: area.x + max_cadrat_width_px,
            y2: y,
            wide: true,
        }
    }
}

fn crossing_line(container: Area, vertical: bool, coordinate: f64, wide: bool) -> CaretLine {
    if vertical {
        CaretLine {
            x1: coordinate,
            y1: container.y,
            x2: coordinate,
            y2: container.y + container.height,
            wide,
        }
    } else {
        CaretLine {
            x1: container.x,
            y1: coordinate,
            x2: container.x + container.width,
            y2: coordinate,
            wide,
        }
    }
}

fn edge_line_in(
    container: Area,
    children: &[Area],
    gap: usize,
    horizontal: bool,
    left_to_right: bool,
    wide: bool,
) -> CaretLine {
    let n = children.len();
    if n == 0 {
        let coord = if horizontal {
            container.x + container.width / 2.0
        } else {
            container.y + container.height / 2.0
        };
        crossing_line(container, horizontal, coord, wide)
    } else if gap == 0 {
        let first = children[0];
        let coord = if horizontal {
            if left_to_right {
                first.x
            } else {
                first.x + first.width
            }
        } else {
            first.y
        };
        crossing_line(container, horizontal, coord, wide)
    } else {
        let last = children[n - 1];
        let coord = if horizontal {
            if left_to_right {
                last.x + last.width
            } else {
                last.x
            }
        } else {
            last.y + last.height
        };
        crossing_line(container, horizontal, coord, wide)
    }
}

fn line_between_in(container: Area, before: Area, after: Area, wide: bool) -> CaretLine {
    let before_max_x = before.x + before.width;
    let after_max_x = after.x + after.width;
    let before_max_y = before.y + before.height;
    let after_max_y = after.y + after.height;
    let apart_x = before_max_x <= after.x || after_max_x <= before.x;
    let apart_y = before_max_y <= after.y || after_max_y <= before.y;
    let vertical = if apart_x != apart_y {
        apart_x
    } else {
        let bcx = before.x + before.width / 2.0;
        let acx = after.x + after.width / 2.0;
        let bcy = before.y + before.height / 2.0;
        let acy = after.y + after.height / 2.0;
        (bcx - acx).abs() > (bcy - acy).abs()
    };
    if vertical {
        let x = if before_max_x <= after.x {
            (before_max_x + after.x) / 2.0
        } else {
            (after_max_x + before.x) / 2.0
        };
        crossing_line(container, true, x, wide)
    } else {
        let y = if before_max_y <= after.y {
            (before_max_y + after.y) / 2.0
        } else {
            (after_max_y + before.y) / 2.0
        };
        crossing_line(container, false, y, wide)
    }
}

fn edge_line_or_between(
    container: Area,
    children: &[Area],
    gap: usize,
    horizontal: bool,
    left_to_right: bool,
    wide: bool,
) -> Option<CaretLine> {
    let n = children.len();
    if gap > n {
        return None;
    }
    if gap == 0 || gap == n {
        Some(edge_line_in(
            container,
            children,
            gap,
            horizontal,
            left_to_right,
            wide,
        ))
    } else {
        Some(line_between_in(
            container,
            children[gap - 1],
            children[gap],
            wide,
        ))
    }
}

fn end_edge_in(before: Area, left_to_right: bool) -> CaretLine {
    let x = if left_to_right {
        before.x + before.width
    } else {
        before.x
    };
    CaretLine {
        x1: x,
        y1: before.y,
        x2: x,
        y2: before.y + before.height,
        wide: false,
    }
}

/// Computes the cursor line segments (`CursorLocator` semantics) for `caret_path`.
pub fn cursor_lines_for_path_with_view(
    text: &HieroglyphicText,
    caret_path: &[usize],
    root_view: &MDCView,
    standard_sign_height: f64,
    flow: TextFlow,
    cadrat_height: f64,
    origin: f64,
) -> Vec<CaretLine> {
    let scope_prefix = crate::editor::session::active_scope_prefix(text, caret_path);
    let Some((items, scope_view, scope_tr, scope_flow)) = resolve_scope_view(
        text,
        &scope_prefix,
        root_view,
        standard_sign_height,
        cadrat_height,
        flow,
    ) else {
        return Vec::new();
    };

    let entries = scope_items_areas_and_views(items, scope_view, scope_tr);
    let areas: Vec<Area> = entries.iter().map(|(a, _)| *a).collect();
    let tail = &caret_path[scope_prefix.len()..];
    let unit_px = scope_tr.sx * scope_view.x_scale * (standard_sign_height / 18.0);
    let unit_py = scope_tr.sy * scope_view.y_scale * (standard_sign_height / 18.0);
    let max_cadrat_height_px = 18.0 * unit_py;
    let max_cadrat_width_px = 22.0 * unit_px;

    if tail.len() <= 1 {
        let gap = tail.first().copied().unwrap_or(0);
        if gap > items.len() {
            return Vec::new();
        }
        let is_text =
            scope_prefix.is_empty() || matches!(scope_view.model, ViewModel::ZoneContent(_));
        if !is_text {
            let box_area = scope_tr.container_area(scope_view);
            let visible: Vec<Area> = items
                .iter()
                .zip(areas.iter())
                .filter_map(|(it, a)| (!is_non_layout_item(it, *a)).then_some(*a))
                .collect();
            let vgap = items[..gap]
                .iter()
                .zip(areas[..gap].iter())
                .filter(|(it, a)| !is_non_layout_item(it, **a))
                .count();
            return edge_line_or_between(
                box_area,
                &visible,
                vgap,
                !scope_flow.vertical,
                !scope_flow.right_to_left,
                false,
            )
            .into_iter()
            .collect();
        }

        if items.is_empty() {
            if scope_prefix.is_empty() {
                return vec![if scope_flow.vertical {
                    CaretLine {
                        x1: origin,
                        y1: origin,
                        x2: origin + max_cadrat_width_px.max(cadrat_height),
                        y2: origin,
                        wide: true,
                    }
                } else {
                    CaretLine {
                        x1: origin,
                        y1: origin,
                        x2: origin,
                        y2: origin + max_cadrat_height_px.max(cadrat_height),
                        wide: true,
                    }
                }];
            }
            let box_area = scope_tr.container_area(scope_view);
            return vec![if scope_flow.vertical {
                CaretLine {
                    x1: box_area.x,
                    y1: box_area.y + box_area.height / 2.0,
                    x2: box_area.x + box_area.width.max(cadrat_height * 0.5),
                    y2: box_area.y + box_area.height / 2.0,
                    wide: true,
                }
            } else {
                CaretLine {
                    x1: box_area.x + box_area.width / 2.0,
                    y1: box_area.y,
                    x2: box_area.x + box_area.width / 2.0,
                    y2: box_area.y + box_area.height.max(cadrat_height * 0.7),
                    wide: true,
                }
            }];
        }

        let before_is_break = gap > 0 && items[gap - 1].is_break();
        let after_is_break = gap < items.len() && items[gap].is_break();

        let before_idx = if before_is_break {
            None
        } else {
            let mut k = gap;
            let mut found = None;
            while k > 0 {
                k -= 1;
                if items[k].is_break() {
                    break;
                }
                if !is_non_layout_item(&items[k], areas[k]) {
                    found = Some(k);
                    break;
                }
            }
            found
        };

        let after_idx = if after_is_break {
            None
        } else {
            let mut k = gap;
            let mut found = None;
            while k < items.len() && !items[k].is_break() {
                if !is_non_layout_item(&items[k], areas[k]) {
                    found = Some(k);
                    break;
                }
                k += 1;
            }
            found
        };

        match (before_idx, after_idx) {
            (Some(b), Some(a)) => {
                let end_line = line_next_to_item(
                    &items[b],
                    areas[b],
                    true,
                    scope_flow,
                    max_cadrat_height_px,
                    max_cadrat_width_px,
                );
                let start_line = line_next_to_item(
                    &items[a],
                    areas[a],
                    false,
                    scope_flow,
                    max_cadrat_height_px,
                    max_cadrat_width_px,
                );
                if let Some(m) = merged_line(end_line, start_line, areas[b], areas[a]) {
                    vec![m]
                } else {
                    vec![end_line, start_line]
                }
            }
            (Some(b), None) => vec![line_next_to_item(
                &items[b],
                areas[b],
                true,
                scope_flow,
                max_cadrat_height_px,
                max_cadrat_width_px,
            )],
            (None, Some(a)) => vec![line_next_to_item(
                &items[a],
                areas[a],
                false,
                scope_flow,
                max_cadrat_height_px,
                max_cadrat_width_px,
            )],
            (None, None) => {
                if after_is_break && (areas[gap].width > 0.0 || areas[gap].height > 0.0) {
                    vec![line_next_to_item(
                        &items[gap],
                        areas[gap],
                        false,
                        scope_flow,
                        max_cadrat_height_px,
                        max_cadrat_width_px,
                    )]
                } else {
                    Vec::new()
                }
            }
        }
    } else {
        let q_idx = tail[0];
        let Some((q_area, Some((q_view, q_tr)))) = entries.get(q_idx) else {
            return Vec::new();
        };
        if !matches!(q_view.model, ViewModel::Cadrat { .. }) {
            return Vec::new();
        }
        let rest = &tail[1..];
        let row_areas: Vec<Area> = (0..q_view.subviews.len())
            .map(|i| q_tr.child_area_and_transform(q_view, i).0)
            .collect();

        if rest.len() == 1 {
            return edge_line_or_between(
                *q_area,
                &row_areas,
                rest[0],
                false,
                q_view.direction == TextDirection::LeftToRight,
                false,
            )
            .into_iter()
            .collect();
        }

        let r_idx = rest[0];
        let Some(hbox_view) = q_view.subviews.get(r_idx) else {
            return Vec::new();
        };
        let (hbox_area, hbox_tr) = q_tr.child_area_and_transform(q_view, r_idx);
        let el_areas: Vec<Area> = (0..hbox_view.subviews.len())
            .map(|i| hbox_tr.child_area_and_transform(hbox_view, i).0)
            .collect();

        if rest.len() == 2 {
            return edge_line_or_between(
                hbox_area,
                &el_areas,
                rest[1],
                true,
                hbox_view.direction == TextDirection::LeftToRight,
                false,
            )
            .into_iter()
            .collect();
        }

        if rest.len() == 3 {
            let e_idx = rest[1];
            let g_idx = rest[2];
            let Some(el_view) = hbox_view.subviews.get(e_idx) else {
                return Vec::new();
            };
            let (el_area, el_tr) = hbox_tr.child_area_and_transform(hbox_view, e_idx);
            let child_areas: Vec<Area> = (0..el_view.subviews.len())
                .map(|i| el_tr.child_area_and_transform(el_view, i).0)
                .collect();
            if g_idx == 0 || g_idx >= child_areas.len() {
                return Vec::new();
            }
            return match el_view.model {
                ViewModel::AbsoluteGroup(_) => vec![end_edge_in(
                    child_areas[g_idx - 1],
                    el_view.direction == TextDirection::LeftToRight,
                )],
                ViewModel::Ligature
                | ViewModel::Overwrite
                | ViewModel::ComplexLigature { .. } => {
                    vec![line_between_in(
                        el_area,
                        child_areas[g_idx - 1],
                        child_areas[g_idx],
                        false,
                    )]
                }
                _ => Vec::new(),
            };
        }
        Vec::new()
    }
}

/// Computes the cursor line segments (`CursorLocator` semantics) for `caret_path`.
pub fn cursor_lines_for_path(
    text: &HieroglyphicText,
    caret_path: &[usize],
    laid_out: &LaidOutText<'_>,
    flow: TextFlow,
    cadrat_height: f64,
    origin: f64,
) -> Vec<CaretLine> {
    cursor_lines_for_path_with_view(
        text,
        caret_path,
        &laid_out.view,
        laid_out.style.geometry.standard_sign_height,
        flow,
        cadrat_height,
        origin,
    )
}

/// Computes the cursor rectangle for a hierarchical `caret_path` using a cached root `MDCView`.
pub fn caret_area_for_path_with_view(
    text: &HieroglyphicText,
    caret_path: &[usize],
    root_view: &MDCView,
    standard_sign_height: f64,
    flow: TextFlow,
    cadrat_height: f64,
    origin: f64,
) -> Area {
    let lines = cursor_lines_for_path_with_view(
        text,
        caret_path,
        root_view,
        standard_sign_height,
        flow,
        cadrat_height,
        origin,
    );
    if let Some(&line) = lines.last() {
        let min_len = if line.wide { cadrat_height } else { 0.0 };
        return caret_line_to_area(line, min_len);
    }

    // Trailing-break UI fallback so pressing Enter/Shift+Enter moves the visible caret
    // onto the empty new line/column instead of disappearing.
    let scope_prefix = crate::editor::session::active_scope_prefix(text, caret_path);
    if let Some((items, scope_view, scope_tr, scope_flow)) = resolve_scope_view(
        text,
        &scope_prefix,
        root_view,
        standard_sign_height,
        cadrat_height,
        flow,
    ) {
        let tail = &caret_path[scope_prefix.len()..];
        let entries = scope_items_areas_and_views(items, scope_view, scope_tr);
        let areas: Vec<Area> = entries.iter().map(|(a, _)| *a).collect();
        let unit_px = scope_tr.sx * scope_view.x_scale * (standard_sign_height / 18.0);
        let unit_py = scope_tr.sy * scope_view.y_scale * (standard_sign_height / 18.0);
        let line_skip_px = 6.0 * unit_py;
        let column_skip_px = 10.0 * unit_px;
        let max_cadrat_width_px = 22.0 * unit_px;

        if tail.len() <= 1 {
            let gap = tail.first().copied().unwrap_or(0);
            if gap > 0 && gap <= items.len() && items[gap - 1].is_break() {
                let scope_area = scope_tr.container_area(scope_view);
                let ref_area = (0..gap)
                    .rev()
                    .find(|&k| !is_non_layout_item(&items[k], areas[k]))
                    .map(|k| areas[k])
                    .unwrap_or(Area {
                        x: origin,
                        y: origin,
                        width: max_cadrat_width_px,
                        height: cadrat_height,
                    });
                return if scope_flow.vertical {
                    let y = if scope_prefix.is_empty() {
                        origin
                    } else {
                        scope_area.y
                    };
                    let x = if scope_flow.right_to_left {
                        (ref_area.x - column_skip_px - max_cadrat_width_px).max(0.0)
                    } else {
                        ref_area.x + max_cadrat_width_px + column_skip_px
                    };
                    Area {
                        x,
                        y: y - CARET_THICKNESS / 2.0,
                        width: max_cadrat_width_px,
                        height: CARET_THICKNESS,
                    }
                } else {
                    let y = ref_area.y + ref_area.height.max(cadrat_height) + line_skip_px;
                    let x = if scope_flow.right_to_left {
                        let start_off = if scope_prefix.is_empty() { origin } else { 0.0 };
                        (scope_area.x + scope_area.width - start_off).max(scope_area.x)
                    } else if scope_prefix.is_empty() {
                        origin
                    } else {
                        scope_area.x
                    };
                    Area {
                        x: x - CARET_THICKNESS / 2.0,
                        y,
                        width: CARET_THICKNESS,
                        height: cadrat_height,
                    }
                };
            }
            return caret_area(&areas, gap, scope_flow, cadrat_height, origin);
        }
        return caret_area(
            &areas,
            tail.first().copied().unwrap_or(0),
            scope_flow,
            cadrat_height,
            origin,
        );
    }

    let scale = cadrat_height / standard_sign_height;
    let tr = ViewTransform {
        ox: 0.0,
        oy: 0.0,
        sx: scale,
        sy: scale,
    };
    let areas: Vec<Area> = scope_items_areas_and_views(&text.top_items, root_view, tr)
        .into_iter()
        .map(|(a, _)| a)
        .collect();
    let fallback_caret = caret_path.first().copied().unwrap_or(0);
    caret_area(&areas, fallback_caret, flow, cadrat_height, origin)
}

/// Computes the cursor rectangle for a hierarchical `caret_path`.
pub fn caret_area_for_path(
    text: &HieroglyphicText,
    caret_path: &[usize],
    laid_out: &LaidOutText<'_>,
    flow: TextFlow,
    cadrat_height: f64,
    origin: f64,
) -> Area {
    caret_area_for_path_with_view(
        text,
        caret_path,
        &laid_out.view,
        laid_out.style.geometry.standard_sign_height,
        flow,
        cadrat_height,
        origin,
    )
}

/// Computes all cursor rectangles for `caret_path` (`CursorShape.lines()` in CSS pixels),
/// preserving multiple boxes for bidi or soft-wrap boundaries.
pub fn caret_boxes_for_path_with_view(
    text: &HieroglyphicText,
    caret_path: &[usize],
    root_view: &MDCView,
    standard_sign_height: f64,
    flow: TextFlow,
    cadrat_height: f64,
    origin: f64,
) -> Vec<Area> {
    let lines = cursor_lines_for_path_with_view(
        text,
        caret_path,
        root_view,
        standard_sign_height,
        flow,
        cadrat_height,
        origin,
    );
    if !lines.is_empty() {
        return lines
            .into_iter()
            .map(|line| {
                let min_len = if line.wide { cadrat_height } else { 0.0 };
                caret_line_to_area(line, min_len)
            })
            .collect();
    }
    vec![caret_area_for_path_with_view(
        text,
        caret_path,
        root_view,
        standard_sign_height,
        flow,
        cadrat_height,
        origin,
    )]
}

/// Computes all cursor rectangles for `caret_path`.
pub fn caret_boxes_for_path(
    text: &HieroglyphicText,
    caret_path: &[usize],
    laid_out: &LaidOutText<'_>,
    flow: TextFlow,
    cadrat_height: f64,
    origin: f64,
) -> Vec<Area> {
    caret_boxes_for_path_with_view(
        text,
        caret_path,
        &laid_out.view,
        laid_out.style.geometry.standard_sign_height,
        flow,
        cadrat_height,
        origin,
    )
}

/// Returns a rectangle around a top-level view gap (`TextGeometry.areaAround`),
/// spanning the gap between subviews `index - 1` and `index` in CSS pixels.
pub fn area_around_for_view(
    root_view: &MDCView,
    style: &JSeshStyle,
    index: usize,
    cadrat_height: f64,
) -> Area {
    let g = &style.geometry;
    let scale = cadrat_height / g.standard_sign_height;
    let n = root_view.subviews.len();
    let mut result = Rect::new(0.0, 0.0, g.small_skip, g.max_cadrat_height);

    if n != 0 {
        let previous_rect = if index > 0 && index - 1 < n {
            let prev = &root_view.subviews[index - 1];
            Rect::new(prev.position.x + prev.width, prev.position.y, 1.0, prev.height)
        } else {
            Rect::new(0.0, 0.0, g.small_skip, g.max_cadrat_height)
        };
        let next_rect = if index < n {
            let next = &root_view.subviews[index];
            Rect::new(next.position.x, next.position.y, 1.0, next.height)
        } else {
            Rect::new(
                0.0,
                root_view.height - g.max_cadrat_height,
                g.small_skip,
                g.max_cadrat_height,
            )
        };
        let previous_is_break = index == 0
            || root_view
                .subviews
                .get(index - 1)
                .is_none_or(|v| matches!(v.model, ViewModel::LineBreak(_) | ViewModel::PageBreak(_)));
        let next_is_break = index >= n
            || root_view
                .subviews
                .get(index)
                .is_none_or(|v| matches!(v.model, ViewModel::LineBreak(_) | ViewModel::PageBreak(_)));
        let wrapped = !previous_is_break
            && !next_is_break
            && style.options.text_orientation == TextOrientation::Horizontal
            && next_rect.min_y() >= previous_rect.max_y();

        result = if previous_is_break || wrapped {
            next_rect
        } else if next_is_break {
            previous_rect
        } else {
            previous_rect.union(next_rect)
        };
    }

    scaled_bounds(
        root_view.layout_to_drawing(result),
        root_view.x_scale,
        root_view.y_scale,
        scale,
    )
}

/// Returns a rectangle around a top-level view gap (`TextGeometry.areaAround`).
pub fn area_around_for_text(
    laid_out: &LaidOutText<'_>,
    index: usize,
    cadrat_height: f64,
) -> Area {
    area_around_for_view(&laid_out.view, &laid_out.style, index, cadrat_height)
}

#[cfg(test)]
mod hierarchical_geometry_tests {
    use super::*;
    use crate::editor::session::EditorSession;
    use crate::render::style::JSeshStyle;
    use crate::render::text::ApproximateTextMeasurer;
    use crate::render::{default_glyph_provider, lay_out_model};

    #[test]
    fn caret_inside_cartouche_and_inner_rows() {
        let mut s = EditorSession::new();
        assert!(s.set_mdc("<-A1-B1->", false));
        s.move_caret_path(vec![0, 0, 1], false);
        let glyphs = default_glyph_provider();
        let measurer = ApproximateTextMeasurer;
        let laid_out = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let flow = TextFlow::default();
        let outer = caret_area_for_path(s.text(), &[0], &laid_out, flow, 36.0, 10.0);
        let inside = caret_area_for_path(s.text(), &[0, 0, 1], &laid_out, flow, 36.0, 10.0);
        assert!(inside.x > outer.x);
        assert_eq!(inside.width, CARET_THICKNESS);

        // Inner row gap returns horizontal bar (width > height)
        assert!(s.set_mdc("p:t", false));
        let laid_pt = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let row_gap = caret_area_for_path(s.text(), &[0, 1], &laid_pt, flow, 36.0, 10.0);
        assert!(row_gap.width > row_gap.height);
        assert_eq!(row_gap.height, CARET_THICKNESS);
    }

    #[test]
    fn point_in_selection_detects_top_level_and_zone_selections() {
        let glyphs = default_glyph_provider();
        let measurer = ApproximateTextMeasurer;

        let mut s = EditorSession::new();
        assert!(s.set_mdc("A1-G17-N35-D21", false));
        let laid_out = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let std_h = laid_out.style.geometry.standard_sign_height;
        let cadrat_h = 36.0;
        let areas = item_areas_for_scope_with_view(s.text(), &[], &laid_out.view, std_h, cadrat_h);

        s.move_caret(0, false);
        s.move_caret(4, true);
        let mid_g17 = (
            areas[1].x + areas[1].width / 2.0,
            areas[1].y + areas[1].height / 2.0,
        );
        assert!(point_in_selection_for_view(
            &s,
            &laid_out.view,
            std_h,
            cadrat_h,
            mid_g17.0,
            mid_g17.1
        ));
        assert!(!point_in_selection_for_view(
            &s,
            &laid_out.view,
            std_h,
            cadrat_h,
            5000.0,
            5000.0
        ));

        let mut zoned = EditorSession::new();
        assert!(zoned.set_mdc("A1-%zone(B1-B2-B3)-A2", false));
        let laid_z = lay_out_model(zoned.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let std_z = laid_z.style.geometry.standard_sign_height;
        let zone_areas =
            item_areas_for_scope_with_view(zoned.text(), &[1, 0], &laid_z.view, std_z, cadrat_h);
        let top_areas =
            item_areas_for_scope_with_view(zoned.text(), &[], &laid_z.view, std_z, cadrat_h);

        zoned.select_range_in_scope(&[1, 0], 0, 3);
        assert!(point_in_selection_for_view(
            &zoned,
            &laid_z.view,
            std_z,
            cadrat_h,
            zone_areas[1].x + zone_areas[1].width / 2.0,
            zone_areas[1].y + zone_areas[1].height / 2.0,
        ));
        assert!(!point_in_selection_for_view(
            &zoned,
            &laid_z.view,
            std_z,
            cadrat_h,
            top_areas[0].x + top_areas[0].width / 2.0,
            top_areas[0].y + top_areas[0].height / 2.0,
        ));
    }

    #[test]
    fn position_locator_parity_lines_wrap_columns_cartouches_and_subcadrats() {
        let glyphs = default_glyph_provider();
        let measurer = ApproximateTextMeasurer;
        let cadrat_h = 36.0;
        let origin = 12.0;

        // 1. Line break: clicking past the end of line 1 goes BEFORE the break.
        let mut s = EditorSession::new();
        assert!(s.set_mdc("A1-N5-!-D21", false));
        let laid = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let std_h = laid.style.geometry.standard_sign_height;
        let areas = item_areas_for_scope_with_view(s.text(), &[], &laid.view, std_h, cadrat_h);
        let flow = TextFlow::default();
        assert_eq!(
            position_at_for_text(
                s.text(),
                &laid,
                areas[1].x + 1000.0,
                areas[1].y + areas[1].height / 2.0,
                flow,
                cadrat_h,
                origin,
                false,
            ),
            vec![2]
        );
        // Clicking in the left margin of line 2 lands at index 3 (after '!').
        assert_eq!(
            position_at_for_text(
                s.text(),
                &laid,
                1.0,
                areas[3].y + areas[3].height / 2.0,
                flow,
                cadrat_h,
                origin,
                false,
            ),
            vec![3]
        );

        // 2. Soft-wrapped line: clicking past the end of row 1 lands after its last sign.
        assert!(s.set_mdc("A1-A1", false));
        let probe = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let mut wrap_style = JSeshStyle::default();
        wrap_style.geometry.wrap_width = probe.view.width + 1.0;
        assert!(s.set_mdc("A1-A1-A1-A1", false));
        let wrapped = lay_out_model(s.text(), wrap_style, glyphs, &measurer).unwrap();
        let w_areas = item_areas_for_scope_with_view(
            s.text(),
            &[],
            &wrapped.view,
            wrapped.style.geometry.standard_sign_height,
            cadrat_h,
        );
        assert!(w_areas[2].y > w_areas[1].y);
        assert_eq!(
            position_at_for_text(
                s.text(),
                &wrapped,
                w_areas[1].x + 1000.0,
                w_areas[1].y + w_areas[1].height / 2.0,
                flow,
                cadrat_h,
                origin,
                false,
            ),
            vec![2]
        );

        // 3. Columns: clicking between items in a column resolves via column_gap,
        // and clicking in the vertical gap between two columns resolves column boundary.
        let mut col_style = JSeshStyle::default();
        col_style.options.text_orientation = TextOrientation::Vertical;
        assert!(s.set_mdc("A1-N5-!-D21", false));
        let laid_col = lay_out_model(s.text(), col_style, glyphs, &measurer).unwrap();
        let col_std = laid_col.style.geometry.standard_sign_height;
        let col_areas = item_areas_for_scope_with_view(s.text(), &[], &laid_col.view, col_std, cadrat_h);
        let col_flow = TextFlow {
            vertical: true,
            right_to_left: false,
        };
        assert_eq!(
            position_at_for_text(
                s.text(),
                &laid_col,
                col_areas[0].x + col_areas[0].width / 2.0,
                col_areas[0].y + col_areas[0].height + 0.5,
                col_flow,
                cadrat_h,
                origin,
                false,
            ),
            vec![1]
        );
        // Column 1 end (after N5, before break)
        assert_eq!(
            position_at_for_text(
                s.text(),
                &laid_col,
                col_areas[1].x + col_areas[1].width / 2.0,
                col_areas[1].y + col_areas[1].height + 500.0,
                col_flow,
                cadrat_h,
                origin,
                false,
            ),
            vec![2]
        );

        // 4. Cartouche frame click stays at top-level; inner sub-cadrat is NOT entered when !inner_cursor.
        assert!(s.set_mdc("<-A1-N5->-D21", false));
        let laid_cart = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let c_areas = item_areas_for_scope_with_view(
            s.text(),
            &[],
            &laid_cart.view,
            laid_cart.style.geometry.standard_sign_height,
            cadrat_h,
        );
        let frame_click = position_at_for_text(
            s.text(),
            &laid_cart,
            c_areas[0].x + 0.5,
            c_areas[0].y + c_areas[0].height / 2.0,
            flow,
            cadrat_h,
            origin,
            false,
        );
        assert_eq!(frame_click, vec![0]);

        assert!(s.set_mdc("(A1-N5)-D21", false));
        let laid_sub = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let sub_areas = item_areas_for_scope_with_view(
            s.text(),
            &[],
            &laid_sub.view,
            laid_sub.style.geometry.standard_sign_height,
            cadrat_h,
        );
        let sub_click = position_at_for_text(
            s.text(),
            &laid_sub,
            sub_areas[0].x + sub_areas[0].width * 0.25,
            sub_areas[0].y + sub_areas[0].height / 2.0,
            flow,
            cadrat_h,
            origin,
            false,
        );
        assert_eq!(sub_click, vec![0]);

        // 5. Horizontal AlphabeticText inside vertical columns clicks left/right, not top/bottom.
        let mut alpha_col_style = JSeshStyle::default();
        alpha_col_style.options.text_orientation = TextOrientation::Vertical;
        assert!(s.set_mdc("A1-+lhello+s-B1", false));
        let laid_ac = lay_out_model(s.text(), alpha_col_style, glyphs, &measurer).unwrap();
        let ac_areas = item_areas_for_scope_with_view(
            s.text(),
            &[],
            &laid_ac.view,
            laid_ac.style.geometry.standard_sign_height,
            cadrat_h,
        );
        assert_eq!(
            position_at_for_text(
                s.text(),
                &laid_ac,
                ac_areas[1].x + ac_areas[1].width * 0.1,
                ac_areas[1].y + ac_areas[1].height * 0.9,
                col_flow,
                cadrat_h,
                origin,
                false,
            ),
            vec![1]
        );
        assert_eq!(
            position_at_for_text(
                s.text(),
                &laid_ac,
                ac_areas[1].x + ac_areas[1].width * 0.9,
                ac_areas[1].y + ac_areas[1].height * 0.1,
                col_flow,
                cadrat_h,
                origin,
                false,
            ),
            vec![2]
        );
    }

    #[test]
    fn cursor_locator_parity_breaks_edges_inner_groups_and_bidi() {
        let glyphs = default_glyph_provider();
        let measurer = ApproximateTextMeasurer;
        let cadrat_h = 36.0;
        let origin = 10.0;
        let flow = TextFlow::default();

        // 1. After LineBreak: cursor is at start of next line, not after break.
        let mut s = EditorSession::new();
        assert!(s.set_mdc("A1-!-N5", false));
        let laid = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let std_h = laid.style.geometry.standard_sign_height;
        let areas = item_areas_for_scope_with_view(s.text(), &[], &laid.view, std_h, cadrat_h);
        let lines = cursor_lines_for_path(s.text(), &[2], &laid, flow, cadrat_h, origin);
        assert_eq!(lines.len(), 1);
        assert!((lines[0].x1 - areas[2].x).abs() < 1e-6);
        assert!((lines[0].y1 - areas[2].y).abs() < 1e-6);

        // Trailing LineBreak: UI caret_area lands on the new empty line below line 1.
        assert!(s.set_mdc("A1-!", false));
        let laid_trail = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let trail_areas = item_areas_for_scope_with_view(
            s.text(),
            &[],
            &laid_trail.view,
            laid_trail.style.geometry.standard_sign_height,
            cadrat_h,
        );
        let trail_caret = caret_area_for_path(s.text(), &[2], &laid_trail, flow, cadrat_h, origin);
        assert!(trail_caret.y > trail_areas[0].y + trail_areas[0].height);
        assert!((trail_caret.x - (origin - CARET_THICKNESS / 2.0)).abs() < 1e-6);

        // 2. Edge cursors of a one-sign quadrat are 4 distinct edges.
        assert!(s.set_mdc("A1-N5-D21", false));
        let laid_q = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let top = cursor_lines_for_path(s.text(), &[1, 0], &laid_q, flow, cadrat_h, origin)[0];
        let bottom = cursor_lines_for_path(s.text(), &[1, 1], &laid_q, flow, cadrat_h, origin)[0];
        let left = cursor_lines_for_path(s.text(), &[1, 0, 0], &laid_q, flow, cadrat_h, origin)[0];
        let right =
            cursor_lines_for_path(s.text(), &[1, 0, 1], &laid_q, flow, cadrat_h, origin)[0];
        assert!(!top.wide && !left.wide);
        assert!((top.y1 - top.y2).abs() < 1e-6);
        assert!((bottom.y1 - bottom.y2).abs() < 1e-6);
        assert!((left.x1 - left.x2).abs() < 1e-6);
        assert!((right.x1 - right.x2).abs() < 1e-6);
        assert!(top.y1 < bottom.y1);
        assert!(left.x1 < right.x1);

        // 3. Ligature inner stop vs edge stops (edges of ligature have no cursor of their own).
        assert!(s.set_mdc("A1-i&i-D21", false));
        let laid_lig = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        assert!(cursor_lines_for_path(s.text(), &[1, 0, 0, 0], &laid_lig, flow, cadrat_h, origin).is_empty());
        assert!(cursor_lines_for_path(s.text(), &[1, 0, 0, 2], &laid_lig, flow, cadrat_h, origin).is_empty());
        let lig_mid = cursor_lines_for_path(s.text(), &[1, 0, 0, 1], &laid_lig, flow, cadrat_h, origin);
        assert_eq!(lig_mid.len(), 1);
        assert!(!lig_mid[0].wide);

        // 4. Bidi: Latin text inside RTL zone yields 2 non-merged lines (not in the middle of text).
        assert!(s.set_mdc("%zone[dir=rl](A1-G17-+lle texte avance bien+s-B1-C1)", false));
        let laid_bidi = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let z_areas = item_areas_for_scope_with_view(
            s.text(),
            &[0, 0],
            &laid_bidi.view,
            laid_bidi.style.geometry.standard_sign_height,
            cadrat_h,
        );
        let bidi_lines =
            cursor_lines_for_path(s.text(), &[0, 0, 2], &laid_bidi, flow, cadrat_h, origin);
        assert_eq!(bidi_lines.len(), 2);
        assert!((bidi_lines[0].x1 - z_areas[1].x).abs() < 1e-6);
        assert!((bidi_lines[1].x1 - z_areas[2].x).abs() < 1e-6);
        let bidi_caret = caret_area_for_path(s.text(), &[0, 0, 2], &laid_bidi, flow, cadrat_h, origin);
        assert!(bidi_caret.x <= z_areas[2].x + CARET_THICKNESS);

        // 5. Inner cursor inside standalone SubCadrat resolves to the inner SubCadrat scope.
        assert!(s.set_mdc("(A1-N5)", false));
        let laid_sub = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let sub_inner =
            cursor_lines_for_path(s.text(), &[0, 0, 0, 0, 1], &laid_sub, flow, cadrat_h, origin);
        assert_eq!(sub_inner.len(), 1);
        assert!(!sub_inner[0].wide);
    }

    #[test]
    fn selection_locator_merges_same_row_and_covers_gaps() {
        let glyphs = default_glyph_provider();
        let measurer = ApproximateTextMeasurer;
        let cadrat_h = 36.0;

        let mut s = EditorSession::new();
        assert!(s.set_mdc("<-A1-N5-D21->", false));
        let laid = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let std_h = laid.style.geometry.standard_sign_height;

        s.select_range_in_scope(&[0, 0], 0, 3);
        let boxes = selection_boxes_for_view(&s, &laid.view, std_h, cadrat_h);
        assert_eq!(boxes.len(), 1);

        let c_areas = item_areas_for_scope_with_view(s.text(), &[0, 0], &laid.view, std_h, cadrat_h);
        // Point in the small_skip gap between A1 and N5 is covered by the merged selection box.
        let gap_x = (c_areas[0].x + c_areas[0].width + c_areas[1].x) / 2.0;
        let gap_y = c_areas[0].y + c_areas[0].height / 2.0;
        assert!(point_in_selection_for_view(&s, &laid.view, std_h, cadrat_h, gap_x, gap_y));

        // Multiline selection produces one merged box per line, skipping breaks.
        assert!(s.set_mdc("A1-N5-!-D21-G17", false));
        let laid_ml = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        s.select_range_in_scope(&[], 0, 5);
        let ml_boxes = selection_boxes_for_view(
            &s,
            &laid_ml.view,
            laid_ml.style.geometry.standard_sign_height,
            cadrat_h,
        );
        assert_eq!(ml_boxes.len(), 2);
    }

    #[test]
    fn text_geometry_area_around_and_rtl_cartouche_vertical_parity() {
        let glyphs = default_glyph_provider();
        let measurer = ApproximateTextMeasurer;
        let cadrat_h = 36.0;
        let origin = 10.0;

        // 1. area_around spans the gap between two signs.
        let mut s = EditorSession::new();
        assert!(s.set_mdc("A1-N5", false));
        let laid = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let std_h = laid.style.geometry.standard_sign_height;
        let scale = cadrat_h / std_h;
        let areas = item_areas_for_scope_with_view(s.text(), &[], &laid.view, std_h, cadrat_h);
        let around = area_around_for_text(&laid, 1, cadrat_h);
        assert!((around.x - (areas[0].x + areas[0].width)).abs() < 1e-6);
        assert!((around.x + around.width - (areas[1].x + 1.0 * scale)).abs() < 1e-6);

        // 2. area_around before a break ignores the break and uses the preceding sign.
        assert!(s.set_mdc("A1-!-N5", false));
        let laid_brk = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let brk_areas = item_areas_for_scope_with_view(
            s.text(),
            &[],
            &laid_brk.view,
            laid_brk.style.geometry.standard_sign_height,
            cadrat_h,
        );
        let around_brk = area_around_for_text(&laid_brk, 1, cadrat_h);
        assert!((around_brk.x - (brk_areas[0].x + brk_areas[0].width)).abs() < 1e-6);
        assert!((around_brk.y - brk_areas[0].y).abs() < 1e-6);
        assert!((around_brk.height - brk_areas[0].height).abs() < 1e-6);

        // 3. area_around at a soft-wrap boundary lands on the start of the next row.
        assert!(s.set_mdc("A1-A1", false));
        let probe = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let mut wrap_style = JSeshStyle::default();
        wrap_style.geometry.wrap_width = probe.view.width + 1.0;
        assert!(s.set_mdc("A1-A1-A1-A1", false));
        let wrapped = lay_out_model(s.text(), wrap_style, glyphs, &measurer).unwrap();
        let w_areas = item_areas_for_scope_with_view(
            s.text(),
            &[],
            &wrapped.view,
            wrapped.style.geometry.standard_sign_height,
            cadrat_h,
        );
        let around_wrap = area_around_for_text(&wrapped, 2, cadrat_h);
        assert!((around_wrap.x - w_areas[2].x).abs() < 1e-6);
        assert!((around_wrap.y - w_areas[2].y).abs() < 1e-6);

        // 4. Right-to-left clicks and RTL cartouche clicks are mirrored.
        let mut rtl_style = JSeshStyle::default();
        rtl_style.options.text_direction = TextDirection::RightToLeft;
        let rtl_flow = TextFlow {
            vertical: false,
            right_to_left: true,
        };
        assert!(s.set_mdc("A1-N5-D21", false));
        let laid_rtl = lay_out_model(s.text(), rtl_style.clone(), glyphs, &measurer).unwrap();
        let rtl_areas = item_areas_for_scope_with_view(
            s.text(),
            &[],
            &laid_rtl.view,
            laid_rtl.style.geometry.standard_sign_height,
            cadrat_h,
        );
        assert!(rtl_areas[0].x > rtl_areas[1].x);
        assert_eq!(
            position_at_for_text(
                s.text(),
                &laid_rtl,
                rtl_areas[1].x + rtl_areas[1].width * 0.25,
                rtl_areas[1].y + rtl_areas[1].height * 0.5,
                rtl_flow,
                cadrat_h,
                origin,
                false,
            ),
            vec![2]
        );
        assert_eq!(
            position_at_for_text(
                s.text(),
                &laid_rtl,
                rtl_areas[1].x + rtl_areas[1].width * 0.75,
                rtl_areas[1].y + rtl_areas[1].height * 0.5,
                rtl_flow,
                cadrat_h,
                origin,
                false,
            ),
            vec![1]
        );

        assert!(s.set_mdc("<-A1-N5->-D21", false));
        let laid_rtl_cart = lay_out_model(s.text(), rtl_style.clone(), glyphs, &measurer).unwrap();
        let rc_areas = item_areas_for_scope_with_view(
            s.text(),
            &[0, 0],
            &laid_rtl_cart.view,
            laid_rtl_cart.style.geometry.standard_sign_height,
            cadrat_h,
        );
        assert!(rc_areas[0].x > rc_areas[1].x);
        assert_eq!(
            position_at_for_text(
                s.text(),
                &laid_rtl_cart,
                rc_areas[0].x + rc_areas[0].width * 0.25,
                rc_areas[0].y + rc_areas[0].height * 0.5,
                rtl_flow,
                cadrat_h,
                origin,
                false,
            ),
            vec![0, 0, 1]
        );
        assert_eq!(
            position_at_for_text(
                s.text(),
                &laid_rtl_cart,
                rc_areas[0].x + rc_areas[0].width * 0.75,
                rc_areas[0].y + rc_areas[0].height * 0.5,
                rtl_flow,
                cadrat_h,
                origin,
                false,
            ),
            vec![0, 0, 0]
        );

        // 5. Vertical cartouche clicks depend on the vertical half.
        let mut vert_style = JSeshStyle::default();
        vert_style.options.text_orientation = TextOrientation::Vertical;
        let vert_flow = TextFlow {
            vertical: true,
            right_to_left: false,
        };
        let laid_vert_cart = lay_out_model(s.text(), vert_style, glyphs, &measurer).unwrap();
        let vc_areas = item_areas_for_scope_with_view(
            s.text(),
            &[0, 0],
            &laid_vert_cart.view,
            laid_vert_cart.style.geometry.standard_sign_height,
            cadrat_h,
        );
        assert_eq!(
            position_at_for_text(
                s.text(),
                &laid_vert_cart,
                vc_areas[0].x + vc_areas[0].width * 0.5,
                vc_areas[0].y + vc_areas[0].height * 0.25,
                vert_flow,
                cadrat_h,
                origin,
                false,
            ),
            vec![0, 0, 0]
        );
        assert_eq!(
            position_at_for_text(
                s.text(),
                &laid_vert_cart,
                vc_areas[0].x + vc_areas[0].width * 0.5,
                vc_areas[0].y + vc_areas[0].height * 0.75,
                vert_flow,
                cadrat_h,
                origin,
                false,
            ),
            vec![0, 0, 1]
        );

        // 6. RTL quadrat edge cursors have start on the right and end on the left.
        assert!(s.set_mdc("A1-N5*N5*N5-D21", false));
        let laid_rtl_q = lay_out_model(s.text(), rtl_style, glyphs, &measurer).unwrap();
        let q_start = cursor_lines_for_path(s.text(), &[1, 0, 0], &laid_rtl_q, rtl_flow, cadrat_h, origin)[0];
        let q_end = cursor_lines_for_path(s.text(), &[1, 0, 3], &laid_rtl_q, rtl_flow, cadrat_h, origin)[0];
        assert!(q_start.x1 > q_end.x1);

        // 7. AbsoluteGroup & ComplexLigature inner cursor geometry + caret_boxes bidi check.
        assert!(s.set_mdc("A1-n**x{{967,79,100}}**N5{{0,0,100}}-D21", false));
        let laid_abs = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let abs1 = cursor_lines_for_path(
            s.text(),
            &[1, 0, 0, 1],
            &laid_abs,
            TextFlow::default(),
            cadrat_h,
            origin,
        );
        let abs2 = cursor_lines_for_path(
            s.text(),
            &[1, 0, 0, 2],
            &laid_abs,
            TextFlow::default(),
            cadrat_h,
            origin,
        );
        assert_eq!(abs1.len(), 1);
        assert!(!abs1[0].wide);
        assert!((abs1[0].x1 - abs1[0].x2).abs() < 1e-6);
        assert_eq!(abs2.len(), 1);
        assert!((abs2[0].x1 - abs1[0].x1).abs() > 1e-3);

        assert!(s.set_mdc("t^^^A1&&&n", false));
        let laid_cl = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        assert_eq!(
            cursor_lines_for_path(s.text(), &[0, 0, 0, 1], &laid_cl, TextFlow::default(), cadrat_h, origin).len(),
            1
        );
        assert_eq!(
            cursor_lines_for_path(s.text(), &[0, 0, 0, 2], &laid_cl, TextFlow::default(), cadrat_h, origin).len(),
            1
        );

        assert!(s.set_mdc("%zone[dir=rl](A1-G17-+lle texte avance bien+s-B1-C1)", false));
        let laid_bidi = lay_out_model(s.text(), JSeshStyle::default(), glyphs, &measurer).unwrap();
        let boxes = caret_boxes_for_path(s.text(), &[0, 0, 2], &laid_bidi, TextFlow::default(), cadrat_h, origin);
        assert_eq!(boxes.len(), 2);
    }
}
