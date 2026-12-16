use std::sync::Mutex;
use tauri::menu::{
    CheckMenuItem, CheckMenuItemBuilder, Menu, MenuBuilder, MenuItem, MenuItemBuilder,
    PredefinedMenuItem, Submenu, SubmenuBuilder,
};
use tauri::{Manager, Wry};

pub struct UndoRedoMenuItems {
    pub undo: MenuItem<Wry>,
    pub redo: MenuItem<Wry>,
}

pub struct EditSelectionMenuItems {
    pub cut: MenuItem<Wry>,
    pub copy: MenuItem<Wry>,
}

pub struct CopySizeMenuItems {
    pub small: CheckMenuItem<Wry>,
    pub large: CheckMenuItem<Wry>,
    pub wysiwyg: CheckMenuItem<Wry>,
}

pub struct ViewPanelsMenuItems {
    pub toolbar: CheckMenuItem<Wry>,
    pub palette: CheckMenuItem<Wry>,
    pub mdc_bar: CheckMenuItem<Wry>,
}

pub struct ShowMarksMenuItems {
    pub kerning_marks: CheckMenuItem<Wry>,
    pub tabs: CheckMenuItem<Wry>,
    pub line_breaks: CheckMenuItem<Wry>,
    pub zone_limits: CheckMenuItem<Wry>,
    pub page_limits: CheckMenuItem<Wry>,
}

pub struct ArrowsMenuItems {
    pub horizontal_ltr: CheckMenuItem<Wry>,
    pub horizontal_rtl: CheckMenuItem<Wry>,
    pub vertical_ltr: CheckMenuItem<Wry>,
    pub vertical_rtl: CheckMenuItem<Wry>,
}

pub struct InputModeMenuItems {
    pub hieroglyphs: CheckMenuItem<Wry>,
    pub latin: CheckMenuItem<Wry>,
    pub italic: CheckMenuItem<Wry>,
    pub bold: CheckMenuItem<Wry>,
    pub transliteration: CheckMenuItem<Wry>,
    pub uppercase_transliteration: CheckMenuItem<Wry>,
    pub line_number: CheckMenuItem<Wry>,
}

pub struct SelectionZoneMenuItems {
    pub edit_zone: MenuItem<Wry>,
    pub unwrap_zone: MenuItem<Wry>,
    pub select_current_zone: MenuItem<Wry>,
    pub move_to_parent_zone: MenuItem<Wry>,
    pub add_to_glossary: MenuItem<Wry>,
}

pub struct LineAlignmentMenuItems {
    pub start: CheckMenuItem<Wry>,
    pub center: CheckMenuItem<Wry>,
    pub end: CheckMenuItem<Wry>,
    pub justify: CheckMenuItem<Wry>,
}

pub struct DocumentFormatMenuItems {
    pub horizontal: CheckMenuItem<Wry>,
    pub vertical: CheckMenuItem<Wry>,
    pub ltr: CheckMenuItem<Wry>,
    pub rtl: CheckMenuItem<Wry>,
}

pub struct AppMenuState {
    pub current_locale: Mutex<String>,
    pub open_recent: Mutex<Option<Submenu<Wry>>>,
    pub recent_paths: Mutex<Vec<String>>,
    pub export_again_item: Mutex<Option<MenuItem<Wry>>>,
    pub undo_redo_items: Mutex<Option<UndoRedoMenuItems>>,
    pub edit_selection_items: Mutex<Option<EditSelectionMenuItems>>,
    pub copy_size_items: Mutex<Option<CopySizeMenuItems>>,
    pub view_panels_items: Mutex<Option<ViewPanelsMenuItems>>,
    pub show_marks_items: Mutex<Option<ShowMarksMenuItems>>,
    pub arrows_items: Mutex<Option<ArrowsMenuItems>>,
    pub input_mode_items: Mutex<Option<InputModeMenuItems>>,
    pub selection_zone_items: Mutex<Option<SelectionZoneMenuItems>>,
    pub inner_cursor_item: Mutex<Option<CheckMenuItem<Wry>>>,
    pub wrap_width_item: Mutex<Option<CheckMenuItem<Wry>>>,
    pub line_alignment_items: Mutex<Option<LineAlignmentMenuItems>>,
    pub justify_item: Mutex<Option<CheckMenuItem<Wry>>>,
    pub fill_tab_cell_item: Mutex<Option<CheckMenuItem<Wry>>>,
    pub document_format_items: Mutex<Option<DocumentFormatMenuItems>>,
}

impl Default for AppMenuState {
    fn default() -> Self {
        Self {
            current_locale: Mutex::new(String::new()),
            open_recent: Mutex::new(None),
            recent_paths: Mutex::new(Vec::new()),
            export_again_item: Mutex::new(None),
            undo_redo_items: Mutex::new(None),
            edit_selection_items: Mutex::new(None),
            copy_size_items: Mutex::new(None),
            view_panels_items: Mutex::new(None),
            show_marks_items: Mutex::new(None),
            arrows_items: Mutex::new(None),
            input_mode_items: Mutex::new(None),
            selection_zone_items: Mutex::new(None),
            inner_cursor_item: Mutex::new(None),
            wrap_width_item: Mutex::new(None),
            line_alignment_items: Mutex::new(None),
            justify_item: Mutex::new(None),
            fill_tab_cell_item: Mutex::new(None),
            document_format_items: Mutex::new(None),
        }
    }
}

pub fn resolve_effective_locale(requested: Option<&str>, system_locale: Option<&str>) -> String {
    if let Some(loc) = requested.map(str::trim).filter(|s| !s.is_empty()) {
        return loc.to_string();
    }
    if let Some(sys) = system_locale.map(str::trim).filter(|s| !s.is_empty()) {
        return sys.to_string();
    }
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            let trimmed = val.trim();
            if !trimmed.is_empty() && trimmed != "C" && trimmed != "POSIX" {
                return trimmed.to_string();
            }
        }
    }
    "en".to_string()
}

fn current_menu_labels(app: &tauri::AppHandle) -> jsesh_rust::LabelsBundle {
    let locale = app
        .try_state::<AppMenuState>()
        .and_then(|s| s.current_locale.lock().ok().map(|g| g.clone()))
        .unwrap_or_default();
    let effective = resolve_effective_locale(Some(&locale), None);
    jsesh_rust::LabelsBundle::for_locale(&effective)
}

pub fn resolve_copy_size_flags(copy_size: &str) -> (bool, bool, bool) {
    match copy_size.trim().to_ascii_lowercase().as_str() {
        "small" => (true, false, false),
        "large" => (false, true, false),
        _ => (false, false, true),
    }
}

pub fn resolve_arrow_flags(
    policy: &str,
    direction: &str,
    orientation: &str,
) -> (bool, (bool, bool, bool, bool)) {
    if !policy.trim().eq_ignore_ascii_case("LOGICAL_SWITCHABLE") {
        return (false, (false, false, false, false));
    }
    let is_rtl = direction.trim().eq_ignore_ascii_case("RIGHT_TO_LEFT");
    let is_vertical = orientation.trim().eq_ignore_ascii_case("VERTICAL");
    let checks = match (is_vertical, is_rtl) {
        (false, false) => (true, false, false, false),
        (false, true) => (false, true, false, false),
        (true, false) => (false, false, true, false),
        (true, true) => (false, false, false, true),
    };
    (true, checks)
}

pub fn format_export_again_label(
    bundle: &jsesh_rust::LabelsBundle,
    last_export_format: Option<&str>,
) -> String {
    match last_export_format.map(str::trim).filter(|s| !s.is_empty()) {
        Some(fmt) => bundle.format_or("file.exportAgain.format.text", "Export Again as {0}", &[fmt]),
        None => bundle.get_or("file.exportAgain.text", "Export Again").to_string(),
    }
}

pub fn sync_export_again_menu(app: &tauri::AppHandle, last_export_format: Option<&str>) {
    let Some(state) = app.try_state::<AppMenuState>() else {
        return;
    };
    let labels = current_menu_labels(app);
    let text = format_export_again_label(&labels, last_export_format);
    if let Ok(guard) = state.export_again_item.lock() {
        if let Some(item) = guard.as_ref() {
            let _ = item.set_text(text);
        }
    };
}

pub fn sync_undo_redo_menu(app: &tauri::AppHandle, can_undo: bool, can_redo: bool) {
    let Some(state) = app.try_state::<AppMenuState>() else {
        return;
    };
    if let Ok(guard) = state.undo_redo_items.lock() {
        if let Some(items) = guard.as_ref() {
            let _ = items.undo.set_enabled(can_undo);
            let _ = items.redo.set_enabled(can_redo);
        }
    };
}

pub fn sync_edit_selection_menu(app: &tauri::AppHandle, can_cut: bool, can_copy: bool) {
    let Some(state) = app.try_state::<AppMenuState>() else {
        return;
    };
    if let Ok(guard) = state.edit_selection_items.lock() {
        if let Some(items) = guard.as_ref() {
            let _ = items.cut.set_enabled(can_cut);
            let _ = items.copy.set_enabled(can_copy);
        }
    };
}

pub fn sync_copy_size_menu(app: &tauri::AppHandle, copy_size: &str) {
    let Some(state) = app.try_state::<AppMenuState>() else {
        return;
    };
    let (small, large, wysiwyg) = resolve_copy_size_flags(copy_size);
    if let Ok(guard) = state.copy_size_items.lock() {
        if let Some(items) = guard.as_ref() {
            let _ = items.small.set_checked(small);
            let _ = items.large.set_checked(large);
            let _ = items.wysiwyg.set_checked(wysiwyg);
        }
    };
}

pub fn sync_view_panels_menu(
    app: &tauri::AppHandle,
    toolbar: bool,
    palette: bool,
    mdc_bar: bool,
) {
    let Some(state) = app.try_state::<AppMenuState>() else {
        return;
    };
    if let Ok(guard) = state.view_panels_items.lock() {
        if let Some(items) = guard.as_ref() {
            let _ = items.toolbar.set_checked(toolbar);
            let _ = items.palette.set_checked(palette);
            let _ = items.mdc_bar.set_checked(mdc_bar);
        }
    };
}

pub fn sync_show_marks_menu(
    app: &tauri::AppHandle,
    kerning_marks: bool,
    tabs: bool,
    line_breaks: bool,
    zone_limits: bool,
    page_limits: bool,
) {
    let Some(state) = app.try_state::<AppMenuState>() else {
        return;
    };
    if let Ok(guard) = state.show_marks_items.lock() {
        if let Some(items) = guard.as_ref() {
            let _ = items.kerning_marks.set_checked(kerning_marks);
            let _ = items.tabs.set_checked(tabs);
            let _ = items.line_breaks.set_checked(line_breaks);
            let _ = items.zone_limits.set_checked(zone_limits);
            let _ = items.page_limits.set_checked(page_limits);
        }
    };
}

pub fn sync_arrows_menu(
    app: &tauri::AppHandle,
    policy: &str,
    direction: &str,
    orientation: &str,
) {
    let Some(state) = app.try_state::<AppMenuState>() else {
        return;
    };
    let (enabled, (h_ltr, h_rtl, v_ltr, v_rtl)) =
        resolve_arrow_flags(policy, direction, orientation);
    if let Ok(guard) = state.arrows_items.lock() {
        if let Some(items) = guard.as_ref() {
            let _ = items.horizontal_ltr.set_enabled(enabled);
            let _ = items.horizontal_rtl.set_enabled(enabled);
            let _ = items.vertical_ltr.set_enabled(enabled);
            let _ = items.vertical_rtl.set_enabled(enabled);
            let _ = items.horizontal_ltr.set_checked(h_ltr);
            let _ = items.horizontal_rtl.set_checked(h_rtl);
            let _ = items.vertical_ltr.set_checked(v_ltr);
            let _ = items.vertical_rtl.set_checked(v_rtl);
        }
    };
}

pub fn sync_input_mode_menu(app: &tauri::AppHandle, mode: jsesh_rust::editor::InputMode) {
    use jsesh_rust::editor::InputMode;
    let Some(state) = app.try_state::<AppMenuState>() else {
        return;
    };
    if let Ok(guard) = state.input_mode_items.lock() {
        if let Some(items) = guard.as_ref() {
            let _ = items.hieroglyphs.set_checked(mode == InputMode::Hieroglyphs);
            let _ = items.latin.set_checked(mode == InputMode::Latin);
            let _ = items.italic.set_checked(mode == InputMode::Italic);
            let _ = items.bold.set_checked(mode == InputMode::Bold);
            let _ = items
                .transliteration
                .set_checked(mode == InputMode::Transliteration);
            let _ = items
                .uppercase_transliteration
                .set_checked(mode == InputMode::UppercaseTransliteration);
            let _ = items.line_number.set_checked(mode == InputMode::LineNumber);
        }
    };
}

pub fn sync_selection_zone_menu(app: &tauri::AppHandle, in_zone: bool, has_selection: bool) {
    let Some(state) = app.try_state::<AppMenuState>() else {
        return;
    };
    if let Ok(guard) = state.selection_zone_items.lock() {
        if let Some(items) = guard.as_ref() {
            let _ = items.edit_zone.set_enabled(in_zone);
            let _ = items.unwrap_zone.set_enabled(in_zone);
            let _ = items.select_current_zone.set_enabled(in_zone);
            let _ = items.move_to_parent_zone.set_enabled(in_zone);
            let _ = items.add_to_glossary.set_enabled(has_selection);
        }
    };
}

pub fn sync_document_format_menu(
    app: &tauri::AppHandle,
    is_vertical: bool,
    is_right_to_left: bool,
) {
    let Some(state) = app.try_state::<AppMenuState>() else {
        return;
    };
    if let Ok(guard) = state.document_format_items.lock() {
        if let Some(items) = guard.as_ref() {
            let _ = items.horizontal.set_checked(!is_vertical);
            let _ = items.vertical.set_checked(is_vertical);
            let _ = items.ltr.set_checked(!is_right_to_left);
            let _ = items.rtl.set_checked(is_right_to_left);
        }
    };
}

pub fn sync_inner_cursor_menu(app: &tauri::AppHandle, checked: bool) {
    let Some(state) = app.try_state::<AppMenuState>() else {
        return;
    };
    if let Ok(guard) = state.inner_cursor_item.lock() {
        if let Some(item) = guard.as_ref() {
            let _ = item.set_checked(checked);
        }
    };
}

pub fn sync_wrap_width_menu(app: &tauri::AppHandle, checked: bool) {
    let Some(state) = app.try_state::<AppMenuState>() else {
        return;
    };
    if let Ok(guard) = state.wrap_width_item.lock() {
        if let Some(item) = guard.as_ref() {
            let _ = item.set_checked(checked);
        }
    };
}

pub fn sync_justify_menu(app: &tauri::AppHandle, checked: bool) {
    let Some(state) = app.try_state::<AppMenuState>() else {
        return;
    };
    if let Ok(guard) = state.justify_item.lock() {
        if let Some(item) = guard.as_ref() {
            let _ = item.set_checked(checked);
        }
    };
}

pub fn sync_fill_tab_cell_menu(
    app: &tauri::AppHandle,
    fill_state: jsesh_rust::editor::CartoucheFillState,
) {
    let Some(state) = app.try_state::<AppMenuState>() else {
        return;
    };
    if let Ok(guard) = state.fill_tab_cell_item.lock() {
        if let Some(item) = guard.as_ref() {
            let enabled = fill_state != jsesh_rust::editor::CartoucheFillState::None;
            let checked = fill_state == jsesh_rust::editor::CartoucheFillState::On;
            let _ = item.set_enabled(enabled);
            let _ = item.set_checked(checked);
        }
    };
}

pub fn sync_line_alignment_menu(
    app: &tauri::AppHandle,
    alignment: Option<jsesh_rust::LineAlignment>,
) {
    let Some(state) = app.try_state::<AppMenuState>() else {
        return;
    };
    if let Ok(guard) = state.line_alignment_items.lock() {
        if let Some(items) = guard.as_ref() {
            let _ = items
                .start
                .set_checked(alignment == Some(jsesh_rust::LineAlignment::Start));
            let _ = items
                .center
                .set_checked(alignment == Some(jsesh_rust::LineAlignment::Center));
            let _ = items
                .end
                .set_checked(alignment == Some(jsesh_rust::LineAlignment::End));
            let _ = items
                .justify
                .set_checked(alignment == Some(jsesh_rust::LineAlignment::Justify));
        }
    };
}

fn format_recent_label(path: &str) -> String {
    let p = std::path::Path::new(path);
    let name = p
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(path);
    let parent = p
        .parent()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty());
    match parent {
        Some(dir) => {
            let short_dir: String = if dir.chars().count() > 42 {
                let tail: String = dir
                    .chars()
                    .rev()
                    .take(39)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                format!("…{tail}")
            } else {
                dir.to_string()
            };
            format!("{name} ({short_dir})")
        }
        None => name.to_string(),
    }
}

pub fn sync_recent_files_menu(app: &tauri::AppHandle, paths: Vec<String>) -> Result<(), String> {
    let Some(state) = app.try_state::<AppMenuState>() else {
        return Ok(());
    };
    let submenu = {
        let guard = state
            .open_recent
            .lock()
            .map_err(|e| format!("Menu lock error: {e}"))?;
        guard.clone()
    };
    let Some(submenu) = submenu else {
        return Ok(());
    };

    let limited: Vec<String> = paths.into_iter().take(10).collect();
    {
        let mut guard = state
            .recent_paths
            .lock()
            .map_err(|e| format!("Recent paths lock error: {e}"))?;
        *guard = limited.clone();
    }

    while let Ok(items) = submenu.items() {
        if items.is_empty() {
            break;
        }
        if submenu.remove_at(0).is_err() {
            break;
        }
    }

    let labels = current_menu_labels(app);
    if limited.is_empty() {
        let empty_item = MenuItemBuilder::with_id(
            "file.open_recent_empty",
            labels.get_or("chrome.file.noRecentFiles", "No Recent Files"),
        )
        .enabled(false)
        .build(app)
        .map_err(|e| e.to_string())?;
        submenu.append(&empty_item).map_err(|e| e.to_string())?;
    } else {
        for (idx, path) in limited.iter().enumerate() {
            let item = MenuItemBuilder::with_id(
                format!("file.open_recent_{idx}"),
                format_recent_label(path),
            )
            .build(app)
            .map_err(|e| e.to_string())?;
            submenu.append(&item).map_err(|e| e.to_string())?;
        }
        let sep = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;
        let clear = MenuItemBuilder::with_id(
            "file.clear_recent",
            labels.get_or("chrome.file.clearRecentFiles", "Clear Recent Files"),
        )
        .build(app)
        .map_err(|e| e.to_string())?;
        submenu.append(&sep).map_err(|e| e.to_string())?;
        submenu.append(&clear).map_err(|e| e.to_string())?;
    }

    Ok(())
}

pub fn resolve_recent_file_path(app: &tauri::AppHandle, id: &str) -> Option<String> {
    let idx: usize = id.strip_prefix("file.open_recent_")?.parse().ok()?;
    let state = app.try_state::<AppMenuState>()?;
    let guard = state.recent_paths.lock().ok()?;
    guard.get(idx).cloned()
}

fn menu_lbl<'a>(bundle: &'a jsesh_rust::LabelsBundle, key: &str, fallback: &'a str) -> &'a str {
    bundle.get_or(key, fallback)
}

fn menu_lbl_no_colon(bundle: &jsesh_rust::LabelsBundle, key: &str, fallback: &str) -> String {
    bundle
        .get_or(key, fallback)
        .trim_end_matches([':', ' '])
        .to_string()
}

pub fn build_app_menu(app: &tauri::AppHandle) -> tauri::Result<Menu<Wry>> {
    let bundle = current_menu_labels(app);
    build_app_menu_for_locale(app, &bundle)
}

pub fn rebuild_app_menu_for_locale(
    app: &tauri::AppHandle,
    locale: &str,
) -> Result<jsesh_rust::LabelsBundle, String> {
    let bundle = jsesh_rust::LabelsBundle::for_locale(locale);
    let recent_paths = if let Some(state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = state.current_locale.lock() {
            *guard = bundle.resolved_locale().to_string();
        }
        state
            .recent_paths
            .lock()
            .ok()
            .map(|g| g.clone())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let menu = build_app_menu_for_locale(app, &bundle).map_err(|e| e.to_string())?;
    app.set_menu(menu).map_err(|e| e.to_string())?;
    sync_recent_files_menu(app, recent_paths)?;
    Ok(bundle)
}

pub fn build_app_menu_for_locale(
    app: &tauri::AppHandle,
    bundle: &jsesh_rust::LabelsBundle,
) -> tauri::Result<Menu<Wry>> {
    let t = |key: &str, fallback: &'static str| menu_lbl(bundle, key, fallback);

    let open_recent = SubmenuBuilder::new(app, t("chrome.file.openRecent", "Open Recent"))
        .item(
            &MenuItemBuilder::with_id(
                "file.open_recent_empty",
                t("chrome.file.noRecentFiles", "No Recent Files"),
            )
            .enabled(false)
            .build(app)?,
        )
        .build()?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.open_recent.lock() {
            *guard = Some(open_recent.clone());
        }
    }

    let text_library_menu = SubmenuBuilder::new(app, t("file.textLibraryMenu.text", "Text Library"))
        .item(&MenuItemBuilder::with_id("file.browse_corpus", t("file.textLibrary.text", "Browse Corpus…")).build(app)?)
        .item(&MenuItemBuilder::with_id("file.export_text_library", t("file.exportTextLibrary.text", "Export Text Library…")).build(app)?)
        .build()?;

    let export_again_item = MenuItemBuilder::with_id(
        "file.export_again",
        t("file.exportAgain.text", "Export Again"),
    )
    .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.export_again_item.lock() {
            *guard = Some(export_again_item.clone());
        }
    }

    let file_menu = SubmenuBuilder::new(app, t("chrome.menu.file", "File"))
        .item(&MenuItemBuilder::with_id("file.new", t("chrome.file.new", "New")).accelerator("CmdOrCtrl+N").build(app)?)
        .item(&MenuItemBuilder::with_id("file.new_from_template", t("file.newFromTemplate.text", "New from Template…")).build(app)?)
        .item(&MenuItemBuilder::with_id("file.open", t("chrome.file.open", "Open…")).accelerator("CmdOrCtrl+O").build(app)?)
        .item(&open_recent)
        .item(&MenuItemBuilder::with_id("file.import_pdf_rtf", t("chrome.file.importPdfRtf", "Import PDF / RTF…")).build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("file.close", t("chrome.file.close", "Close")).accelerator("CmdOrCtrl+W").build(app)?)
        .item(&MenuItemBuilder::with_id("file.save", t("chrome.file.save", "Save")).accelerator("CmdOrCtrl+S").build(app)?)
        .item(&MenuItemBuilder::with_id("file.save_as", t("chrome.file.saveAs", "Save As…")).accelerator("CmdOrCtrl+Shift+S").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("file.export", t("file.exportDialog.text", "Export…")).accelerator("CmdOrCtrl+Shift+B").build(app)?)
        .item(&export_again_item)
        .item(&MenuItemBuilder::with_id("file.quick_pdf_export", t("file.quickPDFExport.text", "Quick PDF Export")).accelerator("CmdOrCtrl+Shift+F1").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("file.document_settings", t("file.documentSettings.text", "Document Settings…")).build(app)?)
        .item(&MenuItemBuilder::with_id("file.document_resources", t("file.documentResources.text", "Document Resources…")).build(app)?)
        .item(&MenuItemBuilder::with_id("file.import_custom_sign", t("file.importNewSign.text", "Import Custom Sign…")).build(app)?)
        .separator()
        .item(&text_library_menu)
        .separator()
        .item(&MenuItemBuilder::with_id("file.exit", t("chrome.file.exit", "Exit")).accelerator("CmdOrCtrl+Q").build(app)?)
        .build()?;

    let copy_size_small = CheckMenuItemBuilder::with_id(
        "edit.copy_size.small",
        t("edit.selectConfiguration_SMALL.text", "Size: Small (18 px)"),
    )
    .checked(false)
    .build(app)?;
    let copy_size_large = CheckMenuItemBuilder::with_id(
        "edit.copy_size.large",
        t("edit.selectConfiguration_LARGE.text", "Size: Large (45 px)"),
    )
    .checked(false)
    .build(app)?;
    let copy_size_wysiwyg = CheckMenuItemBuilder::with_id(
        "edit.copy_size.wysiwyg",
        t("edit.selectConfiguration_WYSIWYG.text", "Size: WYSIWYG"),
    )
    .checked(true)
    .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.copy_size_items.lock() {
            *guard = Some(CopySizeMenuItems {
                small: copy_size_small.clone(),
                large: copy_size_large.clone(),
                wysiwyg: copy_size_wysiwyg.clone(),
            });
        }
    }

    let copy_as_menu = SubmenuBuilder::new(app, t("edit.copyAs.text", "Copy as"))
        .item(&MenuItemBuilder::with_id("edit.copy_as.pdf", t("edit.copyAsPDF.Name", "PDF")).build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy_as.rtf", t("edit.copyAsRTF.Name", "RTF")).build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("edit.copy_as.mdc", t("edit.copyAsMDC.Name", "MdC")).build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy_as.unicode", t("edit.copyAsUnicode.Name", "Plain Unicode")).build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy_as.unicode17", t("edit.copyAsUnicodeWithFormatControls.Name", "Unicode V17")).build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy_as.svg", "SVG").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy_as.png", t("edit.copyAsBitmap.text", "PNG Image")).build(app)?)
        .separator()
        .item(&copy_size_small)
        .item(&copy_size_large)
        .item(&copy_size_wysiwyg)
        .build()?;

    let undo_item = MenuItemBuilder::with_id("edit.undo", t("edit.undo.Name", "Undo"))
        .enabled(false)
        .build(app)?;
    let redo_item = MenuItemBuilder::with_id("edit.redo", t("edit.redo.Name", "Redo"))
        .enabled(false)
        .build(app)?;
    let cut_item = MenuItemBuilder::with_id("edit.cut", t("edit.cut.Name", "Cut"))
        .enabled(false)
        .build(app)?;
    let copy_item = MenuItemBuilder::with_id("edit.copy", t("edit.copy.Name", "Copy"))
        .enabled(false)
        .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.undo_redo_items.lock() {
            *guard = Some(UndoRedoMenuItems {
                undo: undo_item.clone(),
                redo: redo_item.clone(),
            });
        }
        if let Ok(mut guard) = menu_state.edit_selection_items.lock() {
            *guard = Some(EditSelectionMenuItems {
                cut: cut_item.clone(),
                copy: copy_item.clone(),
            });
        }
    }

    let edit_menu = SubmenuBuilder::new(app, t("chrome.menu.edit", "Edit"))
        .item(&undo_item)
        .item(&redo_item)
        .separator()
        .item(&cut_item)
        .item(&copy_item)
        .item(&copy_as_menu)
        .item(&MenuItemBuilder::with_id("edit.paste", t("chrome.edit.paste", "Paste")).build(app)?)
        .item(&MenuItemBuilder::with_id("edit.paste_plain_text", t("chrome.edit.pastePlainText", "Paste as Plain Text")).build(app)?)
        .item(&MenuItemBuilder::with_id("edit.delete", t("chrome.edit.delete", "Delete")).build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("edit.select_all", t("edit.selectAll.Name", "Select All")).build(app)?)
        .item(&MenuItemBuilder::with_id("edit.select_current_line", t("chrome.edit.selectCurrentLine", "Select Current Line")).build(app)?)
        .item(&MenuItemBuilder::with_id("edit.select_current_page", t("chrome.edit.selectCurrentPage", "Select Current Page")).build(app)?)
        .item(&MenuItemBuilder::with_id("edit.deselect_all", t("chrome.edit.deselectAll", "Deselect All")).build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("edit.find", t("edit.find.text", "Find…")).accelerator("CmdOrCtrl+F").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.find_next", t("edit.findNext.text", "Find Next")).accelerator("CmdOrCtrl+Shift+F").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.find_in_folder", t("edit.findInFolder.text", "Find in Folder…")).build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("edit.find_command", t("edit.findCommand.text", "Find Command…")).accelerator("CmdOrCtrl+Shift+K").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.preferences", t("file.applicationPreferences.text", "Preferences…")).build(app)?)
        .build()?;

    let show_kerning_item = CheckMenuItemBuilder::with_id(
        "view.toggle_kerning_marks",
        t("view.toggleKerningMarks.text", "Kerning Marks"),
    )
    .checked(false)
    .build(app)?;
    let show_tabs_item = CheckMenuItemBuilder::with_id(
        "view.toggle_tabs",
        t("view.toggleTabs.text", "Tabs"),
    )
    .checked(false)
    .build(app)?;
    let show_line_breaks_item = CheckMenuItemBuilder::with_id(
        "view.toggle_line_breaks",
        t("view.toggleLineBreakMarks.text", "Line Breaks"),
    )
    .checked(false)
    .build(app)?;
    let show_zone_limits_item = CheckMenuItemBuilder::with_id(
        "view.toggle_zone_limits",
        t("view.toggleZoneLimits.text", "Zone Limits"),
    )
    .checked(false)
    .build(app)?;
    let show_page_limits_item = CheckMenuItemBuilder::with_id(
        "view.toggle_page_limits",
        t("view.togglePageLimits.text", "Page Limits"),
    )
    .checked(false)
    .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.show_marks_items.lock() {
            *guard = Some(ShowMarksMenuItems {
                kerning_marks: show_kerning_item.clone(),
                tabs: show_tabs_item.clone(),
                line_breaks: show_line_breaks_item.clone(),
                zone_limits: show_zone_limits_item.clone(),
                page_limits: show_page_limits_item.clone(),
            });
        }
    }

    let show_marks_menu = SubmenuBuilder::new(app, t("view.marksMenu.text", "Show Marks"))
        .item(&show_kerning_item)
        .item(&show_tabs_item)
        .item(&show_line_breaks_item)
        .item(&show_zone_limits_item)
        .item(&show_page_limits_item)
        .build()?;

    let arrows_h_ltr_item = CheckMenuItemBuilder::with_id(
        "view.arrows.horizontal_ltr",
        t("arrowMode.mode.horizontal.ltr", "Lines, left to right"),
    )
    .checked(true)
    .build(app)?;
    let arrows_h_rtl_item = CheckMenuItemBuilder::with_id(
        "view.arrows.horizontal_rtl",
        t("arrowMode.mode.horizontal.rtl", "Lines, right to left"),
    )
    .checked(false)
    .build(app)?;
    let arrows_v_ltr_item = CheckMenuItemBuilder::with_id(
        "view.arrows.vertical_ltr",
        t("arrowMode.mode.vertical.ltr", "Columns, left to right"),
    )
    .checked(false)
    .build(app)?;
    let arrows_v_rtl_item = CheckMenuItemBuilder::with_id(
        "view.arrows.vertical_rtl",
        t("arrowMode.mode.vertical.rtl", "Columns, right to left"),
    )
    .checked(false)
    .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.arrows_items.lock() {
            *guard = Some(ArrowsMenuItems {
                horizontal_ltr: arrows_h_ltr_item.clone(),
                horizontal_rtl: arrows_h_rtl_item.clone(),
                vertical_ltr: arrows_v_ltr_item.clone(),
                vertical_rtl: arrows_v_rtl_item.clone(),
            });
        }
    }

    let arrows_menu = SubmenuBuilder::new(
        app,
        menu_lbl_no_colon(bundle, "arrowMode.direction.label", "Keyboard Arrows"),
    )
    .item(&arrows_h_ltr_item)
    .item(&arrows_h_rtl_item)
    .item(&arrows_v_ltr_item)
    .item(&arrows_v_rtl_item)
    .build()?;

    let toggle_toolbar_item = CheckMenuItemBuilder::with_id(
        "view.toggle_toolbar",
        t("view.toggleToolbar.text", "Toggle Toolbar"),
    )
    .checked(true)
    .build(app)?;
    let toggle_palette_item = CheckMenuItemBuilder::with_id(
        "view.toggle_palette",
        t("windows.toggleGlyphPalette.text", "Toggle Hieroglyphic Palette"),
    )
    .checked(false)
    .build(app)?;
    let toggle_mdc_bar_item = CheckMenuItemBuilder::with_id(
        "view.toggle_mdc_bar",
        t("chrome.view.mdcPanels", "Toggle MdC / Model Panels"),
    )
    .checked(false)
    .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.view_panels_items.lock() {
            *guard = Some(ViewPanelsMenuItems {
                toolbar: toggle_toolbar_item.clone(),
                palette: toggle_palette_item.clone(),
                mdc_bar: toggle_mdc_bar_item.clone(),
            });
        }
    }

    let inner_cursor_item = CheckMenuItemBuilder::with_id(
        "view.toggle_inner_cursor",
        t("edit.toggleInnerCursor.Name", "Inner Cursor"),
    )
    .accelerator("CmdOrCtrl+Shift+A")
    .checked(false)
    .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.inner_cursor_item.lock() {
            *guard = Some(inner_cursor_item.clone());
        }
    }

    let wrap_width_item = CheckMenuItemBuilder::with_id(
        "view.toggle_wrap_width",
        t("chrome.view.wrapLines", "Wrap to Window Width"),
    )
    .checked(false)
    .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.wrap_width_item.lock() {
            *guard = Some(wrap_width_item.clone());
        }
    }

    let view_menu = SubmenuBuilder::new(app, t("chrome.menu.view", "View"))
        .item(&MenuItemBuilder::with_id("view.zoom_in", t("view.zoomIn.text", "Zoom In")).accelerator("CmdOrCtrl+=").build(app)?)
        .item(&MenuItemBuilder::with_id("view.zoom_out", t("view.zoomOut.text", "Zoom Out")).accelerator("CmdOrCtrl+-").build(app)?)
        .item(&MenuItemBuilder::with_id("view.zoom_actual", t("view.actualSize.text", "Actual Size")).accelerator("CmdOrCtrl+0").build(app)?)
        .separator()
        .item(&toggle_toolbar_item)
        .item(&toggle_palette_item)
        .item(&toggle_mdc_bar_item)
        .separator()
        .item(&show_marks_menu)
        .item(&inner_cursor_item)
        .item(&wrap_width_item)
        .item(&arrows_menu)
        .build()?;

    let points_menu = SubmenuBuilder::new(app, t("chrome.insert.points", "Points"))
        .item(&MenuItemBuilder::with_id("insert.red_point", format!("{} (o)", t("text.insertRedPoint.Name", "Red Point"))).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.black_point", format!("{} (O)", t("text.insertBlackPoint.Name", "Black Point"))).build(app)?)
        .build()?;

    let shading_mark_menu = SubmenuBuilder::new(app, t("text.shadingSymbols.text", "Shading Mark"))
        .item(&MenuItemBuilder::with_id("insert.shading.full", format!("{} (//)", t("text.insertFullShading.text", "Full"))).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.shading.horizontal", format!("{} (h/)", t("text.insertHorizontalShading.text", "Horizontal"))).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.shading.vertical", format!("{} (v/)", t("text.insertVerticalShading.text", "Vertical"))).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.shading.quarter", format!("{} (/)", t("text.insertQuarterShading.text", "Quarter"))).build(app)?)
        .build()?;

    let kerning_menu = SubmenuBuilder::new(app, t("insert.kerningMenu.text", "Kerning"))
        .item(&MenuItemBuilder::with_id("insert.kerning.horizontal", format!("{} (%hkern)", t("text.insertHorizontalKerning.text", "Horizontal"))).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.kerning.vertical", format!("{} (%vkern)", t("text.insertVerticalKerning.text", "Vertical"))).build(app)?)
        .build()?;

    let tab_menu = SubmenuBuilder::new(app, t("text.tabMenu.text", "Tab"))
        .item(&MenuItemBuilder::with_id("insert.tab", t("text.insertTab.Name", "Tab")).accelerator("CmdOrCtrl+Alt+T").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.tab_next", t("text.tabToNextStop.Name", "Move to Next Stop")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.tab_prev", t("text.tabToPreviousStop.Name", "Move to Previous Stop")).build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("insert.tab_align.start", t("text.tabAlignStart.Name", "Align Start")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.tab_align.center", t("text.tabAlignCenter.Name", "Align Center")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.tab_align.end", t("text.tabAlignEnd.Name", "Align End")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.tab_align.justify", t("text.tabAlignJustify.Name", "Justify")).build(app)?)
        .build()?;

    let cartouche_variants_menu = SubmenuBuilder::new(app, t("text.cartoucheMenu.variants.cartouche.text", "Cartouche Variants"))
        .item(&MenuItemBuilder::with_id("insert.cartouche.c:1:1", t("chrome.cartouche.startStart", "Start / Start (<1-…-1>)")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.c:2:1", t("chrome.cartouche.endStart", "End / Start (<2-…-1>)")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.c:0:1", t("chrome.cartouche.openStart", "Open / Start (<0-…-1>)")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.c:1:0", t("chrome.cartouche.startOpen", "Start / Open (<1-…-0>)")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.c:2:0", t("chrome.cartouche.endOpen", "End / Open (<2-…-0>)")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.c:0:2", t("chrome.cartouche.openEnd", "Open / End (<0-…-2>)")).build(app)?)
        .build()?;

    let serekh_variants_menu = SubmenuBuilder::new(app, t("text.cartoucheMenu.variants.serekh.text", "Serekh Variants"))
        .item(&MenuItemBuilder::with_id("insert.cartouche.s:2:1", t("chrome.cartouche.reversedSerekh", "Reversed Serekh (<s2-…-s1>)")).build(app)?)
        .build()?;

    let hwt_variants_menu = SubmenuBuilder::new(app, t("text.cartoucheMenu.variants.hwt.text", "Hwt Variants"))
        .item(&MenuItemBuilder::with_id("insert.cartouche.h:1:2", "Hwt (h1–h2)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.h:1:3", "Hwt (h1–h3)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.h:1:1", "Hwt (h1–h1)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.h:1:0", "Hwt (h1–h0)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.h:2:1", "Hwt (h2–h1)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.h:2:0", "Hwt (h2–h0)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.h:3:1", "Hwt (h3–h1)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.h:3:0", "Hwt (h3–h0)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.h:0:2", "Hwt (h0–h2)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.h:0:3", "Hwt (h0–h3)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.h:0:1", "Hwt (h0–h1)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.h:0:0", "Hwt (h0–h0)").build(app)?)
        .build()?;

    let cartouche_menu = SubmenuBuilder::new(app, t("text.cartoucheMenu.text", "Cartouche"))
        .item(&MenuItemBuilder::with_id("insert.cartouche.cartouche", t("text.cartoucheMenu.type.cartouche.text", "Cartouche")).accelerator("CmdOrCtrl+Shift+C").build(app)?)
        .item(&cartouche_variants_menu)
        .item(&MenuItemBuilder::with_id("insert.cartouche.serekh", t("text.cartoucheMenu.type.serekh.text", "Serekh")).build(app)?)
        .item(&serekh_variants_menu)
        .item(&MenuItemBuilder::with_id("insert.cartouche.hwt", t("text.cartoucheMenu.type.hwt.text", "Hwt")).build(app)?)
        .item(&hwt_variants_menu)
        .item(&MenuItemBuilder::with_id("insert.cartouche.castle", t("text.cartoucheMenu.type.enclosure.text", "Enclosure (F)")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.circular", t("text.cartoucheMenu.type.circularEnclosure.text", "Circular Enclosure (G)")).build(app)?)
        .build()?;

    let start_lbl = t("text.ecdoticMenu.start.text", "Start");
    let end_lbl = t("text.ecdoticMenu.end.text", "End");
    let phil_erased = SubmenuBuilder::new(app, format!("{} ([[ / ]])", t("text.addErasedSigns.ShortDescription", "Erased Signs")))
        .item(&MenuItemBuilder::with_id("insert.philology.erased.start", format!("{start_lbl} ([[)")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.philology.erased.end", format!("{end_lbl} (]])")).build(app)?)
        .build()?;
    let phil_editor = SubmenuBuilder::new(app, format!("{} ([& / &])", t("text.addEditorAddition.ShortDescription", "Editor Addition")))
        .item(&MenuItemBuilder::with_id("insert.philology.editor.start", format!("{start_lbl} ([&)")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.philology.editor.end", format!("{end_lbl} (&])")).build(app)?)
        .build()?;
    let phil_superfluous = SubmenuBuilder::new(app, format!("{} ([{{ / }}])", t("text.addEditorSuperfluous.ShortDescription", "Editor Superfluous")))
        .item(&MenuItemBuilder::with_id("insert.philology.superfluous.start", format!("{start_lbl} ([{{)")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.philology.superfluous.end", format!("{end_lbl} (}}])")).build(app)?)
        .build()?;
    let phil_readable = SubmenuBuilder::new(app, format!("{} ([\" / \"])", t("text.addPreviouslyReadable.ShortDescription", "Previously Readable")))
        .item(&MenuItemBuilder::with_id("insert.philology.readable.start", format!("{start_lbl} ([\")")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.philology.readable.end", format!("{end_lbl} (\"])")).build(app)?)
        .build()?;
    let phil_scribe = SubmenuBuilder::new(app, format!("{} ([' / '])", t("text.addScribeAddition.ShortDescription", "Scribe Addition")))
        .item(&MenuItemBuilder::with_id("insert.philology.scribe.start", format!("{start_lbl} ([')")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.philology.scribe.end", format!("{end_lbl} ('])")).build(app)?)
        .build()?;
    let phil_minor = SubmenuBuilder::new(app, format!("{} ([( / )])", t("text.addMinorAddition.ShortDescription", "Minor Addition")))
        .item(&MenuItemBuilder::with_id("insert.philology.minor.start", format!("{start_lbl} ([()")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.philology.minor.end", format!("{end_lbl} ())])")).build(app)?)
        .build()?;
    let phil_dubious = SubmenuBuilder::new(app, format!("{} ([? / ?])", t("text.addDubious.ShortDescription", "Dubious")))
        .item(&MenuItemBuilder::with_id("insert.philology.dubious.start", format!("{start_lbl} ([?)")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.philology.dubious.end", format!("{end_lbl} (?])")).build(app)?)
        .build()?;
    let phil_arrows = SubmenuBuilder::new(app, t("text.ecdoticMenu.arrows.text", "Arrows"))
        .item(&MenuItemBuilder::with_id("insert.arrow.PF1", t("chrome.philology.arrowRight", "Right Arrow (PF1)")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.arrow.PF2", t("chrome.philology.arrowLeft", "Left Arrow (PF2)")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.arrow.PF3", t("chrome.philology.arrowUp", "Up Arrow (PF3)")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.arrow.PF4", t("chrome.philology.arrowDown", "Down Arrow (PF4)")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.arrow.PF5", t("chrome.philology.arrowBidirectional", "Bidirectional Arrow (PF5)")).build(app)?)
        .build()?;

    let philological_markers_menu = SubmenuBuilder::new(app, t("insert.philologicalMarkers.text", "Philological Markers"))
        .item(&phil_erased)
        .item(&phil_editor)
        .item(&phil_superfluous)
        .item(&phil_readable)
        .item(&phil_scribe)
        .item(&phil_minor)
        .item(&phil_dubious)
        .separator()
        .item(&phil_arrows)
        .build()?;

    let mode_hieroglyphs =
        CheckMenuItemBuilder::with_id("insert.mode.hieroglyphs", t("edit.setModeHieroglyphs.Name", "Hieroglyphs"))
            .accelerator("CmdOrCtrl+Shift+H")
            .checked(true)
            .build(app)?;
    let mode_latin = CheckMenuItemBuilder::with_id("insert.mode.latin", t("edit.setModeLatin.Name", "Latin"))
        .accelerator("CmdOrCtrl+Shift+L")
        .checked(false)
        .build(app)?;
    let mode_italic = CheckMenuItemBuilder::with_id("insert.mode.italic", t("edit.setModeItalic.Name", "Italic"))
        .accelerator("CmdOrCtrl+I")
        .checked(false)
        .build(app)?;
    let mode_bold = CheckMenuItemBuilder::with_id("insert.mode.bold", t("edit.setModeBold.Name", "Bold"))
        .accelerator("CmdOrCtrl+B")
        .checked(false)
        .build(app)?;
    let mode_transliteration =
        CheckMenuItemBuilder::with_id("insert.mode.transliteration", t("edit.setModeTranslit.Name", "Transliteration"))
            .accelerator("CmdOrCtrl+T")
            .checked(false)
            .build(app)?;
    let mode_uppercase_transliteration = CheckMenuItemBuilder::with_id(
        "insert.mode.uppercase_transliteration",
        t("edit.setModeUppercaseTranslit.Name", "Uppercase Transliteration"),
    )
    .accelerator("CmdOrCtrl+Shift+T")
    .checked(false)
    .build(app)?;
    let mode_line_number = CheckMenuItemBuilder::with_id(
        "insert.mode.line_number",
        t("edit.setModeLineNumber.Name", "Line Number"),
    )
    .accelerator("CmdOrCtrl+J")
    .checked(false)
    .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.input_mode_items.lock() {
            *guard = Some(InputModeMenuItems {
                hieroglyphs: mode_hieroglyphs.clone(),
                latin: mode_latin.clone(),
                italic: mode_italic.clone(),
                bold: mode_bold.clone(),
                transliteration: mode_transliteration.clone(),
                uppercase_transliteration: mode_uppercase_transliteration.clone(),
                line_number: mode_line_number.clone(),
            });
        }
    }

    let input_mode_menu = SubmenuBuilder::new(app, t("edit.modeMenu.text", "Input Mode"))
        .item(&mode_hieroglyphs)
        .item(&mode_latin)
        .item(&mode_italic)
        .item(&mode_bold)
        .item(&mode_transliteration)
        .item(&mode_uppercase_transliteration)
        .item(&mode_line_number)
        .build()?;

    let insert_menu = SubmenuBuilder::new(app, t("insert.text", "Insert"))
        .item(&MenuItemBuilder::with_id("insert.choose_sign", t("text.choosePossibility.Name", "Choose Sign from List…")).accelerator("CmdOrCtrl+U").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.choose_possibility", t("chrome.insert.choosePossibility", "Choose Possibility…")).build(app)?)
        .item(&input_mode_menu)
        .separator()
        .item(&MenuItemBuilder::with_id("insert.space", format!("{} (..)", t("text.insertSpace.Name", "Space"))).accelerator("CmdOrCtrl+P").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.half_space", format!("{} (.)", t("text.insertHalfSpace.Name", "Half Space"))).accelerator("CmdOrCtrl+Shift+P").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.line_break", format!("{} (!)", t("text.newLine.Name", "New Line"))).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.page_break", format!("{} (!!)", t("text.newPage.Name", "New Page"))).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.next_line_number", t("edit.insertNextLineNumber.text", "Next Line Number")).accelerator("CmdOrCtrl+Alt+L").build(app)?)
        .separator()
        .item(&points_menu)
        .item(&shading_mark_menu)
        .item(&kerning_menu)
        .item(&tab_menu)
        .separator()
        .item(&cartouche_menu)
        .item(&philological_markers_menu)
        .item(&MenuItemBuilder::with_id("insert.zone", t("text.insertZoneWithOptions.text", "Zone…")).build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("insert.haplography", t("text.insertHaplography.text", "Haplography…")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.lacuna", t("text.insertLacuna.text", "Lacuna…")).build(app)?)
        .item(&MenuItemBuilder::with_id("insert.short_text", t("edit.insertShortText.text", "Short Text…")).build(app)?)
        .build()?;

    let size_menu = SubmenuBuilder::new(app, t("sign.size.text", "Size"))
        .item(&MenuItemBuilder::with_id("format.size.240", "240%").build(app)?)
        .item(&MenuItemBuilder::with_id("format.size.200", "200%").build(app)?)
        .item(&MenuItemBuilder::with_id("format.size.150", "150%").build(app)?)
        .item(&MenuItemBuilder::with_id("format.size.120", "120%").build(app)?)
        .item(&MenuItemBuilder::with_id("format.size.100", "100%").build(app)?)
        .item(&MenuItemBuilder::with_id("format.size.80", "80%").build(app)?)
        .item(&MenuItemBuilder::with_id("format.size.70", "70%").build(app)?)
        .item(&MenuItemBuilder::with_id("format.size.50", "50%").build(app)?)
        .item(&MenuItemBuilder::with_id("format.size.35", "35%").build(app)?)
        .item(&MenuItemBuilder::with_id("format.size.25", "25%").build(app)?)
        .build()?;

    let philology_menu = SubmenuBuilder::new(app, t("text.ecdoticMenu.text", "Philology"))
        .item(&MenuItemBuilder::with_id("format.philology.erased", format!("{} ([[…]])", t("text.addErasedSigns.ShortDescription", "Erased Signs"))).build(app)?)
        .item(&MenuItemBuilder::with_id("format.philology.superfluous", format!("{} ([{{…}}])", t("text.addEditorSuperfluous.ShortDescription", "Editor Superfluous"))).build(app)?)
        .item(&MenuItemBuilder::with_id("format.philology.readable", format!("{} ([\"…\"])", t("text.addPreviouslyReadable.ShortDescription", "Previously Readable"))).build(app)?)
        .item(&MenuItemBuilder::with_id("format.philology.scribe", format!("{} (['…'])", t("text.addScribeAddition.ShortDescription", "Scribe Addition"))).build(app)?)
        .item(&MenuItemBuilder::with_id("format.philology.editor", format!("{} ([&…&])", t("text.addEditorAddition.ShortDescription", "Editor Addition"))).build(app)?)
        .item(&MenuItemBuilder::with_id("format.philology.minor", format!("{} ([(…)])", t("text.addMinorAddition.ShortDescription", "Minor Addition"))).build(app)?)
        .item(&MenuItemBuilder::with_id("format.philology.dubious", format!("{} ([?…?])", t("text.addDubious.ShortDescription", "Dubious"))).build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("format.philology.markers", t("menuHistory.philologyMarkers", "Start/End Marker & Arrows…")).build(app)?)
        .build()?;

    let align_start = CheckMenuItemBuilder::with_id("format.line_alignment.start", t("lineAlignment.start", "Start"))
        .checked(true)
        .build(app)?;
    let align_center = CheckMenuItemBuilder::with_id("format.line_alignment.center", t("lineAlignment.center", "Centred"))
        .checked(false)
        .build(app)?;
    let align_end = CheckMenuItemBuilder::with_id("format.line_alignment.end", t("lineAlignment.end", "End"))
        .checked(false)
        .build(app)?;
    let align_justify = CheckMenuItemBuilder::with_id("format.line_alignment.justify", t("lineAlignment.justify", "Justified"))
        .checked(false)
        .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.line_alignment_items.lock() {
            *guard = Some(LineAlignmentMenuItems {
                start: align_start.clone(),
                center: align_center.clone(),
                end: align_end.clone(),
                justify: align_justify.clone(),
            });
        }
    }
    let line_alignment_menu = SubmenuBuilder::new(
        app,
        menu_lbl_no_colon(bundle, "lineAlignment.label", "Line Alignment"),
    )
    .item(&align_start)
    .item(&align_center)
    .item(&align_end)
    .item(&align_justify)
    .build()?;

    let word_menu = SubmenuBuilder::new(app, t("formatMenu.wordAndGrammar.text", "Word and Grammar"))
        .item(&MenuItemBuilder::with_id("format.word.inside", t("sign.setSignInsideWord.Name", "Inside Word")).build(app)?)
        .item(&MenuItemBuilder::with_id("format.word.end", format!("{} (_)", t("sign.setWordEnd.Name", "Word End"))).build(app)?)
        .item(&MenuItemBuilder::with_id("format.word.sentence", format!("{} (__)", t("sign.setSentenceEnd.Name", "Sentence End"))).build(app)?)
        .item(&MenuItemBuilder::with_id("format.word.grammar", format!("{} (=)", t("sign.toggleGrammar.Name", "Toggle Grammar"))).build(app)?)
        .build()?;

    let sign_flags_menu = SubmenuBuilder::new(app, t("formatMenu.signFlags.text", "Sign Flags"))
        .item(&MenuItemBuilder::with_id("format.flag.red", format!("{} (\\red)", t("sign.toggleSignIsRed.Name", "Red Sign"))).build(app)?)
        .item(&MenuItemBuilder::with_id("format.flag.wide", format!("{} (\\l)", t("sign.toggleSignIsWide.Name", "Wide Sign"))).build(app)?)
        .item(&MenuItemBuilder::with_id("format.flag.ignored", format!("{} (\\i)", t("sign.toggleIgnoredSign.Name", "Ignored Sign"))).build(app)?)
        .build()?;

    let justify_item = CheckMenuItemBuilder::with_id("format.justify", t("chrome.format.justify", "Justify"))
        .checked(false)
        .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.justify_item.lock() {
            *guard = Some(justify_item.clone());
        }
    }

    let fill_tab_cell_item =
        CheckMenuItemBuilder::with_id("format.fill_tab_cell", t("text.cartoucheFill.text", "Fill the Tab Cell"))
            .checked(false)
            .enabled(false)
            .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.fill_tab_cell_item.lock() {
            *guard = Some(fill_tab_cell_item.clone());
        }
    }

    let orient_horizontal = CheckMenuItemBuilder::with_id(
        "format.orientation.horizontal",
        t("format.setOrientation_HORIZONTAL.text", "Text in Lines"),
    )
    .checked(true)
    .build(app)?;
    let orient_vertical = CheckMenuItemBuilder::with_id(
        "format.orientation.vertical",
        t("format.setOrientation_VERTICAL.text", "Text in Columns"),
    )
    .checked(false)
    .build(app)?;
    let dir_ltr = CheckMenuItemBuilder::with_id(
        "format.direction.ltr",
        t("format.setDirection_LEFT_TO_RIGHT.text", "Left-to-Right Text"),
    )
    .checked(true)
    .build(app)?;
    let dir_rtl = CheckMenuItemBuilder::with_id(
        "format.direction.rtl",
        t("format.setDirection_RIGHT_TO_LEFT.text", "Right-to-Left Text"),
    )
    .checked(false)
    .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.document_format_items.lock() {
            *guard = Some(DocumentFormatMenuItems {
                horizontal: orient_horizontal.clone(),
                vertical: orient_vertical.clone(),
                ltr: dir_ltr.clone(),
                rtl: dir_rtl.clone(),
            });
        }
    }
    let document_format_menu = SubmenuBuilder::new(app, t("format.text", "Document Format"))
        .item(&orient_horizontal)
        .item(&orient_vertical)
        .separator()
        .item(&dir_ltr)
        .item(&dir_rtl)
        .build()?;

    let format_menu = SubmenuBuilder::new(app, t("formatMenu.text", "Format"))
        .item(&document_format_menu)
        .separator()
        .item(&MenuItemBuilder::with_id("format.reverse_sign", t("sign.reverseSign.Name", "Reverse Sign")).build(app)?)
        .item(&justify_item)
        .item(&line_alignment_menu)
        .item(&size_menu)
        .item(&MenuItemBuilder::with_id("format.rotation", t("sign.rotate.text", "Rotation…")).build(app)?)
        .item(&sign_flags_menu)
        .separator()
        .item(&MenuItemBuilder::with_id("format.paint_red", t("text.redZone.Name", "Paint in Red")).accelerator("CmdOrCtrl+R").build(app)?)
        .item(&MenuItemBuilder::with_id("format.paint_black", t("text.blackZone.Name", "Paint in Black")).accelerator("CmdOrCtrl+Shift+R").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("format.shade", t("text.shadeZone.Name", "Shade")).build(app)?)
        .item(&MenuItemBuilder::with_id("format.unshade", t("text.unshadeZone.Name", "Unshade")).build(app)?)
        .item(&MenuItemBuilder::with_id("format.shading", t("text.shadingMenu.text", "Shading…")).build(app)?)
        .item(&MenuItemBuilder::with_id("format.sign_shading", t("sign.shadingMenu.text", "Sign Shading…")).build(app)?)
        .separator()
        .item(&philology_menu)
        .item(&word_menu)
        .item(&fill_tab_cell_item)
        .build()?;

    let legacy_ligatures_menu = SubmenuBuilder::new(app, t("text.legacyLigaturesMenu.text", "Legacy Ligatures"))
        .item(&MenuItemBuilder::with_id("group.ligature_elements", format!("{} (&)", t("text.ligatureElements.Name", "Ligature Elements"))).build(app)?)
        .item(&MenuItemBuilder::with_id("group.legacy_before", format!("{} (^^^)", t("text.ligatureGroupWithGlyph.Name", "Group Before Sign"))).build(app)?)
        .item(&MenuItemBuilder::with_id("group.legacy_after", format!("{} (&&&)", t("text.ligatureGlyphWithGroup.Name", "Sign Before Group"))).build(app)?)
        .build()?;

    let edit_zone_item = MenuItemBuilder::with_id("group.edit_zone", t("text.editZone.text", "Edit Zone…"))
        .enabled(false)
        .build(app)?;
    let unwrap_zone_item = MenuItemBuilder::with_id("group.unwrap_zone", t("text.unwrapZone.Name", "Unwrap Zone"))
        .enabled(false)
        .build(app)?;
    let select_current_zone_item =
        MenuItemBuilder::with_id("group.select_current_zone", t("text.selectCurrentZone.Name", "Select Current Zone"))
            .enabled(false)
            .build(app)?;
    let move_to_parent_zone_item =
        MenuItemBuilder::with_id("group.move_to_parent_zone", t("text.moveToParentZone.Name", "Move to Parent Zone"))
            .enabled(false)
            .build(app)?;
    let add_to_glossary_item =
        MenuItemBuilder::with_id("group.add_to_glossary", t("edit.addToGlossary.text", "Add Selection to Glossary"))
            .enabled(false)
            .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.selection_zone_items.lock() {
            *guard = Some(SelectionZoneMenuItems {
                edit_zone: edit_zone_item.clone(),
                unwrap_zone: unwrap_zone_item.clone(),
                select_current_zone: select_current_zone_item.clone(),
                move_to_parent_zone: move_to_parent_zone_item.clone(),
                add_to_glossary: add_to_glossary_item.clone(),
            });
        }
    }

    let zone_group_menu = SubmenuBuilder::new(app, t("text.zoneMenu.text", "Zone"))
        .item(&edit_zone_item)
        .item(&unwrap_zone_item)
        .item(&select_current_zone_item)
        .item(&move_to_parent_zone_item)
        .build()?;

    let group_menu = SubmenuBuilder::new(app, t("groupMenu.text", "Group"))
        .item(&MenuItemBuilder::with_id("group.horizontal", t("text.groupHorizontally.Name", "Group Horizontally")).accelerator("CmdOrCtrl+H").build(app)?)
        .item(&MenuItemBuilder::with_id("group.vertical", t("text.groupVertically.Name", "Group Vertically")).accelerator("CmdOrCtrl+G").build(app)?)
        .item(&MenuItemBuilder::with_id("group.center_vertically", t("text.centerGroup.Name", "Center Vertically")).accelerator("CmdOrCtrl+Alt+C").build(app)?)
        .item(&MenuItemBuilder::with_id("group.insert", t("insert.text", "Insert")).build(app)?)
        .item(&MenuItemBuilder::with_id("group.ligature", t("text.groupAsInsertion.Name", "Ligature")).accelerator("CmdOrCtrl+L").build(app)?)
        .item(&legacy_ligatures_menu)
        .item(&MenuItemBuilder::with_id("group.stack", t("text.groupAsStack.Name", "Stack")).build(app)?)
        .item(&MenuItemBuilder::with_id("group.explode", t("text.explodeGroup.Name", "Explode")).accelerator("CmdOrCtrl+Shift+E").build(app)?)
        .separator()
        .item(&zone_group_menu)
        .item(&MenuItemBuilder::with_id("group.edit_group", t("text.editGroup.text", "Edit Group…")).accelerator("CmdOrCtrl+Shift+G").build(app)?)
        .separator()
        .item(&add_to_glossary_item)
        .build()?;

    let window_menu = SubmenuBuilder::new(app, t("chrome.menu.window", "Window"))
        .item(&MenuItemBuilder::with_id("window.new", t("chrome.window.new", "New Window")).build(app)?)
        .item(&PredefinedMenuItem::minimize(app, None)?)
        .item(&PredefinedMenuItem::maximize(app, None)?)
        .separator()
        .item(&MenuItemBuilder::with_id("window.glossary", t("windows.toggleGlossaryEditor.text", "Glossary…")).build(app)?)
        .item(&MenuItemBuilder::with_id("window.sign_info_editor", t("chrome.window.signInfoEditor", "Sign Information Editor…")).build(app)?)
        .build()?;

    let help_menu = SubmenuBuilder::new(app, t("chrome.menu.help", "Help"))
        .item(&MenuItemBuilder::with_id("help.documentation", t("help.documentation.text", "JSesh Documentation")).build(app)?)
        .item(&MenuItemBuilder::with_id("help.tutorials", t("help.tutorials.text", "Tutorials")).build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("help.menu_guide", t("help.menuChanges.text", "Where Did My Menu Go?")).build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("help.about", t("chrome.help.about", "About JSesh")).build(app)?)
        .build()?;

    MenuBuilder::new(app)
        .items(&[
            &file_menu,
            &edit_menu,
            &view_menu,
            &insert_menu,
            &format_menu,
            &group_menu,
            &window_menu,
            &help_menu,
        ])
        .build()
}

#[cfg(test)]
mod tests {
    use super::{
        format_export_again_label, resolve_arrow_flags, resolve_copy_size_flags,
        resolve_effective_locale,
    };

    #[test]
    fn resolves_copy_size_and_arrow_menu_check_flags() {
        assert_eq!(resolve_copy_size_flags("small"), (true, false, false));
        assert_eq!(resolve_copy_size_flags("LARGE"), (false, true, false));
        assert_eq!(resolve_copy_size_flags("wysiwyg"), (false, false, true));
        assert_eq!(resolve_copy_size_flags("unknown"), (false, false, true));

        assert_eq!(
            resolve_arrow_flags("VISUAL", "RIGHT_TO_LEFT", "VERTICAL"),
            (false, (false, false, false, false))
        );
        assert_eq!(
            resolve_arrow_flags("LOGICAL_FIXED", "LEFT_TO_RIGHT", "HORIZONTAL"),
            (false, (false, false, false, false))
        );
        assert_eq!(
            resolve_arrow_flags("LOGICAL_SWITCHABLE", "LEFT_TO_RIGHT", "HORIZONTAL"),
            (true, (true, false, false, false))
        );
        assert_eq!(
            resolve_arrow_flags("LOGICAL_SWITCHABLE", "RIGHT_TO_LEFT", "HORIZONTAL"),
            (true, (false, true, false, false))
        );
        assert_eq!(
            resolve_arrow_flags("LOGICAL_SWITCHABLE", "LEFT_TO_RIGHT", "VERTICAL"),
            (true, (false, false, true, false))
        );
        assert_eq!(
            resolve_arrow_flags("LOGICAL_SWITCHABLE", "RIGHT_TO_LEFT", "VERTICAL"),
            (true, (false, false, false, true))
        );
    }

    #[test]
    fn resolves_arrow_mode_labels_for_en_and_fr() {
        let en = jsesh_rust::LabelsBundle::for_locale("en");
        assert_eq!(en.get("arrowMode.mode.horizontal.ltr"), Some("Lines, left to right"));
        assert_eq!(en.get("arrowMode.mode.vertical.rtl"), Some("Columns, right to left"));

        let fr = jsesh_rust::LabelsBundle::for_locale("fr");
        assert_eq!(fr.get("arrowMode.mode.horizontal.ltr"), Some("Lignes, gauche → droite"));
        assert_eq!(fr.get("arrowMode.mode.vertical.rtl"), Some("Colonnes, droite → gauche"));
    }

    #[test]
    fn resolves_effective_locale_priority() {
        assert_eq!(resolve_effective_locale(Some("fr"), Some("en-US")), "fr");
        assert_eq!(resolve_effective_locale(Some(""), Some("it-IT")), "it-IT");
        assert_eq!(resolve_effective_locale(None, Some("ar")), "ar");
    }

    #[test]
    fn formats_export_again_label_with_optional_format() {
        let en = jsesh_rust::LabelsBundle::for_locale("en");
        assert_eq!(format_export_again_label(&en, None), "Export Again");
        assert_eq!(format_export_again_label(&en, Some("PDF")), "Export Again as PDF");

        let fr = jsesh_rust::LabelsBundle::for_locale("fr");
        assert_eq!(format_export_again_label(&fr, None), "Exporter à nouveau");
        assert_eq!(
            format_export_again_label(&fr, Some("SVG")),
            "Exporter à nouveau en SVG"
        );
    }
}
