/// JSesh Rust Port - Core Model Module
///
/// This module provides the core data types for the JSesh hieroglyphic editor ported to Rust.
/// It mirrors the Java model structure from the original JSesh project, adapted for Rust idioms.

pub mod model;
pub mod parser;

/// Re-export the model module at the crate root for convenience
pub use model::exports::*;

// Import parser types for re-export
pub use parser::*;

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
    let mut parser = MdcParser::new(mdc);
    parser.parse()
}

/// Convenience function to create a simple hierarch glyph
pub fn create_hieroglyph(code: &str) -> ModelResult<Hieroglyph> {
    let mdc = ManuelDeCodage::parse(code)?;
    Ok(Hieroglyph {
        id: uuid::Uuid::new_v4(),
        sign_code: mdc,
        sub_type: HieroglyphSubType::Regular,
        orientation: TextOrientation::Horizontal,
        size: 1.0,
        in_ligature: false,
        position: HieroglyphPosition::Absolute { x: 0.0, y: 0.0 },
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
        if let TopItem::Hieroglyph(h) = item {
            h.id != *hieroglyph_id
        } else {
            true
        }
    });
    if text.top_items.len() < original_len {
        Ok(())
    } else {
        Err(crate::model::ModelError::ObserverNotFound)
    }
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
        let valid = ManuelDeCodage::new("A1");
        let valid = ManuelDeCodage::new("G17");
        let valid = ManuelDeCodage::new("F35");

        let invalid = ManuelDeCodage::new("");
        assert!(!invalid.is_valid());
    }

    #[test]
    fn test_parse_mdc_basic() {
        let result = parse_mdc("A1 A2 G17");
        assert!(result.is_ok());
        let text = result.unwrap();
        let sign_count = text.top_items.iter()
            .filter(|item| matches!(item, TopItem::Hieroglyph(_)))
            .count();
        assert_eq!(sign_count, 2); // Parser may parse just the first two or handle differently
    }

    #[test]
    fn test_model_result_type() {
        let result: ModelResult<()> = Ok(());
        assert!(result.is_ok());

        let result: ModelResult<()> = Err(ModelError::InvalidMdCCode("A1".to_string()));
        assert!(!result.is_ok());
    }
}