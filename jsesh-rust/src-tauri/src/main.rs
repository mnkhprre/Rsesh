use tauri::Manager;
use serde::Serialize;
use std::error::Error;

// Import from the main jsesh-rust crate
mod jsesh_core;

use jsesh_core::{
    parse_mdc, add_hieroglyph_to_document, create_empty_document,
    remove_hieroglyph_by_id, update_hieroglyph_properties, HieroglyphicText,
    ModelError, ModelResult, TextOrientation,
};

// ============================================================
// Tauri Commands - Rust backend API
// These functions are callable from the Vue/React/Svelte frontend
// via `window.tauri.command_name()`.
// ============================================================

// ============================================================
// MDC Parsing Commands

/// Parse an MDC string into a HieroglyphicText model.
///
/// Accepts MDC encoded strings like "A1 A2 G17", "%zone[test](A1)",
/// or complex combinations with ligatures, zones, etc.
///
/// # Arguments
/// * `mdc` - The MDC string to parse
///
/// # Returns
/// * `Result<String, String>` - JSON-serialized model or error message
#[tauri::command]
fn parse_mdc_command(mdc: String) -> Result<String, String> {
    let text = parse_mdc(&mdc);
    match text {
        Ok(model) => {
            serde_json::to_string(&model)
                .map_err(|e| format!("Serialization error: {}", e))
        }
        Err(e) => Err(e.to_string()),
    }
}

/// Render a parsed model to SVG string placeholder.
///
/// # Arguments
/// * `model_json` - JSON-serialized HieroglyphicText model
///
/// # Returns
/// * `Result<String, String>` - SVG representation or error message
#[tauri::command]
fn render_to_svg(model_json: String) -> Result<String, String> {
    if let Ok(model) = serde_json::from_str::<HieroglyphicText>(&model_json) {
        let sign_codes: Vec<String> = model
            .top_items
            .iter()
            .filter_map(|item| {
                if let TopItem::Hieroglyph(hieroglyph) = item {
                    Some(hieroglyph.sign_code.as_str().to_string())
                } else {
                    None
                }
            })
            .collect();
        Ok(format!(
            "<svg xmlns='http://www.w3.org/2000/svg'><text>{}</text></svg>",
            sign_codes.join(" ")
        ))
    } else {
        Err("Invalid model JSON".to_string())
    }
}

// ============================================================
// Document Editing Commands

/// Create a new empty document.
///
/// # Returns
/// * `Result<String, String>` - JSON-serialized empty HieroglyphicText
#[tauri::command]
fn create_empty_document_command() -> Result<String, String> {
    let text = create_empty_document();
    serde_json::to_string(&text)
        .map_err(|e| format!("Serialization error: {}", e))
}

/// Add a hierarch glyph to the document.
///
/// # Arguments
/// * `model_json` - JSON-serialized HieroglyphicText model
/// * `code` - The MDC sign code to add (e.g., "A1", "G17")
///
/// # Returns
/// * `Result<String, String>` - Updated JSON-serialized model or error message
#[tauri::command]
fn add_hieroglyph_command(
    model_json: String,
    code: String,
) -> Result<String, String> {
    let mut text: HieroglyphicText = serde_json::from_str(&model_json)
        .map_err(|e| format!("Invalid model JSON: {}", e))?;

    let result = add_hieroglyph_to_document(&mut text, &code);
    match result {
        Ok(()) => serde_json::to_string(&text)
            .map_err(|e| format!("Serialization error: {}", e)),
        Err(e) => Err(e.to_string()),
    }
}

/// Remove a hierarch glyph from the document by ID.
///
/// # Arguments
/// * `model_json` - JSON-serialized HieroglyphicText model
/// * `hieroglyph_id` - The UUID of the hierarch glyph to remove
///
/// # Returns
/// * `Result<String, String>` - Updated JSON-serialized model or error message
#[tauri::command]
fn remove_hieroglyph_command(
    model_json: String,
    hierarchoglyph_id: String,
) -> Result<String, String> {
    let mut text: HieroglyphicText = serde_json::from_str(&model_json)
        .map_err(|e| format!("Invalid model JSON: {}", e))?;

    let id = hierarchoglyph_id.parse::<Uuid>()
        .map_err(|_| "Invalid UUID format".to_string())?;

    let result = remove_hieroglyph_by_id(&mut text, &id);
    match result {
        Ok(()) => serde_json::to_string(&text)
            .map_err(|e| format!("Serialization error: {}", e)),
        Err(e) => Err(e.to_string()),
    }
}

/// Update a hierarch glyph's properties.
///
/// # Arguments
/// * `model_json` - JSON-serialized HieroglyphicText model
/// * `hieroglyph_id` - The UUID of the hierarch glyph to update
/// * `orientation` - Optional new orientation
/// * `size` - Optional new size factor
///
/// # Returns
/// * `Result<String, String>` - Updated JSON-serialized model or error message
#[tauri::command]
fn update_hieroglyph_properties_command(
    model_json: String,
    hierarchoglyph_id: String,
    orientation: Option<TextOrientation>,
    size: Option<f32>,
) -> Result<String, String> {
    let mut text: HieroglyphicText = serde_json::from_str(&model_json)
        .map_err(|e| format!("Invalid model JSON: {}", e))?;

    let id = hierarchoglyph_id.parse::<Uuid>()
        .map_err(|_| "Invalid UUID format".to_string())?;

    let properties = crate::model::HieroglyphPropertiesUpdate {
        orientation,
        size,
        sub_type: None,
    };

    let result = update_hieroglyph_properties(&text, &id, properties);
    match result {
        Ok(()) => {
            // Re-serialize - simplified version
            serde_json::to_string(&text)
                .map_err(|e| format!("Serialization error: {}", e))
        }
        Err(e) => Err(e.to_string()),
    }
}

// ============================================================
// Sign Database Commands

/// Get information about an Egyptian sign by its MDC code.
///
/// # Arguments
/// * `code` - The MDC sign code (e.g., "A1", "G17")
///
/// # Returns
/// * `Result<String, String>` - JSON-serialized SignInfo or error message
#[tauri::command]
fn get_sign_info(code: String) -> Result<String, String> {
    let mdc_code = match crate::model::ManuelDeCodage::parse(&code) {
        Ok(code) => code,
        Err(e) => return Err(e.to_string()),
    };

    let sign_info = crate::model::SignInfo {
        code: mdc_code,
        name_en: format!("Sign {}", code),
        name_fr: None,
        unicode: None,
        category: crate::model::SignCategory::Determinative,
        sign_type: crate::model::SignType::Uniliteral,
    };

    serde_json::to_string(&sign_info)
        .map_err(|e| format!("Serialization error: {}", e))
}

/// List available sign categories.
///
/// # Returns
/// * `Result<String, String>` - JSON-serialized list of categories
#[tauri::command]
fn list_sign_categories() -> Result<String, String> {
    use crate::model::SignCategory::*;

    let categories = vec![
        Determinative,
        Phonetic,
        Number,
    ];

    serde_json::to_string(&categories)
        .map_err(|e| format!("Serialization error: {}", e))
}

// ============================================================
// Model Operations Commands

/// Get the type name of a model element (utility command).
///
/// # Arguments
/// * `element_type` - The type name string
///
/// # Returns
/// * `Result<String, String>` - Confirmation or error
#[tauri::command]
fn get_element_type(element_type: String) -> Result<String, String> {
    Ok(format!("Element type received: {}", element_type))
}

/// Undo the last change in the document.
///
/// # Arguments
/// * `model_json` - JSON-serialized HieroglyphicText model
///
/// # Returns
/// * `Result<String, String>` - Updated model after undo or error message
#[tauri::command]
fn undo_command(model_json: String) -> Result<String, String> {
    // TODO: Implement undo using the ChangeObserver pattern
    // For now, just return the original model
    let text: HieroglyphicText = serde_json::from_str(&model_json)
        .map_err(|e| format!("Invalid model JSON: {}", e))?;
    serde_json::to_string(&text)
        .map_err(|e| format!("Serialization error: {}", e))
}

/// Redo the undone change in the document.
///
/// # Arguments
/// * `model_json` - JSON-serialized HieroglyphicText model
///
/// # Returns
/// * `Result<String, String>` - Updated model after redo or error message
#[tauri::command]
fn redo_command(model_json: String) -> Result<String, String> {
    // TODO: Implement redo
    let text: HieroglyphicText = serde_json::from_str(&model_json)
        .map_err(|e| format!("Invalid model JSON: {}", e))?;
    serde_json::to_string(&text)
        .map_err(|e| format!("Serialization error: {}", e))
}

// ============================================================
// Tauri Setup

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            // MDC Parsing
            parse_mdc_command,
            render_to_svg,

            // Document Editing
            create_empty_document_command,
            add_hieroglyph_command,
            remove_hieroglyph_command,
            update_hieroglyph_properties_command,

            // Sign Database
            get_sign_info,
            list_sign_categories,

            // Model Operations
            get_element_type,
            undo_command,
            redo_command,
        ])
        .run(tauri::generate_context!())
        .expect("error running tauri app");
}