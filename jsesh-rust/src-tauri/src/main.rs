#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod menu;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::{Emitter, Manager};
use uuid::Uuid;

static NEXT_WINDOW_ID: AtomicU64 = AtomicU64::new(2);

// Import from the main jsesh-rust crate
use jsesh_rust::{parse_mdc, GlyphProvider, SignDatabase};

struct GlossaryState {
    path: PathBuf,
    glossary: Arc<Mutex<jsesh_rust::Glossary>>,
}

struct SignDatabaseState(Arc<dyn SignDatabase>);

struct StartupFileState(Mutex<Option<String>>);

fn parse_startup_file_arg<I: Iterator<Item = String>>(args: I) -> Option<String> {
    for raw in args {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('-') {
            continue;
        }
        let path = Path::new(trimmed);
        if path.is_file() {
            let resolved = std::fs::canonicalize(path)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| trimmed.to_string());
            return Some(resolved);
        }
    }
    None
}

#[derive(Default)]
struct GlyphProviderCache {
    providers: HashMap<(PathBuf, Option<PathBuf>), Arc<jsesh_rust::FileGlyphProvider>>,
}

struct GlyphProviderState(Mutex<GlyphProviderCache>);

fn shared_sign_database() -> Result<Arc<dyn SignDatabase>, String> {
    static DB: OnceLock<Arc<dyn SignDatabase>> = OnceLock::new();
    if let Some(db) = DB.get() {
        return Ok(Arc::clone(db));
    }
    let boxed = jsesh_rust::create_sign_database().map_err(|e| format!("{e:?}"))?;
    let arc: Arc<dyn SignDatabase> = Arc::from(boxed);
    let _ = DB.set(Arc::clone(&arc));
    Ok(Arc::clone(DB.get().unwrap_or(&arc)))
}

fn default_glyph_data_dir(app: Option<&tauri::AppHandle>) -> PathBuf {
    if let Some(handle) = app {
        if let Ok(resource_dir) = handle.path().resource_dir() {
            let candidate = resource_dir.join("glyphs-data");
            if candidate.join("glyph-index.json").is_file() {
                return candidate;
            }
        }
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("data")
        .join("glyphs-data")
}

fn normalize_optional_dir(dir: Option<String>) -> Option<PathBuf> {
    dir.map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

impl GlyphProviderCache {
    fn get_or_load(
        &mut self,
        data_dir: PathBuf,
        user_dir: Option<PathBuf>,
    ) -> Result<Arc<jsesh_rust::FileGlyphProvider>, String> {
        let key = (data_dir.clone(), user_dir.clone());
        if let Some(provider) = self.providers.get(&key) {
            return Ok(Arc::clone(provider));
        }
        let data_dir_str = data_dir
            .to_str()
            .ok_or_else(|| "Invalid glyph data directory path".to_string())?;
        let mut provider =
            jsesh_rust::FileGlyphProvider::new(data_dir_str).map_err(|e| format!("{e:?}"))?;
        if let Some(user_path) = user_dir {
            let user_str = user_path
                .to_str()
                .ok_or_else(|| "Invalid user font directory path".to_string())?;
            provider = provider.with_user_font_directory(user_str);
        }
        let arc = Arc::new(provider);
        self.providers.insert(key, Arc::clone(&arc));
        Ok(arc)
    }

    fn invalidate_all(&mut self) {
        self.providers.clear();
    }
}

/// JSON payload for `SignInfo` sent over Tauri IPC (`code` serialized as a string).
#[derive(Debug, Clone, serde::Serialize)]
struct SignInfoPayload {
    code: String,
    name_en: String,
    name_fr: Option<String>,
    unicode: Option<String>,
    category: jsesh_rust::SignCategory,
    sign_type: jsesh_rust::SignType,
    family: Option<String>,
    always_displayed: bool,
    values: Vec<String>,
    tags: Vec<String>,
    variants: Vec<jsesh_rust::SignVariant>,
    contains: Vec<String>,
    description: String,
}

impl From<jsesh_rust::SignInfo> for SignInfoPayload {
    fn from(info: jsesh_rust::SignInfo) -> Self {
        Self {
            code: info.code.code,
            name_en: info.name_en,
            name_fr: info.name_fr,
            unicode: info.unicode,
            category: info.category,
            sign_type: info.sign_type,
            family: info.family,
            always_displayed: info.always_displayed,
            values: info.values,
            tags: info.tags,
            variants: info.variants,
            contains: info.contains,
            description: info.description,
        }
    }
}

fn get_sign_info_json(db: &dyn SignDatabase, code: &str) -> Result<String, String> {
    let mdc_code = jsesh_rust::ManuelDeCodage::parse(code.trim()).map_err(|e| format!("{e:?}"))?;
    let sign = db.get_sign_by_code(&mdc_code).map_err(|e| format!("{e:?}"))?;
    serde_json::to_string(&SignInfoPayload::from(sign)).map_err(|e| e.to_string())
}

fn list_sign_info_json(db: &dyn SignDatabase) -> Result<String, String> {
    let signs: Vec<SignInfoPayload> = db
        .list_signs()
        .map_err(|e| format!("{e:?}"))?
        .into_iter()
        .map(SignInfoPayload::from)
        .collect();
    let count = signs.len();
    serde_json::to_string(&serde_json::json!({ "sign_count": count, "signs": signs }))
        .map_err(|e| e.to_string())
}

fn search_signs_json(db: &dyn SignDatabase, pattern: &str) -> Result<String, String> {
    let signs: Vec<SignInfoPayload> = db
        .search_signs(pattern)
        .map_err(|e| format!("{e:?}"))?
        .into_iter()
        .map(SignInfoPayload::from)
        .collect();
    serde_json::to_string(&signs).map_err(|e| e.to_string())
}

fn list_sign_families_json(db: &dyn SignDatabase) -> Result<String, String> {
    let families = db.list_sign_families().map_err(|e| format!("{e:?}"))?;
    serde_json::to_string(&families).map_err(|e| e.to_string())
}

fn list_signs_for_family_json(
    db: &dyn SignDatabase,
    family: &str,
    include_variants: bool,
) -> Result<String, String> {
    let signs: Vec<SignInfoPayload> = db
        .signs_for_family(family, include_variants)
        .map_err(|e| format!("{e:?}"))?
        .into_iter()
        .map(SignInfoPayload::from)
        .collect();
    serde_json::to_string(&signs).map_err(|e| e.to_string())
}

fn get_glyph_shape_json(
    cache: &Mutex<GlyphProviderCache>,
    code: &str,
    data_dir: PathBuf,
    user_dir: Option<PathBuf>,
) -> Result<String, String> {
    let provider = {
        let mut guard = cache
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_dir, user_dir)?
    };
    let shape = provider.shape(code).map_err(|e| format!("{e:?}"))?;
    serde_json::to_string(&shape).map_err(|e| e.to_string())
}

fn build_sign_info_editor_model(
    snapshot: jsesh_rust::SignInfoEditorSnapshot,
    sign_codes: Vec<String>,
) -> Result<jsesh_rust::SignInfoModel, String> {
    jsesh_rust::model_from_snapshot(snapshot, sign_codes)
}

#[tauri::command]
fn sync_sign_info_editor_model(
    state: tauri::State<Mutex<jsesh_rust::SignInfoModel>>,
    snapshot: String,
    sign_codes: Vec<String>,
) -> Result<(), String> {
    let snapshot: jsesh_rust::SignInfoEditorSnapshot = serde_json::from_str(&snapshot)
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
#[tauri::command]
fn get_sign_info(
    state: tauri::State<SignDatabaseState>,
    code: String,
) -> Result<String, String> {
    get_sign_info_json(&*state.0, &code)
}

/// List available sign info (`{"sign_count": N, "signs": [...]}`).
#[tauri::command]
fn list_sign_info(state: tauri::State<SignDatabaseState>) -> Result<String, String> {
    list_sign_info_json(&*state.0)
}

static SYSTEM_SIGN_INFO_SNAPSHOT_JSON: OnceLock<Result<String, String>> = OnceLock::new();

fn system_sign_info_snapshot_json() -> Result<String, String> {
    SYSTEM_SIGN_INFO_SNAPSHOT_JSON
        .get_or_init(|| {
            let model = jsesh_rust::system_sign_info_model().map_err(|error| error.to_string())?;
            let snapshot = jsesh_rust::snapshot_from_model(model);
            serde_json::to_string(&snapshot).map_err(|error| error.to_string())
        })
        .clone()
}

/// Return the bundled JSesh sign-description XML source.
#[tauri::command]
fn get_system_sign_descriptions_xml() -> String {
    jsesh_rust::system_sign_descriptions_xml().to_owned()
}

/// Return the system sign-description snapshot parsed in Rust from `signs_description.xml`.
#[tauri::command]
fn load_system_sign_info_snapshot() -> Result<String, String> {
    system_sign_info_snapshot_json()
}

/// Parse a sign-description XML string into the editor snapshot JSON format using Rust's XML reader.
#[tauri::command]
fn parse_sign_info_xml_command(xml: String, user_defined: Option<bool>) -> Result<String, String> {
    let model = jsesh_rust::sign_info_model_from_xml(&xml, user_defined.unwrap_or(true))
        .map_err(|error| error.to_string())?;
    let snapshot = jsesh_rust::snapshot_from_model(&model);
    serde_json::to_string(&snapshot).map_err(|error| error.to_string())
}

/// Serialize a sign-info editor JSON snapshot to JSesh `signs_description.xml` format via Rust.
#[tauri::command]
fn export_sign_info_xml_command(
    snapshot: String,
    sign_codes: Vec<String>,
) -> Result<String, String> {
    let snapshot: jsesh_rust::SignInfoEditorSnapshot = serde_json::from_str(&snapshot)
        .map_err(|error| format!("Invalid sign-info editor snapshot: {error}"))?;
    let model = jsesh_rust::model_from_snapshot(snapshot, sign_codes)?;
    Ok(jsesh_rust::sign_info_model_to_xml(&model))
}

// ============================================================
// Rendering Commands
// ============================================================

fn generate_svg_from_model_with_provider(
    text: &jsesh_rust::HieroglyphicText,
    glyphs: &dyn GlyphProvider,
) -> Result<String, String> {
    let options = jsesh_rust::RenderOptions {
        glyphs: Some(glyphs),
        ..jsesh_rust::RenderOptions::default()
    };
    jsesh_rust::render_hieroglyphic_text_to_svg(text, &options)
}

/// Render a HieroglyphicText model to SVG using the cached Rust glyph provider.
#[tauri::command]
fn render_to_svg(
    app: tauri::AppHandle,
    state: tauri::State<GlyphProviderState>,
    model_json: String,
) -> Result<String, String> {
    let text = serde_json::from_str::<jsesh_rust::HieroglyphicText>(&model_json)
        .map_err(|e| format!("Invalid model JSON: {}", e))?;
    let data_path = default_glyph_data_dir(Some(&app));
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, None)?
    };
    generate_svg_from_model_with_provider(&text, &*provider)
}

fn resolve_user_glyph_dir(
    user_dir: Option<String>,
    editor_mgr: &EditorManagerState,
    window_label: &str,
) -> Option<PathBuf> {
    if let Some(dir) = normalize_optional_dir(user_dir) {
        return Some(dir);
    }
    editor_mgr
        .0
        .lock()
        .ok()
        .and_then(|guard| guard.get(window_label).and_then(|w| w.user_glyph_dir.clone()))
}

fn resolve_font_preferences(
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    editor_mgr: &EditorManagerState,
    window_label: &str,
) -> Option<jsesh_rust::render::style::FontPreferences> {
    if font_preferences.is_some() {
        return font_preferences;
    }
    editor_mgr
        .0
        .lock()
        .ok()
        .and_then(|guard| guard.get(window_label).and_then(|w| w.font_preferences.clone()))
}

/// Render an MdC document string directly to SVG using the cached Rust glyph provider.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn render_mdc_to_svg(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<GlyphProviderState>,
    editor_mgr: tauri::State<EditorManagerState>,
    mdc: String,
    scale: Option<f64>,
    cadrat_height: Option<f64>,
    background: Option<bool>,
    data_dir: Option<String>,
    user_dir: Option<String>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
) -> Result<String, String> {
    let data_path = normalize_optional_dir(data_dir)
        .unwrap_or_else(|| default_glyph_data_dir(Some(&app)));
    let user_path = resolve_user_glyph_dir(user_dir, &editor_mgr, window.label());
    let font_prefs = resolve_font_preferences(font_preferences, &editor_mgr, window.label());
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, user_path)?
    };
    let options = jsesh_rust::RenderOptions {
        glyphs: Some(&*provider),
        scale,
        cadrat_height,
        background: background.unwrap_or(false),
        mdc_metadata: Some(mdc.clone()),
        font_preferences: font_prefs,
        ..jsesh_rust::RenderOptions::default()
    };
    jsesh_rust::render_mdc_to_svg(&mdc, &options)
}

/// Convert an MdC document string to Unicode 17 (UAX #57) text.
#[tauri::command]
fn export_to_unicode(
    mdc: String,
    include_format_controls: Option<bool>,
    include_approximations: Option<bool>,
    rtl: Option<bool>,
) -> Result<String, String> {
    let converter = jsesh_rust::MdCToUnicodeConverter::with_options(jsesh_rust::MdCToUnicodeOptions {
        include_format_control_chars: include_format_controls.unwrap_or(true),
        include_approximations: include_approximations.unwrap_or(false),
        text_direction: if rtl.unwrap_or(false) {
            jsesh_rust::TextDirection::RightToLeft
        } else {
            jsesh_rust::TextDirection::LeftToRight
        },
    });
    converter
        .convert_mdc_to_unicode(&mdc)
        .map_err(|e| format!("{e:?}"))
}

fn export_to_png_base64_helper(
    glyphs: &dyn GlyphProvider,
    mdc: &str,
    scale: Option<f64>,
    cadrat_height: Option<f64>,
    background: Option<String>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
) -> Result<String, String> {
    let options = jsesh_rust::PngExportOptions {
        scale: scale.unwrap_or(2.0),
        cadrat_height,
        background: match background {
            Some(s) if s.eq_ignore_ascii_case("transparent") || s.is_empty() => None,
            Some(s) => Some(s),
            None => Some("#ffffff".to_string()),
        },
        font_preferences,
        ..jsesh_rust::PngExportOptions::default()
    };
    jsesh_rust::export_to_png_base64_with_glyphs(mdc, &options, Some(glyphs))
}

/// Render an MdC document string to a Base64-encoded RGBA PNG using the cached glyph provider.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn export_to_png_base64(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<GlyphProviderState>,
    editor_mgr: tauri::State<EditorManagerState>,
    mdc: String,
    scale: Option<f64>,
    cadrat_height: Option<f64>,
    background: Option<String>,
    data_dir: Option<String>,
    user_dir: Option<String>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
) -> Result<String, String> {
    let data_path = normalize_optional_dir(data_dir)
        .unwrap_or_else(|| default_glyph_data_dir(Some(&app)));
    let user_path = resolve_user_glyph_dir(user_dir, &editor_mgr, window.label());
    let font_prefs = resolve_font_preferences(font_preferences, &editor_mgr, window.label());
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, user_path)?
    };
    export_to_png_base64_helper(&*provider, &mdc, scale, cadrat_height, background, font_prefs)
}

#[allow(clippy::too_many_arguments)]
fn export_document_file_helper(
    glyphs: &dyn GlyphProvider,
    mdc: &str,
    path: &Path,
    format: Option<String>,
    scale: Option<f64>,
    cadrat_height: Option<f64>,
    paginated: Option<bool>,
    rtf_mode: Option<String>,
    background: Option<bool>,
    transparent: Option<bool>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
) -> Result<(), String> {
    let fmt = match format.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(f) => Some(f.parse::<jsesh_rust::ExportFormat>()?),
        None => None,
    };
    let mut options = jsesh_rust::ExportOptions::default();
    if let Some(s) = scale {
        options.svg.scale = Some(s);
        options.png.scale = s;
        options.pdf.scale = s;
        options.eps.scale = s;
    }
    if let Some(h) = cadrat_height {
        options.svg.cadrat_height = Some(h);
        options.png.cadrat_height = Some(h);
        options.pdf.cadrat_height = Some(h);
        options.eps.cadrat_height = Some(h);
        options.rtf.cadrat_height = h;
    }
    if let Some(p) = paginated {
        options.pdf.paginated = p;
    }
    if let Some(value) = background {
        options.svg.background = value;
        options.pdf.background = value;
        options.eps.background = value;
    }
    if let Some(value) = transparent {
        options.png.background = if value { None } else { Some("#ffffff".to_string()) };
    }
    if let Some(mode) = rtf_mode.as_deref() {
        options.rtf.mode = match mode.trim().to_ascii_lowercase().as_str() {
            "grouped" | "grouped_cadrats" => jsesh_rust::RtfExportMode::GroupedCadrats,
            "per_cadrat" | "picture_per_cadrat" => jsesh_rust::RtfExportMode::PicturePerCadrat,
            _ => jsesh_rust::RtfExportMode::OneLargePicture,
        };
    }
    if let Some(fp) = font_preferences {
        options.svg.font_preferences = Some(fp.clone());
        options.png.font_preferences = Some(fp.clone());
        options.pdf.font_preferences = Some(fp.clone());
        options.eps.font_preferences = Some(fp.clone());
        options.rtf.font_preferences = Some(fp);
    }
    jsesh_rust::export_to_file_with_glyphs(mdc, path, fmt, &options, Some(glyphs))
}

/// Export an MdC document string to a file (`svg`, `png`, `pdf`, `rtf`, `html`, or `txt`).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn export_document_file(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<GlyphProviderState>,
    editor_mgr: tauri::State<EditorManagerState>,
    mdc: String,
    path: String,
    format: Option<String>,
    scale: Option<f64>,
    cadrat_height: Option<f64>,
    paginated: Option<bool>,
    rtf_mode: Option<String>,
    background: Option<bool>,
    transparent: Option<bool>,
    data_dir: Option<String>,
    user_dir: Option<String>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
) -> Result<(), String> {
    let data_path = normalize_optional_dir(data_dir)
        .unwrap_or_else(|| default_glyph_data_dir(Some(&app)));
    let user_path = resolve_user_glyph_dir(user_dir, &editor_mgr, window.label());
    let font_prefs = resolve_font_preferences(font_preferences, &editor_mgr, window.label());
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, user_path)?
    };
    export_document_file_helper(
        &*provider,
        &mdc,
        Path::new(&path),
        format,
        scale,
        cadrat_height,
        paginated,
        rtf_mode,
        background,
        transparent,
        font_prefs,
    )
}

fn next_quick_pdf_filename(folder: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder)
        .map_err(|e| format!("Unable to create Quick PDF folder: {e}"))?;
    let mut max_id = 0u64;
    if let Ok(entries) = std::fs::read_dir(folder) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name_str) = name.to_str() else {
                continue;
            };
            let lower = name_str.to_ascii_lowercase();
            if let Some(num_part) = lower
                .strip_prefix("jsesh")
                .and_then(|s| s.strip_suffix(".pdf"))
            {
                if !num_part.is_empty() && num_part.bytes().all(|b| b.is_ascii_digit()) {
                    if let Ok(n) = num_part.parse::<u64>() {
                        max_id = max_id.max(n);
                    }
                }
            }
        }
    }
    let next = max_id + 1;
    Ok(folder.join(format!("jsesh{next:06}.pdf")))
}

fn quick_pdf_export_helper(
    glyphs: &dyn GlyphProvider,
    folder: &Path,
    mdc: &str,
    cadrat_height: Option<f64>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
) -> Result<String, String> {
    let target = next_quick_pdf_filename(folder)?;
    let mut options = jsesh_rust::ExportOptions::default();
    options.pdf.paginated = false;
    options.pdf.cadrat_height = Some(cadrat_height.unwrap_or(18.0));
    options.pdf.background = false;
    options.pdf.font_preferences = font_preferences;
    jsesh_rust::export_to_file_with_glyphs(
        mdc,
        &target,
        Some(jsesh_rust::ExportFormat::Pdf),
        &options,
        Some(glyphs),
    )?;
    Ok(target.to_string_lossy().to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn quick_pdf_export_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<GlyphProviderState>,
    editor_mgr: tauri::State<EditorManagerState>,
    folder: String,
    mdc: String,
    selection_mdc: Option<String>,
    cadrat_height: Option<f64>,
    user_dir: Option<String>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
) -> Result<String, String> {
    let trimmed_folder = folder.trim();
    if trimmed_folder.is_empty() {
        return Err("Quick PDF export folder is not configured".to_string());
    }
    let data_path = default_glyph_data_dir(Some(&app));
    let user_path = resolve_user_glyph_dir(user_dir, &editor_mgr, window.label());
    let font_prefs = resolve_font_preferences(font_preferences, &editor_mgr, window.label());
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, user_path)?
    };
    let effective_mdc = match selection_mdc.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(sel) => {
            let (props, _) = jsesh_rust::parse_jsesh_header(&mdc);
            if props.is_empty() {
                sel.to_string()
            } else {
                format!("{}{}", jsesh_rust::write_jsesh_header(&props), sel)
            }
        }
        None => mdc,
    };
    quick_pdf_export_helper(
        &*provider,
        Path::new(trimmed_folder),
        &effective_mdc,
        cadrat_height,
        font_prefs,
    )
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

/// Search signs by pattern in code, values, tags, variants, parts or description.
#[tauri::command]
fn search_signs(
    state: tauri::State<SignDatabaseState>,
    pattern: String,
) -> Result<String, String> {
    search_signs_json(&*state.0, &pattern)
}

/// List sign families `(letter, name)` (JSON).
#[tauri::command]
fn list_sign_families(state: tauri::State<SignDatabaseState>) -> Result<String, String> {
    list_sign_families_json(&*state.0)
}

/// List signs belonging to a Gardiner family (`A`, `Aa`, `NL`, etc.).
#[tauri::command]
fn list_signs_for_family(
    state: tauri::State<SignDatabaseState>,
    family: String,
    include_variants: Option<bool>,
) -> Result<String, String> {
    list_signs_for_family_json(&*state.0, &family, include_variants.unwrap_or(true))
}

/// Get a glyph shape (`{d, evenOdd}` SVG path) for a sign code.
///
/// Uses a managed `FileGlyphProvider` cache; `dataDir` defaults to
/// bundled `glyphs-data` and `userDir` optionally overrides glyphs from a user font folder.
#[tauri::command]
fn get_glyph_shape(
    app: tauri::AppHandle,
    state: tauri::State<GlyphProviderState>,
    code: String,
    data_dir: Option<String>,
    user_dir: Option<String>,
) -> Result<String, String> {
    let data_path = normalize_optional_dir(data_dir)
        .unwrap_or_else(|| default_glyph_data_dir(Some(&app)));
    let user_path = normalize_optional_dir(user_dir);
    get_glyph_shape_json(&state.0, &code, data_path, user_path)
}

fn render_sign_glyphs_batch_helper(
    provider: &dyn GlyphProvider,
    codes: &[String],
) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    for code in codes {
        let trimmed = code.trim();
        if trimmed.is_empty() || out.contains_key(code) {
            continue;
        }
        let Ok(shape) = provider.shape(trimmed) else {
            continue;
        };
        if shape.d.trim().is_empty() {
            continue;
        }
        let bounds = jsesh_rust::render::path::path_bounds(
            &jsesh_rust::render::path::parse_path(&shape.d),
        );
        if bounds.is_empty() {
            continue;
        }
        let pad = (bounds.width.max(bounds.height) * 0.06).max(0.2);
        let vx = bounds.x - pad;
        let vy = bounds.y - pad;
        let vw = bounds.width + 2.0 * pad;
        let vh = bounds.height + 2.0 * pad;
        let rule = if shape.even_odd {
            r#" fill-rule="evenodd""#
        } else {
            ""
        };
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vx:.3} {vy:.3} {vw:.3} {vh:.3}" aria-hidden="true"><path d="{}"{rule} fill="currentColor"/></svg>"#,
            shape.d
        );
        out.insert(code.clone(), svg);
    }
    out
}

#[tauri::command]
fn render_sign_glyphs_batch(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<GlyphProviderState>,
    editor_mgr: tauri::State<EditorManagerState>,
    codes: Vec<String>,
    data_dir: Option<String>,
    user_dir: Option<String>,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    let data_path = normalize_optional_dir(data_dir)
        .unwrap_or_else(|| default_glyph_data_dir(Some(&app)));
    let user_path = resolve_user_glyph_dir(user_dir, &editor_mgr, window.label());
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, user_path)?
    };
    Ok(render_sign_glyphs_batch_helper(&*provider, &codes))
}

// ============================================================
// Phase 5: Desktop UI, Multi-Window, Document Settings, Corpus, Templates & Folder Search
// ============================================================

#[derive(Debug, Clone, serde::Serialize)]
struct GlyFileContentPayload {
    raw_text: String,
    body: String,
    properties: Vec<(String, String)>,
}

#[derive(Debug, Clone, serde::Serialize)]
struct LibraryFileEntry {
    name: String,
    relative_path: String,
    full_path: String,
}

#[derive(Debug, Clone, serde::Serialize)]
struct TemplateItemPayload {
    id: String,
    name: String,
    description: String,
    document: String,
}

#[derive(Debug, Clone, serde::Serialize)]
struct FolderSearchHit {
    path: String,
    file_name: String,
    position: usize,
    span: usize,
    line_number: usize,
    snippet: String,
}

fn open_new_document_window(app: &tauri::AppHandle) -> Result<String, String> {
    let label = format!("main-{}", NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed));
    let builder = tauri::WebviewWindowBuilder::new(
        app,
        &label,
        tauri::WebviewUrl::App("index.html".into()),
    )
    .title("untitled - JSesh")
    .inner_size(1100.0, 760.0)
    .resizable(true);
    builder.build().map_err(|e| e.to_string())?;
    Ok(label)
}

#[tauri::command]
fn open_new_window(app: tauri::AppHandle) -> Result<String, String> {
    open_new_document_window(&app)
}

#[tauri::command]
fn read_gly_file_content(path: String) -> Result<GlyFileContentPayload, String> {
    let bytes = std::fs::read(&path).map_err(|e| format!("read {path}: {e}"))?;
    let raw_text = jsesh_rust::decode_gly_bytes(&bytes);
    let (properties, body) = jsesh_rust::parse_jsesh_header(&raw_text);
    Ok(GlyFileContentPayload {
        raw_text: raw_text.clone(),
        body: body.to_string(),
        properties,
    })
}

#[derive(Debug, Clone, serde::Serialize)]
struct ImportedDocumentPayload {
    format: String,
    raw_text: String,
    body: String,
    properties: Vec<(String, String)>,
}

fn imported_document_to_payload(doc: jsesh_rust::ImportedDocument) -> ImportedDocumentPayload {
    let format = match doc.format {
        jsesh_rust::ImportedDocumentFormat::Pdf => "pdf",
        jsesh_rust::ImportedDocumentFormat::Rtf => "rtf",
    }
    .to_string();
    let (properties, body) = jsesh_rust::parse_jsesh_header(&doc.mdc);
    ImportedDocumentPayload {
        format,
        raw_text: doc.mdc.clone(),
        body: body.to_string(),
        properties,
    }
}

fn import_document_file_helper(path: &Path) -> Result<ImportedDocumentPayload, String> {
    let doc = jsesh_rust::import_mdc_from_file(path)?;
    Ok(imported_document_to_payload(doc))
}

#[tauri::command]
fn import_document_file_command(path: String) -> Result<ImportedDocumentPayload, String> {
    import_document_file_helper(Path::new(&path))
}

#[tauri::command]
fn import_document_bytes_command(
    bytes: Vec<u8>,
    extension: Option<String>,
) -> Result<ImportedDocumentPayload, String> {
    let doc = jsesh_rust::import_mdc_from_bytes(&bytes, extension.as_deref())?;
    Ok(imported_document_to_payload(doc))
}

fn parse_document_settings_helper(
    mdc: &str,
) -> jsesh_rust::document_preferences::DocumentPreferences {
    let (properties, _) = jsesh_rust::parse_jsesh_header(mdc);
    jsesh_rust::document_preferences::document_preferences_from_map(&properties)
}

fn apply_document_settings_helper(
    mdc: &str,
    prefs: &jsesh_rust::document_preferences::DocumentPreferences,
) -> String {
    let (existing, body) = jsesh_rust::parse_jsesh_header(mdc);
    let embedded = jsesh_rust::embedded_signs::embedded_signs_from_map(&existing);
    let mut merged = jsesh_rust::embedded_signs::embedded_signs_to_map(&embedded);
    merged.extend(jsesh_rust::document_preferences::document_preferences_to_map(prefs));
    let header = jsesh_rust::write_jsesh_header(&merged);
    format!("{header}{body}")
}

#[tauri::command]
fn parse_document_settings_command(
    mdc: String,
) -> Result<jsesh_rust::document_preferences::DocumentPreferences, String> {
    Ok(parse_document_settings_helper(&mdc))
}

#[tauri::command]
fn apply_document_settings_command(
    mdc: String,
    preferences_json: String,
) -> Result<String, String> {
    let prefs: jsesh_rust::document_preferences::DocumentPreferences =
        serde_json::from_str(&preferences_json)
            .map_err(|e| format!("Invalid document preferences JSON: {e}"))?;
    Ok(apply_document_settings_helper(&mdc, &prefs))
}

#[tauri::command]
fn list_embedded_signs_command(
    mdc: String,
) -> Result<jsesh_rust::embedded_signs::EmbeddedSigns, String> {
    let (props, _) = jsesh_rust::parse_jsesh_header(&mdc);
    Ok(jsesh_rust::embedded_signs::embedded_signs_from_map(&props))
}

#[derive(Debug, Clone, serde::Serialize)]
struct AddedEmbeddedSignPayload {
    raw_text: String,
    sign: jsesh_rust::embedded_signs::EmbeddedSign,
}

fn rewrite_document_embedded_signs(
    mdc: &str,
    embedded: &jsesh_rust::embedded_signs::EmbeddedSigns,
) -> String {
    let (existing, body) = jsesh_rust::parse_jsesh_header(mdc);
    let prefs = jsesh_rust::document_preferences::document_preferences_from_map(&existing);
    let mut merged = jsesh_rust::embedded_signs::embedded_signs_to_map(embedded);
    merged.extend(jsesh_rust::document_preferences::document_preferences_to_map(&prefs));
    let header = jsesh_rust::write_jsesh_header(&merged);
    format!("{header}{body}")
}

fn add_embedded_sign_from_svg_bytes_helper(
    mdc: &str,
    svg_bytes: &[u8],
    variant_of: Option<&str>,
    description: &str,
) -> Result<AddedEmbeddedSignPayload, String> {
    let (existing, _) = jsesh_rust::parse_jsesh_header(mdc);
    let mut embedded = jsesh_rust::embedded_signs::embedded_signs_from_map(&existing);
    let sign = embedded.add_sign_from_svg(svg_bytes, variant_of, description)?;
    let raw_text = rewrite_document_embedded_signs(mdc, &embedded);
    Ok(AddedEmbeddedSignPayload { raw_text, sign })
}

#[tauri::command]
fn add_embedded_sign_from_svg_command(
    mdc: String,
    svg_path: String,
    variant_of: Option<String>,
    description: String,
) -> Result<AddedEmbeddedSignPayload, String> {
    let bytes = std::fs::read(&svg_path)
        .map_err(|e| format!("Failed to read SVG file '{svg_path}': {e}"))?;
    add_embedded_sign_from_svg_bytes_helper(&mdc, &bytes, variant_of.as_deref(), &description)
}

#[tauri::command]
fn add_embedded_sign_svg_content_command(
    mdc: String,
    svg_content: String,
    variant_of: Option<String>,
    description: String,
) -> Result<AddedEmbeddedSignPayload, String> {
    add_embedded_sign_from_svg_bytes_helper(
        &mdc,
        svg_content.as_bytes(),
        variant_of.as_deref(),
        &description,
    )
}

#[tauri::command]
fn update_embedded_sign_command(
    mdc: String,
    code: String,
    variant_of: Option<String>,
    description: String,
) -> Result<String, String> {
    let (existing, _) = jsesh_rust::parse_jsesh_header(&mdc);
    let mut embedded = jsesh_rust::embedded_signs::embedded_signs_from_map(&existing);
    embedded.update_sign(&code, variant_of.as_deref(), &description)?;
    Ok(rewrite_document_embedded_signs(&mdc, &embedded))
}

#[tauri::command]
fn count_embedded_sign_uses_command(mdc: String, code: String) -> Result<usize, String> {
    let text = jsesh_rust::parse_mdc_structural(&mdc).map_err(|e| format!("{e:?}"))?;
    Ok(jsesh_rust::embedded_signs::count_embedded_sign_uses(&text, &code))
}

#[tauri::command]
fn export_all_embedded_signs_command(mdc: String, folder: String) -> Result<usize, String> {
    let target_dir = Path::new(folder.trim());
    if folder.trim().is_empty() {
        return Err("Export folder path is empty".to_string());
    }
    std::fs::create_dir_all(target_dir)
        .map_err(|e| format!("Unable to create export directory: {e}"))?;
    let (existing, _) = jsesh_rust::parse_jsesh_header(&mdc);
    let embedded = jsesh_rust::embedded_signs::embedded_signs_from_map(&existing);
    let mut count = 0usize;
    for sign in &embedded.signs {
        let mut svg_bytes = jsesh_rust::embedded_signs::embedded_sign_svg(sign);
        if svg_bytes.is_empty() {
            if let Some(r) = jsesh_rust::embedded_signs::embedded_sign_rendering(sign) {
                svg_bytes = jsesh_rust::build_normalized_svg(r.w, r.h, &r.d, false).into_bytes();
            }
        }
        if !svg_bytes.is_empty() {
            std::fs::write(target_dir.join(format!("{}.svg", sign.code)), svg_bytes)
                .map_err(|e| format!("Unable to write {}.svg: {e}", sign.code))?;
            count += 1;
        }
    }
    Ok(count)
}

#[tauri::command]
fn remove_embedded_sign_command(mdc: String, code: String) -> Result<String, String> {
    let (existing, _) = jsesh_rust::parse_jsesh_header(&mdc);
    let mut embedded = jsesh_rust::embedded_signs::embedded_signs_from_map(&existing);
    embedded.remove_sign(&code);
    Ok(rewrite_document_embedded_signs(&mdc, &embedded))
}

#[tauri::command]
fn inspect_import_signs_command(
    path: String,
) -> Result<Vec<jsesh_rust::ImportedSignCandidate>, String> {
    jsesh_rust::inspect_sign_file(Path::new(path.trim()))
}

#[tauri::command]
fn save_imported_sign_to_folder_command(
    glyphs_state: tauri::State<GlyphProviderState>,
    user_dir: String,
    code: String,
    svg: String,
) -> Result<String, String> {
    let trimmed = user_dir.trim();
    if trimmed.is_empty() {
        return Err("Custom glyph directory is not configured".to_string());
    }
    let saved = jsesh_rust::save_user_glyph_svg(Path::new(trimmed), code.trim(), &svg)?;
    if let Ok(mut guard) = glyphs_state.0.lock() {
        guard.invalidate_all();
    }
    Ok(saved.to_string_lossy().to_string())
}

fn corpus_root_dir(app: Option<&tauri::AppHandle>) -> Option<PathBuf> {
    if let Some(handle) = app {
        if let Ok(resource_dir) = handle.path().resource_dir() {
            let candidate = resource_dir.join("jsesh-texts");
            if candidate.is_dir() {
                return Some(candidate);
            }
        }
    }
    let dev_candidate = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("assets")
        .join("jsesh-texts");
    dev_candidate.is_dir().then_some(dev_candidate)
}

fn collect_gly_files_recursive(
    root: &Path,
    dir: &Path,
    out: &mut Vec<LibraryFileEntry>,
) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("read {}: {e}", dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_gly_files_recursive(root, &path, out)?;
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("gly"))
            .unwrap_or(false)
        {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(&rel)
                .to_string();
            out.push(LibraryFileEntry {
                name,
                relative_path: rel,
                full_path: path.to_string_lossy().to_string(),
            });
        }
    }
    Ok(())
}

#[tauri::command]
fn list_corpus_files_command(app: tauri::AppHandle) -> Result<Vec<LibraryFileEntry>, String> {
    let Some(root) = corpus_root_dir(Some(&app)) else {
        return Ok(Vec::new());
    };
    let mut entries = Vec::new();
    collect_gly_files_recursive(&root, &root, &mut entries)?;
    entries.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    Ok(entries)
}

fn builtin_templates() -> Vec<TemplateItemPayload> {
    vec![
        TemplateItemPayload {
            id: "builtin:horizontal-ltr".to_string(),
            name: "Horizontal Left-to-Right".to_string(),
            description: "Standard horizontal Egyptian text reading left to right.".to_string(),
            document: "++JSesh_Info 2.0 +s\n++JSesh_layout lines +s\n++JSesh_dir lr +s\n".to_string(),
        },
        TemplateItemPayload {
            id: "builtin:horizontal-rtl".to_string(),
            name: "Horizontal Right-to-Left".to_string(),
            description: "Horizontal Egyptian text reading right to left.".to_string(),
            document: "++JSesh_Info 2.0 +s\n++JSesh_layout lines +s\n++JSesh_dir rl +s\n".to_string(),
        },
        TemplateItemPayload {
            id: "builtin:columns-ltr".to_string(),
            name: "Columns Left-to-Right".to_string(),
            description: "Vertical columns ordered from left to right.".to_string(),
            document: "++JSesh_Info 2.0 +s\n++JSesh_layout columns +s\n++JSesh_dir lr +s\n".to_string(),
        },
        TemplateItemPayload {
            id: "builtin:columns-rtl".to_string(),
            name: "Columns Right-to-Left".to_string(),
            description: "Traditional vertical columns ordered from right to left.".to_string(),
            document: "++JSesh_Info 2.0 +s\n++JSesh_layout columns +s\n++JSesh_dir rl +s\n".to_string(),
        },
        TemplateItemPayload {
            id: "builtin:numbered-lines".to_string(),
            name: "Numbered Lines".to_string(),
            description: "Horizontal text starting with line number 1.".to_string(),
            document: "++JSesh_Info 2.0 +s\n++JSesh_layout lines +s\n++JSesh_dir lr +s\n|1-".to_string(),
        },
    ]
}

#[tauri::command]
fn list_templates_command(app: tauri::AppHandle) -> Result<Vec<TemplateItemPayload>, String> {
    let mut items = builtin_templates();
    let mut candidates = Vec::new();
    if let Ok(resource_dir) = app.path().resource_dir() {
        candidates.push(resource_dir.join("jsesh-templates"));
    }
    candidates.push(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("assets")
            .join("jsesh-templates"),
    );
    for dir in candidates {
        if dir.is_dir() {
            let mut found = Vec::new();
            let _ = collect_gly_files_recursive(&dir, &dir, &mut found);
            for entry in found {
                if let Ok(bytes) = std::fs::read(&entry.full_path) {
                    let content = jsesh_rust::decode_gly_bytes(&bytes);
                    items.push(TemplateItemPayload {
                        id: entry.relative_path.clone(),
                        name: entry.name,
                        description: entry.relative_path,
                        document: content,
                    });
                }
            }
            break;
        }
    }
    Ok(items)
}

fn search_mdc_in_folder_helper(
    folder: &Path,
    query: &str,
    mode: jsesh_rust::SearchQueryMode,
    db: &dyn SignDatabase,
    max_results: usize,
) -> Result<Vec<FolderSearchHit>, String> {
    let matches = jsesh_rust::search_corpus_dir(folder, query, mode, db, max_results)?;
    Ok(matches
        .into_iter()
        .map(|m| FolderSearchHit {
            path: m.path.to_string_lossy().to_string(),
            file_name: m.file_name,
            position: m.position,
            span: m.span,
            line_number: m.line_number,
            snippet: m.snippet,
        })
        .collect())
}

#[tauri::command]
fn search_mdc_in_folder_command(
    sign_db_state: tauri::State<SignDatabaseState>,
    folder: String,
    query: String,
    mode: Option<String>,
    max_results: Option<usize>,
) -> Result<Vec<FolderSearchHit>, String> {
    search_mdc_in_folder_helper(
        Path::new(&folder),
        &query,
        jsesh_rust::SearchQueryMode::parse(mode.as_deref()),
        &*sign_db_state.0,
        max_results.unwrap_or(200),
    )
}

// ============================================================
// Editor Session & View IPC (Pure Rust Replacement for @jsesh/editor)
// ============================================================

const EDITOR_MARGIN: f64 = 6.0;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct HeaderSplitPayload {
    header: String,
    body: String,
    properties: Vec<(String, String)>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct EditorSnapshot {
    state: jsesh_rust::editor::EditorState,
    layout_changed: bool,
    svg: Option<String>,
    areas: Vec<jsesh_rust::editor::Area>,
    caret_area: jsesh_rust::editor::Area,
    selection_boxes: Vec<jsesh_rust::editor::Area>,
    is_right_to_left: bool,
    is_vertical: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct EditorSetMdcResponse {
    parsed_ok: bool,
    snapshot: EditorSnapshot,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct EditorKeyResponse {
    handled: bool,
    snapshot: Option<EditorSnapshot>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct EditorCommandResponse {
    changed: bool,
    snapshot: EditorSnapshot,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct EditorMutateResponse {
    applied: bool,
    message: String,
    snapshot: EditorSnapshot,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct EditorFindResponse {
    found: bool,
    item_index: Option<usize>,
    span: usize,
    message: String,
    snapshot: EditorSnapshot,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct EditorSetOptionsPayload {
    header: Option<String>,
    clear_header: Option<bool>,
    text_direction: Option<String>,
    text_orientation: Option<String>,
    arrow_policy: Option<String>,
    arrow_direction: Option<String>,
    glyph_folder: Option<String>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
}

struct EditorWindowState {
    window_id: String,
    session: jsesh_rust::editor::EditorSession,
    header_properties: Vec<(String, String)>,
    cached_areas: Vec<jsesh_rust::editor::Area>,
    cached_layout: Option<(jsesh_rust::render::view::MDCView, f64)>,
    cached_origin: f64,
    has_rendered: bool,
    cadrat_height: f64,
    show_kerning_marks: bool,
    show_tabs: bool,
    show_line_breaks: bool,
    show_zone_limits: bool,
    show_page_limits: bool,
    wrap_lines: bool,
    client_width: f64,
    user_glyph_dir: Option<PathBuf>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    last_found_index: Option<usize>,
}

#[derive(Default)]
struct EditorManagerState(Mutex<HashMap<String, EditorWindowState>>);

fn normalize_glossary_key(key: &str) -> String {
    key.chars()
        .filter(|c| *c != '-')
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn build_possibility_provider(
    sign_db: Arc<dyn SignDatabase>,
    glossary: Option<Arc<Mutex<jsesh_rust::Glossary>>>,
) -> jsesh_rust::editor::PossibilityProvider {
    Arc::new(move |code: &str| {
        let mut glossary_matches: Vec<String> = Vec::new();
        if let Some(glossary_arc) = &glossary {
            if let Ok(guard) = glossary_arc.lock() {
                let target = normalize_glossary_key(code);
                for entry in guard.entries() {
                    if normalize_glossary_key(&entry.key) == target
                        && !glossary_matches.iter().any(|existing| existing == &entry.mdc)
                    {
                        glossary_matches.push(entry.mdc.clone());
                    }
                }
            }
        }
        let db_matches = sign_db.possibility_list_for(code);
        if glossary_matches.is_empty() {
            return db_matches;
        }
        if !(db_matches.len() == 1 && db_matches[0] == code) {
            for candidate in db_matches {
                if !glossary_matches.iter().any(|existing| existing == &candidate) {
                    glossary_matches.push(candidate);
                }
            }
        }
        glossary_matches
    })
}

fn parse_text_direction(value: &str) -> Option<jsesh_rust::TextDirection> {
    match value.trim().to_ascii_uppercase().as_str() {
        "RIGHT_TO_LEFT" | "RTL" | "RIGHTTOLEFT" => Some(jsesh_rust::TextDirection::RightToLeft),
        "LEFT_TO_RIGHT" | "LTR" | "LEFTTORIGHT" => Some(jsesh_rust::TextDirection::LeftToRight),
        _ => None,
    }
}

fn parse_text_orientation(value: &str) -> Option<jsesh_rust::TextOrientation> {
    match value.trim().to_ascii_uppercase().as_str() {
        "VERTICAL" | "COLUMNS" => Some(jsesh_rust::TextOrientation::Vertical),
        "HORIZONTAL" | "LINES" => Some(jsesh_rust::TextOrientation::Horizontal),
        _ => None,
    }
}

fn apply_header_properties(win_state: &mut EditorWindowState, header_raw: &str) {
    let (props, _) = jsesh_rust::parse_jsesh_header(header_raw);
    win_state.header_properties = props.clone();
    if props.is_empty() {
        win_state.session.set_options(jsesh_rust::editor::EditorOptions {
            text_direction: Some(jsesh_rust::TextDirection::LeftToRight),
            text_orientation: Some(jsesh_rust::TextOrientation::Horizontal),
        });
    } else {
        let prefs = jsesh_rust::document_preferences::document_preferences_from_map(&props);
        let td = match prefs.settings.dir {
            jsesh_rust::layout_settings::LayoutDirection::RightToLeft => {
                jsesh_rust::TextDirection::RightToLeft
            }
            jsesh_rust::layout_settings::LayoutDirection::LeftToRight => {
                jsesh_rust::TextDirection::LeftToRight
            }
        };
        let to = match prefs.settings.layout {
            jsesh_rust::layout_settings::LayoutOrientation::Vertical => {
                jsesh_rust::TextOrientation::Vertical
            }
            jsesh_rust::layout_settings::LayoutOrientation::Horizontal => {
                jsesh_rust::TextOrientation::Horizontal
            }
        };
        win_state.session.set_options(jsesh_rust::editor::EditorOptions {
            text_direction: Some(td),
            text_orientation: Some(to),
        });
    }
}

fn ensure_editor_window<'a>(
    windows: &'a mut HashMap<String, EditorWindowState>,
    window_id: &str,
    sign_db: Arc<dyn SignDatabase>,
    glossary: Option<Arc<Mutex<jsesh_rust::Glossary>>>,
) -> &'a mut EditorWindowState {
    windows.entry(window_id.to_string()).or_insert_with(|| {
        let mut session = jsesh_rust::editor::EditorSession::new();
        session.set_possibilities(build_possibility_provider(sign_db, glossary));
        EditorWindowState {
            window_id: window_id.to_string(),
            session,
            header_properties: Vec::new(),
            cached_areas: Vec::new(),
            cached_layout: None,
            cached_origin: EDITOR_MARGIN,
            has_rendered: false,
            cadrat_height: 45.0,
            show_kerning_marks: false,
            show_tabs: false,
            show_line_breaks: false,
            show_zone_limits: false,
            show_page_limits: false,
            wrap_lines: true,
            client_width: 0.0,
            user_glyph_dir: None,
            font_preferences: None,
            last_found_index: None,
        }
    })
}

fn build_editor_snapshot(
    win_state: &mut EditorWindowState,
    force_render: bool,
    glyph_cache: &Mutex<GlyphProviderCache>,
    data_dir: PathBuf,
) -> Result<EditorSnapshot, String> {
    let need_layout = force_render || !win_state.has_rendered;
    let svg = if need_layout {
        let provider = {
            let mut guard = glyph_cache
                .lock()
                .map_err(|e| format!("Glyph provider lock error: {e}"))?;
            guard.get_or_load(data_dir, win_state.user_glyph_dir.clone())?
        };
        let embedded =
            jsesh_rust::embedded_signs::embedded_signs_from_map(&win_state.header_properties);
        let embedded_opt = (!embedded.signs.is_empty()).then_some(&embedded);
        let overlay =
            jsesh_rust::render::glyph_drawer::EmbeddedGlyphOverlay::new(&*provider, embedded_opt);

        let mut style = if win_state.header_properties.is_empty() {
            jsesh_rust::render::style::JSeshStyle::default()
        } else {
            let prefs = jsesh_rust::document_preferences::document_preferences_from_map(
                &win_state.header_properties,
            );
            jsesh_rust::render::style::apply_document_preferences(
                &prefs,
                &jsesh_rust::render::style::JSeshStyle::default(),
            )
        };
        if let Some(fp) = &win_state.font_preferences {
            jsesh_rust::render::style::apply_font_preferences(fp, &mut style);
        }
        if !style.geometry.page.is_defined() {
            style.geometry.left_margin = EDITOR_MARGIN;
            style.geometry.top_margin = EDITOR_MARGIN;
        }
        let opts = win_state.session.options();
        if let Some(dir) = opts.text_direction {
            style.options.text_direction = dir;
        }
        if let Some(orient) = opts.text_orientation {
            style.options.text_orientation = orient;
        }
        let scale = win_state.cadrat_height / style.geometry.standard_sign_height;
        if win_state.wrap_lines
            && win_state.client_width > 0.0
            && !style.geometry.page.is_defined()
        {
            style.geometry.wrap_width = win_state.client_width / scale;
            style.options.ignore_line_alignment = true;
        }

        let laid_out = jsesh_rust::lay_out_model(
            win_state.session.text(),
            style,
            &overlay,
            &jsesh_rust::render::text::ApproximateTextMeasurer,
        )?;
        let svg_text = jsesh_rust::draw_laid_out_text(
            &laid_out,
            &jsesh_rust::RenderOptions {
                cadrat_height: Some(win_state.cadrat_height),
                id_prefix: Some(format!("jsesh-editor-{}", win_state.window_id)),
                show_kerning_marks: win_state.show_kerning_marks,
                show_tabs: win_state.show_tabs,
                show_line_breaks: win_state.show_line_breaks,
                show_zone_limits: win_state.show_zone_limits,
                show_page_limits: win_state.show_page_limits,
                ..jsesh_rust::RenderOptions::default()
            },
        );
        win_state.cached_areas = jsesh_rust::editor::item_areas_for_text(
            win_state.session.text(),
            &laid_out,
            win_state.cadrat_height,
        );
        let std_h = laid_out.style.geometry.standard_sign_height;
        win_state.cached_layout = Some((laid_out.view, std_h));
        let actual_scale = win_state.cadrat_height / std_h;
        win_state.cached_origin = EDITOR_MARGIN * actual_scale;
        win_state.has_rendered = true;
        Some(svg_text)
    } else {
        None
    };

    let state = win_state.session.state();
    let flow = jsesh_rust::editor::TextFlow {
        vertical: win_state.session.is_vertical(),
        right_to_left: win_state.session.is_right_to_left(),
    };
    let (caret_area, selection_boxes) = match &win_state.cached_layout {
        Some((view, std_h)) => (
            jsesh_rust::editor::caret_area_for_path_with_view(
                win_state.session.text(),
                &state.caret_path,
                view,
                *std_h,
                flow,
                win_state.cadrat_height,
                win_state.cached_origin,
            ),
            jsesh_rust::editor::selection_boxes_for_view(
                &win_state.session,
                view,
                *std_h,
                win_state.cadrat_height,
            ),
        ),
        None => {
            let caret_area = jsesh_rust::editor::caret_area(
                &win_state.cached_areas,
                state.caret,
                flow,
                win_state.cadrat_height,
                win_state.cached_origin,
            );
            let end = state.selection_end.min(win_state.cached_areas.len());
            let start = state.selection_start.min(end);
            (caret_area, win_state.cached_areas[start..end].to_vec())
        }
    };

    Ok(EditorSnapshot {
        state,
        layout_changed: need_layout,
        svg,
        areas: win_state.cached_areas.clone(),
        caret_area,
        selection_boxes,
        is_right_to_left: flow.right_to_left,
        is_vertical: flow.vertical,
    })
}

#[tauri::command]
fn strip_jsesh_header_command(text: String) -> HeaderSplitPayload {
    let (properties, body) = jsesh_rust::parse_jsesh_header(&text);
    let header_len = text.len().saturating_sub(body.len());
    let header = text[..header_len]
        .strip_prefix('\u{feff}')
        .unwrap_or(&text[..header_len])
        .to_string();
    HeaderSplitPayload {
        header,
        body: body.to_string(),
        properties,
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn editor_set_mdc(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
    mdc: String,
    undoable: Option<bool>,
    header: Option<String>,
    clear_header: Option<bool>,
) -> Result<EditorSetMdcResponse, String> {
    let glossary = app
        .try_state::<GlossaryState>()
        .map(|g| Arc::clone(&g.glossary));
    let data_dir = default_glyph_data_dir(Some(&app));
    let mut guard = editor_mgr
        .0
        .lock()
        .map_err(|e| format!("Editor lock error: {e}"))?;
    let win_state = ensure_editor_window(
        &mut guard,
        window.label(),
        Arc::clone(&sign_db_state.0),
        glossary,
    );
    if let Some(h) = header {
        apply_header_properties(win_state, &h);
    } else if clear_header == Some(true) {
        apply_header_properties(win_state, "");
    }
    let undo = undoable.unwrap_or(false);
    let parsed_ok = win_state.session.set_mdc(&mdc, undo);
    if !parsed_ok {
        win_state.session.set_mdc("", undo);
    }
    win_state.last_found_index = None;
    menu::sync_inner_cursor_menu(&app, win_state.session.inner_cursor());
    let snapshot = build_editor_snapshot(win_state, true, &glyphs_state.0, data_dir)?;
    Ok(EditorSetMdcResponse {
        parsed_ok,
        snapshot,
    })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn editor_set_options(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
    options: EditorSetOptionsPayload,
) -> Result<EditorSnapshot, String> {
    let glossary = app
        .try_state::<GlossaryState>()
        .map(|g| Arc::clone(&g.glossary));
    let data_dir = default_glyph_data_dir(Some(&app));
    let mut guard = editor_mgr
        .0
        .lock()
        .map_err(|e| format!("Editor lock error: {e}"))?;
    let win_state = ensure_editor_window(
        &mut guard,
        window.label(),
        Arc::clone(&sign_db_state.0),
        glossary,
    );
    let mut layout_needed = false;
    if let Some(h) = options.header {
        apply_header_properties(win_state, &h);
        layout_needed = true;
    } else if options.clear_header == Some(true) {
        apply_header_properties(win_state, "");
        layout_needed = true;
    }
    let td = options.text_direction.as_deref().and_then(parse_text_direction);
    let to = options
        .text_orientation
        .as_deref()
        .and_then(parse_text_orientation);
    if td.is_some() || to.is_some() {
        win_state
            .session
            .set_options(jsesh_rust::editor::EditorOptions {
                text_direction: td,
                text_orientation: to,
            });
        layout_needed = true;
    }
    if options.arrow_policy.is_some() || options.arrow_direction.is_some() {
        let policy_str = options
            .arrow_policy
            .as_deref()
            .unwrap_or("LOGICAL_FIXED")
            .trim()
            .to_ascii_uppercase();
        if policy_str == "VISUAL" {
            win_state.session.arrow_policy = jsesh_rust::editor::ArrowKeyPolicy::visual();
        } else {
            let dir = match options
                .arrow_direction
                .as_deref()
                .unwrap_or("LEFT_TO_RIGHT")
                .trim()
                .to_ascii_uppercase()
                .as_str()
            {
                "RIGHT_TO_LEFT" | "RTL" => jsesh_rust::editor::ArrowDirection::Rtl,
                _ => jsesh_rust::editor::ArrowDirection::Ltr,
            };
            win_state.session.arrow_policy = jsesh_rust::editor::ArrowKeyPolicy::logical(
                dir,
                jsesh_rust::editor::ArrowOrientation::Horizontal,
            );
        }
    }
    if let Some(folder) = options.glyph_folder {
        let next = normalize_optional_dir(Some(folder));
        if next != win_state.user_glyph_dir {
            win_state.user_glyph_dir = next;
            layout_needed = true;
        }
    }
    if let Some(fp) = options.font_preferences {
        let next = Some(fp);
        if next != win_state.font_preferences {
            win_state.font_preferences = next;
            layout_needed = true;
        }
    }
    build_editor_snapshot(win_state, layout_needed, &glyphs_state.0, data_dir)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn editor_render(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
    cadrat_height: Option<f64>,
    show_kerning_marks: Option<bool>,
    show_tabs: Option<bool>,
    show_line_breaks: Option<bool>,
    show_zone_limits: Option<bool>,
    show_page_limits: Option<bool>,
    wrap_lines: Option<bool>,
    client_width: Option<f64>,
) -> Result<EditorSnapshot, String> {
    let glossary = app
        .try_state::<GlossaryState>()
        .map(|g| Arc::clone(&g.glossary));
    let data_dir = default_glyph_data_dir(Some(&app));
    let mut guard = editor_mgr
        .0
        .lock()
        .map_err(|e| format!("Editor lock error: {e}"))?;
    let win_state = ensure_editor_window(
        &mut guard,
        window.label(),
        Arc::clone(&sign_db_state.0),
        glossary,
    );
    if let Some(h) = cadrat_height {
        if h > 0.0 && h.is_finite() {
            win_state.cadrat_height = h;
        }
    }
    if let Some(v) = show_kerning_marks {
        win_state.show_kerning_marks = v;
    }
    if let Some(v) = show_tabs {
        win_state.show_tabs = v;
    }
    if let Some(v) = show_line_breaks {
        win_state.show_line_breaks = v;
    }
    if let Some(v) = show_zone_limits {
        win_state.show_zone_limits = v;
    }
    if let Some(v) = show_page_limits {
        win_state.show_page_limits = v;
    }
    if let Some(v) = wrap_lines {
        win_state.wrap_lines = v;
    }
    if let Some(w) = client_width {
        if w >= 0.0 && w.is_finite() {
            win_state.client_width = w;
        }
    }
    menu::sync_inner_cursor_menu(&app, win_state.session.inner_cursor());
    menu::sync_wrap_lines_menu(&app, win_state.wrap_lines);
    build_editor_snapshot(win_state, true, &glyphs_state.0, data_dir)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn editor_handle_key(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
    key_input: jsesh_rust::editor::KeyInput,
) -> Result<EditorKeyResponse, String> {
    let glossary = app
        .try_state::<GlossaryState>()
        .map(|g| Arc::clone(&g.glossary));
    let data_dir = default_glyph_data_dir(Some(&app));
    let mut guard = editor_mgr
        .0
        .lock()
        .map_err(|e| format!("Editor lock error: {e}"))?;
    let win_state = ensure_editor_window(
        &mut guard,
        window.label(),
        Arc::clone(&sign_db_state.0),
        glossary,
    );
    let (handled, change) = win_state.session.handle_key(&key_input);
    let snapshot = match change {
        Some(ch) => {
            menu::sync_inner_cursor_menu(&app, win_state.session.inner_cursor());
            Some(build_editor_snapshot(
                win_state,
                ch.layout,
                &glyphs_state.0,
                data_dir,
            )?)
        }
        None => None,
    };
    Ok(EditorKeyResponse { handled, snapshot })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn editor_mouse_down(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
    x: f64,
    y: f64,
    extend: bool,
) -> Result<EditorSnapshot, String> {
    let glossary = app
        .try_state::<GlossaryState>()
        .map(|g| Arc::clone(&g.glossary));
    let data_dir = default_glyph_data_dir(Some(&app));
    let mut guard = editor_mgr
        .0
        .lock()
        .map_err(|e| format!("Editor lock error: {e}"))?;
    let win_state = ensure_editor_window(
        &mut guard,
        window.label(),
        Arc::clone(&sign_db_state.0),
        glossary,
    );
    let flow = jsesh_rust::editor::TextFlow {
        vertical: win_state.session.is_vertical(),
        right_to_left: win_state.session.is_right_to_left(),
    };
    let path = match &win_state.cached_layout {
        Some((view, std_h)) => jsesh_rust::editor::position_at_for_view(
            win_state.session.text(),
            view,
            *std_h,
            x,
            y,
            flow,
            win_state.cadrat_height,
            win_state.cached_origin,
            win_state.session.inner_cursor(),
        ),
        None => vec![jsesh_rust::editor::position_at(
            &win_state.cached_areas,
            x,
            y,
            flow,
        )],
    };
    let ch = win_state.session.move_caret_path(path, extend);
    build_editor_snapshot(win_state, ch.layout, &glyphs_state.0, data_dir)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn editor_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
    command: String,
    arg: Option<String>,
) -> Result<EditorCommandResponse, String> {
    let glossary = app
        .try_state::<GlossaryState>()
        .map(|g| Arc::clone(&g.glossary));
    let data_dir = default_glyph_data_dir(Some(&app));
    let mut guard = editor_mgr
        .0
        .lock()
        .map_err(|e| format!("Editor lock error: {e}"))?;
    let win_state = ensure_editor_window(
        &mut guard,
        window.label(),
        Arc::clone(&sign_db_state.0),
        glossary,
    );
    let mut changed = true;
    let layout = match command.as_str() {
        "insertSign" => win_state
            .session
            .insert_sign(arg.as_deref().unwrap_or_default())
            .layout,
        "insertMdc" => win_state
            .session
            .insert_mdc(arg.as_deref().unwrap_or_default())
            .layout,
        "group" => win_state
            .session
            .group(arg.as_deref().unwrap_or(":"))
            .layout,
        "cartouche" => win_state.session.cartouche().layout,
        "toggleRed" => win_state.session.toggle_red().layout,
        "insertTab" => win_state.session.insert_tab().layout,
        "moveTabToNextStop" => {
            changed = win_state.session.move_tab_to_next_stop();
            changed
        }
        "moveTabToPreviousStop" => {
            changed = win_state.session.move_tab_to_previous_stop();
            changed
        }
        "setTabAlignment" => {
            let align = match arg
                .as_deref()
                .unwrap_or("START")
                .trim()
                .to_ascii_uppercase()
                .as_str()
            {
                "CENTER" => jsesh_rust::LineAlignment::Center,
                "END" => jsesh_rust::LineAlignment::End,
                "JUSTIFY" => jsesh_rust::LineAlignment::Justify,
                _ => jsesh_rust::LineAlignment::Start,
            };
            changed = win_state.session.set_tab_alignment(align);
            changed
        }
        "undo" => {
            let res = win_state.session.undo();
            changed = res.is_some();
            res.map(|c| c.layout).unwrap_or(false)
        }
        "redo" => {
            let res = win_state.session.redo();
            changed = res.is_some();
            res.map(|c| c.layout).unwrap_or(false)
        }
        "backspace" => {
            let res = win_state.session.backspace();
            changed = res.is_some();
            res.map(|c| c.layout).unwrap_or(false)
        }
        "delete" => {
            let res = win_state.session.delete();
            changed = res.is_some();
            res.map(|c| c.layout).unwrap_or(false)
        }
        "selectAll" => win_state.session.select_all().layout,
        "escape" => win_state.session.escape().layout,
        "setInputMode" => {
            let mode_str = arg.as_deref().unwrap_or("HIEROGLYPHS");
            let mode = jsesh_rust::editor::InputMode::from_str_lossy(mode_str)
                .ok_or_else(|| format!("Unknown input mode: {mode_str}"))?;
            win_state.session.set_input_mode(mode).layout
        }
        "insertNextLineNumber" => win_state.session.insert_next_line_number().layout,
        "setInnerCursor" => {
            let enabled = arg
                .as_deref()
                .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "on"))
                .unwrap_or(false);
            win_state.session.set_inner_cursor(enabled).layout
        }
        "toggleInnerCursor" => {
            let next = !win_state.session.inner_cursor();
            win_state.session.set_inner_cursor(next).layout
        }
        other => return Err(format!("Unknown editor command: {other}")),
    };
    menu::sync_inner_cursor_menu(&app, win_state.session.inner_cursor());
    let snapshot = build_editor_snapshot(win_state, layout, &glyphs_state.0, data_dir)?;
    Ok(EditorCommandResponse { changed, snapshot })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn editor_mutate(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
    action: String,
    arg: Option<serde_json::Value>,
) -> Result<EditorMutateResponse, String> {
    let glossary = app
        .try_state::<GlossaryState>()
        .map(|g| Arc::clone(&g.glossary));
    let data_dir = default_glyph_data_dir(Some(&app));
    let mut guard = editor_mgr
        .0
        .lock()
        .map_err(|e| format!("Editor lock error: {e}"))?;
    let win_state = ensure_editor_window(
        &mut guard,
        window.label(),
        Arc::clone(&sign_db_state.0),
        glossary,
    );
    let outcome = if action == "groupAsInsertion" {
        let provider = {
            let mut g = glyphs_state
                .0
                .lock()
                .map_err(|e| format!("Glyph provider lock error: {e}"))?;
            g.get_or_load(data_dir.clone(), win_state.user_glyph_dir.clone())?
        };
        let embedded =
            jsesh_rust::embedded_signs::embedded_signs_from_map(&win_state.header_properties);
        let embedded_opt = (!embedded.signs.is_empty()).then_some(&embedded);
        let overlay =
            jsesh_rust::render::glyph_drawer::EmbeddedGlyphOverlay::new(&*provider, embedded_opt);
        jsesh_rust::editor::group_as_insertion_with_glyphs(&mut win_state.session, &overlay)
    } else {
        let s = &mut win_state.session;
        match action.as_str() {
        "applyShadingMask" => {
            let mask = arg.as_ref().and_then(|v| v.as_u64()).unwrap_or(0) as u8;
            jsesh_rust::editor::apply_shading_mask(s, mask)
        }
        "applyRotationAngle" => {
            let angle = arg
                .as_ref()
                .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f.round() as i64)))
                .unwrap_or(0) as i32;
            jsesh_rust::editor::apply_rotation_angle(s, angle)
        }
        "applyReverseSign" => jsesh_rust::editor::apply_reverse_sign(s),
        "applySignSize" => {
            let percent = arg
                .as_ref()
                .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f.round() as i64)))
                .unwrap_or(100) as i32;
            jsesh_rust::editor::apply_sign_size(s, percent)
        }
        "paintSelectionColor" => {
            let red = arg.as_ref().and_then(|v| v.as_bool()).unwrap_or(true);
            jsesh_rust::editor::paint_selection_color(s, red)
        }
        "setWordEnding" => {
            let ending = match arg
                .as_ref()
                .and_then(|v| v.as_str())
                .unwrap_or("NONE")
                .trim()
                .to_ascii_uppercase()
                .as_str()
            {
                "WORD_END" => jsesh_rust::shared_vocabulary::WordEnding::WordEnd,
                "SENTENCE_END" => jsesh_rust::shared_vocabulary::WordEnding::SentenceEnd,
                _ => jsesh_rust::shared_vocabulary::WordEnding::None,
            };
            jsesh_rust::editor::set_word_ending(s, ending)
        }
        "toggleGrammar" => jsesh_rust::editor::toggle_grammar(s),
        "toggleFillTabCell" => jsesh_rust::editor::toggle_fill_tab_cell(s),
        "wrapSelectionInCartouche" => {
            let code = arg
                .as_ref()
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|c| !c.is_empty());
            jsesh_rust::editor::wrap_selection_in_cartouche(s, code)
        }
        "wrapSelectionInPhilology" => {
            let kind = arg.as_ref().and_then(|v| v.as_str()).unwrap_or("");
            jsesh_rust::editor::wrap_selection_in_philology(s, kind)
        }
        "explodeTargetGroup" => jsesh_rust::editor::explode_target_group(s),
        "stackTargetGroup" => jsesh_rust::editor::stack_target_group(s),
        "editTargetGroupMdc" => {
            let edited = arg.as_ref().and_then(|v| v.as_str()).unwrap_or("");
            jsesh_rust::editor::edit_target_group_mdc(s, edited)
        }
        "setCurrentLineMdc" => {
            let edited = arg.as_ref().and_then(|v| v.as_str()).unwrap_or("");
            jsesh_rust::editor::set_current_line_mdc(s, edited)
        }
        "numberSignIds" => jsesh_rust::editor::number_sign_ids(s),
        "stripSignIds" => jsesh_rust::editor::strip_sign_ids(s),
        "toggleSignFlag" => {
            let flag = arg.as_ref().and_then(|v| v.as_str()).unwrap_or("");
            let label = match flag.trim() {
                "red" => "Red sign flag",
                "l" => "Wide sign flag",
                "i" => "Ignored sign flag",
                _ => "Sign flag",
            };
            jsesh_rust::editor::toggle_sign_modifier(s, flag, label)
        }
        "centerTargetGroup" => jsesh_rust::editor::center_target_group(s),
        "legacyLigature" => {
            let group_before = match arg.as_ref() {
                Some(v) if v.is_boolean() => v.as_bool().unwrap_or(true),
                Some(v) => !matches!(
                    v.as_str().unwrap_or("before").trim().to_ascii_lowercase().as_str(),
                    "after" | "&&&" | "false"
                ),
                None => true,
            };
            jsesh_rust::editor::legacy_ligature(s, group_before)
        }
        "ligatureElements" => jsesh_rust::editor::ligature_elements(s),
        "editCurrentZone" => {
            let params: jsesh_rust::editor::ZoneParametersPayload = serde_json::from_value(
                arg.unwrap_or(serde_json::Value::Null),
            )
            .map_err(|e| format!("Invalid zone parameters: {e}"))?;
            jsesh_rust::editor::edit_current_zone_params(s, &params)
        }
        "unwrapZone" => jsesh_rust::editor::unwrap_current_zone(s),
        "selectCurrentZone" => jsesh_rust::editor::select_current_zone(s),
        "moveToParentZone" => jsesh_rust::editor::move_to_parent_zone(s),
        other => return Err(format!("Unknown editor mutation: {other}")),
        }
    };
    menu::sync_inner_cursor_menu(&app, win_state.session.inner_cursor());
    let snapshot = build_editor_snapshot(win_state, outcome.applied, &glyphs_state.0, data_dir)?;
    Ok(EditorMutateResponse {
        applied: outcome.applied,
        message: outcome.message,
        snapshot,
    })
}

#[tauri::command]
fn editor_get_current_zone(
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
) -> Result<Option<jsesh_rust::editor::ZoneParametersPayload>, String> {
    let guard = editor_mgr
        .0
        .lock()
        .map_err(|e| format!("Editor lock error: {e}"))?;
    Ok(guard
        .get(window.label())
        .and_then(|w| jsesh_rust::editor::current_zone_params(&w.session)))
}

#[tauri::command]
fn editor_get_selected_mdc(
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
) -> Result<String, String> {
    let guard = editor_mgr
        .0
        .lock()
        .map_err(|e| format!("Editor lock error: {e}"))?;
    Ok(guard
        .get(window.label())
        .map(|w| jsesh_rust::editor::selected_mdc(&w.session))
        .unwrap_or_default())
}

#[tauri::command]
fn editor_get_target_group_mdc(
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
) -> Result<Option<String>, String> {
    let guard = editor_mgr
        .0
        .lock()
        .map_err(|e| format!("Editor lock error: {e}"))?;
    Ok(guard
        .get(window.label())
        .and_then(|w| jsesh_rust::editor::target_group_mdc(&w.session)))
}

#[tauri::command]
fn parse_group_for_visual_editor_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    glyphs_state: tauri::State<GlyphProviderState>,
    editor_mgr: tauri::State<EditorManagerState>,
    mdc: String,
) -> Result<Vec<jsesh_rust::editor::GroupEditorSign>, String> {
    let data_dir = default_glyph_data_dir(Some(&app));
    let (user_dir, header_props) = {
        let guard = editor_mgr
            .0
            .lock()
            .map_err(|e| format!("Editor lock error: {e}"))?;
        let win = guard.get(window.label());
        (
            win.and_then(|w| w.user_glyph_dir.clone()),
            win.map(|w| w.header_properties.clone()).unwrap_or_default(),
        )
    };
    let provider = {
        let mut guard = glyphs_state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_dir, user_dir)?
    };
    let embedded = jsesh_rust::embedded_signs::embedded_signs_from_map(&header_props);
    let embedded_opt = (!embedded.signs.is_empty()).then_some(&embedded);
    let overlay =
        jsesh_rust::render::glyph_drawer::EmbeddedGlyphOverlay::new(&*provider, embedded_opt);
    jsesh_rust::editor::parse_group_for_visual_editor(&mdc, &overlay)
}

#[tauri::command]
fn serialize_group_from_visual_editor_command(
    signs: Vec<jsesh_rust::editor::GroupEditorSign>,
) -> String {
    jsesh_rust::editor::serialize_group_from_visual_editor(&signs)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn editor_find_in_document(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
    query: String,
    continue_from_last: bool,
    mode: Option<String>,
) -> Result<EditorFindResponse, String> {
    let glossary = app
        .try_state::<GlossaryState>()
        .map(|g| Arc::clone(&g.glossary));
    let data_dir = default_glyph_data_dir(Some(&app));
    let mut guard = editor_mgr
        .0
        .lock()
        .map_err(|e| format!("Editor lock error: {e}"))?;
    let win_state = ensure_editor_window(
        &mut guard,
        window.label(),
        Arc::clone(&sign_db_state.0),
        glossary,
    );
    let embedded =
        jsesh_rust::embedded_signs::embedded_signs_from_map(&win_state.header_properties);
    let (outcome, message) = jsesh_rust::editor::find_in_document_with_options(
        &mut win_state.session,
        &query,
        win_state.last_found_index,
        continue_from_last,
        jsesh_rust::SearchQueryMode::parse(mode.as_deref()),
        &embedded,
        &*sign_db_state.0,
    );
    win_state.last_found_index = outcome.item_index;
    let snapshot = build_editor_snapshot(win_state, false, &glyphs_state.0, data_dir)?;
    Ok(EditorFindResponse {
        found: outcome.found,
        item_index: outcome.item_index,
        span: outcome.span,
        message,
        snapshot,
    })
}

#[tauri::command]
fn editor_reset_find(
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
) -> Result<(), String> {
    let mut guard = editor_mgr
        .0
        .lock()
        .map_err(|e| format!("Editor lock error: {e}"))?;
    if let Some(win_state) = guard.get_mut(window.label()) {
        win_state.last_found_index = None;
    }
    Ok(())
}

#[tauri::command]
fn get_startup_file_command(state: tauri::State<StartupFileState>) -> Option<String> {
    state.0.lock().ok().and_then(|mut guard| guard.take())
}

#[tauri::command]
fn sync_recent_files_command(app: tauri::AppHandle, paths: Vec<String>) -> Result<(), String> {
    menu::sync_recent_files_menu(&app, paths)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("create {}: {e}", dst.display()))?;
    let entries = std::fs::read_dir(src).map_err(|e| format!("read {}: {e}", src.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_recursive(&path, &target)?;
        } else {
            std::fs::copy(&path, &target).map_err(|e| {
                format!("copy {} -> {}: {e}", path.display(), target.display())
            })?;
        }
    }
    Ok(())
}

fn export_text_library_to_dir(src_root: Option<&Path>, dest_dir: &Path) -> Result<String, String> {
    let Some(src) = src_root.filter(|p| p.is_dir()) else {
        return Err("Embedded text library directory could not be found".to_string());
    };
    if !dest_dir.is_dir() {
        return Err(format!("Destination is not a directory: {}", dest_dir.display()));
    }
    let target = dest_dir.join("jsesh-texts");
    if target.exists() {
        return Err(format!(
            "Target folder '{}' already exists; choose an empty or different folder.",
            target.display()
        ));
    }
    copy_dir_recursive(src, &target)?;
    Ok(target.to_string_lossy().to_string())
}

#[tauri::command]
fn export_text_library_command(app: tauri::AppHandle, dest_dir: String) -> Result<String, String> {
    let trimmed = dest_dir.trim();
    if trimmed.is_empty() {
        return Err("Destination folder is required".to_string());
    }
    let root = corpus_root_dir(Some(&app));
    export_text_library_to_dir(root.as_deref(), Path::new(trimmed))
}

fn render_clipboard_bytes(
    provider: &dyn GlyphProvider,
    format: &str,
    mdc: &str,
    cadrat_height: Option<f64>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
) -> Result<(&'static str, Vec<u8>), String> {
    let h = cadrat_height.filter(|v| *v > 0.0 && v.is_finite()).unwrap_or(18.0);
    match format.trim().to_ascii_lowercase().as_str() {
        "pdf" => {
            let mut opts = jsesh_rust::PdfExportOptions::default();
            opts.paginated = false;
            opts.cadrat_height = Some(h);
            opts.background = false;
            opts.font_preferences = font_preferences;
            let bytes = jsesh_rust::export_to_pdf_with_glyphs(mdc, &opts, Some(provider))?;
            Ok(("pdf", bytes))
        }
        "rtf" => {
            let mut opts = jsesh_rust::RtfExportOptions::default();
            opts.cadrat_height = h;
            opts.font_preferences = font_preferences;
            let rtf = jsesh_rust::export_to_rtf_with_glyphs(mdc, &opts, Some(provider))?;
            Ok(("rtf", rtf.into_bytes()))
        }
        other => Err(format!("Unsupported formatted clipboard format: {other}")),
    }
}

fn write_formatted_bytes_to_clipboard(kind: &str, bytes: &[u8]) -> Result<(), String> {
    if cfg!(target_os = "macos") {
        let uti = match kind {
            "pdf" => "com.adobe.pdf",
            "rtf" => "public.rtf",
            _ => return Err(format!("Unsupported clipboard type: {kind}")),
        };
        let ext = if kind == "pdf" { "pdf" } else { "rtf" };
        let tmp = std::env::temp_dir().join(format!(
            "jsesh-clip-{}-{}.{}",
            std::process::id(),
            NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed),
            ext
        ));
        std::fs::write(&tmp, bytes).map_err(|e| format!("Failed writing clipboard temp: {e}"))?;
        let script = r#"
ObjC.import('AppKit');
ObjC.import('Foundation');
function run(argv) {
    var data = $.NSData.dataWithContentsOfFile(argv[0]);
    if (!data) { throw new Error('Could not read temp data'); }
    var pb = $.NSPasteboard.generalPasteboard;
    pb.clearContents;
    var ok = pb.setDataForType(data, argv[1]);
    if (!ok) { throw new Error('Pasteboard setDataForType failed'); }
}
"#;
        let output = std::process::Command::new("/usr/bin/osascript")
            .arg("-l")
            .arg("JavaScript")
            .arg("-e")
            .arg(script)
            .arg(tmp.to_string_lossy().as_ref())
            .arg(uti)
            .output();
        let _ = std::fs::remove_file(&tmp);
        let out = output.map_err(|e| format!("osascript failed: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "Clipboard write failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    {
        use std::io::Write;
        let mime = if kind == "pdf" {
            "application/pdf"
        } else {
            "text/rtf"
        };
        for (cmd, args) in [
            ("wl-copy", vec!["--type", mime]),
            ("xclip", vec!["-selection", "clipboard", "-t", mime]),
        ] {
            if let Ok(mut child) = std::process::Command::new(cmd)
                .args(&args)
                .stdin(std::process::Stdio::piped())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(bytes);
                }
                if child.wait().is_ok_and(|s| s.success()) {
                    return Ok(());
                }
            }
        }
        return Err("Clipboard copy requires wl-copy or xclip".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        let format_name = if kind == "pdf" {
            "Portable Document Format"
        } else {
            "Rich Text Format"
        };
        let ext = if kind == "pdf" { "pdf" } else { "rtf" };
        let tmp = std::env::temp_dir().join(format!(
            "jsesh-clip-{}-{}.{}",
            std::process::id(),
            NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed),
            ext
        ));
        std::fs::write(&tmp, bytes).map_err(|e| format!("Failed writing clipboard temp: {e}"))?;
        let ps = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $b = [System.IO.File]::ReadAllBytes('{}'); $ms = New-Object System.IO.MemoryStream(,$b); [System.Windows.Forms.Clipboard]::SetData('{}', $ms)",
            tmp.to_string_lossy().replace('\'', "''"),
            format_name
        );
        let out = std::process::Command::new("powershell")
            .args(["-STA", "-NoProfile", "-Command", &ps])
            .output();
        let _ = std::fs::remove_file(&tmp);
        let out = out.map_err(|e| format!("PowerShell clipboard failed: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "Clipboard write failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        return Ok(());
    }
    #[allow(unreachable_code)]
    Err(format!("Formatted clipboard ({kind}) unsupported on this OS"))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn copy_formatted_to_clipboard_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<GlyphProviderState>,
    editor_mgr: tauri::State<EditorManagerState>,
    format: String,
    mdc: String,
    selection_mdc: Option<String>,
    cadrat_height: Option<f64>,
    user_dir: Option<String>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
) -> Result<(), String> {
    let data_path = default_glyph_data_dir(Some(&app));
    let user_path = resolve_user_glyph_dir(user_dir, &editor_mgr, window.label());
    let font_prefs = resolve_font_preferences(font_preferences, &editor_mgr, window.label());
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, user_path)?
    };
    let effective_mdc = match selection_mdc.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(sel) => {
            let (props, _) = jsesh_rust::parse_jsesh_header(&mdc);
            if props.is_empty() {
                sel.to_string()
            } else {
                format!("{}{}", jsesh_rust::write_jsesh_header(&props), sel)
            }
        }
        None => mdc,
    };
    let (kind, bytes) =
        render_clipboard_bytes(&*provider, &format, &effective_mdc, cadrat_height, font_prefs)?;
    write_formatted_bytes_to_clipboard(kind, &bytes)
}

fn validate_external_url(url: &str) -> Result<String, String> {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("Invalid external URL".to_string());
    }
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("Only http:// and https:// URLs are allowed".to_string());
    }
    Ok(trimmed.to_string())
}

#[tauri::command]
fn open_external_url_command(url: String) -> Result<(), String> {
    let validated = validate_external_url(&url)?;
    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("open")
        .arg(&validated)
        .status()
        .map_err(|e| format!("Failed to open URL: {e}"))?;
    #[cfg(target_os = "linux")]
    let status = std::process::Command::new("xdg-open")
        .arg(&validated)
        .status()
        .map_err(|e| format!("Failed to open URL: {e}"))?;
    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("cmd")
        .args(["/C", "start", "", &validated])
        .status()
        .map_err(|e| format!("Failed to open URL: {e}"))?;
    if !status.success() {
        return Err("Failed to launch browser for URL".to_string());
    }
    Ok(())
}

#[tauri::command]
fn exit_application_command(app: tauri::AppHandle) {
    app.exit(0);
}

fn main() {
    let sign_db = shared_sign_database().expect("failed to initialize sign database");
    let startup_file = parse_startup_file_arg(std::env::args().skip(1));
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_persisted_scope::init())
        .manage(menu::AppMenuState::default())
        .manage(StartupFileState(Mutex::new(startup_file)))
        .menu(menu::build_app_menu)
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            if id == "window.new" {
                let _ = open_new_document_window(app);
                return;
            }
            let windows = app.webview_windows();
            let target = windows
                .values()
                .find(|w| w.is_focused().unwrap_or(false))
                .or_else(|| windows.get("main"))
                .or_else(|| windows.values().next());
            if id == "file.exit" && target.is_none() {
                app.exit(0);
                return;
            }
            if let Some(recent_path) = menu::resolve_recent_file_path(app, id) {
                if let Some(win) = target {
                    let _ = win.emit("open-recent-file", recent_path);
                } else {
                    let _ = app.emit("open-recent-file", recent_path);
                }
                return;
            }
            if let Some(win) = target {
                let _ = win.emit("menu-command", id);
            } else {
                let _ = app.emit("menu-command", id);
            }
        })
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
                glossary: Arc::new(Mutex::new(glossary)),
            });
            Ok(())
        })
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::Focused(true) => {
                if let Some(mgr) = window.try_state::<EditorManagerState>() {
                    if let Ok(guard) = mgr.0.lock() {
                        if let Some(win_state) = guard.get(window.label()) {
                            menu::sync_inner_cursor_menu(
                                window.app_handle(),
                                win_state.session.inner_cursor(),
                            );
                            menu::sync_wrap_lines_menu(window.app_handle(), win_state.wrap_lines);
                        }
                    }
                }
            }
            tauri::WindowEvent::Destroyed => {
                if let Some(mgr) = window.try_state::<EditorManagerState>() {
                    if let Ok(mut guard) = mgr.0.lock() {
                        guard.remove(window.label());
                    }
                }
            }
            _ => {}
        })
        .manage(SignDatabaseState(sign_db))
        .manage(GlyphProviderState(Mutex::new(GlyphProviderCache::default())))
        .manage(EditorManagerState::default())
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
            load_system_sign_info_snapshot,
            parse_sign_info_xml_command,
            export_sign_info_xml_command,
            search_signs,
            list_sign_families,
            list_signs_for_family,
            get_glyph_shape,
            render_sign_glyphs_batch,
            sync_sign_info_editor_model,
            get_sign_info_editor_model,
            get_element_type,
            undo_command,
            redo_command,
            can_undo_command,
            can_redo_command,
            render_to_svg,
            render_mdc_to_svg,
            export_to_unicode,
            export_to_png_base64,
            export_document_file,
            quick_pdf_export_command,
            open_new_window,
            read_gly_file_content,
            import_document_file_command,
            import_document_bytes_command,
            parse_document_settings_command,
            apply_document_settings_command,
            list_embedded_signs_command,
            add_embedded_sign_from_svg_command,
            add_embedded_sign_svg_content_command,
            update_embedded_sign_command,
            count_embedded_sign_uses_command,
            export_all_embedded_signs_command,
            remove_embedded_sign_command,
            inspect_import_signs_command,
            save_imported_sign_to_folder_command,
            list_corpus_files_command,
            list_templates_command,
            search_mdc_in_folder_command,
            strip_jsesh_header_command,
            editor_set_mdc,
            editor_set_options,
            editor_render,
            editor_handle_key,
            editor_mouse_down,
            editor_command,
            editor_mutate,
            editor_get_selected_mdc,
            editor_get_target_group_mdc,
            editor_get_current_zone,
            parse_group_for_visual_editor_command,
            serialize_group_from_visual_editor_command,
            editor_find_in_document,
            editor_reset_find,
            export_text_library_command,
            copy_formatted_to_clipboard_command,
            open_external_url_command,
            get_startup_file_command,
            sync_recent_files_command,
            exit_application_command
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

    #[test]
    fn palette_and_glyph_ipc_helpers_return_full_payloads_and_reuse_cache() {
        let db = shared_sign_database().expect("shared sign database");
        let a1_json: serde_json::Value =
            serde_json::from_str(&get_sign_info_json(&*db, "A1").expect("get_sign_info"))
                .expect("valid JSON");
        assert_eq!(a1_json["code"], "A1");
        assert_eq!(a1_json["family"], "A");
        assert_eq!(a1_json["always_displayed"], true);
        assert!(a1_json["values"].as_array().unwrap().iter().any(|v| v == "i"));
        assert!(a1_json["tags"].as_array().unwrap().iter().any(|v| v == "seated"));

        let list_json: serde_json::Value =
            serde_json::from_str(&list_sign_info_json(&*db).expect("list_sign_info"))
                .expect("valid JSON");
        assert!(list_json["sign_count"].as_u64().unwrap() > 6000);
        assert_eq!(list_json["signs"][0]["code"], "A1");

        let fam_signs: serde_json::Value = serde_json::from_str(
            &list_signs_for_family_json(&*db, "A", false).expect("family A"),
        )
        .expect("valid JSON");
        let fam_codes: Vec<&str> = fam_signs
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| s["code"].as_str())
            .collect();
        assert!(fam_codes.contains(&"A1"));
        assert!(!fam_codes.contains(&"A1A"));
        assert!(!fam_codes.contains(&"Aa1"));

        let search_json: serde_json::Value =
            serde_json::from_str(&search_signs_json(&*db, "nfr").expect("search_signs"))
                .expect("valid JSON");
        assert_eq!(search_json[0]["code"], "F35");

        let families_json: serde_json::Value =
            serde_json::from_str(&list_sign_families_json(&*db).expect("families"))
                .expect("valid JSON");
        assert_eq!(families_json[0][0], "A");

        let cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let shape_json: serde_json::Value = serde_json::from_str(
            &get_glyph_shape_json(&cache, "O29V", data_dir.clone(), None).expect("shape"),
        )
        .expect("valid JSON");
        assert!(!shape_json["d"].as_str().unwrap().is_empty());
        let guard = cache.lock().unwrap();
        let provider = guard.providers.get(&(data_dir, None)).unwrap();
        assert_eq!(provider.cached_len(), 1);
    }

    #[test]
    fn phase4_ipc_helpers_render_svg_unicode_and_png_base64() {
        let model = jsesh_rust::parse_mdc_structural("A1-G17-<-N5->").expect("parse mdc");
        let cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let provider = {
            let mut guard = cache.lock().unwrap();
            guard.get_or_load(data_dir, None).expect("load provider")
        };
        let svg = generate_svg_from_model_with_provider(&model, &*provider).expect("svg");
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("<path"));

        let unicode = export_to_unicode("A1-p:t".into(), Some(true), None, None).expect("unicode");
        assert!(unicode.contains('\u{13000}'));
        assert!(unicode.contains('\u{13430}'));

        let png_b64 = export_to_png_base64_helper(&*provider, "A1-G17", Some(1.0), None, None, None)
            .expect("png");
        assert!(png_b64.starts_with("iVBORw0KGgo"));

        let batch = render_sign_glyphs_batch_helper(
            &*provider,
            &["A1".to_string(), "G17".to_string(), "MISSING_SIGN".to_string()],
        );
        assert!(batch.get("A1").is_some_and(|s| s.contains("<path d=") && s.contains("currentColor")));
        assert!(batch.get("G17").is_some_and(|s| s.contains("viewBox=")));
        assert!(!batch.contains_key("MISSING_SIGN"));
    }

    #[test]
    fn phase5_document_settings_and_folder_search_preserve_headers() {
        let embedded = jsesh_rust::embedded_signs::EmbeddedSigns {
            max_id: 1,
            signs: vec![jsesh_rust::embedded_signs::EmbeddedSign {
                code: "sign1".to_string(),
                variant_of: Some("A1".to_string()),
                description: "custom".to_string(),
                svg: "PHN2Zz48L3N2Zz4=".to_string(),
                rendering: "e30=".to_string(),
            }],
        };
        let mut header_props = jsesh_rust::embedded_signs::embedded_signs_to_map(&embedded);
        header_props.push(("JSesh_layout".to_string(), "lines".to_string()));
        let mdc = format!("{}A1-G17", jsesh_rust::write_jsesh_header(&header_props));

        let mut prefs = parse_document_settings_helper(&mdc);
        prefs.settings.set(
            "layout",
            jsesh_rust::layout_settings::SettingValue::Orientation(
                jsesh_rust::layout_settings::LayoutOrientation::Vertical,
            ),
        );
        let updated = apply_document_settings_helper(&mdc, &prefs);
        assert!(updated.contains("++JSesh_embedded_sign_sign1"));
        assert!(updated.contains("++JSesh_layout columns +s"));
        assert!(updated.contains("++JSesh_page_orientation VERTICAL +s"));
        assert!(updated.ends_with("A1-G17"));

        let listed = list_embedded_signs_command(updated.clone()).expect("embedded");
        assert_eq!(listed.signs.len(), 1);
        let stripped = remove_embedded_sign_command(updated, "sign1".into()).expect("remove");
        assert!(!stripped.contains("JSesh_embedded_sign_sign1"));
        assert!(stripped.ends_with("A1-G17"));

        let temp_dir = std::env::temp_dir().join(format!("jsesh-folder-search-{}", std::process::id()));
        std::fs::create_dir_all(&temp_dir).expect("mkdir");
        let file = temp_dir.join("sample.gly");
        std::fs::write(&file, "++JSesh_Info 2.0 +s\nA1-G17-Htp:t*p\n").expect("write");
        let sign_db = shared_sign_database().expect("sign database");
        let hits = search_mdc_in_folder_helper(
            &temp_dir,
            "Htp:t*p",
            jsesh_rust::SearchQueryMode::Auto,
            &*sign_db,
            10,
        )
        .expect("search");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].file_name, "sample.gly");
        assert_eq!(hits[0].line_number, 1);

        let canonical_hits = search_mdc_in_folder_helper(
            &temp_dir,
            "R4:X1*Q3",
            jsesh_rust::SearchQueryMode::Quadrat,
            &*sign_db,
            10,
        )
        .expect("canonical quadrat search");
        assert_eq!(canonical_hits.len(), 1);
        assert_eq!(canonical_hits[0].file_name, "sample.gly");
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn editor_ipc_helpers_render_cycle_possibilities_and_mutate() {
        let sign_db = shared_sign_database().expect("sign database");
        let mut glossary = jsesh_rust::Glossary::default();
        glossary.add("myphrase", "F35-G17").expect("add glossary");
        let glossary_arc = Arc::new(Mutex::new(glossary));

        let cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", Arc::clone(&sign_db), Some(glossary_arc));

        // Empty document render has caret at origin and valid SVG
        let empty_snap = build_editor_snapshot(win, true, &cache, data_dir.clone()).expect("empty snap");
        assert!(empty_snap.svg.as_deref().unwrap_or("").starts_with("<svg"));
        assert!(empty_snap.areas.is_empty());
        assert!(empty_snap.caret_area.height > 0.0);

        // Possibility provider matches glossary first, and sign DB for codes
        for ch in "myphrase ".chars() {
            win.session.handle_key(&jsesh_rust::editor::KeyInput {
                key: ch.to_string(),
                ..Default::default()
            });
        }
        assert_eq!(win.session.state().mdc, "F35-G17");

        // Header stripping + RTL/vertical options + rendering snapshot
        let header = "++JSesh_Info 2.0 +s\n++JSesh_layout columns +s\n++JSesh_dir rl +s\n";
        let split = strip_jsesh_header_command(format!("{header}A1-G17"));
        assert_eq!(split.body, "A1-G17");
        assert_eq!(split.header, header);

        apply_header_properties(win, &split.header);
        assert!(win.session.set_mdc(&split.body, false));
        let snap = build_editor_snapshot(win, true, &cache, data_dir.clone()).expect("snap");
        assert!(snap.is_right_to_left);
        assert!(snap.is_vertical);
        assert_eq!(snap.areas.len(), 2);
        assert!(snap.svg.as_deref().unwrap_or("").contains("<path"));

        // Navigation skips SVG re-layout
        let (_, nav_change) = win.session.handle_key(&jsesh_rust::editor::KeyInput {
            key: "Home".to_string(),
            ..Default::default()
        });
        let nav_snap = build_editor_snapshot(
            win,
            nav_change.map(|c| c.layout).unwrap_or(false),
            &cache,
            data_dir,
        )
        .expect("nav snap");
        assert!(nav_snap.svg.is_none());
        assert!(!nav_snap.layout_changed);
        assert_eq!(nav_snap.state.caret, 0);
    }

    #[test]
    fn strip_jsesh_header_strips_bom_and_splits_header() {
        let bom_only = strip_jsesh_header_command("\u{feff}A1-G17".to_string());
        assert_eq!(bom_only.header, "");
        assert_eq!(bom_only.body, "A1-G17");
        assert!(bom_only.properties.is_empty());

        let with_header = strip_jsesh_header_command(
            "\u{feff}++JSesh_Info 2.0 +s\n++JSesh_dir rl +s\nA1-G17".to_string(),
        );
        assert_eq!(
            with_header.header,
            "++JSesh_Info 2.0 +s\n++JSesh_dir rl +s\n"
        );
        assert_eq!(with_header.body, "A1-G17");
        assert_eq!(with_header.properties.len(), 2);
    }

    #[test]
    fn startup_arg_parser_extracts_existing_supported_file() {
        let temp_dir = std::env::temp_dir().join(format!("jsesh-startup-arg-{}", std::process::id()));
        std::fs::create_dir_all(&temp_dir).expect("mkdir");
        let gly_path = temp_dir.join("opening.gly");
        std::fs::write(&gly_path, "A1-G17\n").expect("write");

        let found = parse_startup_file_arg(
            [
                "--verbose".to_string(),
                gly_path.to_string_lossy().to_string(),
            ]
            .into_iter(),
        );
        assert!(found.is_some());
        assert!(found.unwrap().ends_with("opening.gly"));

        let missing = parse_startup_file_arg(
            [
                "--flag".to_string(),
                temp_dir.join("nonexistent.gly").to_string_lossy().to_string(),
            ]
            .into_iter(),
        );
        assert!(missing.is_none());

        let _ = std::fs::remove_file(&gly_path);
        let _ = std::fs::remove_dir(&temp_dir);
    }

    #[test]
    fn export_helpers_support_html_and_user_glyph_dir_override() {
        let temp_dir = std::env::temp_dir().join(format!("jsesh-user-glyphs-{}", std::process::id()));
        let user_glyphs = temp_dir.join("glyphs");
        std::fs::create_dir_all(&user_glyphs).expect("mkdir");
        let custom_a1 = serde_json::json!({
            "d": "M 1 1 L 19 1 L 10 19 Z",
            "evenOdd": false
        });
        std::fs::write(
            user_glyphs.join("_a1.json"),
            serde_json::to_string(&custom_a1).unwrap(),
        )
        .expect("write custom glyph");

        let cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let provider = {
            let mut guard = cache.lock().unwrap();
            guard
                .get_or_load(data_dir, Some(temp_dir.clone()))
                .expect("load provider with user dir")
        };

        let html_out = temp_dir.join("sample.html");
        export_document_file_helper(
            &*provider,
            "A1",
            &html_out,
            Some("html".to_string()),
            None,
            None,
            None,
            None,
            Some(true),
            None,
            None,
        )
        .expect("export html");
        let html = std::fs::read_to_string(&html_out).expect("read html");
        assert!(html.contains("<!DOCTYPE html>"));
        assert!(html.contains("M 1 1 L 19 1 L 10 19 Z"));

        let b64 = export_to_png_base64_helper(&*provider, "A1", Some(1.0), None, None, None)
            .expect("png with custom glyph");
        assert!(b64.starts_with("iVBORw0KGgo"));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn editor_snapshot_draws_show_marks_and_applies_new_mutations() {
        let sign_db = shared_sign_database().expect("sign database");
        let cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", sign_db, None);

        assert!(win.session.set_mdc("A1-%zone[layout=lines](G17)-!-N35-!!-X1", false));
        let plain = build_editor_snapshot(win, true, &cache, data_dir.clone()).expect("plain");
        win.show_line_breaks = true;
        win.show_zone_limits = true;
        win.show_page_limits = true;
        let with_marks = build_editor_snapshot(win, true, &cache, data_dir).expect("marks");
        assert!(!plain.svg.as_deref().unwrap_or("").contains("#1e64e6"));
        assert!(with_marks.svg.as_deref().unwrap_or("").contains("#1e64e6"));

        win.session.set_input_mode(jsesh_rust::editor::InputMode::LineNumber);
        win.session.insert_next_line_number();
        assert!(win.session.state().mdc.contains("|1-"));

        assert!(win.session.set_mdc("A1", false));
        assert!(jsesh_rust::editor::toggle_sign_modifier(&mut win.session, "red", "Red sign flag").applied);
        assert!(win.session.state().mdc.contains("\\red"));
        assert!(jsesh_rust::editor::center_target_group(&mut win.session).applied);
        assert!(win.session.state().mdc.starts_with(".:"));
    }

    #[test]
    fn sign_info_xml_commands_load_parse_and_export() {
        let sys_json = load_system_sign_info_snapshot().expect("system snapshot");
        let sys_val: serde_json::Value = serde_json::from_str(&sys_json).expect("valid snapshot json");
        assert!(sys_val["signs"].as_object().is_some_and(|m| m.contains_key("A1")));

        let xml_sample = r#"<?xml version="1.0" encoding="UTF-8"?>
<signs>
  <sign sign="A1" alwaysDisplay="y">
    <hasTransliteration transliteration="z" use="informative" type="ideogram"/>
    <signDescription lang="en">Seated &amp; man</signDescription>
    <hasTag tag="human"/>
  </sign>
  <tagCategory tag="human"/>
  <tagLabel tag="human" lang="en" label="Human"/>
</signs>"#;
        let parsed_json =
            parse_sign_info_xml_command(xml_sample.to_string(), Some(true)).expect("parse xml");
        let parsed_snap: jsesh_rust::SignInfoEditorSnapshot =
            serde_json::from_str(&parsed_json).expect("snapshot struct");
        assert!(parsed_snap.signs.get("A1").is_some_and(|s| s.always_display));

        let exported_xml = export_sign_info_xml_command(parsed_json, vec!["A1".to_string()])
            .expect("export xml");
        assert!(exported_xml.contains("<sign sign=\"A1\" alwaysDisplay=\"y\">"));
        assert!(exported_xml.contains("Seated &amp; man"));
    }

    #[test]
    fn editor_find_with_options_supports_variants_and_embedded_signs() {
        let sign_db = shared_sign_database().expect("sign database");
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", Arc::clone(&sign_db), None);
        win.header_properties = vec![(
            "JSesh_embedded_sign_sign1".to_string(),
            "G17 v0 - PHN2Zz48L3N2Zz4= e30=".to_string(),
        )];
        assert!(win.session.set_mdc("A1-C2-sign1", false));

        let embedded =
            jsesh_rust::embedded_signs::embedded_signs_from_map(&win.header_properties);
        let (variant_hit, _) = jsesh_rust::editor::find_in_document_with_options(
            &mut win.session,
            "C1",
            None,
            false,
            jsesh_rust::SearchQueryMode::WildcardVariants,
            &embedded,
            &*sign_db,
        );
        assert!(variant_hit.found);
        assert_eq!(variant_hit.item_index, Some(1));

        let (embedded_hit, _) = jsesh_rust::editor::find_in_document_with_options(
            &mut win.session,
            "G17",
            None,
            false,
            jsesh_rust::SearchQueryMode::Quadrat,
            &embedded,
            &*sign_db,
        );
        assert!(embedded_hit.found);
        assert_eq!(embedded_hit.item_index, Some(2));
    }

    #[test]
    fn pdf_and_rtf_import_helpers_extract_mdc_round_trip() {
        let cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let provider = {
            let mut guard = cache.lock().unwrap();
            guard.get_or_load(data_dir, None).expect("load provider")
        };

        let temp_dir = std::env::temp_dir().join(format!("jsesh-import-ipc-{}", std::process::id()));
        std::fs::create_dir_all(&temp_dir).expect("mkdir");
        let pdf_path = temp_dir.join("exported.pdf");
        let source_mdc = "++JSesh_Info 2.0 +s\nA1-G17-R4:X1*Q3\n";
        export_document_file_helper(
            &*provider,
            source_mdc,
            &pdf_path,
            Some("pdf".to_string()),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect("export pdf");

        let pdf_payload = import_document_file_command(pdf_path.to_string_lossy().to_string())
            .expect("import pdf");
        assert_eq!(pdf_payload.format, "pdf");
        assert_eq!(pdf_payload.raw_text, source_mdc);
        assert_eq!(pdf_payload.body, "A1-G17-R4:X1*Q3\n");

        // Build minimal RTF with hex-encoded EMF containing UTF-16LE "JSesh\0A1-N35\0"
        let desc: Vec<u16> = "JSesh\0A1-N35\0".encode_utf16().collect();
        let mut emf = vec![0u8; 88 + desc.len() * 2];
        emf[0..4].copy_from_slice(&1u32.to_le_bytes());
        emf[60..64].copy_from_slice(&(desc.len() as u32).to_le_bytes());
        emf[64..68].copy_from_slice(&88u32.to_le_bytes());
        for (i, u) in desc.iter().enumerate() {
            emf[88 + i * 2..88 + i * 2 + 2].copy_from_slice(&u.to_le_bytes());
        }
        let hex: String = emf.iter().map(|b| format!("{b:02x}")).collect();
        let rtf = format!("{{\\rtf1\\ansi{{\\pict\\emfblip {hex}}}}}");
        let rtf_payload =
            import_document_bytes_command(rtf.into_bytes(), Some("rtf".to_string()))
                .expect("import rtf");
        assert_eq!(rtf_payload.format, "rtf");
        assert_eq!(rtf_payload.raw_text, "A1-N35-!\n");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn quick_pdf_eps_and_embedded_sign_helpers_work_end_to_end() {
        let cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let provider = {
            let mut guard = cache.lock().unwrap();
            guard.get_or_load(data_dir, None).expect("load provider")
        };

        let temp_dir =
            std::env::temp_dir().join(format!("jsesh-quickpdf-eps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).expect("mkdir");

        // EPS export
        let eps_path = temp_dir.join("out.eps");
        export_document_file_helper(
            &*provider,
            "A1-G17",
            &eps_path,
            Some("eps".to_string()),
            Some(1.5),
            None,
            None,
            None,
            Some(true),
            None,
            None,
        )
        .expect("export eps");
        let eps_content = std::fs::read_to_string(&eps_path).expect("read eps");
        assert!(eps_content.starts_with("%!PS-Adobe-3.0 EPSF-3.0"));

        // Quick PDF sequential naming
        let q1 = quick_pdf_export_helper(&*provider, &temp_dir, "A1", Some(18.0), None).expect("q1");
        let q2 = quick_pdf_export_helper(&*provider, &temp_dir, "G17", Some(18.0), None).expect("q2");
        assert!(q1.ends_with("jsesh000001.pdf"));
        assert!(q2.ends_with("jsesh000002.pdf"));
        assert!(Path::new(&q1).exists());
        assert!(Path::new(&q2).exists());

        // Embedded signs add/update/count/export-all
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 18"><rect x="0" y="0" width="12" height="18"/></svg>"#;
        let added = add_embedded_sign_from_svg_bytes_helper(
            "++JSesh_Info 2.0 +s\nsign1-A1-sign1\n",
            svg.as_bytes(),
            Some("A1"),
            "Test sign",
        )
        .expect("add embedded");
        assert_eq!(added.sign.code, "sign1");
        let updated = update_embedded_sign_command(
            added.raw_text,
            "sign1".to_string(),
            Some("A2".to_string()),
            "Edited desc".to_string(),
        )
        .expect("update embedded");
        let count = count_embedded_sign_uses_command(updated.clone(), "sign1".to_string())
            .expect("count uses");
        assert_eq!(count, 2);
        let export_dir = temp_dir.join("embedded_out");
        let exported = export_all_embedded_signs_command(
            updated,
            export_dir.to_string_lossy().to_string(),
        )
        .expect("export all");
        assert_eq!(exported, 1);
        assert!(export_dir.join("sign1.svg").exists());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn ported_menu_helpers_export_library_clipboard_and_url_validation() {
        let temp_dir =
            std::env::temp_dir().join(format!("jsesh-ported-ipc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        let src_dir = temp_dir.join("src");
        let sub_dir = src_dir.join("ramesside");
        std::fs::create_dir_all(&sub_dir).expect("mkdir src");
        std::fs::write(sub_dir.join("sample.gly"), "A1-G17\n").expect("write gly");
        let dest_dir = temp_dir.join("dest");
        std::fs::create_dir_all(&dest_dir).expect("mkdir dest");

        let exported_path = export_text_library_to_dir(Some(&src_dir), &dest_dir).expect("export library");
        assert!(Path::new(&exported_path).join("ramesside/sample.gly").exists());
        // Exporting again into the same directory refuses to overwrite existing jsesh-texts
        assert!(export_text_library_to_dir(Some(&src_dir), &dest_dir).is_err());

        let cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let provider = {
            let mut guard = cache.lock().unwrap();
            guard.get_or_load(data_dir, None).expect("load provider")
        };
        let (pdf_kind, pdf_bytes) =
            render_clipboard_bytes(&*provider, "pdf", "A1-G17", Some(18.0), None)
                .expect("pdf clip");
        assert_eq!(pdf_kind, "pdf");
        assert!(pdf_bytes.starts_with(b"%PDF-"));

        let (rtf_kind, rtf_bytes) =
            render_clipboard_bytes(&*provider, "rtf", "A1-G17", Some(18.0), None)
                .expect("rtf clip");
        assert_eq!(rtf_kind, "rtf");
        assert!(rtf_bytes.starts_with(b"{\\rtf"));
        assert!(render_clipboard_bytes(&*provider, "exe", "A1", None, None).is_err());

        assert_eq!(
            validate_external_url("https://jsesh.qenherkhopeshef.org/tutorials").unwrap(),
            "https://jsesh.qenherkhopeshef.org/tutorials"
        );
        assert!(validate_external_url("file:///etc/passwd").is_err());
        assert!(validate_external_url("https://evil.example/a b").is_err());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn editor_wrap_lines_defaults_true_and_wraps_snapshot() {
        let sign_db = shared_sign_database().expect("sign database");
        let cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", sign_db, None);

        assert!(win.wrap_lines);
        assert!(win
            .session
            .set_mdc("A1-A2-G17-N35-X1-Q3-D21-D4-M17-V30-S29-I9", false));
        win.client_width = 240.0;

        let wrapped = build_editor_snapshot(win, true, &cache, data_dir.clone()).expect("wrapped");
        let wrapped_max_y = wrapped
            .areas
            .iter()
            .map(|a| a.y)
            .fold(0.0_f64, f64::max);

        win.wrap_lines = false;
        let unwrapped = build_editor_snapshot(win, true, &cache, data_dir).expect("unwrapped");
        let unwrapped_max_y = unwrapped
            .areas
            .iter()
            .map(|a| a.y)
            .fold(0.0_f64, f64::max);

        assert!(wrapped_max_y > unwrapped_max_y);
    }

    #[test]
    fn editor_snapshot_and_exports_apply_font_preferences() {
        let sign_db = shared_sign_database().expect("sign database");
        let cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", sign_db, None);
        assert!(win.session.set_mdc("+tani+s", false));

        win.font_preferences = Some(jsesh_rust::render::style::FontPreferences {
            base_font: Some("Monospace".to_string()),
            base_font_size: Some(16.0),
            transliteration_font: Some("Georgia".to_string()),
            transliteration_font_size: Some(14.0),
            use_unicode: Some(true),
            use_embedded_font: Some(false),
            yod_choice: Some("PLAIN_J".to_string()),
        });
        let snap = build_editor_snapshot(win, true, &cache, data_dir.clone()).expect("snap");
        let svg = snap.svg.expect("svg");
        assert!(svg.contains("Georgia"));
        assert!(!svg.contains("CharisSIL"));
        assert!(svg.contains(">j</text>"));
        assert!(!svg.contains('\u{A7BD}'));

        let provider = {
            let mut guard = cache.lock().unwrap();
            guard.get_or_load(data_dir, None).expect("load provider")
        };
        let temp_dir =
            std::env::temp_dir().join(format!("jsesh-font-prefs-ipc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).expect("mkdir");
        let svg_path = temp_dir.join("fonts.svg");
        export_document_file_helper(
            &*provider,
            "+tani+s",
            &svg_path,
            Some("svg".to_string()),
            None,
            None,
            None,
            None,
            None,
            None,
            win.font_preferences.clone(),
        )
        .expect("export svg");
        let exported_svg = std::fs::read_to_string(&svg_path).expect("read svg");
        assert!(exported_svg.contains("Georgia"));
        assert!(!exported_svg.contains("CharisSIL"));
        assert!(exported_svg.contains(">j</text>"));

        let (_, rtf_bytes) = render_clipboard_bytes(
            &*provider,
            "rtf",
            "+lanj+s",
            Some(18.0),
            Some(jsesh_rust::render::style::FontPreferences {
                base_font: Some("Courier".to_string()),
                ..Default::default()
            }),
        )
        .expect("rtf");
        let rtf_str = String::from_utf8_lossy(&rtf_bytes);
        assert!(rtf_str.contains("Courier"));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
