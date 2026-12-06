//! Dynamic-tab commands of the editor on a list of top items.

use crate::model::{LineAlignment, TopItem};
use crate::tab_line::TabLine;

/// What a tab command changes: the items `[start, end)` are replaced by `items`.
#[derive(Debug, Clone, PartialEq)]
pub struct TabLineEdit {
    pub start: usize,
    pub end: usize,
    pub items: Vec<TopItem>,
}

/// The index of the tab a tab command works on: the first tab in the selection,
/// else the item just before the cursor, else the item just after it.
pub fn tab_near_caret(items: &[TopItem], caret: usize, mark: Option<usize>) -> Option<usize> {
    if let Some(m) = mark {
        let lo = caret.min(m).min(items.len());
        let hi = caret.max(m).min(items.len());
        for (i, item) in items.iter().enumerate().take(hi).skip(lo) {
            if matches!(item, TopItem::Tab(_)) {
                return Some(i);
            }
        }
    }
    if caret > 0 && matches!(items.get(caret - 1), Some(TopItem::Tab(_))) {
        return Some(caret - 1);
    }
    if caret < items.len() && matches!(items.get(caret), Some(TopItem::Tab(_))) {
        return Some(caret);
    }
    None
}

/// The range `[start, end)` of the line which contains the item at `index`:
/// the items between two line or page breaks (the break ending the line is excluded).
pub fn line_bounds(items: &[TopItem], index: usize) -> (usize, usize) {
    let mut start = index.min(items.len());
    while start > 0 && !items[start - 1].is_break() {
        start -= 1;
    }
    let mut end = index.min(items.len());
    while end < items.len() && !items[end].is_break() {
        end += 1;
    }
    (start, end)
}

/// Applies a change to the line of the tab near the cursor.
pub fn edit_tab_line<F>(
    items: &[TopItem],
    caret: usize,
    mark: Option<usize>,
    change: F,
) -> Option<TabLineEdit>
where
    F: FnOnce(&[TopItem], usize) -> Option<Vec<TopItem>>,
{
    let tab_index = tab_near_caret(items, caret, mark)?;
    let (start, end) = line_bounds(items, tab_index);
    let changed = change(&items[start..end], tab_index - start)?;
    Some(TabLineEdit {
        start,
        end,
        items: changed,
    })
}

/// Moves the tab to the next stop (`delta = 1`) or the previous one (`-1`).
pub fn move_tab_in_line(line: &[TopItem], position: usize, delta: i32) -> Option<Vec<TopItem>> {
    TabLine::move_tab(line, position, delta)
}

/// Sets the alignment of the cell before the tab at `position`.
pub fn set_tab_alignment_in_line(
    line: &[TopItem],
    position: usize,
    alignment: LineAlignment,
) -> Option<Vec<TopItem>> {
    let TopItem::Tab(tab) = line.get(position)? else {
        return None;
    };
    if tab.alignment == alignment {
        return None;
    }
    let mut result = line.to_vec();
    result[position] = TopItem::Tab(tab.with_alignment(alignment));
    Some(result)
}
