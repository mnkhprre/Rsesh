/// JSesh Rust Port - Core Model Module
///
/// This module provides the core data types for the JSesh hieroglyphic editor ported to Rust.
/// It mirrors the Java model structure from the original JSesh project, adapted for Rust idioms.

pub mod model;
pub mod parser;
pub mod sign_database;
pub mod operations;

/// Re-export the model module at the crate root for convenience
pub use model::exports::*;

// Import parser types for re-export
pub use parser::*;

// Import sign database
pub use sign_database::*;

// Import operations
pub use operations::*;

// ============================================================
// Model Types (re-exported from model module)
// ============================================================

/// Egyptian hieroglyphic text document
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HieroglyphicText {
    pub top_items: Vec<TopItem>,
    pub metadata: ModelMetadata,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ModelMetadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub creation_date: Option<String>,
    pub commentary: Option<String>,
}

/// ============================================================
// Convenience Functions
// ============================================================

/// Convenience function to create a basic empty document
pub fn create_empty_document() -> HieroglyphicText {
    HieroglyphicText {
        top_items: Vec::new(),
        metadata: ModelMetadata {
            title: None,
            author: None,
            creation_date: None,
            commentary: None,
        },
    }
}

/// Convenience function to parse an MDC string into a HieroglyphicText model
pub fn parse_mdc(mdc: &str) -> ModelResult<HieroglyphicText> {
    use crate::parser::MdcParser;
    let mut parser = MdcParser::new(mdc);
    parser.parse()
}

/// Convenience function to create a simple hierarch glyph
pub fn create_hieroglyph(code: &str) -> ModelResult<Hieroglyph> {
    let mdc = model::ManuelDeCodage::parse(code)?;
    Ok(Hieroglyph {
        id: uuid::Uuid::new_v4(),
        sign_code: mdc,
        sub_type: model::HieroglyphSubType::Regular,
        orientation: model::TextOrientation::Horizontal,
        size: 1.0,
        in_ligature: false,
        position: model::HieroglyphPosition::Absolute { x: 0.0, y: 0.0 },
    })
}

/// Convenience function to add a hierarch glyph to a document
pub fn add_hieroglyph_to_document(
    text: &mut HieroglyphicText,
    code: &str,
) -> ModelResult<()> {
    let hieroglyph = create_hieroglyph(code)?;
    // Simplified: just push a top item
    use crate::model::TopItem::Hieroglyph as HieroglyphTopItem;
    text.top_items.push(HieroglyphTopItem(hieroglyph));
    Ok(())
}

/// Convenience function to remove a hierarch glyph by ID
pub fn remove_hieroglyph_by_id(text: &mut HieroglyphicText, hierarchoglyph_id: &uuid::Uuid) -> ModelResult<()> {
    let original_len = text.top_items.len();
    text.top_items.retain(|item| {
        if let model::TopItem::Hieroglyph(h) = item {
            h.id != *hieroglyph_id
        } else {
            true
        }
    });
    if text.top_items.len() < original_len {
        Ok(())
    } else {
        Err(model::ModelError::ObserverNotFound)
    }
}

/// Convenience function to get sign database
pub fn get_sign_database() -> ModelResult<Box<dyn sign_database::SignDatabase>> {
    sign_database::create_sign_database()
}

/// Convenience function to create a document state with undo/redo support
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
        state.observer_mut().record_add(hieroglyph, 0);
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
    state.observer_mut().record_remove(*hieroglyph_id, 0);
    state.document_mut().replace_with(&text);
    Ok()
}

// ============================================================
// Test module
// ============================================================

/// Test module - will be expanded as the port progresses
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_empty_document() {
        let doc = create_empty_document();
        assert!(doc.top_items.is_empty());
        assert!(doc.metadata.title.is_none());
    }

    #[test]
    fn test_create_hieroglyph() {
        let hier = create_hieroglyph("A1").unwrap();
        assert_eq!(hier.sign_code.as_str(), "A1");
        assert!(hier.is_valid());
    }

    #[test]
    fn test_add_hieroglyph_to_document() {
        let mut doc = create_empty_document();
        add_hieroglyph_to_document(&mut doc, "A1").unwrap();
        assert_eq!(doc.top_items.len(), 1);
    }

    #[test]
    fn test_mdc_code_validity() {
        let valid = model::ManuelDeCodage::new("A1");
        let valid = model::ManuelDeCodage::new("G17");
        let valid = model::ManuelDeCodage::new("F35");

        let invalid = model::ManuelDeCodage::new("");
        assert!(!invalid.is_valid());
    }

    #[test]
    fn test_text_orientation_enum() {
        use crate::model::TextOrientation;
        assert_eq!(
            format!("{:?}", TextOrientation::Horizontal),
            "Horizontal"
        );
        assert_eq!(
            format!("{:?}", TextOrientation::Vertical),
            "Vertical"
        );
    }

    #[test]
    fn test_model_result_type() {
        let result: ModelResult<()> = Ok(());
        assert!(result.is_ok());

        let result: ModelResult<()> = Err(model::ModelError::InvalidMdCCode("A1".to_string()));
        assert!(!result.is_ok());
    }

    #[test]
    fn test_create_document_state() {
        let state = create_document_state();
        assert!(state.can_undo());
        assert!(!state.can_redo());
    }

    #[test]
    fn test_document_operations() {
        let mut state = create_document_state();
        // Add a sign
        add_hieroglyph_with_undo(&mut state, "A1").unwrap();
        assert!(state.can_undo());
        // Undo the addition
        undo_change(&mut state.text, &mut state.observer).unwrap();
        assert!(!state.can_undo());
        // Redo the addition
        redo_change(&mut state.text, &mut state.observer).unwrap();
        assert!(state.can_undo());
    }
}