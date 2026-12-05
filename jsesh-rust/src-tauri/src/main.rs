#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use uuid::Uuid;

// Import from the main jsesh-rust crate
use jsesh_rust::{
    parse_mdc, add_hieroglyph_to_document, remove_hieroglyph_by_id,
};

// ============================================================
// Tauri Commands - Rust backend API
// These functions are callable from the Vue/React/Svelte frontend
// via `window.tauri.command_name()`.
// ============================================================

// ============================================================
// MDC Parsing Commands
// ============================================================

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
            serde_json::to_string(&model).map_err(|e| e.to_string())
        }
        Err(e) => Err(format!("{:?}", e)),
    }
}

/// Create an empty document.
///
/// # Returns
/// * `Result<String, String>` - JSON-serialized empty document or error message
#[tauri::command]
fn create_empty_document_command() -> Result<String, String> {
    let text = jsesh_rust::HieroglyphicText {
        top_items: Vec::new(),
        metadata: jsesh_rust::ModelMetadata {
            title: None,
            author: None,
            creation_date: None,
            commentary: None,
        },
    };
    serde_json::to_string(&text).map_err(|e| e.to_string())
}

/// Add a hieroglyph to the document.
///
/// # Arguments
/// * `model_json` - Current model as JSON string
/// * `code` - Manuel de Codage sign code (e.g., "A1", "G17")
///
/// # Returns
/// * `Result<String, String>` - Updated model JSON or error message
#[tauri::command]
fn add_hieroglyph_command(model_json: String, code: String) -> Result<String, String> {
    let mut text = match serde_json::from_str::<jsesh_rust::HieroglyphicText>(&model_json) {
        Ok(t) => t,
        Err(e) => return Err(format!("Invalid model JSON: {}", e)),
    };
    let result = add_hieroglyph_to_document(&mut text, &code);
    match result {
        Ok(_) => {
            serde_json::to_string(&text).map_err(|e| e.to_string())
        }
        Err(e) => Err(format!("{:?}", e)),
    }
}

/// Remove a hieroglyph from the document by ID.
///
/// # Arguments
/// * `model_json` - Current model as JSON string
/// * `id` - UUID of the hieroglyph to remove
///
/// # Returns
/// * `Result<String, String>` - Updated model JSON or error message
#[tauri::command]
fn remove_hieroglyph_command(model_json: String, id: String) -> Result<String, String> {
    let mut text = match serde_json::from_str::<jsesh_rust::HieroglyphicText>(&model_json) {
        Ok(t) => t,
        Err(e) => return Err(format!("Invalid model JSON: {}", e)),
    };
    if let Ok(uuid_id) = Uuid::parse_str(&id) {
        let result = remove_hieroglyph_by_id(&mut text, &uuid_id);
        match result {
            Ok(_) => {
                serde_json::to_string(&text).map_err(|e| e.to_string())
            }
            Err(e) => Err(format!("{:?}", e)),
        }
    } else {
        Err("Invalid UUID format".to_string())
    }
}

// ============================================================
// Sign Information Commands
// ============================================================

/// Get sign information for a given MDC code.
///
/// # Arguments
/// * `code` - Manuel de Codage sign code (e.g., "A1", "G17")
///
/// # Returns
/// * `Result<String, String>` - Sign information JSON or error message
#[tauri::command]
fn get_sign_info(code: String) -> Result<String, String> {
    // Use the sign database
    let db_result = jsesh_rust::get_sign_database();
    match db_result {
        Ok(db) => {
            let mdc_code = jsesh_rust::ManuelDeCodage::parse(&code);
            match mdc_code {
                Ok(code_obj) => {
                    let info = db.get_sign_by_code(&code_obj);
                    match info {
                        Ok(sign) => serde_json::to_string(&sign).map_err(|e| e.to_string()),
                        Err(e) => Err(format!("{:?}", e)),
                    }
                }
                Err(e) => Err(format!("{:?}", e)),
            }
        }
        Err(e) => Err(format!("{:?}", e)),
    }
}

/// List available sign info (simplified).
///
/// # Returns
/// * `Result<String, String>` - Sign information or error message
#[tauri::command]
fn list_sign_info() -> Result<String, String> {
    let db_result = jsesh_rust::get_sign_database();
    match db_result {
        Ok(db) => {
            let signs = db.list_signs().unwrap_or_default();
            let count = signs.len();
            serde_json::to_string(&serde_json::json!({"sign_count": count})).map_err(|e| e.to_string())
        }
        Err(e) => Err(format!("{:?}", e)),
    }
}

// ============================================================
// Rendering Commands
// ============================================================

/// Render a HieroglyphicText model to SVG.
///
/// Generates an SVG representation of the Egyptian hieroglyphic text.
///
/// # Arguments
/// * `model_json` - The document model as JSON string
///
/// # Returns
/// * `Result<String, String>` - SVG markup string or error message
#[tauri::command]
fn render_to_svg(model_json: String) -> Result<String, String> {
    // Parse the model
    let text = match serde_json::from_str::<jsesh_rust::HieroglyphicText>(&model_json) {
        Ok(t) => t,
        Err(e) => return Err(format!("Invalid model JSON: {}", e)),
    };
    
    // Generate SVG from the hieroglyphic text
    let svg = generate_svg_from_model(&text);
    Ok(svg)
}

/// Helper function to generate SVG from HieroglyphicText model.
fn generate_svg_from_model(text: &jsesh_rust::HieroglyphicText) -> String {
    let cell_size = 40.0_f32;
    let padding = 10.0_f32;
    
    // Calculate dimensions
    let total_items = text.top_items.len();
    let cols = total_items.max(1).min(10); // Max 10 columns
    let rows = (total_items as f32 / cols as f32).ceil() as usize;
    
    let width = (cols as f32 * cell_size + padding * 2.0).max(100.0);
    let height = (rows as f32 * cell_size + padding * 2.0).max(100.0);
    
    let mut svg = String::new();
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n",
        width, height, width, height
    ));
    
    // Background
    svg.push_str(&format!(
        "  <rect width=\"{}\" height=\"{}\" fill=\"#fafafa\" stroke=\"#ccc\" stroke-width=\"1\"/>\n",
        width, height
    ));
    
    // Render each top item
    let mut index = 0;
    for item in &text.top_items {
        let col = index % cols;
        let row = index / cols;
        let x = padding + col as f32 * cell_size;
        let y = padding + row as f32 * cell_size;
        
        match item {
            jsesh_rust::TopItem::Hieroglyph(hieroglyph) => {
                // Render hieroglyph as a placeholder rectangle with sign code
                let sign_color = match hieroglyph.sub_type {
                    jsesh_rust::HieroglyphSubType::Determinative => "#e8f5e9",
                    jsesh_rust::HieroglyphSubType::Phonetic => "#e3f2fd",
                    _ => "#fff8e1",
                };
                
                svg.push_str(&format!(
                    "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"#999\" stroke-width=\"1\" rx=\"3\"/>\n",
                    x, y, cell_size - 2.0, cell_size - 2.0, sign_color
                ));
                
                // Sign code text
                let code = &hieroglyph.sign_code.code;
                svg.push_str(&format!(
                    "  <text x=\"{}\" y=\"{}\" font-size=\"10\" font-family=\"monospace\" text-anchor=\"middle\" dominant-baseline=\"middle\" fill=\"#333\">{}</text>\n",
                    x + cell_size / 2.0, y + cell_size / 2.0, code
                ));
                
                // Unicode hieroglyph attempt (if available)
                // Note: Actual hieroglyph rendering requires font support
                svg.push_str(&format!(
                    "  <text x=\"{}\" y=\"{}\" font-size=\"18\" font-family=\"serif\" text-anchor=\"middle\" dominant-baseline=\"middle\" opacity=\"0.3\">{}</text>\n",
                    x + cell_size / 2.0, y + cell_size / 2.0 + 12.0, code
                ));
            }
            jsesh_rust::TopItem::Cadrat(_cadrat) => {
                svg.push_str(&format!(
                    "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#f3e5f5\" stroke=\"#9c27b0\" stroke-width=\"1\" rx=\"3\"/>\n",
                    x, y, cell_size - 2.0, cell_size - 2.0
                ));
                svg.push_str(&format!(
                    "  <text x=\"{}\" y=\"{}\" font-size=\"8\" text-anchor=\"middle\" dominant-baseline=\"middle\" fill=\"#9c27b0\">Cadrat</text>\n",
                    x + cell_size / 2.0, y + cell_size / 2.0
                ));
            }
            jsesh_rust::TopItem::Cartouche(_cartouche) => {
                svg.push_str(&format!(
                    "  <ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"#fff3e0\" stroke=\"#ff9800\" stroke-width=\"1.5\"/>\n",
                    x + cell_size / 2.0, y + cell_size / 2.0, cell_size / 2.0 - 2.0, cell_size / 2.0 - 2.0
                ));
                svg.push_str(&format!(
                    "  <text x=\"{}\" y=\"{}\" font-size=\"8\" text-anchor=\"middle\" dominant-baseline=\"middle\" fill=\"#e65100\">Cartouche</text>\n",
                    x + cell_size / 2.0, y + cell_size / 2.0
                ));
            }
            jsesh_rust::TopItem::LineBreak => {
                svg.push_str(&format!(
                    "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#999\" stroke-width=\"1\" stroke-dasharray=\"4,4\"/>\n",
                    x + 2.0, y + cell_size / 2.0, x + cell_size - 2.0, y + cell_size / 2.0
                ));
            }
            _ => {
                svg.push_str(&format!(
                    "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#f5f5f5\" stroke=\"#e0e0e0\" stroke-width=\"1\" rx=\"3\"/>\n",
                    x, y, cell_size - 2.0, cell_size - 2.0
                ));
                svg.push_str(&format!(
                    "  <text x=\"{}\" y=\"{}\" font-size=\"8\" text-anchor=\"middle\" dominant-baseline=\"middle\" fill=\"#bbb\">?</text>\n",
                    x + cell_size / 2.0, y + cell_size / 2.0
                ));
            }
        }
        
        index += 1;
    }
    
    svg.push_str("</svg>\n");
    svg
}

// ============================================================
// Element Type Command
// ============================================================

/// Get element type information.
///
/// # Arguments
/// * `element_type` - The element type identifier
///
/// # Returns
/// * `Result<String, String>` - Element type information JSON or error message
#[tauri::command]
fn get_element_type(element_type: String) -> Result<String, String> {
    let info = serde_json::json!({
        "type": element_type,
        "description": format!("Element type: {}", element_type)
    });
    serde_json::to_string(&info).map_err(|e| e.to_string())
}

// ============================================================
// Undo/Redo Commands - Full Implementation
// ============================================================

/// Undo the last change.
///
/// Uses managed DocumentState with ChangeObserver to reverse
/// the most recent document modification.
///
/// # Arguments
/// * `state` - Tauri managed state containing DocumentState
///
/// # Returns
/// * `Result<String, String>` - Undone model JSON or error message
#[tauri::command]
fn undo_command(state: tauri::State<std::sync::Mutex<jsesh_rust::DocumentState>>) -> Result<String, String> {
    let mut doc_state = state.lock().map_err(|e| format!("Lock error: {}", e))?;
    
    // Use DocumentOperations::undo
    match <jsesh_rust::DocumentState as jsesh_rust::DocumentOperations>::undo(&mut *doc_state) {
        Ok(_) => {
            let doc = doc_state.document().clone();
            serde_json::to_string(&doc).map_err(|e| e.to_string())
        }
        Err(e) => Err(format!("{:?}", e)),
    }
}

/// Redo the last undone change.
///
/// Uses managed DocumentState with ChangeObserver to re-apply
/// the most recently undone change.
///
/// # Arguments
/// * `state` - Tauri managed state containing DocumentState
///
/// # Returns
/// * `Result<String, String>` - Redone model JSON or error message
#[tauri::command]
fn redo_command(state: tauri::State<std::sync::Mutex<jsesh_rust::DocumentState>>) -> Result<String, String> {
    let mut doc_state = state.lock().map_err(|e| format!("Lock error: {}", e))?;
    
    // Use DocumentOperations::redo
    match <jsesh_rust::DocumentState as jsesh_rust::DocumentOperations>::redo(&mut *doc_state) {
        Ok(_) => {
            let doc = doc_state.document().clone();
            serde_json::to_string(&doc).map_err(|e| e.to_string())
        }
        Err(e) => Err(format!("{:?}", e)),
    }
}

/// Check if undo is available.
#[tauri::command]
fn can_undo_command(state: tauri::State<std::sync::Mutex<jsesh_rust::DocumentState>>) -> Result<bool, String> {
    let doc_state = state.lock().map_err(|e| format!("Lock error: {}", e))?;
    Ok(<jsesh_rust::DocumentState as jsesh_rust::DocumentOperations>::can_undo(&*doc_state))
}

/// Check if redo is available.
#[tauri::command]
fn can_redo_command(state: tauri::State<std::sync::Mutex<jsesh_rust::DocumentState>>) -> Result<bool, String> {
    let doc_state = state.lock().map_err(|e| format!("Lock error: {}", e))?;
    Ok(<jsesh_rust::DocumentState as jsesh_rust::DocumentOperations>::can_redo(&*doc_state))
}

// ============================================================
// Tauri Runtime
// ============================================================

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(std::sync::Mutex::new(jsesh_rust::DocumentState::new()))
        .invoke_handler(tauri::generate_handler![
            parse_mdc_command,
            create_empty_document_command,
            add_hieroglyph_command,
            remove_hieroglyph_command,
            get_sign_info,
            list_sign_info,
            get_element_type,
            undo_command,
            redo_command,
            can_undo_command,
            can_redo_command,
            render_to_svg
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application")
}