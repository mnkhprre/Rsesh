use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::Manager;

use jsesh_rust::SignDatabase;

use crate::menu;

pub(crate) static NEXT_WINDOW_ID: AtomicU64 = AtomicU64::new(2);
pub(crate) const EDITOR_MARGIN: f64 = 6.0;

pub(crate) struct GlossaryState {
    pub(crate) path: PathBuf,
    pub(crate) glossary: Arc<Mutex<jsesh_rust::Glossary>>,
}

pub(crate) struct SignDatabaseState(pub(crate) Arc<dyn SignDatabase>);

pub(crate) struct StartupFileState(pub(crate) Mutex<Option<String>>);

pub(crate) fn parse_startup_file_arg<I: Iterator<Item = String>>(args: I) -> Option<String> {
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
pub(crate) struct GlyphProviderCache {
    pub(crate) providers: HashMap<(PathBuf, Option<PathBuf>), Arc<jsesh_rust::FileGlyphProvider>>,
}

pub(crate) struct GlyphProviderState(pub(crate) Mutex<GlyphProviderCache>);

pub(crate) fn default_arrow_orientation() -> String {
    "HORIZONTAL".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UiMenuState {
    pub(crate) show_toolbar: bool,
    pub(crate) show_palette: bool,
    pub(crate) show_mdc_panels: bool,
    pub(crate) copy_size: String,
    pub(crate) arrow_policy: String,
    pub(crate) arrow_direction: String,
    #[serde(default = "default_arrow_orientation")]
    pub(crate) arrow_orientation: String,
    #[serde(default)]
    pub(crate) last_export_format: Option<String>,
}

impl Default for UiMenuState {
    fn default() -> Self {
        Self {
            show_toolbar: true,
            show_palette: false,
            show_mdc_panels: false,
            copy_size: "wysiwyg".to_string(),
            arrow_policy: "LOGICAL_SWITCHABLE".to_string(),
            arrow_direction: "LEFT_TO_RIGHT".to_string(),
            arrow_orientation: default_arrow_orientation(),
            last_export_format: None,
        }
    }
}

pub(crate) struct EditorWindowState {
    pub(crate) window_id: String,
    pub(crate) session: jsesh_rust::editor::EditorSession,
    pub(crate) header_properties: Vec<(String, String)>,
    pub(crate) embedded_signs: Arc<Mutex<jsesh_rust::embedded_signs::EmbeddedSigns>>,
    pub(crate) philology_is_sign: bool,
    pub(crate) dialect: jsesh_rust::MdcDialect,
    pub(crate) cached_areas: Vec<jsesh_rust::editor::Area>,
    pub(crate) cached_layout: Option<(jsesh_rust::render::view::MDCView, f64)>,
    pub(crate) cached_origin: f64,
    /// What the layout in `cached_layout` leaves for the next one, so that an
    /// edit only builds the views of the items it changed (see
    /// `jsesh_rust::lay_out_model_reusing`), with a key of what the views
    /// depend on besides the text and the style (the glyphs, the embedded
    /// signs).
    pub(crate) layout_reuse: Option<(jsesh_rust::render::layout::TopItemViewReuse, u64)>,
    /// The style `cached_layout` was laid out with, to draw another part of
    /// it when the editor scrolls.
    pub(crate) cached_style: Option<jsesh_rust::render::style::JSeshStyle>,
    /// The part of the text the editor shows, in pixels (`None` until the
    /// editor tells it).
    pub(crate) viewport: Option<jsesh_rust::render::view::Rect>,
    /// The part of the text the last SVG sent to the editor draws, in pixels
    /// (`None`: all of it).
    pub(crate) drawn_region: Option<jsesh_rust::render::view::Rect>,
    pub(crate) has_rendered: bool,
    pub(crate) cadrat_height: f64,
    pub(crate) show_kerning_marks: bool,
    pub(crate) show_tabs: bool,
    pub(crate) show_line_breaks: bool,
    pub(crate) show_zone_limits: bool,
    pub(crate) show_page_limits: bool,
    pub(crate) user_glyph_dir: Option<PathBuf>,
    pub(crate) font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    pub(crate) justified: bool,
    pub(crate) wrap_to_window_width: bool,
    pub(crate) viewport_width: f64,
    pub(crate) ui_menu_state: UiMenuState,
    pub(crate) last_found_index: Option<usize>,
    pub(crate) insertion_session: Option<jsesh_rust::editor::InsertionSessionState>,
    /// The text the document was read from (opened, typed in the MdC
    /// field, or last saved), which JSesh 7.11 would write again as it read
    /// it: the lines not edited since are saved from it.
    pub(crate) source_711: Option<jsesh_rust::mdc711::Source711>,
}

#[derive(Default)]
pub(crate) struct EditorManagerState(pub(crate) Mutex<HashMap<String, EditorWindowState>>);

pub(crate) fn shared_sign_database() -> Result<Arc<dyn SignDatabase>, String> {
    static DB: OnceLock<Arc<dyn SignDatabase>> = OnceLock::new();
    if let Some(db) = DB.get() {
        return Ok(Arc::clone(db));
    }
    let boxed = jsesh_rust::create_sign_database().map_err(|e| format!("{e:?}"))?;
    let arc: Arc<dyn SignDatabase> = Arc::from(boxed);
    let _ = DB.set(Arc::clone(&arc));
    Ok(Arc::clone(DB.get().unwrap_or(&arc)))
}

pub(crate) fn default_glyph_data_dir(app: Option<&tauri::AppHandle>) -> PathBuf {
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

pub(crate) fn normalize_optional_dir(dir: Option<String>) -> Option<PathBuf> {
    dir.map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

impl GlyphProviderCache {
    pub(crate) fn get_or_load(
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

    pub(crate) fn invalidate_all(&mut self) {
        self.providers.clear();
    }
}

pub(crate) fn legacy_glossary_path(home: &Path) -> PathBuf {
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
    pub(crate) fn persist(&self, glossary: &jsesh_rust::Glossary) -> Result<(), String> {
        std::fs::write(&self.path, glossary.to_tsv())
            .map_err(|error| format!("Unable to save glossary: {error}"))
    }
}

#[tauri::command]
pub(crate) fn get_glossary_entries(
    state: tauri::State<GlossaryState>,
) -> Result<Vec<jsesh_rust::GlossaryEntry>, String> {
    let glossary = state
        .glossary
        .lock()
        .map_err(|error| format!("Glossary lock error: {error}"))?;
    Ok(glossary.entries().to_vec())
}

#[tauri::command]
pub(crate) fn add_glossary_entry(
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
pub(crate) fn remove_glossary_entry(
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

pub(crate) fn resolve_user_glyph_dir(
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

pub(crate) fn resolve_font_preferences(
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

pub(crate) fn resolve_justified(
    justified: Option<bool>,
    editor_mgr: &EditorManagerState,
    window_label: &str,
) -> bool {
    if let Some(j) = justified {
        return j;
    }
    editor_mgr
        .0
        .lock()
        .ok()
        .and_then(|guard| guard.get(window_label).map(|w| w.justified))
        .unwrap_or(false)
}

pub(crate) fn resolve_philology_and_dialect(
    philology_is_sign: Option<bool>,
    dialect: Option<jsesh_rust::MdcDialect>,
    editor_mgr: &EditorManagerState,
    window_label: &str,
) -> (bool, jsesh_rust::MdcDialect) {
    let win_vals = editor_mgr
        .0
        .lock()
        .ok()
        .and_then(|guard| guard.get(window_label).map(|w| (w.philology_is_sign, w.dialect)));
    let resolved_phil = philology_is_sign
        .or_else(|| win_vals.map(|(p, _)| p))
        .unwrap_or(true);
    let resolved_dialect = dialect
        .or_else(|| win_vals.map(|(_, d)| d))
        .unwrap_or(jsesh_rust::MdcDialect::Other);
    (resolved_phil, resolved_dialect)
}

pub(crate) fn open_new_document_window(app: &tauri::AppHandle) -> Result<String, String> {
    let label = format!("main-{}", NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed));
    let builder = tauri::WebviewWindowBuilder::new(
        app,
        &label,
        tauri::WebviewUrl::App("index.html".into()),
    )
    .title("untitled - Rsesh")
    .inner_size(1100.0, 760.0)
    .resizable(true);
    builder.build().map_err(|e| e.to_string())?;
    Ok(label)
}

#[tauri::command]
pub(crate) fn open_new_window(app: tauri::AppHandle) -> Result<String, String> {
    open_new_document_window(&app)
}

#[tauri::command]
pub(crate) fn get_startup_file_command(state: tauri::State<StartupFileState>) -> Option<String> {
    state.0.lock().ok().and_then(|mut guard| guard.take())
}

#[tauri::command]
pub(crate) fn sync_recent_files_command(
    app: tauri::AppHandle,
    paths: Vec<String>,
) -> Result<(), String> {
    menu::sync_recent_files_menu(&app, paths)
}

pub(crate) fn validate_external_url(url: &str) -> Result<String, String> {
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
pub(crate) fn open_external_url_command(url: String) -> Result<(), String> {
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
    // Not `cmd /C start`: cmd would take a `&` of the URL as the start of
    // another command.
    let status = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", &validated])
        .status()
        .map_err(|e| format!("Failed to open URL: {e}"))?;
    if !status.success() {
        return Err("Failed to launch browser for URL".to_string());
    }
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UiLabelsPayload {
    pub(crate) requested_locale: String,
    pub(crate) resolved_locale: String,
    pub(crate) labels: std::collections::BTreeMap<String, String>,
}

pub(crate) fn build_ui_labels_payload(
    locale: Option<&str>,
    system_locale: Option<&str>,
) -> UiLabelsPayload {
    let effective = menu::resolve_effective_locale(locale, system_locale);
    let bundle = jsesh_rust::LabelsBundle::for_locale(&effective);
    UiLabelsPayload {
        requested_locale: bundle.requested_locale().to_string(),
        resolved_locale: bundle.resolved_locale().to_string(),
        labels: bundle.into_entries(),
    }
}

#[tauri::command]
pub(crate) fn get_ui_labels_command(
    locale: Option<String>,
    system_locale: Option<String>,
) -> UiLabelsPayload {
    build_ui_labels_payload(locale.as_deref(), system_locale.as_deref())
}

#[tauri::command]
pub(crate) fn set_ui_locale_command(
    app: tauri::AppHandle,
    editor_mgr: tauri::State<EditorManagerState>,
    locale: Option<String>,
    system_locale: Option<String>,
) -> Result<UiLabelsPayload, String> {
    use tauri::Emitter;

    let effective = menu::resolve_effective_locale(locale.as_deref(), system_locale.as_deref());
    let bundle = menu::rebuild_app_menu_for_locale(&app, &effective)?;

    let windows = app.webview_windows();
    let target_label = windows
        .values()
        .find(|w| w.is_focused().unwrap_or(false))
        .or_else(|| windows.get("main"))
        .or_else(|| windows.values().next())
        .map(|w| w.label().to_string());

    if let Ok(guard) = editor_mgr.0.lock() {
        let win_state = target_label
            .as_deref()
            .and_then(|label| guard.get(label))
            .or_else(|| guard.values().next());
        if let Some(win_state) = win_state {
            crate::editor_commands::sync_editor_menus(&app, win_state);
        }
    }

    let payload = UiLabelsPayload {
        requested_locale: bundle.requested_locale().to_string(),
        resolved_locale: bundle.resolved_locale().to_string(),
        labels: bundle.into_entries(),
    };
    let _ = app.emit("ui-locale-changed", &payload);
    Ok(payload)
}

#[tauri::command]
pub(crate) fn exit_application_command(app: tauri::AppHandle) {
    app.exit(0);
}
