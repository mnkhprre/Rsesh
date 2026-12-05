//! JSesh Rust + Tauri 2 core library.
//!
//! Layered after `00_Documents/documentation/jsesh-package-dependencies.md`:
//! - `mdc`: Lexer, literal AST, recursive-descent parser, and `.gly` document header codec.
//! - `model`: Interpreted `HieroglyphicText` document model.
//! - `mdcreader`: `AstModelBuilder` bridging `mdc::ast` → `model`.
//! - `writer`: Canonical JSESH1 Manuel de Codage serializer (`MdCModelWriter`).
//! - `glyphs`: `GlyphIndexProvider` and Gardiner `SignDatabase`.
//! - `render`: Layout engine (`MDCView`), optical kerning/insertion, cartouche/symbol drawers, and native SVG generator.
//! - `export`: Native Unicode 17 (UAX #57), Vector PDF 1.4, RGBA PNG, and RTF 1.5 exporters.
//! - `search`: Parallel Rayon MdC corpus & folder search (`jseshSearch` port).
//! - `glossary`: Precomposed Egyptological glossary (`glossary.txt`).
//! - `preferences`: Desktop user preferences and recent-files persistence.
//! - `clipboard`: Native OS clipboard integration (`arboard`) for text, SVG, Unicode 17, and RGBA images.
//! - `menu`: Native OS menu bar (`tauri::menu`) following `ui-design.md`.
//! - `commands`: Tauri IPC bridge exposed to the WebView frontend.

pub mod clipboard;
pub mod commands;
pub mod export;
pub mod glossary;
pub mod glyphs;
pub mod mdc;
pub mod mdcreader;
pub mod menu;
pub mod model;
pub mod preferences;
pub mod render;
pub mod search;
pub mod writer;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let native_menu = menu::build_app_menu(app.handle())?;
            app.set_menu(native_menu)?;
            Ok(())
        })
        .on_menu_event(|app, event| {
            menu::handle_menu_event(app, event.id().as_ref());
        })
        .invoke_handler(tauri::generate_handler![
            commands::runtime_info,
            commands::lex_mdc,
            commands::parse_mdc,
            commands::build_mdc_model,
            commands::format_mdc_canonical,
            commands::layout_mdc,
            commands::render_mdc_svg,
            commands::export_unicode,
            commands::export_pdf_bytes,
            commands::export_pdf_file,
            commands::export_png_bytes,
            commands::export_png_file,
            commands::export_rtf,
            commands::export_rtf_file,
            commands::list_sign_families,
            commands::search_signs,
            commands::get_glyph_shape,
            commands::read_gly_document,
            commands::write_gly_document,
            commands::list_corpus_texts,
            commands::read_corpus_text,
            commands::list_templates,
            commands::read_template_text,
            commands::export_svg_file,
            commands::search_corpus_mdc,
            commands::search_folder_mdc,
            commands::glossary_list,
            commands::glossary_lookup,
            commands::glossary_add,
            commands::glossary_remove,
            commands::load_preferences,
            commands::save_preferences,
            commands::record_recent_file,
            commands::copy_to_clipboard_text,
            commands::copy_to_clipboard_unicode,
            commands::copy_to_clipboard_svg,
            commands::copy_to_clipboard_png,
            commands::open_new_window,
            commands::set_window_title_dirty,
        ])
        .run(tauri::generate_context!())
        .expect("error while running JSesh Tauri application");
}
