#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::Manager;
use uuid::Uuid;

// Import from the main jsesh-rust crate
use jsesh_rust::parse_mdc;

struct GlossaryState {
    path: PathBuf,
    glossary: Mutex<jsesh_rust::Glossary>,
}

fn legacy_glossary_path(home: &Path) -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        home.join("Library").join("Preferences").join("JSesh").join("glossary.txt")
    }
    #[cfg(target_os = "windows")]
    {
        home.join("JSeshData").join("glossary.txt")
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        home.join(".jsesh").join("glossary.txt")
    }
}

impl GlossaryState {
    fn persist(&self, glossary: &jsesh_rust::Glossary) -> Result<(), String> {
        std::fs::write(&self.path, glossary.to_tsv())
            .map_err(|error| format!("Unable to save glossary: {error}"))
    }
}

#[tauri::command]
fn get_glossary_entries(
    state: tauri::State<GlossaryState>,
) -> Result<Vec<jsesh_rust::GlossaryEntry>, String> {
    let glossary = state
        .glossary
        .lock()
        .map_err(|error| format!("Glossary lock error: {error}"))?;
    Ok(glossary.entries().to_vec())
}

#[tauri::command]
fn add_glossary_entry(
    state: tauri::State<GlossaryState>,
    key: String,
    mdc: String,
) -> Result<Vec<jsesh_rust::GlossaryEntry>, String> {
    let mut glossary = state
        .glossary
        .lock()
        .map_err(|error| format!("Glossary lock error: {error}"))?;
    let mut updated = glossary.clone();
    let changed = updated.add(&key, &mdc).map_err(|error| error.to_string())?;
    if changed {
        state.persist(&updated)?;
        *glossary = updated;
    }
    Ok(glossary.entries().to_vec())
}

#[tauri::command]
fn remove_glossary_entry(
    state: tauri::State<GlossaryState>,
    key: String,
    mdc: String,
) -> Result<Vec<jsesh_rust::GlossaryEntry>, String> {
    let mut glossary = state
        .glossary
        .lock()
        .map_err(|error| format!("Glossary lock error: {error}"))?;
    let mut updated = glossary.clone();
    if updated.remove(&key, &mdc) {
        state.persist(&updated)?;
        *glossary = updated;
    }
    Ok(glossary.entries().to_vec())
}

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
            header_properties: Vec::new(),
        },
    };
    serde_json::to_string(&text).map_err(|e| e.to_string())
}

/// Add a hieroglyph to the document.
///
/// Routes through the managed [`jsesh_rust::DocumentState`] and records the
/// change in its [`jsesh_rust::ChangeObserver`] history, so undo/redo
/// (`undo_command` / `redo_command`) can reverse it.
///
/// # Arguments
/// * `state` - Tauri managed state containing DocumentState
/// * `code` - Manuel de Codage sign code (e.g., "A1", "G17")
///
/// # Returns
/// * `Result<String, String>` - Updated model JSON or error message
#[tauri::command]
fn add_hieroglyph_command(
    state: tauri::State<std::sync::Mutex<jsesh_rust::DocumentState>>,
    code: String,
) -> Result<String, String> {
    let mut doc_state = state.lock().map_err(|e| format!("Lock error: {}", e))?;
    let result = jsesh_rust::add_hieroglyph_with_undo(&mut *doc_state, &code);
    match result {
        Ok(_) => {
            let doc = doc_state.document().clone();
            serde_json::to_string(&doc).map_err(|e| e.to_string())
        }
        Err(e) => Err(format!("{:?}", e)),
    }
}

/// Remove a hieroglyph from the document by ID.
///
/// Routes through the managed [`jsesh_rust::DocumentState`] and records the
/// removal in its [`jsesh_rust::ChangeObserver`] history, so undo/redo
/// (`undo_command` / `redo_command`) can restore it.
///
/// # Arguments
/// * `state` - Tauri managed state containing DocumentState
/// * `id` - UUID of the hieroglyph to remove
///
/// # Returns
/// * `Result<String, String>` - Updated model JSON or error message
#[tauri::command]
fn remove_hieroglyph_command(
    state: tauri::State<std::sync::Mutex<jsesh_rust::DocumentState>>,
    id: String,
) -> Result<String, String> {
    let mut doc_state = state.lock().map_err(|e| format!("Lock error: {}", e))?;
    if let Ok(uuid_id) = Uuid::parse_str(&id) {
        let result = jsesh_rust::remove_hieroglyph_with_undo(&mut *doc_state, &uuid_id);
        match result {
            Ok(_) => {
                let doc = doc_state.document().clone();
                serde_json::to_string(&doc).map_err(|e| e.to_string())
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
            serde_json::to_string(&serde_json::json!({"sign_count": count, "signs": signs})).map_err(|e| e.to_string())
        }
        Err(e) => Err(format!("{:?}", e)),
    }
}

/// Return the bundled JSesh sign-description source while its XML reader is
/// being ported to the Rust model.
#[tauri::command]
fn get_system_sign_descriptions_xml() -> String {
    include_str!("../../../jsesh/src/main/resources/jsesh/glyphs/resources/signs_description.xml")
        .to_owned()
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
    // Phase 4: use Rust rendering module
    jsesh_rust::render_to_svg(text)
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


// ============================================================
// Sign palette / glyph IPC (Faz 3)
// ============================================================

/// Search signs by pattern in code, name or category (JSON `Vec<SignInfo>`).
#[tauri::command]
fn search_signs(pattern: String) -> Result<String, String> {
    let db = jsesh_rust::get_sign_database().map_err(|e| format!("{e:?}"))?;
    let signs = db.search_signs(&pattern).map_err(|e| format!("{e:?}"))?;
    serde_json::to_string(&signs).map_err(|e| e.to_string())
}

/// List sign families `(letter, name)` (JSON).
#[tauri::command]
fn list_sign_families() -> Result<String, String> {
    let db = jsesh_rust::get_sign_database().map_err(|e| format!("{e:?}"))?;
    let families = db.list_sign_families().map_err(|e| format!("{e:?}"))?;
    serde_json::to_string(&families).map_err(|e| e.to_string())
}

/// Get a glyph shape (`{d}` SVG path) for a sign code.
///
/// `dataDir` is the glyph data root (containing `glyph-index.json` + `glyphs/`);
/// defaults to `jsesh-rust/public/glyphs-data`.
#[tauri::command]
fn get_glyph_shape(code: String, data_dir: Option<String>) -> Result<String, String> {
    let dir = data_dir.unwrap_or_else(|| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/../public/glyphs-data").to_string()
    });
    let provider = jsesh_rust::FileGlyphProvider::new(&dir).map_err(|e| format!("{e:?}"))?;
    use jsesh_rust::GlyphProvider;
    let shape = provider.shape(&code).map_err(|e| format!("{e:?}"))?;
    serde_json::to_string(&shape).map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_persisted_scope::init())
        .setup(|app| {
            let directory = app.path().app_config_dir()?;
            std::fs::create_dir_all(&directory)?;
            let path = directory.join("glossary.txt");
            let legacy_path = legacy_glossary_path(&app.path().home_dir()?);
            let contents = match std::fs::read_to_string(&path) {
                Ok(contents) => Some(contents),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    match std::fs::read_to_string(legacy_path) {
                        Ok(contents) => Some(contents),
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                        Err(error) => return Err(Box::new(error)),
                    }
                }
                Err(error) => return Err(Box::new(error)),
            };
            let glossary = match contents {
                Some(contents) => jsesh_rust::Glossary::from_tsv(&contents).map_err(|error| {
                    std::io::Error::new(std::io::ErrorKind::InvalidData, error.to_string())
                })?,
                None => jsesh_rust::Glossary::default(),
            };
            let _ = app.manage(GlossaryState {
                path,
                glossary: Mutex::new(glossary),
            });
            Ok(())
        })
        .manage(std::sync::Mutex::new(jsesh_rust::DocumentState::new()))
        .invoke_handler(tauri::generate_handler![
            get_glossary_entries,
            add_glossary_entry,
            remove_glossary_entry,
            parse_mdc_command,
            create_empty_document_command,
            add_hieroglyph_command,
            remove_hieroglyph_command,
            get_sign_info,
            list_sign_info,
            get_system_sign_descriptions_xml,
            search_signs,
            list_sign_families,
            get_glyph_shape,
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