//! Where things are in a laid-out text, in CSS pixels (`jsesh-editor` geometry).

use serde::{Deserialize, Serialize};

use crate::editor::session::{
    collect_all_stops, is_virtual_cadrat_item, CaretGranularity, EditorSession,
};
use crate::model::{HieroglyphicText, TextDirection, TextOrientation, TopItem};
use crate::render::text::alphabetic_chars_from_mdc;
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
    let areas = item_areas_for_scope_with_view(
        session.text(),
        &scope_path,
        root_view,
        standard_sign_height,
        cadrat_height,
    );
    if start < areas.len() {
        areas[start..end.min(areas.len())].to_vec()
    } else {
        Vec::new()
    }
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
    let entries = scope_items_areas_and_views(items, view, tr);
    let areas: Vec<Area> = entries.iter().map(|(a, _)| *a).collect();
    let local = position_at(&areas, x, y, flow);
    let candidate_idx = local.min(items.len().saturating_sub(1));
    let closest_idx = {
        let mut best = candidate_idx;
        let mut best_d = f64::INFINITY;
        for (i, a) in areas.iter().enumerate() {
            let d = point_to_area_dist_sq(*a, x, y);
            if d < best_d {
                best_d = d;
                best = i;
            }
        }
        best
    };

    if let Some((area, Some((item_view, item_tr)))) = entries.get(closest_idx) {
        if point_in_area(*area, x, y) {
            match &items[closest_idx] {
                TopItem::Zone(z) => {
                    if let Some((zc_view, zc_tr)) =
                        unwrap_to_cartouche_content_view(&items[closest_idx], item_view, *item_tr)
                    {
                        let inner_area = zc_tr.container_area(zc_view);
                        let margin = (area.width.min(area.height) * 0.12).clamp(2.0, 6.0);
                        let strictly_inside = x > area.x + margin
                            && x < area.x + area.width - margin
                            && y > area.y + margin
                            && y < area.y + area.height - margin;
                        if strictly_inside || point_in_area(inner_area, x, y) {
                            let mut next_prefix = scope_prefix.to_vec();
                            next_prefix.push(closest_idx);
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
                        unwrap_to_cartouche_content_view(&items[closest_idx], item_view, *item_tr)
                    {
                        let inner_area = list_tr.container_area(list_view);
                        if point_in_area(inner_area, x, y) {
                            let mut next_prefix = scope_prefix.to_vec();
                            next_prefix.push(closest_idx);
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
                item if inner_cursor
                    && (matches!(item, TopItem::Cadrat(_)) || is_virtual_cadrat_item(item)) =>
                {
                    let mut item_prefix = scope_prefix.to_vec();
                    item_prefix.push(closest_idx);
                    let stops = collect_all_stops(text, CaretGranularity::Inner);
                    let mut best_stop: Option<Vec<usize>> = None;
                    let mut best_d = f64::INFINITY;
                    for stop in stops {
                        if stop.starts_with(&item_prefix)
                            || (stop == item_prefix)
                            || (stop.len() == scope_prefix.len() + 1
                                && stop.starts_with(scope_prefix)
                                && (stop[scope_prefix.len()] == closest_idx
                                    || stop[scope_prefix.len()] == closest_idx + 1))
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
    }

    let mut out = scope_prefix.to_vec();
    out.push(local);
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
    let scope_prefix = crate::editor::session::active_scope_prefix(text, caret_path);
    let Some((items, scope_view, scope_tr, scope_flow)) = resolve_scope_view(
        text,
        &scope_prefix,
        root_view,
        standard_sign_height,
        cadrat_height,
        flow,
    ) else {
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
        return caret_area(&areas, fallback_caret, flow, cadrat_height, origin);
    };

    let entries = scope_items_areas_and_views(items, scope_view, scope_tr);
    let areas: Vec<Area> = entries.iter().map(|(a, _)| *a).collect();
    let tail = &caret_path[scope_prefix.len()..];

    if tail.len() <= 1 {
        let c = tail.first().copied().unwrap_or(0);
        if items.is_empty() && !scope_prefix.is_empty() {
            let box_area = scope_tr.container_area(scope_view);
            let h = box_area.height.max(cadrat_height * 0.7);
            return if scope_flow.vertical {
                Area {
                    x: box_area.x,
                    y: box_area.y + box_area.height / 2.0,
                    width: box_area.width.max(cadrat_height * 0.5),
                    height: CARET_THICKNESS,
                }
            } else {
                Area {
                    x: box_area.x + box_area.width / 2.0 - CARET_THICKNESS / 2.0,
                    y: box_area.y + (box_area.height - h) / 2.0,
                    width: CARET_THICKNESS,
                    height: h,
                }
            };
        }
        return caret_area(&areas, c, scope_flow, cadrat_height, origin);
    }

    let q_idx = tail[0];
    let Some((q_area, Some((q_view, q_tr)))) = entries.get(q_idx) else {
        return caret_area(&areas, q_idx, scope_flow, cadrat_height, origin);
    };
    let rest = &tail[1..];
    if !matches!(q_view.model, ViewModel::Cadrat { .. }) {
        return caret_area(&areas, q_idx, scope_flow, cadrat_height, origin);
    }
    let row_areas: Vec<Area> = (0..q_view.subviews.len())
        .map(|i| q_tr.child_area_and_transform(q_view, i).0)
        .collect();

    if rest.len() == 1 {
        let r = rest[0];
        let thickness = CARET_THICKNESS;
        let next_row = row_areas.get(r).copied();
        let prev_row = r.checked_sub(1).and_then(|idx| row_areas.get(idx).copied());
        return if let Some(nr) = next_row {
            Area {
                x: nr.x.min(q_area.x),
                y: nr.y - thickness / 2.0,
                width: q_area.width.max(nr.width).max(cadrat_height * 0.5),
                height: thickness,
            }
        } else if let Some(pr) = prev_row {
            Area {
                x: pr.x.min(q_area.x),
                y: pr.y + pr.height - thickness / 2.0,
                width: q_area.width.max(pr.width).max(cadrat_height * 0.5),
                height: thickness,
            }
        } else {
            caret_area(&areas, q_idx, scope_flow, cadrat_height, origin)
        };
    }

    let r_idx = rest[0];
    let Some(hbox_view) = q_view.subviews.get(r_idx) else {
        return caret_area(&areas, q_idx, scope_flow, cadrat_height, origin);
    };
    let (_, hbox_tr) = q_tr.child_area_and_transform(q_view, r_idx);
    let el_areas: Vec<Area> = (0..hbox_view.subviews.len())
        .map(|i| hbox_tr.child_area_and_transform(hbox_view, i).0)
        .collect();
    let hbox_flow = TextFlow {
        vertical: false,
        right_to_left: scope_flow.right_to_left,
    };

    if rest.len() == 2 {
        return caret_area(&el_areas, rest[1], hbox_flow, cadrat_height * 0.7, q_area.x);
    }

    let e_idx = rest[1];
    let Some(el_view) = hbox_view.subviews.get(e_idx) else {
        return caret_area(&el_areas, e_idx, hbox_flow, cadrat_height * 0.7, q_area.x);
    };
    let (_, el_tr) = hbox_tr.child_area_and_transform(hbox_view, e_idx);
    if matches!(el_view.model, ViewModel::Ligature) && rest.len() == 3 {
        let glyph_areas: Vec<Area> = (0..el_view.subviews.len())
            .map(|i| el_tr.child_area_and_transform(el_view, i).0)
            .collect();
        return caret_area(&glyph_areas, rest[2], hbox_flow, cadrat_height * 0.7, q_area.x);
    }

    caret_area(&el_areas, e_idx, hbox_flow, cadrat_height * 0.7, q_area.x)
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
}
