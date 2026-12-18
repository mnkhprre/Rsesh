use std::path::{Path, PathBuf};
use tauri::Manager;

use jsesh_rust::SignDatabase;

use crate::state::{EditorManagerState, GlyphProviderState, SignDatabaseState};

#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct GlyFileContentPayload {
    pub(crate) raw_text: String,
    pub(crate) header: String,
    pub(crate) body: String,
    pub(crate) properties: Vec<(String, String)>,
    pub(crate) dialect: jsesh_rust::MdcDialect,
    pub(crate) philology_is_sign: bool,
    pub(crate) encoding: String,
    pub(crate) suggested_extension: String,
    pub(crate) had_parse_errors: bool,
    pub(crate) parse_errors: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct SaveGlyResult {
    pub(crate) path: String,
    pub(crate) file_name: String,
    pub(crate) extension: String,
    pub(crate) dialect: jsesh_rust::MdcDialect,
    pub(crate) encoding: String,
    pub(crate) header: String,
    pub(crate) body: String,
    pub(crate) raw_text: String,
    pub(crate) properties: Vec<(String, String)>,
    pub(crate) philology_is_sign: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct LibraryFileEntry {
    pub(crate) name: String,
    pub(crate) relative_path: String,
    pub(crate) full_path: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct TemplateItemPayload {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) document: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct FolderSearchHit {
    pub(crate) path: String,
    pub(crate) file_name: String,
    pub(crate) position: usize,
    pub(crate) span: usize,
    pub(crate) line_number: usize,
    pub(crate) snippet: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct ImportedDocumentPayload {
    pub(crate) format: String,
    pub(crate) raw_text: String,
    pub(crate) body: String,
    pub(crate) properties: Vec<(String, String)>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct AddedEmbeddedSignPayload {
    pub(crate) raw_text: String,
    pub(crate) sign: jsesh_rust::embedded_signs::EmbeddedSign,
}

fn loaded_gly_to_payload(
    loaded: jsesh_rust::LoadedGlyDocument,
    file_name: Option<&str>,
) -> GlyFileContentPayload {
    let is_hie = loaded.dialect == jsesh_rust::MdcDialect::Tksesh
        || file_name.is_some_and(|name| name.to_ascii_lowercase().ends_with(".hie"));
    let suggested_extension = if is_hie { "hie" } else { "gly" }.to_string();
    GlyFileContentPayload {
        raw_text: loaded.raw_text,
        header: loaded.header,
        body: loaded.body,
        properties: loaded.properties,
        dialect: loaded.dialect,
        philology_is_sign: loaded.philology_is_sign,
        encoding: loaded.encoding,
        suggested_extension,
        had_parse_errors: loaded.had_parse_errors,
        parse_errors: loaded.parse_errors,
    }
}

#[tauri::command]
pub(crate) fn read_gly_file_content(path: String) -> Result<GlyFileContentPayload, String> {
    let bytes = std::fs::read(&path).map_err(|e| format!("read {path}: {e}"))?;
    let loaded = jsesh_rust::read_gly_bytes_with_name(&bytes, Some(&path));
    Ok(loaded_gly_to_payload(loaded, Some(&path)))
}

#[tauri::command]
pub(crate) fn open_gly_bytes_command(
    bytes: Vec<u8>,
    file_name: Option<String>,
) -> Result<GlyFileContentPayload, String> {
    let loaded = jsesh_rust::read_gly_bytes_with_name(&bytes, file_name.as_deref());
    Ok(loaded_gly_to_payload(loaded, file_name.as_deref()))
}

pub(crate) fn imported_document_to_payload(
    doc: jsesh_rust::ImportedDocument,
) -> ImportedDocumentPayload {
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

#[allow(dead_code)]
pub(crate) fn import_document_file_helper(path: &Path) -> Result<ImportedDocumentPayload, String> {
    let doc = jsesh_rust::import_mdc_from_file(path)?;
    Ok(imported_document_to_payload(doc))
}

#[tauri::command]
pub(crate) fn import_document_file_command(
    path: String,
) -> Result<ImportedDocumentPayload, String> {
    import_document_file_helper(Path::new(&path))
}

#[tauri::command]
pub(crate) fn import_document_bytes_command(
    bytes: Vec<u8>,
    extension: Option<String>,
) -> Result<ImportedDocumentPayload, String> {
    let doc = jsesh_rust::import_mdc_from_bytes(&bytes, extension.as_deref())?;
    Ok(imported_document_to_payload(doc))
}

pub(crate) fn parse_document_settings_helper(
    mdc: &str,
) -> jsesh_rust::document_preferences::DocumentPreferences {
    let (properties, _) = jsesh_rust::parse_jsesh_header(mdc);
    jsesh_rust::document_preferences::document_preferences_from_map(&properties)
}

fn append_unmanaged_header_properties(
    merged: &mut Vec<(String, String)>,
    existing: &[(String, String)],
) {
    for (key, value) in existing {
        if !jsesh_rust::is_managed_header_key(key) && !merged.iter().any(|(k, _)| k == key) {
            merged.push((key.clone(), value.clone()));
        }
    }
}

fn merge_header_properties(
    existing: &[(String, String)],
    prefs: &jsesh_rust::document_preferences::DocumentPreferences,
    embedded: &jsesh_rust::embedded_signs::EmbeddedSigns,
) -> Vec<(String, String)> {
    let mut sign_ids = jsesh_rust::SignIdManager::new(jsesh_rust::SignIdPolicy::Strip);
    jsesh_rust::sign_ids_from_map(existing, &mut sign_ids);
    if existing.iter().any(|(k, v)| {
        k == jsesh_rust::SIGN_ID_MAX_KEY && v.trim().parse::<i32>().is_ok_and(|n| n >= 0)
    }) {
        sign_ids.set_policy(jsesh_rust::SignIdPolicy::Numbered);
    }
    let mut merged = jsesh_rust::document_preferences::document_preferences_to_map(prefs);
    merged.extend(jsesh_rust::sign_ids_to_map(&sign_ids));
    merged.extend(jsesh_rust::embedded_signs::embedded_signs_to_map(embedded));
    append_unmanaged_header_properties(&mut merged, existing);
    merged
}

pub(crate) fn apply_document_settings_helper(
    mdc: &str,
    prefs: &jsesh_rust::document_preferences::DocumentPreferences,
) -> String {
    let (existing, body) = jsesh_rust::parse_jsesh_header(mdc);
    let embedded = jsesh_rust::embedded_signs::embedded_signs_from_map(&existing);
    let merged = merge_header_properties(&existing, prefs, &embedded);
    let header = jsesh_rust::write_jsesh_header(&merged);
    format!("{header}{body}")
}

#[tauri::command]
pub(crate) fn default_document_settings_command(
) -> jsesh_rust::document_preferences::DocumentPreferences {
    jsesh_rust::document_preferences::DocumentPreferences::default()
}

pub(crate) fn prepare_gly_save_helper(
    win_state: &crate::state::EditorWindowState,
    header_override: Option<&str>,
) -> jsesh_rust::PreparedGlySave {
    let existing_props = match header_override {
        Some(h) => jsesh_rust::parse_jsesh_header(h).0,
        None => win_state.header_properties.clone(),
    };
    let prefs = jsesh_rust::document_preferences::document_preferences_from_map(&existing_props);
    let embedded = jsesh_rust::embedded_signs::embedded_signs_from_map(&existing_props);
    jsesh_rust::prepare_gly_save_711(
        win_state.session.text(),
        &prefs,
        &embedded,
        win_state.session.sign_ids(),
        win_state.session.philology_is_sign(),
        win_state.source_711.as_ref(),
    )
}

pub(crate) fn save_gly_file_helper(
    win_state: &mut crate::state::EditorWindowState,
    path: &str,
    header_override: Option<&str>,
) -> Result<SaveGlyResult, String> {
    let prepared = prepare_gly_save_helper(win_state, header_override);
    let target_path = jsesh_rust::path_with_extension(path, &prepared.extension);
    if target_path.is_empty() {
        return Err("Target file path is empty".to_string());
    }
    std::fs::write(&target_path, &prepared.bytes)
        .map_err(|e| format!("Unable to write '{target_path}': {e}"))?;
    win_state.header_properties = prepared.properties.clone();
    // As JSesh 7.11, which keeps the model it wrote, the next save starts
    // from what was saved.
    win_state.source_711 = Some(jsesh_rust::mdc711::Source711 {
        body: prepared.body.clone(),
        properties: prepared.properties.clone(),
        dialect: prepared.dialect,
        philology_as_signs: prepared.philology_is_sign,
    });
    crate::editor_commands::sync_header_embedded_signs(win_state);
    win_state.dialect = prepared.dialect;
    win_state.philology_is_sign = prepared.philology_is_sign;
    win_state
        .session
        .set_philology_is_sign(prepared.philology_is_sign);
    let file_name = Path::new(&target_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&target_path)
        .to_string();
    Ok(SaveGlyResult {
        path: target_path,
        file_name,
        extension: prepared.extension,
        dialect: prepared.dialect,
        encoding: prepared.encoding,
        header: prepared.header,
        body: prepared.body,
        raw_text: prepared.raw_text,
        properties: prepared.properties,
        philology_is_sign: prepared.philology_is_sign,
    })
}

#[tauri::command]
pub(crate) fn prepare_gly_save_command(
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    header_override: Option<String>,
) -> Result<SaveGlyResult, String> {
    let guard = editor_mgr
        .0
        .lock()
        .map_err(|e| format!("Editor lock error: {e}"))?;
    let win_state = guard
        .get(window.label())
        .ok_or_else(|| "Editor window is not initialized".to_string())?;
    let prepared = prepare_gly_save_helper(win_state, header_override.as_deref());
    Ok(SaveGlyResult {
        path: String::new(),
        file_name: String::new(),
        extension: prepared.extension,
        dialect: prepared.dialect,
        encoding: prepared.encoding,
        header: prepared.header,
        body: prepared.body,
        raw_text: prepared.raw_text,
        properties: prepared.properties,
        philology_is_sign: prepared.philology_is_sign,
    })
}

#[tauri::command]
pub(crate) fn save_gly_file_command(
    window: tauri::Window,
    editor_mgr: tauri::State<EditorManagerState>,
    path: String,
    header_override: Option<String>,
) -> Result<SaveGlyResult, String> {
    let mut guard = editor_mgr
        .0
        .lock()
        .map_err(|e| format!("Editor lock error: {e}"))?;
    let win_state = guard
        .get_mut(window.label())
        .ok_or_else(|| "Editor window is not initialized".to_string())?;
    save_gly_file_helper(win_state, &path, header_override.as_deref())
}

#[tauri::command]
pub(crate) fn parse_document_settings_command(
    mdc: String,
) -> Result<jsesh_rust::document_preferences::DocumentPreferences, String> {
    Ok(parse_document_settings_helper(&mdc))
}

#[tauri::command]
pub(crate) fn apply_document_settings_command(
    mdc: String,
    preferences_json: String,
) -> Result<String, String> {
    let prefs: jsesh_rust::document_preferences::DocumentPreferences =
        serde_json::from_str(&preferences_json)
            .map_err(|e| format!("Invalid document preferences JSON: {e}"))?;
    Ok(apply_document_settings_helper(&mdc, &prefs))
}

#[tauri::command]
pub(crate) fn list_embedded_signs_command(
    mdc: String,
) -> Result<jsesh_rust::embedded_signs::EmbeddedSigns, String> {
    let (props, _) = jsesh_rust::parse_jsesh_header(&mdc);
    Ok(jsesh_rust::embedded_signs::embedded_signs_from_map(&props))
}

pub(crate) fn rewrite_document_embedded_signs(
    mdc: &str,
    embedded: &jsesh_rust::embedded_signs::EmbeddedSigns,
) -> String {
    let (existing, body) = jsesh_rust::parse_jsesh_header(mdc);
    let prefs = jsesh_rust::document_preferences::document_preferences_from_map(&existing);
    let merged = merge_header_properties(&existing, &prefs, embedded);
    let header = jsesh_rust::write_jsesh_header(&merged);
    format!("{header}{body}")
}

pub(crate) fn add_embedded_sign_from_svg_bytes_helper(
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
pub(crate) fn add_embedded_sign_from_svg_command(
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
pub(crate) fn add_embedded_sign_svg_content_command(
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
pub(crate) fn update_embedded_sign_command(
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
pub(crate) fn count_embedded_sign_uses_command(mdc: String, code: String) -> Result<usize, String> {
    let text = jsesh_rust::parse_mdc_structural(&mdc).map_err(|e| format!("{e:?}"))?;
    Ok(jsesh_rust::embedded_signs::count_embedded_sign_uses(
        &text, &code,
    ))
}

#[tauri::command]
pub(crate) fn export_all_embedded_signs_command(
    mdc: String,
    folder: String,
) -> Result<usize, String> {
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
pub(crate) fn remove_embedded_sign_command(mdc: String, code: String) -> Result<String, String> {
    let (existing, _) = jsesh_rust::parse_jsesh_header(&mdc);
    let mut embedded = jsesh_rust::embedded_signs::embedded_signs_from_map(&existing);
    embedded.remove_sign(&code);
    Ok(rewrite_document_embedded_signs(&mdc, &embedded))
}

#[tauri::command]
pub(crate) fn inspect_import_signs_command(
    path: String,
) -> Result<Vec<jsesh_rust::ImportedSignCandidate>, String> {
    jsesh_rust::inspect_sign_file(Path::new(path.trim()))
}

#[tauri::command]
pub(crate) fn save_imported_sign_to_folder_command(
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

pub(crate) fn corpus_root_dir(app: Option<&tauri::AppHandle>) -> Option<PathBuf> {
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

pub(crate) fn collect_gly_files_recursive(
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
pub(crate) fn list_corpus_files_command(
    app: tauri::AppHandle,
) -> Result<Vec<LibraryFileEntry>, String> {
    let Some(root) = corpus_root_dir(Some(&app)) else {
        return Ok(Vec::new());
    };
    let mut entries = Vec::new();
    collect_gly_files_recursive(&root, &root, &mut entries)?;
    entries.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    Ok(entries)
}

pub(crate) fn builtin_templates() -> Vec<TemplateItemPayload> {
    vec![
        TemplateItemPayload {
            id: "builtin:horizontal-ltr".to_string(),
            name: "Horizontal Left-to-Right".to_string(),
            description: "Standard horizontal Egyptian text reading left to right.".to_string(),
            document: "++JSesh_Info 2.0 +s\n++JSesh_layout lines +s\n++JSesh_dir lr +s\n"
                .to_string(),
        },
        TemplateItemPayload {
            id: "builtin:horizontal-rtl".to_string(),
            name: "Horizontal Right-to-Left".to_string(),
            description: "Horizontal Egyptian text reading right to left.".to_string(),
            document: "++JSesh_Info 2.0 +s\n++JSesh_layout lines +s\n++JSesh_dir rl +s\n"
                .to_string(),
        },
        TemplateItemPayload {
            id: "builtin:columns-ltr".to_string(),
            name: "Columns Left-to-Right".to_string(),
            description: "Vertical columns ordered from left to right.".to_string(),
            document: "++JSesh_Info 2.0 +s\n++JSesh_layout columns +s\n++JSesh_dir lr +s\n"
                .to_string(),
        },
        TemplateItemPayload {
            id: "builtin:columns-rtl".to_string(),
            name: "Columns Right-to-Left".to_string(),
            description: "Traditional vertical columns ordered from right to left.".to_string(),
            document: "++JSesh_Info 2.0 +s\n++JSesh_layout columns +s\n++JSesh_dir rl +s\n"
                .to_string(),
        },
        TemplateItemPayload {
            id: "builtin:numbered-lines".to_string(),
            name: "Numbered Lines".to_string(),
            description: "Horizontal text starting with line number 1.".to_string(),
            document: "++JSesh_Info 2.0 +s\n++JSesh_layout lines +s\n++JSesh_dir lr +s\n|1-"
                .to_string(),
        },
    ]
}

#[tauri::command]
pub(crate) fn list_templates_command(
    app: tauri::AppHandle,
) -> Result<Vec<TemplateItemPayload>, String> {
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

pub(crate) fn search_mdc_in_folder_helper(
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
pub(crate) fn search_mdc_in_folder_command(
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

pub(crate) fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("create {}: {e}", dst.display()))?;
    let entries = std::fs::read_dir(src).map_err(|e| format!("read {}: {e}", src.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_recursive(&path, &target)?;
        } else {
            std::fs::copy(&path, &target)
                .map_err(|e| format!("copy {} -> {}: {e}", path.display(), target.display()))?;
        }
    }
    Ok(())
}

pub(crate) fn export_text_library_to_dir(
    src_root: Option<&Path>,
    dest_dir: &Path,
) -> Result<String, String> {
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
pub(crate) fn export_text_library_command(
    app: tauri::AppHandle,
    dest_dir: String,
) -> Result<String, String> {
    let trimmed = dest_dir.trim();
    if trimmed.is_empty() {
        return Err("Destination folder is required".to_string());
    }
    let root = corpus_root_dir(Some(&app));
    export_text_library_to_dir(root.as_deref(), Path::new(trimmed))
}
