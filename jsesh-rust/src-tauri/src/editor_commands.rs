use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::Manager;
use uuid::Uuid;

use jsesh_rust::{parse_mdc, SignDatabase};

use crate::menu;
use crate::state::{
    default_glyph_data_dir, normalize_optional_dir, EditorManagerState, EditorWindowState,
    GlossaryState, GlyphProviderCache, GlyphProviderState, SignDatabaseState, UiMenuState,
    EDITOR_MARGIN,
};

/// Parse an MDC string into a HieroglyphicText model.
#[tauri::command]
pub(crate) fn parse_mdc_command(mdc: String) -> Result<String, String> {
    let text = parse_mdc(&mdc);
    match text {
        Ok(model) => serde_json::to_string(&model).map_err(|e| e.to_string()),
        Err(e) => Err(format!("{:?}", e)),
    }
}

/// Create an empty document.
#[tauri::command]
pub(crate) fn create_empty_document_command() -> Result<String, String> {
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
#[tauri::command]
pub(crate) fn add_hieroglyph_command(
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
#[tauri::command]
pub(crate) fn remove_hieroglyph_command(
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

/// Undo the last change.
#[tauri::command]
pub(crate) fn undo_command(
    state: tauri::State<std::sync::Mutex<jsesh_rust::DocumentState>>,
) -> Result<String, String> {
    let mut doc_state = state.lock().map_err(|e| format!("Lock error: {}", e))?;

    match <jsesh_rust::DocumentState as jsesh_rust::DocumentOperations>::undo(&mut *doc_state) {
        Ok(_) => {
            let doc = doc_state.document().clone();
            serde_json::to_string(&doc).map_err(|e| e.to_string())
        }
        Err(e) => Err(format!("{:?}", e)),
    }
}

/// Redo the last undone change.
#[tauri::command]
pub(crate) fn redo_command(
    state: tauri::State<std::sync::Mutex<jsesh_rust::DocumentState>>,
) -> Result<String, String> {
    let mut doc_state = state.lock().map_err(|e| format!("Lock error: {}", e))?;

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
pub(crate) fn can_undo_command(
    state: tauri::State<std::sync::Mutex<jsesh_rust::DocumentState>>,
) -> Result<bool, String> {
    let doc_state = state.lock().map_err(|e| format!("Lock error: {}", e))?;
    Ok(<jsesh_rust::DocumentState as jsesh_rust::DocumentOperations>::can_undo(&*doc_state))
}

/// Check if redo is available.
#[tauri::command]
pub(crate) fn can_redo_command(
    state: tauri::State<std::sync::Mutex<jsesh_rust::DocumentState>>,
) -> Result<bool, String> {
    let doc_state = state.lock().map_err(|e| format!("Lock error: {}", e))?;
    Ok(<jsesh_rust::DocumentState as jsesh_rust::DocumentOperations>::can_redo(&*doc_state))
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HeaderSplitPayload {
    pub(crate) header: String,
    pub(crate) body: String,
    pub(crate) properties: Vec<(String, String)>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EditorSnapshot {
    pub(crate) state: jsesh_rust::editor::EditorState,
    pub(crate) layout_changed: bool,
    pub(crate) svg: Option<String>,
    /// Not sent to the editor, which does not use them (only the tests read
    /// them).
    #[serde(skip)]
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) areas: Vec<jsesh_rust::editor::Area>,
    pub(crate) caret_area: jsesh_rust::editor::Area,
    pub(crate) caret_boxes: Vec<jsesh_rust::editor::Area>,
    pub(crate) selection_boxes: Vec<jsesh_rust::editor::Area>,
    pub(crate) is_right_to_left: bool,
    pub(crate) is_vertical: bool,
    pub(crate) justified: bool,
    pub(crate) wrap_to_window_width: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EditorSetMdcResponse {
    pub(crate) parsed_ok: bool,
    pub(crate) had_parse_errors: bool,
    pub(crate) parse_errors: Vec<String>,
    pub(crate) header: String,
    pub(crate) snapshot: EditorSnapshot,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EditorKeyResponse {
    pub(crate) handled: bool,
    pub(crate) snapshot: Option<EditorSnapshot>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EditorCommandResponse {
    pub(crate) changed: bool,
    pub(crate) snapshot: EditorSnapshot,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EditorPasteResponse {
    pub(crate) applied: bool,
    pub(crate) changed: bool,
    pub(crate) message: String,
    pub(crate) header: String,
    pub(crate) embedded_signs: jsesh_rust::embedded_signs::EmbeddedSigns,
    pub(crate) snapshot: EditorSnapshot,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EditorMutateResponse {
    pub(crate) applied: bool,
    pub(crate) message: String,
    pub(crate) header: String,
    pub(crate) snapshot: EditorSnapshot,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EditorFindResponse {
    pub(crate) found: bool,
    pub(crate) item_index: Option<usize>,
    pub(crate) span: usize,
    pub(crate) message: String,
    pub(crate) snapshot: EditorSnapshot,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EditorPossibilitiesResponse {
    pub(crate) ready: bool,
    pub(crate) candidates: Vec<String>,
    pub(crate) selected_index: usize,
    pub(crate) snapshot: EditorSnapshot,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InsertionChoiceDto {
    pub(crate) mdc: String,
    pub(crate) direction: String,
    pub(crate) target: u8,
    pub(crate) scale_percent: i64,
    pub(crate) fits: bool,
    pub(crate) uses_dw: bool,
    pub(crate) uses_dh: bool,
    pub(crate) svg: String,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EditorInsertionResponse {
    pub(crate) mode: String,
    pub(crate) applied: bool,
    pub(crate) message: String,
    pub(crate) header: String,
    pub(crate) choices: Vec<InsertionChoiceDto>,
    pub(crate) selected_index: usize,
    pub(crate) dw: i32,
    pub(crate) dh: i32,
    pub(crate) snapshot: EditorSnapshot,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EditorSetOptionsPayload {
    pub(crate) header: Option<String>,
    pub(crate) clear_header: Option<bool>,
    pub(crate) text_direction: Option<String>,
    pub(crate) text_orientation: Option<String>,
    pub(crate) arrow_policy: Option<String>,
    pub(crate) arrow_direction: Option<String>,
    pub(crate) arrow_orientation: Option<String>,
    pub(crate) glyph_folder: Option<String>,
    pub(crate) font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    pub(crate) justified: Option<bool>,
    pub(crate) wrap_to_window_width: Option<bool>,
    pub(crate) viewport_width: Option<f64>,
}

pub(crate) fn normalize_glossary_key(key: &str) -> String {
    key.chars().filter(|c| *c != '-').collect()
}

pub(crate) fn build_possibility_provider(
    sign_db: Arc<dyn SignDatabase>,
    glossary: Option<Arc<Mutex<jsesh_rust::Glossary>>>,
    embedded_signs: Option<Arc<Mutex<jsesh_rust::embedded_signs::EmbeddedSigns>>>,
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
        let base_matches = if glossary_matches.is_empty() {
            db_matches
        } else {
            if !(db_matches.len() == 1 && db_matches[0] == code) {
                for candidate in db_matches {
                    if !glossary_matches.iter().any(|existing| existing == &candidate) {
                        glossary_matches.push(candidate);
                    }
                }
            }
            glossary_matches
        };
        if let Some(embedded_arc) = &embedded_signs {
            if let Ok(guard) = embedded_arc.lock() {
                return jsesh_rust::embedded_signs::extend_possibilities_with_embedded(
                    base_matches,
                    code,
                    &guard,
                );
            }
        }
        base_matches
    })
}

pub(crate) fn parse_text_direction(value: &str) -> Option<jsesh_rust::TextDirection> {
    match value.trim().to_ascii_uppercase().as_str() {
        "RIGHT_TO_LEFT" | "RTL" | "RIGHTTOLEFT" => Some(jsesh_rust::TextDirection::RightToLeft),
        "LEFT_TO_RIGHT" | "LTR" | "LEFTTORIGHT" => Some(jsesh_rust::TextDirection::LeftToRight),
        _ => None,
    }
}

pub(crate) fn parse_text_orientation(value: &str) -> Option<jsesh_rust::TextOrientation> {
    match value.trim().to_ascii_uppercase().as_str() {
        "VERTICAL" | "COLUMNS" => Some(jsesh_rust::TextOrientation::Vertical),
        "HORIZONTAL" | "LINES" => Some(jsesh_rust::TextOrientation::Horizontal),
        _ => None,
    }
}

pub(crate) fn parse_dialect_str(value: Option<&str>, has_header: bool) -> jsesh_rust::MdcDialect {
    match value.map(|s| s.trim().to_ascii_uppercase()).as_deref() {
        Some("TKSESH" | "HIE") => jsesh_rust::MdcDialect::Tksesh,
        Some("WINGLYPH") => jsesh_rust::MdcDialect::Winglyph,
        Some("MACSCRIBE") => jsesh_rust::MdcDialect::Macscribe,
        Some("JSESH1") => jsesh_rust::MdcDialect::Jsesh1,
        Some("JSESH") => jsesh_rust::MdcDialect::Jsesh,
        Some("OTHER") => jsesh_rust::MdcDialect::Other,
        _ => {
            if has_header {
                jsesh_rust::MdcDialect::Jsesh1
            } else {
                jsesh_rust::MdcDialect::Jsesh
            }
        }
    }
}

pub(crate) fn header_string_from_properties(props: &[(String, String)]) -> String {
    if props.is_empty() {
        String::new()
    } else {
        jsesh_rust::write_jsesh_header(props)
    }
}

pub(crate) fn sync_header_sign_id_property(win_state: &mut EditorWindowState) {
    let had_key = win_state
        .header_properties
        .iter()
        .any(|(k, _)| k == jsesh_rust::SIGN_ID_MAX_KEY);
    if !win_state.session.sign_ids().is_numbered() {
        if had_key {
            win_state
                .header_properties
                .retain(|(k, _)| k != jsesh_rust::SIGN_ID_MAX_KEY);
        }
        return;
    }
    win_state
        .header_properties
        .retain(|(k, _)| k != jsesh_rust::SIGN_ID_MAX_KEY);
    win_state.header_properties.push((
        jsesh_rust::SIGN_ID_MAX_KEY.to_string(),
        win_state.session.sign_ids().max_id().to_string(),
    ));
}

pub(crate) fn extract_max_sign_id_from_properties(props: &[(String, String)]) -> Option<i32> {
    props
        .iter()
        .find(|(k, _)| k == jsesh_rust::SIGN_ID_MAX_KEY)
        .and_then(|(_, v)| v.trim().parse::<i32>().ok())
        .filter(|&n| n >= 0)
}

pub(crate) fn rewrite_header_embedded_signs(
    props: &mut Vec<(String, String)>,
    embedded: &jsesh_rust::embedded_signs::EmbeddedSigns,
) {
    props.retain(|(k, _)| {
        k != "JSesh_max_embedded_sign_id" && !k.starts_with("JSesh_embedded_sign_")
    });
    if !embedded.signs.is_empty() || embedded.max_id > 0 {
        props.extend(jsesh_rust::embedded_signs::embedded_signs_to_map(embedded));
    }
}

pub(crate) fn sync_header_embedded_signs(win_state: &mut EditorWindowState) {
    let parsed = jsesh_rust::embedded_signs::embedded_signs_from_map(&win_state.header_properties);
    if let Ok(mut guard) = win_state.embedded_signs.lock() {
        *guard = parsed;
    }
}

pub(crate) fn apply_header_properties(win_state: &mut EditorWindowState, header_raw: &str) {
    let (props, _) = jsesh_rust::parse_jsesh_header(header_raw);
    win_state.header_properties = props.clone();
    sync_header_embedded_signs(win_state);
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

pub(crate) fn ensure_editor_window<'a>(
    windows: &'a mut HashMap<String, EditorWindowState>,
    window_id: &str,
    sign_db: Arc<dyn SignDatabase>,
    glossary: Option<Arc<Mutex<jsesh_rust::Glossary>>>,
) -> &'a mut EditorWindowState {
    windows.entry(window_id.to_string()).or_insert_with(|| {
        let embedded_signs = Arc::new(Mutex::new(
            jsesh_rust::embedded_signs::EmbeddedSigns::default(),
        ));
        let mut session = jsesh_rust::editor::EditorSession::new();
        session.set_possibilities(build_possibility_provider(
            sign_db,
            glossary,
            Some(Arc::clone(&embedded_signs)),
        ));
        EditorWindowState {
            window_id: window_id.to_string(),
            session,
            header_properties: Vec::new(),
            embedded_signs,
            philology_is_sign: true,
            dialect: jsesh_rust::MdcDialect::Jsesh,
            cached_areas: Vec::new(),
            cached_layout: None,
            cached_origin: EDITOR_MARGIN,
            layout_reuse: None,
            cached_style: None,
            viewport: None,
            drawn_region: None,
            has_rendered: false,
            cadrat_height: 45.0,
            show_kerning_marks: false,
            show_tabs: false,
            show_line_breaks: false,
            show_zone_limits: false,
            show_page_limits: false,
            user_glyph_dir: None,
            font_preferences: None,
            justified: false,
            wrap_to_window_width: false,
            viewport_width: 0.0,
            ui_menu_state: UiMenuState::default(),
            last_found_index: None,
            insertion_session: None,
            source_711: None,
        }
    })
}

pub(crate) fn sync_editor_menus(app: &tauri::AppHandle, win_state: &EditorWindowState) {
    let state = win_state.session.state();
    menu::sync_export_again_menu(app, win_state.ui_menu_state.last_export_format.as_deref());
    menu::sync_undo_redo_menu(app, state.can_undo, state.can_redo);
    menu::sync_edit_selection_menu(
        app,
        state.selection > 0,
        state.selection > 0 || !state.mdc.trim().is_empty(),
    );
    menu::sync_copy_size_menu(app, &win_state.ui_menu_state.copy_size);
    menu::sync_view_panels_menu(
        app,
        win_state.ui_menu_state.show_toolbar,
        win_state.ui_menu_state.show_palette,
        win_state.ui_menu_state.show_mdc_panels,
    );
    menu::sync_show_marks_menu(
        app,
        win_state.show_kerning_marks,
        win_state.show_tabs,
        win_state.show_line_breaks,
        win_state.show_zone_limits,
        win_state.show_page_limits,
    );
    menu::sync_arrows_menu(
        app,
        &win_state.ui_menu_state.arrow_policy,
        &win_state.ui_menu_state.arrow_direction,
        &win_state.ui_menu_state.arrow_orientation,
    );
    menu::sync_input_mode_menu(app, state.input_mode);
    menu::sync_selection_zone_menu(app, state.in_zone, state.selection > 0);
    menu::sync_inner_cursor_menu(app, state.inner_cursor);
    menu::sync_wrap_width_menu(app, win_state.wrap_to_window_width);
    menu::sync_line_alignment_menu(app, state.line_alignment);
    menu::sync_justify_menu(app, win_state.justified);
    menu::sync_fill_tab_cell_menu(app, state.cartouche_fill);
    menu::sync_document_format_menu(
        app,
        win_state.session.is_vertical(),
        win_state.session.is_right_to_left(),
    );
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UiMenuSyncPayload {
    pub(crate) show_toolbar: bool,
    pub(crate) show_palette: bool,
    pub(crate) show_mdc_panels: bool,
    pub(crate) show_kerning_marks: bool,
    pub(crate) show_tabs: bool,
    pub(crate) show_line_breaks: bool,
    pub(crate) show_zone_limits: bool,
    pub(crate) show_page_limits: bool,
    pub(crate) copy_size: String,
    pub(crate) arrow_policy: String,
    pub(crate) arrow_direction: String,
    #[serde(default = "crate::state::default_arrow_orientation")]
    pub(crate) arrow_orientation: String,
    #[serde(default)]
    pub(crate) last_export_format: Option<String>,
}

pub(crate) fn sync_ui_menus_helper(win_state: &mut EditorWindowState, payload: UiMenuSyncPayload) {
    win_state.show_kerning_marks = payload.show_kerning_marks;
    win_state.show_tabs = payload.show_tabs;
    win_state.show_line_breaks = payload.show_line_breaks;
    win_state.show_zone_limits = payload.show_zone_limits;
    win_state.show_page_limits = payload.show_page_limits;
    win_state.ui_menu_state = UiMenuState {
        show_toolbar: payload.show_toolbar,
        show_palette: payload.show_palette,
        show_mdc_panels: payload.show_mdc_panels,
        copy_size: payload.copy_size,
        arrow_policy: payload.arrow_policy,
        arrow_direction: payload.arrow_direction,
        arrow_orientation: payload.arrow_orientation,
        last_export_format: payload.last_export_format,
    };
}

#[tauri::command]
pub(crate) fn sync_ui_menus_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    sign_db_state: tauri::State<SignDatabaseState>,
    payload: UiMenuSyncPayload,
) -> Result<(), String> {
    let glossary = app
        .try_state::<GlossaryState>()
        .map(|g| Arc::clone(&g.glossary));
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
    sync_ui_menus_helper(win_state, payload);
    sync_editor_menus(&app, win_state);
    Ok(())
}

pub(crate) fn build_window_render_style(
    win_state: &EditorWindowState,
) -> jsesh_rust::render::style::JSeshStyle {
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
    let opts = win_state.session.options();
    if let Some(dir) = opts.text_direction {
        style.options.text_direction = dir;
    }
    if let Some(orient) = opts.text_orientation {
        style.options.text_orientation = orient;
    }
    style.options.justified = win_state.justified;
    style
}

pub(crate) fn build_editor_snapshot(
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

        let mut style = build_window_render_style(win_state);
        if !style.geometry.page.is_defined() {
            style.geometry.left_margin = EDITOR_MARGIN;
            style.geometry.top_margin = EDITOR_MARGIN;
        }
        let scale = win_state.cadrat_height / style.geometry.standard_sign_height;
        if win_state.wrap_to_window_width
            && !style.geometry.page.is_defined()
            && style.options.text_orientation == jsesh_rust::TextOrientation::Horizontal
            && win_state.viewport_width > 0.0
            && scale > 0.0
        {
            let wrap_width = (win_state.viewport_width / scale).floor();
            if wrap_width > 0.0 {
                style.geometry.wrap_width = wrap_width;
                style.options.ignore_line_alignment = true;
            }
        }
        // Reuse the views of the items the edit left unchanged, unless the
        // glyphs or the embedded signs changed (a change of style is
        // checked by the layout itself).
        let reuse_key = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            (Arc::as_ptr(&provider) as usize).hash(&mut hasher);
            win_state.header_properties.hash(&mut hasher);
            hasher.finish()
        };
        let previous = match (win_state.cached_layout.take(), win_state.layout_reuse.take()) {
            (Some((view, _)), Some((reuse, key))) if key == reuse_key => Some((view, reuse)),
            _ => None,
        };
        let (laid_out, reuse) = jsesh_rust::lay_out_model_reusing(
            win_state.session.text(),
            style,
            &overlay,
            &jsesh_rust::render::text::InstalledTextMeasurer,
            previous,
        )?;
        win_state.cached_areas = jsesh_rust::editor::item_areas_for_text(
            win_state.session.text(),
            &laid_out,
            win_state.cadrat_height,
        );
        let std_h = laid_out.style.geometry.standard_sign_height;
        win_state.cached_origin = EDITOR_MARGIN * (win_state.cadrat_height / std_h);
        win_state.layout_reuse = Some((reuse, reuse_key));
        win_state.cached_style = Some(laid_out.style);
        win_state.cached_layout = Some((laid_out.view, std_h));
        win_state.has_rendered = true;
        Some(draw_editor_svg(win_state, &overlay)?)
    } else {
        None
    };

    let state = win_state.session.state();
    let flow = jsesh_rust::editor::TextFlow {
        vertical: win_state.session.is_vertical(),
        right_to_left: win_state.session.is_right_to_left(),
    };
    let (caret_area, caret_boxes, selection_boxes) = match &win_state.cached_layout {
        Some((view, std_h)) => {
            let caret_boxes = jsesh_rust::editor::caret_boxes_for_path_with_view(
                win_state.session.text(),
                &state.caret_path,
                view,
                *std_h,
                flow,
                win_state.cadrat_height,
                win_state.cached_origin,
            );
            let caret_area = caret_boxes.last().copied().unwrap_or_else(|| {
                jsesh_rust::editor::caret_area_for_path_with_view(
                    win_state.session.text(),
                    &state.caret_path,
                    view,
                    *std_h,
                    flow,
                    win_state.cadrat_height,
                    win_state.cached_origin,
                )
            });
            let selection_boxes = jsesh_rust::editor::selection_boxes_for_view(
                &win_state.session,
                view,
                *std_h,
                win_state.cadrat_height,
            );
            (caret_area, caret_boxes, selection_boxes)
        }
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
            (
                caret_area,
                vec![caret_area],
                win_state.cached_areas[start..end].to_vec(),
            )
        }
    };

    Ok(EditorSnapshot {
        state,
        layout_changed: need_layout,
        svg,
        areas: win_state.cached_areas.clone(),
        caret_area,
        caret_boxes,
        selection_boxes,
        is_right_to_left: flow.right_to_left,
        is_vertical: flow.vertical,
        justified: win_state.justified,
        wrap_to_window_width: win_state.wrap_to_window_width,
    })
}

/// How far around what the editor shows the SVG draws the text, in
/// viewports: the user can scroll this far before the editor asks for
/// another part of the text.
const DRAWN_MARGIN_IN_VIEWPORTS: f64 = 1.0;

/// Draws the cached layout of the window as the SVG of the editor: only the
/// part around what the editor shows when it has told it (a large text has
/// tens of thousands of signs), all of it otherwise. Records what was drawn
/// in `drawn_region`.
fn draw_editor_svg(
    win_state: &mut EditorWindowState,
    glyphs: &dyn jsesh_rust::GlyphProvider,
) -> Result<String, String> {
    let (Some((view, std_h)), Some(style)) = (&win_state.cached_layout, &win_state.cached_style)
    else {
        return Err("The text has not been laid out".to_string());
    };
    let scale = win_state.cadrat_height / std_h;
    let drawn = win_state
        .viewport
        .filter(|v| v.width > 0.0 && v.height > 0.0 && scale > 0.0)
        .map(|v| {
            let mx = v.width * DRAWN_MARGIN_IN_VIEWPORTS;
            let my = v.height * DRAWN_MARGIN_IN_VIEWPORTS;
            jsesh_rust::render::view::Rect::new(
                v.x - mx,
                v.y - my,
                v.width + 2.0 * mx,
                v.height + 2.0 * my,
            )
        });
    let svg = jsesh_rust::draw_view_to_svg(
        view,
        style,
        glyphs,
        &jsesh_rust::render::text::InstalledTextMeasurer,
        &jsesh_rust::RenderOptions {
            cadrat_height: Some(win_state.cadrat_height),
            id_prefix: Some(format!("jsesh-editor-{}", win_state.window_id)),
            show_kerning_marks: win_state.show_kerning_marks,
            show_tabs: win_state.show_tabs,
            show_line_breaks: win_state.show_line_breaks,
            show_zone_limits: win_state.show_zone_limits,
            show_page_limits: win_state.show_page_limits,
            visible_region: drawn.map(|r| {
                jsesh_rust::render::view::Rect::new(
                    r.x / scale,
                    r.y / scale,
                    r.width / scale,
                    r.height / scale,
                )
            }),
            ..jsesh_rust::RenderOptions::default()
        },
    )?;
    win_state.drawn_region = drawn;
    Ok(svg)
}

/// Whether `inner` lies within `outer`.
fn rect_contains(outer: &jsesh_rust::render::view::Rect, inner: &jsesh_rust::render::view::Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.width <= outer.x + outer.width
        && inner.y + inner.height <= outer.y + outer.height
}

/// Tells the editor's window which part of the text the editor shows (its
/// scroll position and size, in pixels). Returns the SVG of the text around
/// it when the last one sent does not draw all of that part, `None`
/// otherwise.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn editor_set_viewport(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<Option<String>, String> {
    if ![x, y, width, height].iter().all(|v| v.is_finite()) {
        return Ok(None);
    }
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
    set_editor_viewport(
        win_state,
        jsesh_rust::render::view::Rect::new(x, y, width, height),
        &glyphs_state.0,
        data_dir,
    )
}

/// Records which part of the text the editor shows (see
/// [editor_set_viewport]) and returns the SVG of the text around it when the
/// last one sent does not draw all of it.
pub(crate) fn set_editor_viewport(
    win_state: &mut EditorWindowState,
    viewport: jsesh_rust::render::view::Rect,
    glyph_cache: &Mutex<GlyphProviderCache>,
    data_dir: PathBuf,
) -> Result<Option<String>, String> {
    win_state.viewport = Some(viewport);
    let Some(drawn) = win_state.drawn_region else {
        // Everything is drawn, or nothing yet.
        return Ok(None);
    };
    if win_state.cached_layout.is_none() || rect_contains(&drawn, &viewport) {
        return Ok(None);
    }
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
    draw_editor_svg(win_state, &overlay).map(Some)
}

#[tauri::command]
pub(crate) fn strip_jsesh_header_command(text: String) -> HeaderSplitPayload {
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
pub(crate) fn editor_set_mdc(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
    mdc: String,
    undoable: Option<bool>,
    header: Option<String>,
    clear_header: Option<bool>,
    dialect: Option<String>,
    philology_is_sign: Option<bool>,
    recover_on_error: Option<bool>,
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
    win_state.insertion_session = None;
    let undo = undoable.unwrap_or(false);
    let has_doc_metadata = header.is_some()
        || clear_header == Some(true)
        || dialect.is_some()
        || philology_is_sign.is_some()
        || recover_on_error.is_some();

    let (parsed_ok, had_parse_errors, parse_errors) = if has_doc_metadata {
        let pending_header = match &header {
            Some(h) => Some(h.as_str()),
            None if clear_header == Some(true) => Some(""),
            None => None,
        };
        let next_props = match pending_header {
            Some(h) => jsesh_rust::parse_jsesh_header(h).0,
            None => win_state.header_properties.clone(),
        };
        let resolved_dialect = parse_dialect_str(dialect.as_deref(), !next_props.is_empty());
        let resolved_phil =
            philology_is_sign.unwrap_or_else(|| resolved_dialect.philology_as_signs());
        let max_from_header = extract_max_sign_id_from_properties(&next_props);
        let outcome = win_state.session.set_document_mdc(
            &mdc,
            resolved_dialect,
            resolved_phil,
            max_from_header,
            recover_on_error.unwrap_or(false),
            undo,
        );
        if outcome.applied {
            if let Some(h) = pending_header {
                apply_header_properties(win_state, h);
            }
            win_state.dialect = resolved_dialect;
            win_state.philology_is_sign = outcome.philology_is_sign;
            win_state.source_711 = Some(jsesh_rust::mdc711::Source711 {
                body: mdc.clone(),
                properties: next_props.clone(),
                dialect: resolved_dialect,
                philology_as_signs: outcome.philology_is_sign,
            });
            sync_header_sign_id_property(win_state);
        }
        (
            outcome.applied && !outcome.had_parse_errors,
            outcome.had_parse_errors,
            outcome.parse_errors,
        )
    } else {
        let ok = win_state.session.set_mdc(&mdc, undo);
        if !ok {
            win_state
                .session
                .set_error(Some("Invalid MdC syntax".to_string()));
            (
                false,
                true,
                vec!["Invalid MdC syntax".to_string()],
            )
        } else {
            sync_header_sign_id_property(win_state);
            (true, false, Vec::new())
        }
    };
    win_state.last_found_index = None;
    sync_editor_menus(&app, win_state);
    let header_out = header_string_from_properties(&win_state.header_properties);
    let snapshot = build_editor_snapshot(win_state, true, &glyphs_state.0, data_dir)?;
    Ok(EditorSetMdcResponse {
        parsed_ok,
        had_parse_errors,
        parse_errors,
        header: header_out,
        snapshot,
    })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn editor_set_options(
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
        sync_header_sign_id_property(win_state);
        layout_needed = true;
    } else if options.clear_header == Some(true) {
        apply_header_properties(win_state, "");
        sync_header_sign_id_property(win_state);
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
    if options.arrow_policy.is_some()
        || options.arrow_direction.is_some()
        || options.arrow_orientation.is_some()
    {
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
            let orientation = match options
                .arrow_orientation
                .as_deref()
                .unwrap_or("HORIZONTAL")
                .trim()
                .to_ascii_uppercase()
                .as_str()
            {
                "VERTICAL" | "COLUMNS" => jsesh_rust::editor::ArrowOrientation::Vertical,
                _ => jsesh_rust::editor::ArrowOrientation::Horizontal,
            };
            win_state.session.arrow_policy = jsesh_rust::editor::ArrowKeyPolicy::logical(
                dir,
                orientation,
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
    if let Some(j) = options.justified {
        if j != win_state.justified {
            win_state.justified = j;
            layout_needed = true;
        }
    }
    if let Some(w) = options.wrap_to_window_width {
        if w != win_state.wrap_to_window_width {
            win_state.wrap_to_window_width = w;
            layout_needed = true;
        }
    }
    if let Some(vw) = options.viewport_width {
        let valid_vw = if vw.is_finite() && vw > 0.0 { vw } else { 0.0 };
        if (valid_vw - win_state.viewport_width).abs() > 0.5 {
            win_state.viewport_width = valid_vw;
            if win_state.wrap_to_window_width {
                layout_needed = true;
            }
        }
    }
    sync_editor_menus(&app, win_state);
    build_editor_snapshot(win_state, layout_needed, &glyphs_state.0, data_dir)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn editor_render(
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
    viewport_width: Option<f64>,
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
    if let Some(vw) = viewport_width {
        if vw.is_finite() && vw > 0.0 {
            win_state.viewport_width = vw;
        }
    }
    sync_editor_menus(&app, win_state);
    build_editor_snapshot(win_state, true, &glyphs_state.0, data_dir)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn editor_handle_key(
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
    win_state.insertion_session = None;
    let (handled, change) = win_state.session.handle_key(&key_input);
    let snapshot = match change {
        Some(ch) => {
            sync_header_sign_id_property(win_state);
            sync_editor_menus(&app, win_state);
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

fn resolve_caret_path_at_point(win_state: &EditorWindowState, x: f64, y: f64) -> Vec<usize> {
    let flow = jsesh_rust::editor::TextFlow {
        vertical: win_state.session.is_vertical(),
        right_to_left: win_state.session.is_right_to_left(),
    };
    match &win_state.cached_layout {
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
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn editor_mouse_down(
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
    win_state.insertion_session = None;
    let path = resolve_caret_path_at_point(win_state, x, y);
    let ch = win_state.session.move_caret_path(path, extend);
    sync_editor_menus(&app, win_state);
    build_editor_snapshot(win_state, ch.layout, &glyphs_state.0, data_dir)
}

pub(crate) fn prepare_context_menu_helper(
    win_state: &mut EditorWindowState,
    x: f64,
    y: f64,
    glyph_cache: &Mutex<GlyphProviderCache>,
    data_dir: PathBuf,
) -> Result<EditorSnapshot, String> {
    win_state.insertion_session = None;
    let hit_selection = match &win_state.cached_layout {
        Some((view, std_h)) => jsesh_rust::editor::point_in_selection_for_view(
            &win_state.session,
            view,
            *std_h,
            win_state.cadrat_height,
            x,
            y,
        ),
        None => {
            let state = win_state.session.state();
            let end = state.selection_end.min(win_state.cached_areas.len());
            let start = state.selection_start.min(end);
            jsesh_rust::editor::point_in_areas(&win_state.cached_areas[start..end], x, y)
        }
    };
    let layout_changed = if hit_selection {
        false
    } else {
        let path = resolve_caret_path_at_point(win_state, x, y);
        win_state.session.move_caret_path(path, false).layout
    };
    build_editor_snapshot(win_state, layout_changed, glyph_cache, data_dir)
}

#[tauri::command]
pub(crate) fn editor_context_menu(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
    x: f64,
    y: f64,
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
    let snapshot = prepare_context_menu_helper(win_state, x, y, &glyphs_state.0, data_dir)?;
    sync_editor_menus(&app, win_state);
    Ok(snapshot)
}

pub(crate) fn apply_editor_command_helper(
    win_state: &mut EditorWindowState,
    command: &str,
    arg: Option<&str>,
) -> Result<(bool, bool), String> {
    win_state.insertion_session = None;
    let mut changed = true;
    let layout = match command {
        "insertSign" => win_state
            .session
            .insert_sign(arg.unwrap_or_default())
            .layout,
        "insertMdc" => {
            let layout = win_state
                .session
                .insert_mdc(arg.unwrap_or_default())
                .layout;
            changed = layout;
            layout
        }
        "insertPlainText" => {
            let layout = win_state
                .session
                .insert_plain_text(arg.unwrap_or_default())
                .layout;
            changed = layout;
            layout
        }
        "group" => win_state.session.group(arg.unwrap_or(":")).layout,
        "cartouche" => win_state.session.cartouche().layout,
        "toggleRed" => win_state.session.toggle_red().layout,
        "insertNewLine" => win_state.session.insert_new_line().layout,
        "insertPageBreak" => win_state.session.insert_page_break().layout,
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
        "setLineAlignment" => {
            let align = match arg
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
            changed = win_state.session.set_line_alignment(align);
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
        "selectCurrentLine" => win_state.session.select_current_line().layout,
        "selectCurrentPage" => win_state.session.select_current_page().layout,
        "selectCurrentTextPage" => win_state.session.select_current_text_page().layout,
        "escape" => win_state.session.escape().layout,
        "setInputMode" => {
            let mode_str = arg.unwrap_or("HIEROGLYPHS");
            let mode = jsesh_rust::editor::InputMode::from_str_lossy(mode_str)
                .ok_or_else(|| format!("Unknown input mode: {mode_str}"))?;
            win_state.session.set_input_mode(mode).layout
        }
        "insertNextLineNumber" => win_state.session.insert_next_line_number().layout,
        "setInnerCursor" => {
            let enabled = arg
                .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "on"))
                .unwrap_or(false);
            win_state.session.set_inner_cursor(enabled).layout
        }
        "toggleInnerCursor" => {
            let next = !win_state.session.inner_cursor();
            win_state.session.set_inner_cursor(next).layout
        }
        "setJustified" => {
            let enabled = arg
                .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "on"))
                .unwrap_or(false);
            changed = enabled != win_state.justified;
            win_state.justified = enabled;
            changed
        }
        "toggleJustified" => {
            win_state.justified = !win_state.justified;
            true
        }
        "setWrapToWindowWidth" => {
            let enabled = arg
                .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "on"))
                .unwrap_or(false);
            changed = enabled != win_state.wrap_to_window_width;
            win_state.wrap_to_window_width = enabled;
            changed
        }
        "toggleWrapToWindowWidth" => {
            win_state.wrap_to_window_width = !win_state.wrap_to_window_width;
            true
        }
        other => return Err(format!("Unknown editor command: {other}")),
    };
    sync_header_sign_id_property(win_state);
    Ok((changed, layout))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn editor_command(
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
    let (changed, layout) = apply_editor_command_helper(win_state, &command, arg.as_deref())?;
    sync_editor_menus(&app, win_state);
    let snapshot = build_editor_snapshot(win_state, layout, &glyphs_state.0, data_dir)?;
    Ok(EditorCommandResponse { changed, snapshot })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn editor_mutate(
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
    win_state.insertion_session = None;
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
            "applySignShadingMask" => {
                let mask = arg.as_ref().and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                jsesh_rust::editor::apply_sign_shading_mask(s, mask)
            }
            "shadeZone" => {
                let shade = arg.as_ref().and_then(|v| v.as_bool()).unwrap_or(true);
                jsesh_rust::editor::shade_zone(s, shade)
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
            "setCartoucheFill" => {
                let fill = arg.as_ref().and_then(|v| v.as_bool()).unwrap_or(true);
                jsesh_rust::editor::set_cartouche_fill_at_caret(s, fill)
            }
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
                        v.as_str()
                            .unwrap_or("before")
                            .trim()
                            .to_ascii_lowercase()
                            .as_str(),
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
    if outcome.applied {
        sync_header_sign_id_property(win_state);
    }
    sync_editor_menus(&app, win_state);
    let header_out = header_string_from_properties(&win_state.header_properties);
    let snapshot = build_editor_snapshot(win_state, outcome.applied, &glyphs_state.0, data_dir)?;
    Ok(EditorMutateResponse {
        applied: outcome.applied,
        message: outcome.message,
        header: header_out,
        snapshot,
    })
}

#[tauri::command]
pub(crate) fn editor_get_current_zone(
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
pub(crate) fn editor_get_selected_mdc(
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
pub(crate) fn editor_get_target_group_mdc(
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

pub(crate) fn parse_group_for_visual_editor_with_win_state(
    win_state: Option<&EditorWindowState>,
    provider: &dyn jsesh_rust::GlyphProvider,
    mdc: &str,
) -> Result<Vec<jsesh_rust::editor::GroupEditorSign>, String> {
    let (header_props, style, philology_is_sign, dialect) = match win_state {
        Some(win) => (
            win.header_properties.as_slice(),
            build_window_render_style(win),
            win.philology_is_sign,
            win.dialect,
        ),
        None => (
            &[][..],
            jsesh_rust::render::style::JSeshStyle::default(),
            true,
            jsesh_rust::MdcDialect::Other,
        ),
    };
    let embedded = jsesh_rust::embedded_signs::embedded_signs_from_map(header_props);
    let embedded_opt = (!embedded.signs.is_empty()).then_some(&embedded);
    let overlay =
        jsesh_rust::render::glyph_drawer::EmbeddedGlyphOverlay::new(provider, embedded_opt);
    jsesh_rust::editor::parse_group_for_visual_editor_with_options(
        mdc,
        &overlay,
        style,
        philology_is_sign,
        dialect,
    )
}

#[tauri::command]
pub(crate) fn parse_group_for_visual_editor_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    glyphs_state: tauri::State<GlyphProviderState>,
    editor_mgr: tauri::State<EditorManagerState>,
    mdc: String,
) -> Result<Vec<jsesh_rust::editor::GroupEditorSign>, String> {
    let data_dir = default_glyph_data_dir(Some(&app));
    let guard = editor_mgr
        .0
        .lock()
        .map_err(|e| format!("Editor lock error: {e}"))?;
    let win_opt = guard.get(window.label());
    let user_dir = win_opt.and_then(|w| w.user_glyph_dir.clone());
    let provider = {
        let mut g = glyphs_state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        g.get_or_load(data_dir, user_dir)?
    };
    parse_group_for_visual_editor_with_win_state(win_opt, &*provider, &mdc)
}

#[tauri::command]
pub(crate) fn serialize_group_from_visual_editor_command(
    signs: Vec<jsesh_rust::editor::GroupEditorSign>,
) -> String {
    jsesh_rust::editor::serialize_group_from_visual_editor(&signs)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn editor_find_in_document(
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
    sync_editor_menus(&app, win_state);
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
pub(crate) fn editor_reset_find(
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

pub(crate) fn prepare_possibilities_helper(
    win_state: &mut EditorWindowState,
    glyph_cache: &Mutex<GlyphProviderCache>,
    data_dir: PathBuf,
) -> Result<EditorPossibilitiesResponse, String> {
    win_state.insertion_session = None;
    match win_state.session.prepare_choice_of_possibility() {
        Some((candidates, selected_index, layout_changed)) => {
            sync_header_sign_id_property(win_state);
            let snapshot = build_editor_snapshot(win_state, layout_changed, glyph_cache, data_dir)?;
            Ok(EditorPossibilitiesResponse {
                ready: true,
                candidates,
                selected_index,
                snapshot,
            })
        }
        None => {
            let snapshot = build_editor_snapshot(win_state, false, glyph_cache, data_dir)?;
            Ok(EditorPossibilitiesResponse {
                ready: false,
                candidates: Vec::new(),
                selected_index: 0,
                snapshot,
            })
        }
    }
}

#[tauri::command]
pub(crate) fn editor_prepare_possibilities(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
) -> Result<EditorPossibilitiesResponse, String> {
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
    let res = prepare_possibilities_helper(win_state, &glyphs_state.0, data_dir)?;
    sync_editor_menus(&app, win_state);
    Ok(res)
}

#[tauri::command]
pub(crate) fn editor_select_possibility(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
    index: usize,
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
    let changed = win_state.session.select_possibility(index);
    if changed {
        sync_header_sign_id_property(win_state);
    }
    sync_editor_menus(&app, win_state);
    build_editor_snapshot(win_state, changed, &glyphs_state.0, data_dir)
}

fn load_overlay_provider(
    glyph_cache: &Mutex<GlyphProviderCache>,
    data_dir: &PathBuf,
    user_dir: Option<PathBuf>,
) -> Result<Arc<jsesh_rust::FileGlyphProvider>, String> {
    let mut guard = glyph_cache
        .lock()
        .map_err(|e| format!("Glyph provider lock error: {e}"))?;
    guard.get_or_load(data_dir.clone(), user_dir)
}

fn build_insertion_choice_dtos(
    ins_state: &jsesh_rust::editor::InsertionSessionState,
    provider: &dyn jsesh_rust::GlyphProvider,
    header_properties: &[(String, String)],
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
) -> Vec<InsertionChoiceDto> {
    let embedded = jsesh_rust::embedded_signs::embedded_signs_from_map(header_properties);
    let embedded_opt = (!embedded.signs.is_empty()).then_some(&embedded);
    let overlay =
        jsesh_rust::render::glyph_drawer::EmbeddedGlyphOverlay::new(provider, embedded_opt);
    ins_state
        .choices
        .iter()
        .map(|choice| {
            let model = jsesh_rust::HieroglyphicText {
                top_items: vec![jsesh_rust::TopItem::Insert(choice.insert.clone())],
                ..Default::default()
            };
            let mdc = jsesh_rust::writer::to_mdc_top_item(&model.top_items[0]);
            let svg = jsesh_rust::render_hieroglyphic_text_to_svg(
                &model,
                &jsesh_rust::RenderOptions {
                    glyphs: Some(&overlay),
                    cadrat_height: Some(32.0),
                    background: false,
                    font_preferences: font_preferences.clone(),
                    ..jsesh_rust::RenderOptions::default()
                },
            )
            .unwrap_or_default();
            InsertionChoiceDto {
                mdc,
                direction: choice.insert.direction.code().to_string(),
                target: choice.insert.target,
                scale_percent: (choice.scale * 100.0).round() as i64,
                fits: choice.fits,
                uses_dw: choice.insert.direction.uses_dw(),
                uses_dh: choice.insert.direction.uses_dh(),
                svg,
            }
        })
        .collect()
}

fn build_insertion_popup_response(
    win_state: &mut EditorWindowState,
    mode: &str,
    applied: bool,
    message: String,
    layout_changed: bool,
    provider: &dyn jsesh_rust::GlyphProvider,
    glyph_cache: &Mutex<GlyphProviderCache>,
    data_dir: PathBuf,
) -> Result<EditorInsertionResponse, String> {
    let (choices, selected_index, dw, dh) = match &win_state.insertion_session {
        Some(ins_state) => (
            build_insertion_choice_dtos(
                ins_state,
                provider,
                &win_state.header_properties,
                win_state.font_preferences.clone(),
            ),
            ins_state.selected_index,
            ins_state.dw,
            ins_state.dh,
        ),
        None => (Vec::new(), 0, 0, 0),
    };
    let header = header_string_from_properties(&win_state.header_properties);
    let snapshot = build_editor_snapshot(win_state, layout_changed, glyph_cache, data_dir)?;
    Ok(EditorInsertionResponse {
        mode: mode.to_string(),
        applied,
        message,
        header,
        choices,
        selected_index,
        dw,
        dh,
        snapshot,
    })
}

pub(crate) fn prepare_or_group_insertion_helper(
    win_state: &mut EditorWindowState,
    glyph_cache: &Mutex<GlyphProviderCache>,
    data_dir: PathBuf,
) -> Result<EditorInsertionResponse, String> {
    let provider = load_overlay_provider(glyph_cache, &data_dir, win_state.user_glyph_dir.clone())?;
    let embedded =
        jsesh_rust::embedded_signs::embedded_signs_from_map(&win_state.header_properties);
    let embedded_opt = (!embedded.signs.is_empty()).then_some(&embedded);
    let overlay =
        jsesh_rust::render::glyph_drawer::EmbeddedGlyphOverlay::new(&*provider, embedded_opt);

    if jsesh_rust::editor::has_insertion_before_caret(&win_state.session) {
        if let Some(ins_state) =
            jsesh_rust::editor::prepare_choice_of_insertion_with_glyphs(&win_state.session, &overlay)
        {
            win_state.insertion_session = Some(ins_state);
            return build_insertion_popup_response(
                win_state,
                "popup",
                false,
                "Choose insertion layout".to_string(),
                false,
                &*provider,
                glyph_cache,
                data_dir,
            );
        }
        win_state.insertion_session = None;
        return build_insertion_popup_response(
            win_state,
            "noop",
            false,
            "No insertion alternatives available".to_string(),
            false,
            &*provider,
            glyph_cache,
            data_dir,
        );
    }

    win_state.insertion_session = None;
    let outcome =
        jsesh_rust::editor::group_as_insertion_with_glyphs(&mut win_state.session, &overlay);
    if outcome.applied {
        sync_header_sign_id_property(win_state);
    }
    let mode = if outcome.applied { "grouped" } else { "noop" };
    build_insertion_popup_response(
        win_state,
        mode,
        outcome.applied,
        outcome.message,
        outcome.applied,
        &*provider,
        glyph_cache,
        data_dir,
    )
}

#[tauri::command]
pub(crate) fn editor_prepare_or_group_insertion(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
) -> Result<EditorInsertionResponse, String> {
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
    let res = prepare_or_group_insertion_helper(win_state, &glyphs_state.0, data_dir)?;
    sync_editor_menus(&app, win_state);
    Ok(res)
}

pub(crate) fn select_insertion_helper(
    win_state: &mut EditorWindowState,
    index: usize,
    glyph_cache: &Mutex<GlyphProviderCache>,
    data_dir: PathBuf,
) -> Result<EditorInsertionResponse, String> {
    let provider = load_overlay_provider(glyph_cache, &data_dir, win_state.user_glyph_dir.clone())?;
    let mut changed = false;
    if let Some(mut ins_state) = win_state.insertion_session.take() {
        changed =
            jsesh_rust::editor::select_insertion(&mut ins_state, &mut win_state.session, index);
        win_state.insertion_session = Some(ins_state);
        if changed {
            sync_header_sign_id_property(win_state);
        }
    }
    build_insertion_popup_response(
        win_state,
        "popup",
        changed,
        if changed {
            "Updated insertion layout".to_string()
        } else {
            String::new()
        },
        changed,
        &*provider,
        glyph_cache,
        data_dir,
    )
}

#[tauri::command]
pub(crate) fn editor_select_insertion(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
    index: usize,
) -> Result<EditorInsertionResponse, String> {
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
    let res = select_insertion_helper(win_state, index, &glyphs_state.0, data_dir)?;
    sync_editor_menus(&app, win_state);
    Ok(res)
}

pub(crate) fn select_insertion_direction_helper(
    win_state: &mut EditorWindowState,
    direction: &str,
    glyph_cache: &Mutex<GlyphProviderCache>,
    data_dir: PathBuf,
) -> Result<EditorInsertionResponse, String> {
    let dir = jsesh_rust::shared_vocabulary::InsertionDirection::from_code(direction.trim())
        .ok_or_else(|| format!("Unknown insertion direction: {direction}"))?;
    let provider = load_overlay_provider(glyph_cache, &data_dir, win_state.user_glyph_dir.clone())?;
    let mut changed = false;
    if let Some(mut ins_state) = win_state.insertion_session.take() {
        changed = jsesh_rust::editor::select_insertion_direction(
            &mut ins_state,
            &mut win_state.session,
            dir,
        );
        win_state.insertion_session = Some(ins_state);
        if changed {
            sync_header_sign_id_property(win_state);
        }
    }
    build_insertion_popup_response(
        win_state,
        "popup",
        changed,
        if changed {
            format!("Insertion direction: {}", dir.code())
        } else {
            String::new()
        },
        changed,
        &*provider,
        glyph_cache,
        data_dir,
    )
}

#[tauri::command]
pub(crate) fn editor_select_insertion_direction(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
    direction: String,
) -> Result<EditorInsertionResponse, String> {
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
    let res =
        select_insertion_direction_helper(win_state, &direction, &glyphs_state.0, data_dir)?;
    sync_editor_menus(&app, win_state);
    Ok(res)
}

pub(crate) fn change_insertion_enlargement_helper(
    win_state: &mut EditorWindowState,
    delta_dw: i32,
    delta_dh: i32,
    glyph_cache: &Mutex<GlyphProviderCache>,
    data_dir: PathBuf,
) -> Result<EditorInsertionResponse, String> {
    let provider = load_overlay_provider(glyph_cache, &data_dir, win_state.user_glyph_dir.clone())?;
    let embedded =
        jsesh_rust::embedded_signs::embedded_signs_from_map(&win_state.header_properties);
    let embedded_opt = (!embedded.signs.is_empty()).then_some(&embedded);
    let overlay =
        jsesh_rust::render::glyph_drawer::EmbeddedGlyphOverlay::new(&*provider, embedded_opt);
    let mut changed = false;
    if let Some(mut ins_state) = win_state.insertion_session.take() {
        changed = jsesh_rust::editor::change_insertion_enlargement_with_glyphs(
            &mut ins_state,
            &mut win_state.session,
            delta_dw,
            delta_dh,
            &overlay,
        );
        win_state.insertion_session = Some(ins_state);
        if changed {
            sync_header_sign_id_property(win_state);
        }
    }
    build_insertion_popup_response(
        win_state,
        "popup",
        changed,
        if changed {
            "Updated insertion enlargement".to_string()
        } else {
            String::new()
        },
        changed,
        &*provider,
        glyph_cache,
        data_dir,
    )
}

#[tauri::command]
pub(crate) fn editor_change_insertion_enlargement(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
    delta_dw: i32,
    delta_dh: i32,
) -> Result<EditorInsertionResponse, String> {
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
    let res = change_insertion_enlargement_helper(
        win_state,
        delta_dw,
        delta_dh,
        &glyphs_state.0,
        data_dir,
    )?;
    sync_editor_menus(&app, win_state);
    Ok(res)
}

pub(crate) fn cancel_insertion_helper(
    win_state: &mut EditorWindowState,
    glyph_cache: &Mutex<GlyphProviderCache>,
    data_dir: PathBuf,
) -> Result<EditorSnapshot, String> {
    let mut changed = false;
    if let Some(mut ins_state) = win_state.insertion_session.take() {
        changed =
            jsesh_rust::editor::cancel_choice_of_insertion(&mut ins_state, &mut win_state.session);
        if changed {
            sync_header_sign_id_property(win_state);
        }
    }
    build_editor_snapshot(win_state, changed, glyph_cache, data_dir)
}

#[tauri::command]
pub(crate) fn editor_cancel_insertion(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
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
    let res = cancel_insertion_helper(win_state, &glyphs_state.0, data_dir)?;
    sync_editor_menus(&app, win_state);
    Ok(res)
}

fn paste_fragment_helper(
    win_state: &mut EditorWindowState,
    fragment: &jsesh_rust::embedded_signs::JSeshFragment,
    status_label: &str,
) -> Result<(bool, bool, String), String> {
    let mut embedded =
        jsesh_rust::embedded_signs::embedded_signs_from_map(&win_state.header_properties);
    let (items, plan) = fragment.adapt_to(&embedded)?;
    if items.is_empty() {
        return Ok((false, false, "Clipboard is empty".to_string()));
    }
    let (applied, ch) = win_state.session.insert_items(&items);
    if !applied {
        return Ok((false, ch.layout, "Selection could not be pasted here".to_string()));
    }
    if !plan.added.is_empty() {
        plan.commit(&mut embedded)?;
        rewrite_header_embedded_signs(&mut win_state.header_properties, &embedded);
        sync_header_embedded_signs(win_state);
    }
    sync_header_sign_id_property(win_state);
    Ok((true, ch.layout, status_label.to_string()))
}

fn paste_mdc_with_optional_header(
    win_state: &mut EditorWindowState,
    raw_mdc: &str,
    status_label: &str,
) -> Result<(bool, bool, String), String> {
    let (props, body) = jsesh_rust::parse_jsesh_header(raw_mdc);
    let incoming_embedded = jsesh_rust::embedded_signs::embedded_signs_from_map(&props);
    if !incoming_embedded.signs.is_empty() {
        if jsesh_rust::parse_mdc_structural_with_options(
            body,
            jsesh_rust::MdcDialect::Other,
            win_state.philology_is_sign,
        )
        .is_ok()
        {
            let fragment = jsesh_rust::embedded_signs::JSeshFragment {
                mdc: body.to_string(),
                philology_is_sign: win_state.philology_is_sign,
                signs: incoming_embedded.signs,
            };
            return paste_fragment_helper(win_state, &fragment, status_label);
        }
    }
    let source = if !props.is_empty() { body } else { raw_mdc };
    if source.trim().is_empty() {
        return Ok((false, false, "Clipboard is empty".to_string()));
    }
    let ch = win_state.session.insert_mdc(source);
    sync_header_sign_id_property(win_state);
    Ok((
        ch.layout,
        ch.layout,
        if ch.layout {
            status_label.to_string()
        } else {
            "Clipboard text could not be pasted".to_string()
        },
    ))
}

pub(crate) fn paste_from_clipboard_helper(
    win_state: &mut EditorWindowState,
    force_plain_text: bool,
    payload: &crate::export_commands::ClipboardReadPayload,
) -> Result<(bool, bool, String), String> {
    win_state.insertion_session = None;
    if force_plain_text || win_state.session.input_mode() != jsesh_rust::editor::InputMode::Hieroglyphs {
        let Some(txt) = payload.text.as_deref().filter(|s| !s.is_empty()) else {
            return Ok((false, false, "Clipboard has no plain text".to_string()));
        };
        let ch = win_state.session.insert_plain_text(txt);
        sync_header_sign_id_property(win_state);
        return Ok((
            ch.layout,
            ch.layout,
            if ch.layout {
                "Pasted plain text".to_string()
            } else {
                "Nothing pasted".to_string()
            },
        ));
    }

    if let Some(fragment_b64) = payload.fragment_b64.as_deref() {
        if let Some(bytes) = jsesh_rust::base64::decode(fragment_b64) {
            if let Ok(fragment) =
                serde_json::from_slice::<jsesh_rust::embedded_signs::JSeshFragment>(&bytes)
            {
                return paste_fragment_helper(win_state, &fragment, "Pasted JSesh selection");
            }
        }
    }

    if let Some(rtf_b64) = payload.rtf_b64.as_deref() {
        if let Some(bytes) = jsesh_rust::base64::decode(rtf_b64) {
            if let Ok(mdc) = jsesh_rust::import_mdc_from_rtf_bytes(&bytes) {
                if !mdc.trim().is_empty() {
                    return paste_mdc_with_optional_header(win_state, &mdc, "Pasted from RTF");
                }
            }
        }
    }

    if let Some(pdf_b64) = payload.pdf_b64.as_deref() {
        if let Some(bytes) = jsesh_rust::base64::decode(pdf_b64) {
            if let Ok(mdc) = jsesh_rust::import_mdc_from_pdf_bytes(&bytes) {
                if !mdc.trim().is_empty() {
                    return paste_mdc_with_optional_header(win_state, &mdc, "Pasted from PDF");
                }
            }
        }
    }

    if let Some(txt) = payload.text.as_deref().filter(|s| !s.trim().is_empty()) {
        return paste_mdc_with_optional_header(win_state, txt, "Pasted MdC");
    }

    Ok((false, false, "Clipboard is empty".to_string()))
}

#[tauri::command]
pub(crate) fn editor_paste_from_clipboard(
    app: tauri::AppHandle,
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    glyphs_state: tauri::State<GlyphProviderState>,
    sign_db_state: tauri::State<SignDatabaseState>,
    force_plain_text: Option<bool>,
    fallback_text: Option<String>,
) -> Result<EditorPasteResponse, String> {
    let mut payload = crate::export_commands::read_clipboard_from_os().unwrap_or_default();
    if payload.text.as_deref().is_none_or(str::is_empty) {
        if let Some(fallback) = fallback_text.filter(|s| !s.is_empty()) {
            payload.text = Some(fallback);
        }
    }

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
    let (applied, layout_changed, message) =
        paste_from_clipboard_helper(win_state, force_plain_text.unwrap_or(false), &payload)?;
    sync_header_sign_id_property(win_state);
    sync_editor_menus(&app, win_state);
    let header = header_string_from_properties(&win_state.header_properties);
    let embedded_signs =
        jsesh_rust::embedded_signs::embedded_signs_from_map(&win_state.header_properties);
    let snapshot = build_editor_snapshot(win_state, layout_changed, &glyphs_state.0, data_dir)?;
    Ok(EditorPasteResponse {
        applied,
        changed: layout_changed,
        message,
        header,
        embedded_signs,
        snapshot,
    })
}
