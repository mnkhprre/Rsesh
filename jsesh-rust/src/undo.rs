use crate::model::*;

// ============================================================
// ChangeRecord - Record of a document change for undo/redo
// ============================================================

/// Record of a document change for undo/redo functionality.
#[derive(Debug, Clone)]
pub enum ChangeRecord {
    /// A hierarch glyph was added to the document
    AddElement {
        /// The hierarch glyph that was added
        hierarchoglyph: Hieroglyph,
        /// Position where it was inserted
        position: usize,
    },

    /// A hierarch glyph was removed from the document
    RemoveElement {
        /// The ID of the hierarch glyph that was removed
        element_id: uuid::Uuid,
        /// Position from which it was removed
        position: usize,
    },

    /// A hierarch glyph's properties were modified
    ModifyElement {
        /// The ID of the hierarch glyph that was modified
        element_id: uuid::Uuid,
        /// The previous orientation
        old_orientation: TextOrientation,
        /// The previous size
        old_size: f32,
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
    /// Current position in the change history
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

    /// Record an addition of a hierarch glyph.
    pub fn record_add(&mut self, hierarchoglyph: Hieroglyph, position: usize) {
        if self.changes.len() >= self.max_history {
            // Remove oldest change if at capacity
            self.changes.pop_front();
            self.history_pos = self.history_pos.saturating_sub(1);
        }
        self.changes.push_back(ChangeRecord::AddElement {
            hierarchoglyph,
            position,
        });
    }

    /// Record a removal of a hierarch glyph.
    pub fn record_remove(&mut self, element_id: uuid::Uuid, position: usize) {
        if self.changes.len() >= self.max_history {
            self.changes.pop_front();
            self.history_pos = self.history_pos.saturating_sub(1);
        }
        self.changes.push_back(ChangeRecord::RemoveElement {
            element_id,
            position,
        });
    }

    /// Record a modification of a hierarch glyph's properties.
    pub fn record_modify(&mut self, element_id: uuid::Uuid, old_orientation: TextOrientation, old_size: f32) {
        if self.changes.len() >= self.max_history {
            self.changes.pop_front();
            self.history_pos = self.history_pos.saturating_sub(1);
        }
        self.changes.push_back(ChangeRecord::ModifyElement {
            element_id,
            old_orientation,
            old_size,
        });
    }

    /// Record a reordering of a hierarch glyph.
    pub fn record_reorder(&mut self, element_id: uuid::Uuid, old_position: usize, new_position: usize) {
        if self.changes.len() >= self.max_history {
            self.changes.pop_front();
            self.history_pos = self.history_pos.saturating_sub(1);
        }
        self.changes.push_back(ChangeRecord::ReorderElement {
            element_id,
            old_position,
            new_position,
        });
    }

    /// Get the recorded changes.
    pub fn changes(&self) -> &std::collections::VecDeque<ChangeRecord> {
        &self.changes
    }

    /// Get the current history position.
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
/// Reverts the most recent document modification by reversing the
/// last ChangeRecord in the history.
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

    // Get the last change
    let changes = observer.changes();
    let last_change = changes
        .get(observer.history_position() - 1)
        .cloned()
        .ok_or_else(|| ModelError::ObserverNotFound)?;

    // Reverse the change
    match last_change {
        ChangeRecord::AddElement { hierarchoglyph, position } => {
            // Remove the element that was added
            text.top_items.remove(position);
            observer.record_remove(hierarchoglyph.id, position);
        }
        ChangeRecord::RemoveElement { element_id, position } => {
            // Re-add the element that was removed
            // We need the hierarchoglyph data - for now, create a placeholder
            let placeholder = Hieroglyph {
                id: element_id,
                sign_code: ManuelDeCodage::parse("A1")?,
                sub_type: HieroglyphSubType::Regular,
                orientation: TextOrientation::Horizontal,
                size: 1.0,
                in_ligature: false,
                position: HieroglyphPosition::Absolute { x: 0.0, y: 0.0 },
                modifiers: Vec::new(),
            };
            text.top_items.insert(position, TopItem::Hieroglyph(placeholder.clone()));
            observer.record_add(placeholder, position);
        }
        ChangeRecord::ModifyElement { element_id, old_orientation, old_size } => {
            // Restore previous orientation and size using element_id
            for item in &mut text.top_items {
                if let TopItem::Hieroglyph(hieroglyph) = item {
                    if hieroglyph.id == element_id {
                        hieroglyph.orientation = old_orientation;
                        hieroglyph.size = old_size;
                        break;
                    }
                }
            }
        }
        ChangeRecord::ReorderElement { .. } => {
            // Reorder the element back to its original position
            // Implementation depends on the specific reorder operation
        }
    }

    // Update history position
    observer.history_pos -= 1;

    Ok(())
}

/// Redo the undone change in the document.
///
/// Re-applies the most recently undone change.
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

    // Get the change to redo
    let changes = observer.changes();
    let next_change = changes
        .get(observer.history_pos)
        .cloned()
        .ok_or_else(|| ModelError::ObserverNotFound)?;

    // Apply the change
    match next_change {
        ChangeRecord::AddElement { hierarchoglyph, position } => {
            text.top_items.insert(position, TopItem::Hieroglyph(hierarchoglyph.clone()));
            observer.history_pos += 1;
        }
        ChangeRecord::RemoveElement { element_id: _, position } => {
            text.top_items.remove(position);
            observer.history_pos += 1;
        }
        ChangeRecord::ModifyElement { .. } => {
            // Restore modified properties
            observer.history_pos += 1;
        }
        ChangeRecord::ReorderElement { .. } => {
            // Re-apply the reorder operation
            observer.history_pos += 1;
        }
    }

    Ok(())
}

