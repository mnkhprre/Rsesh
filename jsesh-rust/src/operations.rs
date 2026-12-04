/// Document Operations & Undo-Redo System
///
/// Corresponds to `jsesh.model.ElementObserver` and `jsesh.model.ChangeObserver`
/// from the Java port. Provides undo/redo functionality for all document edits.

use crate::model::*;
use std::collections::VecDeque;

/// Record of a document change for undo/redo functionality.
///
/// Each variant represents a type of edit that can be undone and redone.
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
        element_id: Uuid,
        /// Position from which it was removed
        position: usize,
    },

    /// A hierarch glyph's properties were modified
    ModifyElement {
        /// The ID of the hierarch glyph that was modified
        element_id: Uuid,
        /// The previous orientation
        old_orientation: TextOrientation,
        /// The previous size
        old_size: f32,
    },

    /// A top-level item was reordered
    ReorderElement {
        /// The ID of the item that was moved
        element_id: Uuid,
        /// Previous position
        old_position: usize,
        /// New position
        new_position: usize,
    },
}

/// Observes document changes and maintains undo/redo history.
///
/// Maintains a history of changes that can be undone and redone.
/// Supports a configurable maximum history size.
#[derive(Debug, Default)]
pub struct ChangeObserver {
    /// Recorded changes for undo
    changes: VecDeque<ChangeRecord>,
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
            changes: VecDeque::with_capacity(max_history),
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
    pub fn record_remove(&mut self, element_id: Uuid, position: usize) {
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
    pub fn record_modify(&mut self, element_id: Uuid, old_orientation: TextOrientation, old_size: f32) {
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
    pub fn record_reorder(&mut self, element_id: Uuid, old_position: usize, new_position: usize) {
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
    pub fn changes(&self) -> &VecDeque<ChangeRecord> {
        &self.changes
    }

    /// Get the current history position.
    pub fn history_position(&self) -> usize {
        self.history_pos
    }

    /// Clear the change history.
    pub fn clear(&mut self) {
        self.changes.clear();
        self.history_pos = 0;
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
            observer.record_remove(hieroglyph.id, position);
        }
        ChangeRecord::RemoveElement { element_id, position } => {
            // Re-add the element that was removed
            // We need the hierarchoglyph data - for now, create a placeholder
            // In a full implementation, we'd store the full element data in the record
            let placeholder = Hieroglyph {
                id: element_id,
                sign_code: model::ManuelDeCodage::new("A1"),
                sub_type: model::HieroglyphSubType::Regular,
                orientation: model::TextOrientation::Horizontal,
                size: 1.0,
                in_ligature: false,
                position: model::HieroglyphPosition::Absolute { x: 0.0, y: 0.0 },
            };
            text.top_items.insert(position, model::TopItem::Hieroglyph(placeholder));
            observer.record_add(placeholder, position);
        }
        ChangeRecord::ModifyElement { element_id, old_orientation, old_size } => {
            // Restore previous orientation and size
            if let Some(TopItem::Hieroglyph(h)) = text.top_items.iter().find(|item| item.id() == element_id) {
                // Note: id() needs to be implemented on TopItem
                // This is a simplified version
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
            text.top_items.insert(position, model::TopItem::Hieroglyph(hieroglyph));
            observer.history_pos += 1;
        }
        ChangeRecord::RemoveElement { element_id, position } => {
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

/// Trait for document-level operations (undo/redo).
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

/// Document state that supports undo/redo operations.
///
/// Maintains the model state and change history for undo/redo functionality.
#[derive(Debug, Default)]
pub struct DocumentState {
    /// The current document model
    text: HieroglyphicText,
    /// Change observer for undo/redo history
    observer: ChangeObserver,
}

impl DocumentState {
    /// Create a new empty document state
    pub fn new() -> Self {
        DocumentState {
            text: create_empty_document(),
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

/// Convenience function to create a new document state
pub fn create_document_state() -> DocumentState {
    DocumentState::new()
}

/// Convenience function to add a hierarch glyph with undo support
pub fn add_hieroglyph_with_undo(
    state: &mut DocumentState,
    code: &str,
) -> ModelResult<()> {
    let mut text = state.document_mut().to_owned();
    let result = add_hieroglyph_to_document(&mut text, code)?;
    // Record the change for undo
    if let Some(hieroglyph) = text.top_items.first().and_then(|item| {
        if let model::TopItem::Hieroglyph(h) = item {
            Some(h.clone())
        } else {
            None
        }
    }) {
        observer_mut(record_add(hieroglyph, 0));
    }
    state.document_mut().replace_with(&text);
    Ok(())
}

/// Convenience function to remove a hierarch glyph with undo support
pub fn remove_hieroglyph_with_undo(
    state: &mut DocumentState,
    hierarchoglyph_id: &uuid::Uuid,
) -> ModelResult<()> {
    let mut text = state.document_mut().to_owned();
    let result = remove_hieroglyph_by_id(&mut text, hierarchoglyph_id)?;
    // Record the change for undo
    observer_mut(record_remove(*hieroglyph_id, 0));
    state.document_mut().replace_with(&text);
    Ok(())
}

// Update the model module to include these new types and functions
// We need to add the id() method to TopItem enum variants

// We need to add the id() method implementation to TopItem
// Currently TopItem uses UUIDs stored inside each variant, so we can extract them

/// Extract the UUID from a TopItem variant
fn top_item_id(item: &TopItem) -> Uuid {
    match item {
        TopItem::Hieroglyph(h) => h.id,
        TopItem::Cadrat(c) => c.id,
        TopItem::Cartouche(c) => c.id,
        TopItem::Zone(z) => z.id,
        TopItem::AbsoluteTab(a) => a.position, // Using position as ID for AbsoluteTab
        TopItem::Tab(_) => Uuid::new_v4(), // Placeholder
        TopItem::HRule => Uuid::new_v4(), // Placeholder
        TopItem::RunningAnnotation(r) => r.id,
        TopItem::Other(s) => Uuid::new_v4(), // Placeholder
    }
}