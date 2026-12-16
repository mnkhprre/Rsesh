use std::sync::Mutex;
use tauri::menu::{
    CheckMenuItem, CheckMenuItemBuilder, Menu, MenuBuilder, MenuItemBuilder, PredefinedMenuItem,
    Submenu, SubmenuBuilder,
};
use tauri::{Manager, Wry};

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
    pub open_recent: Mutex<Option<Submenu<Wry>>>,
    pub recent_paths: Mutex<Vec<String>>,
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
            open_recent: Mutex::new(None),
            recent_paths: Mutex::new(Vec::new()),
            inner_cursor_item: Mutex::new(None),
            wrap_width_item: Mutex::new(None),
            line_alignment_items: Mutex::new(None),
            justify_item: Mutex::new(None),
            fill_tab_cell_item: Mutex::new(None),
            document_format_items: Mutex::new(None),
        }
    }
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

    if limited.is_empty() {
        let empty_item = MenuItemBuilder::with_id("file.open_recent_empty", "No Recent Files")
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
        let clear = MenuItemBuilder::with_id("file.clear_recent", "Clear Recent Files")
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

pub fn build_app_menu(app: &tauri::AppHandle) -> tauri::Result<Menu<Wry>> {
    let open_recent = SubmenuBuilder::new(app, "Open Recent")
        .item(
            &MenuItemBuilder::with_id("file.open_recent_empty", "No Recent Files")
                .enabled(false)
                .build(app)?,
        )
        .build()?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.open_recent.lock() {
            *guard = Some(open_recent.clone());
        }
    }

    let text_library_menu = SubmenuBuilder::new(app, "Text Library")
        .item(&MenuItemBuilder::with_id("file.browse_corpus", "Browse Corpus…").build(app)?)
        .item(&MenuItemBuilder::with_id("file.export_text_library", "Export Text Library…").build(app)?)
        .build()?;

    let file_menu = SubmenuBuilder::new(app, "File")
        .item(&MenuItemBuilder::with_id("file.new", "New").accelerator("CmdOrCtrl+N").build(app)?)
        .item(&MenuItemBuilder::with_id("file.new_from_template", "New from Template…").build(app)?)
        .item(&MenuItemBuilder::with_id("file.open", "Open…").accelerator("CmdOrCtrl+O").build(app)?)
        .item(&open_recent)
        .item(&MenuItemBuilder::with_id("file.import_pdf_rtf", "Import PDF / RTF…").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("file.close", "Close").accelerator("CmdOrCtrl+W").build(app)?)
        .item(&MenuItemBuilder::with_id("file.save", "Save").accelerator("CmdOrCtrl+S").build(app)?)
        .item(&MenuItemBuilder::with_id("file.save_as", "Save As…").accelerator("CmdOrCtrl+Shift+S").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("file.export", "Export…").accelerator("CmdOrCtrl+Shift+B").build(app)?)
        .item(&MenuItemBuilder::with_id("file.export_again", "Export Again").accelerator("CmdOrCtrl+Shift+F1").build(app)?)
        .item(&MenuItemBuilder::with_id("file.quick_pdf_export", "Quick PDF Export").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("file.document_settings", "Document Settings…").build(app)?)
        .item(&MenuItemBuilder::with_id("file.document_resources", "Document Resources…").build(app)?)
        .item(&MenuItemBuilder::with_id("file.import_custom_sign", "Import Custom Sign…").build(app)?)
        .separator()
        .item(&text_library_menu)
        .separator()
        .item(&MenuItemBuilder::with_id("file.exit", "Exit").accelerator("CmdOrCtrl+Q").build(app)?)
        .build()?;

    let copy_as_menu = SubmenuBuilder::new(app, "Copy as")
        .item(&MenuItemBuilder::with_id("edit.copy_as.pdf", "PDF").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy_as.rtf", "RTF").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("edit.copy_as.mdc", "MdC").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy_as.unicode", "Plain Unicode").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy_as.unicode17", "Unicode V17").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy_as.svg", "SVG").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy_as.png", "PNG Image").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("edit.copy_size.small", "Size: Small (18 px)").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy_size.large", "Size: Large (45 px)").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy_size.wysiwyg", "Size: WYSIWYG").build(app)?)
        .build()?;

    let edit_menu = SubmenuBuilder::new(app, "Edit")
        .item(&MenuItemBuilder::with_id("edit.undo", "Undo").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.redo", "Redo").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("edit.cut", "Cut").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy", "Copy").build(app)?)
        .item(&copy_as_menu)
        .item(&MenuItemBuilder::with_id("edit.paste", "Paste").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.paste_plain_text", "Paste as Plain Text").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.delete", "Delete").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("edit.select_all", "Select All").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.select_current_line", "Select Current Line").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.select_current_page", "Select Current Page").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.deselect_all", "Deselect All").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("edit.find", "Find…").accelerator("CmdOrCtrl+F").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.find_next", "Find Next").accelerator("CmdOrCtrl+Shift+F").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.find_in_folder", "Find in Folder…").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("edit.find_command", "Find Command…").accelerator("CmdOrCtrl+Shift+K").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.preferences", "Preferences…").build(app)?)
        .build()?;

    let show_marks_menu = SubmenuBuilder::new(app, "Show Marks")
        .item(&MenuItemBuilder::with_id("view.toggle_kerning_marks", "Kerning Marks").build(app)?)
        .item(&MenuItemBuilder::with_id("view.toggle_tabs", "Tabs").build(app)?)
        .item(&MenuItemBuilder::with_id("view.toggle_line_breaks", "Line Breaks").build(app)?)
        .item(&MenuItemBuilder::with_id("view.toggle_zone_limits", "Zone Limits").build(app)?)
        .item(&MenuItemBuilder::with_id("view.toggle_page_limits", "Page Limits").build(app)?)
        .build()?;

    let arrows_menu = SubmenuBuilder::new(app, "Keyboard Arrows")
        .item(&MenuItemBuilder::with_id("view.arrows_visual", "Visual Direction").build(app)?)
        .item(&MenuItemBuilder::with_id("view.arrows_ltr", "Logical Left-to-Right").build(app)?)
        .item(&MenuItemBuilder::with_id("view.arrows_rtl", "Logical Right-to-Left").build(app)?)
        .build()?;

    let inner_cursor_item = CheckMenuItemBuilder::with_id("view.toggle_inner_cursor", "Inner Cursor")
        .accelerator("CmdOrCtrl+Shift+A")
        .checked(false)
        .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.inner_cursor_item.lock() {
            *guard = Some(inner_cursor_item.clone());
        }
    }

    let wrap_width_item =
        CheckMenuItemBuilder::with_id("view.toggle_wrap_width", "Wrap to Window Width")
            .checked(false)
            .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.wrap_width_item.lock() {
            *guard = Some(wrap_width_item.clone());
        }
    }

    let view_menu = SubmenuBuilder::new(app, "View")
        .item(&MenuItemBuilder::with_id("view.zoom_in", "Zoom In").accelerator("CmdOrCtrl+=").build(app)?)
        .item(&MenuItemBuilder::with_id("view.zoom_out", "Zoom Out").accelerator("CmdOrCtrl+-").build(app)?)
        .item(&MenuItemBuilder::with_id("view.zoom_actual", "Actual Size").accelerator("CmdOrCtrl+0").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("view.toggle_toolbar", "Toggle Toolbar").build(app)?)
        .item(&MenuItemBuilder::with_id("view.toggle_palette", "Toggle Hieroglyphic Palette").build(app)?)
        .item(&MenuItemBuilder::with_id("view.toggle_mdc_bar", "Toggle MdC / Model Panels").build(app)?)
        .separator()
        .item(&show_marks_menu)
        .item(&inner_cursor_item)
        .item(&wrap_width_item)
        .item(&arrows_menu)
        .build()?;

    let points_menu = SubmenuBuilder::new(app, "Points")
        .item(&MenuItemBuilder::with_id("insert.red_point", "Red Point (o)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.black_point", "Black Point (O)").build(app)?)
        .build()?;

    let shading_mark_menu = SubmenuBuilder::new(app, "Shading Mark")
        .item(&MenuItemBuilder::with_id("insert.shading.full", "Full (//)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.shading.horizontal", "Horizontal (h/)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.shading.vertical", "Vertical (v/)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.shading.quarter", "Quarter (/)").build(app)?)
        .build()?;

    let kerning_menu = SubmenuBuilder::new(app, "Kerning")
        .item(&MenuItemBuilder::with_id("insert.kerning.horizontal", "Horizontal (%hkern)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.kerning.vertical", "Vertical (%vkern)").build(app)?)
        .build()?;

    let tab_menu = SubmenuBuilder::new(app, "Tab")
        .item(&MenuItemBuilder::with_id("insert.tab", "Tab").accelerator("CmdOrCtrl+Alt+T").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.tab_next", "Move to Next Stop").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.tab_prev", "Move to Previous Stop").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("insert.tab_align.start", "Align Start").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.tab_align.center", "Align Center").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.tab_align.end", "Align End").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.tab_align.justify", "Justify").build(app)?)
        .build()?;

    let cartouche_variants_menu = SubmenuBuilder::new(app, "Cartouche Variants")
        .item(&MenuItemBuilder::with_id("insert.cartouche.c:1:1", "Start / Start (<1-…-1>)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.c:2:1", "End / Start (<2-…-1>)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.c:0:1", "Open / Start (<0-…-1>)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.c:1:0", "Start / Open (<1-…-0>)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.c:2:0", "End / Open (<2-…-0>)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.c:0:2", "Open / End (<0-…-2>)").build(app)?)
        .build()?;

    let serekh_variants_menu = SubmenuBuilder::new(app, "Serekh Variants")
        .item(&MenuItemBuilder::with_id("insert.cartouche.s:2:1", "Reversed Serekh (<s2-…-s1>)").build(app)?)
        .build()?;

    let hwt_variants_menu = SubmenuBuilder::new(app, "Hwt Variants")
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

    let cartouche_menu = SubmenuBuilder::new(app, "Cartouche")
        .item(&MenuItemBuilder::with_id("insert.cartouche.cartouche", "Cartouche").accelerator("CmdOrCtrl+Shift+C").build(app)?)
        .item(&cartouche_variants_menu)
        .item(&MenuItemBuilder::with_id("insert.cartouche.serekh", "Serekh").build(app)?)
        .item(&serekh_variants_menu)
        .item(&MenuItemBuilder::with_id("insert.cartouche.hwt", "Hwt").build(app)?)
        .item(&hwt_variants_menu)
        .item(&MenuItemBuilder::with_id("insert.cartouche.castle", "Enclosure (F)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.circular", "Circular Enclosure (G)").build(app)?)
        .build()?;

    let phil_erased = SubmenuBuilder::new(app, "Erased Signs ([[ / ]])")
        .item(&MenuItemBuilder::with_id("insert.philology.erased.start", "Start ([[)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.philology.erased.end", "End (]])").build(app)?)
        .build()?;
    let phil_editor = SubmenuBuilder::new(app, "Editor Addition ([& / &])")
        .item(&MenuItemBuilder::with_id("insert.philology.editor.start", "Start ([&)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.philology.editor.end", "End (&])").build(app)?)
        .build()?;
    let phil_superfluous = SubmenuBuilder::new(app, "Editor Superfluous ([{ / }])")
        .item(&MenuItemBuilder::with_id("insert.philology.superfluous.start", "Start ([{)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.philology.superfluous.end", "End (}])").build(app)?)
        .build()?;
    let phil_readable = SubmenuBuilder::new(app, "Previously Readable ([\" / \"])")
        .item(&MenuItemBuilder::with_id("insert.philology.readable.start", "Start ([\")").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.philology.readable.end", "End (\"]").build(app)?)
        .build()?;
    let phil_scribe = SubmenuBuilder::new(app, "Scribe Addition ([' / '])")
        .item(&MenuItemBuilder::with_id("insert.philology.scribe.start", "Start ([' )").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.philology.scribe.end", "End ('])").build(app)?)
        .build()?;
    let phil_minor = SubmenuBuilder::new(app, "Minor Addition ([( / )])")
        .item(&MenuItemBuilder::with_id("insert.philology.minor.start", "Start ([()").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.philology.minor.end", "End ())])").build(app)?)
        .build()?;
    let phil_dubious = SubmenuBuilder::new(app, "Dubious ([? / ?])")
        .item(&MenuItemBuilder::with_id("insert.philology.dubious.start", "Start ([?)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.philology.dubious.end", "End (?])").build(app)?)
        .build()?;
    let phil_arrows = SubmenuBuilder::new(app, "Arrows")
        .item(&MenuItemBuilder::with_id("insert.arrow.PF1", "Right Arrow (PF1)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.arrow.PF2", "Left Arrow (PF2)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.arrow.PF3", "Up Arrow (PF3)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.arrow.PF4", "Down Arrow (PF4)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.arrow.PF5", "Bidirectional Arrow (PF5)").build(app)?)
        .build()?;

    let philological_markers_menu = SubmenuBuilder::new(app, "Philological Markers")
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

    let input_mode_menu = SubmenuBuilder::new(app, "Input Mode")
        .item(&MenuItemBuilder::with_id("insert.mode.hieroglyphs", "Hieroglyphs").accelerator("CmdOrCtrl+Shift+H").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.mode.latin", "Latin").accelerator("CmdOrCtrl+Shift+L").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.mode.italic", "Italic").accelerator("CmdOrCtrl+I").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.mode.bold", "Bold").accelerator("CmdOrCtrl+B").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.mode.transliteration", "Transliteration").accelerator("CmdOrCtrl+T").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.mode.uppercase_transliteration", "Uppercase Transliteration").accelerator("CmdOrCtrl+Shift+T").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.mode.line_number", "Line Number").accelerator("CmdOrCtrl+J").build(app)?)
        .build()?;

    let insert_menu = SubmenuBuilder::new(app, "Insert")
        .item(&MenuItemBuilder::with_id("insert.choose_sign", "Choose Sign from List…").accelerator("CmdOrCtrl+U").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.choose_possibility", "Choose Possibility…").build(app)?)
        .item(&input_mode_menu)
        .separator()
        .item(&MenuItemBuilder::with_id("insert.space", "Space (..)").accelerator("CmdOrCtrl+P").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.half_space", "Half Space (.)").accelerator("CmdOrCtrl+Shift+P").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.line_break", "New Line (!)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.page_break", "New Page (!!)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.next_line_number", "Next Line Number").accelerator("CmdOrCtrl+Alt+L").build(app)?)
        .separator()
        .item(&points_menu)
        .item(&shading_mark_menu)
        .item(&kerning_menu)
        .item(&tab_menu)
        .separator()
        .item(&cartouche_menu)
        .item(&philological_markers_menu)
        .item(&MenuItemBuilder::with_id("insert.zone", "Zone…").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("insert.haplography", "Haplography…").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.lacuna", "Lacuna…").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.short_text", "Short Text…").build(app)?)
        .build()?;

    let size_menu = SubmenuBuilder::new(app, "Size")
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

    let philology_menu = SubmenuBuilder::new(app, "Philology")
        .item(&MenuItemBuilder::with_id("format.philology.erased", "Erased Signs ([[…]])").build(app)?)
        .item(&MenuItemBuilder::with_id("format.philology.superfluous", "Editor Superfluous ([{…}])").build(app)?)
        .item(&MenuItemBuilder::with_id("format.philology.readable", "Previously Readable ([\"…\"])").build(app)?)
        .item(&MenuItemBuilder::with_id("format.philology.scribe", "Scribe Addition (['…'])").build(app)?)
        .item(&MenuItemBuilder::with_id("format.philology.editor", "Editor Addition ([&…&])").build(app)?)
        .item(&MenuItemBuilder::with_id("format.philology.minor", "Minor Addition ([(…)])").build(app)?)
        .item(&MenuItemBuilder::with_id("format.philology.dubious", "Dubious ([?…?])").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("format.philology.markers", "Start/End Marker & Arrows…").build(app)?)
        .build()?;

    let align_start = CheckMenuItemBuilder::with_id("format.line_alignment.start", "Start")
        .checked(true)
        .build(app)?;
    let align_center = CheckMenuItemBuilder::with_id("format.line_alignment.center", "Centred")
        .checked(false)
        .build(app)?;
    let align_end = CheckMenuItemBuilder::with_id("format.line_alignment.end", "End")
        .checked(false)
        .build(app)?;
    let align_justify = CheckMenuItemBuilder::with_id("format.line_alignment.justify", "Justified")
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
    let line_alignment_menu = SubmenuBuilder::new(app, "Line Alignment")
        .item(&align_start)
        .item(&align_center)
        .item(&align_end)
        .item(&align_justify)
        .build()?;

    let word_menu = SubmenuBuilder::new(app, "Word and Grammar")
        .item(&MenuItemBuilder::with_id("format.word.inside", "Inside Word").build(app)?)
        .item(&MenuItemBuilder::with_id("format.word.end", "Word End (_)").build(app)?)
        .item(&MenuItemBuilder::with_id("format.word.sentence", "Sentence End (__)").build(app)?)
        .item(&MenuItemBuilder::with_id("format.word.grammar", "Toggle Grammar (=)").build(app)?)
        .build()?;

    let sign_flags_menu = SubmenuBuilder::new(app, "Sign Flags")
        .item(&MenuItemBuilder::with_id("format.flag.red", "Red Sign (\\red)").build(app)?)
        .item(&MenuItemBuilder::with_id("format.flag.wide", "Wide Sign (\\l)").build(app)?)
        .item(&MenuItemBuilder::with_id("format.flag.ignored", "Ignored Sign (\\i)").build(app)?)
        .build()?;

    let justify_item = CheckMenuItemBuilder::with_id("format.justify", "Justify")
        .checked(false)
        .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.justify_item.lock() {
            *guard = Some(justify_item.clone());
        }
    }

    let fill_tab_cell_item =
        CheckMenuItemBuilder::with_id("format.fill_tab_cell", "Fill the Tab Cell")
            .checked(false)
            .enabled(false)
            .build(app)?;
    if let Some(menu_state) = app.try_state::<AppMenuState>() {
        if let Ok(mut guard) = menu_state.fill_tab_cell_item.lock() {
            *guard = Some(fill_tab_cell_item.clone());
        }
    }

    let orient_horizontal = CheckMenuItemBuilder::with_id("format.orientation.horizontal", "Text in Lines")
        .checked(true)
        .build(app)?;
    let orient_vertical = CheckMenuItemBuilder::with_id("format.orientation.vertical", "Text in Columns")
        .checked(false)
        .build(app)?;
    let dir_ltr = CheckMenuItemBuilder::with_id("format.direction.ltr", "Left-to-Right Text")
        .checked(true)
        .build(app)?;
    let dir_rtl = CheckMenuItemBuilder::with_id("format.direction.rtl", "Right-to-Left Text")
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
    let document_format_menu = SubmenuBuilder::new(app, "Document Format")
        .item(&orient_horizontal)
        .item(&orient_vertical)
        .separator()
        .item(&dir_ltr)
        .item(&dir_rtl)
        .build()?;

    let format_menu = SubmenuBuilder::new(app, "Format")
        .item(&document_format_menu)
        .separator()
        .item(&MenuItemBuilder::with_id("format.reverse_sign", "Reverse Sign").build(app)?)
        .item(&justify_item)
        .item(&line_alignment_menu)
        .item(&size_menu)
        .item(&MenuItemBuilder::with_id("format.rotation", "Rotation…").build(app)?)
        .item(&sign_flags_menu)
        .separator()
        .item(&MenuItemBuilder::with_id("format.paint_red", "Paint in Red").accelerator("CmdOrCtrl+R").build(app)?)
        .item(&MenuItemBuilder::with_id("format.paint_black", "Paint in Black").accelerator("CmdOrCtrl+Shift+R").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("format.shade", "Shade").build(app)?)
        .item(&MenuItemBuilder::with_id("format.unshade", "Unshade").build(app)?)
        .item(&MenuItemBuilder::with_id("format.shading", "Shading…").build(app)?)
        .item(&MenuItemBuilder::with_id("format.sign_shading", "Sign Shading…").build(app)?)
        .separator()
        .item(&philology_menu)
        .item(&word_menu)
        .item(&fill_tab_cell_item)
        .build()?;

    let legacy_ligatures_menu = SubmenuBuilder::new(app, "Legacy Ligatures")
        .item(&MenuItemBuilder::with_id("group.ligature_elements", "Ligature Elements (&)").build(app)?)
        .item(&MenuItemBuilder::with_id("group.legacy_before", "Group Before Sign (^^^)").build(app)?)
        .item(&MenuItemBuilder::with_id("group.legacy_after", "Sign Before Group (&&&)").build(app)?)
        .build()?;

    let zone_group_menu = SubmenuBuilder::new(app, "Zone")
        .item(&MenuItemBuilder::with_id("group.edit_zone", "Edit Zone…").build(app)?)
        .item(&MenuItemBuilder::with_id("group.unwrap_zone", "Unwrap Zone").build(app)?)
        .item(&MenuItemBuilder::with_id("group.select_current_zone", "Select Current Zone").build(app)?)
        .item(&MenuItemBuilder::with_id("group.move_to_parent_zone", "Move to Parent Zone").build(app)?)
        .build()?;

    let group_menu = SubmenuBuilder::new(app, "Group")
        .item(&MenuItemBuilder::with_id("group.horizontal", "Group Horizontally").accelerator("CmdOrCtrl+H").build(app)?)
        .item(&MenuItemBuilder::with_id("group.vertical", "Group Vertically").accelerator("CmdOrCtrl+G").build(app)?)
        .item(&MenuItemBuilder::with_id("group.center_vertically", "Center Vertically").accelerator("CmdOrCtrl+Alt+C").build(app)?)
        .item(&MenuItemBuilder::with_id("group.insert", "Insert").build(app)?)
        .item(&MenuItemBuilder::with_id("group.ligature", "Ligature").accelerator("CmdOrCtrl+L").build(app)?)
        .item(&legacy_ligatures_menu)
        .item(&MenuItemBuilder::with_id("group.stack", "Stack").build(app)?)
        .item(&MenuItemBuilder::with_id("group.explode", "Explode").accelerator("CmdOrCtrl+Shift+E").build(app)?)
        .separator()
        .item(&zone_group_menu)
        .item(&MenuItemBuilder::with_id("group.edit_group", "Edit Group…").accelerator("CmdOrCtrl+Shift+G").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("group.add_to_glossary", "Add Selection to Glossary").build(app)?)
        .build()?;

    let window_menu = SubmenuBuilder::new(app, "Window")
        .item(&MenuItemBuilder::with_id("window.new", "New Window").build(app)?)
        .item(&PredefinedMenuItem::minimize(app, None)?)
        .item(&PredefinedMenuItem::maximize(app, None)?)
        .separator()
        .item(&MenuItemBuilder::with_id("window.glossary", "Glossary…").build(app)?)
        .item(&MenuItemBuilder::with_id("window.sign_info_editor", "Sign Information Editor…").build(app)?)
        .build()?;

    let help_menu = SubmenuBuilder::new(app, "Help")
        .item(&MenuItemBuilder::with_id("help.documentation", "JSesh Documentation").build(app)?)
        .item(&MenuItemBuilder::with_id("help.tutorials", "Tutorials").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("help.menu_guide", "Where Did My Menu Go?").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("help.about", "About JSesh").build(app)?)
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
