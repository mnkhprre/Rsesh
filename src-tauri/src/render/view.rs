//! View tree built by the JSesh layout engine: faithful Rust port of
//! `jsesh.render.view.MDCView` and `jsesh-js/packages/core/src/render/view.ts`.
//!
//! Coordinates are in points with the y-axis pointing down. Subviews are
//! always laid out left-to-right; right-to-left views are mirrored at draw time
//! via `MDCView::layout_to_drawing`.

use serde::{Deserialize, Serialize};

use crate::mdc::symbols::{CartoucheType, KerningAxis, PhilologyKind, RunningAnnotationKind};
use crate::model::{Hieroglyph, TopItemState, ZoneParameters};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TextDirection {
    LeftToRight,
    RightToLeft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TextOrientation {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ViewSide {
    Top,
    Bottom,
    Start,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// A 2D rectangle matching `java.awt.geom.Rectangle2D` / `Rect`.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn min_x(&self) -> f64 {
        self.x
    }

    pub fn min_y(&self) -> f64 {
        self.y
    }

    pub fn max_x(&self) -> f64 {
        self.x + self.width
    }

    pub fn max_y(&self) -> f64 {
        self.y + self.height
    }

    pub fn center_x(&self) -> f64 {
        self.x + self.width * 0.5
    }

    pub fn center_y(&self) -> f64 {
        self.y + self.height * 0.5
    }

    pub fn is_empty(&self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    pub fn union(&self, other: Rect) -> Rect {
        let x1 = self.min_x().min(other.min_x());
        let y1 = self.min_y().min(other.min_y());
        let x2 = self.max_x().max(other.max_x());
        let y2 = self.max_y().max(other.max_y());
        Rect::new(x1, y1, x2 - x1, y2 - y1)
    }

    /// Grows this rectangle to include `other` (`Rectangle2D.add`).
    pub fn add(&mut self, other: Rect) {
        let x1 = self.min_x().min(other.min_x());
        let y1 = self.min_y().min(other.min_y());
        let x2 = self.max_x().max(other.max_x());
        let y2 = self.max_y().max(other.max_y());
        self.x = x1;
        self.y = y1;
        self.width = x2 - x1;
        self.height = y2 - y1;
    }

    pub fn add_point(&mut self, px: f64, py: f64) {
        let x1 = self.min_x().min(px);
        let y1 = self.min_y().min(py);
        let x2 = self.max_x().max(px);
        let y2 = self.max_y().max(py);
        self.x = x1;
        self.y = y1;
        self.width = x2 - x1;
        self.height = y2 - y1;
    }
}

/// Owned, serializable descriptor of the model element rendered by an `MDCView`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "viewKind")]
pub enum ViewElement {
    HieroglyphicText,
    Zone {
        parameters: ZoneParameters,
    },
    ZoneContent,
    Cadrat {
        shading: u8,
        state: TopItemState,
    },
    HBox,
    SubCadrat,
    BasicItemList,
    Hieroglyph(Hieroglyph),
    Ligature,
    ComplexLigature,
    AbsoluteGroup,
    Overwrite,
    Stack,
    Insert,
    Kerning {
        axis: KerningAxis,
    },
    Cartouche {
        #[serde(rename = "type")]
        cartouche_type: CartoucheType,
        start_part: u8,
        end_part: u8,
        fill: bool,
    },
    Philology {
        philology_type: PhilologyKind,
    },
    AlphabeticText {
        script_code: String,
        text: String,
    },
    Superscript {
        text: String,
    },
    HRule {
        line_type: String,
        start_pos: i32,
        end_pos: i32,
    },
    RunningAnnotation {
        annotation_kind: RunningAnnotationKind,
        percent: i32,
        fill: bool,
    },
    LineBreak {
        spacing: i32,
    },
    PageBreak,
    Tab {
        stop: i32,
    },
    AbsoluteTab {
        stop_width: i32,
    },
    Comment,
}

/// A node in the laid-out JSesh view tree (`jsesh.render.view.MDCView`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MDCView {
    pub element: ViewElement,
    pub position: Point,
    pub width: f64,
    pub height: f64,
    pub x_scale: f64,
    pub y_scale: f64,
    pub angle: f64,
    pub delta_base_x: f64,
    pub delta_base_y: f64,
    pub x_stretchable: bool,
    pub y_stretchable: bool,
    pub direction: TextDirection,
    pub orientation: Option<TextOrientation>,
    pub separators: Vec<f64>,
    pub state: Option<TopItemState>,
    pub sub_views: Vec<MDCView>,
}

impl MDCView {
    pub fn new(element: ViewElement) -> Self {
        Self {
            element,
            position: Point::default(),
            width: 0.0,
            height: 0.0,
            x_scale: 1.0,
            y_scale: 1.0,
            angle: 0.0,
            delta_base_x: 0.0,
            delta_base_y: 0.0,
            x_stretchable: false,
            y_stretchable: false,
            direction: TextDirection::LeftToRight,
            orientation: None,
            separators: Vec::new(),
            state: None,
            sub_views: Vec::new(),
        }
    }

    pub fn add(&mut self, sub: MDCView) {
        self.sub_views.push(sub);
    }

    pub fn internal_width(&self) -> f64 {
        if self.x_scale == 0.0 {
            0.0
        } else {
            self.width / self.x_scale
        }
    }

    pub fn internal_height(&self) -> f64 {
        if self.y_scale == 0.0 {
            0.0
        } else {
            self.height / self.y_scale
        }
    }

    pub fn center_sub_views_horizontally(&mut self) {
        let iw = self.internal_width();
        for sub in &mut self.sub_views {
            sub.position.x = (iw - sub.width) * 0.5;
        }
    }

    pub fn center_sub_views_vertically(&mut self) {
        let ih = self.internal_height();
        for sub in &mut self.sub_views {
            sub.position.y = (ih - sub.height) * 0.5;
        }
    }

    pub fn distribute_from_top_to_bottom(&mut self) {
        let n = self.sub_views.len();
        if n > 1 {
            let min_h = self.sum_of_sub_views_heights();
            let inter_space = (self.internal_height() - min_h) / ((n - 1) as f64);
            let mut y = 0.0;
            for sub in &mut self.sub_views {
                sub.position.y = y;
                y += sub.height + inter_space;
            }
        }
    }

    pub fn distribute_horizontally(&mut self) {
        let n = self.sub_views.len();
        if n > 1 {
            let min_w = self.sum_of_sub_views_widths();
            let inter_space = (self.internal_width() - min_w) / ((n - 1) as f64);
            let mut x = 0.0;
            for sub in &mut self.sub_views {
                sub.reset_pos();
                sub.position.x = x;
                x += sub.width + inter_space;
            }
        }
    }

    pub fn fit_to_sub_views(&mut self, do_translate: bool) {
        self.width = 0.0;
        self.height = 0.0;
        if self.sub_views.is_empty() {
            return;
        }
        let mut area: Option<Rect> = None;
        for sub in &self.sub_views {
            let r = Rect::new(sub.position.x, sub.position.y, sub.width, sub.height);
            match &mut area {
                None => area = Some(r),
                Some(a) => a.add(r),
            }
        }
        let area = area.expect("non-empty sub_views");
        if do_translate {
            for sub in &mut self.sub_views {
                sub.position.x -= area.min_x();
                sub.position.y -= area.min_y();
            }
            self.width = area.width * self.x_scale;
            self.height = area.height * self.y_scale;
        } else {
            self.width = area.max_x() * self.x_scale;
            self.height = area.max_y() * self.y_scale;
        }
    }

    pub fn maximal_height_of_sub_view(&self) -> f64 {
        self.sub_views
            .iter()
            .fold(0.0_f64, |acc, v| acc.max(v.height))
    }

    pub fn maximal_width_of_sub_view(&self) -> f64 {
        self.sub_views
            .iter()
            .fold(0.0_f64, |acc, v| acc.max(v.width))
    }

    pub fn sum_of_sub_views_heights(&self) -> f64 {
        self.sub_views.iter().map(|v| v.height).sum()
    }

    pub fn sum_of_sub_views_widths(&self) -> f64 {
        self.sub_views.iter().map(|v| v.width).sum()
    }

    pub fn get_sub_view_bounds(&self, i: usize) -> Rect {
        let sub = &self.sub_views[i];
        self.layout_to_drawing(Rect::new(
            sub.position.x,
            sub.position.y,
            sub.width,
            sub.height,
        ))
    }

    /// Mirrors layout coordinates across `internal_width` for RTL views.
    pub fn layout_to_drawing(&self, area: Rect) -> Rect {
        if self.direction != TextDirection::RightToLeft {
            return area;
        }
        Rect::new(
            self.internal_width() - area.x - area.width,
            area.y,
            area.width,
            area.height,
        )
    }

    pub fn re_scale(&mut self, scale: f64) {
        self.x_scale *= scale;
        self.y_scale *= scale;
        self.width *= scale;
        self.height *= scale;
    }

    pub fn reset(&mut self) {
        self.width = 0.0;
        self.height = 0.0;
        self.x_scale = 1.0;
        self.y_scale = 1.0;
        self.angle = 0.0;
        self.x_stretchable = false;
        self.y_stretchable = false;
    }

    pub fn reset_pos(&mut self) {
        self.position.x = 0.0;
        self.position.y = 0.0;
    }

    pub fn scale_for_max_height(&mut self, max_height: f64) {
        if max_height > 0.0 && self.height > max_height {
            self.re_scale(max_height / self.height);
        }
    }

    pub fn scale_for_max_width(&mut self, max_width: f64) {
        if max_width > 0.0 && self.width > max_width {
            self.re_scale(max_width / self.width);
        }
    }

    pub fn scale_to_fit_dimensions(&mut self, wanted_width: f64, wanted_height: f64) {
        if self.width < wanted_width && self.height < wanted_height {
            return;
        }
        let scale_w = if self.width != 0.0 {
            wanted_width / self.width
        } else {
            1.0
        };
        let scale_h = if self.height != 0.0 {
            wanted_height / self.height
        } else {
            1.0
        };
        let s = scale_w.min(scale_h);
        self.x_scale = s;
        self.y_scale = s;
        self.width *= s;
        self.height *= s;
    }

    pub fn scale_to_width(&mut self, w: f64) {
        let iw = self.internal_width();
        if iw != 0.0 {
            self.x_scale = w / iw;
            self.width = w;
        } else {
            self.x_scale = 1.0;
            self.width = w;
        }
    }

    pub fn stack_top(&mut self, skip: f64) {
        let mut y = 0.0;
        for sub in &mut self.sub_views {
            sub.reset_pos();
            sub.position.y = y;
            y += sub.height + skip;
        }
        self.fit_to_sub_views(true);
    }

    pub fn stick_sub_views_to(&mut self, side: ViewSide) {
        let ih = self.internal_height();
        let w = self.width;
        for sub in &mut self.sub_views {
            match side {
                ViewSide::Bottom => sub.position.y = ih - sub.height,
                ViewSide::Top => sub.position.y = 0.0,
                ViewSide::End => sub.position.x = w - sub.width,
                ViewSide::Start => sub.position.x = 0.0,
            }
        }
    }
}
