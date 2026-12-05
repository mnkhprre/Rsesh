//! JSesh layout engine: faithful Rust port of `jsesh.render.layout`
//! (`Layout`, `QuadratLayout`, `LineLayout`, `ColumnLayout`, `ViewBuilder`)
//! and `jsesh-js/packages/core/src/render/layout.ts`.
//!
//! Computes `f64` view positions, sizes, and inner scales for horizontal lines
//! and vertical columns, quadrats, hboxes, ligatures, cartouches, stacks,
//! overwrites, insertions, philology brackets, alphabetic text, and zones.

use crate::glyphs::{HorizontalGravity, LigatureZone, VerticalGravity};
use crate::mdc::symbols::{InsertDirection, KerningAxis};
use crate::model::{
    BasicItem, Cadrat, Cartouche, HBox, Hieroglyph, HieroglyphicText, HorizontalListElement,
    InnerGroup, Insert, LineAlignment, Stack, TopItem, TopItemBody, TopItemState, ZoneParameters,
};
use crate::render::glyphs::{is_special_symbol, HieroglyphDrawer};
use crate::render::insert::insertion_fitter::{
    enlarged_frame, fit_insertion, FitRequest, HorizontalSide, VerticalSide,
};
use crate::render::insert::kerner::Kerner;
use crate::render::insert::shape_mask::{Outline, MAX_RESOLUTION};
use crate::render::insert::view_outline_extractor::ViewOutlineExtractor;
use crate::render::kerning_packer::{has_kerning, kerning_of, KerningPacker};
use crate::render::path::transform_path;
use crate::render::style::{
    compute_cartouche_part_length, compute_cartouche_secondary_length, philology_width,
    zone_frame_padding, JSeshStyle,
};
use crate::render::view::{
    MDCView, Point, Rect, TextDirection, TextOrientation, ViewElement, ViewSide,
};

/// Builds a laid-out `MDCView` tree for `text` using `style` and `drawer`.
pub fn build_view(
    text: &HieroglyphicText,
    style: &JSeshStyle,
    drawer: &HieroglyphDrawer<'_>,
) -> MDCView {
    let mut engine = LayoutEngine::new(style.clone(), drawer);
    engine.build_top_item_list(&text.items, ViewElement::HieroglyphicText)
}

struct LayoutEngine<'a> {
    style: JSeshStyle,
    drawer: &'a HieroglyphDrawer<'a>,
    center_signs: bool,
    in_absolute_group: bool,
}

impl<'a> LayoutEngine<'a> {
    fn new(style: JSeshStyle, drawer: &'a HieroglyphDrawer<'a>) -> Self {
        let center_signs = style.options.small_sign_centered;
        Self {
            style,
            drawer,
            center_signs,
            in_absolute_group: false,
        }
    }

    fn orientation(&self) -> TextOrientation {
        self.style.options.text_orientation
    }

    fn direction(&self) -> TextDirection {
        self.style.options.text_direction
    }

    fn quadrat_direction(&self) -> TextDirection {
        self.style.options.quadrat_direction()
    }

    fn compute_scale(&self) -> f64 {
        self.drawer.scale_from_font_to_style(&self.style)
    }

    fn group_unit_scale(&self) -> f64 {
        self.drawer.get_group_unit_length() * self.compute_scale()
    }

    fn kerner(&self) -> Kerner<'_> {
        Kerner::new(self.drawer, self.compute_scale(), self.quadrat_direction())
    }

    fn stamp_view(&self, view: &mut MDCView, follows_quadrat_dir: bool) {
        view.direction = if follows_quadrat_dir {
            self.quadrat_direction()
        } else {
            self.direction()
        };
        view.orientation = Some(self.orientation());
    }

    // -----------------------------------------------------------------------
    // Top-level lines & columns layout
    // -----------------------------------------------------------------------

    fn build_top_item_list(&mut self, items: &[TopItem], root_kind: ViewElement) -> MDCView {
        let mut root = MDCView::new(root_kind);
        self.stamp_view(&mut root, false);

        // Build individual top-item views first.
        let mut built: Vec<(MDCView, Option<LineAlignment>, i32, bool)> =
            Vec::with_capacity(items.len());
        for item in items {
            let (mut v, line_align, line_skip, is_page_break) = self.build_top_item(item);
            v.state = Some(item.state);
            built.push((v, line_align, line_skip, is_page_break));
        }

        if self.orientation() == TextOrientation::Horizontal {
            self.layout_lines(&mut root, built);
        } else {
            self.layout_columns(&mut root, built);
        }

        root
    }

    fn build_top_item(
        &mut self,
        item: &TopItem,
    ) -> (MDCView, Option<LineAlignment>, i32, bool) {
        match &item.body {
            TopItemBody::Basic(basic) => (self.build_basic_item(basic, item.state, false), None, 0, false),
            TopItemBody::Superscript { text } => {
                let mut v = MDCView::new(ViewElement::Superscript { text: text.clone() });
                self.stamp_view(&mut v, false);
                let (w, h) = measure_small_text(&self.style, text);
                v.width = w;
                v.height = self
                    .style
                    .geometry
                    .max_cadrat_height
                    .max(h + self.style.geometry.small_skip * 2.0);
                (v, None, 0, false)
            }
            TopItemBody::LineBreak { spacing, alignment } => {
                let mut v = MDCView::new(ViewElement::LineBreak { spacing: *spacing });
                self.stamp_view(&mut v, false);
                v.width = 0.0;
                v.height = self.style.geometry.max_cadrat_height;
                (v, *alignment, *spacing, false)
            }
            TopItemBody::PageBreak { alignment } => {
                let mut v = MDCView::new(ViewElement::PageBreak);
                self.stamp_view(&mut v, false);
                (v, *alignment, 100, true)
            }
            TopItemBody::AbsoluteTab { stop_width } => {
                let mut v = MDCView::new(ViewElement::AbsoluteTab {
                    stop_width: *stop_width,
                });
                self.stamp_view(&mut v, false);
                (v, None, 0, false)
            }
            TopItemBody::Tab { stop, .. } => {
                let mut v = MDCView::new(ViewElement::Tab { stop: *stop });
                self.stamp_view(&mut v, false);
                (v, None, 0, false)
            }
            TopItemBody::HRule {
                line_type,
                start_pos,
                end_pos,
            } => {
                let mut v = MDCView::new(ViewElement::HRule {
                    line_type: line_type.clone(),
                    start_pos: *start_pos,
                    end_pos: *end_pos,
                });
                self.stamp_view(&mut v, false);
                let g = &self.style.geometry;
                let mut width = g.max_cadrat_width;
                if self.orientation() == TextOrientation::Horizontal && g.is_wrapping() {
                    width = width.max(g.max_line_width());
                }
                v.width = width;
                v.height = g.wide_line_width;
                (v, None, 0, false)
            }
            TopItemBody::RunningAnnotation {
                annotation_kind,
                percent,
                fill,
            } => {
                let pct = percent.unwrap_or(100);
                let mut v = MDCView::new(ViewElement::RunningAnnotation {
                    annotation_kind: *annotation_kind,
                    percent: pct,
                    fill: *fill,
                });
                self.stamp_view(&mut v, false);
                let g = &self.style.geometry;
                let length = if *fill {
                    0.0
                } else {
                    (pct as f64) * g.percent_unit()
                };
                if self.orientation() == TextOrientation::Horizontal {
                    v.width = length;
                    v.height = g.max_cadrat_height;
                } else {
                    v.width = g.max_cadrat_width;
                    v.height = length;
                }
                (v, None, 0, false)
            }
            TopItemBody::Zone { parameters, items } => {
                (self.build_zone(parameters, items), None, 0, false)
            }
        }
    }

    fn build_zone(&mut self, params: &ZoneParameters, items: &[TopItem]) -> MDCView {
        let outer_style = self.style.clone();
        let outer_center = self.center_signs;
        let inner_style = outer_style.for_zone(params);
        self.style = inner_style;
        self.center_signs = self.style.options.small_sign_centered;

        let mut content = self.build_top_item_list(items, ViewElement::ZoneContent);

        self.style = outer_style;
        self.center_signs = outer_center;

        let mut v = MDCView::new(ViewElement::Zone {
            parameters: params.clone(),
        });
        self.stamp_view(&mut v, false);

        let unit = self.style.geometry.percent_unit();
        let has_frame = params
            .options
            .get("frame")
            .map(|s| s == "yes" || s == "true" || s == "1")
            .unwrap_or(false);
        let padding = if has_frame {
            zone_frame_padding(&self.style)
        } else {
            0.0
        };

        let mut width = params
            .options
            .get("width")
            .and_then(|s| s.parse::<f64>().ok())
            .map(|w| w * unit)
            .unwrap_or(content.width);
        let mut height = params
            .options
            .get("height")
            .and_then(|s| s.parse::<f64>().ok())
            .map(|h| h * unit)
            .unwrap_or(content.height);

        if items.is_empty() {
            width = width.max(self.style.geometry.max_cadrat_height);
            height = height.max(self.style.geometry.max_cadrat_height);
        }

        content.width = width;
        content.height = height;

        if let Some(scale_pct) = params
            .options
            .get("scale")
            .and_then(|s| s.parse::<f64>().ok())
        {
            if scale_pct > 0.0 {
                content.re_scale(scale_pct / 100.0);
                width = content.width;
                height = content.height;
            }
        }

        content.position = Point::new(padding, padding);
        v.width = width + 2.0 * padding;
        v.height = height + 2.0 * padding;
        if self.orientation() == TextOrientation::Horizontal {
            v.delta_base_y = -padding;
        } else {
            v.delta_base_x = -padding;
        }
        v.add(content);
        v
    }

    fn layout_lines(
        &self,
        root: &mut MDCView,
        items: Vec<(MDCView, Option<LineAlignment>, i32, bool)>,
    ) {
        let g = &self.style.geometry;
        let start_x = g.start_margin(self.direction());
        let wrapping = g.is_wrapping();
        let wrap_limit = if wrapping { g.max_line_width() } else { 0.0 };

        struct BuiltLine {
            indices: Vec<usize>,
            alignment: LineAlignment,
            skip_factor: f64,
            min_y: f64,
            height: f64,
            width: f64,
        }

        let mut lines: Vec<BuiltLine> = Vec::new();
        let mut cur_indices: Vec<usize> = Vec::new();
        let mut cur_x = 0.0_f64;
        let mut cur_area = Rect::new(0.0, 0.0, 0.0, g.max_cadrat_height);

        let flush_line = |cur_indices: &mut Vec<usize>,
                          cur_area: &mut Rect,
                          cur_x: &mut f64,
                          alignment: LineAlignment,
                          skip_factor: f64,
                          lines: &mut Vec<BuiltLine>| {
            lines.push(BuiltLine {
                indices: std::mem::take(cur_indices),
                alignment,
                skip_factor,
                min_y: cur_area.min_y(),
                height: cur_area.height.max(g.max_cadrat_height),
                width: cur_area.max_x().max(*cur_x),
            });
            *cur_x = 0.0;
            *cur_area = Rect::new(0.0, 0.0, 0.0, g.max_cadrat_height);
        };

        let kerner = self.kerner();
        let mut kerned_group: Vec<usize> = Vec::new();
        let mut pending_kerning = false;
        let mut pending_k_views: Vec<usize> = Vec::new();

        for (mut view, line_align, line_skip, is_page_break) in items {
            match &view.element {
                ViewElement::LineBreak { .. } | ViewElement::PageBreak => {
                    view.position = Point::new(cur_x + view.delta_base_x, view.delta_base_y);
                    let idx = root.sub_views.len();
                    root.add(view);
                    cur_indices.push(idx);
                    kerned_group.clear();
                    pending_kerning = false;
                    pending_k_views.clear();
                    let align = line_align.unwrap_or(LineAlignment::Start);
                    let factor = if is_page_break {
                        1.5
                    } else {
                        (line_skip.max(0) as f64) / 100.0
                    };
                    flush_line(
                        &mut cur_indices,
                        &mut cur_area,
                        &mut cur_x,
                        align,
                        factor,
                        &mut lines,
                    );
                    continue;
                }
                ViewElement::AbsoluteTab { stop_width } => {
                    let target = (*stop_width as f64) * g.tab_unit_width;
                    if target > cur_x {
                        cur_x = target;
                    }
                    view.position = Point::new(cur_x, 0.0);
                    let idx = root.sub_views.len();
                    root.add(view);
                    cur_indices.push(idx);
                    kerned_group.clear();
                    pending_kerning = false;
                    pending_k_views.clear();
                    continue;
                }
                ViewElement::Comment => {
                    let idx = root.sub_views.len();
                    root.add(view);
                    cur_indices.push(idx);
                    continue;
                }
                _ => {}
            }

            if let Some(axis) = kerning_of(&view) {
                if !kerned_group.is_empty() && axis == KerningAxis::Horizontal {
                    pending_kerning = true;
                }
                view.position = Point::new(cur_x, 0.0);
                let idx = root.sub_views.len();
                root.add(view);
                cur_indices.push(idx);
                pending_k_views.push(idx);
                continue;
            }

            // Soft wrap if needed
            if wrapping && !cur_indices.is_empty() && cur_x + view.width > wrap_limit {
                kerned_group.clear();
                pending_kerning = false;
                pending_k_views.clear();
                flush_line(
                    &mut cur_indices,
                    &mut cur_area,
                    &mut cur_x,
                    LineAlignment::Start,
                    1.0,
                    &mut lines,
                );
            }

            let y_pos = view.delta_base_y;
            view.position = Point::new(cur_x + view.delta_base_x, y_pos);
            if pending_kerning && !kerned_group.is_empty() {
                let before_refs: Vec<&MDCView> =
                    kerned_group.iter().map(|&i| &root.sub_views[i]).collect();
                let shift = kerner.shift(&before_refs, &view, KerningAxis::Horizontal, g.small_skip);
                cur_x = (cur_x - shift).max(0.0);
                view.position.x = cur_x + view.delta_base_x;
            }
            if let Some(&last_idx) = kerned_group.last() {
                let last = &root.sub_views[last_idx];
                let middle = (last.position.x + last.width + view.position.x) * 0.5;
                for &k_idx in &pending_k_views {
                    let kw = root.sub_views[k_idx].width;
                    root.sub_views[k_idx].position.x = middle - kw * 0.5;
                }
            }
            pending_k_views.clear();
            if !pending_kerning {
                kerned_group.clear();
            }
            pending_kerning = false;

            cur_area.add(Rect::new(
                view.position.x,
                view.position.y,
                view.width,
                view.height,
            ));
            let advance = view.width + g.small_skip;
            let idx = root.sub_views.len();
            root.add(view);
            cur_indices.push(idx);
            kerned_group.push(idx);
            cur_x += advance;
        }

        if !cur_indices.is_empty() || lines.is_empty() {
            flush_line(
                &mut cur_indices,
                &mut cur_area,
                &mut cur_x,
                LineAlignment::Start,
                0.0,
                &mut lines,
            );
        }

        let max_line_w = lines
            .iter()
            .map(|l| l.width)
            .fold(0.0_f64, f64::max)
            .max(if wrapping { wrap_limit } else { 0.0 });

        let mut y_cursor = g.top_margin;
        let mut doc_max_x = start_x + max_line_w;
        let line_count = lines.len();

        for (li, line) in lines.into_iter().enumerate() {
            let line_top = y_cursor - line.min_y;

            // Widen HRule elements to full text width
            for &idx in &line.indices {
                if matches!(root.sub_views[idx].element, ViewElement::HRule { .. }) {
                    root.sub_views[idx].width = max_line_w.max(g.max_cadrat_width);
                }
            }

            // Compute horizontal alignment shift
            let align_dx = if self.style.options.ignore_line_alignment {
                0.0
            } else {
                match line.alignment {
                    LineAlignment::Start => 0.0,
                    LineAlignment::Center => ((max_line_w - line.width) * 0.5).max(0.0),
                    LineAlignment::End => (max_line_w - line.width).max(0.0),
                    LineAlignment::Justify => 0.0,
                }
            };

            if line.alignment == LineAlignment::Justify
                && !self.style.options.ignore_line_alignment
                && line.indices.len() > 1
            {
                let visible: Vec<usize> = line
                    .indices
                    .iter()
                    .copied()
                    .filter(|&i| root.sub_views[i].width > 0.0)
                    .collect();
                if visible.len() > 1 {
                    let extra = (max_line_w - line.width).max(0.0);
                    let step = extra / ((visible.len() - 1) as f64);
                    for (k, &idx) in visible.iter().enumerate() {
                        root.sub_views[idx].position.x += step * (k as f64);
                    }
                }
            }

            for &idx in &line.indices {
                let sub = &mut root.sub_views[idx];
                sub.position.x += start_x + align_dx;
                sub.position.y += line_top;
                doc_max_x = doc_max_x.max(sub.position.x + sub.width);
            }

            let gap = if li + 1 < line_count {
                let s = g.line_skip * line.skip_factor;
                root.separators.push(y_cursor + line.height + s * 0.5);
                s
            } else {
                0.0
            };
            y_cursor += line.height + gap;
        }

        root.width = (doc_max_x + g.left_margin).max(g.left_margin * 2.0);
        root.height = (y_cursor + g.top_margin).max(g.max_cadrat_height + g.top_margin * 2.0);
    }

    fn layout_columns(
        &self,
        root: &mut MDCView,
        items: Vec<(MDCView, Option<LineAlignment>, i32, bool)>,
    ) {
        let g = &self.style.geometry;
        let start_x = g.start_margin(self.direction());

        struct BuiltColumn {
            indices: Vec<usize>,
            alignment: LineAlignment,
            skip_factor: f64,
            width: f64,
            height: f64,
        }

        let mut cols: Vec<BuiltColumn> = Vec::new();
        let mut cur_indices: Vec<usize> = Vec::new();
        let mut cur_y = 0.0_f64;
        let mut cur_w = g.max_cadrat_width;

        let flush_col = |cur_indices: &mut Vec<usize>,
                         cur_y: &mut f64,
                         cur_w: &mut f64,
                         alignment: LineAlignment,
                         skip_factor: f64,
                         cols: &mut Vec<BuiltColumn>| {
            cols.push(BuiltColumn {
                indices: std::mem::take(cur_indices),
                alignment,
                skip_factor,
                width: *cur_w,
                height: *cur_y,
            });
            *cur_y = 0.0;
            *cur_w = g.max_cadrat_width;
        };

        let kerner = self.kerner();
        let mut kerned_group: Vec<usize> = Vec::new();
        let mut pending_kerning = false;
        let mut pending_k_views: Vec<usize> = Vec::new();

        for (mut view, col_align, col_skip, is_page_break) in items {
            match &view.element {
                ViewElement::LineBreak { .. } | ViewElement::PageBreak => {
                    view.position = Point::new(0.0, cur_y);
                    let idx = root.sub_views.len();
                    root.add(view);
                    cur_indices.push(idx);
                    kerned_group.clear();
                    pending_kerning = false;
                    pending_k_views.clear();
                    let factor = if is_page_break {
                        1.5
                    } else {
                        (col_skip.max(0) as f64) / 100.0
                    };
                    flush_col(
                        &mut cur_indices,
                        &mut cur_y,
                        &mut cur_w,
                        col_align.unwrap_or(LineAlignment::Start),
                        factor,
                        &mut cols,
                    );
                    continue;
                }
                ViewElement::Comment => {
                    let idx = root.sub_views.len();
                    root.add(view);
                    cur_indices.push(idx);
                    continue;
                }
                _ => {}
            }

            if let Some(axis) = kerning_of(&view) {
                if !kerned_group.is_empty() && axis == KerningAxis::Vertical {
                    pending_kerning = true;
                }
                view.position = Point::new(0.0, cur_y);
                let idx = root.sub_views.len();
                root.add(view);
                cur_indices.push(idx);
                pending_k_views.push(idx);
                continue;
            }

            view.position = Point::new(view.delta_base_x, cur_y + view.delta_base_y);
            if pending_kerning && !kerned_group.is_empty() {
                let before_refs: Vec<&MDCView> =
                    kerned_group.iter().map(|&i| &root.sub_views[i]).collect();
                let shift =
                    kerner.shift(&before_refs, &view, KerningAxis::Vertical, g.column_quadrat_skip);
                cur_y = (cur_y - shift).max(0.0);
                view.position.y = cur_y + view.delta_base_y;
            }
            if let Some(&last_idx) = kerned_group.last() {
                let last = &root.sub_views[last_idx];
                let middle = (last.position.y + last.height + view.position.y) * 0.5;
                for &k_idx in &pending_k_views {
                    let kh = root.sub_views[k_idx].height;
                    root.sub_views[k_idx].position.y = middle - kh * 0.5;
                }
            }
            pending_k_views.clear();
            if !pending_kerning {
                kerned_group.clear();
            }
            pending_kerning = false;

            cur_w = cur_w.max(view.width);
            cur_y += view.height + g.column_quadrat_skip;
            let idx = root.sub_views.len();
            root.add(view);
            cur_indices.push(idx);
            kerned_group.push(idx);
        }

        if !cur_indices.is_empty() || cols.is_empty() {
            flush_col(
                &mut cur_indices,
                &mut cur_y,
                &mut cur_w,
                LineAlignment::Start,
                0.0,
                &mut cols,
            );
        }

        let max_col_h = cols
            .iter()
            .map(|c| c.height)
            .fold(0.0_f64, f64::max)
            .max(g.column_height);

        let mut x_cursor = start_x;
        let col_count = cols.len();

        for (ci, col) in cols.into_iter().enumerate() {
            let align_dy = match col.alignment {
                LineAlignment::Start => 0.0,
                LineAlignment::Center => ((max_col_h - col.height) * 0.5).max(0.0),
                LineAlignment::End => (max_col_h - col.height).max(0.0),
                LineAlignment::Justify => 0.0,
            };

            for &idx in &col.indices {
                let sub = &mut root.sub_views[idx];
                // Center each quadrat inside its column width
                let cx = ((col.width - sub.width) * 0.5).max(0.0);
                sub.position.x = x_cursor + cx + sub.delta_base_x;
                sub.position.y += g.top_margin + align_dy;
            }

            let gap = if ci + 1 < col_count {
                let s = g.column_skip * col.skip_factor;
                root.separators.push(x_cursor + col.width + s * 0.5);
                s
            } else {
                0.0
            };
            x_cursor += col.width + gap;
        }

        root.width = (x_cursor + g.left_margin).max(g.max_cadrat_width + g.left_margin * 2.0);
        root.height = (max_col_h + g.top_margin * 2.0).max(g.max_cadrat_height + g.top_margin * 2.0);
    }

    // -----------------------------------------------------------------------
    // BasicItem, BasicItemList, Cadrat, HBox
    // -----------------------------------------------------------------------

    fn build_basic_item_list(&mut self, items: &[BasicItem], embedded: bool) -> MDCView {
        let mut v = MDCView::new(ViewElement::BasicItemList);
        self.stamp_view(&mut v, false);
        for item in items {
            v.add(self.build_basic_item(item, TopItemState::default(), embedded));
        }
        let small_skip = self.style.geometry.small_skip;
        let horizontal = self.orientation() == TextOrientation::Horizontal;
        if !v.sub_views.is_empty() {
            if has_kerning(&v) {
                let cross = if horizontal {
                    v.maximal_height_of_sub_view()
                } else {
                    v.maximal_width_of_sub_view()
                };
                for sub in &mut v.sub_views {
                    sub.reset_pos();
                    let is_k = kerning_of(sub).is_some();
                    if horizontal {
                        sub.position.y = if is_k { (cross - sub.height) * 0.5 } else { 0.0 };
                    } else {
                        sub.position.x = (cross - sub.width) * 0.5;
                    }
                }
                let kerner = self.kerner();
                let axis = if horizontal {
                    KerningAxis::Horizontal
                } else {
                    KerningAxis::Vertical
                };
                let length = KerningPacker::new(&kerner, axis, small_skip).pack(&mut v);
                if horizontal {
                    v.width = length;
                    v.height = cross;
                } else {
                    v.width = cross;
                    v.height = length;
                }
            } else if horizontal {
                v.width = v.sum_of_sub_views_widths()
                    + small_skip * ((v.sub_views.len() - 1) as f64);
                v.height = v.maximal_height_of_sub_view();
                v.distribute_horizontally();
            } else {
                v.stack_top(small_skip);
                v.center_sub_views_horizontally();
            }
        }
        v
    }

    fn build_basic_item(
        &mut self,
        item: &BasicItem,
        state: TopItemState,
        embedded: bool,
    ) -> MDCView {
        match item {
            BasicItem::Cadrat(c) => self.build_cadrat(c, state, embedded),
            BasicItem::AlphabeticText { script_code, text } => {
                let mut v = MDCView::new(ViewElement::AlphabeticText {
                    script_code: script_code.clone(),
                    text: text.clone(),
                });
                self.stamp_view(&mut v, false);
                let font = self.style.font_for_script(script_code);
                let ascent = font.size * 0.8;
                let descent = font.size * 0.25;
                v.width = estimate_text_width(text, font.size);
                v.height = ascent + descent;
                let g = &self.style.geometry;
                v.delta_base_y = (g.max_cadrat_height - g.alphabetic_text_baseline) - ascent;
                v
            }
            BasicItem::Comment { .. } => {
                let mut v = MDCView::new(ViewElement::Comment);
                self.stamp_view(&mut v, false);
                v
            }
        }
    }

    fn build_cadrat(&mut self, cadrat: &Cadrat, state: TopItemState, embedded: bool) -> MDCView {
        let mut v = MDCView::new(ViewElement::Cadrat {
            shading: cadrat.shading,
            state,
        });
        self.stamp_view(&mut v, true);
        v.x_stretchable = true;
        v.y_stretchable = true;

        for hbox in &cadrat.h_boxes {
            v.add(self.build_hbox(hbox));
        }

        // Kerning-only quadrat (e.g. `p-%hkern-q`): zero extent along the text axis.
        if kerning_of(&v).is_some() {
            let g = &self.style.geometry;
            let mut w = 0.0;
            let mut h = 0.0;
            if !embedded {
                if self.orientation() == TextOrientation::Horizontal {
                    h = g.max_cadrat_height;
                } else {
                    w = g.max_cadrat_width;
                }
            }
            v.width = w;
            v.height = h;
            for sub in &mut v.sub_views {
                sub.position = Point::new(w * 0.5, h * 0.5);
            }
            return v;
        }

        let g_max_width = self.style.geometry.max_cadrat_width;
        let g_max_height = self.style.geometry.max_cadrat_height;
        let g_inner_skip = self.style.geometry.inner_quadrat_skip;
        let mut honour_max_height = self.orientation() == TextOrientation::Horizontal;
        let mut honour_max_width = self.orientation() == TextOrientation::Vertical;
        if embedded {
            honour_max_height = false;
            honour_max_width = false;
        }

        let max_width = g_max_width;
        let non_kerning_lines = v
            .sub_views
            .iter()
            .filter(|sub| kerning_of(sub).is_none())
            .count();
        let kerning_lines = non_kerning_lines != v.sub_views.len();
        let limit_width_in_lines = self.orientation() != TextOrientation::Horizontal
            || self.style.options.honour_max_quadrat_width_in_lines;
        let limit_width = honour_max_width || (limit_width_in_lines && non_kerning_lines != 1);

        if limit_width && !self.style.options.uniform_quadrat_scaling {
            for sub in &mut v.sub_views {
                sub.scale_for_max_width(max_width);
            }
        }

        // Fit lone low-broad signs (like a lone `n` in a column) to the quadrat width.
        if self.style.options.fit_lone_signs {
            let mut target_w = v.maximal_width_of_sub_view();
            if honour_max_width && !embedded && target_w < max_width {
                target_w = max_width;
            }
            self.fit_lone_signs(&mut v, cadrat, target_w);
        }

        let kerner = self.kerner();
        let h_packer = KerningPacker::new(&kerner, KerningAxis::Horizontal, g_inner_skip);
        let v_packer = KerningPacker::new(&kerner, KerningAxis::Vertical, g_inner_skip);

        let mut w = v.maximal_width_of_sub_view();
        if honour_max_width && !embedded && w < max_width {
            w = max_width;
        }
        v.width = w;

        // Helper to lay out every HBox line horizontally to width `w`
        let layout_hbox_lines = |parent: &mut MDCView| {
            for sub in &mut parent.sub_views {
                if sub.width < w {
                    sub.width = w;
                }
                if has_kerning(sub) {
                    let blocks = h_packer.blocks(sub);
                    if blocks.len() > 1 {
                        let iw = sub.internal_width();
                        h_packer.distribute(sub, &blocks, iw);
                    } else if let Some(block) = blocks.first() {
                        let iw = sub.internal_width();
                        let bl = h_packer.block_length(sub, block);
                        h_packer.move_block_to(sub, block, (iw - bl) * 0.5);
                    }
                } else if sub.sub_views.len() == 1 {
                    sub.center_sub_views_horizontally();
                } else {
                    sub.distribute_horizontally();
                    sub.stick_sub_views_to(ViewSide::Bottom);
                }
            }
        };

        if kerning_lines {
            layout_hbox_lines(&mut v);
            for sub in &mut v.sub_views {
                sub.position.x = 0.0;
            }
            let mut h = v_packer.pack(&mut v);
            if honour_max_height && h < g_max_height {
                h = g_max_height;
            }
            v.height = h;
            let blocks = v_packer.blocks(&v);
            if blocks.len() > 1 {
                let ih = v.internal_height();
                v_packer.distribute(&mut v, &blocks, ih);
            } else if let Some(block) = blocks.first() {
                let ih = v.internal_height();
                let free = ih - v_packer.block_length(&v, block);
                let pos = if self.center_signs { free * 0.5 } else { free };
                v_packer.move_block_to(&mut v, block, pos);
            }
        } else {
            let mut h = v.sum_of_sub_views_heights();
            if v.sub_views.len() > 1 {
                h += ((v.sub_views.len() - 1) as f64) * g_inner_skip;
            }
            if honour_max_height && h < g_max_height {
                h = g_max_height;
            }
            v.height = h;

            if v.sub_views.len() > 1 {
                v.distribute_from_top_to_bottom();
            } else if self.center_signs {
                v.center_sub_views_vertically();
            } else {
                v.stick_sub_views_to(ViewSide::Bottom);
            }
            layout_hbox_lines(&mut v);
        }

        if self.style.options.uniform_quadrat_scaling && limit_width {
            let mut scale = 1.0;
            if v.width > max_width {
                scale = max_width / v.width;
            }
            if honour_max_height && v.height > g_max_height {
                scale = scale.min(g_max_height / v.height);
            }
            if scale < 1.0 {
                v.re_scale(scale);
            }
        } else if honour_max_height && v.height > g_max_height {
            v.re_scale(g_max_height / v.height);
        }

        v
    }

    fn fit_lone_signs(&self, cadrat_view: &mut MDCView, cadrat: &Cadrat, width: f64) {
        let g = &self.style.geometry;
        let height_of_a1 = self.drawer.get_height_of_a1();
        for (k, hbox_view) in cadrat_view.sub_views.iter_mut().enumerate() {
            if hbox_view.sub_views.len() != 1 {
                continue;
            }
            let Some(hbox) = cadrat.h_boxes.get(k) else {
                continue;
            };
            if hbox.elements.len() != 1 {
                continue;
            }
            if let HorizontalListElement::Inner(InnerGroup::Hieroglyph(h)) = &hbox.elements[0] {
                let sign_view = &mut hbox_view.sub_views[0];
                if h.modifiers.scale == 100
                    && sign_view.width > 0.0
                    && sign_view.internal_width() >= g.large_sign_size_ratio * height_of_a1
                    && sign_view.internal_height() <= g.small_sign_size_ratio * height_of_a1
                {
                    sign_view.re_scale(width / sign_view.width);
                    hbox_view.fit_to_sub_views(true);
                }
            }
        }
    }

    fn build_hbox(&mut self, hbox: &HBox) -> MDCView {
        let mut v = MDCView::new(ViewElement::HBox);
        self.stamp_view(&mut v, true);
        let lone_in_quadrat = hbox.elements.len() == 1;
        for elt in &hbox.elements {
            v.add(self.build_horizontal_element(elt, lone_in_quadrat));
        }

        let h = v.maximal_height_of_sub_view();
        let height_of_a1 = self.drawer.get_height_of_a1();
        let large_ratio = self.style.geometry.large_sign_size_ratio;

        // Enlarge tall lone signs and stretchable brackets to match hbox height
        for (i, sub) in v.sub_views.iter_mut().enumerate() {
            if let Some(HorizontalListElement::Inner(InnerGroup::Hieroglyph(hiero))) =
                hbox.elements.get(i)
            {
                if hiero.modifiers.scale == 100
                    && sub.height > 0.0
                    && sub.height > large_ratio * height_of_a1
                {
                    sub.re_scale(h / sub.height);
                }
            }
            enlarge_vertically(sub, h);
        }

        let inner_skip = self.style.geometry.inner_quadrat_skip;
        let w = v.sum_of_sub_views_widths()
            + ((v.sub_views.len().saturating_sub(1)) as f64) * inner_skip;
        v.height = h;
        v.width = w;

        // With horizontal kerning inside an HBox, pack elements optically now so kerned pairs stay locked.
        if has_kerning(&v) {
            for sub in &mut v.sub_views {
                sub.position.y = if kerning_of(sub).is_some() {
                    h * 0.5
                } else {
                    h - sub.height
                };
            }
            let kerner = self.kerner();
            v.width = KerningPacker::new(&kerner, KerningAxis::Horizontal, inner_skip).pack(&mut v);
        }
        v
    }

    fn build_horizontal_element(
        &mut self,
        elt: &HorizontalListElement,
        lone_in_quadrat: bool,
    ) -> MDCView {
        match elt {
            HorizontalListElement::Inner(inner) => self.build_inner_group(inner, lone_in_quadrat),
            HorizontalListElement::ComplexLigature {
                before_group,
                hieroglyph,
                after_group,
            } => self.build_complex_ligature(
                before_group.as_deref(),
                hieroglyph,
                after_group.as_deref(),
            ),
        }
    }

    // -----------------------------------------------------------------------
    // Inner groups: Hieroglyph, Ligature, ComplexLigature, Cartouche, etc.
    // -----------------------------------------------------------------------

    fn build_inner_group(&mut self, group: &InnerGroup, lone_in_quadrat: bool) -> MDCView {
        match group {
            InnerGroup::Hieroglyph(h) => self.build_hieroglyph(h, lone_in_quadrat),
            InnerGroup::Ligature { hieroglyphs } => self.build_ligature(hieroglyphs),
            InnerGroup::AbsoluteGroup { hieroglyphs } => self.build_absolute_group(hieroglyphs),
            InnerGroup::Overwrite { first, second } => self.build_overwrite(first, second),
            InnerGroup::SubCadrat { items } => {
                let mut v = MDCView::new(ViewElement::SubCadrat);
                self.stamp_view(&mut v, true);
                let list_view = self.build_basic_item_list(items, true);
                v.add(list_view);
                v.width = v.sum_of_sub_views_widths();
                v.height = v.maximal_height_of_sub_view();
                v.distribute_horizontally();
                v
            }
            InnerGroup::Philology {
                philology_type,
                items,
            } => {
                let mut v = MDCView::new(ViewElement::Philology {
                    philology_type: *philology_type,
                });
                self.stamp_view(&mut v, true);
                let mut sub = self.build_basic_item_list(items, true);
                let margin = philology_width(*philology_type) + self.style.geometry.small_skip;
                sub.position = Point::new(margin, 0.0);
                v.width = margin * 2.0 + sub.width;
                v.height = sub.height;
                v.add(sub);
                v
            }
            InnerGroup::Cartouche(c) => self.build_cartouche(c),
            InnerGroup::Insert(ins) => self.build_insert(ins),
            InnerGroup::Stack(st) => self.build_stack(st),
            InnerGroup::Kerning(k) => {
                let mut v = MDCView::new(ViewElement::Kerning { axis: k.axis });
                self.stamp_view(&mut v, true);
                v
            }
        }
    }

    fn build_hieroglyph(&self, h: &Hieroglyph, lone_in_quadrat: bool) -> MDCView {
        let mut v = MDCView::new(ViewElement::Hieroglyph(h.clone()));
        self.stamp_view(&mut v, true);
        let g = &self.style.geometry;
        let code = h.code.as_str();

        if code.starts_with('"') && code.ends_with('"') && code.len() >= 2 {
            let txt = &code[1..code.len() - 1];
            let (w, ht) = measure_small_text(&self.style, txt);
            v.width = w;
            v.height = ht;
        } else {
            match code {
                ".." | "//" => {
                    v.width = g.max_cadrat_width;
                    v.height = g.max_cadrat_height;
                }
                "." | "/" => {
                    v.width = g.max_cadrat_width * 0.5;
                    v.height = g.max_cadrat_height * 0.5;
                }
                "v/" => {
                    v.width = g.max_cadrat_width * 0.5;
                    v.height = g.max_cadrat_height;
                }
                "h/" => {
                    v.width = g.max_cadrat_width;
                    v.height = g.max_cadrat_height * 0.5;
                }
                _ if is_special_symbol(code) => {
                    let fixed = h.modifiers.scale != 100
                        || self.in_absolute_group
                        || lone_in_quadrat
                        || h.modifiers.angle != 0;
                    if !fixed {
                        v.y_stretchable = true;
                    }
                    if let Some(rect) = self.drawer.get_bbox(code, h.modifiers.angle as f64, fixed)
                    {
                        v.width = rect.width;
                        v.height = rect.height;
                    }
                }
                _ => {
                    let lookup_code = match code {
                        "o" => "o",
                        "O" => "O",
                        _ => code,
                    };
                    if let Some(rect) =
                        self.drawer
                            .get_bbox(lookup_code, h.modifiers.angle as f64, true)
                    {
                        let s = self.compute_scale();
                        v.width = rect.width * s;
                        v.height = rect.height * s;
                    } else {
                        let (w, ht) = measure_small_text(&self.style, code);
                        v.width = w;
                        v.height = ht;
                    }
                }
            }
        }

        if h.modifiers.scale != 100 && h.modifiers.scale > 0 {
            v.re_scale((h.modifiers.scale as f64) / 100.0);
        }
        v
    }

    fn build_cartouche(&mut self, c: &Cartouche) -> MDCView {
        let saved_center = self.center_signs;
        self.center_signs = true;
        let mut sub_view = self.build_basic_item_list(&c.items, false);
        self.center_signs = saved_center;

        let mut v = MDCView::new(ViewElement::Cartouche {
            cartouche_type: c.cartouche_type,
            start_part: c.start_part,
            end_part: c.end_part,
            fill: c.fill,
        });
        self.stamp_view(&mut v, false);

        let d_small = compute_cartouche_secondary_length(&self.style, c.cartouche_type);
        let small_dim = 2.0 * d_small;
        let d_long = compute_cartouche_part_length(&self.style, c.cartouche_type, c.start_part);
        let long_dim =
            d_long + compute_cartouche_part_length(&self.style, c.cartouche_type, c.end_part);
        let g = &self.style.geometry;

        if self.orientation() == TextOrientation::Horizontal {
            v.width = sub_view.width + long_dim;
            v.height = (sub_view.height + small_dim).max(g.max_cadrat_height + small_dim);
            sub_view.position = Point::new(d_long, d_small);
            v.delta_base_y = -d_small;
        } else {
            v.height = sub_view.height + long_dim;
            if sub_view.width < g.max_cadrat_width + small_dim {
                v.width = g.max_cadrat_width + small_dim;
            } else {
                v.width = sub_view.width + small_dim;
            }
            let inner_margin = (v.width - sub_view.width) * 0.5;
            sub_view.position = Point::new(inner_margin, d_long);
            v.delta_base_x = -d_small;
        }
        v.add(sub_view);
        v
    }

    fn build_ligature(&mut self, hieroglyphs: &[Hieroglyph]) -> MDCView {
        let mut v = MDCView::new(ViewElement::Ligature);
        self.stamp_view(&mut v, true);
        for h in hieroglyphs {
            v.add(self.build_hieroglyph(h, false));
        }

        let codes: Vec<&str> = hieroglyphs.iter().map(|h| h.code.as_str()).collect();
        if let Some(positions) = self.drawer.get_positions(&codes) {
            let sign_scale = self.compute_scale();
            let unit_scale = self.group_unit_scale();
            for (k, pos) in positions.iter().enumerate() {
                if let Some(sub) = v.sub_views.get_mut(k) {
                    sub.reset_pos();
                    sub.re_scale(pos.scale / 100.0);
                    sub.position =
                        Point::new(pos.x * sign_scale * unit_scale, pos.y * sign_scale * unit_scale);
                }
            }
        } else if hieroglyphs.len() == 2 {
            let mut larger = 0usize;
            let mut smaller = 1usize;
            let mut zone_idx = 2usize;
            if v.sub_views[1].height * 0.8 > v.sub_views[0].height {
                larger = 1;
                smaller = 0;
                zone_idx = 0;
            }
            let larger_code = hieroglyphs[larger].code.as_str();
            if zone_idx == 2 && self.drawer.get_ligature_zone(2, larger_code).is_none() {
                zone_idx = 1;
            }
            if let Some(zone) = self.drawer.get_ligature_zone(zone_idx, larger_code) {
                v.sub_views[larger].reset_pos();
                let scaled = zone.scaled(self.compute_scale());
                place_view_in_zone(&scaled, &mut v.sub_views[smaller]);
            } else {
                // Fallback: place side-by-side tightly
                let x = v.sub_views[0].width;
                v.sub_views[1].position = Point::new(x, 0.0);
            }
        } else if hieroglyphs.len() == 3 {
            let mid_code = hieroglyphs[1].code.as_str();
            if let (Some(z0), Some(z1)) = (
                self.drawer.get_ligature_zone(0, mid_code),
                self.drawer.get_ligature_zone(1, mid_code),
            ) {
                let s = self.compute_scale();
                v.sub_views[1].reset_pos();
                place_view_in_zone(&z0.scaled(s), &mut v.sub_views[0]);
                place_view_in_zone(&z1.scaled(s), &mut v.sub_views[2]);
            }
        }

        v.fit_to_sub_views(true);
        v
    }

    fn build_complex_ligature(
        &mut self,
        before_group: Option<&InnerGroup>,
        hieroglyph: &Hieroglyph,
        after_group: Option<&InnerGroup>,
    ) -> MDCView {
        let mut v = MDCView::new(ViewElement::ComplexLigature);
        self.stamp_view(&mut v, true);

        let scale = self.compute_scale()
            * if hieroglyph.modifiers.scale != 100 {
                (hieroglyph.modifiers.scale as f64) / 100.0
            } else {
                1.0
            };
        let z0 = self
            .drawer
            .get_ligature_zone(0, &hieroglyph.code)
            .map(|z| z.scaled(scale));
        let z1 = self
            .drawer
            .get_ligature_zone(1, &hieroglyph.code)
            .map(|z| z.scaled(scale));
        let z2 = self
            .drawer
            .get_ligature_zone(2, &hieroglyph.code)
            .map(|z| z.scaled(scale));

        if let Some(bg) = before_group {
            let mut bv = self.build_inner_group(bg, false);
            if let Some(z) = &z0 {
                place_view_in_zone(z, &mut bv);
            }
            v.add(bv);
        }
        v.add(self.build_hieroglyph(hieroglyph, false));
        if let Some(ag) = after_group {
            let mut av = self.build_inner_group(ag, false);
            if let Some(z) = z2.as_ref().or(z1.as_ref()) {
                place_view_in_zone(z, &mut av);
            }
            v.add(av);
        }
        v.fit_to_sub_views(true);
        v
    }

    fn build_absolute_group(&mut self, hieroglyphs: &[Hieroglyph]) -> MDCView {
        let saved = self.in_absolute_group;
        self.in_absolute_group = true;
        let mut v = MDCView::new(ViewElement::AbsoluteGroup);
        self.stamp_view(&mut v, true);
        let unit = self.group_unit_scale();
        for h in hieroglyphs {
            let mut sub = self.build_hieroglyph(h, false);
            sub.position = Point::new((h.x as f64) * unit, (h.y as f64) * unit);
            v.add(sub);
        }
        v.fit_to_sub_views(false);
        self.in_absolute_group = saved;
        v
    }

    fn build_overwrite(&mut self, first: &Hieroglyph, second: &Hieroglyph) -> MDCView {
        let mut v = MDCView::new(ViewElement::Overwrite);
        self.stamp_view(&mut v, true);
        v.add(self.build_hieroglyph(first, false));
        v.add(self.build_hieroglyph(second, false));
        v.width = v.maximal_width_of_sub_view();
        v.height = v.maximal_height_of_sub_view();
        v.center_sub_views_horizontally();
        v.center_sub_views_vertically();
        v
    }

    fn build_stack(&mut self, stack: &Stack) -> MDCView {
        let mut v = MDCView::new(ViewElement::Stack);
        self.stamp_view(&mut v, true);
        let mut a = self.build_basic_item_list(&stack.first, true);
        let mut b = self.build_basic_item_list(&stack.second, true);
        let g = &self.style.geometry;
        for sub in [&mut a, &mut b] {
            let scale = if self.orientation() == TextOrientation::Horizontal {
                if sub.height > 0.0 {
                    g.max_cadrat_height / sub.height
                } else {
                    1.0
                }
            } else if sub.width > 0.0 {
                g.max_cadrat_width / sub.width
            } else {
                1.0
            };
            if scale < 1.0 {
                sub.re_scale(scale);
            }
        }
        v.add(a);
        v.add(b);
        v.width = v.maximal_width_of_sub_view();
        v.height = v.maximal_height_of_sub_view();
        v.center_sub_views_horizontally();
        v.center_sub_views_vertically();
        v
    }

    fn build_insert(&mut self, ins: &Insert) -> MDCView {
        let mut v = MDCView::new(ViewElement::Insert);
        self.stamp_view(&mut v, true);
        let first_view = self.build_basic_item_list(&ins.first, true);
        let second_view = self.build_basic_item_list(&ins.second, true);
        v.add(first_view);
        v.add(second_view);

        let main_idx = if ins.target == 2 { 1 } else { 0 };
        let ins_idx = 1 - main_idx;
        let right_to_left = v.direction == TextDirection::RightToLeft;

        let horizontal = match ins.direction {
            InsertDirection::Start | InsertDirection::TopStart | InsertDirection::BottomStart => {
                HorizontalSide::Left
            }
            InsertDirection::End | InsertDirection::TopEnd | InsertDirection::BottomEnd => {
                HorizontalSide::Right
            }
            InsertDirection::Top | InsertDirection::Bottom | InsertDirection::Center => {
                HorizontalSide::Center
            }
        };
        let vertical = match ins.direction {
            InsertDirection::Top | InsertDirection::TopStart | InsertDirection::TopEnd => {
                VerticalSide::Top
            }
            InsertDirection::Bottom
            | InsertDirection::BottomStart
            | InsertDirection::BottomEnd => VerticalSide::Bottom,
            InsertDirection::Start | InsertDirection::End | InsertDirection::Center => {
                VerticalSide::Center
            }
        };

        let extractor = ViewOutlineExtractor::new(self.drawer, self.compute_scale(), v.direction);
        let main_w = v.sub_views[main_idx].width;
        let main_h = v.sub_views[main_idx].height;
        let ins_w = v.sub_views[ins_idx].width;
        let ins_h = v.sub_views[ins_idx].height;

        let main_box = Rect::new(0.0, 0.0, main_w, main_h);
        let inserted_box = Rect::new(0.0, 0.0, ins_w, ins_h);

        let mut main_shapes = extractor.outlines(&v.sub_views[main_idx]);
        let mut inserted_shapes = extractor.outlines(&v.sub_views[ins_idx]);
        if right_to_left {
            main_shapes = mirror_outlines(&main_shapes, main_w);
            inserted_shapes = mirror_outlines(&inserted_shapes, ins_w);
        }

        let mut frame = enlarged_frame(main_box, inserted_box, horizontal, vertical, ins.dw, ins.dh);
        let mut placement = fit_insertion(
            &FitRequest {
                target: &main_shapes,
                frame,
                inserted: &inserted_shapes,
                inserted_box,
                horizontal,
                vertical,
            },
            MAX_RESOLUTION,
            1,
        );

        if right_to_left {
            frame = Rect::new(main_w - frame.max_x(), frame.y, frame.width, frame.height);
            placement.translate_x = main_w - placement.translate_x - placement.scale * ins_w;
        }

        v.sub_views[ins_idx].re_scale(placement.scale);
        let placed = placement.placed_box(inserted_box);
        let whole = frame.union(placed);
        v.width = whole.width;
        v.height = whole.height;

        let mut main_x = main_box.x - whole.min_x();
        let mut ins_x = placed.min_x() - whole.min_x();
        if right_to_left {
            main_x = v.width - main_x - v.sub_views[main_idx].width;
            ins_x = v.width - ins_x - v.sub_views[ins_idx].width;
        }
        v.sub_views[main_idx].position = Point::new(main_x, main_box.y - whole.min_y());
        v.sub_views[ins_idx].position = Point::new(ins_x, placed.min_y() - whole.min_y());
        v
    }
}

fn mirror_outlines(outlines: &[Outline], width: f64) -> Vec<Outline> {
    let m = [-1.0, 0.0, 0.0, 1.0, width, 0.0];
    outlines
        .iter()
        .map(|o| Outline {
            path: transform_path(&o.path, m),
            even_odd: o.even_odd,
        })
        .collect()
}

fn enlarge_vertically(sub: &mut MDCView, height: f64) {
    match &sub.element {
        ViewElement::Hieroglyph(_) => {
            if sub.y_stretchable {
                sub.height = height;
            }
        }
        ViewElement::SubCadrat => {
            if let Some(list_view) = sub.sub_views.first_mut() {
                let mut changed = false;
                for child in &mut list_view.sub_views {
                    if child.y_stretchable {
                        child.height = height;
                        child.distribute_from_top_to_bottom();
                        changed = true;
                    }
                }
                if changed {
                    list_view.fit_to_sub_views(false);
                    sub.fit_to_sub_views(false);
                }
            }
        }
        _ => {}
    }
}

fn place_view_in_zone(z: &LigatureZone, sub: &mut MDCView) {
    sub.scale_to_fit_dimensions(z.width, z.height);
    let xpos = match z.horizontal_gravity {
        HorizontalGravity::Start => z.x,
        HorizontalGravity::End => z.x + z.width - sub.width,
        HorizontalGravity::Center => z.x + (z.width - sub.width) * 0.5,
    };
    let ypos = match z.vertical_gravity {
        VerticalGravity::Top => z.y,
        VerticalGravity::Bottom => z.y + z.height - sub.height,
        VerticalGravity::Center => z.y + (z.height - sub.height) * 0.5,
    };
    sub.position = Point::new(xpos, ypos);
}

pub fn estimate_text_width(text: &str, font_size: f64) -> f64 {
    let mut w = 0.0;
    for ch in text.chars() {
        let factor = match ch {
            ' ' => 0.28,
            'i' | 'l' | 'I' | '.' | ',' | ':' | ';' | '\'' | '!' => 0.3,
            'm' | 'w' | 'M' | 'W' => 0.8,
            c if c.is_ascii_uppercase() => 0.65,
            _ => 0.52,
        };
        w += font_size * factor;
    }
    w
}

pub fn measure_small_text(style: &JSeshStyle, text: &str) -> (f64, f64) {
    let font = style.small_text_font();
    (estimate_text_width(text, font.size), font.size)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::glyphs::{GlyphEntry, GlyphIndexData, GlyphIndexProvider};
    use crate::mdcreader::parse_mdc_model;

    fn sample_provider() -> GlyphIndexProvider {
        let mut canonical = HashMap::new();
        canonical.insert("i".into(), "M17".into());
        canonical.insert("n".into(), "N35".into());
        canonical.insert("t".into(), "X1".into());
        canonical.insert("p".into(), "Q3".into());
        canonical.insert("Htp".into(), "R4".into());
        canonical.insert("ra".into(), "N5".into());

        let mut glyphs = HashMap::new();
        glyphs.insert("A1".into(), GlyphEntry::Basic(13.0, 18.0));
        glyphs.insert("M17".into(), GlyphEntry::Basic(5.0, 18.0));
        glyphs.insert("N35".into(), GlyphEntry::Basic(18.0, 4.0));
        glyphs.insert("X1".into(), GlyphEntry::Basic(8.0, 5.0));
        glyphs.insert("Q3".into(), GlyphEntry::Basic(7.0, 7.0));
        glyphs.insert("R4".into(), GlyphEntry::Basic(18.0, 9.0));
        glyphs.insert("N5".into(), GlyphEntry::Basic(10.0, 10.0));

        GlyphIndexProvider::from_index(
            GlyphIndexData {
                format: 1,
                canonical,
                ligatures: vec![],
                glyphs,
            },
            None,
        )
    }

    #[test]
    fn lays_out_quadrats_cartouches_and_lines() {
        let provider = sample_provider();
        let drawer = HieroglyphDrawer::new(&provider).unwrap();
        let model = parse_mdc_model("i-Htp:t*p-!-<-ra-n->").unwrap();
        let style = JSeshStyle::default();
        let view = build_view(&model, &style, &drawer);
        assert!(view.width > 40.0);
        assert!(view.height > 40.0);
        assert_eq!(view.sub_views.len(), 4);
    }
}
