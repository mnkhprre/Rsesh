use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder, PredefinedMenuItem, SubmenuBuilder};
use tauri::Wry;

pub fn build_app_menu(app: &tauri::AppHandle) -> tauri::Result<Menu<Wry>> {
    let open_recent = SubmenuBuilder::new(app, "Open Recent")
        .item(&MenuItemBuilder::with_id("file.open_recent_hint", "Use File menu or toolbar for recent files").enabled(false).build(app)?)
        .build()?;

    let file_menu = SubmenuBuilder::new(app, "File")
        .item(&MenuItemBuilder::with_id("file.new", "New").accelerator("CmdOrCtrl+N").build(app)?)
        .item(&MenuItemBuilder::with_id("file.new_from_template", "New from Template…").build(app)?)
        .item(&MenuItemBuilder::with_id("file.open", "Open…").accelerator("CmdOrCtrl+O").build(app)?)
        .item(&open_recent)
        .separator()
        .item(&MenuItemBuilder::with_id("file.close", "Close").accelerator("CmdOrCtrl+W").build(app)?)
        .item(&MenuItemBuilder::with_id("file.save", "Save").accelerator("CmdOrCtrl+S").build(app)?)
        .item(&MenuItemBuilder::with_id("file.save_as", "Save As…").accelerator("CmdOrCtrl+Shift+S").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("file.export", "Export…").accelerator("CmdOrCtrl+Shift+B").build(app)?)
        .item(&MenuItemBuilder::with_id("file.export_again", "Export Again").accelerator("CmdOrCtrl+Shift+F1").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("file.document_settings", "Document Settings…").build(app)?)
        .item(&MenuItemBuilder::with_id("file.document_resources", "Document Resources…").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("file.browse_corpus", "Text Library ▸ Browse Corpus…").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("file.exit", "Exit").build(app)?)
        .build()?;

    let copy_as_menu = SubmenuBuilder::new(app, "Copy as")
        .item(&MenuItemBuilder::with_id("edit.copy_as.mdc", "MdC").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy_as.unicode", "Plain Unicode").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy_as.unicode17", "Unicode V17").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy_as.svg", "SVG").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy_as.png", "PNG Image").build(app)?)
        .build()?;

    let edit_menu = SubmenuBuilder::new(app, "Edit")
        .item(&MenuItemBuilder::with_id("edit.undo", "Undo").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.redo", "Redo").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("edit.cut", "Cut").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.copy", "Copy").build(app)?)
        .item(&copy_as_menu)
        .item(&MenuItemBuilder::with_id("edit.paste", "Paste").build(app)?)
        .item(&MenuItemBuilder::with_id("edit.delete", "Delete").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("edit.select_all", "Select All").build(app)?)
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
        .build()?;

    let arrows_menu = SubmenuBuilder::new(app, "Keyboard Arrows")
        .item(&MenuItemBuilder::with_id("view.arrows_visual", "Visual Direction").build(app)?)
        .item(&MenuItemBuilder::with_id("view.arrows_ltr", "Logical Left-to-Right").build(app)?)
        .item(&MenuItemBuilder::with_id("view.arrows_rtl", "Logical Right-to-Left").build(app)?)
        .build()?;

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
        .item(&MenuItemBuilder::with_id("view.toggle_wrap_lines", "Wrap Lines").build(app)?)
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

    let cartouche_menu = SubmenuBuilder::new(app, "Cartouche")
        .item(&MenuItemBuilder::with_id("insert.cartouche.cartouche", "Cartouche").accelerator("CmdOrCtrl+Shift+C").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.serekh", "Serekh").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.hwt", "Hwt").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.castle", "Enclosure").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.cartouche.circular", "Circular Enclosure").build(app)?)
        .build()?;

    let insert_menu = SubmenuBuilder::new(app, "Insert")
        .item(&MenuItemBuilder::with_id("insert.choose_sign", "Choose Sign from List…").accelerator("CmdOrCtrl+U").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("insert.space", "Space (..)").accelerator("CmdOrCtrl+P").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.half_space", "Half Space (.)").accelerator("CmdOrCtrl+Shift+P").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.line_break", "New Line (!)").build(app)?)
        .item(&MenuItemBuilder::with_id("insert.page_break", "New Page (!!)").build(app)?)
        .separator()
        .item(&points_menu)
        .item(&shading_mark_menu)
        .item(&kerning_menu)
        .item(&tab_menu)
        .separator()
        .item(&cartouche_menu)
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
        .build()?;

    let word_menu = SubmenuBuilder::new(app, "Word and Grammar")
        .item(&MenuItemBuilder::with_id("format.word.inside", "Inside Word").build(app)?)
        .item(&MenuItemBuilder::with_id("format.word.end", "Word End (_)").build(app)?)
        .item(&MenuItemBuilder::with_id("format.word.sentence", "Sentence End (__)").build(app)?)
        .item(&MenuItemBuilder::with_id("format.word.grammar", "Toggle Grammar (=)").build(app)?)
        .build()?;

    let format_menu = SubmenuBuilder::new(app, "Format")
        .item(&MenuItemBuilder::with_id("format.reverse_sign", "Reverse Sign").build(app)?)
        .item(&size_menu)
        .item(&MenuItemBuilder::with_id("format.rotation", "Rotation…").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("format.paint_red", "Paint in Red").accelerator("CmdOrCtrl+R").build(app)?)
        .item(&MenuItemBuilder::with_id("format.paint_black", "Paint in Black").accelerator("CmdOrCtrl+Shift+R").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("format.shade", "Shade").build(app)?)
        .item(&MenuItemBuilder::with_id("format.unshade", "Unshade").build(app)?)
        .item(&MenuItemBuilder::with_id("format.shading", "Shading…").build(app)?)
        .separator()
        .item(&philology_menu)
        .item(&word_menu)
        .item(&MenuItemBuilder::with_id("format.fill_tab_cell", "Fill the Tab Cell").build(app)?)
        .build()?;

    let group_menu = SubmenuBuilder::new(app, "Group")
        .item(&MenuItemBuilder::with_id("group.horizontal", "Group Horizontally").accelerator("CmdOrCtrl+H").build(app)?)
        .item(&MenuItemBuilder::with_id("group.vertical", "Group Vertically").accelerator("CmdOrCtrl+G").build(app)?)
        .item(&MenuItemBuilder::with_id("group.ligature", "Ligature").accelerator("CmdOrCtrl+L").build(app)?)
        .item(&MenuItemBuilder::with_id("group.stack", "Stack").build(app)?)
        .item(&MenuItemBuilder::with_id("group.explode", "Explode").accelerator("CmdOrCtrl+Shift+E").build(app)?)
        .separator()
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
