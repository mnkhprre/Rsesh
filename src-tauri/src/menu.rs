//! Native OS menu bar built with `tauri::menu` following `00_Documents/documentation/ui-design.md`.
//!
//! Organizes all desktop commands across the 8 top-level menus:
//! `File · Edit · View · Insert · Format · Group · Window · Help`.
//! Menu activations emit `"jsesh-menu-command"` to the focused WebView window.

use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder, PredefinedMenuItem, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Manager, Wry};

pub const MENU_EVENT_NAME: &str = "jsesh-menu-command";

pub fn build_app_menu(app: &AppHandle<Wry>) -> tauri::Result<Menu<Wry>> {
    let file_menu = SubmenuBuilder::new(app, "File")
        .item(
            &MenuItemBuilder::with_id("file.new", "New Document")
                .accelerator("CmdOrCtrl+N")
                .build(app)?,
        )
        .item(
            &MenuItemBuilder::with_id("file.newWindow", "New Window")
                .accelerator("CmdOrCtrl+Shift+N")
                .build(app)?,
        )
        .item(&MenuItemBuilder::with_id("file.templates", "New from Template…").build(app)?)
        .item(
            &MenuItemBuilder::with_id("file.open", "Open .gly File…")
                .accelerator("CmdOrCtrl+O")
                .build(app)?,
        )
        .item(&MenuItemBuilder::with_id("file.corpus", "Browse Text Corpus…").build(app)?)
        .separator()
        .item(
            &MenuItemBuilder::with_id("file.saveGly", "Save as .gly")
                .accelerator("CmdOrCtrl+S")
                .build(app)?,
        )
        .separator()
        .item(&MenuItemBuilder::with_id("file.exportSvg", "Export SVG…").build(app)?)
        .item(&MenuItemBuilder::with_id("file.exportPdf", "Export Vector PDF…").build(app)?)
        .item(&MenuItemBuilder::with_id("file.exportPng", "Export PNG…").build(app)?)
        .item(&MenuItemBuilder::with_id("file.exportRtf", "Export RTF…").build(app)?)
        .separator()
        .item(&PredefinedMenuItem::quit(app, Some("Quit JSesh"))?)
        .build()?;

    let edit_menu = SubmenuBuilder::new(app, "Edit")
        .item(
            &MenuItemBuilder::with_id("edit.undo", "Undo")
                .accelerator("CmdOrCtrl+Z")
                .build(app)?,
        )
        .item(
            &MenuItemBuilder::with_id("edit.redo", "Redo")
                .accelerator("CmdOrCtrl+Shift+Z")
                .build(app)?,
        )
        .separator()
        .item(&MenuItemBuilder::with_id("edit.copyMdc", "Copy as MdC").build(app)?)
        .item(
            &MenuItemBuilder::with_id("edit.copyUnicode", "Copy as Unicode 17 (UAX #57)")
                .build(app)?,
        )
        .item(&MenuItemBuilder::with_id("edit.copySvg", "Copy as SVG").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copyPng", "Copy as PNG Image").build(app)?)
        .separator()
        .item(
            &MenuItemBuilder::with_id("edit.findInCorpus", "Find in Corpus / Folder…")
                .accelerator("CmdOrCtrl+Shift+F")
                .build(app)?,
        )
        .item(
            &MenuItemBuilder::with_id("edit.findCommand", "Find Command…")
                .accelerator("CmdOrCtrl+Shift+K")
                .build(app)?,
        )
        .build()?;

    let view_menu = SubmenuBuilder::new(app, "View")
        .item(
            &MenuItemBuilder::with_id("view.zoomIn", "Zoom In")
                .accelerator("CmdOrCtrl+=")
                .build(app)?,
        )
        .item(
            &MenuItemBuilder::with_id("view.zoomOut", "Zoom Out")
                .accelerator("CmdOrCtrl+-")
                .build(app)?,
        )
        .item(
            &MenuItemBuilder::with_id("view.zoomReset", "Actual Size")
                .accelerator("CmdOrCtrl+0")
                .build(app)?,
        )
        .separator()
        .item(&MenuItemBuilder::with_id("view.togglePalette", "Toggle Sign Palette").build(app)?)
        .item(&MenuItemBuilder::with_id("view.toggleWrap", "Toggle Wrap Lines").build(app)?)
        .item(
            &MenuItemBuilder::with_id("view.toggleMarks", "Show Kerning & Tab Marks")
                .build(app)?,
        )
        .build()?;

    let insert_menu = SubmenuBuilder::new(app, "Insert")
        .item(
            &MenuItemBuilder::with_id("insert.cartouche", "Cartouche")
                .accelerator("CmdOrCtrl+Shift+C")
                .build(app)?,
        )
        .item(&MenuItemBuilder::with_id("insert.linebreak", "New Line (!)") .build(app)?)
        .item(&MenuItemBuilder::with_id("insert.tab", "Dynamic Tab (%tab)").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("insert.space", "Full Space (..)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.halfSpace", "Half Space (.)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.shade", "Full Shading (//)").build(app)?)
        .build()?;

    let format_menu = SubmenuBuilder::new(app, "Format")
        .item(&MenuItemBuilder::with_id("format.red", "Toggle Red Ink ($r)").build(app)?)
        .item(&MenuItemBuilder::with_id("format.canonical", "Format Canonical MdC").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("format.ltr", "Direction: Left to Right").build(app)?)
        .item(&MenuItemBuilder::with_id("format.rtl", "Direction: Right to Left").build(app)?)
        .item(&MenuItemBuilder::with_id("format.horizontal", "Orientation: Lines").build(app)?)
        .item(&MenuItemBuilder::with_id("format.vertical", "Orientation: Columns").build(app)?)
        .build()?;

    let group_menu = SubmenuBuilder::new(app, "Group")
        .item(&MenuItemBuilder::with_id("group.stack", "Group Vertically (:)").build(app)?)
        .item(&MenuItemBuilder::with_id("group.juxtapose", "Group Horizontally (*)").build(app)?)
        .item(&MenuItemBuilder::with_id("group.ligature", "Ligature (&)").build(app)?)
        .separator()
        .item(
            &MenuItemBuilder::with_id("group.addToGlossary", "Add Selection to Glossary…")
                .build(app)?,
        )
        .build()?;

    let window_menu = SubmenuBuilder::new(app, "Window")
        .item(&MenuItemBuilder::with_id("window.tabMdc", "Show MdC Editor").build(app)?)
        .item(&MenuItemBuilder::with_id("window.tabAst", "Show Rust/MdC AST Inspector").build(app)?)
        .item(&MenuItemBuilder::with_id("window.tabCorpus", "Show Corpus & Templates").build(app)?)
        .item(&MenuItemBuilder::with_id("window.tabSearch", "Show Corpus Search").build(app)?)
        .item(&MenuItemBuilder::with_id("window.tabGlossary", "Show Glossary").build(app)?)
        .item(&MenuItemBuilder::with_id("window.tabRoadmap", "Show Rust + Tauri Roadmap").build(app)?)
        .separator()
        .item(&PredefinedMenuItem::minimize(app, None)?)
        .build()?;

    let help_menu = SubmenuBuilder::new(app, "Help")
        .item(&MenuItemBuilder::with_id("window.tabRoadmap", "Rust + Tauri Port Roadmap").build(app)?)
        .item(&MenuItemBuilder::with_id("help.loadDemo", "Load Royal Titulary Demo").build(app)?)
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

/// Dispatches a native OS menu click to the currently focused WebView window (or all windows).
pub fn handle_menu_event(app: &AppHandle<Wry>, id: &str) {
    if let Some((_, focused)) = app
        .webview_windows()
        .into_iter()
        .find(|(_, w)| w.is_focused().unwrap_or(false))
    {
        let _ = focused.emit(MENU_EVENT_NAME, id);
    } else {
        let _ = app.emit(MENU_EVENT_NAME, id);
    }
}
