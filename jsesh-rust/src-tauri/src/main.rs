#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::{BTreeMap, BTreeSet};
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

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignInfoEditorSnapshot {
    #[serde(default)]
    signs: BTreeMap<String, SignInfoEditorSign>,
    #[serde(default)]
    tags: Vec<SignInfoEditorTag>,
}

#[derive(Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignInfoEditorSign {
    #[serde(default)]
    always_display: bool,
    #[serde(default)]
    always_display_user_defined: bool,
    #[serde(default)]
    transliterations: Vec<SignInfoEditorTransliteration>,
    #[serde(default)]
    parts: Vec<SignInfoEditorPart>,
    #[serde(default)]
    variants: Vec<SignInfoEditorVariant>,
    #[serde(default)]
    descriptions: Vec<SignInfoEditorDescription>,
    #[serde(default)]
    tags: Vec<SignInfoEditorSignTag>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignInfoEditorTransliteration {
    value: String,
    #[serde(rename = "type")]
    value_type: String,
    #[serde(rename = "use")]
    use_kind: String,
    user_defined: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignInfoEditorPart {
    code: String,
    user_defined: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignInfoEditorVariant {
    base_sign: String,
    is_similar: bool,
    degree: String,
    user_defined: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignInfoEditorDescription {
    lang: String,
    content: String,
    user_defined: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignInfoEditorSignTag {
    name: String,
    user_defined: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignInfoEditorTag {
    name: String,
    #[serde(default)]
    user_defined: bool,
    #[serde(default)]
    labels: Vec<SignInfoEditorTagLabel>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignInfoEditorTagLabel {
    lang: String,
    label: String,
    user_defined: bool,
}

fn build_sign_info_editor_model(
    snapshot: SignInfoEditorSnapshot,
    sign_codes: Vec<String>,
) -> Result<jsesh_rust::SignInfoModel, String> {
    let codes = sign_codes
        .into_iter()
        .chain(snapshot.signs.keys().cloned())
        .collect::<BTreeSet<_>>();
    let mut model = jsesh_rust::SignInfoModel::from_codes(codes.into_iter().collect::<Vec<_>>());

    for tag in snapshot.tags {
        model.add_tag_category(tag.name.clone(), tag.user_defined);
        for label in tag.labels {
            let mut property = jsesh_rust::XMLInfoProperty::named(
                jsesh_rust::property_names::TAG_LABEL,
                label.user_defined,
            );
            property.set_attribute(jsesh_rust::property_names::TAG, &tag.name);
            property.set_attribute("lang", label.lang);
            property.set_attribute("label", label.label);
            model
                .add_tag_label(property)
                .map_err(|error| error.to_string())?;
        }
    }

    for (code, record) in snapshot.signs {
        for item in record.transliterations {
            let mut property = sign_info_property("hasTransliteration", &code, item.user_defined);
            property.set_attribute("transliteration", item.value);
            property.set_attribute("type", item.value_type);
            property.set_attribute("use", item.use_kind);
            model.add(property).map_err(|error| error.to_string())?;
        }
        for item in record.parts {
            let mut property = sign_info_property("contains", &code, item.user_defined);
            property.set_attribute("partCode", item.code);
            model.add(property).map_err(|error| error.to_string())?;
        }
        for item in record.variants {
            let mut property = sign_info_property("variantOf", &code, item.user_defined);
            property.set_attribute("baseSign", item.base_sign);
            property.set_attribute("isSimilar", if item.is_similar { "y" } else { "n" });
            property.set_attribute("linguistic", item.degree);
            model.add(property).map_err(|error| error.to_string())?;
        }
        for item in record.descriptions {
            let mut property = jsesh_rust::XMLInfoProperty::new(
                "signDescription",
                item.content,
                item.user_defined,
            );
            property.set_attribute("sign", &code);
            property.set_attribute("lang", item.lang);
            model.add(property).map_err(|error| error.to_string())?;
        }
        for item in record.tags {
            let mut property = sign_info_property("hasTag", &code, item.user_defined);
            property.set_attribute("tag", item.name);
            model.add(property).map_err(|error| error.to_string())?;
        }

        if let Some(sign) = model.sign_mut(&code) {
            sign.set_always_display(record.always_display);
            sign.set_always_display_provided_by_user(record.always_display_user_defined);
        }
    }

    model.clear_dirty_flag();
    Ok(model)
}

fn sign_info_property(name: &str, code: &str, user_defined: bool) -> jsesh_rust::XMLInfoProperty {
    let mut property = jsesh_rust::XMLInfoProperty::named(name, user_defined);
    property.set_attribute("sign", code);
    property
}

#[tauri::command]
fn sync_sign_info_editor_model(
    state: tauri::State<Mutex<jsesh_rust::SignInfoModel>>,
    snapshot: String,
    sign_codes: Vec<String>,
) -> Result<(), String> {
    let snapshot = serde_json::from_str(&snapshot)
        .map_err(|error| format!("Invalid sign-info editor snapshot: {error}"))?;
    let updated = build_sign_info_editor_model(snapshot, sign_codes)?;
    let mut model = state
        .lock()
        .map_err(|error| format!("Sign-info model lock error: {error}"))?;
    *model = updated;
    Ok(())
}

#[tauri::command]
fn get_sign_info_editor_model(
    state: tauri::State<Mutex<jsesh_rust::SignInfoModel>>,
) -> Result<String, String> {
    let model = state
        .lock()
        .map_err(|error| format!("Sign-info model lock error: {error}"))?;
    let tags = model
        .tags()
        .into_iter()
        .map(|tag| {
            serde_json::json!({
                "name": tag,
                "userDefined": model.is_user_tag(tag).unwrap_or(false),
                "labels": model.labels_for_tag(tag).unwrap_or(&[]),
            })
        })
        .collect::<Vec<_>>();
    serde_json::to_string(&serde_json::json!({
        "codes": model.codes(),
        "signs": model.sign_info_list(),
        "tags": tags,
    }))
    .map_err(|error| error.to_string())
}

fn legacy_glossary_path(home: &Path) -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        home.join("Library")
            .join("Preferences")
            .join("JSesh")
            .join("glossary.txt")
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
        Ok(model) => serde_json::to_string(&model).map_err(|e| e.to_string()),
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
            serde_json::to_string(&serde_json::json!({"sign_count": count, "signs": signs}))
                .map_err(|e| e.to_string())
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
fn undo_command(
    state: tauri::State<std::sync::Mutex<jsesh_rust::DocumentState>>,
) -> Result<String, String> {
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
fn redo_command(
    state: tauri::State<std::sync::Mutex<jsesh_rust::DocumentState>>,
) -> Result<String, String> {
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
fn can_undo_command(
    state: tauri::State<std::sync::Mutex<jsesh_rust::DocumentState>>,
) -> Result<bool, String> {
    let doc_state = state.lock().map_err(|e| format!("Lock error: {}", e))?;
    Ok(<jsesh_rust::DocumentState as jsesh_rust::DocumentOperations>::can_undo(&*doc_state))
}

/// Check if redo is available.
#[tauri::command]
fn can_redo_command(
    state: tauri::State<std::sync::Mutex<jsesh_rust::DocumentState>>,
) -> Result<bool, String> {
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
        .manage(Mutex::new(
            jsesh_rust::SignInfoModel::from_codes(Vec::new()),
        ))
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
            sync_sign_info_editor_model,
            get_sign_info_editor_model,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_snapshot_populates_the_rust_model() {
        let snapshot = serde_json::from_str(
            r#"{
                "signs": {
                    "A1": {
                        "alwaysDisplay": false,
                        "alwaysDisplayUserDefined": true,
                        "transliterations": [{
                            "value": "wr",
                            "type": "ideogram",
                            "use": "informative",
                            "userDefined": true
                        }],
                        "parts": [{"code": "A2", "userDefined": true}],
                        "variants": [{
                            "baseSign": "A3",
                            "isSimilar": true,
                            "degree": "partial",
                            "userDefined": true
                        }],
                        "descriptions": [{
                            "lang": "en",
                            "content": "description",
                            "userDefined": true
                        }],
                        "tags": [{"name": "animal", "userDefined": true}]
                    }
                },
                "tags": [{
                    "name": "animal",
                    "userDefined": true,
                    "labels": [{"lang": "en", "label": "Animal", "userDefined": true}]
                }]
            }"#,
        )
        .expect("snapshot JSON should deserialize");
        let model = build_sign_info_editor_model(snapshot, vec!["A1".into(), "A2".into()])
            .expect("snapshot should build a sign-info model");

        let sign = model.sign("A1").expect("A1 should be present");
        assert!(!sign.is_always_display());
        assert!(sign.is_always_display_provided_by_user());
        assert_eq!(
            sign.properties_named("hasTransliteration")[0].attribute("type"),
            Some("ideogram")
        );
        assert_eq!(
            sign.properties_named("contains")[0].attribute("partCode"),
            Some("A2")
        );
        assert_eq!(
            sign.properties_named("variantOf")[0].attribute("linguistic"),
            Some("partial")
        );
        assert_eq!(
            sign.properties_named("signDescription")[0].content(),
            "description"
        );
        assert_eq!(
            model.labels_for_tag("animal").expect("tag labels")[0].attribute("label"),
            Some("Animal")
        );
        assert!(!model.is_dirty());
    }
}
