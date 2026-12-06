use crate::model::*;

// ============================================================
// ChangeRecord - Record of a document change for undo/redo
// ============================================================

/// Record of a document change for undo/redo functionality.
#[derive(Debug, Clone)]
pub enum ChangeRecord {
    /// A hieroglyph was added to the document
    AddElement {
        /// The hieroglyph that was added
        hierarchoglyph: Hieroglyph,
        /// Position where it was inserted
        position: usize,
    },

    /// A top-level item was removed from the document
    RemoveElement {
        /// The complete removed item (so it can be restored)
        element: TopItem,
        /// Position from which it was removed
        position: usize,
    },

    /// A hieroglyph's properties were modified
    ModifyElement {
        /// The ID of the hieroglyph that was modified
        element_id: uuid::Uuid,
        /// The previous orientation
        old_orientation: TextOrientation,
        /// The previous size
        old_size: f32,
        /// The new orientation
        new_orientation: TextOrientation,
        /// The new size
        new_size: f32,
    },

    /// A top-level item was reordered
    ReorderElement {
        /// The ID of the item that was moved
        element_id: uuid::Uuid,
        /// Previous position
        old_position: usize,
        /// New position
        new_position: usize,
    },
}

/// Change observer for undo/redo history
#[derive(Debug, Default)]
pub struct ChangeObserver {
    /// Recorded changes for undo
    changes: std::collections::VecDeque<ChangeRecord>,
    /// Current position in the change history (number of applied changes)
    history_pos: usize,
    /// Maximum number of changes to keep in history
    max_history: usize,
}

impl ChangeObserver {
    /// Create a new change observer with a history limit.
    ///
    /// # Arguments
    /// * `max_history` - Maximum number of changes to keep in history
    pub fn new(max_history: usize) -> Self {
        ChangeObserver {
            changes: std::collections::VecDeque::with_capacity(max_history),
            history_pos: 0,
            max_history,
        }
    }

    /// Record an addition of a hieroglyph.
    pub fn record_add(&mut self, hierarchoglyph: Hieroglyph, position: usize) {
        self.push_change(ChangeRecord::AddElement {
            hierarchoglyph,
            position,
        });
    }

    /// Record a removal of a top-level item.
    ///
    /// The complete removed `TopItem` must be provided so undo can restore it.
    pub fn record_remove(&mut self, element: TopItem, position: usize) {
        self.push_change(ChangeRecord::RemoveElement { element, position });
    }

    /// Record a modification of a hieroglyph's properties (orientation/size).
    pub fn record_modify(
        &mut self,
        element_id: uuid::Uuid,
        old_orientation: TextOrientation,
        old_size: f32,
        new_orientation: TextOrientation,
        new_size: f32,
    ) {
        self.push_change(ChangeRecord::ModifyElement {
            element_id,
            old_orientation,
            old_size,
            new_orientation,
            new_size,
        });
    }

    /// Record a reordering of a top-level item.
    pub fn record_reorder(
        &mut self,
        element_id: uuid::Uuid,
        old_position: usize,
        new_position: usize,
    ) {
        self.push_change(ChangeRecord::ReorderElement {
            element_id,
            old_position,
            new_position,
        });
    }

    /// Push a change, discarding any redo tail and enforcing `max_history`.
    fn push_change(&mut self, change: ChangeRecord) {
        if self.max_history == 0 {
            return;
        }
        // A new change invalidates the redo tail.
        self.changes.truncate(self.history_pos);
        // Remove oldest change if at capacity.
        if self.changes.len() >= self.max_history {
            self.changes.pop_front();
        }
        self.changes.push_back(change);
        self.history_pos = self.changes.len();
    }

    /// Get the recorded changes.
    pub fn changes(&self) -> &std::collections::VecDeque<ChangeRecord> {
        &self.changes
    }

    /// Get the current history position (number of applied changes).
    pub fn history_position(&self) -> usize {
        self.history_pos
    }

    /// Get whether undo is available.
    pub fn can_undo(&self) -> bool {
        self.history_pos > 0
    }

    /// Get whether redo is available.
    pub fn can_redo(&self) -> bool {
        self.history_pos < self.changes.len()
    }
}

/// Document state that supports undo/redo operations
#[derive(Debug, Default)]
pub struct DocumentState {
    /// The current document model
    text: HieroglyphicText,
    /// Change observer for undo/redo history
    observer: ChangeObserver,
}

impl DocumentState {
    /// Create a new empty document state
    ///
    /// Creates a new empty document state with undo/redo support.
    /// Keeps the last 50 changes in history by default.
    pub fn new() -> Self {
        DocumentState {
            text: HieroglyphicText::default(),
            observer: ChangeObserver::new(50), // Keep last 50 changes
        }
    }

    /// Get a reference to the current document
    pub fn document(&self) -> &HieroglyphicText {
        &self.text
    }

    /// Get a mutable reference to the current document
    pub fn document_mut(&mut self) -> &mut HieroglyphicText {
        &mut self.text
    }

    /// Get the change observer
    pub fn observer(&self) -> &ChangeObserver {
        &self.observer
    }

    /// Get the change observer mutable
    pub fn observer_mut(&mut self) -> &mut ChangeObserver {
        &mut self.observer
    }
}

/// Document operations trait
pub trait DocumentOperations: Send + Sync {
    /// Undo the last change.
    fn undo(&mut self) -> ModelResult<()>;

    /// Redo the undone change.
    fn redo(&mut self) -> ModelResult<()>;

    /// Get whether undo is available.
    fn can_undo(&self) -> bool;

    /// Get whether redo is available.
    fn can_redo(&self) -> bool;
}

impl DocumentOperations for DocumentState {
    fn undo(&mut self) -> ModelResult<()> {
        undo_change(&mut self.text, &mut self.observer)
    }

    fn redo(&mut self) -> ModelResult<()> {
        redo_change(&mut self.text, &mut self.observer)
    }

    fn can_undo(&self) -> bool {
        self.observer.can_undo()
    }

    fn can_redo(&self) -> bool {
        self.observer.can_redo()
    }
}

/// Undo the last change in the document.
///
/// Reverts the most recent document modification by applying the inverse of
/// the change at `history_pos - 1`, then moves the history position back.
/// Undo does NOT record new changes; it only shifts `history_pos`.
///
/// # Arguments
/// * `text` - The document to undo changes in
/// * `observer` - The ChangeObserver tracking the changes
///
/// # Returns
/// * `ModelResult<()>` - Success or error
pub fn undo_change(text: &mut HieroglyphicText, observer: &mut ChangeObserver) -> ModelResult<()> {
    if !observer.can_undo() {
        return Err(ModelError::ObserverNotFound);
    }

    let change = observer
        .changes()
        .get(observer.history_position() - 1)
        .cloned()
        .ok_or(ModelError::ObserverNotFound)?;

    apply_inverse(text, &change)?;

    // Move history position back (do not record inverse changes).
    // `history_pos` is private; we adjust via length bookkeeping.
    observer.shift_history_pos(-1);

    Ok(())
}

/// Redo the undone change in the document.
///
/// Re-applies the change at `history_pos`, then moves the history position
/// forward. Redo does NOT record new changes; it only shifts `history_pos`.
///
/// # Arguments
/// * `text` - The document to redo changes in
/// * `observer` - The ChangeObserver tracking the changes
///
/// # Returns
/// * `ModelResult<()>` - Success or error
pub fn redo_change(text: &mut HieroglyphicText, observer: &mut ChangeObserver) -> ModelResult<()> {
    if !observer.can_redo() {
        return Err(ModelError::ObserverNotFound);
    }

    let change = observer
        .changes()
        .get(observer.history_position())
        .cloned()
        .ok_or(ModelError::ObserverNotFound)?;

    apply_change(text, &change)?;

    observer.shift_history_pos(1);

    Ok(())
}

/// Apply a change forward.
fn apply_change(text: &mut HieroglyphicText, change: &ChangeRecord) -> ModelResult<()> {
    match change {
        ChangeRecord::AddElement {
            hierarchoglyph,
            position,
        } => {
            let pos = (*position).min(text.top_items.len());
            text.top_items
                .insert(pos, TopItem::Hieroglyph(hierarchoglyph.clone()));
        }
        ChangeRecord::RemoveElement {
            element: _,
            position,
        } => {
            if *position >= text.top_items.len() {
                return Err(ModelError::ObserverNotFound);
            }
            text.top_items.remove(*position);
        }
        ChangeRecord::ModifyElement {
            element_id,
            new_orientation,
            new_size,
            ..
        } => {
            let h = find_hieroglyph_mut(text, *element_id)?;
            h.orientation = *new_orientation;
            h.size = *new_size;
        }
        ChangeRecord::ReorderElement {
            old_position,
            new_position,
            ..
        } => {
            move_item(text, *old_position, *new_position)?;
        }
    }
    Ok(())
}

/// Apply the inverse of a change (undo).
fn apply_inverse(text: &mut HieroglyphicText, change: &ChangeRecord) -> ModelResult<()> {
    match change {
        ChangeRecord::AddElement { position, .. } => {
            if *position >= text.top_items.len() {
                return Err(ModelError::ObserverNotFound);
            }
            text.top_items.remove(*position);
        }
        ChangeRecord::RemoveElement { element, position } => {
            let pos = (*position).min(text.top_items.len());
            text.top_items.insert(pos, element.clone());
        }
        ChangeRecord::ModifyElement {
            element_id,
            old_orientation,
            old_size,
            ..
        } => {
            let h = find_hieroglyph_mut(text, *element_id)?;
            h.orientation = *old_orientation;
            h.size = *old_size;
        }
        ChangeRecord::ReorderElement {
            old_position,
            new_position,
            ..
        } => {
            // Reverse: move back from new_position to old_position
            move_item(text, *new_position, *old_position)?;
        }
    }
    Ok(())
}

fn find_hieroglyph_mut(
    text: &mut HieroglyphicText,
    id: uuid::Uuid,
) -> ModelResult<&mut Hieroglyph> {
    for item in &mut text.top_items {
        if let TopItem::Hieroglyph(h) = item {
            if h.id == id {
                return Ok(h);
            }
        }
    }
    Err(ModelError::ObserverNotFound)
}

fn move_item(text: &mut HieroglyphicText, from: usize, to: usize) -> ModelResult<()> {
    let len = text.top_items.len();
    if from >= len || to >= len {
        return Err(ModelError::ObserverNotFound);
    }
    if from == to {
        return Ok(());
    }
    let item = text.top_items.remove(from);
    text.top_items.insert(to, item);
    Ok(())
}

impl ChangeObserver {
    /// Shift history position by a signed delta, clamped to valid range.
    fn shift_history_pos(&mut self, delta: isize) {
        let len = self.changes.len() as isize;
        let new_pos = (self.history_pos as isize + delta).clamp(0, len);
        self.history_pos = new_pos as usize;
    }
}
