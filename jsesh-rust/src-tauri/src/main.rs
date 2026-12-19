#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod documents;
mod editor_commands;
mod export_commands;
mod font_metrics;
mod menu;
mod palette_commands;
mod signs;
mod state;

use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager};



fn main() {
    let sign_db =
        state::shared_sign_database().expect("failed to initialize sign database");
    let startup_file = state::parse_startup_file_arg(std::env::args().skip(1));
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_persisted_scope::init())
        .manage(menu::AppMenuState::default())
        .manage(state::StartupFileState(Mutex::new(startup_file)))
        .menu(menu::build_app_menu)
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            if id == "window.new" {
                let _ = state::open_new_document_window(app);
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
            let palette_storage =
                palette_commands::FilePaletteStorage::load(directory.join("palette.json"))
                    .map_err(|error| {
                        std::io::Error::new(std::io::ErrorKind::InvalidData, error)
                    })?;
            let _ = app.manage(palette_commands::PaletteStorageState(Arc::new(
                palette_storage,
            )));
            let path = directory.join("glossary.txt");
            let legacy_path = state::legacy_glossary_path(&app.path().home_dir()?);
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
            let _ = app.manage(state::GlossaryState {
                path,
                glossary: Arc::new(Mutex::new(glossary)),
            });
            Ok(())
        })
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::Focused(true) => {
                if let Some(mgr) = window.try_state::<state::EditorManagerState>() {
                    if let Ok(guard) = mgr.0.lock() {
                        if let Some(win_state) = guard.get(window.label()) {
                            editor_commands::sync_editor_menus(window.app_handle(), win_state);
                        }
                    }
                }
            }
            tauri::WindowEvent::Destroyed => {
                if let Some(mgr) = window.try_state::<state::EditorManagerState>() {
                    if let Ok(mut guard) = mgr.0.lock() {
                        guard.remove(window.label());
                    }
                }
                if let Some(mgr) = window.try_state::<palette_commands::PaletteControllerManager>()
                {
                    if let Ok(mut guard) = mgr.0.lock() {
                        guard.remove(window.label());
                    }
                }
            }
            _ => {}
        })
        .manage(state::SignDatabaseState(sign_db))
        .manage(state::GlyphProviderState(Mutex::new(
            state::GlyphProviderCache::default(),
        )))
        .manage(state::EditorManagerState::default())
        .manage(palette_commands::PaletteControllerManager::default())
        .manage(std::sync::Mutex::new(jsesh_rust::DocumentState::new()))
        .manage(Mutex::new(
            jsesh_rust::SignInfoModel::from_codes(Vec::new()),
        ))
        .invoke_handler(tauri::generate_handler![
            state::get_glossary_entries,
            state::add_glossary_entry,
            state::remove_glossary_entry,
            editor_commands::parse_mdc_command,
            editor_commands::create_empty_document_command,
            editor_commands::add_hieroglyph_command,
            editor_commands::remove_hieroglyph_command,
            signs::get_sign_info,
            signs::list_sign_info,
            signs::get_system_sign_descriptions_xml,
            signs::load_system_sign_info_snapshot,
            signs::parse_sign_info_xml_command,
            signs::export_sign_info_xml_command,
            signs::search_signs,
            signs::list_sign_families,
            signs::list_basic_hieroglyph_groups,
            signs::list_signs_for_family,
            signs::get_glyph_shape,
            signs::render_sign_glyphs_batch,
            signs::sync_sign_info_editor_model,
            signs::get_sign_info_editor_model,
            palette_commands::apply_palette_action,
            signs::get_element_type,
            editor_commands::undo_command,
            editor_commands::redo_command,
            editor_commands::can_undo_command,
            editor_commands::can_redo_command,
            export_commands::render_to_svg,
            export_commands::render_mdc_to_svg,
            export_commands::render_mdc_batch_to_svg,
            export_commands::export_to_unicode,
            export_commands::export_to_png_base64,
            export_commands::export_document_file,
            export_commands::quick_pdf_export_command,
            state::open_new_window,
            documents::read_gly_file_content,
            documents::open_gly_bytes_command,
            documents::default_document_settings_command,
            documents::prepare_gly_save_command,
            documents::save_gly_file_command,
            documents::import_document_file_command,
            documents::import_document_bytes_command,
            documents::parse_document_settings_command,
            documents::apply_document_settings_command,
            documents::list_embedded_signs_command,
            documents::add_embedded_sign_from_svg_command,
            documents::add_embedded_sign_svg_content_command,
            documents::update_embedded_sign_command,
            documents::count_embedded_sign_uses_command,
            documents::export_all_embedded_signs_command,
            documents::remove_embedded_sign_command,
            documents::inspect_import_signs_command,
            documents::save_imported_sign_to_folder_command,
            documents::list_corpus_files_command,
            documents::list_templates_command,
            documents::search_mdc_in_folder_command,
            editor_commands::strip_jsesh_header_command,
            editor_commands::editor_set_mdc,
            editor_commands::editor_set_options,
            editor_commands::editor_render,
            editor_commands::editor_set_viewport,
            editor_commands::editor_handle_key,
            editor_commands::editor_mouse_down,
            editor_commands::editor_context_menu,
            editor_commands::editor_command,
            editor_commands::editor_mutate,
            editor_commands::editor_get_selected_mdc,
            editor_commands::editor_get_target_group_mdc,
            editor_commands::editor_get_current_zone,
            editor_commands::parse_group_for_visual_editor_command,
            editor_commands::serialize_group_from_visual_editor_command,
            editor_commands::editor_find_in_document,
            editor_commands::editor_reset_find,
            editor_commands::editor_prepare_possibilities,
            editor_commands::editor_select_possibility,
            editor_commands::editor_prepare_or_group_insertion,
            editor_commands::editor_select_insertion,
            editor_commands::editor_select_insertion_direction,
            editor_commands::editor_change_insertion_enlargement,
            editor_commands::editor_cancel_insertion,
            documents::export_text_library_command,
            export_commands::copy_formatted_to_clipboard_command,
            export_commands::editor_copy_to_clipboard_command,
            editor_commands::editor_paste_from_clipboard,
            font_metrics::font_metrics_targets,
            font_metrics::set_font_metrics,
            state::open_external_url_command,
            state::get_startup_file_command,
            state::sync_recent_files_command,
            editor_commands::sync_ui_menus_command,
            state::get_ui_labels_command,
            state::set_ui_locale_command,
            state::exit_application_command
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application")
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    use crate::documents::*;
    use crate::editor_commands::*;
    use crate::export_commands::*;
    use crate::signs::*;
    use crate::state::*;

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

        let png_b64 = export_to_png_base64_helper(&*provider, "A1-G17", Some(1.0), None, None, None, None)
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
        header_props.push((jsesh_rust::SIGN_ID_MAX_KEY.to_string(), "2".to_string()));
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
        let header_lines: Vec<_> = updated.lines().collect();
        let header_index = |key: &str| {
            header_lines
                .iter()
                .position(|line| line.starts_with(&format!("++{key} ")))
                .expect("header property")
        };
        assert!(header_index("JSesh_unit") < header_index(jsesh_rust::SIGN_ID_MAX_KEY));
        assert!(
            header_index(jsesh_rust::SIGN_ID_MAX_KEY)
                < header_index("JSesh_max_embedded_sign_id")
        );
        // Like Java's `TreeMap`: the signs before the maximum id.
        assert!(
            header_index("JSesh_embedded_sign_sign1")
                < header_index("JSesh_max_embedded_sign_id")
        );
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
    fn the_editor_draws_the_part_of_a_large_text_it_shows() {
        let sign_db = shared_sign_database().expect("sign database");
        let cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", Arc::clone(&sign_db), None);
        let mdc = vec!["A1-G17-N35-D21-!"; 400].concat();
        assert!(win.session.set_mdc(&mdc, false));
        let whole = build_editor_snapshot(win, true, &cache, data_dir.clone())
            .expect("whole")
            .svg
            .expect("svg");
        assert!(win.drawn_region.is_none(), "all is drawn before the editor tells what it shows");

        let shown = jsesh_rust::render::view::Rect::new(0.0, 0.0, 800.0, 600.0);
        let first = set_editor_viewport(win, shown, &cache, data_dir.clone()).expect("viewport");
        assert!(first.is_none(), "the whole text is already drawn");

        // After an edit, only the part around what is shown is drawn.
        win.session.insert_sign("A1");
        let part = build_editor_snapshot(win, true, &cache, data_dir.clone())
            .expect("part")
            .svg
            .expect("svg");
        let header = |svg: &str| svg[..svg.find('>').unwrap()].to_string();
        assert!(part.len() * 5 < whole.len());

        // Scrolling a little stays within what was drawn; scrolling far
        // draws another part.
        let near = jsesh_rust::render::view::Rect::new(0.0, 300.0, 800.0, 600.0);
        assert!(set_editor_viewport(win, near, &cache, data_dir.clone()).expect("near").is_none());
        let far = jsesh_rust::render::view::Rect::new(0.0, 8000.0, 800.0, 600.0);
        let other = set_editor_viewport(win, far, &cache, data_dir.clone())
            .expect("far")
            .expect("another part is drawn");
        assert_eq!(header(&other), header(&part), "both have the size of the whole text");
        assert_ne!(other, part);
        assert!(other.len() * 5 < whole.len());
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
        assert_eq!(empty_snap.caret_boxes, vec![empty_snap.caret_area]);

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
            None,
            Some(true),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect("export html");
        let html = std::fs::read_to_string(&html_out).expect("read html");
        assert!(html.contains("<!DOCTYPE html>"));
        assert!(html.contains("M 1 1 L 19 1 L 10 19 Z"));

        let b64 = export_to_png_base64_helper(&*provider, "A1", Some(1.0), None, None, None, None)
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
            None,
            Some("Test PDF".to_string()),
            Some("JSesh tester".to_string()),
            Some("hieroglyphs, MdC".to_string()),
            Some("LETTER".to_string()),
            Some(false),
            Some(false),
            None,
            None,
            None,
        )
        .expect("export pdf");

        let pdf_bytes = std::fs::read(&pdf_path).expect("read exported pdf");
        let pdf_text = String::from_utf8_lossy(&pdf_bytes);
        assert!(pdf_text.contains("/Title (Test PDF)"));
        assert!(pdf_text.contains("/Author (JSesh tester)"));
        assert!(pdf_text.contains("/Keywords (hieroglyphs, MdC)"));
        assert!(pdf_text.contains("/MediaBox [0 0 612 792]"));
        assert!(!pdf_text.contains("(1) Tj"));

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
            None,
            Some(true),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect("export eps");
        let eps_content = std::fs::read_to_string(&eps_path).expect("read eps");
        assert!(eps_content.starts_with("%!PS-Adobe-3.0 EPSF-3.0"));

        // Quick PDF sequential naming
        let q1 = quick_pdf_export_helper(&*provider, &temp_dir, "A1", Some(18.0), None, None).expect("q1");
        let q2 = quick_pdf_export_helper(&*provider, &temp_dir, "G17", Some(18.0), None, None).expect("q2");
        assert!(q1.ends_with("jsesh000001.pdf"));
        assert!(q2.ends_with("jsesh000002.pdf"));
        assert!(Path::new(&q1).exists());
        assert!(Path::new(&q2).exists());
        let quick_pdf_bytes = std::fs::read(&q1).expect("read quick pdf");
        let quick_pdf = String::from_utf8_lossy(&quick_pdf_bytes);
        assert!(quick_pdf.contains("/Count 1"));
        assert!(!quick_pdf.contains("/MediaBox [0 0 595.28 841.89]"));

        // Embedded signs add/update/count/export-all
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 18"><path d="M 0 0 H 12 V 18 H 0 Z"/></svg>"#;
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
        let (pdf_kind, pdf_bytes) = render_clipboard_bytes(
            &*provider,
            "pdf",
            "A1-G17",
            Some(18.0),
            None,
            None,
            None,
            None,
        )
        .expect("pdf clip");
        assert_eq!(pdf_kind, "pdf");
        assert!(pdf_bytes.starts_with(b"%PDF-"));

        let (rtf_kind, rtf_bytes) = render_clipboard_bytes(
            &*provider,
            "rtf",
            "A1-G17",
            Some(18.0),
            None,
            None,
            None,
            None,
        )
        .expect("rtf clip");
        assert_eq!(rtf_kind, "rtf");
        assert!(rtf_bytes.starts_with(b"{\\rtf"));
        assert!(render_clipboard_bytes(&*provider, "exe", "A1", None, None, None, None, None).is_err());

        // Clipboard RTF respects granularity + respectTextLayout for RTL documents.
        let (_, rtl_respect_on) = render_clipboard_bytes(
            &*provider,
            "rtf",
            "++JSesh_dir rl +s\nA1-G17",
            Some(18.0),
            None,
            None,
            Some("picture-per-cadrat".to_string()),
            Some(true),
        )
        .expect("rtf rtl respect on");
        let (_, rtl_respect_off) = render_clipboard_bytes(
            &*provider,
            "rtf",
            "++JSesh_dir rl +s\nA1-G17",
            Some(18.0),
            None,
            None,
            Some("picture-per-cadrat".to_string()),
            Some(false),
        )
        .expect("rtf rtl respect off");
        assert_eq!(
            String::from_utf8_lossy(&rtl_respect_on).matches("\\pict\\pngblip").count(),
            1
        );
        assert_eq!(
            String::from_utf8_lossy(&rtl_respect_off).matches("\\pict\\pngblip").count(),
            2
        );

        assert_eq!(
            validate_external_url("https://jsesh.qenherkhopeshef.org/tutorials").unwrap(),
            "https://jsesh.qenherkhopeshef.org/tutorials"
        );
        assert!(validate_external_url("file:///etc/passwd").is_err());
        assert!(validate_external_url("https://evil.example/a b").is_err());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn editor_does_not_soft_wrap_to_the_window_width() {
        let sign_db = shared_sign_database().expect("sign database");
        let cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", sign_db, None);

        assert!(win
            .session
            .set_mdc("A1-A2-G17-N35-X1-Q3-D21-D4-M17-V30-S29-I9", false));
        build_editor_snapshot(win, true, &cache, data_dir).expect("editor snapshot");

        let (view, _) = win.cached_layout.as_ref().expect("cached editor layout");
        let soft_line_breaks = view
            .subviews
            .iter()
            .filter(|view| {
                matches!(
                    view.model,
                    jsesh_rust::render::view::ViewModel::LineBreak(_)
                )
            })
            .count();
        assert_eq!(soft_line_breaks, 0);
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
        assert!(svg.contains("nj</text>"));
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
            None,
            win.font_preferences.clone(),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect("export svg");
        let exported_svg = std::fs::read_to_string(&svg_path).expect("read svg");
        assert!(exported_svg.contains("Georgia"));
        assert!(!exported_svg.contains("CharisSIL"));
        assert!(exported_svg.contains("nj</text>"));

        let (_, rtf_bytes) = render_clipboard_bytes(
            &*provider,
            "rtf",
            "+lanj+s",
            Some(18.0),
            Some(jsesh_rust::render::style::FontPreferences {
                base_font: Some("Courier".to_string()),
                ..Default::default()
            }),
            None,
            None,
            None,
        )
        .expect("rtf");
        let rtf_str = String::from_utf8_lossy(&rtf_bytes);
        assert!(rtf_str.contains("Courier"));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn basic_hieroglyph_groups_match_gardiner_families_and_shape_lists() {
        let sign_db = shared_sign_database().expect("sign database");
        let groups =
            crate::signs::list_basic_hieroglyph_groups_helper(&*sign_db).expect("groups");
        assert_eq!(groups.len(), 32);
        assert_eq!(groups[0].id, "A");
        assert_eq!(groups[0].label, "A. Man and his occupations");
        assert_eq!(groups[0].codes.len(), 58);
        assert_eq!(groups[0].codes[0], "A1");
        assert_eq!(groups[0].codes[1], "A2");
        assert_eq!(groups[0].codes[9], "A10");
        assert_eq!(groups[28].id, "NL");
        assert_eq!(groups[29].id, "TALL NARROW");
        assert_eq!(groups[29].label, "Tall Narrow Signs");
        assert!(!groups[29].codes.is_empty());
        assert_eq!(groups[30].id, "LOW BROAD");
        assert_eq!(groups[30].label, "Low Broad Signs");
        assert!(!groups[30].codes.is_empty());
        assert_eq!(groups[31].id, "LOW NARROW");
        assert_eq!(groups[31].label, "Low Narrow Signs");
        assert!(!groups[31].codes.is_empty());
    }

    #[test]
    fn non_mutating_justify_updates_snapshot_and_exports_without_mutating_mdc() {
        let sign_db = shared_sign_database().expect("sign database");
        let cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", sign_db, None);

        let body = "A1-G17-N35-X1-!\nA1-A2-G17-N35-X1-D21-D4";
        assert!(win.session.set_mdc(body, false));
        let plain_snap =
            build_editor_snapshot(win, true, &cache, data_dir.clone()).expect("plain snap");
        assert!(!plain_snap.justified);
        assert_eq!(plain_snap.state.mdc, body);
        assert!(!plain_snap.state.mdc.contains("[align=justify]"));

        win.justified = true;
        let justified_snap =
            build_editor_snapshot(win, true, &cache, data_dir.clone()).expect("justified snap");
        assert!(justified_snap.justified);
        assert_eq!(justified_snap.state.mdc, body);
        assert!(!justified_snap.state.mdc.contains("[align=justify]"));
        assert_ne!(plain_snap.svg, justified_snap.svg);

        let provider = {
            let mut guard = cache.lock().unwrap();
            guard.get_or_load(data_dir, None).expect("load provider")
        };
        let temp_dir =
            std::env::temp_dir().join(format!("jsesh-justify-ipc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).expect("mkdir");

        let plain_svg_path = temp_dir.join("plain.svg");
        let just_svg_path = temp_dir.join("just.svg");
        export_document_file_helper(
            &*provider,
            body,
            &plain_svg_path,
            Some("svg".to_string()),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(false),
            None,
            None,
        )
        .expect("export plain svg");
        export_document_file_helper(
            &*provider,
            body,
            &just_svg_path,
            Some("svg".to_string()),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(true),
            None,
            None,
        )
        .expect("export justified svg");
        assert_ne!(
            std::fs::read_to_string(&plain_svg_path).expect("plain svg"),
            std::fs::read_to_string(&just_svg_path).expect("just svg")
        );

        let (_, plain_rtf) = render_clipboard_bytes(
            &*provider,
            "rtf",
            body,
            Some(18.0),
            None,
            Some(false),
            None,
            None,
        )
        .expect("plain rtf");
        let (_, just_rtf) = render_clipboard_bytes(
            &*provider,
            "rtf",
            body,
            Some(18.0),
            None,
            Some(true),
            None,
            None,
        )
        .expect("just rtf");
        assert_ne!(plain_rtf, just_rtf);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn document_settings_and_embedded_signs_preserve_1_0_and_custom_headers() {
        let original = concat!(
            "++JSesh_Info 1.0 +s\n",
            "++JSesh_custom_prop foo +s\n",
            "++JSesh_dir lr +s\n",
            "A1-G17"
        );
        let (parsed_props, body) = jsesh_rust::parse_jsesh_header(original);
        assert_eq!(body, "A1-G17");
        let roundtripped = format!("{}{}", jsesh_rust::write_jsesh_header(&parsed_props), body);
        assert!(roundtripped.contains("++JSesh_Info 1.0 +s"));
        assert!(roundtripped.contains("++JSesh_custom_prop foo +s"));

        let mut prefs = parse_document_settings_helper(original);
        prefs.settings.set(
            "dir",
            jsesh_rust::layout_settings::SettingValue::Direction(
                jsesh_rust::layout_settings::LayoutDirection::RightToLeft,
            ),
        );
        let settings_updated = apply_document_settings_helper(original, &prefs);
        assert!(settings_updated.contains("++JSesh_Info 2.0 +s"));
        assert!(settings_updated.contains("++JSesh_custom_prop foo +s"));
        assert!(settings_updated.contains("++JSesh_dir rl +s"));

        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 18"><path d="M 0 0 H 12 V 18 H 0 Z"/></svg>"#;
        let added = add_embedded_sign_from_svg_bytes_helper(
            original,
            svg.as_bytes(),
            Some("A1"),
            "Custom",
        )
        .expect("add embedded sign");
        assert!(added.raw_text.contains("++JSesh_Info 2.0 +s"));
        assert!(added.raw_text.contains("++JSesh_custom_prop foo +s"));
        assert!(added.raw_text.contains("++JSesh_embedded_sign_sign1"));
    }

    #[test]
    fn tauri_gly_hie_open_recovery_and_save_parity() {
        let sign_db = shared_sign_database().expect("sign database");
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", Arc::clone(&sign_db), None);

        let temp_dir =
            std::env::temp_dir().join(format!("jsesh-gly-ipc-parity-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).expect("mkdir");

        // 1. Open .hie with ISO-8859-1 and Tksesh philology brackets
        let hie_path = temp_dir.join("legacy.hie");
        let hie_bytes = jsesh_rust::encode_iso_8859_1("[[-A1-]]-+lCafé+s\n");
        std::fs::write(&hie_path, &hie_bytes).expect("write hie");
        let loaded_hie =
            read_gly_file_content(hie_path.to_string_lossy().to_string()).expect("read hie");
        assert_eq!(loaded_hie.dialect, jsesh_rust::MdcDialect::Tksesh);
        assert!(!loaded_hie.philology_is_sign);
        assert_eq!(loaded_hie.encoding, "ISO-8859-1");
        assert_eq!(loaded_hie.suggested_extension, "hie");
        assert!(loaded_hie.body.contains("Café"));

        let outcome = win.session.set_document_mdc(
            &loaded_hie.body,
            loaded_hie.dialect,
            loaded_hie.philology_is_sign,
            None,
            true,
            false,
        );
        assert!(outcome.applied);
        assert!(!outcome.had_parse_errors);
        win.dialect = loaded_hie.dialect;
        win.philology_is_sign = loaded_hie.philology_is_sign;
        apply_header_properties(win, &loaded_hie.header);

        // Save back as .hie (keeps ISO-8859-1, no header). Like Java's
        // MDCDocumentWriter, editorial marks are written as signs: ([[-A1-]]).
        let saved_hie =
            save_gly_file_helper(win, &hie_path.to_string_lossy(), None).expect("save hie");
        assert_eq!(saved_hie.extension, "hie");
        assert_eq!(saved_hie.encoding, "ISO-8859-1");
        assert!(saved_hie.header.is_empty());
        assert!(saved_hie.raw_text.starts_with("([[-A1-]])"));

        // 2. Numbering sign IDs promotes .hie -> .gly with UTF-8 + JSesh_max_sign_id
        let num_res = jsesh_rust::editor::number_sign_ids(&mut win.session);
        assert!(num_res.applied);
        sync_header_sign_id_property(win);
        let promoted =
            save_gly_file_helper(win, &hie_path.to_string_lossy(), None).expect("save promoted");
        assert_eq!(promoted.extension, "gly");
        assert_eq!(promoted.encoding, "UTF-8");
        assert!(promoted.path.ends_with("legacy.gly"));
        // The header JSesh 7.11 writes; sign ids, which it doesn't know,
        // come after its properties.
        assert!(promoted.header.starts_with("++JSesh_Info 1.0 +s\n++JSesh_use_lines_for_shading "));
        assert!(promoted.header.contains("++JSesh_max_sign_id 1 +s"));
        assert!(promoted.body.contains("([[-A1\\sid1-]])"));

        // 3. Re-open promoted .gly + verify sign IDs; custom props are dropped like Java
        let mut reloaded =
            read_gly_file_content(promoted.path.clone()).expect("read promoted gly");
        assert_eq!(reloaded.dialect, jsesh_rust::MdcDialect::Jsesh1);
        assert!(reloaded.philology_is_sign);
        assert!(!reloaded.had_parse_errors);
        reloaded
            .properties
            .push(("JSesh_custom_note".to_string(), "preserved".to_string()));
        let custom_header = jsesh_rust::write_jsesh_header(&reloaded.properties);
        apply_header_properties(win, &custom_header);
        let reload_outcome = win.session.set_document_mdc(
            &reloaded.body,
            reloaded.dialect,
            reloaded.philology_is_sign,
            extract_max_sign_id_from_properties(&win.header_properties),
            true,
            false,
        );
        assert!(reload_outcome.sign_ids_numbered);
        assert_eq!(reload_outcome.max_sign_id, 1);

        let saved_again =
            save_gly_file_helper(win, &promoted.path, None).expect("save gly again");
        // As in Java, header properties unknown to JSesh are not saved.
        assert!(!saved_again.header.contains("JSesh_custom_note"));
        assert!(saved_again.header.contains("++JSesh_max_sign_id 1 +s"));

        // 4. Open corrupted .gly bytes with line-by-line error recovery
        let broken_bytes = b"\xEF\xBB\xBF++JSesh_Info 2.0 +s\nA1-G17-!\n<-unclosed\nN35\n";
        let broken = open_gly_bytes_command(broken_bytes.to_vec(), Some("broken.gly".into()))
            .expect("open broken bytes");
        assert!(broken.had_parse_errors);
        assert!(!broken.parse_errors.is_empty());
        let broken_outcome = win.session.set_document_mdc(
            &broken.body,
            broken.dialect,
            broken.philology_is_sign,
            None,
            true,
            false,
        );
        assert!(broken_outcome.applied);
        assert!(broken_outcome.had_parse_errors);
        let mdc_after_recovery = win.session.state().mdc;
        assert!(mdc_after_recovery.contains("A1-G17"));
        assert!(mdc_after_recovery.contains("Error in file"));
        assert!(mdc_after_recovery.contains("N35"));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn tauri_possibilities_batch_svg_and_interactive_insertion_flow() {
        let sign_db = shared_sign_database().expect("sign database");
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", Arc::clone(&sign_db), None);
        let glyph_cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);

        // 1. Possibility popup prepare & select + batch SVG thumbnails
        win.session.type_character("n");
        let prep = prepare_possibilities_helper(win, &glyph_cache, data_dir.clone())
            .expect("prepare possibilities");
        assert!(prep.ready);
        assert!(prep.candidates.len() > 1);
        assert_eq!(prep.selected_index, 0);

        let provider = {
            let mut g = glyph_cache.lock().unwrap();
            g.get_or_load(data_dir.clone(), None).unwrap()
        };
        let thumbs = render_mdc_batch_to_svg_helper(
            &*provider,
            &win.header_properties,
            None,
            &prep.candidates[..prep.candidates.len().min(3)],
            Some(28.0),
        );
        assert!(!thumbs.is_empty());

        // 2. Two-mode group.insert: first groups, second opens popup with SVG choices
        assert!(win.session.set_mdc("D21-X1", false));
        win.session.move_caret_path(vec![2], false);
        let first_call =
            prepare_or_group_insertion_helper(win, &glyph_cache, data_dir.clone())
                .expect("group as insertion");
        assert_eq!(first_call.mode, "grouped");
        assert!(first_call.applied);

        let second_call =
            prepare_or_group_insertion_helper(win, &glyph_cache, data_dir.clone())
                .expect("open insertion popup");
        assert_eq!(second_call.mode, "popup");
        assert!(!second_call.choices.is_empty());
        assert!(second_call.choices.iter().all(|c| !c.svg.is_empty()));

        let dir_res = select_insertion_direction_helper(win, "be", &glyph_cache, data_dir.clone())
            .expect("select be direction");
        assert!(dir_res.snapshot.state.mdc.contains("dir=be"));

        let enl_res =
            change_insertion_enlargement_helper(win, 10, 5, &glyph_cache, data_dir.clone())
                .expect("change enlargement");
        assert_eq!(enl_res.dw, 10);
        assert_eq!(enl_res.dh, 5);
        assert!(enl_res.snapshot.state.mdc.contains("dw=10"));

        let canceled =
            cancel_insertion_helper(win, &glyph_cache, data_dir).expect("cancel insertion");
        assert_eq!(canceled.state.mdc, first_call.snapshot.state.mdc);
    }

    #[test]
    fn embedded_signs_in_header_extend_editor_possibilities() {
        let sign_db = shared_sign_database().expect("sign database");
        let glyph_cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", Arc::clone(&sign_db), None);

        let header = "++JSesh_embedded_sign_sign1 Y5 v0 - PHN2Zz48L3N2Zz4= e30= +s\n";
        apply_header_properties(win, header);

        // Typing `mn` proposes `Y5` and therefore embedded `sign1`.
        win.session.type_character("m");
        win.session.type_character("n");
        let prep = prepare_possibilities_helper(win, &glyph_cache, data_dir.clone())
            .expect("prepare possibilities");
        assert!(prep.ready);
        assert!(prep.candidates.iter().any(|c| c == "Y5"));
        let sign1_idx = prep
            .candidates
            .iter()
            .position(|c| c == "sign1")
            .expect("sign1 should be proposed for mn");
        assert!(win.session.select_possibility(sign1_idx));
        assert_eq!(win.session.state().mdc, "sign1");

        // Subsequent `mn ` recalls the last chosen embedded sign (`sign1`).
        win.session.type_character("m");
        win.session.type_character("n");
        win.session.accept_separator(" ");
        assert_eq!(win.session.state().mdc, "sign1-sign1");

        // Typing `sign1` directly also resolves cleanly.
        win.session.type_character("s");
        win.session.type_character("i");
        win.session.type_character("g");
        win.session.type_character("n");
        win.session.type_character("1");
        win.session.accept_separator(" ");
        assert_eq!(win.session.state().mdc, "sign1-sign1-sign1");
    }

    #[test]
    fn editor_command_handles_plain_text_paste_page_selection_and_coordinates() {
        let sign_db = shared_sign_database().expect("sign database");
        let glyph_cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", Arc::clone(&sign_db), None);

        apply_editor_command_helper(win, "setInputMode", Some("ITALIC"))
            .expect("set italic mode");
        let (changed, layout) = apply_editor_command_helper(win, "insertPlainText", Some("abc\ndef"))
            .expect("insert plain text");
        assert!(changed);
        assert!(layout);
        assert_eq!(win.session.state().mdc, "+iabc+s-!\n+idef+s");

        // Invalid MdC reports unchanged instead of falsely reporting changed.
        let (bad_changed, bad_layout) =
            apply_editor_command_helper(win, "insertMdc", Some("A1-("))
                .expect("invalid insertMdc");
        assert!(!bad_changed);
        assert!(!bad_layout);
        assert!(win.session.state().error.is_some());

        // Original coordinates and page selection propagate into EditorSnapshot.
        assert!(win.session.set_mdc("|vo 2-A1-!!<-B1->-G17", false));
        win.session.move_caret_path(vec![3, 0, 1], false);
        let (sel_changed, _) =
            apply_editor_command_helper(win, "selectCurrentTextPage", None)
                .expect("select current text page");
        assert!(sel_changed);
        let snapshot = build_editor_snapshot(win, false, &glyph_cache, data_dir)
            .expect("build snapshot");
        assert_eq!(snapshot.state.original_coordinates, "vo 2");
        assert_eq!(snapshot.state.selection_start, 3);
        assert_eq!(snapshot.state.selection_end, 5);
    }

    #[test]
    fn right_click_context_menu_preserves_inside_selection_and_moves_outside() {
        let sign_db = shared_sign_database().expect("sign database");
        let glyph_cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", Arc::clone(&sign_db), None);

        assert!(win.session.set_mdc("A1-G17-N35-D21", false));
        let initial =
            build_editor_snapshot(win, true, &glyph_cache, data_dir.clone()).expect("initial");

        // Right-click outside the selection collapses selection and moves caret to item >= 3.
        win.session.move_caret(0, false);
        win.session.move_caret(1, true);
        let target_d21 = initial.areas[3];
        let moved = prepare_context_menu_helper(
            win,
            target_d21.x + target_d21.width / 2.0,
            target_d21.y + target_d21.height / 2.0,
            &glyph_cache,
            data_dir.clone(),
        )
        .expect("context menu outside");
        assert_eq!(moved.state.selection, 0);
        assert!(moved.state.caret >= 3);

        // Right-click inside the selection preserves selection & caret bounds.
        win.session.move_caret(0, false);
        win.session.move_caret(4, true);
        let target_g17 = initial.areas[1];
        let kept = prepare_context_menu_helper(
            win,
            target_g17.x + target_g17.width / 2.0,
            target_g17.y + target_g17.height / 2.0,
            &glyph_cache,
            data_dir.clone(),
        )
        .expect("context menu inside");
        assert_eq!(kept.state.selection, 4);
        assert!(kept.state.has_sign_at_caret);

        // Right-click inside a zone selection preserves it.
        assert!(win.session.set_mdc("A1-%zone(B1-B2-B3)-A2", false));
        let zone_snap =
            build_editor_snapshot(win, true, &glyph_cache, data_dir.clone()).expect("zone snap");
        let (zone_view, std_h) = win.cached_layout.as_ref().expect("cached layout");
        let zone_areas = jsesh_rust::editor::item_areas_for_scope_with_view(
            win.session.text(),
            &[1, 0],
            zone_view,
            *std_h,
            win.cadrat_height,
        );
        let _ = zone_snap;
        win.session.select_range_in_scope(&[1, 0], 0, 3);
        let b2 = zone_areas[1];
        let kept_zone = prepare_context_menu_helper(
            win,
            b2.x + b2.width / 2.0,
            b2.y + b2.height / 2.0,
            &glyph_cache,
            data_dir,
        )
        .expect("context menu inside zone");
        assert_eq!(kept_zone.state.selection, 3);
        assert!(kept_zone.state.in_zone);
    }

    #[test]
    fn editor_wrap_to_window_width_wraps_and_unwraps_without_changing_header() {
        let sign_db = shared_sign_database().expect("sign database");
        let glyph_cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", Arc::clone(&sign_db), None);

        let long_line = "A1-A1-A1-A1-A1-A1-A1-A1-A1-A1-A1-A1-A1-A1-A1-A1-A1-A1-A1-A1";
        assert!(win.session.set_mdc(long_line, false));
        assert!(!win.wrap_to_window_width);

        let base = build_editor_snapshot(win, true, &glyph_cache, data_dir.clone()).expect("base");
        let base_height = win
            .cached_layout
            .as_ref()
            .expect("base layout")
            .0
            .height;
        let base_width = win
            .cached_layout
            .as_ref()
            .expect("base layout")
            .0
            .width;
        let scale = win.cadrat_height / win.cached_layout.as_ref().unwrap().1;

        // Narrow viewport while wrap is OFF keeps the original unwrapped layout.
        win.viewport_width = (base_width * scale / 3.0).floor();
        build_editor_snapshot(win, true, &glyph_cache, data_dir.clone()).expect("narrow off");
        let off_height = win.cached_layout.as_ref().unwrap().0.height;
        assert!((off_height - base_height).abs() < 1e-6);

        // Enabling wrap-to-window-width wraps lines without mutating header_properties.
        win.wrap_to_window_width = true;
        let wrapped =
            build_editor_snapshot(win, true, &glyph_cache, data_dir.clone()).expect("wrapped");
        assert!(wrapped.wrap_to_window_width);
        let wrapped_view = &win.cached_layout.as_ref().unwrap().0;
        assert!(wrapped_view.height > 2.0 * base_height);
        assert!(wrapped_view.width <= base_width / 3.0 + 1.0);
        assert!(win.header_properties.is_empty());

        // Widening the viewport restores the original single-line height.
        win.viewport_width = (base_width * scale * 2.0).ceil();
        build_editor_snapshot(win, true, &glyph_cache, data_dir.clone()).expect("wide");
        let wide_height = win.cached_layout.as_ref().unwrap().0.height;
        assert!((wide_height - base_height).abs() < 1e-6);

        // Narrowing again then turning wrap OFF restores original height too.
        win.viewport_width = 80.0;
        build_editor_snapshot(win, true, &glyph_cache, data_dir.clone()).expect("narrow on");
        assert!(win.cached_layout.as_ref().unwrap().0.height > base_height);
        let (changed, _) =
            apply_editor_command_helper(win, "setWrapToWindowWidth", Some("false"))
                .expect("disable wrap");
        assert!(changed);
        build_editor_snapshot(win, true, &glyph_cache, data_dir.clone()).expect("unwrapped");
        assert!((win.cached_layout.as_ref().unwrap().0.height - base_height).abs() < 1e-6);

        // Explicit page geometry prevails over wrap-to-window-width.
        win.wrap_to_window_width = true;
        win.viewport_width = 80.0;
        apply_header_properties(
            win,
            "++JSesh_Info 2.0 +s\n++JSesh_page_width 500 +s\n++JSesh_page_height 800 +s\n",
        );
        build_editor_snapshot(win, true, &glyph_cache, data_dir).expect("paged");
        let paged_width = win.cached_layout.as_ref().unwrap().0.width;
        assert!(paged_width > 200.0);
        let _ = base;
    }

    #[test]
    fn sync_ui_menus_helper_updates_window_ui_and_show_mark_state() {
        let sign_db = shared_sign_database().expect("sign database");
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", sign_db, None);

        assert_eq!(win.ui_menu_state, crate::state::UiMenuState::default());
        assert!(!win.show_kerning_marks);

        sync_ui_menus_helper(
            win,
            UiMenuSyncPayload {
                show_toolbar: false,
                show_palette: true,
                show_mdc_panels: true,
                show_kerning_marks: true,
                show_tabs: true,
                show_line_breaks: false,
                show_zone_limits: true,
                show_page_limits: false,
                copy_size: "small".to_string(),
                arrow_policy: "VISUAL".to_string(),
                arrow_direction: "RIGHT_TO_LEFT".to_string(),
                arrow_orientation: "VERTICAL".to_string(),
                last_export_format: Some("PDF".to_string()),
            },
        );

        assert!(!win.ui_menu_state.show_toolbar);
        assert!(win.ui_menu_state.show_palette);
        assert!(win.ui_menu_state.show_mdc_panels);
        assert!(win.show_kerning_marks);
        assert!(win.show_tabs);
        assert!(!win.show_line_breaks);
        assert!(win.show_zone_limits);
        assert!(!win.show_page_limits);
        assert_eq!(win.ui_menu_state.copy_size, "small");
        assert_eq!(win.ui_menu_state.arrow_policy, "VISUAL");
        assert_eq!(win.ui_menu_state.arrow_direction, "RIGHT_TO_LEFT");
        assert_eq!(win.ui_menu_state.arrow_orientation, "VERTICAL");
        assert_eq!(win.ui_menu_state.last_export_format.as_deref(), Some("PDF"));
    }

    #[test]
    fn clipboard_bundle_includes_fragment_used_embedded_signs_and_all_requested_flavors() {
        let cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let provider = {
            let mut guard = cache.lock().unwrap();
            guard.get_or_load(data_dir, None).expect("load provider")
        };

        let svg_a = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 18"><path d="M0 0 L12 0 L12 18 L0 18 Z"/></svg>"#;
        let svg_b = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M0 0 L10 0 L10 10 L0 10 Z"/></svg>"#;
        let mut embedded = jsesh_rust::embedded_signs::EmbeddedSigns::default();
        embedded
            .add_sign_from_svg(svg_a, Some("A1"), "first")
            .unwrap(); // sign1
        embedded
            .add_sign_from_svg(svg_b, None, "unused")
            .unwrap(); // sign2
        let header_props = jsesh_rust::embedded_signs::embedded_signs_to_map(&embedded);

        let sign_db = shared_sign_database().expect("sign database");
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", sign_db, None);
        win.header_properties = header_props.clone();
        assert!(win.session.set_mdc("A1-sign1\\sid4-G17", false));
        win.session.select_range_in_scope(&[], 0, 2); // selects A1-sign1
        let items = win.session.selected_items();

        let prefs = ClipboardCopyPrefs {
            rtf: true,
            pdf: true,
            image: true,
            text: true,
            text_format: "mdc".to_string(),
            unicode_approximations: false,
        };
        let bundle = build_clipboard_bundle(
            &*provider,
            &items,
            win.philology_is_sign,
            &header_props,
            None,
            Some(false),
            Some(18.0),
            false,
            Some("one_large_picture"),
            true,
            None,
            &prefs,
        )
        .expect("clipboard bundle");

        assert_eq!(
            bundle.formats,
            vec!["fragment", "rtf", "pdf", "png", "text"]
        );
        let fragment: jsesh_rust::embedded_signs::JSeshFragment =
            serde_json::from_str(bundle.fragment_json.as_deref().unwrap()).expect("fragment json");
        assert_eq!(fragment.signs.len(), 1);
        assert_eq!(fragment.signs[0].code, "sign1");
        assert!(!fragment.mdc.contains("\\sid"));
        assert_eq!(bundle.plain_text.as_deref(), Some("A1-sign1"));

        let rtf = String::from_utf8_lossy(bundle.rtf.as_deref().unwrap());
        assert!(rtf.starts_with("{\\rtf1"));

        let pdf_bytes = bundle.pdf.as_deref().unwrap();
        let pdf_mdc = jsesh_rust::import_mdc_from_pdf_bytes(pdf_bytes).expect("pdf subject mdc");
        assert!(pdf_mdc.contains("++JSesh_embedded_sign_sign1 "));
        assert!(!pdf_mdc.contains("++JSesh_embedded_sign_sign2 "));
        assert!(pdf_mdc.contains("A1-sign1"));

        let png = bundle.png.as_deref().unwrap();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    }

    #[test]
    fn cross_document_paste_adapts_colliding_and_deduped_embedded_signs_and_undoes_cleanly() {
        let svg_a = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 18"><path d="M0 0 L12 0 L12 18 L0 18 Z"/></svg>"#;
        let svg_b = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M0 0 L10 0 L10 10 L0 10 Z"/></svg>"#;

        let mut source_emb = jsesh_rust::embedded_signs::EmbeddedSigns::default();
        source_emb
            .add_sign_from_svg(svg_a, Some("A1"), "docA-a")
            .unwrap(); // sign1
        source_emb
            .add_sign_from_svg(svg_b, None, "docA-b")
            .unwrap(); // sign2
        let copied_doc = jsesh_rust::parse_mdc_structural("sign1-sign2").unwrap();
        let fragment =
            jsesh_rust::embedded_signs::JSeshFragment::from_text(&copied_doc, true, &source_emb);
        let fragment_b64 =
            jsesh_rust::base64::encode(serde_json::to_string(&fragment).unwrap().as_bytes());

        // Doc B: sign1 has svg_b (collides in code with Doc A sign1, matches SVG of Doc A sign2!)
        // sign2 has svg_b too or was removed, so sign1 from Doc A gets fresh sign3, sign2 reuses sign1.
        let mut target_emb = jsesh_rust::embedded_signs::EmbeddedSigns::default();
        target_emb
            .add_sign_from_svg(svg_b, None, "docB-mine")
            .unwrap(); // sign1
        target_emb
            .add_sign_from_svg(svg_b, None, "docB-temp")
            .unwrap(); // sign2
        assert!(target_emb.remove_sign("sign2")); // max_id stays 2

        let sign_db = shared_sign_database().expect("sign database");
        let mut windows = HashMap::new();
        let win_b = ensure_editor_window(&mut windows, "docB", sign_db, None);
        let header_str = jsesh_rust::write_jsesh_header(
            &jsesh_rust::embedded_signs::embedded_signs_to_map(&target_emb),
        );
        apply_header_properties(win_b, &header_str);
        assert!(win_b.session.set_mdc("A1", false));

        let payload = ClipboardReadPayload {
            fragment_b64: Some(fragment_b64),
            rtf_b64: None,
            pdf_b64: None,
            text: Some("sign1-sign2".to_string()),
        };
        let (applied, changed, _) =
            paste_from_clipboard_helper(win_b, false, &payload).expect("paste fragment");
        assert!(applied);
        assert!(changed);
        assert_eq!(win_b.session.state().mdc, "A1-sign3-sign1");

        let synced =
            jsesh_rust::embedded_signs::embedded_signs_from_map(&win_b.header_properties);
        assert_eq!(synced.max_id, 3);
        assert_eq!(synced.signs.len(), 2);
        assert_eq!(synced.get("sign1").unwrap().description, "docB-mine");
        assert_eq!(synced.get("sign3").unwrap().variant_of.as_deref(), Some("A1"));
        assert_eq!(
            jsesh_rust::embedded_signs::embedded_sign_svg(synced.get("sign3").unwrap()),
            svg_a
        );

        assert!(win_b.session.undo().is_some());
        assert_eq!(win_b.session.state().mdc, "A1");
    }

    #[test]
    fn paste_falls_back_from_non_jsesh_rtf_to_plain_text_and_imports_header_mdc() {
        let sign_db = shared_sign_database().expect("sign database");
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", sign_db, None);
        assert!(win.session.set_mdc("A1", false));

        let non_jsesh_rtf = br#"{\rtf1\ansi Hello from Word}"#;
        let payload = ClipboardReadPayload {
            fragment_b64: None,
            rtf_b64: Some(jsesh_rust::base64::encode(non_jsesh_rtf)),
            pdf_b64: None,
            text: Some("G17-N35".to_string()),
        };
        let (applied, changed, _) =
            paste_from_clipboard_helper(win, false, &payload).expect("fallback to text");
        assert!(applied);
        assert!(changed);
        assert_eq!(win.session.state().mdc, "A1-G17-N35");

        // Header-bearing MdC plain text with embedded sign renames colliding sign1 cleanly.
        let svg_a = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 18"><path d="M0 0 L12 0 L12 18 L0 18 Z"/></svg>"#;
        let svg_b = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M0 0 L10 0 L10 10 L0 10 Z"/></svg>"#;
        let mut existing = jsesh_rust::embedded_signs::EmbeddedSigns::default();
        existing.add_sign_from_svg(svg_a, None, "existing").unwrap();
        apply_header_properties(
            win,
            &jsesh_rust::write_jsesh_header(&jsesh_rust::embedded_signs::embedded_signs_to_map(
                &existing,
            )),
        );

        let mut incoming = jsesh_rust::embedded_signs::EmbeddedSigns::default();
        incoming.add_sign_from_svg(svg_b, Some("D21"), "incoming").unwrap();
        let mdc_with_header = format!(
            "{}sign1",
            jsesh_rust::write_jsesh_header(&jsesh_rust::embedded_signs::embedded_signs_to_map(
                &incoming
            ))
        );
        let header_payload = ClipboardReadPayload {
            fragment_b64: None,
            rtf_b64: None,
            pdf_b64: None,
            text: Some(mdc_with_header),
        };
        let (applied2, _, _) =
            paste_from_clipboard_helper(win, false, &header_payload).expect("paste header mdc");
        assert!(applied2);
        assert_eq!(win.session.state().mdc, "A1-G17-N35-sign2");
        let synced =
            jsesh_rust::embedded_signs::embedded_signs_from_map(&win.header_properties);
        assert_eq!(synced.get("sign2").unwrap().variant_of.as_deref(), Some("D21"));
    }

    #[test]
    fn svg_export_helper_honors_include_mdc_annotations_and_rejects_invalid_modifiers() {
        let cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let provider = {
            let mut guard = cache.lock().unwrap();
            guard.get_or_load(data_dir, None).expect("load provider")
        };

        let temp_dir =
            std::env::temp_dir().join(format!("jsesh-svg-opts-ipc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).expect("mkdir");

        let plain_path = temp_dir.join("no_meta.svg");
        export_document_file_helper(
            &*provider,
            "A1\\sid3_=G17",
            &plain_path,
            Some("svg".to_string()),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(false),
            Some(jsesh_rust::render::sign_annotations::SvgSignAnnotationOptions::default()),
        )
        .expect("export plain svg");
        let plain_svg = std::fs::read_to_string(&plain_path).expect("read plain svg");
        assert!(!plain_svg.contains("<metadata>"));
        assert!(!plain_svg.contains("data-jsesh-"));

        let annotated_path = temp_dir.join("annotated.svg");
        export_document_file_helper(
            &*provider,
            "%zone[layout=lines](A1\\sid3\\det\\?_=G17)",
            &annotated_path,
            Some("svg".to_string()),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(true),
            Some(jsesh_rust::render::sign_annotations::SvgSignAnnotationOptions {
                code: true,
                sid: true,
                ending: true,
                grammar: true,
                zone: true,
                exported_modifiers: "det, ?=doubtful".to_string(),
            }),
        )
        .expect("export annotated svg");
        let annotated_svg = std::fs::read_to_string(&annotated_path).expect("read annotated svg");
        assert!(annotated_svg.contains("<metadata><jsesh:mdc>"));
        assert!(annotated_svg.contains("data-jsesh-code=\"A1\""));
        assert!(annotated_svg.contains("data-jsesh-sid=\"3\""));
        assert!(annotated_svg.contains("data-jsesh-ending=\"word\""));
        assert!(annotated_svg.contains("data-jsesh-grammar=\"true\""));
        assert!(annotated_svg.contains("data-jsesh-zone=\"layout=lines\""));
        assert!(annotated_svg.contains("data-jsesh-det=\"true\""));
        assert!(annotated_svg.contains("data-jsesh-doubtful=\"true\""));

        let bad_path = temp_dir.join("bad.svg");
        let bad = export_document_file_helper(
            &*provider,
            "A1",
            &bad_path,
            Some("svg".to_string()),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(true),
            Some(jsesh_rust::render::sign_annotations::SvgSignAnnotationOptions {
                exported_modifiers: "?".to_string(),
                ..Default::default()
            }),
        );
        assert!(bad.is_err());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn export_and_visual_editor_helpers_honor_philology_is_sign_and_window_rtl_style() {
        let cache = Mutex::new(GlyphProviderCache::default());
        let data_dir = default_glyph_data_dir(None);
        let provider = {
            let mut guard = cache.lock().unwrap();
            guard.get_or_load(data_dir, None).expect("load provider")
        };

        let temp_dir = std::env::temp_dir().join(format!(
            "jsesh-philology-visual-ipc-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).expect("mkdir");

        let signs_svg_path = temp_dir.join("phil_signs.svg");
        export_document_file_with_dialect_helper(
            &*provider,
            "[[-A1-G17-]]",
            &signs_svg_path,
            Some("svg".to_string()),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            true,
            jsesh_rust::MdcDialect::Jsesh,
        )
        .expect("export signs svg");
        let phil_svg_path = temp_dir.join("phil_group.svg");
        export_document_file_with_dialect_helper(
            &*provider,
            "[[-A1-G17-]]",
            &phil_svg_path,
            Some("svg".to_string()),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            false,
            jsesh_rust::MdcDialect::Tksesh,
        )
        .expect("export philology svg");
        assert_ne!(
            std::fs::read_to_string(&signs_svg_path).unwrap(),
            std::fs::read_to_string(&phil_svg_path).unwrap()
        );

        let sign_db = shared_sign_database().expect("sign database");
        let mut windows = HashMap::new();
        let win = ensure_editor_window(&mut windows, "main", sign_db, None);
        win.session.set_options(jsesh_rust::editor::EditorOptions {
            text_direction: Some(jsesh_rust::TextDirection::RightToLeft),
            text_orientation: None,
        });
        let signs = parse_group_for_visual_editor_with_win_state(
            Some(win),
            &*provider,
            "p\\red*t",
        )
        .expect("visual editor parse in rtl window");
        assert_eq!(signs.len(), 2);
        assert!(signs[0].x < signs[1].x);
        assert_eq!(
            signs[0].modifiers,
            vec![jsesh_rust::Modifier {
                name: "red".to_string(),
                value: None,
            }]
        );

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn glossary_possibilities_preserve_egyptological_case_distinctions() {
        let sign_db = shared_sign_database().expect("sign database");
        let mut glossary = jsesh_rust::Glossary::default();
        glossary.add("S", "N37").expect("add S");
        glossary.add("s", "S29").expect("add s");
        glossary.add("Ax", "G25-Aa1").expect("add Ax");
        glossary.add("ax", "D36-Aa1").expect("add ax");
        let provider = build_possibility_provider(sign_db, Some(Arc::new(Mutex::new(glossary))), None);

        assert_eq!(provider("S")[0], "N37");
        assert_eq!(provider("s")[0], "S29");
        assert!(!provider("S").contains(&"S29".to_string()));
        assert!(!provider("s").contains(&"N37".to_string()));
        assert_eq!(provider("Ax")[0], "G25-Aa1");
        assert_eq!(provider("ax")[0], "D36-Aa1");
    }

    #[test]
    fn ui_labels_payload_resolves_locale_and_falls_back_to_english() {
        let fr = build_ui_labels_payload(Some("fr-CA"), Some("en-US"));
        assert_eq!(fr.resolved_locale, "fr");
        assert_eq!(
            fr.labels.get("chrome.menu.file").map(String::as_str),
            Some("Fichier")
        );
        assert_eq!(
            fr.labels.get("file.documentSettings.text").map(String::as_str),
            Some("Réglages du document…")
        );

        let fallback = build_ui_labels_payload(Some(""), Some("de-DE"));
        assert_eq!(fallback.resolved_locale, "en");
        assert_eq!(
            fallback.labels.get("chrome.menu.file").map(String::as_str),
            Some("File")
        );
    }
}
