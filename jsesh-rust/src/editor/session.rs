//! The editing state machine: no DOM, no drawing (`jsesh-editor` `EditorSession`).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::editor::arrows::{ArrowContext, ArrowKeyPolicy};
use crate::editor::tabs::{edit_tab_line, move_tab_in_line, set_tab_alignment_in_line};
use crate::mdcreader::parse_mdc_structural;
use crate::model::{
    AlphabeticText, DynamicTab, HieroglyphicText, LineAlignment, Superscript, TextDirection,
    TextOrientation, TopItem, TopItemState,
};
use crate::writer::{to_mdc, to_mdc_top_item};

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
    candidates: Vec<String>,
    index: usize,
    separator: String,
    start: usize,
    end: usize,
}

#[derive(Debug, Clone)]
struct Snapshot {
    text: HieroglyphicText,
    caret: usize,
}

pub struct EditorSession {
    text: HieroglyphicText,
    caret: usize,
    mark: Option<usize>,
    code: String,
    separator: String,
    error: Option<String>,
    options: EditorOptions,
    input_mode: InputMode,
    pub arrow_policy: ArrowKeyPolicy,
    undo_stack: Vec<Snapshot>,
    redo_stack: Vec<Snapshot>,
    retry: Option<Retry>,
    possibilities: PossibilityProvider,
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
            caret: 0,
            mark: None,
            code: String::new(),
            separator: " ".to_string(),
            error: None,
            options: EditorOptions::default(),
            input_mode: InputMode::Hieroglyphs,
            arrow_policy: ArrowKeyPolicy::default(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            retry: None,
            possibilities: Arc::new(|code| vec![code.to_string()]),
        }
    }

    pub fn set_possibilities(&mut self, provider: PossibilityProvider) {
        self.possibilities = provider;
    }

    pub fn state(&self) -> EditorState {
        let (start, end) = self.selection_range();
        EditorState {
            mdc: to_mdc(&self.text),
            code: self.code.clone(),
            separator: self.separator.clone(),
            caret: self.caret,
            length: self.text.top_items.len(),
            selection: end - start,
            selection_start: start,
            selection_end: end,
            error: self.error.clone(),
            can_undo: !self.undo_stack.is_empty(),
            can_redo: !self.redo_stack.is_empty(),
            input_mode: self.input_mode,
        }
    }

    pub fn text(&self) -> &HieroglyphicText {
        &self.text
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    pub fn mark(&self) -> Option<usize> {
        self.mark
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

    pub fn arrow_context(&self) -> ArrowContext {
        ArrowContext {
            is_right_to_left: self.is_right_to_left(),
            is_vertical: self.is_vertical(),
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
        let Ok(text) = parse_mdc_structural(mdc) else {
            return false;
        };
        self.set_text(text, undoable);
        true
    }

    pub fn set_text(&mut self, text: HieroglyphicText, undoable: bool) -> EditorChange {
        if undoable {
            self.save_for_undo();
        }
        self.caret = text.top_items.len();
        self.text = text;
        self.mark = None;
        self.clear_code();
        self.error = None;
        self.retry = None;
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
        let limit = self.caret.min(self.text.top_items.len());
        let last_num = self.text.top_items[..limit]
            .iter()
            .rev()
            .find_map(|item| match item {
                TopItem::Superscript(s) => {
                    let digits: String = s
                        .text
                        .trim()
                        .chars()
                        .take_while(|c| c.is_ascii_digit())
                        .collect();
                    digits.parse::<u64>().ok()
                }
                _ => None,
            })
            .unwrap_or(0);
        let next_num = last_num.saturating_add(1);
        self.insert_mdc(&format!("|{next_num}-"))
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

    pub fn insert_mdc(&mut self, mdc: &str) -> EditorChange {
        if !self.code.is_empty() {
            self.accept_separator(" ");
        }
        let Some(items) = self.read(mdc) else {
            self.retry = None;
            return EditorChange { layout: false };
        };
        self.save_for_undo();
        self.replace_selection(&items);
        self.clear_code();
        self.retry = None;
        EditorChange { layout: true }
    }

    pub fn group(&mut self, separator: &str) -> EditorChange {
        if !self.code.is_empty() {
            self.accept_separator(" ");
        }
        let (start, end) = if self.mark.is_none() {
            (self.caret.saturating_sub(2), self.caret)
        } else {
            self.selection_range()
        };
        let slice = self.text.top_items[start..end].to_vec();
        let Some(group) = self.build_group(&slice, separator) else {
            return EditorChange { layout: false };
        };
        self.save_for_undo();
        self.replace_range(start, end, &group);
        self.retry = None;
        EditorChange { layout: true }
    }

    pub fn cartouche(&mut self) -> EditorChange {
        if !self.code.is_empty() {
            self.accept_separator(" ");
        }
        let (start, end) = self.selection_or_previous();
        if start == end {
            return EditorChange { layout: false };
        }
        let inner = self.text.top_items[start..end]
            .iter()
            .map(item_mdc)
            .collect::<Vec<_>>()
            .join("-");
        let Some(items) = self.read(&format!("<-{inner}->")) else {
            return EditorChange { layout: false };
        };
        self.save_for_undo();
        self.replace_range(start, end, &items);
        self.retry = None;
        EditorChange { layout: true }
    }

    pub fn toggle_red(&mut self) -> EditorChange {
        let (start, end) = self.selection_or_previous();
        if start == end {
            return EditorChange { layout: false };
        }
        self.save_for_undo();
        let red = !self.text.top_items[start].state().is_red;
        for item in &mut self.text.top_items[start..end] {
            let mut st = item.state();
            st.is_red = red;
            item.set_state(st);
        }
        self.retry = None;
        EditorChange { layout: true }
    }

    // ---- Dynamic tabs (`%tab`)

    pub fn insert_tab(&mut self) -> EditorChange {
        if !self.code.is_empty() {
            self.accept_separator(" ");
        }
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

    fn change_tab_line<F>(&mut self, change: F) -> bool
    where
        F: FnOnce(&[TopItem], usize) -> Option<Vec<TopItem>>,
    {
        if !self.code.is_empty() {
            self.accept_separator(" ");
        }
        let Some(edit) = edit_tab_line(&self.text.top_items, self.caret, self.mark, change) else {
            return false;
        };
        self.save_for_undo();
        self.text
            .top_items
            .splice(edit.start..edit.end, edit.items);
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
            let first = candidates[0].clone();
            let Some(items) = self.read(&first) else {
                self.retry = None;
                return EditorChange { layout: false };
            };
            self.save_for_undo();
            let (start, end) = self.selection_range();
            let prev_sep = self.separator.clone();
            self.insert_and_group(start, end, &items, &prev_sep);
            if cycle && candidates.len() > 1 {
                next_retry = Some(Retry {
                    candidates,
                    index: 0,
                    separator: prev_sep,
                    start,
                    end,
                });
            }
            self.code.clear();
        } else if self.separator != " " {
            self.save_for_undo();
            let prev_sep = self.separator.clone();
            self.group_before_caret(&prev_sep);
        }
        self.separator = separator.to_string();
        self.retry = next_retry;
        EditorChange { layout: true }
    }

    pub fn next_possibility(&mut self) -> bool {
        let Some(retry) = self.retry.clone() else {
            return false;
        };
        let Some(previous) = self.undo_stack.last().cloned() else {
            return false;
        };
        let index = (retry.index + 1) % retry.candidates.len();
        let Some(items) = self.read(&retry.candidates[index]) else {
            return true;
        };
        self.text = previous.text;
        self.insert_and_group(retry.start, retry.end, &items, &retry.separator);
        self.retry = Some(Retry {
            candidates: retry.candidates,
            index,
            separator: retry.separator,
            start: retry.start,
            end: retry.end,
        });
        true
    }

    pub fn type_character(&mut self, character: &str) -> EditorChange {
        self.code.push_str(character);
        self.error = None;
        self.retry = None;
        EditorChange { layout: false }
    }

    pub fn escape(&mut self) -> EditorChange {
        self.clear_code();
        self.mark = None;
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
        if self.mark.is_some() {
            self.save_for_undo();
            self.replace_selection(&[]);
        } else if self.caret > 0 {
            let idx = self.caret - 1;
            let is_single_char_alpha = matches!(
                self.text.top_items.get(idx),
                Some(TopItem::AlphabeticText(a)) if a.script.as_deref() != Some("+") && !a.text.is_empty()
            );
            let is_single_char_sup = matches!(
                self.text.top_items.get(idx),
                Some(TopItem::Superscript(s)) if !s.text.is_empty()
            );
            self.save_for_undo();
            if is_single_char_alpha {
                let mut remove_item = false;
                if let Some(TopItem::AlphabeticText(a)) = self.text.top_items.get_mut(idx) {
                    a.text.pop();
                    if a.script.as_deref() == Some("t") && a.text.ends_with('^') {
                        a.text.pop();
                    }
                    remove_item = a.text.is_empty();
                }
                if remove_item {
                    self.replace_range(idx, self.caret, &[]);
                }
            } else if is_single_char_sup {
                let mut remove_item = false;
                if let Some(TopItem::Superscript(s)) = self.text.top_items.get_mut(idx) {
                    s.text.pop();
                    remove_item = s.text.is_empty();
                }
                if remove_item {
                    self.replace_range(idx, self.caret, &[]);
                }
            } else {
                self.replace_range(idx, self.caret, &[]);
            }
        } else {
            return None;
        }
        self.retry = None;
        Some(EditorChange { layout: true })
    }

    pub fn delete(&mut self) -> Option<EditorChange> {
        if !self.code.is_empty() || self.separator != " " {
            return None;
        }
        if self.mark.is_some() {
            self.save_for_undo();
            self.replace_selection(&[]);
        } else if self.caret < self.text.top_items.len() {
            self.save_for_undo();
            self.text.top_items.remove(self.caret);
        } else {
            return None;
        }
        self.retry = None;
        Some(EditorChange { layout: true })
    }

    fn type_alphabetic_char(&mut self, character: &str) -> EditorChange {
        let script = self.input_mode.script_code().unwrap_or("l").to_string();
        let chunk = if self.input_mode == InputMode::UppercaseTransliteration {
            format!("^{character}")
        } else {
            character.to_string()
        };
        self.save_for_undo();
        if self.mark.is_some() {
            let item = TopItem::AlphabeticText(AlphabeticText {
                text: chunk,
                script: Some(script),
                state: TopItemState::default(),
            });
            self.replace_selection(&[item]);
        } else if self.caret > 0 {
            let appended = matches!(
                self.text.top_items.get(self.caret - 1),
                Some(TopItem::AlphabeticText(a)) if a.script.as_deref() == Some(script.as_str())
            );
            if appended {
                if let Some(TopItem::AlphabeticText(a)) = self.text.top_items.get_mut(self.caret - 1) {
                    a.text.push_str(&chunk);
                }
            } else {
                let item = TopItem::AlphabeticText(AlphabeticText {
                    text: chunk,
                    script: Some(script),
                    state: TopItemState::default(),
                });
                self.replace_range(self.caret, self.caret, &[item]);
            }
        } else {
            let item = TopItem::AlphabeticText(AlphabeticText {
                text: chunk,
                script: Some(script),
                state: TopItemState::default(),
            });
            self.replace_range(self.caret, self.caret, &[item]);
        }
        if self.input_mode == InputMode::UppercaseTransliteration {
            self.input_mode = InputMode::Transliteration;
        }
        self.error = None;
        self.retry = None;
        EditorChange { layout: true }
    }

    fn type_line_number_char(&mut self, character: &str) -> EditorChange {
        self.save_for_undo();
        if self.mark.is_some() {
            let item = TopItem::Superscript(Superscript {
                text: character.to_string(),
                state: TopItemState::default(),
            });
            self.replace_selection(&[item]);
        } else if self.caret > 0
            && matches!(self.text.top_items.get(self.caret - 1), Some(TopItem::Superscript(_)))
        {
            if let Some(TopItem::Superscript(s)) = self.text.top_items.get_mut(self.caret - 1) {
                s.text.push_str(character);
            }
        } else {
            let item = TopItem::Superscript(Superscript {
                text: character.to_string(),
                state: TopItemState::default(),
            });
            self.replace_range(self.caret, self.caret, &[item]);
        }
        self.error = None;
        self.retry = None;
        EditorChange { layout: true }
    }

    /// Handles a key press. Returns `(handled, change)`.
    pub fn handle_key(&mut self, e: &KeyInput) -> (bool, Option<EditorChange>) {
        let key = e.key.as_str();
        if e.ctrl_key || e.meta_key {
            let lower = key.to_ascii_lowercase();
            match lower.as_str() {
                "z" => {
                    let change = if e.shift_key {
                        self.redo()
                    } else {
                        self.undo()
                    };
                    return (true, change);
                }
                "y" => return (true, self.redo()),
                "a" => return (true, Some(self.select_all())),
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
                "Enter" => return (true, Some(self.insert_mdc("!"))),
                _ => {}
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
            "-" | "Enter" => return (true, Some(self.accept(" ", true, false))),
            ":" | "*" | "&" => return (true, Some(self.accept_separator(key))),
            "!" => return (true, Some(self.insert_mdc("!"))),
            _ => {}
        }
        if key.chars().count() == 1 && !e.alt_key {
            return (true, Some(self.type_character(key)));
        }
        (false, None)
    }

    // ---- Moving

    pub fn move_key(&mut self, key: &str, extend: bool) -> Option<EditorChange> {
        let target = if key.starts_with("Arrow") {
            let step = self.arrow_policy.step(key, &self.arrow_context())?;
            self.caret as isize + step as isize
        } else if key == "Home" {
            0
        } else if key == "End" {
            self.text.top_items.len() as isize
        } else {
            return None;
        };
        let clamped = target.clamp(0, self.text.top_items.len() as isize) as usize;
        Some(self.move_caret(clamped, extend))
    }

    pub fn move_caret(&mut self, position: usize, extend: bool) -> EditorChange {
        let mut layout = false;
        if !self.code.is_empty() {
            layout = self.accept_separator(" ").layout;
        }
        self.separator = " ".to_string();
        if extend && self.mark.is_none() {
            self.mark = Some(self.caret);
        }
        if !extend {
            self.mark = None;
        }
        self.caret = position.min(self.text.top_items.len());
        if self.mark == Some(self.caret) {
            self.mark = None;
        }
        self.retry = None;
        EditorChange { layout }
    }

    pub fn select_all(&mut self) -> EditorChange {
        self.mark = if self.text.top_items.is_empty() {
            None
        } else {
            Some(0)
        };
        self.caret = self.text.top_items.len();
        self.retry = None;
        EditorChange { layout: false }
    }

    // ---- Internals

    fn read(&mut self, mdc: &str) -> Option<Vec<TopItem>> {
        match parse_mdc_structural(mdc) {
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

    fn insert_and_group(
        &mut self,
        start: usize,
        end: usize,
        items: &[TopItem],
        separator: &str,
    ) {
        let len = items.len();
        self.replace_range(start, end, items);
        if separator != " " && len == 1 {
            self.group_before_caret(separator);
        }
    }

    fn group_before_caret(&mut self, separator: &str) {
        if self.caret < 2 {
            return;
        }
        let start = self.caret - 2;
        let end = self.caret;
        let slice = self.text.top_items[start..end].to_vec();
        if let Some(group) = self.build_group(&slice, separator) {
            self.replace_range(start, end, &group);
        }
    }

    fn replace_range(&mut self, start: usize, end: usize, items: &[TopItem]) {
        self.text
            .top_items
            .splice(start..end, items.iter().cloned());
        self.caret = start + items.len();
        self.mark = None;
    }

    fn replace_selection(&mut self, items: &[TopItem]) {
        let (start, end) = self.selection_range();
        self.replace_range(start, end, items);
    }

    pub fn selection_range(&self) -> (usize, usize) {
        match self.mark {
            None => (self.caret, self.caret),
            Some(m) => (self.caret.min(m), self.caret.max(m)),
        }
    }

    pub fn selection_or_previous(&self) -> (usize, usize) {
        match self.mark {
            None => (self.caret.saturating_sub(1), self.caret),
            Some(_) => self.selection_range(),
        }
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
            caret: self.caret,
        }
    }

    fn swap_with_undo(&mut self, is_undo: bool) -> Option<EditorChange> {
        let previous = if is_undo {
            self.undo_stack.pop()?
        } else {
            self.redo_stack.pop()?
        };
        let current = self.snapshot();
        if is_undo {
            self.redo_stack.push(current);
        } else {
            self.undo_stack.push(current);
        }
        self.text = previous.text;
        self.caret = previous.caret;
        self.mark = None;
        self.clear_code();
        self.retry = None;
        Some(EditorChange { layout: true })
    }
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

/// The MdC of one top item without its color/shading toggles (which live on `item.state()`).
pub fn item_mdc(item: &TopItem) -> String {
    to_mdc_top_item(item).trim().trim_end_matches('-').to_string()
}
