use crate::model::*;
use crate::signs::*;
use crate::undo::*;

// ============================================================
// Convenience Functions
// ============================================================

/// Create a hieroglyph from a sign code string
///
/// # Arguments
/// * `code` - The Gardiner/Manuel de Codage code (e.g., "A1", "G17")
///
/// # Returns
/// * `ModelResult<Hieroglyph>` - The created hierarch glyph
pub fn create_hieroglyph(code: &str) -> ModelResult<Hieroglyph> {
    let mdc = ManuelDeCodage::parse(code)?;
    Ok(Hieroglyph {
        id: crate::model::new_element_id(),
        sign_code: mdc,
        sub_type: HieroglyphSubType::Regular,
        is_mdc_code: true,
        orientation: TextOrientation::Horizontal,
        size: 1.0,
        in_ligature: false,
        is_grammar: false,
        position: HieroglyphPosition::Absolute { x: 0.0, y: 0.0 },
        modifiers: Vec::new(),
        ending_code: ModelWordEnding::None,
        state: TopItemState::default(),
    })
}

/// Convenience function to add a hierarch glyph to a document
pub fn add_hieroglyph_to_document(text: &mut HieroglyphicText, code: &str) -> ModelResult<()> {
    let hieroglyph = create_hieroglyph(code)?;
    // Simplified: just push a top item
    text.top_items.push(TopItem::Hieroglyph(hieroglyph));
    Ok(())
}

/// Convenience function to remove a hierarch glyph by ID
pub fn remove_hieroglyph_by_id(text: &mut HieroglyphicText, id: &uuid::Uuid) -> ModelResult<()> {
    let original_len = text.top_items.len();
    let id_to_remove = *id;
    text.top_items.retain(|item| {
        if let TopItem::Hieroglyph(h) = item {
            h.id != id_to_remove
        } else {
            true
        }
    });
    if text.top_items.len() < original_len {
        Ok(())
    } else {
        Err(ModelError::ObserverNotFound)
    }
}

/// Convenience function to get sign database
pub fn get_sign_database() -> ModelResult<Box<dyn SignDatabase>> {
    create_sign_database()
}

/// Convenience function to create a document state with undo/redo support
pub fn create_document_state_fn() -> DocumentState {
    DocumentState::new()
}

/// Convenience function to add a hierarch glyph with undo support
pub fn add_hieroglyph_with_undo(state: &mut DocumentState, code: &str) -> ModelResult<()> {
    let mut text = state.document_mut().to_owned();
    add_hieroglyph_to_document(&mut text, code)?;
    // The added hieroglyph is pushed at the end; record it at that position.
    let position = text.top_items.len().saturating_sub(1);
    if let Some(TopItem::Hieroglyph(hieroglyph)) = text.top_items.last() {
        state
            .observer_mut()
            .record_add(hieroglyph.clone(), position);
    }
    state.document_mut().replace_with(&text);
    Ok(())
}

/// Convenience function to remove a hierarch glyph with undo support
pub fn remove_hieroglyph_with_undo(state: &mut DocumentState, id: &uuid::Uuid) -> ModelResult<()> {
    let mut text = state.document_mut().to_owned();
    // Find position, remove it, and record the complete removed item for restore.
    let position = text
        .top_items
        .iter()
        .position(|item| matches!(item, TopItem::Hieroglyph(h) if h.id == *id))
        .ok_or(ModelError::ObserverNotFound)?;
    let removed = text.top_items.remove(position);
    state.observer_mut().record_remove(removed, position);
    state.document_mut().replace_with(&text);
    Ok(())
}

// Helper method for replacing document text
impl HieroglyphicText {
    fn replace_with(&mut self, other: &HieroglyphicText) {
        self.top_items = other.top_items.clone();
        self.metadata = other.metadata.clone();
    }
}
