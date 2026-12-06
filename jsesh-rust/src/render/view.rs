//! The view tree built by the layout (`jsesh.render.view.MDCView`).
//!
//! Coordinates are `f64` in layout points, with the y axis pointing down.
//! Subviews are always laid out from left to right; a right-to-left view is
//! mirrored when drawn via [`MDCView::layout_to_drawing`].

use crate::model::{
    Cadrat, Cartouche, DynamicTab, HRule, Hieroglyph, Insert, LineBreak, PageBreak,
    RunningAnnotation, TopItem, TopItemState, Zone,
};
use crate::shared_vocabulary::{KerningAxis, TextOrientation};
use crate::writer::to_mdc_top_item;

pub type TextDirection = crate::model::TextDirection;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// A 2D rectangle matching `java.awt.geom.Rectangle2D` / `Rect` in `view.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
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
        self.x + self.width / 2.0
    }

    pub fn center_y(&self) -> f64 {
        self.y + self.height / 2.0
    }

    pub fn is_empty(&self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    pub fn union(&self, r: Rect) -> Rect {
        let x1 = self.min_x().min(r.min_x());
        let y1 = self.min_y().min(r.min_y());
        Rect::new(
            x1,
            y1,
            self.max_x().max(r.max_x()) - x1,
            self.max_y().max(r.max_y()) - y1,
        )
    }

    pub fn add(&mut self, r: Rect) {
        self.set_from_diagonal(
            self.min_x().min(r.min_x()),
            self.min_y().min(r.min_y()),
            self.max_x().max(r.max_x()),
            self.max_y().max(r.max_y()),
        );
    }

    pub fn add_point(&mut self, x: f64, y: f64) {
        self.set_from_diagonal(
            self.min_x().min(x),
            self.min_y().min(y),
            self.max_x().max(x),
            self.max_y().max(y),
        );
    }

    fn set_from_diagonal(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) {
        self.x = x1;
        self.y = y1;
        self.width = x2 - x1;
        self.height = y2 - y1;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewSide {
    Top,
    Bottom,
    Start,
    End,
}

/// Resolved character of an alphabetic run (`AlphabeticCharacter` in TS).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlphabeticChar {
    pub mdc_script_code: String,
    pub script: crate::render::style::ScriptCode,
    pub code_point: u32,
    pub uppercase: bool,
    pub state: TopItemState,
}

impl AlphabeticChar {
    pub fn is_same_script_as(&self, other: &Self) -> bool {
        self.mdc_script_code == other.mdc_script_code
    }

    pub fn is_space(&self) -> bool {
        char::from_u32(self.code_point)
            .map(|c| c.is_whitespace())
            .unwrap_or(false)
    }
}

/// Resolved hieroglyph details used during layout and drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct HieroglyphViewInfo {
    pub model: Hieroglyph,
    pub symbol_code: i32,
    pub angle: i32,
    pub is_reversed: bool,
    pub scale: i32,
    pub is_wide: bool,
    pub small_text: String,
    pub explicit_x: f64,
    pub explicit_y: f64,
}

impl HieroglyphViewInfo {
    pub fn code(&self) -> &str {
        &self.model.sign_code.code
    }

    pub fn is_small_shading(&self) -> bool {
        matches!(
            self.symbol_code,
            crate::render::style::symbol_codes::FULLSHADE
                | crate::render::style::symbol_codes::VERTICALSHADE
                | crate::render::style::symbol_codes::HORIZONTALSHADE
                | crate::render::style::symbol_codes::QUATERSHADE
        )
    }

    pub fn has_modifier_boolean(&self, name: &str) -> bool {
        self.model
            .modifiers
            .iter()
            .any(|m| m.name == name && m.value.is_none())
    }

    pub fn modifier_integer(&self, name: &str) -> Option<i32> {
        self.model
            .modifiers
            .iter()
            .find(|m| m.name == name)
            .and_then(|m| m.value.as_deref())
            .and_then(|v| v.parse::<i32>().ok())
    }
}

/// What a view node represents in the document model.
#[derive(Debug, Clone, PartialEq)]
pub enum ViewModel {
    HieroglyphicText,
    Cadrat {
        model: Cadrat,
        embedded: bool,
    },
    HBox {
        kerning_axis: Option<KerningAxis>,
        is_wide: bool,
    },
    Hieroglyph(HieroglyphViewInfo),
    Ligature,
    AbsoluteGroup(Vec<(f64, f64)>),
    Overwrite,
    Insert(Insert),
    Stack,
    Kerning(KerningAxis),
    ComplexLigature,
    SubCadrat,
    BasicItemList,
    Cartouche(Cartouche),
    Philology(i32),
    AlphabeticCharacter(AlphabeticChar),
    MdcComment(String),
    Superscript(String),
    LineBreak(LineBreak),
    PageBreak(PageBreak),
    AbsoluteTab(u32),
    Tab(DynamicTab),
    HRule(HRule),
    RunningAnnotation(RunningAnnotation),
    Zone(Zone),
    ZoneContent(Zone),
}

impl ViewModel {
    /// Matches the `kind` string of `jsesh-js` `layout-cases.json` fixtures.
    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::HieroglyphicText => "HieroglyphicText",
            Self::Cadrat { .. } => "Cadrat",
            Self::HBox { .. } => "HBox",
            Self::Hieroglyph(_) => "Hieroglyph",
            Self::Ligature => "Ligature",
            Self::AbsoluteGroup(_) => "AbsoluteGroup",
            Self::Overwrite => "Overwrite",
            Self::Insert(_) => "Insert",
            Self::Stack => "Stack",
            Self::Kerning(_) => "Kerning",
            Self::ComplexLigature => "ComplexLigature",
            Self::SubCadrat => "SubCadrat",
            Self::BasicItemList => "BasicItemList",
            Self::Cartouche(_) => "Cartouche",
            Self::Philology(_) => "Philology",
            Self::AlphabeticCharacter(_) => "AlphabeticCharacter",
            Self::MdcComment(_) => "MdcComment",
            Self::Superscript(_) => "Superscript",
            Self::LineBreak(_) => "LineBreak",
            Self::PageBreak(_) => "PageBreak",
            Self::AbsoluteTab(_) => "AbsoluteTab",
            Self::Tab(_) => "Tab",
            Self::HRule(_) => "HRule",
            Self::RunningAnnotation(_) => "RunningAnnotation",
            Self::Zone(_) => "Zone",
            Self::ZoneContent(_) => "ZoneContent",
        }
    }

    pub fn follows_quadrat_direction(&self) -> bool {
        !matches!(
            self,
            Self::HieroglyphicText
                | Self::Zone(_)
                | Self::ZoneContent(_)
                | Self::LineBreak(_)
                | Self::PageBreak(_)
                | Self::Tab(_)
                | Self::AbsoluteTab(_)
                | Self::HRule(_)
                | Self::RunningAnnotation(_)
                | Self::AlphabeticCharacter(_)
                | Self::MdcComment(_)
                | Self::Superscript(_)
        )
    }

    pub fn state(&self) -> TopItemState {
        match self {
            Self::Cadrat { model, .. } => model.state,
            Self::Hieroglyph(h) => h.model.state,
            Self::Insert(i) => i.state,
            Self::Cartouche(c) => c.state,
            Self::AlphabeticCharacter(c) => c.state,
            Self::LineBreak(b) => b.state,
            Self::PageBreak(b) => b.state,
            Self::Tab(t) => t.state,
            Self::HRule(r) => r.state,
            Self::RunningAnnotation(a) => a.state,
            _ => TopItemState::default(),
        }
    }

    pub fn set_state(&mut self, state: TopItemState) {
        match self {
            Self::Cadrat { model, .. } => model.state = state,
            Self::Hieroglyph(h) => h.model.state = state,
            Self::Insert(i) => i.state = state,
            Self::Cartouche(c) => c.state = state,
            Self::AlphabeticCharacter(c) => c.state = state,
            Self::LineBreak(b) => b.state = state,
            Self::PageBreak(b) => b.state = state,
            Self::Tab(t) => t.state = state,
            Self::HRule(r) => r.state = state,
            Self::RunningAnnotation(a) => a.state = state,
            _ => {}
        }
    }

    pub fn kerning_axis(&self) -> Option<KerningAxis> {
        match self {
            Self::Kerning(axis) => Some(*axis),
            Self::HBox { kerning_axis, .. } => *kerning_axis,
            Self::Cadrat { model, .. } => model.get_kerning_axis(),
            _ => None,
        }
    }
}

/// Extension helpers on `Cadrat` / `HBox` needed by layout and view construction.
pub trait CadratExt {
    fn lone_cartouche(&self) -> Option<&Cartouche>;
    fn get_kerning_axis(&self) -> Option<KerningAxis>;
    fn is_wide(&self) -> bool;
}

impl CadratExt for Cadrat {
    fn lone_cartouche(&self) -> Option<&Cartouche> {
        if self.h_boxes.is_empty() {
            if self.children.len() != 1 {
                return None;
            }
            return match &self.children[0] {
                TopItem::Cartouche(c) => Some(c),
                _ => None,
            };
        }
        if self.h_boxes.len() != 1 {
            return None;
        }
        let b = &self.h_boxes[0];
        if b.elements.len() != 1 {
            return None;
        }
        match &b.elements[0] {
            TopItem::Cartouche(c) => Some(c),
            _ => None,
        }
    }

    fn get_kerning_axis(&self) -> Option<KerningAxis> {
        let mut axis = None;
        if self.h_boxes.is_empty() {
            return None;
        }
        for b in &self.h_boxes {
            if b.elements.is_empty() {
                return None;
            }
            for e in &b.elements {
                match e {
                    TopItem::Kerning(k) => axis = Some(k.axis),
                    _ => return None,
                }
            }
        }
        axis
    }

    fn is_wide(&self) -> bool {
        self.h_boxes.iter().any(|b| {
            if b.elements.len() != 1 {
                return false;
            }
            match &b.elements[0] {
                TopItem::Hieroglyph(h) => h.modifiers.iter().any(|m| m.name == "l" && m.value.is_none()),
                _ => false,
            }
        })
    }
}

/// Check if an element has non-empty MdC representation (helper for annotation attributes).
pub fn top_item_debug_code(item: &TopItem) -> String {
    to_mdc_top_item(item)
}

#[derive(Debug, Clone, PartialEq)]
pub struct MDCView {
    pub model: ViewModel,
    pub angle: f64,
    pub delta_base_x: f64,
    pub delta_base_y: f64,
    pub x_stretchable: bool,
    pub y_stretchable: bool,
    pub direction: TextDirection,
    pub orientation: Option<TextOrientation>,
    pub separators: Vec<f64>,
    pub natural_length: f64,
    pub position: Point,
    pub subviews: Vec<MDCView>,
    pub width: f64,
    pub height: f64,
    pub x_scale: f64,
    pub y_scale: f64,
}

impl MDCView {
    pub fn new(model: ViewModel) -> Self {
        Self {
            model,
            angle: 0.0,
            delta_base_x: 0.0,
            delta_base_y: 0.0,
            x_stretchable: false,
            y_stretchable: false,
            direction: TextDirection::LeftToRight,
            orientation: None,
            separators: Vec::new(),
            natural_length: f64::NAN,
            position: Point::default(),
            subviews: Vec::new(),
            width: 0.0,
            height: 0.0,
            x_scale: 1.0,
            y_scale: 1.0,
        }
    }

    pub fn is_filling(&self) -> bool {
        !self.natural_length.is_nan()
    }

    pub fn internal_width(&self) -> f64 {
        self.width / self.x_scale
    }

    pub fn internal_height(&self) -> f64 {
        self.height / self.y_scale
    }

    pub fn center_subview_horizontally(&mut self) {
        let iw = self.internal_width();
        for sub in &mut self.subviews {
            sub.position.x = (iw - sub.width) / 2.0;
        }
    }

    pub fn center_subviews_vertically(&mut self) {
        let ih = self.internal_height();
        for sub in &mut self.subviews {
            sub.position.y = (ih - sub.height) / 2.0;
        }
    }

    pub fn distribute_from_top_to_bottom(&mut self) {
        let n = self.subviews.len();
        if n > 1 {
            let min_h = self.sum_of_subviews_heights();
            let inter_space = (self.internal_height() - min_h) / (n - 1) as f64;
            let mut y = 0.0;
            for v in &mut self.subviews {
                v.position.y = y;
                y += v.height + inter_space;
            }
        }
    }

    pub fn distribute_horizontally(&mut self) {
        let n = self.subviews.len();
        if n > 1 {
            let min_w = self.sum_of_subviews_widths();
            let inter_space = (self.internal_width() - min_w) / (n - 1) as f64;
            let mut x = 0.0;
            for v in &mut self.subviews {
                v.reset_pos();
                v.position.x = x;
                x += v.width + inter_space;
            }
        }
    }

    pub fn fit_to_subviews(&mut self, do_translate: bool) {
        self.width = 0.0;
        self.height = 0.0;
        if self.subviews.is_empty() {
            return;
        }
        let mut area: Option<Rect> = None;
        for sub in &self.subviews {
            let r = Rect::new(sub.position.x, sub.position.y, sub.width, sub.height);
            match &mut area {
                None => area = Some(r),
                Some(a) => a.add(r),
            }
        }
        let a = area.unwrap();
        if do_translate {
            for sub in &mut self.subviews {
                sub.position.x -= a.min_x();
                sub.position.y -= a.min_y();
            }
            self.width = a.width * self.x_scale;
            self.height = a.height * self.y_scale;
        } else {
            self.width = a.max_x() * self.x_scale;
            self.height = a.max_y() * self.y_scale;
        }
    }

    pub fn maximal_height_of_subview(&self) -> f64 {
        self.subviews.iter().map(|v| v.height).fold(0.0, f64::max)
    }

    pub fn maximal_width_of_subview(&self) -> f64 {
        self.subviews.iter().map(|v| v.width).fold(0.0, f64::max)
    }

    pub fn sum_of_subviews_heights(&self) -> f64 {
        self.subviews.iter().map(|v| v.height).sum()
    }

    pub fn sum_of_subviews_widths(&self) -> f64 {
        self.subviews.iter().map(|v| v.width).sum()
    }

    pub fn get_subview_bounds(&self, i: usize) -> Rect {
        let sub = &self.subviews[i];
        self.layout_to_drawing(Rect::new(
            sub.position.x,
            sub.position.y,
            sub.width,
            sub.height,
        ))
    }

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
        self.position = Point::default();
    }

    pub fn scale_for_max_height(&mut self, max_height: f64) {
        if max_height == 0.0 {
            return;
        }
        if self.height > max_height {
            self.re_scale(max_height / self.height);
        }
    }

    pub fn scale_for_max_width(&mut self, max_width: f64) {
        if max_width == 0.0 {
            return;
        }
        if self.width > max_width {
            self.re_scale(max_width / self.width);
        }
    }

    pub fn scale_to_fit_dimensions(&mut self, wanted_width: f64, wanted_height: f64) {
        if self.width < wanted_width && self.height < wanted_height {
            return;
        }
        let mut zone_scale_w = 1.0;
        let mut zone_scale_h = 1.0;
        if self.width != 0.0 {
            zone_scale_w = wanted_width / self.width;
        }
        if self.height != 0.0 {
            zone_scale_h = wanted_height / self.height;
        }
        let s = zone_scale_h.min(zone_scale_w);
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

    pub fn set_subviews_to_height(&mut self) {
        let h = self.internal_height();
        for v in &mut self.subviews {
            if matches!(v.model, ViewModel::SubCadrat) {
                v.height = h;
                v.distribute_from_top_to_bottom();
            }
        }
        self.stick_subviews_to(ViewSide::Bottom);
    }

    pub fn stack_top(&mut self, skip: f64) {
        let mut y = 0.0;
        for v in &mut self.subviews {
            v.reset_pos();
            v.position.y = y;
            y += v.height + skip;
        }
        self.fit_to_subviews(true);
    }

    pub fn stick_subviews_to(&mut self, side: ViewSide) {
        let ih = self.internal_height();
        let w = self.width;
        for v in &mut self.subviews {
            match side {
                ViewSide::Bottom => v.position.y = ih - v.height,
                ViewSide::Top => v.position.y = 0.0,
                ViewSide::End => v.position.x = w - v.width,
                ViewSide::Start => v.position.x = 0.0,
            }
        }
    }
}
