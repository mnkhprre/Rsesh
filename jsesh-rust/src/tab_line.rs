//! Dynamic tabs of one line of text (`jsesh.model.TabLine`).

use crate::model::{DynamicTab, TopItem, TAB_AUTO};

/// Helpers for the dynamic tabs ([`DynamicTab`]) of one line of text.
pub struct TabLine;

impl TabLine {
    /// The stop index of each item of a line: its stop index if it is a tab, else `0`.
    pub fn stop_indexes(line: &[TopItem]) -> Vec<u32> {
        let mut result = vec![0; line.len()];
        let mut previous = 0u32;
        for (i, item) in line.iter().enumerate() {
            if let TopItem::Tab(tab) = item {
                previous = DynamicTab::resolve_index(tab.index, previous);
                result[i] = previous;
            }
        }
        result
    }

    /// Moves a tab to the next (`delta = 1`) or previous (`delta = -1`) tab stop.
    ///
    /// Returns `None` if the tab can't move (e.g., before stop 1 or onto/before the previous tab).
    pub fn move_tab(line: &[TopItem], position: usize, delta: i32) -> Option<Vec<TopItem>> {
        let Some(TopItem::Tab(_)) = line.get(position) else {
            return None;
        };
        let old = Self::stop_indexes(line);
        let mut previous = 0u32;
        for (i, item) in line.iter().enumerate().take(position) {
            if matches!(item, TopItem::Tab(_)) {
                previous = old[i];
            }
        }
        let target = old[position] as i64 + delta as i64;
        if target <= previous as i64 {
            return None;
        }
        let target = target as u32;
        let mut result = line.to_vec();
        for i in position..line.len() {
            let TopItem::Tab(tab) = line[i] else {
                continue;
            };
            let index = if i == position {
                target
            } else {
                old[i].max(previous + 1)
            };
            let auto = index == previous + 1 && (i == position || !tab.has_explicit_index());
            let written = if auto { TAB_AUTO } else { index };
            if written != tab.index {
                result[i] = TopItem::Tab(tab.with_index(written));
            }
            previous = index;
        }
        Some(result)
    }
}
