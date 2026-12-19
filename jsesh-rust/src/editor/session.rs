//! The editing state machine: no DOM, no drawing (`jsesh-editor` `EditorSession`).

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::editor::arrows::{ArrowCommand, ArrowContext, ArrowKeyPolicy};
use crate::editor::tabs::{edit_tab_line, move_tab_in_line, set_tab_alignment_in_line};
use crate::io::{SignIdManager, SignIdPolicy};
use crate::mdcreader::{
    parse_mdc_body_with_options, parse_mdc_structural_with_options,
    parse_mdc_structural_with_recovery, MdcDialect,
};
use crate::model::{
    AlphabeticText, Cadrat, Cartouche, DynamicTab, HBox, HieroglyphicText, LineAlignment,
    LineBreak, PageBreak, Superscript, TextDirection, TextOrientation, TopItem, TopItemState,
};
use crate::writer::{to_mdc_top_item, to_mdc_with_options};

const MAX_UNDO: usize = 200;

/// Keyboard input mode matching JSesh's editor workflow modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InputMode {
    #[default]
    Hieroglyphs,
    Latin,
    Italic,
    Bold,
    Transliteration,
    UppercaseTransliteration,
    LineNumber,
}

impl InputMode {
    pub fn script_code(self) -> Option<&'static str> {
        match self {
            Self::Latin => Some("l"),
            Self::Italic => Some("i"),
            Self::Bold => Some("b"),
            Self::Transliteration | Self::UppercaseTransliteration => Some("t"),
            Self::Hieroglyphs | Self::LineNumber => None,
        }
    }

    pub fn from_str_lossy(value: &str) -> Option<Self> {
        let normalized = value
            .trim()
            .to_ascii_uppercase()
            .replace('-', "_");
        match normalized.as_str() {
            "HIEROGLYPHS" | "HIEROGLYPH" | "MDC" => Some(Self::Hieroglyphs),
            "LATIN" => Some(Self::Latin),
            "ITALIC" => Some(Self::Italic),
            "BOLD" => Some(Self::Bold),
            "TRANSLITERATION" => Some(Self::Transliteration),
            "UPPERCASE_TRANSLITERATION" | "UPPERCASETRANSLITERATION" => {
                Some(Self::UppercaseTransliteration)
            }
            "LINE_NUMBER" | "LINENUMBER" => Some(Self::LineNumber),
            _ => None,
        }
    }
}

/// What the session needs to know about a key press.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyInput {
    pub key: String,
    #[serde(default)]
    pub ctrl_key: bool,
    #[serde(default)]
    pub meta_key: bool,
    #[serde(default)]
    pub shift_key: bool,
    #[serde(default)]
    pub alt_key: bool,
}

/// Cursor granularity (`Quadrat` vs `Inner`, matching `CaretGranularity`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CaretGranularity {
    #[default]
    Quadrat,
    Inner,
}

/// Fill state of the cartouche(s) targeted by the caret or selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CartoucheFillState {
    #[default]
    None,
    Off,
    On,
    Mixed,
}

/// Snapshot of the session state exposed to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorState {
    pub mdc: String,
    pub code: String,
    pub separator: String,
    pub caret: usize,
    pub length: usize,
    pub selection: usize,
    pub selection_start: usize,
    pub selection_end: usize,
    pub error: Option<String>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub input_mode: InputMode,
    pub caret_path: Vec<usize>,
    pub inner_cursor: bool,
    pub in_zone: bool,
    pub in_cartouche: bool,
    pub cartouche_fill: CartoucheFillState,
    pub has_sign_at_caret: bool,
    pub line_mdc: String,
    pub line_alignment: Option<LineAlignment>,
    pub caret_right_to_left: bool,
    pub caret_vertical: bool,
    pub sign_ids_numbered: bool,
    pub max_sign_id: i32,
    pub philology_is_sign: bool,
    pub original_coordinates: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentLoadOutcome {
    pub applied: bool,
    pub had_parse_errors: bool,
    pub parse_errors: Vec<String>,
    pub sign_ids_numbered: bool,
    pub max_sign_id: i32,
    pub philology_is_sign: bool,
}

/// Style options relevant to editing (`text_direction`, `text_orientation`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorOptions {
    pub text_direction: Option<TextDirection>,
    pub text_orientation: Option<TextOrientation>,
}

/// What a session command changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditorChange {
    pub layout: bool,
}

/// Proposes candidate MdC texts for a typed code, preferred one first.
pub type PossibilityProvider = Arc<dyn Fn(&str) -> Vec<String> + Send + Sync>;

#[derive(Debug, Clone)]
struct Retry {
    code: String,
    candidates: Vec<String>,
    index: usize,
    separator: String,
    scope_path: Vec<usize>,
    start: usize,
    end: usize,
    inner_caret_path: Option<Vec<usize>>,
}

#[derive(Debug, Clone)]
struct Snapshot {
    text: HieroglyphicText,
    caret_path: Vec<usize>,
    sign_ids: SignIdManager,
}

pub struct EditorSession {
    text: HieroglyphicText,
    caret_path: Vec<usize>,
    mark_path: Option<Vec<usize>>,
    granularity: CaretGranularity,
    code: String,
    separator: String,
    error: Option<String>,
    options: EditorOptions,
    input_mode: InputMode,
    pub arrow_policy: ArrowKeyPolicy,
    undo_stack: Vec<Snapshot>,
    redo_stack: Vec<Snapshot>,
    retry: Option<Retry>,
    last_choices: HashMap<String, (Vec<String>, usize)>,
    possibilities: PossibilityProvider,
    sign_ids: SignIdManager,
    philology_is_sign: bool,
}

impl Default for EditorSession {
    fn default() -> Self {
        Self::new()
    }
}

impl EditorSession {
    pub fn new() -> Self {
        Self {
            text: HieroglyphicText::default(),
            caret_path: vec![0],
            mark_path: None,
            granularity: CaretGranularity::Quadrat,
            code: String::new(),
            separator: " ".to_string(),
            error: None,
            options: EditorOptions::default(),
            input_mode: InputMode::Hieroglyphs,
            arrow_policy: ArrowKeyPolicy::default(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            retry: None,
            last_choices: HashMap::new(),
            possibilities: Arc::new(|code| vec![code.to_string()]),
            sign_ids: SignIdManager::new(SignIdPolicy::Unmanaged),
            philology_is_sign: true,
        }
    }

    pub fn set_possibilities(&mut self, provider: PossibilityProvider) {
        self.possibilities = provider;
    }

    pub fn sign_ids(&self) -> &SignIdManager {
        &self.sign_ids
    }

    pub fn sign_ids_mut(&mut self) -> &mut SignIdManager {
        &mut self.sign_ids
    }

    pub fn philology_is_sign(&self) -> bool {
        self.philology_is_sign
    }

    pub fn set_philology_is_sign(&mut self, value: bool) {
        self.philology_is_sign = value;
    }

    pub fn state(&self) -> EditorState {
        let (_, start, end) = self.effective_scope_selection();
        let scope_len = self.active_scope_items().len();
        EditorState {
            mdc: to_mdc_with_options(&self.text, self.philology_is_sign),
            code: self.code.clone(),
            separator: self.separator.clone(),
            caret: self.caret(),
            length: scope_len,
            selection: end - start,
            selection_start: start,
            selection_end: end,
            error: self.error.clone(),
            can_undo: !self.undo_stack.is_empty(),
            can_redo: !self.redo_stack.is_empty(),
            input_mode: self.input_mode,
            caret_path: self.caret_path.clone(),
            inner_cursor: self.granularity == CaretGranularity::Inner,
            in_zone: self.in_zone(),
            in_cartouche: self.in_cartouche(),
            cartouche_fill: self.cartouche_fill_at_caret(),
            has_sign_at_caret: self.has_sign_at_caret(),
            line_mdc: self.current_line_mdc(),
            line_alignment: self.get_line_alignment_at_caret(),
            caret_right_to_left: self.text_direction_at_caret() == TextDirection::RightToLeft,
            caret_vertical: self.text_orientation_at_caret() == TextOrientation::Vertical,
            sign_ids_numbered: self.sign_ids.is_numbered(),
            max_sign_id: self.sign_ids.max_id(),
            philology_is_sign: self.philology_is_sign,
            original_coordinates: self.original_document_coordinates(),
        }
    }

    /// Original-document line number coordinates (`|...`) at or before the caret
    /// in document order, entering zones (`HieroglyphicText.getOriginalDocumentCoordinates`).
    pub fn original_document_coordinates(&self) -> String {
        last_line_number_before(&self.text.top_items, &[], Some(&self.caret_path))
            .unwrap_or_default()
    }

    pub fn text(&self) -> &HieroglyphicText {
        &self.text
    }

    pub fn caret(&self) -> usize {
        let scope_len = self.active_scope_path().len();
        let items_len = self.active_scope_items().len();
        self.caret_path
            .get(scope_len)
            .copied()
            .unwrap_or(0)
            .min(items_len)
    }

    pub fn caret_path(&self) -> &[usize] {
        &self.caret_path
    }

    pub fn mark(&self) -> Option<usize> {
        let m = self.mark_path.as_ref()?;
        let scope = self.active_scope_path();
        if m.len() == scope.len() + 1 && m[..scope.len()] == scope[..] {
            Some(m[scope.len()])
        } else {
            None
        }
    }

    pub fn mark_path(&self) -> Option<&[usize]> {
        self.mark_path.as_deref()
    }

    pub fn inner_cursor(&self) -> bool {
        self.granularity == CaretGranularity::Inner
    }

    pub fn set_inner_cursor(&mut self, enabled: bool) -> EditorChange {
        let next = if enabled {
            CaretGranularity::Inner
        } else {
            CaretGranularity::Quadrat
        };
        if self.granularity == next {
            return EditorChange { layout: false };
        }
        self.granularity = next;
        if !enabled {
            let snapped = canonicalize_path(&self.text, &self.caret_path, self.granularity);
            if snapped != self.caret_path {
                self.caret_path = snapped;
                self.mark_path = None;
            } else if let Some(mark) = self.mark_path.as_ref() {
                if canonicalize_path(&self.text, mark, self.granularity) != *mark {
                    self.mark_path = None;
                }
            }
        }
        self.retry = None;
        EditorChange { layout: true }
    }

    pub fn is_in_scope_gap(&self) -> bool {
        self.caret_path.len() == self.active_scope_path().len() + 1
    }

    pub fn active_scope_path(&self) -> Vec<usize> {
        active_scope_prefix(&self.text, &self.caret_path)
    }

    pub fn active_scope_items(&self) -> &[TopItem] {
        resolve_scope_items(&self.text, &self.active_scope_path()).unwrap_or(&self.text.top_items)
    }

    pub fn innermost_zone_path(&self) -> Option<Vec<usize>> {
        innermost_zone_prefix(&self.text, &self.caret_path)
    }

    pub fn in_zone(&self) -> bool {
        self.innermost_zone_path().is_some()
    }

    pub fn in_cartouche(&self) -> bool {
        in_cartouche_prefix(&self.text, &self.caret_path)
    }

    /// Target `(scope_path, start, end)` for cartouche fill operations:
    /// active selection if non-empty, else enclosing lone cartouche if caret
    /// is inside one, else the item before/at caret.
    pub(crate) fn cartouche_fill_targets(&self) -> Option<(Vec<usize>, usize, usize)> {
        let (scope_path, start, end) = self.effective_scope_selection();
        if end > start {
            return Some((scope_path, start, end));
        }
        if !scope_path.is_empty() {
            let len = scope_path.len();
            if scope_path[len - 1] == 0 {
                if len >= 4 {
                    let parent = &scope_path[..len - 4];
                    let idx = scope_path[len - 4];
                    let r = scope_path[len - 3];
                    let e = scope_path[len - 2];
                    if r == 0
                        && e == 0
                        && resolve_scope_items(&self.text, parent)
                            .and_then(|items| items.get(idx))
                            .is_some_and(|item| {
                                matches!(item, TopItem::Cadrat(_)) && lone_cartouche(item).is_some()
                            })
                    {
                        return Some((parent.to_vec(), idx, idx + 1));
                    }
                }
                if len >= 2 {
                    let parent = &scope_path[..len - 2];
                    let idx = scope_path[len - 2];
                    if resolve_scope_items(&self.text, parent)
                        .and_then(|items| items.get(idx))
                        .is_some_and(|item| matches!(item, TopItem::Cartouche(_)))
                    {
                        return Some((parent.to_vec(), idx, idx + 1));
                    }
                }
            }
        }
        if self.is_in_scope_gap() {
            let c = self.caret();
            if c > 0 {
                return Some((scope_path, c - 1, c));
            }
            return None;
        }
        let len = resolve_scope_items(&self.text, &scope_path)?.len();
        let q = self.caret();
        if q < len {
            Some((scope_path, q, q + 1))
        } else {
            None
        }
    }

    pub fn cartouche_fill_at_caret(&self) -> CartoucheFillState {
        let Some((scope_path, start, end)) = self.cartouche_fill_targets() else {
            return CartoucheFillState::None;
        };
        let Some(items) = resolve_scope_items(&self.text, &scope_path) else {
            return CartoucheFillState::None;
        };
        let Some(slice) = items.get(start..end) else {
            return CartoucheFillState::None;
        };
        let mut saw_on = false;
        let mut saw_off = false;
        for item in slice {
            if let Some(cart) = lone_cartouche(item) {
                if cart.fill {
                    saw_on = true;
                } else {
                    saw_off = true;
                }
            }
        }
        match (saw_on, saw_off) {
            (false, false) => CartoucheFillState::None,
            (false, true) => CartoucheFillState::Off,
            (true, false) => CartoucheFillState::On,
            (true, true) => CartoucheFillState::Mixed,
        }
    }

    pub fn replace_current_line(&mut self, items: &[TopItem]) {
        self.clear_code();
        self.retry = None;
        self.error = None;
        let (scope_path, start, end) = self.current_line_bounds();
        self.save_for_undo();
        let removed = resolve_scope_items(&self.text, &scope_path)
            .map(|s| s[start..end].to_vec())
            .unwrap_or_default();
        let mut prepared = items.to_vec();
        self.sign_ids.prepare_replacement(&removed, &mut prepared);
        if let Some(scope_items) = resolve_scope_items_mut(&mut self.text, &scope_path) {
            scope_items.splice(start..end, prepared.iter().cloned());
        }
        let trailing_break = usize::from(prepared.last().is_some_and(TopItem::is_break));
        let mut next = scope_path;
        next.push(start + prepared.len().saturating_sub(trailing_break));
        self.caret_path = canonicalize_path(&self.text, &next, self.granularity);
        self.mark_path = None;
    }

    pub fn current_line_bounds(&self) -> (Vec<usize>, usize, usize) {
        let scope_path = self.active_scope_path();
        let items = resolve_scope_items(&self.text, &scope_path).unwrap_or(&self.text.top_items);
        let caret = self.caret();
        let (start, mut end) = crate::editor::tabs::line_bounds(items, caret);
        if end < items.len() && items[end].is_break() {
            end += 1;
        }
        (scope_path, start, end)
    }

    pub fn current_line_mdc(&self) -> String {
        let (scope_path, start, end) = self.current_line_bounds();
        let Some(items) = resolve_scope_items(&self.text, &scope_path) else {
            return String::new();
        };
        if start >= end {
            return String::new();
        }
        let slice = HieroglyphicText {
            top_items: items[start..end].to_vec(),
            metadata: crate::model::ModelMetadata::default(),
        };
        to_mdc_with_options(&slice, self.philology_is_sign)
            .trim_end_matches(['\r', '\n'])
            .replace(['\r', '\n'], " ")
    }

    pub fn has_sign_at_caret(&self) -> bool {
        let (scope_path, start, end) = self.effective_scope_selection();
        let items = resolve_scope_items(&self.text, &scope_path).unwrap_or(&self.text.top_items);
        if end > start {
            return items[start..end].iter().any(item_contains_sign);
        }
        if self.is_in_scope_gap() {
            let c = self.caret();
            return c > 0 && items.get(c - 1).is_some_and(item_contains_sign);
        }
        let q = self.caret();
        items.get(q).is_some_and(item_contains_sign)
    }

    /// Target `(scope_path, start, end)` for selection-or-previous mutations.
    pub fn target_slice_in_scope(&self) -> Option<(Vec<usize>, usize, usize)> {
        let (scope_path, start, end) = self.effective_scope_selection();
        if end > start {
            return Some((scope_path, start, end));
        }
        if self.is_in_scope_gap() {
            let c = self.caret();
            if c > 0 {
                return Some((scope_path, c - 1, c));
            }
            return None;
        }
        let len = resolve_scope_items(&self.text, &scope_path)?.len();
        let q = self.caret();
        if q < len {
            Some((scope_path, q, q + 1))
        } else {
            None
        }
    }

    pub fn options(&self) -> EditorOptions {
        self.options
    }

    pub fn is_vertical(&self) -> bool {
        self.options.text_orientation == Some(TextOrientation::Vertical)
    }

    pub fn is_right_to_left(&self) -> bool {
        self.options.text_direction == Some(TextDirection::RightToLeft)
    }

    /// Enclosing zones around the caret, innermost first.
    fn enclosing_zones(&self) -> Vec<&crate::model::Zone> {
        self.enclosing_zones_at_path(&self.caret_path)
    }

    fn enclosing_zones_at_path(&self, path: &[usize]) -> Vec<&crate::model::Zone> {
        let mut zones = Vec::new();
        let mut current: &[TopItem] = &self.text.top_items;
        let mut idx = 0usize;
        while idx + 1 < path.len() {
            let item_idx = path[idx];
            let Some(item) = current.get(item_idx) else {
                break;
            };
            match item {
                TopItem::Zone(z) if path.get(idx + 1) == Some(&0) => {
                    zones.push(z);
                    current = &z.content.items;
                    idx += 2;
                }
                TopItem::Cartouche(c) if path.get(idx + 1) == Some(&0) => {
                    current = &c.text.top_items;
                    idx += 2;
                }
                TopItem::SubCadrat(s)
                    if idx + 4 < path.len() && path.get(idx + 1..idx + 4) == Some(&[0, 0, 0]) =>
                {
                    current = &s.content;
                    idx += 4;
                }
                TopItem::Philology(p)
                    if idx + 4 < path.len() && path.get(idx + 1..idx + 4) == Some(&[0, 0, 0]) =>
                {
                    current = &p.content;
                    idx += 4;
                }
                TopItem::Insert(ins)
                    if idx + 4 < path.len()
                        && path.get(idx + 1..idx + 3) == Some(&[0, 0])
                        && path[idx + 3] <= 1 =>
                {
                    current = if path[idx + 3] == 0 {
                        &ins.first_items
                    } else {
                        &ins.second_items
                    };
                    idx += 4;
                }
                TopItem::Stack(st)
                    if idx + 4 < path.len()
                        && path.get(idx + 1..idx + 3) == Some(&[0, 0])
                        && path[idx + 3] <= 1 =>
                {
                    current = if path[idx + 3] == 0 {
                        &st.first_items
                    } else {
                        &st.second_items
                    };
                    idx += 4;
                }
                TopItem::Cadrat(cad) if idx + 4 < path.len() => {
                    let r = path[idx + 1];
                    let e = path[idx + 2];
                    let slot = path[idx + 3];
                    let Some(el) = (if !cad.h_boxes.is_empty() {
                        cad.h_boxes.get(r).and_then(|hb| hb.elements.get(e))
                    } else if r == 0 {
                        cad.children.get(e)
                    } else {
                        None
                    }) else {
                        break;
                    };
                    match el {
                        TopItem::Cartouche(cart) if slot == 0 => current = &cart.text.top_items,
                        TopItem::SubCadrat(sub) if slot == 0 => current = &sub.content,
                        TopItem::Philology(p) if slot == 0 => current = &p.content,
                        TopItem::Insert(ins) if slot <= 1 => {
                            current = if slot == 0 {
                                &ins.first_items
                            } else {
                                &ins.second_items
                            };
                        }
                        TopItem::Stack(st) if slot <= 1 => {
                            current = if slot == 0 {
                                &st.first_items
                            } else {
                                &st.second_items
                            };
                        }
                        _ => break,
                    }
                    idx += 4;
                }
                _ => break,
            }
        }
        zones.reverse();
        zones
    }

    /// Effective text orientation at the caret, matching `JMDCEditorWorkflow.getTextOrientationAtCaret`.
    pub fn text_orientation_at_caret(&self) -> TextOrientation {
        for zone in self.enclosing_zones() {
            for (name, val) in zone.properties.layout_settings.iter().rev() {
                if name == "layout" {
                    if let crate::layout_settings::SettingValue::Orientation(o) = *val {
                        return match o {
                            crate::layout_settings::LayoutOrientation::Horizontal => {
                                TextOrientation::Horizontal
                            }
                            crate::layout_settings::LayoutOrientation::Vertical => {
                                TextOrientation::Vertical
                            }
                        };
                    }
                }
            }
        }
        self.options
            .text_orientation
            .unwrap_or(TextOrientation::Horizontal)
    }

    /// Effective text direction at a specific path, matching `VisualArrowKeyPolicy.directionAt`.
    pub fn text_direction_at_path(&self, path: &[usize]) -> TextDirection {
        for zone in self.enclosing_zones_at_path(path) {
            for (name, val) in zone.properties.layout_settings.iter().rev() {
                if name == "dir" {
                    if let crate::layout_settings::SettingValue::Direction(d) = *val {
                        return match d {
                            crate::layout_settings::LayoutDirection::LeftToRight => {
                                TextDirection::LeftToRight
                            }
                            crate::layout_settings::LayoutDirection::RightToLeft => {
                                TextDirection::RightToLeft
                            }
                        };
                    }
                }
            }
        }
        self.options
            .text_direction
            .unwrap_or(TextDirection::LeftToRight)
    }

    /// Effective text direction at the caret, matching `JMDCEditorWorkflow.getTextDirectionAtCaret`.
    pub fn text_direction_at_caret(&self) -> TextDirection {
        self.text_direction_at_path(&self.caret_path)
    }

    pub fn arrow_context(&self) -> ArrowContext {
        ArrowContext {
            is_right_to_left: self.text_direction_at_caret() == TextDirection::RightToLeft,
            is_vertical: self.text_orientation_at_caret() == TextOrientation::Vertical,
        }
    }

    pub fn set_options(&mut self, options: EditorOptions) -> EditorChange {
        if let Some(dir) = options.text_direction {
            self.options.text_direction = Some(dir);
        }
        if let Some(orient) = options.text_orientation {
            self.options.text_orientation = Some(orient);
        }
        self.retry = None;
        EditorChange { layout: true }
    }

    /// Replaces the whole text from MdC. Returns `false` if `mdc` cannot be parsed.
    pub fn set_mdc(&mut self, mdc: &str, undoable: bool) -> bool {
        let Ok(mut text) = parse_mdc_structural_with_options(
            mdc,
            MdcDialect::Other,
            self.philology_is_sign,
        ) else {
            return false;
        };
        let removed = self.text.top_items.clone();
        self.sign_ids.prepare_replacement(&removed, &mut text.top_items);
        self.set_text(text, undoable);
        true
    }

    /// Loads a document MdC body using JSesh dialect rules, optional line-by-line
    /// recovery, and `SignIdManager` adoption (`SignIdPolicy::Strip` unless IDs
    /// or `JSesh_max_sign_id` are present).
    pub fn set_document_mdc(
        &mut self,
        body: &str,
        dialect: MdcDialect,
        philology_is_sign: bool,
        max_sign_id_from_header: Option<i32>,
        recover_on_error: bool,
        undoable: bool,
    ) -> DocumentLoadOutcome {
        let (mut text, had_errors, errors) = if recover_on_error {
            let recovered = parse_mdc_structural_with_recovery(body, dialect, philology_is_sign);
            (recovered.text, recovered.had_errors, recovered.errors)
        } else {
            match parse_mdc_body_with_options(body, dialect, philology_is_sign) {
                Ok(t) => (t, false, Vec::new()),
                Err(err) => {
                    let msg = match err {
                        crate::model::ModelError::ParserError(s)
                        | crate::model::ModelError::InvalidMdCCode(s) => s,
                        crate::model::ModelError::ObserverNotFound => {
                            "Observer not found".to_string()
                        }
                    };
                    self.error = Some(msg.clone());
                    return DocumentLoadOutcome {
                        applied: false,
                        had_parse_errors: true,
                        parse_errors: vec![msg],
                        sign_ids_numbered: self.sign_ids.is_numbered(),
                        max_sign_id: self.sign_ids.max_id(),
                        philology_is_sign: self.philology_is_sign,
                    };
                }
            }
        };
        let mut manager = SignIdManager::new(SignIdPolicy::Strip);
        if let Some(max) = max_sign_id_from_header {
            manager.set_from_header(max);
        }
        manager.adopt(&mut text);
        self.sign_ids = manager;
        self.philology_is_sign = philology_is_sign;
        self.set_text(text, undoable);
        DocumentLoadOutcome {
            applied: true,
            had_parse_errors: had_errors,
            parse_errors: errors,
            sign_ids_numbered: self.sign_ids.is_numbered(),
            max_sign_id: self.sign_ids.max_id(),
            philology_is_sign: self.philology_is_sign,
        }
    }

    /// Re-applies the current `SignIdManager` policy over the whole text in an undoable edit.
    pub fn replace_whole_text_preserving_sign_ids(&mut self) -> EditorChange {
        self.clear_code();
        self.retry = None;
        self.error = None;
        self.save_for_undo();
        let removed = self.text.top_items.clone();
        let mut prepared = self.text.top_items.clone();
        self.sign_ids.prepare_replacement(&removed, &mut prepared);
        self.text.top_items = prepared;
        self.caret_path = canonicalize_path(&self.text, &self.caret_path, self.granularity);
        self.mark_path = None;
        EditorChange { layout: true }
    }

    pub fn set_text(&mut self, text: HieroglyphicText, undoable: bool) -> EditorChange {
        if undoable {
            self.save_for_undo();
        }
        self.caret_path = vec![text.top_items.len()];
        self.text = text;
        self.mark_path = None;
        self.clear_code();
        self.error = None;
        self.retry = None;
        EditorChange { layout: true }
    }

    /// Replaces the whole text while preserving/setting an explicit `caret_path`.
    pub fn replace_text_with_path(
        &mut self,
        text: HieroglyphicText,
        caret_path: Vec<usize>,
        undoable: bool,
    ) -> EditorChange {
        if undoable {
            self.save_for_undo();
        }
        self.text = text;
        self.caret_path = canonicalize_path(&self.text, &caret_path, self.granularity);
        self.mark_path = None;
        self.clear_code();
        self.error = None;
        self.retry = None;
        EditorChange { layout: true }
    }

    /// Replaces the whole text in a single undoable step while keeping the
    /// active caret path and selection mark valid.
    pub fn replace_text_preserving_selection(&mut self, text: HieroglyphicText) -> EditorChange {
        self.clear_code();
        self.retry = None;
        self.error = None;
        self.save_for_undo();
        self.text = text;
        self.caret_path = canonicalize_path(&self.text, &self.caret_path, self.granularity);
        if let Some(mark) = &self.mark_path {
            let canonical_mark = canonicalize_path(&self.text, mark, self.granularity);
            self.mark_path = if canonical_mark == self.caret_path {
                None
            } else {
                Some(canonical_mark)
            };
        }
        EditorChange { layout: true }
    }

    pub fn set_error(&mut self, error: Option<String>) {
        self.error = error;
    }

    pub fn input_mode(&self) -> InputMode {
        self.input_mode
    }

    pub fn set_input_mode(&mut self, mode: InputMode) -> EditorChange {
        let mut layout = false;
        if mode != InputMode::Hieroglyphs && !self.code.is_empty() {
            layout = self.accept_separator(" ").layout;
        }
        self.input_mode = mode;
        self.retry = None;
        EditorChange { layout }
    }

    pub fn insert_next_line_number(&mut self) -> EditorChange {
        let flushed = if !self.code.is_empty() {
            self.accept_separator(" ").layout
        } else {
            false
        };
        let prev = last_line_number_before(&self.text.top_items, &[], Some(&self.caret_path));
        let next_text = match prev {
            Some(ref s) if !s.trim().is_empty() => increment_line_number(s),
            _ => "1".to_string(),
        };
        let item = TopItem::Superscript(Superscript {
            text: next_text,
            state: TopItemState::default(),
        });
        let (_, change) = self.insert_items(&[item]);
        EditorChange {
            layout: flushed || change.layout,
        }
    }

    // ---- Commands

    pub fn insert_sign(&mut self, code: &str) -> EditorChange {
        if !self.code.is_empty() {
            let sep = self.separator.clone();
            self.accept_separator(&sep);
        }
        self.code = code.to_string();
        self.accept(" ", false, false)
    }

    pub fn selected_items(&self) -> Vec<TopItem> {
        let (scope_path, start, end) = self.effective_scope_selection();
        if end <= start {
            return Vec::new();
        }
        let mut items = resolve_scope_items(&self.text, &scope_path)
            .and_then(|s| s.get(start..end))
            .map(|s| s.to_vec())
            .unwrap_or_default();
        crate::embedded_signs::strip_sid_in_items(&mut items);
        items
    }

    pub fn insert_items(&mut self, items: &[TopItem]) -> (bool, EditorChange) {
        let flushed = if !self.code.is_empty() {
            self.accept_separator(" ").layout
        } else {
            false
        };
        if items.is_empty() {
            self.clear_code();
            self.retry = None;
            return (false, EditorChange { layout: flushed });
        }
        if items.iter().any(TopItem::is_break)
            && !scope_allows_breaks(&self.text, &self.effective_scope_selection().0)
        {
            self.clear_code();
            self.retry = None;
            return (false, EditorChange { layout: flushed });
        }
        self.save_for_undo();
        if !self.is_in_scope_gap() && items.iter().all(is_cadrat_groupable) {
            if self.try_inner_insert_items(items) {
                self.clear_code();
                self.error = None;
                self.retry = None;
                return (true, EditorChange { layout: true });
            }
        }
        self.snap_to_scope_after_quadrat_if_inner();
        self.replace_selection(items);
        self.clear_code();
        self.error = None;
        self.retry = None;
        (true, EditorChange { layout: true })
    }

    pub fn insert_mdc(&mut self, mdc: &str) -> EditorChange {
        let flushed = if !self.code.is_empty() {
            self.accept_separator(" ").layout
        } else {
            false
        };
        let Some(items) = self.read(mdc) else {
            self.retry = None;
            return EditorChange { layout: flushed };
        };
        if items.iter().any(TopItem::is_break)
            && !scope_allows_breaks(&self.text, &self.effective_scope_selection().0)
        {
            self.clear_code();
            self.retry = None;
            return EditorChange { layout: flushed };
        }
        self.save_for_undo();
        if !self.is_in_scope_gap() && items.iter().all(is_cadrat_groupable) {
            if self.try_inner_insert_items(&items) {
                self.clear_code();
                self.retry = None;
                return EditorChange { layout: true };
            }
        }
        self.snap_to_scope_after_quadrat_if_inner();
        self.replace_selection(&items);
        self.clear_code();
        self.retry = None;
        EditorChange { layout: true }
    }

    /// Inserts plain text at the caret as alphabetic runs in the active mode's
    /// script (Latin in hieroglyphs/line-number modes), converting `\r\n`,
    /// `\n`, and `\r` to `LineBreak` (`JMDCEditorWorkflow.insertPlainText`).
    pub fn insert_plain_text(&mut self, text: &str) -> EditorChange {
        let flushed = if !self.code.is_empty() {
            self.accept_separator(" ").layout
        } else {
            false
        };
        let script = self.input_mode.script_code().unwrap_or("l");
        let lines = split_plain_text_lines(text);
        let mut items = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            if i > 0 {
                items.push(TopItem::LineBreak(LineBreak::default()));
            }
            if !line.is_empty() {
                items.push(TopItem::AlphabeticText(AlphabeticText {
                    text: (*line).to_string(),
                    script: Some(script.to_string()),
                    state: TopItemState::default(),
                }));
            }
        }
        if items.is_empty() {
            self.clear_code();
            self.error = None;
            self.retry = None;
            return EditorChange { layout: flushed };
        }
        if items.iter().any(TopItem::is_break)
            && !scope_allows_breaks(&self.text, &self.effective_scope_selection().0)
        {
            self.clear_code();
            self.retry = None;
            return EditorChange { layout: flushed };
        }
        self.save_for_undo();
        self.snap_to_scope_after_quadrat_if_inner();
        self.replace_selection(&items);
        self.clear_code();
        self.error = None;
        self.retry = None;
        EditorChange { layout: true }
    }

    pub fn group(&mut self, separator: &str) -> EditorChange {
        if !self.code.is_empty() {
            self.accept_separator(" ");
        }
        if !self.is_in_scope_gap() {
            self.snap_to_scope_after_quadrat_if_inner();
        }
        let (scope_path, start, end) = if self.mark_path.is_none() {
            let c = self.caret();
            (self.active_scope_path(), c.saturating_sub(2), c)
        } else {
            self.effective_scope_selection()
        };
        let slice = resolve_scope_items(&self.text, &scope_path)
            .map(|items| items[start..end].to_vec())
            .unwrap_or_default();
        let Some(group) = self.build_group(&slice, separator) else {
            return EditorChange { layout: false };
        };
        self.save_for_undo();
        self.replace_range_in_scope(&scope_path, start, end, &group);
        self.retry = None;
        EditorChange { layout: true }
    }

    pub fn cartouche(&mut self) -> EditorChange {
        if !self.code.is_empty() {
            self.accept_separator(" ");
        }
        let Some((scope_path, start, end)) = self.target_slice_in_scope() else {
            return EditorChange { layout: false };
        };
        let inner = resolve_scope_items(&self.text, &scope_path)
            .map(|items| {
                items[start..end]
                    .iter()
                    .map(item_mdc)
                    .collect::<Vec<_>>()
                    .join("-")
            })
            .unwrap_or_default();
        let Some(items) = self.read(&format!("<-{inner}->")) else {
            return EditorChange { layout: false };
        };
        self.save_for_undo();
        self.replace_range_in_scope(&scope_path, start, end, &items);
        self.retry = None;
        EditorChange { layout: true }
    }

    pub fn toggle_red(&mut self) -> EditorChange {
        let Some((scope_path, start, end)) = self.target_slice_in_scope() else {
            return EditorChange { layout: false };
        };
        let Some(current_red) = resolve_scope_items(&self.text, &scope_path)
            .and_then(|items| items.get(start..end))
            .and_then(first_paintable_red_in_slice)
        else {
            return EditorChange { layout: false };
        };
        self.save_for_undo();
        if let Some(scope_items) = resolve_scope_items_mut(&mut self.text, &scope_path) {
            set_paintable_red_in_slice(&mut scope_items[start..end], !current_red);
        }
        self.retry = None;
        EditorChange { layout: true }
    }

    // ---- Dynamic tabs (`%tab`)

    pub fn insert_tab(&mut self) -> EditorChange {
        if !self.code.is_empty() {
            self.accept_separator(" ");
        }
        self.snap_to_scope_after_quadrat_if_inner();
        self.save_for_undo();
        self.replace_selection(&[TopItem::Tab(DynamicTab::default())]);
        self.clear_code();
        self.retry = None;
        EditorChange { layout: true }
    }

    pub fn move_tab_to_next_stop(&mut self) -> bool {
        self.change_tab_line(|line, pos| move_tab_in_line(line, pos, 1))
    }

    pub fn move_tab_to_previous_stop(&mut self) -> bool {
        self.change_tab_line(|line, pos| move_tab_in_line(line, pos, -1))
    }

    pub fn set_tab_alignment(&mut self, alignment: LineAlignment) -> bool {
        self.change_tab_line(|line, pos| set_tab_alignment_in_line(line, pos, alignment))
    }

    pub fn get_line_alignment_at_caret(&self) -> Option<LineAlignment> {
        let lines_scope = self.lines_scope_path();
        let items = resolve_scope_items(&self.text, &lines_scope)?;
        let ends = self.selected_line_ends(&lines_scope, items);
        let mut found: Option<LineAlignment> = None;
        for end in ends {
            let alignment = alignment_of_line_ending_at(items, end);
            match found {
                None => found = Some(alignment),
                Some(prev) if prev == alignment => {}
                Some(_) => return None,
            }
        }
        found
    }

    pub fn set_line_alignment(&mut self, alignment: LineAlignment) -> bool {
        if !self.code.is_empty() {
            self.accept_separator(" ");
        }
        let lines_scope = self.lines_scope_path();
        let (first, replaced_end, replacement) = {
            let Some(items) = resolve_scope_items(&self.text, &lines_scope) else {
                return false;
            };
            let size = items.len();
            let ends = self.selected_line_ends(&lines_scope, items);
            let Some(&first_end) = ends.first() else {
                return false;
            };
            let last_end = *ends.last().unwrap_or(&first_end);
            let first = scope_line_start(items, first_end);
            let replaced_end = (last_end + 1).min(size);
            let mut updated = items[first..replaced_end].to_vec();
            let mut changed = false;
            for &end in &ends {
                if end < size {
                    let old = &updated[end - first];
                    if break_alignment(old) != Some(alignment) {
                        if let Some(next_break) = with_break_alignment(old, alignment) {
                            updated[end - first] = next_break;
                            changed = true;
                        }
                    }
                }
            }
            if last_end == size {
                let prev_break = scope_line_start(items, last_end).checked_sub(1);
                let inherited = match prev_break {
                    None => LineAlignment::Start,
                    Some(prev) if prev >= first => {
                        break_alignment(&updated[prev - first]).unwrap_or(LineAlignment::Start)
                    }
                    Some(prev) => break_alignment(&items[prev]).unwrap_or(LineAlignment::Start),
                };
                if inherited != alignment {
                    updated.push(TopItem::LineBreak(LineBreak {
                        alignment,
                        ..LineBreak::default()
                    }));
                    changed = true;
                }
            }
            if !changed {
                return false;
            }
            (first, replaced_end, updated)
        };

        self.save_for_undo();
        if let Some(items) = resolve_scope_items_mut(&mut self.text, &lines_scope) {
            items.splice(first..replaced_end, replacement);
        }
        self.separator = " ".to_string();
        self.retry = None;
        true
    }

    pub fn insert_new_line(&mut self) -> EditorChange {
        let flushed = if !self.code.is_empty() {
            self.accept_separator(" ").layout
        } else {
            false
        };
        let target_scope = self.effective_scope_selection().0;
        if !scope_allows_breaks(&self.text, &target_scope) {
            self.clear_code();
            self.retry = None;
            return EditorChange { layout: flushed };
        }
        let alignment = self.alignment_for_new_break();
        self.save_for_undo();
        self.snap_to_scope_after_quadrat_if_inner();
        self.replace_selection(&[TopItem::LineBreak(LineBreak {
            alignment,
            ..LineBreak::default()
        })]);
        self.clear_code();
        self.retry = None;
        EditorChange { layout: true }
    }

    pub fn insert_page_break(&mut self) -> EditorChange {
        let flushed = if !self.code.is_empty() {
            self.accept_separator(" ").layout
        } else {
            false
        };
        let target_scope = self.effective_scope_selection().0;
        if !scope_allows_breaks(&self.text, &target_scope) {
            self.clear_code();
            self.retry = None;
            return EditorChange { layout: flushed };
        }
        if !self.lines_scope_path().is_empty() {
            return self.insert_new_line();
        }
        let alignment = self.alignment_for_new_break();
        self.save_for_undo();
        self.snap_to_scope_after_quadrat_if_inner();
        self.replace_selection(&[TopItem::PageBreak(PageBreak {
            alignment,
            ..PageBreak::default()
        })]);
        self.clear_code();
        self.retry = None;
        EditorChange { layout: true }
    }

    fn lines_scope_path(&self) -> Vec<usize> {
        if self.mark_path.is_some() {
            let (common_scope, _, _) = self.effective_scope_selection();
            nearest_zone_scope(&self.text, &common_scope)
        } else {
            nearest_zone_scope(&self.text, &self.caret_path)
        }
    }

    fn selected_line_ends(&self, lines_scope: &[usize], items: &[TopItem]) -> Vec<usize> {
        let size = items.len();
        let a = self
            .caret_path
            .get(lines_scope.len())
            .copied()
            .unwrap_or(0)
            .min(size);
        let b = self
            .mark_path
            .as_ref()
            .map(|m| m.get(lines_scope.len()).copied().unwrap_or(0).min(size))
            .unwrap_or(a);
        let min = a.min(b);
        let mut max = a.max(b);
        if max > min && items[max - 1].is_break() {
            max -= 1;
        }
        let mut ends = Vec::new();
        let mut gap = min;
        loop {
            let end = scope_line_end(items, gap);
            ends.push(end);
            if end >= size || end + 1 > max {
                break;
            }
            gap = end + 1;
        }
        ends
    }

    fn alignment_for_new_break(&self) -> LineAlignment {
        let lines_scope = self.lines_scope_path();
        let Some(items) = resolve_scope_items(&self.text, &lines_scope) else {
            return LineAlignment::Start;
        };
        let gap = self
            .caret_path
            .get(lines_scope.len())
            .copied()
            .unwrap_or(0)
            .min(items.len());
        alignment_of_line_ending_at(items, scope_line_end(items, gap))
    }

    fn change_tab_line<F>(&mut self, change: F) -> bool
    where
        F: FnOnce(&[TopItem], usize) -> Option<Vec<TopItem>>,
    {
        if !self.code.is_empty() {
            self.accept_separator(" ");
        }
        self.snap_to_scope_after_quadrat_if_inner();
        let scope_path = self.active_scope_path();
        let caret = self.caret();
        let mark = self.mark();
        let edit = {
            let Some(scope_items) = resolve_scope_items(&self.text, &scope_path) else {
                return false;
            };
            let Some(edit) = edit_tab_line(scope_items, caret, mark, change) else {
                return false;
            };
            edit
        };
        self.save_for_undo();
        if let Some(scope_items) = resolve_scope_items_mut(&mut self.text, &scope_path) {
            scope_items.splice(edit.start..edit.end, edit.items);
        }
        self.separator = " ".to_string();
        self.retry = None;
        true
    }

    pub fn undo(&mut self) -> Option<EditorChange> {
        self.swap_with_undo(true)
    }

    pub fn redo(&mut self) -> Option<EditorChange> {
        self.swap_with_undo(false)
    }

    // ---- Typing, as in JSesh

    pub fn accept_separator(&mut self, separator: &str) -> EditorChange {
        self.accept(separator, true, separator == " ")
    }

    fn accept(&mut self, separator: &str, propose: bool, cycle: bool) -> EditorChange {
        let mut next_retry: Option<Retry> = None;
        if !self.code.is_empty() {
            let candidates = if propose {
                let c = (self.possibilities)(&self.code);
                if c.is_empty() {
                    vec![self.code.clone()]
                } else {
                    c
                }
            } else {
                vec![self.code.clone()]
            };
            let initial_index = if propose && candidates.len() > 1 {
                self.last_choices
                    .get(&self.code)
                    .filter(|(cached, idx)| *cached == candidates && *idx < candidates.len())
                    .map(|(_, idx)| *idx)
                    .unwrap_or(0)
            } else {
                0
            };
            let first = candidates[initial_index].clone();
            let Some(items) = self.read(&first) else {
                self.retry = None;
                return EditorChange { layout: false };
            };
            self.save_for_undo();
            if !self.is_in_scope_gap() && items.iter().all(is_cadrat_groupable) {
                let orig_caret_path = self.caret_path.clone();
                if self.try_inner_insert_items(&items) {
                    let prev_sep = self.separator.clone();
                    let typed_code = std::mem::take(&mut self.code);
                    // Inner positions do not retain `:`, `*`, or `&` as pending separators.
                    self.separator = " ".to_string();
                    self.retry = if cycle && candidates.len() > 1 {
                        Some(Retry {
                            code: typed_code,
                            candidates,
                            index: initial_index,
                            separator: prev_sep,
                            scope_path: Vec::new(),
                            start: 0,
                            end: 0,
                            inner_caret_path: Some(orig_caret_path),
                        })
                    } else {
                        None
                    };
                    return EditorChange { layout: true };
                }
            }
            self.snap_to_scope_after_quadrat_if_inner();
            let (scope_path, start, end) = self.effective_scope_selection();
            let prev_sep = self.separator.clone();
            self.insert_and_group_in_scope(&scope_path, start, end, &items, &prev_sep);
            let typed_code = std::mem::take(&mut self.code);
            if cycle && candidates.len() > 1 {
                next_retry = Some(Retry {
                    code: typed_code,
                    candidates,
                    index: initial_index,
                    separator: prev_sep,
                    scope_path,
                    start,
                    end,
                    inner_caret_path: None,
                });
            }
        } else if self.separator != " " {
            if self.is_in_scope_gap() {
                self.save_for_undo();
                let prev_sep = self.separator.clone();
                let scope_path = self.active_scope_path();
                self.group_before_caret_in_scope(&scope_path, &prev_sep);
            }
        }
        self.separator = if self.is_in_scope_gap() {
            separator.to_string()
        } else {
            " ".to_string()
        };
        self.retry = next_retry;
        EditorChange { layout: true }
    }

    pub fn next_possibility(&mut self) -> bool {
        let Some(retry) = &self.retry else {
            return false;
        };
        if retry.candidates.is_empty() {
            return false;
        }
        let next_index = (retry.index + 1) % retry.candidates.len();
        self.select_possibility(next_index)
    }

    /// Prepares the interactive possibility grid (`Shift+Space`).
    ///
    /// Commits any pending code first (with cycling enabled), then returns all
    /// candidate MdC strings and the active index when multiple possibilities exist.
    pub fn prepare_choice_of_possibility(&mut self) -> Option<(Vec<String>, usize, bool)> {
        if self.input_mode != InputMode::Hieroglyphs {
            return None;
        }
        let mut layout_changed = false;
        if !self.code.is_empty() {
            layout_changed = self.accept(" ", true, true).layout;
        }
        if !self.code.is_empty() || self.separator != " " {
            return None;
        }
        let retry = self.retry.as_ref()?;
        if retry.candidates.len() < 2 || self.undo_stack.is_empty() {
            return None;
        }
        Some((retry.candidates.clone(), retry.index, layout_changed))
    }

    /// Replaces the currently retried insertion with `retry.candidates[index]`,
    /// preserving the active `Retry` state so further selections or `Space` cycling continue cleanly.
    pub fn select_possibility(&mut self, index: usize) -> bool {
        let Some(mut retry) = self.retry.clone() else {
            return false;
        };
        if index >= retry.candidates.len() {
            return false;
        }
        if index == retry.index {
            self.last_choices
                .insert(retry.code.clone(), (retry.candidates.clone(), index));
            return true;
        }
        let Some(previous) = self.undo_stack.last().cloned() else {
            return false;
        };
        let Some(items) = self.read(&retry.candidates[index]) else {
            return true;
        };
        self.text = previous.text;
        self.sign_ids = previous.sign_ids;
        if let Some(orig_caret_path) = &retry.inner_caret_path {
            self.caret_path = canonicalize_path(&self.text, orig_caret_path, self.granularity);
            self.mark_path = None;
            if !self.try_inner_insert_items(&items) {
                self.snap_to_scope_after_quadrat_if_inner();
                let (scope_path, start, end) = self.effective_scope_selection();
                self.insert_and_group_in_scope(&scope_path, start, end, &items, &retry.separator);
            }
        } else {
            self.insert_and_group_in_scope(
                &retry.scope_path,
                retry.start,
                retry.end,
                &items,
                &retry.separator,
            );
        }
        retry.index = index;
        self.last_choices
            .insert(retry.code.clone(), (retry.candidates.clone(), index));
        self.retry = Some(retry);
        true
    }

    pub fn clear_retry(&mut self) {
        self.retry = None;
    }

    pub fn type_character(&mut self, character: &str) -> EditorChange {
        self.code.push_str(character);
        self.error = None;
        self.retry = None;
        EditorChange { layout: false }
    }

    pub fn escape(&mut self) -> EditorChange {
        self.clear_code();
        self.mark_path = None;
        self.retry = None;
        EditorChange { layout: false }
    }

    pub fn backspace(&mut self) -> Option<EditorChange> {
        if !self.code.is_empty() {
            self.code.pop();
            self.retry = None;
            return Some(EditorChange { layout: false });
        }
        if self.separator != " " {
            self.separator = " ".to_string();
            self.retry = None;
            return Some(EditorChange { layout: false });
        }
        if !self.is_in_scope_gap() {
            self.save_for_undo();
            if self.try_inner_delete(true) {
                self.retry = None;
                return Some(EditorChange { layout: true });
            }
            self.undo_stack.pop();
            return None;
        }
        if self.mark_path.is_some() {
            self.save_for_undo();
            self.replace_selection(&[]);
        } else {
            let scope_path = self.active_scope_path();
            let c = self.caret();
            if c > 0 {
                let idx = c - 1;
                let (is_single_char_alpha, is_single_char_sup) = {
                    let items = resolve_scope_items(&self.text, &scope_path)?;
                    (
                        matches!(
                            items.get(idx),
                            Some(TopItem::AlphabeticText(a))
                                if a.script.as_deref() != Some("+") && !a.text.is_empty()
                        ),
                        matches!(
                            items.get(idx),
                            Some(TopItem::Superscript(s)) if !s.text.is_empty()
                        ),
                    )
                };
                self.save_for_undo();
                if is_single_char_alpha {
                    let mut remove_item = false;
                    if let Some(items) = resolve_scope_items_mut(&mut self.text, &scope_path) {
                        if let Some(TopItem::AlphabeticText(a)) = items.get_mut(idx) {
                            a.text.pop();
                            if a.script.as_deref() == Some("t") && a.text.ends_with('^') {
                                a.text.pop();
                            }
                            remove_item = a.text.is_empty();
                        }
                    }
                    if remove_item {
                        self.replace_range_in_scope(&scope_path, idx, c, &[]);
                    }
                } else if is_single_char_sup {
                    let mut remove_item = false;
                    if let Some(items) = resolve_scope_items_mut(&mut self.text, &scope_path) {
                        if let Some(TopItem::Superscript(s)) = items.get_mut(idx) {
                            s.text.pop();
                            remove_item = s.text.is_empty();
                        }
                    }
                    if remove_item {
                        self.replace_range_in_scope(&scope_path, idx, c, &[]);
                    }
                } else {
                    self.replace_range_in_scope(&scope_path, idx, c, &[]);
                }
            } else {
                return None;
            }
        }
        self.retry = None;
        Some(EditorChange { layout: true })
    }

    pub fn delete(&mut self) -> Option<EditorChange> {
        if !self.code.is_empty() || self.separator != " " {
            return None;
        }
        if !self.is_in_scope_gap() {
            self.save_for_undo();
            if self.try_inner_delete(false) {
                self.retry = None;
                return Some(EditorChange { layout: true });
            }
            self.undo_stack.pop();
            return None;
        }
        if self.mark_path.is_some() {
            self.save_for_undo();
            self.replace_selection(&[]);
        } else {
            let scope_path = self.active_scope_path();
            let c = self.caret();
            let len = resolve_scope_items(&self.text, &scope_path)?.len();
            if c < len {
                self.save_for_undo();
                if let Some(items) = resolve_scope_items_mut(&mut self.text, &scope_path) {
                    items.remove(c);
                }
            } else {
                return None;
            }
        }
        self.retry = None;
        Some(EditorChange { layout: true })
    }

    fn type_alphabetic_char(&mut self, character: &str) -> EditorChange {
        self.snap_to_scope_after_quadrat_if_inner();
        let script = self.input_mode.script_code().unwrap_or("l").to_string();
        let chunk = if self.input_mode == InputMode::UppercaseTransliteration {
            format!("^{character}")
        } else {
            character.to_string()
        };
        self.save_for_undo();
        if self.mark_path.is_some() {
            let item = TopItem::AlphabeticText(AlphabeticText {
                text: chunk,
                script: Some(script),
                state: TopItemState::default(),
            });
            self.replace_selection(&[item]);
        } else {
            let scope_path = self.active_scope_path();
            let c = self.caret();
            let appended = c > 0
                && resolve_scope_items(&self.text, &scope_path)
                    .and_then(|items| items.get(c - 1))
                    .is_some_and(|item| {
                        matches!(
                            item,
                            TopItem::AlphabeticText(a) if a.script.as_deref() == Some(script.as_str())
                        )
                    });
            if appended {
                if let Some(items) = resolve_scope_items_mut(&mut self.text, &scope_path) {
                    if let Some(TopItem::AlphabeticText(a)) = items.get_mut(c - 1) {
                        a.text.push_str(&chunk);
                    }
                }
            } else {
                let item = TopItem::AlphabeticText(AlphabeticText {
                    text: chunk,
                    script: Some(script),
                    state: TopItemState::default(),
                });
                self.replace_range_in_scope(&scope_path, c, c, &[item]);
            }
        }
        if self.input_mode == InputMode::UppercaseTransliteration {
            self.input_mode = InputMode::Transliteration;
        }
        self.error = None;
        self.retry = None;
        EditorChange { layout: true }
    }

    fn type_line_number_char(&mut self, character: &str) -> EditorChange {
        self.snap_to_scope_after_quadrat_if_inner();
        self.save_for_undo();
        if self.mark_path.is_some() {
            let item = TopItem::Superscript(Superscript {
                text: character.to_string(),
                state: TopItemState::default(),
            });
            self.replace_selection(&[item]);
        } else {
            let scope_path = self.active_scope_path();
            let c = self.caret();
            let appended = c > 0
                && resolve_scope_items(&self.text, &scope_path)
                    .and_then(|items| items.get(c - 1))
                    .is_some_and(|item| matches!(item, TopItem::Superscript(_)));
            if appended {
                if let Some(items) = resolve_scope_items_mut(&mut self.text, &scope_path) {
                    if let Some(TopItem::Superscript(s)) = items.get_mut(c - 1) {
                        s.text.push_str(character);
                    }
                }
            } else {
                let item = TopItem::Superscript(Superscript {
                    text: character.to_string(),
                    state: TopItemState::default(),
                });
                self.replace_range_in_scope(&scope_path, c, c, &[item]);
            }
        }
        self.error = None;
        self.retry = None;
        EditorChange { layout: true }
    }

    /// Handles a key press. Returns `(handled, change)`.
    pub fn handle_key(&mut self, e: &KeyInput) -> (bool, Option<EditorChange>) {
        let key = e.key.as_str();
        if ((e.ctrl_key && !e.alt_key) || (e.alt_key && !e.ctrl_key))
            && !e.meta_key
            && matches!(key, "ArrowLeft" | "ArrowRight")
        {
            return (true, Some(self.move_word_key(key, e.shift_key)));
        }
        if e.ctrl_key || e.meta_key {
            let lower = key.to_ascii_lowercase();
            match lower.as_str() {
                "z" if !e.alt_key => {
                    let change = if e.shift_key {
                        self.redo()
                    } else {
                        self.undo()
                    };
                    return (true, change);
                }
                "y" if !e.shift_key && !e.alt_key => return (true, self.redo()),
                "a" if !e.shift_key && !e.alt_key => return (true, Some(self.select_all())),
                _ => return (false, None),
            }
        }
        if let Some(change) = self.move_key(key, e.shift_key) {
            return (true, Some(change));
        }
        if self.input_mode != InputMode::Hieroglyphs {
            match key {
                "Backspace" => return (true, self.backspace()),
                "Delete" => return (true, self.delete()),
                "Escape" => return (true, Some(self.escape())),
                "Enter" if e.shift_key && !e.alt_key => return (true, Some(self.insert_page_break())),
                "Enter" if !e.alt_key => return (true, Some(self.insert_new_line())),
                _ => {}
            }
            if key == "^" && self.input_mode == InputMode::Transliteration && !e.alt_key {
                self.input_mode = InputMode::UppercaseTransliteration;
                self.error = None;
                self.retry = None;
                return (true, Some(EditorChange { layout: false }));
            }
            if key.chars().count() == 1 && !e.alt_key {
                let change = if self.input_mode == InputMode::LineNumber {
                    self.type_line_number_char(key)
                } else {
                    self.type_alphabetic_char(key)
                };
                return (true, Some(change));
            }
            return (false, None);
        }
        match key {
            "Backspace" => return (true, self.backspace()),
            "Delete" => return (true, self.delete()),
            "Escape" => return (true, Some(self.escape())),
            " " => {
                if self.code.is_empty() && self.separator == " " && self.next_possibility() {
                    return (true, Some(EditorChange { layout: true }));
                }
                return (true, Some(self.accept_separator(" ")));
            }
            "Enter" if e.shift_key && !e.alt_key => return (true, Some(self.insert_page_break())),
            "-" | "Enter" => return (true, Some(self.accept(" ", true, false))),
            ":" | "*" | "&" => return (true, Some(self.accept_separator(key))),
            "!" => return (true, Some(self.insert_new_line())),
            "," if !e.alt_key => {
                self.code = "Ff1".to_string();
                self.error = None;
                self.retry = None;
                return (true, Some(EditorChange { layout: false }));
            }
            _ => {}
        }
        if key.chars().count() == 1 && !e.alt_key {
            return (true, Some(self.type_character(key)));
        }
        (false, None)
    }

    // ---- Moving

    pub fn cursor_next_word(&mut self) -> EditorChange {
        self.move_word_to_boundary(true, false)
    }

    pub fn cursor_previous_word(&mut self) -> EditorChange {
        self.move_word_to_boundary(false, false)
    }

    pub fn expand_selection_by_word(&mut self, forward: bool) -> EditorChange {
        self.move_word_to_boundary(forward, true)
    }

    pub fn move_word_key(&mut self, key: &str, extend: bool) -> EditorChange {
        if !matches!(key, "ArrowLeft" | "ArrowRight") {
            return EditorChange { layout: false };
        }
        let ctx = self.arrow_context();
        let forward = self.arrow_policy.is_word_move_forward(key == "ArrowLeft", &ctx);
        self.move_word_to_boundary(forward, extend)
    }

    fn move_word_to_boundary(&mut self, forward: bool, extend: bool) -> EditorChange {
        let flushed = if !self.code.is_empty() {
            self.accept_separator(" ").layout
        } else {
            false
        };
        if !self.is_in_scope_gap() {
            self.snap_to_scope_after_quadrat_if_inner();
        }
        let scope_path = self.active_scope_path();
        let items = resolve_scope_items(&self.text, &scope_path).unwrap_or(&self.text.top_items);
        let local = self.caret().min(items.len());
        let next_local = if forward {
            next_word_index(items, local)
        } else {
            previous_word_index(items, local)
        };
        let mut target_path = scope_path;
        target_path.push(next_local);
        let moved = self.move_caret_path(target_path, extend);
        EditorChange {
            layout: flushed || moved.layout,
        }
    }

    pub fn move_key(&mut self, key: &str, extend: bool) -> Option<EditorChange> {
        if key.starts_with("Arrow") {
            let ctx = self.arrow_context();
            let command = self.arrow_policy.resolve(key, &ctx)?;
            let target_path = match command {
                ArrowCommand::Next | ArrowCommand::Previous => {
                    let delta = if command == ArrowCommand::Next { 1 } else { -1 };
                    let normal = self.adjacent_stop_path(delta);
                    if matches!(self.arrow_policy, ArrowKeyPolicy::Visual)
                        && !ctx.is_vertical
                        && matches!(key, "ArrowLeft" | "ArrowRight")
                    {
                        self.zone_boundary_target(
                            &normal,
                            key == "ArrowRight",
                            command == ArrowCommand::Next,
                        )
                        .unwrap_or(normal)
                    } else {
                        normal
                    }
                }
                ArrowCommand::NextLine => self.vertical_position(true),
                ArrowCommand::PreviousLine => self.vertical_position(false),
            };
            return Some(self.move_caret_path(target_path, extend));
        }
        let scope_path = self.active_scope_path();
        let local_target = match key {
            "Home" => {
                let items =
                    resolve_scope_items(&self.text, &scope_path).unwrap_or(&self.text.top_items);
                let local = self.caret().min(items.len());
                scope_line_start(items, local)
            }
            "End" => {
                let items =
                    resolve_scope_items(&self.text, &scope_path).unwrap_or(&self.text.top_items);
                let local = self.caret().min(items.len());
                scope_line_end(items, local)
            }
            _ => return None,
        };
        let mut target_path = scope_path;
        target_path.push(local_target);
        Some(self.move_caret_path(target_path, extend))
    }

    /// Visual horizontal boundary adjustment when crossing into or out of a zone whose
    /// direction differs from the surrounding text (`VisualArrowKeyPolicy.zoneBoundaryTarget`).
    fn zone_boundary_target(
        &self,
        normal: &[usize],
        to_right: bool,
        forward: bool,
    ) -> Option<Vec<usize>> {
        let from = &self.caret_path;
        let source = active_scope_prefix(&self.text, from);
        let destination = active_scope_prefix(&self.text, normal);
        if source == destination {
            return None;
        }
        if is_zone_scope(&self.text, &source) && !normal.starts_with(&source) {
            // Leaving a zone.
            let outer = &source[..source.len() - 2];
            let index = source[source.len() - 2];
            let mut outer_pos = outer.to_vec();
            outer_pos.push(index);
            let inner_ltr = self.text_direction_at_path(from) == TextDirection::LeftToRight;
            let outer_ltr = self.text_direction_at_path(&outer_pos) == TextDirection::LeftToRight;
            if inner_ltr == outer_ltr {
                return None;
            }
            let outer_forward = to_right == outer_ltr;
            let mut target = outer.to_vec();
            target.push(if outer_forward { index + 1 } else { index });
            return Some(target);
        }
        if !from.starts_with(&destination) {
            // Entering a zone: find outermost scope in `destination` chain not containing `from`.
            let chain = scope_chain(&self.text, normal);
            if let Some(entered) = chain.into_iter().find(|sc| !from.starts_with(sc)) {
                if is_zone_scope(&self.text, &entered) {
                    let count = resolve_scope_items(&self.text, &entered)
                        .map(|items| items.len())
                        .unwrap_or(0);
                    let mut entered_pos = entered.clone();
                    entered_pos.push(0);
                    let inner_ltr =
                        self.text_direction_at_path(&entered_pos) == TextDirection::LeftToRight;
                    let outer_ltr =
                        self.text_direction_at_path(from) == TextDirection::LeftToRight;
                    if inner_ltr != outer_ltr {
                        let mut target = entered;
                        target.push(if forward { count } else { 0 });
                        return Some(target);
                    }
                }
            }
        }
        None
    }

    /// The stop `delta` places from the caret, in text order.
    fn adjacent_stop_path(&self, delta: i32) -> Vec<usize> {
        let stops = collect_all_stops(&self.text, self.granularity);
        let cur_pos = stops
            .iter()
            .position(|s| s == &self.caret_path)
            .unwrap_or_else(|| {
                stops
                    .iter()
                    .position(|s| s > &self.caret_path)
                    .unwrap_or(stops.len().saturating_sub(1))
            });
        let next_pos =
            (cur_pos as isize + delta as isize).clamp(0, stops.len().saturating_sub(1) as isize);
        stops[next_pos as usize].clone()
    }

    /// The position above (`down == false`) or below the caret
    /// (`JMDCEditorWorkflow.verticalPosition`): the first stop of the previous
    /// or next line, in the nearest enclosing zone, or in the text itself.
    ///
    /// At the first line of a zone, going up continues in the text around the
    /// zone; at its last line, going down does the same.
    fn vertical_position(&self, down: bool) -> Vec<usize> {
        let mut position = self.caret_path.clone();
        let mut scope = nearest_zone_scope(&self.text, &position);
        loop {
            let items = resolve_scope_items(&self.text, &scope).unwrap_or(&self.text.top_items);
            let local = position
                .get(scope.len())
                .copied()
                .unwrap_or(items.len())
                .min(items.len());
            let line_start = scope_line_start(items, local);
            let line_end = scope_line_end(items, local);
            let target = if down {
                (line_end < items.len()).then_some(line_end + 1)
            } else if line_start > 0 {
                Some(scope_line_start(items, line_start - 1))
            } else {
                None
            };
            if let Some(target) = target {
                let mut path = scope.clone();
                path.push(target);
                return path;
            }
            if scope.is_empty() {
                return vec![if down { items.len() } else { line_start }];
            }
            // First or last line of a zone: go on from the zone itself, in the
            // text which encloses it.
            position = scope[..scope.len() - 1].to_vec();
            scope = nearest_zone_scope(&self.text, &position);
        }
    }

    pub fn move_caret(&mut self, position: usize, extend: bool) -> EditorChange {
        let mut target = self.active_scope_path();
        let len = self.active_scope_items().len();
        target.push(position.min(len));
        self.move_caret_path(target, extend)
    }

    pub fn move_caret_path(&mut self, path: Vec<usize>, extend: bool) -> EditorChange {
        let mut layout = false;
        if !self.code.is_empty() {
            layout = self.accept_separator(" ").layout;
        }
        self.separator = " ".to_string();
        if extend && self.mark_path.is_none() {
            self.mark_path = Some(self.caret_path.clone());
        }
        if !extend {
            self.mark_path = None;
        }
        self.caret_path = canonicalize_path(&self.text, &path, self.granularity);
        if self.mark_path.as_deref() == Some(self.caret_path.as_slice()) {
            self.mark_path = None;
        }
        self.retry = None;
        self.follow_caret();
        EditorChange { layout }
    }

    /// Adapts `input_mode` to the element around the caret after explicit cursor moves
    /// (`JMDCEditorWorkflow.followCaret`).
    fn follow_caret(&mut self) {
        if !self.is_in_scope_gap() {
            self.input_mode = InputMode::Hieroglyphs;
            return;
        }
        let scope_path = self.active_scope_path();
        let Some(items) = resolve_scope_items(&self.text, &scope_path) else {
            return;
        };
        let c = self.caret();
        let reference = c
            .checked_sub(1)
            .and_then(|idx| items.get(idx))
            .filter(|item| !item.is_break())
            .or_else(|| items.get(c));
        match reference {
            Some(TopItem::AlphabeticText(a)) => {
                if let Some(mode) = match a.script.as_deref() {
                    Some("l") | None => Some(InputMode::Latin),
                    Some("i") => Some(InputMode::Italic),
                    Some("b") => Some(InputMode::Bold),
                    Some("t") => Some(InputMode::Transliteration),
                    _ => None,
                } {
                    self.input_mode = mode;
                }
            }
            Some(TopItem::Superscript(_)) => {
                self.input_mode = InputMode::LineNumber;
            }
            Some(item) if is_cadrat_groupable(item) => {
                self.input_mode = InputMode::Hieroglyphs;
            }
            _ => {}
        }
    }

    pub fn select_all(&mut self) -> EditorChange {
        self.mark_path = if self.text.top_items.is_empty() {
            None
        } else {
            Some(vec![0])
        };
        self.caret_path = vec![self.text.top_items.len()];
        self.retry = None;
        EditorChange { layout: false }
    }

    pub fn select_current_line(&mut self) -> EditorChange {
        self.code.clear();
        self.separator = " ".to_string();
        if !self.is_in_scope_gap() {
            self.snap_to_scope_after_quadrat_if_inner();
        }
        let scope_path = self.active_scope_path();
        let items = resolve_scope_items(&self.text, &scope_path).unwrap_or(&self.text.top_items);
        let local = self.caret().min(items.len());
        let start = scope_line_start(items, local);
        let end = scope_line_end(items, local);
        self.select_range_in_scope(&scope_path, start, end)
    }

    pub fn select_current_page(&mut self) -> EditorChange {
        self.code.clear();
        self.separator = " ".to_string();
        if !self.is_in_scope_gap() {
            self.snap_to_scope_after_quadrat_if_inner();
        }
        let scope_path = self.active_scope_path();
        let items = resolve_scope_items(&self.text, &scope_path).unwrap_or(&self.text.top_items);
        let local = self.caret().min(items.len());
        let start = scope_page_start(items, local);
        let end = scope_page_end(items, local);
        self.select_range_in_scope(&scope_path, start, end)
    }

    /// Selects the top-level page around the caret even when inside a zone or
    /// cartouche (`JMDCEditorWorkflow.selectCurrentTextPage`).
    pub fn select_current_text_page(&mut self) -> EditorChange {
        self.code.clear();
        self.separator = " ".to_string();
        let top_index = self
            .caret_path
            .first()
            .copied()
            .unwrap_or(0)
            .min(self.text.top_items.len());
        let start = scope_page_start(&self.text.top_items, top_index);
        let end = scope_page_end(&self.text.top_items, top_index);
        self.select_range_in_scope(&[], start, end)
    }

    pub fn select_range_in_scope(
        &mut self,
        scope_path: &[usize],
        start: usize,
        end: usize,
    ) -> EditorChange {
        let len = resolve_scope_items(&self.text, scope_path)
            .map(|items| items.len())
            .unwrap_or(0);
        let s = start.min(len);
        let e = end.min(len);
        let mut m = scope_path.to_vec();
        m.push(s);
        let mut c = scope_path.to_vec();
        c.push(e);
        self.mark_path = if s == e { None } else { Some(m) };
        self.caret_path = canonicalize_path(&self.text, &c, self.granularity);
        self.retry = None;
        EditorChange { layout: false }
    }

    // ---- Internals

    fn read(&mut self, mdc: &str) -> Option<Vec<TopItem>> {
        match parse_mdc_structural_with_options(mdc, MdcDialect::Other, self.philology_is_sign) {
            Ok(parsed) => {
                self.error = None;
                Some(parsed.top_items)
            }
            Err(err) => {
                self.error = Some(format!("Can't read “{mdc}”: {err:?}"));
                None
            }
        }
    }

    fn build_group(&mut self, items: &[TopItem], separator: &str) -> Option<Vec<TopItem>> {
        if items.len() < 2 || !items.iter().all(is_cadrat_groupable) {
            return None;
        }
        let mut parts: Vec<String> = items.iter().map(item_mdc).collect();
        if separator == "*" {
            parts = parts
                .into_iter()
                .map(|p| if p.contains(':') { format!("({p})") } else { p })
                .collect();
        }
        if separator == "&"
            && !parts
                .iter()
                .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric()))
        {
            return None;
        }
        let mut group = self.read(&parts.join(separator))?;
        if items[0].state().is_red {
            for g in &mut group {
                let mut st = g.state();
                st.is_red = true;
                g.set_state(st);
            }
        }
        Some(group)
    }

    fn insert_and_group_in_scope(
        &mut self,
        scope_path: &[usize],
        start: usize,
        end: usize,
        items: &[TopItem],
        separator: &str,
    ) {
        let len = items.len();
        self.replace_range_in_scope(scope_path, start, end, items);
        if separator != " " && len == 1 {
            self.group_before_caret_in_scope(scope_path, separator);
        }
    }

    fn group_before_caret_in_scope(&mut self, scope_path: &[usize], separator: &str) {
        let c = self.caret();
        if c < 2 {
            return;
        }
        let start = c - 2;
        let end = c;
        let Some(slice) =
            resolve_scope_items(&self.text, scope_path).map(|items| items[start..end].to_vec())
        else {
            return;
        };
        if let Some(group) = self.build_group(&slice, separator) {
            self.replace_range_in_scope(scope_path, start, end, &group);
        }
    }

    fn replace_range_in_scope(
        &mut self,
        scope_path: &[usize],
        start: usize,
        end: usize,
        items: &[TopItem],
    ) {
        let removed = resolve_scope_items(&self.text, scope_path)
            .and_then(|s| s.get(start..end))
            .map(|s| s.to_vec())
            .unwrap_or_default();
        let mut prepared = items.to_vec();
        self.sign_ids.prepare_replacement(&removed, &mut prepared);
        if let Some(scope_items) = resolve_scope_items_mut(&mut self.text, scope_path) {
            scope_items.splice(start..end, prepared.iter().cloned());
        }
        let mut next = scope_path.to_vec();
        next.push(start + prepared.len());
        self.caret_path = canonicalize_path(&self.text, &next, self.granularity);
        self.mark_path = None;
    }

    fn replace_selection(&mut self, items: &[TopItem]) {
        let (scope_path, start, end) = self.effective_scope_selection();
        self.replace_range_in_scope(&scope_path, start, end, items);
    }

    fn snap_to_scope_after_quadrat_if_inner(&mut self) {
        if self.is_in_scope_gap() {
            return;
        }
        let scope = self.active_scope_path();
        let q = self.caret_path.get(scope.len()).copied().unwrap_or(0);
        let len = self.active_scope_items().len();
        let mut snapped = scope;
        snapped.push((q + 1).min(len));
        self.caret_path = canonicalize_path(&self.text, &snapped, self.granularity);
        self.mark_path = None;
    }

    pub fn effective_scope_selection(&self) -> (Vec<usize>, usize, usize) {
        let caret_scope = self.active_scope_path();
        let c_idx = self.caret();
        let Some(mark) = &self.mark_path else {
            return (caret_scope, c_idx, c_idx);
        };
        let mark_scope = active_scope_prefix(&self.text, mark);
        if mark_scope == caret_scope
            && mark.len() == mark_scope.len() + 1
            && self.is_in_scope_gap()
        {
            let m_idx = mark[mark_scope.len()];
            return (caret_scope, c_idx.min(m_idx), c_idx.max(m_idx));
        }
        // Cross-scope selection collapses to common scope enclosing the boundaries.
        let mut common = Vec::new();
        let max_common = caret_scope.len().min(mark_scope.len());
        let mut i = 0;
        while i < max_common && caret_scope[i] == mark_scope[i] {
            common.push(caret_scope[i]);
            i += 1;
        }
        let k = common.len();
        let c_pos = self.caret_path.get(k).copied().unwrap_or(0);
        let m_pos = mark.get(k).copied().unwrap_or(0);
        let c_nested = self.caret_path.len() > k + 1;
        let m_nested = mark.len() > k + 1;
        let (start, end) = if self.caret_path <= *mark {
            (c_pos, if m_nested { m_pos + 1 } else { m_pos })
        } else {
            (m_pos, if c_nested { c_pos + 1 } else { c_pos })
        };
        let len = resolve_scope_items(&self.text, &common)
            .map(|items| items.len())
            .unwrap_or(0);
        (common, start.min(len), end.min(len))
    }

    pub fn selection_range(&self) -> (usize, usize) {
        let (_, start, end) = self.effective_scope_selection();
        (start, end)
    }

    pub fn selection_or_previous(&self) -> (usize, usize) {
        let (_, start, end) = self.effective_scope_selection();
        if end > start {
            (start, end)
        } else if self.is_in_scope_gap() {
            let c = self.caret();
            (c.saturating_sub(1), c)
        } else {
            let len = self.active_scope_items().len();
            let q = self.caret();
            if q < len {
                (q, q + 1)
            } else {
                (len, len)
            }
        }
    }

    fn try_inner_insert_items(&mut self, items: &[TopItem]) -> bool {
        if items.is_empty() || !items.iter().all(is_cadrat_groupable) {
            return false;
        }
        let scope_path = self.active_scope_path();
        let k = scope_path.len();
        if self.caret_path.len() <= k + 1 {
            return false;
        }
        let q = self.caret_path[k];
        let tail = self.caret_path[k + 1..].to_vec();
        let Some(orig_snapshot) = resolve_scope_items(&self.text, &scope_path)
            .and_then(|s| s.get(q))
            .cloned()
        else {
            return false;
        };
        let mut prepared = items.to_vec();
        let mut candidate_manager = self.sign_ids.clone();
        candidate_manager.prepare_insertion(&mut prepared);
        let Some((new_item, new_tail)) = inner_insert_into_item(&orig_snapshot, &tail, &prepared)
        else {
            return false;
        };
        let Some(scope_items) = resolve_scope_items_mut(&mut self.text, &scope_path) else {
            return false;
        };
        let Some(orig_item) = scope_items.get_mut(q) else {
            return false;
        };
        *orig_item = new_item;
        self.sign_ids = candidate_manager;
        let mut next = scope_path;
        next.push(q);
        next.extend(new_tail);
        self.caret_path = canonicalize_path(&self.text, &next, self.granularity);
        self.mark_path = None;
        true
    }

    fn try_inner_delete(&mut self, before: bool) -> bool {
        let scope_path = self.active_scope_path();
        let k = scope_path.len();
        if self.caret_path.len() <= k + 1 {
            return false;
        }
        let q = self.caret_path[k];
        let tail = self.caret_path[k + 1..].to_vec();
        let Some(scope_items) = resolve_scope_items_mut(&mut self.text, &scope_path) else {
            return false;
        };
        let Some(orig_item) = scope_items.get_mut(q) else {
            return false;
        };
        let Some(outcome) = inner_delete_from_item(orig_item, &tail, before) else {
            return false;
        };
        let mut next = scope_path;
        match outcome {
            Some((new_item, new_tail)) => {
                *orig_item = new_item;
                next.push(q);
                next.extend(new_tail);
            }
            None => {
                scope_items.remove(q);
                next.push(q);
            }
        }
        self.caret_path = canonicalize_path(&self.text, &next, self.granularity);
        self.mark_path = None;
        true
    }

    pub fn replace_range_in_scope_undoable(
        &mut self,
        scope_path: &[usize],
        start: usize,
        end: usize,
        items: &[TopItem],
    ) {
        self.clear_code();
        self.retry = None;
        self.save_for_undo();
        self.replace_range_in_scope(scope_path, start, end, items);
    }

    pub fn revert_last_undo_step(&mut self) -> bool {
        let Some(previous) = self.undo_stack.pop() else {
            return false;
        };
        let preserved_max = self.sign_ids.max_id();
        self.text = previous.text;
        self.sign_ids = previous.sign_ids;
        self.sign_ids.raise_max_id(preserved_max);
        self.caret_path = canonicalize_path(&self.text, &previous.caret_path, self.granularity);
        self.mark_path = None;
        self.clear_code();
        self.retry = None;
        true
    }

    fn clear_code(&mut self) {
        self.code.clear();
        self.separator = " ".to_string();
    }

    fn save_for_undo(&mut self) {
        self.undo_stack.push(self.snapshot());
        if self.undo_stack.len() > MAX_UNDO {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            text: self.text.clone(),
            caret_path: self.caret_path.clone(),
            sign_ids: self.sign_ids.clone(),
        }
    }

    fn swap_with_undo(&mut self, is_undo: bool) -> Option<EditorChange> {
        let previous = if is_undo {
            self.undo_stack.pop()?
        } else {
            self.redo_stack.pop()?
        };
        let current = self.snapshot();
        let preserved_max = self.sign_ids.max_id();
        if is_undo {
            self.redo_stack.push(current);
        } else {
            self.undo_stack.push(current);
        }
        self.text = previous.text;
        self.sign_ids = previous.sign_ids;
        self.sign_ids.raise_max_id(preserved_max);
        self.caret_path = canonicalize_path(&self.text, &previous.caret_path, self.granularity);
        self.mark_path = None;
        self.clear_code();
        self.retry = None;
        Some(EditorChange { layout: true })
    }
}

fn item_contains_sign(item: &TopItem) -> bool {
    match item {
        TopItem::Hieroglyph(_)
        | TopItem::Ligature(_)
        | TopItem::AbsoluteGroup(_)
        | TopItem::Overwrite(_)
        | TopItem::ComplexLigature(_) => true,
        TopItem::Cadrat(c) => {
            c.h_boxes
                .iter()
                .any(|hb| hb.elements.iter().any(item_contains_sign))
                || c.children.iter().any(item_contains_sign)
        }
        TopItem::Cartouche(c) => c.text.top_items.iter().any(item_contains_sign),
        TopItem::Zone(z) => z.content.items.iter().any(item_contains_sign),
        TopItem::SubCadrat(s) => s.content.iter().any(item_contains_sign),
        TopItem::Philology(p) => p.content.iter().any(item_contains_sign),
        TopItem::Insert(i) => {
            i.first_items.iter().any(item_contains_sign)
                || i.second_items.iter().any(item_contains_sign)
        }
        TopItem::Stack(s) => {
            s.first_items.iter().any(item_contains_sign)
                || s.second_items.iter().any(item_contains_sign)
        }
        _ => false,
    }
}

pub fn is_virtual_cadrat_item(item: &TopItem) -> bool {
    matches!(
        item,
        TopItem::Hieroglyph(_)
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

fn ensure_cadrat_rows(c: &Cadrat) -> Vec<HBox> {
    if !c.h_boxes.is_empty() {
        c.h_boxes.clone()
    } else if !c.children.is_empty() {
        c.children
            .iter()
            .cloned()
            .map(|el| HBox { elements: vec![el] })
            .collect()
    } else {
        Vec::new()
    }
}

fn item_to_cadrat(item: &TopItem) -> Option<Cadrat> {
    match item {
        TopItem::Cadrat(c) => {
            let mut cloned = c.clone();
            if cloned.h_boxes.is_empty() && !cloned.children.is_empty() {
                cloned.h_boxes = ensure_cadrat_rows(&cloned);
            }
            Some(cloned)
        }
        other if is_virtual_cadrat_item(other) => Some(Cadrat {
            id: crate::model::new_element_id(),
            children: vec![other.clone()],
            size: 1.0,
            shading: 0,
            state: other.state(),
            h_boxes: vec![HBox {
                elements: vec![other.clone()],
            }],
        }),
        _ => None,
    }
}

fn simplify_cadrat_item(mut c: Cadrat) -> Option<TopItem> {
    c.children = c
        .h_boxes
        .iter()
        .flat_map(|hb| hb.elements.iter().cloned())
        .collect();
    if c.h_boxes.is_empty() {
        return None;
    }
    if c.h_boxes.len() == 1
        && c.h_boxes[0].elements.len() == 1
        && c.shading == 0
        && (c.size - 1.0).abs() < 1e-4
        && !c.state.is_shaded
    {
        let mut inner = c.h_boxes[0].elements[0].clone();
        if c.state.is_red {
            let mut st = inner.state();
            st.is_red = true;
            inner.set_state(st);
        }
        return Some(inner);
    }
    Some(TopItem::Cadrat(c))
}

fn inner_insert_into_item(
    item: &TopItem,
    tail: &[usize],
    to_insert: &[TopItem],
) -> Option<(TopItem, Vec<usize>)> {
    if let TopItem::Cartouche(_) | TopItem::Zone(_) = item {
        return None;
    }
    let mut cadrat = item_to_cadrat(item)?;
    match tail {
        [r] => {
            let r = (*r).min(cadrat.h_boxes.len());
            for (offset, it) in to_insert.iter().enumerate() {
                cadrat.h_boxes.insert(
                    r + offset,
                    HBox {
                        elements: vec![it.clone()],
                    },
                );
            }
            let new_item = simplify_cadrat_item(cadrat)?;
            Some((new_item, vec![r + to_insert.len()]))
        }
        [r, e] => {
            let row = cadrat.h_boxes.get_mut(*r)?;
            let e = (*e).min(row.elements.len());
            for (offset, it) in to_insert.iter().enumerate() {
                row.elements.insert(e + offset, it.clone());
            }
            let new_item = simplify_cadrat_item(cadrat)?;
            Some((new_item, vec![*r, e + to_insert.len()]))
        }
        [r, e, g] => {
            let row = cadrat.h_boxes.get_mut(*r)?;
            let el = row.elements.get_mut(*e)?;
            let TopItem::Ligature(lig) = el else {
                return None;
            };
            let mut glyphs = Vec::new();
            for it in to_insert {
                match it {
                    TopItem::Hieroglyph(h) => glyphs.push(h.clone()),
                    TopItem::Ligature(l2) => glyphs.extend(l2.hieroglyphs.iter().cloned()),
                    _ => return None,
                }
            }
            let g = (*g).min(lig.hieroglyphs.len());
            let inserted_len = glyphs.len();
            lig.hieroglyphs.splice(g..g, glyphs);
            let new_item = simplify_cadrat_item(cadrat)?;
            Some((new_item, vec![*r, *e, g + inserted_len]))
        }
        _ => None,
    }
}

fn inner_delete_from_item(
    item: &TopItem,
    tail: &[usize],
    before: bool,
) -> Option<Option<(TopItem, Vec<usize>)>> {
    if let TopItem::Cartouche(_) | TopItem::Zone(_) = item {
        return None;
    }
    let mut cadrat = item_to_cadrat(item)?;
    match tail {
        [r] => {
            let idx = if before {
                r.checked_sub(1)?
            } else {
                *r
            };
            if idx >= cadrat.h_boxes.len() {
                return None;
            }
            cadrat.h_boxes.remove(idx);
            let next = simplify_cadrat_item(cadrat).map(|it| (it, vec![idx]));
            Some(next)
        }
        [r, e] => {
            let row_idx = *r;
            let row = cadrat.h_boxes.get_mut(row_idx)?;
            let idx = if before {
                e.checked_sub(1)?
            } else {
                *e
            };
            if idx >= row.elements.len() {
                return None;
            }
            row.elements.remove(idx);
            if row.elements.is_empty() {
                cadrat.h_boxes.remove(row_idx);
                let next = simplify_cadrat_item(cadrat).map(|it| (it, vec![row_idx]));
                Some(next)
            } else {
                let next = simplify_cadrat_item(cadrat).map(|it| (it, vec![row_idx, idx]));
                Some(next)
            }
        }
        [r, e, g] => {
            let (row_idx, el_idx) = (*r, *e);
            let row = cadrat.h_boxes.get_mut(row_idx)?;
            let el = row.elements.get_mut(el_idx)?;
            let TopItem::Ligature(lig) = el else {
                return None;
            };
            let idx = if before {
                g.checked_sub(1)?
            } else {
                *g
            };
            if idx >= lig.hieroglyphs.len() {
                return None;
            }
            lig.hieroglyphs.remove(idx);
            let mut next_tail = vec![row_idx, el_idx, idx];
            if lig.hieroglyphs.is_empty() {
                row.elements.remove(el_idx);
                next_tail = vec![row_idx, el_idx];
                if row.elements.is_empty() {
                    cadrat.h_boxes.remove(row_idx);
                    next_tail = vec![row_idx];
                }
            } else if lig.hieroglyphs.len() == 1 {
                let h = lig.hieroglyphs[0].clone();
                *el = TopItem::Hieroglyph(h);
                next_tail = vec![row_idx, el_idx];
            }
            let next = simplify_cadrat_item(cadrat).map(|it| (it, next_tail));
            Some(next)
        }
        _ => None,
    }
}

pub fn resolve_scope_items<'a>(text: &'a HieroglyphicText, scope_path: &[usize]) -> Option<&'a [TopItem]> {
    if scope_path.is_empty() {
        return Some(&text.top_items);
    }
    let mut current: &[TopItem] = &text.top_items;
    let mut idx = 0usize;
    while idx < scope_path.len() {
        let item_idx = scope_path[idx];
        let item = current.get(item_idx)?;
        idx += 1;
        match item {
            TopItem::Zone(z) => {
                if *scope_path.get(idx)? != 0 {
                    return None;
                }
                idx += 1;
                current = &z.content.items;
            }
            TopItem::Cartouche(c) => {
                if *scope_path.get(idx)? != 0 {
                    return None;
                }
                idx += 1;
                current = &c.text.top_items;
            }
            TopItem::SubCadrat(s) => {
                if scope_path.get(idx..idx + 3) != Some(&[0, 0, 0]) {
                    return None;
                }
                idx += 3;
                current = &s.content;
            }
            TopItem::Philology(p) => {
                if scope_path.get(idx..idx + 3) != Some(&[0, 0, 0]) {
                    return None;
                }
                idx += 3;
                current = &p.content;
            }
            TopItem::Insert(ins) => {
                let Some(&[0, 0, slot]) = scope_path.get(idx..idx + 3) else {
                    return None;
                };
                idx += 3;
                current = if slot == 0 {
                    &ins.first_items
                } else if slot == 1 {
                    &ins.second_items
                } else {
                    return None;
                };
            }
            TopItem::Stack(st) => {
                let Some(&[0, 0, slot]) = scope_path.get(idx..idx + 3) else {
                    return None;
                };
                idx += 3;
                current = if slot == 0 {
                    &st.first_items
                } else if slot == 1 {
                    &st.second_items
                } else {
                    return None;
                };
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
                match el {
                    TopItem::Cartouche(cart) if slot == 0 => current = &cart.text.top_items,
                    TopItem::SubCadrat(sub) if slot == 0 => current = &sub.content,
                    TopItem::Philology(p) if slot == 0 => current = &p.content,
                    TopItem::Insert(ins) if slot == 0 => current = &ins.first_items,
                    TopItem::Insert(ins) if slot == 1 => current = &ins.second_items,
                    TopItem::Stack(st) if slot == 0 => current = &st.first_items,
                    TopItem::Stack(st) if slot == 1 => current = &st.second_items,
                    _ => return None,
                }
            }
            _ => return None,
        }
    }
    Some(current)
}

pub fn resolve_scope_items_mut<'a>(
    text: &'a mut HieroglyphicText,
    scope_path: &[usize],
) -> Option<&'a mut Vec<TopItem>> {
    if scope_path.is_empty() {
        return Some(&mut text.top_items);
    }
    let mut current: &mut Vec<TopItem> = &mut text.top_items;
    let mut idx = 0usize;
    while idx < scope_path.len() {
        let item_idx = scope_path[idx];
        let item = current.get_mut(item_idx)?;
        idx += 1;
        match item {
            TopItem::Zone(z) => {
                if *scope_path.get(idx)? != 0 {
                    return None;
                }
                idx += 1;
                current = &mut z.content.items;
            }
            TopItem::Cartouche(c) => {
                if *scope_path.get(idx)? != 0 {
                    return None;
                }
                idx += 1;
                current = &mut c.text.top_items;
            }
            TopItem::SubCadrat(s) => {
                if scope_path.get(idx..idx + 3) != Some(&[0, 0, 0]) {
                    return None;
                }
                idx += 3;
                current = &mut s.content;
            }
            TopItem::Philology(p) => {
                if scope_path.get(idx..idx + 3) != Some(&[0, 0, 0]) {
                    return None;
                }
                idx += 3;
                current = &mut p.content;
            }
            TopItem::Insert(ins) => {
                let Some(&[0, 0, slot]) = scope_path.get(idx..idx + 3) else {
                    return None;
                };
                idx += 3;
                current = if slot == 0 {
                    &mut ins.first_items
                } else if slot == 1 {
                    &mut ins.second_items
                } else {
                    return None;
                };
            }
            TopItem::Stack(st) => {
                let Some(&[0, 0, slot]) = scope_path.get(idx..idx + 3) else {
                    return None;
                };
                idx += 3;
                current = if slot == 0 {
                    &mut st.first_items
                } else if slot == 1 {
                    &mut st.second_items
                } else {
                    return None;
                };
            }
            TopItem::Cadrat(c) => {
                let r = *scope_path.get(idx)?;
                let e = *scope_path.get(idx + 1)?;
                let slot = *scope_path.get(idx + 2)?;
                idx += 3;
                let el = if !c.h_boxes.is_empty() {
                    c.h_boxes.get_mut(r)?.elements.get_mut(e)?
                } else if r == 0 {
                    c.children.get_mut(e)?
                } else {
                    return None;
                };
                match el {
                    TopItem::Cartouche(cart) if slot == 0 => current = &mut cart.text.top_items,
                    TopItem::SubCadrat(sub) if slot == 0 => current = &mut sub.content,
                    TopItem::Philology(p) if slot == 0 => current = &mut p.content,
                    TopItem::Insert(ins) => {
                        if slot == 0 {
                            current = &mut ins.first_items;
                        } else if slot == 1 {
                            current = &mut ins.second_items;
                        } else {
                            return None;
                        }
                    }
                    TopItem::Stack(st) => {
                        if slot == 0 {
                            current = &mut st.first_items;
                        } else if slot == 1 {
                            current = &mut st.second_items;
                        } else {
                            return None;
                        }
                    }
                    _ => return None,
                }
            }
            _ => return None,
        }
    }
    Some(current)
}

fn is_zone_scope(text: &HieroglyphicText, scope_path: &[usize]) -> bool {
    if scope_path.len() < 2 || scope_path[scope_path.len() - 1] != 0 {
        return false;
    }
    let outer = &scope_path[..scope_path.len() - 2];
    let index = scope_path[scope_path.len() - 2];
    resolve_scope_items(text, outer)
        .and_then(|items| items.get(index))
        .is_some_and(|item| matches!(item, TopItem::Zone(_)))
}

fn scope_chain(text: &HieroglyphicText, path: &[usize]) -> Vec<Vec<usize>> {
    let mut chain = Vec::new();
    let mut current: &[TopItem] = &text.top_items;
    let mut prefix = Vec::new();
    let mut idx = 0usize;
    while idx + 1 < path.len() {
        let item_idx = path[idx];
        let Some(item) = current.get(item_idx) else {
            break;
        };
        match item {
            TopItem::Zone(z) if path.get(idx + 1) == Some(&0) => {
                prefix.extend_from_slice(&[item_idx, 0]);
                chain.push(prefix.clone());
                current = &z.content.items;
                idx += 2;
            }
            TopItem::Cartouche(c) if path.get(idx + 1) == Some(&0) => {
                prefix.extend_from_slice(&[item_idx, 0]);
                chain.push(prefix.clone());
                current = &c.text.top_items;
                idx += 2;
            }
            TopItem::SubCadrat(s)
                if idx + 4 < path.len() && path.get(idx + 1..idx + 4) == Some(&[0, 0, 0]) =>
            {
                prefix.extend_from_slice(&[item_idx, 0, 0, 0]);
                chain.push(prefix.clone());
                current = &s.content;
                idx += 4;
            }
            TopItem::Philology(p)
                if idx + 4 < path.len() && path.get(idx + 1..idx + 4) == Some(&[0, 0, 0]) =>
            {
                prefix.extend_from_slice(&[item_idx, 0, 0, 0]);
                chain.push(prefix.clone());
                current = &p.content;
                idx += 4;
            }
            TopItem::Insert(ins)
                if idx + 4 < path.len()
                    && path.get(idx + 1..idx + 3) == Some(&[0, 0])
                    && path[idx + 3] <= 1 =>
            {
                let slot = path[idx + 3];
                prefix.extend_from_slice(&[item_idx, 0, 0, slot]);
                chain.push(prefix.clone());
                current = if slot == 0 {
                    &ins.first_items
                } else {
                    &ins.second_items
                };
                idx += 4;
            }
            TopItem::Stack(st)
                if idx + 4 < path.len()
                    && path.get(idx + 1..idx + 3) == Some(&[0, 0])
                    && path[idx + 3] <= 1 =>
            {
                let slot = path[idx + 3];
                prefix.extend_from_slice(&[item_idx, 0, 0, slot]);
                chain.push(prefix.clone());
                current = if slot == 0 {
                    &st.first_items
                } else {
                    &st.second_items
                };
                idx += 4;
            }
            TopItem::Cadrat(c) if idx + 4 < path.len() => {
                let r = path[idx + 1];
                let e = path[idx + 2];
                let slot = path[idx + 3];
                let Some(el) = (if !c.h_boxes.is_empty() {
                    c.h_boxes.get(r).and_then(|hb| hb.elements.get(e))
                } else if r == 0 {
                    c.children.get(e)
                } else {
                    None
                }) else {
                    break;
                };
                match el {
                    TopItem::Cartouche(cart) if slot == 0 => {
                        prefix.extend_from_slice(&[item_idx, r, e, 0]);
                        chain.push(prefix.clone());
                        current = &cart.text.top_items;
                    }
                    TopItem::SubCadrat(sub) if slot == 0 => {
                        prefix.extend_from_slice(&[item_idx, r, e, 0]);
                        chain.push(prefix.clone());
                        current = &sub.content;
                    }
                    TopItem::Philology(p) if slot == 0 => {
                        prefix.extend_from_slice(&[item_idx, r, e, 0]);
                        chain.push(prefix.clone());
                        current = &p.content;
                    }
                    TopItem::Insert(ins) if slot <= 1 => {
                        prefix.extend_from_slice(&[item_idx, r, e, slot]);
                        chain.push(prefix.clone());
                        current = if slot == 0 {
                            &ins.first_items
                        } else {
                            &ins.second_items
                        };
                    }
                    TopItem::Stack(st) if slot <= 1 => {
                        prefix.extend_from_slice(&[item_idx, r, e, slot]);
                        chain.push(prefix.clone());
                        current = if slot == 0 {
                            &st.first_items
                        } else {
                            &st.second_items
                        };
                    }
                    _ => break,
                }
                idx += 4;
            }
            _ => break,
        }
    }
    chain
}

pub fn active_scope_prefix(text: &HieroglyphicText, path: &[usize]) -> Vec<usize> {
    let mut best = Vec::new();
    let mut current: &[TopItem] = &text.top_items;
    let mut idx = 0usize;
    while idx + 1 < path.len() {
        let item_idx = path[idx];
        let Some(item) = current.get(item_idx) else {
            break;
        };
        match item {
            TopItem::Zone(z) if path.get(idx + 1) == Some(&0) => {
                best.push(item_idx);
                best.push(0);
                current = &z.content.items;
                idx += 2;
            }
            TopItem::Cartouche(c) if path.get(idx + 1) == Some(&0) => {
                best.push(item_idx);
                best.push(0);
                current = &c.text.top_items;
                idx += 2;
            }
            TopItem::SubCadrat(s)
                if idx + 4 < path.len() && path.get(idx + 1..idx + 4) == Some(&[0, 0, 0]) =>
            {
                best.extend_from_slice(&[item_idx, 0, 0, 0]);
                current = &s.content;
                idx += 4;
            }
            TopItem::Philology(p)
                if idx + 4 < path.len() && path.get(idx + 1..idx + 4) == Some(&[0, 0, 0]) =>
            {
                best.extend_from_slice(&[item_idx, 0, 0, 0]);
                current = &p.content;
                idx += 4;
            }
            TopItem::Insert(ins)
                if idx + 4 < path.len()
                    && path.get(idx + 1..idx + 3) == Some(&[0, 0])
                    && path[idx + 3] <= 1 =>
            {
                let slot = path[idx + 3];
                best.extend_from_slice(&[item_idx, 0, 0, slot]);
                current = if slot == 0 {
                    &ins.first_items
                } else {
                    &ins.second_items
                };
                idx += 4;
            }
            TopItem::Stack(st)
                if idx + 4 < path.len()
                    && path.get(idx + 1..idx + 3) == Some(&[0, 0])
                    && path[idx + 3] <= 1 =>
            {
                let slot = path[idx + 3];
                best.extend_from_slice(&[item_idx, 0, 0, slot]);
                current = if slot == 0 {
                    &st.first_items
                } else {
                    &st.second_items
                };
                idx += 4;
            }
            TopItem::Cadrat(c) if idx + 4 < path.len() => {
                let r = path[idx + 1];
                let e = path[idx + 2];
                let slot = path[idx + 3];
                let Some(el) = (if !c.h_boxes.is_empty() {
                    c.h_boxes.get(r).and_then(|hb| hb.elements.get(e))
                } else if r == 0 {
                    c.children.get(e)
                } else {
                    None
                }) else {
                    break;
                };
                match el {
                    TopItem::Cartouche(cart) if slot == 0 => {
                        best.extend_from_slice(&[item_idx, r, e, 0]);
                        current = &cart.text.top_items;
                        idx += 4;
                    }
                    TopItem::SubCadrat(sub) if slot == 0 => {
                        best.extend_from_slice(&[item_idx, r, e, 0]);
                        current = &sub.content;
                        idx += 4;
                    }
                    TopItem::Philology(p) if slot == 0 => {
                        best.extend_from_slice(&[item_idx, r, e, 0]);
                        current = &p.content;
                        idx += 4;
                    }
                    TopItem::Insert(ins) if slot == 0 => {
                        best.extend_from_slice(&[item_idx, r, e, 0]);
                        current = &ins.first_items;
                        idx += 4;
                    }
                    TopItem::Insert(ins) if slot == 1 => {
                        best.extend_from_slice(&[item_idx, r, e, 1]);
                        current = &ins.second_items;
                        idx += 4;
                    }
                    TopItem::Stack(st) if slot == 0 => {
                        best.extend_from_slice(&[item_idx, r, e, 0]);
                        current = &st.first_items;
                        idx += 4;
                    }
                    TopItem::Stack(st) if slot == 1 => {
                        best.extend_from_slice(&[item_idx, r, e, 1]);
                        current = &st.second_items;
                        idx += 4;
                    }
                    _ => break,
                }
            }
            _ => break,
        }
    }
    best
}

/// The first gap of the line containing `local` in `items`.
fn scope_line_start(items: &[TopItem], local: usize) -> usize {
    let mut i = local.min(items.len());
    while i > 0 && !items[i - 1].is_break() {
        i -= 1;
    }
    i
}

/// The gap just after the last item of the line containing `local`: the index
/// of the line break, or the length of `items`.
fn scope_line_end(items: &[TopItem], local: usize) -> usize {
    let mut i = local.min(items.len());
    while i < items.len() && !items[i].is_break() {
        i += 1;
    }
    i
}

fn scope_page_start(items: &[TopItem], local: usize) -> usize {
    let mut i = local.min(items.len());
    while i > 0 && !matches!(items[i - 1], TopItem::PageBreak(_)) {
        i -= 1;
    }
    i
}

fn scope_page_end(items: &[TopItem], local: usize) -> usize {
    let mut i = local.min(items.len());
    while i < items.len() && !matches!(items[i], TopItem::PageBreak(_)) {
        i += 1;
    }
    i
}

fn split_plain_text_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let bytes = text.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\r' {
            lines.push(&text[start..i]);
            i += if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                2
            } else {
                1
            };
            start = i;
        } else if bytes[i] == b'\n' {
            lines.push(&text[start..i]);
            i += 1;
            start = i;
        } else {
            i += 1;
        }
    }
    lines.push(&text[start..]);
    lines
}

/// Increments the last numeric token in a line number (`LineNumberHelper` in Java).
/// For example, `"12,2"` -> `"12,3"`, `"[24]"` -> `"[25]"`, `"12 vo 29"` -> `"12 vo 30"`.
pub fn increment_line_number(line_number: &str) -> String {
    let bytes = line_number.as_bytes();
    let Some(last_digit) = bytes.iter().rposition(|b| b.is_ascii_digit()) else {
        return line_number.to_string();
    };
    let mut first_digit = last_digit;
    while first_digit > 0 && bytes[first_digit - 1].is_ascii_digit() {
        first_digit -= 1;
    }
    let prefix = &line_number[..first_digit];
    let digits = &line_number[first_digit..=last_digit];
    let suffix = &line_number[last_digit + 1..];

    // Match BigInteger(digits).add(BigInteger.ONE): strip leading zeros, then increment.
    let trimmed = digits.trim_start_matches('0');
    let mut incremented: Vec<u8> = if trimmed.is_empty() {
        vec![b'0']
    } else {
        trimmed.as_bytes().to_vec()
    };
    let mut carry = true;
    for b in incremented.iter_mut().rev() {
        if *b < b'9' {
            *b += 1;
            carry = false;
            break;
        }
        *b = b'0';
    }
    if carry {
        incremented.insert(0, b'1');
    }
    let incremented_str = String::from_utf8(incremented).expect("ASCII digits");
    format!("{prefix}{incremented_str}{suffix}")
}

fn last_line_number_before(items: &[TopItem], path: &[usize], limit: Option<&[usize]>) -> Option<String> {
    let depth = path.len();
    for k in (0..items.len()).rev() {
        let item = &items[k];
        let mut gap_after = Vec::with_capacity(depth + 1);
        gap_after.extend_from_slice(path);
        gap_after.push(k + 1);
        let before = match limit {
            None => true,
            Some(lim) => gap_after.as_slice() <= lim,
        };
        let around = match limit {
            Some(lim) if !before => lim.len() > depth + 1 && lim[depth] == k,
            _ => false,
        };
        if before {
            if let TopItem::Superscript(s) = item {
                return Some(s.text.clone());
            }
        }
        if before || around {
            if let TopItem::Zone(z) = item {
                let mut content_path = Vec::with_capacity(depth + 2);
                content_path.extend_from_slice(path);
                content_path.push(k);
                content_path.push(0);
                if let Some(found) = last_line_number_before(
                    &z.content.items,
                    &content_path,
                    if before { None } else { limit },
                ) {
                    return Some(found);
                }
            }
        }
    }
    None
}

fn break_alignment(item: &TopItem) -> Option<LineAlignment> {
    match item {
        TopItem::LineBreak(b) => Some(b.alignment),
        TopItem::PageBreak(b) => Some(b.alignment),
        _ => None,
    }
}

fn with_break_alignment(item: &TopItem, alignment: LineAlignment) -> Option<TopItem> {
    match item {
        TopItem::LineBreak(b) => Some(TopItem::LineBreak(LineBreak { alignment, ..*b })),
        TopItem::PageBreak(b) => Some(TopItem::PageBreak(PageBreak { alignment, ..*b })),
        _ => None,
    }
}

fn alignment_of_line_ending_at(items: &[TopItem], end: usize) -> LineAlignment {
    if let Some(alignment) = items.get(end).and_then(break_alignment) {
        return alignment;
    }
    scope_line_start(items, end)
        .checked_sub(1)
        .and_then(|prev| items.get(prev))
        .and_then(break_alignment)
        .unwrap_or(LineAlignment::Start)
}

/// The content path of the innermost zone which contains `path`, or the empty
/// path (the text itself) outside any zone.
///
/// Other editing scopes (cartouches, sub-quadrats, inserts...) are skipped:
/// vertical moves only follow the lines of zones and of the text.
fn nearest_zone_scope(text: &HieroglyphicText, path: &[usize]) -> Vec<usize> {
    let mut deepest: Vec<usize> = Vec::new();
    let mut prefix: Vec<usize> = Vec::new();
    let mut current: &[TopItem] = &text.top_items;
    let mut idx = 0usize;
    while idx + 1 < path.len() {
        let item_idx = path[idx];
        let Some(item) = current.get(item_idx) else {
            break;
        };
        match item {
            TopItem::Zone(z) if path.get(idx + 1) == Some(&0) => {
                prefix.push(item_idx);
                prefix.push(0);
                deepest = prefix.clone();
                current = &z.content.items;
                idx += 2;
            }
            TopItem::Cartouche(c) if path.get(idx + 1) == Some(&0) => {
                prefix.extend_from_slice(&[item_idx, 0]);
                current = &c.text.top_items;
                idx += 2;
            }
            TopItem::SubCadrat(s)
                if idx + 4 < path.len() && path.get(idx + 1..idx + 4) == Some(&[0, 0, 0]) =>
            {
                prefix.extend_from_slice(&[item_idx, 0, 0, 0]);
                current = &s.content;
                idx += 4;
            }
            TopItem::Philology(p)
                if idx + 4 < path.len() && path.get(idx + 1..idx + 4) == Some(&[0, 0, 0]) =>
            {
                prefix.extend_from_slice(&[item_idx, 0, 0, 0]);
                current = &p.content;
                idx += 4;
            }
            TopItem::Insert(ins)
                if idx + 4 < path.len()
                    && path.get(idx + 1..idx + 3) == Some(&[0, 0])
                    && path[idx + 3] <= 1 =>
            {
                let slot = path[idx + 3];
                prefix.extend_from_slice(&[item_idx, 0, 0, slot]);
                current = if slot == 0 {
                    &ins.first_items
                } else {
                    &ins.second_items
                };
                idx += 4;
            }
            TopItem::Stack(st)
                if idx + 4 < path.len()
                    && path.get(idx + 1..idx + 3) == Some(&[0, 0])
                    && path[idx + 3] <= 1 =>
            {
                let slot = path[idx + 3];
                prefix.extend_from_slice(&[item_idx, 0, 0, slot]);
                current = if slot == 0 {
                    &st.first_items
                } else {
                    &st.second_items
                };
                idx += 4;
            }
            TopItem::Cadrat(c) if idx + 4 < path.len() => {
                let r = path[idx + 1];
                let e = path[idx + 2];
                let slot = path[idx + 3];
                let Some(el) = (if !c.h_boxes.is_empty() {
                    c.h_boxes.get(r).and_then(|hb| hb.elements.get(e))
                } else if r == 0 {
                    c.children.get(e)
                } else {
                    None
                }) else {
                    break;
                };
                match el {
                    TopItem::Cartouche(cart) if slot == 0 => {
                        prefix.extend_from_slice(&[item_idx, r, e, 0]);
                        current = &cart.text.top_items;
                    }
                    TopItem::SubCadrat(sub) if slot == 0 => {
                        prefix.extend_from_slice(&[item_idx, r, e, 0]);
                        current = &sub.content;
                    }
                    TopItem::Philology(p) if slot == 0 => {
                        prefix.extend_from_slice(&[item_idx, r, e, 0]);
                        current = &p.content;
                    }
                    TopItem::Insert(ins) if slot <= 1 => {
                        prefix.extend_from_slice(&[item_idx, r, e, slot]);
                        current = if slot == 0 {
                            &ins.first_items
                        } else {
                            &ins.second_items
                        };
                    }
                    TopItem::Stack(st) if slot <= 1 => {
                        prefix.extend_from_slice(&[item_idx, r, e, slot]);
                        current = if slot == 0 {
                            &st.first_items
                        } else {
                            &st.second_items
                        };
                    }
                    _ => break,
                }
                idx += 4;
            }
            _ => break,
        }
    }
    deepest
}

fn innermost_zone_prefix(text: &HieroglyphicText, path: &[usize]) -> Option<Vec<usize>> {
    let mut deepest: Option<Vec<usize>> = None;
    let mut prefix = Vec::new();
    let mut current: &[TopItem] = &text.top_items;
    let mut idx = 0usize;
    while idx + 1 < path.len() {
        let item_idx = path[idx];
        let item = current.get(item_idx)?;
        match item {
            TopItem::Zone(z) if path.get(idx + 1) == Some(&0) => {
                let mut zone_path = prefix.clone();
                zone_path.push(item_idx);
                deepest = Some(zone_path);
                prefix.push(item_idx);
                prefix.push(0);
                current = &z.content.items;
                idx += 2;
            }
            TopItem::Cartouche(c) if path.get(idx + 1) == Some(&0) => {
                prefix.push(item_idx);
                prefix.push(0);
                current = &c.text.top_items;
                idx += 2;
            }
            _ => break,
        }
    }
    deepest
}

fn scope_allows_breaks(text: &HieroglyphicText, scope_path: &[usize]) -> bool {
    if scope_path.is_empty() {
        return true;
    }
    let mut current: &[TopItem] = &text.top_items;
    let mut idx = 0usize;
    let mut last_is_zone = false;
    while idx < scope_path.len() {
        let item_idx = scope_path[idx];
        let Some(item) = current.get(item_idx) else {
            return false;
        };
        match item {
            TopItem::Zone(z) if idx + 2 <= scope_path.len() && scope_path[idx + 1] == 0 => {
                last_is_zone = true;
                current = &z.content.items;
                idx += 2;
            }
            TopItem::Cartouche(c) if idx + 2 <= scope_path.len() && scope_path[idx + 1] == 0 => {
                last_is_zone = false;
                current = &c.text.top_items;
                idx += 2;
            }
            TopItem::SubCadrat(s)
                if idx + 4 <= scope_path.len()
                    && scope_path.get(idx + 1..idx + 4) == Some(&[0, 0, 0]) =>
            {
                last_is_zone = false;
                current = &s.content;
                idx += 4;
            }
            TopItem::Philology(p)
                if idx + 4 <= scope_path.len()
                    && scope_path.get(idx + 1..idx + 4) == Some(&[0, 0, 0]) =>
            {
                last_is_zone = false;
                current = &p.content;
                idx += 4;
            }
            TopItem::Insert(ins)
                if idx + 4 <= scope_path.len()
                    && scope_path.get(idx + 1..idx + 3) == Some(&[0, 0])
                    && scope_path[idx + 3] <= 1 =>
            {
                last_is_zone = false;
                current = if scope_path[idx + 3] == 0 {
                    &ins.first_items
                } else {
                    &ins.second_items
                };
                idx += 4;
            }
            TopItem::Stack(st)
                if idx + 4 <= scope_path.len()
                    && scope_path.get(idx + 1..idx + 3) == Some(&[0, 0])
                    && scope_path[idx + 3] <= 1 =>
            {
                last_is_zone = false;
                current = if scope_path[idx + 3] == 0 {
                    &st.first_items
                } else {
                    &st.second_items
                };
                idx += 4;
            }
            TopItem::Cadrat(c) if idx + 4 <= scope_path.len() => {
                let r = scope_path[idx + 1];
                let e = scope_path[idx + 2];
                let slot = scope_path[idx + 3];
                let Some(el) = (if !c.h_boxes.is_empty() {
                    c.h_boxes.get(r).and_then(|hb| hb.elements.get(e))
                } else if r == 0 {
                    c.children.get(e)
                } else {
                    None
                }) else {
                    return false;
                };
                last_is_zone = false;
                match el {
                    TopItem::Cartouche(cart) if slot == 0 => current = &cart.text.top_items,
                    TopItem::SubCadrat(sub) if slot == 0 => current = &sub.content,
                    TopItem::Philology(p) if slot == 0 => current = &p.content,
                    TopItem::Insert(ins) if slot <= 1 => {
                        current = if slot == 0 {
                            &ins.first_items
                        } else {
                            &ins.second_items
                        };
                    }
                    TopItem::Stack(st) if slot <= 1 => {
                        current = if slot == 0 {
                            &st.first_items
                        } else {
                            &st.second_items
                        };
                    }
                    _ => return false,
                }
                idx += 4;
            }
            _ => return false,
        }
    }
    last_is_zone
}

fn in_cartouche_prefix(text: &HieroglyphicText, path: &[usize]) -> bool {
    let mut current: &[TopItem] = &text.top_items;
    let mut idx = 0usize;
    while idx + 1 < path.len() {
        let item_idx = path[idx];
        let Some(item) = current.get(item_idx) else {
            break;
        };
        match item {
            TopItem::Cartouche(_) if path.get(idx + 1) == Some(&0) => return true,
            TopItem::Zone(z) if path.get(idx + 1) == Some(&0) => {
                current = &z.content.items;
                idx += 2;
            }
            TopItem::SubCadrat(s)
                if idx + 4 < path.len() && path.get(idx + 1..idx + 4) == Some(&[0, 0, 0]) =>
            {
                current = &s.content;
                idx += 4;
            }
            TopItem::Philology(p)
                if idx + 4 < path.len() && path.get(idx + 1..idx + 4) == Some(&[0, 0, 0]) =>
            {
                current = &p.content;
                idx += 4;
            }
            TopItem::Insert(ins)
                if idx + 4 < path.len()
                    && path.get(idx + 1..idx + 3) == Some(&[0, 0])
                    && path[idx + 3] <= 1 =>
            {
                current = if path[idx + 3] == 0 {
                    &ins.first_items
                } else {
                    &ins.second_items
                };
                idx += 4;
            }
            TopItem::Stack(st)
                if idx + 4 < path.len()
                    && path.get(idx + 1..idx + 3) == Some(&[0, 0])
                    && path[idx + 3] <= 1 =>
            {
                current = if path[idx + 3] == 0 {
                    &st.first_items
                } else {
                    &st.second_items
                };
                idx += 4;
            }
            TopItem::Cadrat(c) if idx + 4 < path.len() => {
                let r = path[idx + 1];
                let e = path[idx + 2];
                let slot = path[idx + 3];
                let Some(el) = (if !c.h_boxes.is_empty() {
                    c.h_boxes.get(r).and_then(|hb| hb.elements.get(e))
                } else if r == 0 {
                    c.children.get(e)
                } else {
                    None
                }) else {
                    break;
                };
                match el {
                    TopItem::Cartouche(_) if slot == 0 => return true,
                    TopItem::SubCadrat(sub) if slot == 0 => current = &sub.content,
                    TopItem::Philology(p) if slot == 0 => current = &p.content,
                    TopItem::Insert(ins) if slot <= 1 => {
                        current = if slot == 0 {
                            &ins.first_items
                        } else {
                            &ins.second_items
                        };
                    }
                    TopItem::Stack(st) if slot <= 1 => {
                        current = if slot == 0 {
                            &st.first_items
                        } else {
                            &st.second_items
                        };
                    }
                    _ => break,
                }
                idx += 4;
            }
            _ => break,
        }
    }
    false
}

pub fn collect_all_stops(text: &HieroglyphicText, granularity: CaretGranularity) -> Vec<Vec<usize>> {
    let mut stops = Vec::new();
    collect_scope_stops(&text.top_items, &[], granularity, &mut stops);
    stops
}

fn collect_scope_stops(
    items: &[TopItem],
    prefix: &[usize],
    granularity: CaretGranularity,
    out: &mut Vec<Vec<usize>>,
) {
    for i in 0..=items.len() {
        let mut p = prefix.to_vec();
        p.push(i);
        out.push(p.clone());
        if i < items.len() {
            collect_item_stops(&items[i], &p, granularity, out);
        }
    }
}

fn collect_item_stops(
    item: &TopItem,
    item_path: &[usize],
    granularity: CaretGranularity,
    out: &mut Vec<Vec<usize>>,
) {
    match item {
        TopItem::Zone(z) => {
            let mut inner = item_path.to_vec();
            inner.push(0);
            collect_scope_stops(&z.content.items, &inner, granularity, out);
        }
        TopItem::Cartouche(c) => {
            let mut inner = item_path.to_vec();
            inner.push(0);
            collect_scope_stops(&c.text.top_items, &inner, granularity, out);
        }
        TopItem::Cadrat(c) => {
            let rows = ensure_cadrat_rows(c);
            for r in 0..=rows.len() {
                let mut rp = item_path.to_vec();
                rp.push(r);
                if granularity == CaretGranularity::Inner {
                    out.push(rp.clone());
                }
                if r < rows.len() {
                    let row = &rows[r];
                    for e in 0..=row.elements.len() {
                        let mut ep = rp.clone();
                        ep.push(e);
                        if granularity == CaretGranularity::Inner {
                            out.push(ep.clone());
                        }
                        if e < row.elements.len() {
                            collect_inner_element_stops(&row.elements[e], &ep, granularity, out);
                        }
                    }
                }
            }
        }
        other if granularity == CaretGranularity::Inner && is_virtual_cadrat_item(other) => {
            let mut r0 = item_path.to_vec();
            r0.push(0);
            out.push(r0.clone());
            let mut e0 = r0.clone();
            e0.push(0);
            out.push(e0.clone());
            collect_inner_element_stops(other, &e0, granularity, out);
            let mut e1 = r0;
            e1.push(1);
            out.push(e1);
            let mut r1 = item_path.to_vec();
            r1.push(1);
            out.push(r1);
        }
        _ => {}
    }
}

fn collect_inner_element_stops(
    el: &TopItem,
    el_path: &[usize],
    granularity: CaretGranularity,
    out: &mut Vec<Vec<usize>>,
) {
    match el {
        TopItem::Cartouche(c) => {
            let mut inner = el_path.to_vec();
            inner.push(0);
            collect_scope_stops(&c.text.top_items, &inner, granularity, out);
        }
        TopItem::Ligature(l) if granularity == CaretGranularity::Inner => {
            for g in 1..l.hieroglyphs.len() {
                let mut gp = el_path.to_vec();
                gp.push(g);
                out.push(gp);
            }
        }
        TopItem::AbsoluteGroup(g) if granularity == CaretGranularity::Inner => {
            for idx in 1..g.hieroglyphs.len() {
                let mut gp = el_path.to_vec();
                gp.push(idx);
                out.push(gp);
            }
        }
        TopItem::ComplexLigature(cl) if granularity == CaretGranularity::Inner => {
            let mut slot_idx = 0usize;
            if let Some(before) = &cl.before_group {
                let mut bp = el_path.to_vec();
                bp.push(slot_idx);
                collect_inner_element_stops(before, &bp, granularity, out);
                slot_idx += 1;
                let mut gap = el_path.to_vec();
                gap.push(slot_idx);
                out.push(gap);
            }
            // Central hieroglyph is at `slot_idx`.
            slot_idx += 1;
            if let Some(after) = &cl.after_group {
                let mut gap = el_path.to_vec();
                gap.push(slot_idx);
                out.push(gap);
                let mut ap = el_path.to_vec();
                ap.push(slot_idx);
                collect_inner_element_stops(after, &ap, granularity, out);
            }
        }
        TopItem::SubCadrat(s) if granularity == CaretGranularity::Inner => {
            let mut inner = el_path.to_vec();
            inner.push(0);
            collect_scope_stops(&s.content, &inner, granularity, out);
        }
        TopItem::Philology(p) if granularity == CaretGranularity::Inner => {
            let mut inner = el_path.to_vec();
            inner.push(0);
            collect_scope_stops(&p.content, &inner, granularity, out);
        }
        TopItem::Insert(ins) if granularity == CaretGranularity::Inner => {
            let mut first = el_path.to_vec();
            first.push(0);
            collect_scope_stops(&ins.first_items, &first, granularity, out);
            let mut second = el_path.to_vec();
            second.push(1);
            collect_scope_stops(&ins.second_items, &second, granularity, out);
        }
        TopItem::Stack(st) if granularity == CaretGranularity::Inner => {
            let mut first = el_path.to_vec();
            first.push(0);
            collect_scope_stops(&st.first_items, &first, granularity, out);
            let mut second = el_path.to_vec();
            second.push(1);
            collect_scope_stops(&st.second_items, &second, granularity, out);
        }
        _ => {}
    }
}

pub fn canonicalize_path(
    text: &HieroglyphicText,
    path: &[usize],
    granularity: CaretGranularity,
) -> Vec<usize> {
    // The stops are in path order, and `[k]` is the stop before all those
    // inside the top item `k`: only the stops of the top item the path is in
    // need to be looked at (collecting the stops of the whole text at each
    // keystroke made the editing of large texts slow).
    let Some(&k) = path.first() else {
        return vec![0];
    };
    let items = &text.top_items;
    if k > items.len() {
        return vec![items.len()];
    }
    let mut stops = vec![vec![k]];
    if k < items.len() {
        collect_item_stops(&items[k], &[k], granularity, &mut stops);
    }
    if stops.iter().any(|s| s.as_slice() == path) {
        return path.to_vec();
    }
    // The nearest stop before the path.
    let mut best = vec![k];
    for stop in &stops {
        if stop.as_slice() <= path {
            best = stop.clone();
        } else {
            break;
        }
    }
    best
}

/// [canonicalize_path] as it was written first, looking at the stops of the
/// whole text: what the faster version must give.
#[cfg(test)]
fn canonicalize_path_over_all_stops(
    text: &HieroglyphicText,
    path: &[usize],
    granularity: CaretGranularity,
) -> Vec<usize> {
    let stops = collect_all_stops(text, granularity);
    if stops.iter().any(|s| s.as_slice() == path) {
        return path.to_vec();
    }
    let mut best = vec![0];
    for stop in &stops {
        if stop.as_slice() <= path {
            best = stop.clone();
        } else {
            break;
        }
    }
    best
}

/// Whether `item` corresponds to a cadrat / inner-group element that can be combined
/// with `:`, `*`, or `&`. Because `parse_mdc_structural` unwraps single-child cadrats
/// into their inner-group variant, we accept both `Cadrat` and inner-group `TopItem`s.
pub fn is_cadrat_groupable(item: &TopItem) -> bool {
    matches!(
        item,
        TopItem::Cadrat(_)
            | TopItem::Hieroglyph(_)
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

fn is_whitespace_alpha(alpha: &AlphabeticText) -> bool {
    !alpha.text.is_empty() && alpha.text.chars().all(char::is_whitespace)
}

fn next_word_index(items: &[TopItem], index: usize) -> usize {
    if index >= items.len() {
        return items.len();
    }
    let TopItem::AlphabeticText(first) = &items[index] else {
        return index + 1;
    };
    let script = &first.script;
    let mut i = index;
    while let Some(TopItem::AlphabeticText(alpha)) = items.get(i) {
        if &alpha.script == script && is_whitespace_alpha(alpha) {
            i += 1;
        } else {
            break;
        }
    }
    while let Some(TopItem::AlphabeticText(alpha)) = items.get(i) {
        if &alpha.script == script && !is_whitespace_alpha(alpha) {
            i += 1;
        } else {
            break;
        }
    }
    i
}

fn previous_word_index(items: &[TopItem], index: usize) -> usize {
    if index == 0 {
        return 0;
    }
    let TopItem::AlphabeticText(last) = &items[index - 1] else {
        return index - 1;
    };
    let script = &last.script;
    let mut i = index;
    while i > 0 {
        if let Some(TopItem::AlphabeticText(alpha)) = items.get(i - 1) {
            if &alpha.script == script && is_whitespace_alpha(alpha) {
                i -= 1;
                continue;
            }
        }
        break;
    }
    while i > 0 {
        if let Some(TopItem::AlphabeticText(alpha)) = items.get(i - 1) {
            if &alpha.script == script && !is_whitespace_alpha(alpha) {
                i -= 1;
                continue;
            }
        }
        break;
    }
    i
}

/// The MdC of one top item without its color/shading toggles (which live on `item.state()`).
pub fn item_mdc(item: &TopItem) -> String {
    to_mdc_top_item(item).trim().trim_end_matches('-').to_string()
}

pub(crate) fn lone_cartouche(item: &TopItem) -> Option<&Cartouche> {
    match item {
        TopItem::Cartouche(cart) => Some(cart),
        TopItem::Cadrat(cadrat) => {
            if !cadrat.h_boxes.is_empty() {
                if cadrat.h_boxes.len() == 1 && cadrat.h_boxes[0].elements.len() == 1 {
                    if let TopItem::Cartouche(cart) = &cadrat.h_boxes[0].elements[0] {
                        return Some(cart);
                    }
                }
            } else if cadrat.children.len() == 1 {
                if let TopItem::Cartouche(cart) = &cadrat.children[0] {
                    return Some(cart);
                }
            }
            None
        }
        _ => None,
    }
}

pub(crate) fn set_lone_cartouche_fill(item: &mut TopItem, fill: bool) -> bool {
    match item {
        TopItem::Cartouche(cart) => {
            cart.fill = fill;
            true
        }
        TopItem::Cadrat(cadrat) => {
            if !cadrat.h_boxes.is_empty() {
                if cadrat.h_boxes.len() == 1 && cadrat.h_boxes[0].elements.len() == 1 {
                    if let TopItem::Cartouche(cart) = &mut cadrat.h_boxes[0].elements[0] {
                        cart.fill = fill;
                        cadrat.children = vec![TopItem::Cartouche(cart.clone())];
                        return true;
                    }
                }
            } else if cadrat.children.len() == 1 {
                if let TopItem::Cartouche(cart) = &mut cadrat.children[0] {
                    cart.fill = fill;
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

fn first_paintable_red_in_slice(items: &[TopItem]) -> Option<bool> {
    for item in items {
        match item {
            TopItem::Zone(z) => {
                if let Some(found) = first_paintable_red_in_slice(&z.content.items) {
                    return Some(found);
                }
            }
            other if !other.is_break() => return Some(other.state().is_red),
            _ => {}
        }
    }
    None
}

fn set_paintable_red_in_slice(items: &mut [TopItem], red: bool) {
    for item in items.iter_mut() {
        match item {
            TopItem::Zone(z) => set_paintable_red_in_slice(&mut z.content.items, red),
            other if !other.is_break() => {
                let mut st = other.state();
                st.is_red = red;
                other.set_state(st);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod hierarchical_tests {
    use super::*;

    #[test]
    fn canonicalize_path_gives_what_looking_at_all_stops_gives() {
        let mut texts: Vec<HieroglyphicText> = [
            "",
            "A1-B1:C1*D1-!-<-ra-mn->-E1",
            "%zone[](A1-B1-!-<-G17->)-C1-%zone[](%zone[](D1))-!",
            "A1-+lsome text+s-B1-?3-C1",
        ]
        .iter()
        .map(|mdc| {
            let mut s = EditorSession::new();
            s.set_mdc(mdc, false);
            s.text().clone()
        })
        .collect();
        let corpus = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/jsesh-texts");
        let mut files: Vec<_> = std::fs::read_dir(corpus)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "gly"))
            .collect();
        files.sort();
        for path in files.into_iter().step_by(48) {
            let doc =
                crate::read_gly_bytes_with_name(&std::fs::read(&path).unwrap(), path.to_str());
            texts.push(doc.text);
        }
        for text in &texts {
            for granularity in [CaretGranularity::Quadrat, CaretGranularity::Inner] {
                let stops = collect_all_stops(text, granularity);
                let mut paths: Vec<Vec<usize>> = vec![vec![], vec![text.top_items.len() + 3]];
                // A sample of the stops of the large texts: the reference
                // looks at all the stops for each path.
                for stop in stops.iter().step_by((stops.len() / 100).max(1)) {
                    paths.push(stop.clone());
                    let mut next = stop.clone();
                    *next.last_mut().unwrap() += 1;
                    paths.push(next);
                    let mut deeper = stop.clone();
                    deeper.extend([0, 7]);
                    paths.push(deeper);
                    let mut far = stop.clone();
                    *far.last_mut().unwrap() += 50;
                    paths.push(far);
                }
                for path in &paths {
                    assert_eq!(
                        canonicalize_path(text, path, granularity),
                        canonicalize_path_over_all_stops(text, path, granularity),
                        "path {path:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn inner_cursor_steps_and_edits_inside_quadrat() {
        let mut s = EditorSession::new();
        assert!(s.set_mdc("A1-B1", false));
        s.set_inner_cursor(true);
        // Move to [0, 0, 0] (start of A1 row) and insert X1 -> X1*A1-B1
        s.move_caret_path(vec![0, 0, 0], false);
        s.insert_sign("X1");
        assert_eq!(s.state().mdc, "X1*A1-B1");
        assert_eq!(s.caret_path(), &[0, 0, 1]);

        // Backspace removes X1 and simplifies back to A1
        assert!(s.backspace().is_some());
        assert_eq!(s.state().mdc, "A1-B1");

        // Move to [0, 0] (top row gap of A1) and insert X1 -> X1:A1-B1
        s.move_caret_path(vec![0, 0], false);
        s.insert_sign("X1");
        assert_eq!(s.state().mdc, "X1:A1-B1");

        // Turning off inner cursor snaps to enclosing scope gap
        s.set_inner_cursor(false);
        assert!(!s.inner_cursor());
        assert_eq!(s.caret_path().len(), 1);
    }

    #[test]
    fn cartouche_and_zone_scopes_edit_in_place() {
        let mut s = EditorSession::new();
        assert!(s.set_mdc("<-A1-B1->", false));
        s.move_caret_path(vec![0, 0, 1], false);
        assert!(s.in_cartouche());
        assert!(!s.in_zone());
        s.insert_sign("G17");
        assert_eq!(s.state().mdc, "<-A1-G17-B1->");
        assert_eq!(s.caret_path(), &[0, 0, 2]);

        assert!(s.set_mdc("%zone[layout=lines,dir=lr](A1-B1)", false));
        s.move_caret_path(vec![0, 0, 1], false);
        assert!(s.in_zone());
        assert!(!s.in_cartouche());
        s.insert_sign("D21");
        assert_eq!(s.state().mdc, "%zone[layout=lines,dir=lr](A1-D21-B1)");
    }

    #[test]
    fn line_mdc_tracks_and_replaces_only_active_line() {
        let mut s = EditorSession::new();
        assert!(s.set_mdc("A1-A2!\nB1-B2", false));

        // End of line 2 -> line_mdc shows only line 2
        assert_eq!(s.state().line_mdc, "B1-B2");

        // Move caret to line 1 (before '!') -> line_mdc includes trailing '!'
        s.move_caret_path(vec![1], false);
        assert_eq!(s.state().line_mdc, "A1-A2-!");

        // Edit line 1 without disturbing line 2
        let ok = crate::editor::set_current_line_mdc(&mut s, "C1-C2-C3!");
        assert!(ok.applied);
        assert_eq!(s.state().mdc, "C1-C2-C3-!\nB1-B2");
        assert_eq!(s.state().line_mdc, "C1-C2-C3-!");

        // Invalid MdC fails cleanly and leaves document untouched
        let bad = crate::editor::set_current_line_mdc(&mut s, "A1-(");
        assert!(!bad.applied);
        assert_eq!(s.state().mdc, "C1-C2-C3-!\nB1-B2");

        // Undo restores line 1
        assert!(s.undo().is_some());
        assert_eq!(s.state().mdc, "A1-A2-!\nB1-B2");
        assert_eq!(s.state().line_mdc, "A1-A2-!");

        // Clearing line 1 removes it cleanly
        let cleared = crate::editor::set_current_line_mdc(&mut s, "");
        assert!(cleared.applied);
        assert_eq!(s.state().mdc, "B1-B2");
    }

    #[test]
    fn zone_direction_arrow_context_and_visual_boundary() {
        let mut s = EditorSession::new();
        s.arrow_policy = ArrowKeyPolicy::Visual;
        assert!(s.set_mdc("A1-%zone[layout=lines,dir=rl](B1-C1)-D1", false));

        // Entering an RTL zone from the left via ArrowRight lands on its left visual edge (end of zone)
        s.move_caret_path(vec![1], false);
        assert!(!s.arrow_context().is_right_to_left);
        s.move_key("ArrowRight", false);
        assert_eq!(s.caret_path(), &[1, 0, 2]);
        assert!(s.arrow_context().is_right_to_left);

        // Moving ArrowRight inside the RTL zone goes toward index 0 (visual right)
        s.move_key("ArrowRight", false);
        assert_eq!(s.caret_path(), &[1, 0, 1]);
        s.move_key("ArrowRight", false);
        assert_eq!(s.caret_path(), &[1, 0, 0]);

        // Leaving the RTL zone through its right visual edge jumps after the zone ([2])
        s.move_key("ArrowRight", false);
        assert_eq!(s.caret_path(), &[2]);
        assert!(!s.arrow_context().is_right_to_left);

        // Entering the RTL zone from the right via ArrowLeft lands on index 0 (right edge)
        s.move_key("ArrowLeft", false);
        assert_eq!(s.caret_path(), &[1, 0, 0]);

        // Leaving the RTL zone through its left visual edge via ArrowLeft jumps before the zone ([1])
        s.move_caret_path(vec![1, 0, 2], false);
        s.move_key("ArrowLeft", false);
        assert_eq!(s.caret_path(), &[1]);
    }

    #[test]
    fn home_and_end_stay_on_current_line_and_scope() {
        let mut s = EditorSession::new();
        assert!(s.set_mdc("A1-B1!\nC1-D1-E1!\nF1", false));
        s.move_caret_path(vec![4], false); // between C1 and D1 on line 2
        s.move_key("Home", false);
        assert_eq!(s.caret_path(), &[3]);
        s.move_key("End", false);
        assert_eq!(s.caret_path(), &[6]);

        // Inside cartouche scope, Home/End stay in cartouche
        assert!(s.set_mdc("A1-<-B1-C1->-D1", false));
        s.move_caret_path(vec![1, 0, 1], false);
        s.move_key("Home", false);
        assert_eq!(s.caret_path(), &[1, 0, 0]);
        s.move_key("End", false);
        assert_eq!(s.caret_path(), &[1, 0, 2]);
    }

    #[test]
    fn follow_caret_syncs_input_mode_and_ignores_comments() {
        let mut s = EditorSession::new();
        assert!(s.set_mdc("A1-+iword+s-++note+s-|12-B1", false));

        s.move_caret_path(vec![2], false); // right after +iword+s
        assert_eq!(s.input_mode(), InputMode::Italic);

        s.move_caret_path(vec![3], false); // right after ++note+s -> keeps Italic
        assert_eq!(s.input_mode(), InputMode::Italic);

        s.move_caret_path(vec![4], false); // right after |12
        assert_eq!(s.input_mode(), InputMode::LineNumber);

        s.move_caret_path(vec![5], false); // right after B1
        assert_eq!(s.input_mode(), InputMode::Hieroglyphs);
    }

    #[test]
    fn possibility_popup_prepare_select_and_inner_cursor_retry() {
        let mut s = EditorSession::new();
        s.set_possibilities(Arc::new(|code| {
            if code == "n" {
                vec!["N35".to_string(), "S3".to_string(), "M17".to_string()]
            } else {
                vec![code.to_string()]
            }
        }));
        s.type_character("n");
        let (candidates, idx, changed) = s.prepare_choice_of_possibility().unwrap();
        assert!(changed);
        assert_eq!(candidates, vec!["N35", "S3", "M17"]);
        assert_eq!(idx, 0);
        assert_eq!(s.state().mdc, "N35");

        assert!(s.select_possibility(2));
        assert_eq!(s.state().mdc, "M17");
        assert!(s.select_possibility(1));
        assert_eq!(s.state().mdc, "S3");

        // Inner cursor retry works inside a cadrat
        let mut inner = EditorSession::new();
        inner.set_possibilities(Arc::new(|code| {
            if code == "n" {
                vec!["N35".to_string(), "S3".to_string()]
            } else {
                vec![code.to_string()]
            }
        }));
        assert!(inner.set_mdc("A1:B1", false));
        inner.set_inner_cursor(true);
        inner.move_caret_path(vec![0, 0, 1], false);
        inner.type_character("n");
        let (inner_cands, inner_idx, _) = inner.prepare_choice_of_possibility().unwrap();
        assert_eq!(inner_cands, vec!["N35", "S3"]);
        assert_eq!(inner_idx, 0);
        assert_eq!(inner.state().mdc, "A1*N35:B1");

        assert!(inner.next_possibility());
        assert_eq!(inner.state().mdc, "A1*S3:B1");
    }

    #[test]
    fn selected_items_strips_sid_and_insert_items_is_undoable_and_supports_inner_insert() {
        let mut s = EditorSession::new();
        let doc = s.set_document_mdc("A1\\sid10-B1\\sid11-G17\\sid12", MdcDialect::Jsesh, true, Some(12), false, false);
        assert!(doc.applied);
        s.select_range_in_scope(&[], 0, 2);
        let picked = s.selected_items();
        assert_eq!(picked.len(), 2);
        assert!(crate::editor::mutations::selected_mdc(&s) == "A1-B1");
        assert_eq!(
            to_mdc_with_options(
                &HieroglyphicText {
                    top_items: picked.clone(),
                    ..Default::default()
                },
                true
            ),
            "A1-B1"
        );

        // Empty slice returns false without altering selection.
        let (applied_empty, _) = s.insert_items(&[]);
        assert!(!applied_empty);
        assert_eq!(s.state().selection, 2);

        // Non-empty slice replaces selection and is undoable.
        s.move_caret_path(vec![3], false);
        let (applied, change) = s.insert_items(&picked);
        assert!(applied && change.layout);
        assert!(s.state().mdc.contains("A1-B1-G17-A1-B1") || s.state().mdc.ends_with("-A1\\sid13-B1\\sid14"));
        assert!(s.undo().is_some());
        assert_eq!(s.state().mdc, "A1\\sid10-B1\\sid11-G17\\sid12");

        // Inner cursor inserts cadrat-groupable items into cadrat.
        let mut inner = EditorSession::new();
        assert!(inner.set_mdc("A1:B1", false));
        inner.set_inner_cursor(true);
        inner.move_caret_path(vec![0, 0, 1], false);
        let one = parse_mdc_structural_with_options("N35", MdcDialect::Other, true)
            .unwrap()
            .top_items;
        let (applied_inner, change_inner) = inner.insert_items(&one);
        assert!(applied_inner && change_inner.layout);
        assert_eq!(inner.state().mdc, "A1*N35:B1");
    }

    #[test]
    fn breaks_are_refused_in_cartouche_and_allowed_in_zone_and_in_cartouche_recurses() {
        let mut s = EditorSession::new();
        assert!(s.set_mdc("<-A1-B1->", false));
        s.move_caret_path(vec![0, 0, 1], false);
        assert!(s.in_cartouche());

        assert!(!s.insert_new_line().layout);
        assert_eq!(s.state().mdc, "<-A1-B1->");
        assert!(s.state().error.is_none());

        assert!(!s.insert_page_break().layout);
        assert_eq!(s.state().mdc, "<-A1-B1->");

        assert!(!s.insert_mdc("!").layout);
        assert_eq!(s.state().mdc, "<-A1-B1->");

        assert!(!s.insert_plain_text("a\nb").layout);
        assert_eq!(s.state().mdc, "<-A1-B1->");

        let brk = vec![TopItem::LineBreak(LineBreak::default())];
        assert!(!s.insert_items(&brk).0);
        assert_eq!(s.state().mdc, "<-A1-B1->");
        assert!(s.undo().is_none());

        // Zone still accepts line breaks, and page break degrades to line break inside a zone.
        assert!(s.set_mdc("%zone[layout=lines,dir=lr](A1-B1)", false));
        s.move_caret_path(vec![0, 0, 1], false);
        assert!(s.insert_new_line().layout);
        assert_eq!(s.state().mdc, "%zone[layout=lines,dir=lr](A1-!\nB1)");
        assert!(s.insert_page_break().layout);
        assert_eq!(s.state().mdc, "%zone[layout=lines,dir=lr](A1-!\n!\nB1)");

        // Nested cartouche inside cadrat and inside sub-cadrat reports in_cartouche() and refuses breaks.
        assert!(s.set_mdc("A1:<-B1-C1->", false));
        s.move_caret_path(vec![0, 1, 0, 0, 1], false);
        assert!(s.in_cartouche());
        assert!(!s.insert_new_line().layout);
        assert_eq!(s.state().mdc, "A1:<-B1-C1->");

        s.set_inner_cursor(true);
        assert!(s.set_mdc("(A1-<-B1->)", false));
        s.move_caret_path(vec![0, 0, 0, 0, 1], false);
        assert!(!s.in_cartouche());
        assert!(!s.insert_new_line().layout);
        assert_eq!(s.state().mdc, "(A1-<-B1->)");

        s.move_caret_path(vec![0, 0, 0, 0, 1, 0, 0], false);
        assert!(s.in_cartouche());
        assert!(!s.insert_new_line().layout);
        assert_eq!(s.state().mdc, "(A1-<-B1->)");
    }

    #[test]
    fn inner_stops_include_absolute_groups_and_complex_ligatures() {
        let mut s = EditorSession::new();
        assert!(s.set_mdc("n**x{{967,79,100}}**N5{{0,0,100}}-A1", false));
        let stops = collect_all_stops(s.text(), CaretGranularity::Inner);
        assert!(stops.contains(&vec![0, 0, 0, 1]));
        assert!(stops.contains(&vec![0, 0, 0, 2]));
        assert!(!stops.contains(&vec![0, 0, 0, 0]));
        assert!(!stops.contains(&vec![0, 0, 0, 3]));

        assert!(s.set_mdc("t^^^A1&&&n", false));
        let cl_both = collect_all_stops(s.text(), CaretGranularity::Inner);
        assert!(cl_both.contains(&vec![0, 0, 0, 1]));
        assert!(cl_both.contains(&vec![0, 0, 0, 2]));
        assert!(!cl_both.contains(&vec![0, 0, 0, 3]));

        assert!(s.set_mdc("t&&&A1", false));
        let cl_after = collect_all_stops(s.text(), CaretGranularity::Inner);
        assert!(cl_after.contains(&vec![0, 0, 0, 1]));
        assert!(!cl_after.contains(&vec![0, 0, 0, 2]));
    }

    #[test]
    fn disabling_inner_cursor_snaps_out_of_non_quadrat_scopes() {
        let mut s = EditorSession::new();

        // SubCadrat gap is only reachable in Inner mode; disabling inner cursor snaps out to [0].
        assert!(s.set_mdc("(A1-B1)-C1", false));
        s.set_inner_cursor(true);
        s.move_caret_path(vec![0, 0, 0, 0, 1], false);
        s.move_caret_path(vec![0, 0, 0, 0, 2], true);
        assert!(s.is_in_scope_gap());
        s.set_inner_cursor(false);
        assert_eq!(s.caret_path(), &[0]);
        assert!(s.mark_path().is_none());

        // Insert/Stack gaps also snap out to enclosing Quadrat stop.
        assert!(s.set_mdc("A1-%insert[dir=e](B1-C1,D1)-E1", false));
        s.set_inner_cursor(true);
        s.move_caret_path(vec![1, 0, 0, 0, 1], false);
        s.set_inner_cursor(false);
        assert_eq!(s.caret_path(), &[1]);

        assert!(s.set_mdc("A1-%stack(p,t)-E1", false));
        s.set_inner_cursor(true);
        s.move_caret_path(vec![1, 0, 0, 0, 1], false);
        s.set_inner_cursor(false);
        assert_eq!(s.caret_path(), &[1]);

        // Cartouche and Zone gaps stay reachable in Quadrat mode.
        assert!(s.set_mdc("<-A1-B1->", false));
        s.set_inner_cursor(true);
        s.move_caret_path(vec![0, 0, 1], false);
        s.set_inner_cursor(false);
        assert_eq!(s.caret_path(), &[0, 0, 1]);
    }
}
