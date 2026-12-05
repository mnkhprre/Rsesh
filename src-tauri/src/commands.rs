//! Tauri IPC command handlers exposing Rust MdC parsing, document model,
//! canonical writer, glyph database, `.gly` I/O, and corpus access.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::clipboard::{copy_rgba_image_to_clipboard, copy_text_to_clipboard};
use crate::export::unicode::UnicodeExportResult;
use crate::export::{export_mdc_pdf, export_mdc_png, export_mdc_rtf, export_mdc_unicode};
use crate::glossary::{Glossary, GlossaryEntry};
use crate::glyphs::{
    GlyphIndexProvider, GlyphSize, HieroglyphFamily, SignDatabase, SignSearchResult, SignShape,
};
use crate::mdc::ast::AstDocument;
use crate::mdc::document::{parse_gly_document, serialize_gly_document, GlyDocument};
use crate::mdc::lexer::lex_mdc as run_lexer;
use crate::mdc::parser::parse_mdc as run_parser;
use crate::mdc::symbols::MdcSymbol;
use crate::mdcreader::parse_mdc_model;
use crate::model::HieroglyphicText;
use crate::preferences::{RecentFileEntry, UserPreferences};
use crate::render::view::MDCView;
use crate::render::{
    layout_mdc_text, render_mdc_to_svg, RenderRequestOptions, RenderedSvgResult,
};
use crate::search::{search_directory, CorpusSearchOptions, CorpusSearchResponse};
use crate::writer::to_mdc;

static GLYPH_PROVIDER: OnceLock<Mutex<Option<GlyphIndexProvider>>> = OnceLock::new();
static SIGN_DATABASE: OnceLock<Mutex<Option<SignDatabase>>> = OnceLock::new();
static GLOSSARY_CACHE: OnceLock<Mutex<Option<Glossary>>> = OnceLock::new();
static WINDOW_COUNTER: AtomicUsize = AtomicUsize::new(1);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeInfo {
    pub backend: &'static str,
    pub version: &'static str,
    pub os: &'static str,
    pub arch: &'static str,
    pub mdc_engine: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParseResponse {
    pub ok: bool,
    pub ast: Option<AstDocument>,
    pub symbols_count: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelResponse {
    pub ok: bool,
    pub model: Option<HieroglyphicText>,
    pub canonical_mdc: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlyphDetailResponse {
    pub requested_code: String,
    pub canonical_code: String,
    pub size: Option<GlyphSize>,
    pub shape: Option<SignShape>,
    pub values: Vec<String>,
    pub tags: Vec<String>,
    pub description: String,
}

#[tauri::command]
pub fn runtime_info() -> RuntimeInfo {
    RuntimeInfo {
        backend: "tauri-rust",
        version: env!("CARGO_PKG_VERSION"),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        mdc_engine: "rust-mdc-v5.0 (parser+model+writer+glyphs+layout+kerning+export+search+glossary+menu+clipboard)",
    }
}

#[tauri::command]
pub fn lex_mdc(input: String) -> Vec<MdcSymbol> {
    run_lexer(&input)
}

#[tauri::command]
pub fn parse_mdc(input: String) -> ParseResponse {
    let body = parse_gly_document(&input).mdc;
    let symbols = run_lexer(&body);
    let symbols_count = symbols.len();
    match run_parser(&body) {
        Ok(ast) => ParseResponse {
            ok: true,
            ast: Some(ast),
            symbols_count,
            error: None,
        },
        Err(err) => ParseResponse {
            ok: false,
            ast: None,
            symbols_count,
            error: Some(err.to_string()),
        },
    }
}

#[tauri::command]
pub fn build_mdc_model(input: String) -> ModelResponse {
    let body = parse_gly_document(&input).mdc;
    match parse_mdc_model(&body) {
        Ok(model) => {
            let canonical_mdc = to_mdc(&model);
            ModelResponse {
                ok: true,
                model: Some(model),
                canonical_mdc: Some(canonical_mdc),
                error: None,
            }
        }
        Err(err) => ModelResponse {
            ok: false,
            model: None,
            canonical_mdc: None,
            error: Some(err.to_string()),
        },
    }
}

#[tauri::command]
pub fn format_mdc_canonical(input: String) -> Result<String, String> {
    let doc = parse_gly_document(&input);
    let model = parse_mdc_model(&doc.mdc).map_err(|e| e.to_string())?;
    let formatted = to_mdc(&model);
    if doc.headers.is_empty() {
        Ok(formatted)
    } else {
        Ok(serialize_gly_document(&GlyDocument {
            headers: doc.headers,
            mdc: formatted,
        }))
    }
}

fn glyph_data_dir() -> Result<PathBuf, String> {
    locate_assets_dir("jsesh-js/packages/glyphs/data")
        .ok_or_else(|| "Glyph data directory not found (jsesh-js/packages/glyphs/data)".to_string())
}

fn with_glyph_provider<T>(
    f: impl FnOnce(&mut GlyphIndexProvider) -> Result<T, String>,
) -> Result<T, String> {
    let mutex = GLYPH_PROVIDER.get_or_init(|| Mutex::new(None));
    let mut guard = mutex
        .lock()
        .map_err(|_| "Glyph provider lock poisoned".to_string())?;
    if guard.is_none() {
        let dir = glyph_data_dir()?;
        let provider = GlyphIndexProvider::load_from_dir(&dir).map_err(|e| e.to_string())?;
        *guard = Some(provider);
    }
    f(guard.as_mut().expect("initialized glyph provider"))
}

fn with_sign_db<T>(f: impl FnOnce(&SignDatabase) -> T) -> Result<T, String> {
    let mutex = SIGN_DATABASE.get_or_init(|| Mutex::new(None));
    let mut guard = mutex
        .lock()
        .map_err(|_| "Sign database lock poisoned".to_string())?;
    if guard.is_none() {
        let dir = glyph_data_dir()?;
        let db = SignDatabase::load_from_dir(&dir).map_err(|e| e.to_string())?;
        *guard = Some(db);
    }
    Ok(f(guard.as_ref().expect("initialized sign database")))
}

#[tauri::command]
pub fn layout_mdc(
    input: String,
    options: Option<RenderRequestOptions>,
) -> Result<MDCView, String> {
    let opts = options.unwrap_or_default();
    with_glyph_provider(|provider| {
        let (view, _, _) = layout_mdc_text(&input, provider, &opts)?;
        Ok(view)
    })
}

#[tauri::command]
pub fn render_mdc_svg(
    input: String,
    options: Option<RenderRequestOptions>,
) -> Result<RenderedSvgResult, String> {
    let opts = options.unwrap_or_default();
    with_glyph_provider(|provider| render_mdc_to_svg(&input, provider, &opts))
}

#[tauri::command]
pub fn export_unicode(input: String) -> Result<UnicodeExportResult, String> {
    match with_glyph_provider(|provider| export_mdc_unicode(&input, Some(provider))) {
        Ok(res) => Ok(res),
        Err(_) => export_mdc_unicode(&input, None),
    }
}

#[tauri::command]
pub fn export_pdf_bytes(
    input: String,
    options: Option<RenderRequestOptions>,
    scale: Option<f64>,
) -> Result<Vec<u8>, String> {
    let opts = options.unwrap_or_default();
    with_glyph_provider(|provider| export_mdc_pdf(&input, provider, &opts, scale.unwrap_or(1.5)))
}

#[tauri::command]
pub fn export_pdf_file(
    path: String,
    input: String,
    options: Option<RenderRequestOptions>,
    scale: Option<f64>,
) -> Result<(), String> {
    let bytes = export_pdf_bytes(input, options, scale)?;
    fs::write(&path, bytes).map_err(|e| format!("Failed to export PDF to {path}: {e}"))
}

#[tauri::command]
pub fn export_png_bytes(
    input: String,
    options: Option<RenderRequestOptions>,
    scale: Option<f64>,
) -> Result<Vec<u8>, String> {
    let opts = options.unwrap_or_default();
    with_glyph_provider(|provider| {
        let png = export_mdc_png(&input, provider, &opts, scale.unwrap_or(3.0))?;
        Ok(png.bytes)
    })
}

#[tauri::command]
pub fn export_png_file(
    path: String,
    input: String,
    options: Option<RenderRequestOptions>,
    scale: Option<f64>,
) -> Result<(), String> {
    let bytes = export_png_bytes(input, options, scale)?;
    fs::write(&path, bytes).map_err(|e| format!("Failed to export PNG to {path}: {e}"))
}

#[tauri::command]
pub fn export_rtf(
    input: String,
    options: Option<RenderRequestOptions>,
) -> Result<String, String> {
    let opts = options.unwrap_or_default();
    with_glyph_provider(|provider| export_mdc_rtf(&input, provider, &opts))
}

#[tauri::command]
pub fn export_rtf_file(
    path: String,
    input: String,
    options: Option<RenderRequestOptions>,
) -> Result<(), String> {
    let rtf = export_rtf(input, options)?;
    fs::write(&path, rtf).map_err(|e| format!("Failed to export RTF to {path}: {e}"))
}

#[tauri::command]
pub fn list_sign_families() -> Result<Vec<HieroglyphFamily>, String> {
    with_sign_db(|db| db.get_families().to_vec())
}

#[tauri::command]
pub fn search_signs(
    query: String,
    family: Option<String>,
    include_variants: Option<bool>,
) -> Result<Vec<SignSearchResult>, String> {
    with_sign_db(|db| db.search_signs(&query, family.as_deref(), include_variants.unwrap_or(false)))
}

#[tauri::command]
pub fn get_glyph_shape(code: String) -> Result<GlyphDetailResponse, String> {
    let (canonical_code, size, shape) = with_glyph_provider(|provider| {
        let canonical = provider.canonical_code(&code);
        let size = provider.size(&canonical);
        let shape = provider.load_shape(&canonical).map_err(|e| e.to_string())?;
        Ok((canonical, size, shape))
    })?;
    let (values, tags, description) = with_sign_db(|db| {
        (
            db.get_values_for(&canonical_code).to_vec(),
            db.get_tags_for_sign(&canonical_code).to_vec(),
            db.get_description_for(&canonical_code).to_string(),
        )
    })
    .unwrap_or_default();

    Ok(GlyphDetailResponse {
        requested_code: code,
        canonical_code,
        size,
        shape,
        values,
        tags,
        description,
    })
}

#[tauri::command]
pub fn read_gly_document(path: String) -> Result<GlyDocument, String> {
    let content = fs::read_to_string(&path).map_err(|e| format!("Failed to read {path}: {e}"))?;
    Ok(parse_gly_document(&content))
}

#[tauri::command]
pub fn write_gly_document(path: String, doc: GlyDocument) -> Result<(), String> {
    let content = serialize_gly_document(&doc);
    fs::write(&path, content).map_err(|e| format!("Failed to write {path}: {e}"))
}

#[tauri::command]
pub fn export_svg_file(path: String, svg: String) -> Result<(), String> {
    fs::write(&path, svg).map_err(|e| format!("Failed to export SVG to {path}: {e}"))
}

fn locate_assets_dir(relative: &str) -> Option<PathBuf> {
    let candidates = [
        PathBuf::from(relative),
        PathBuf::from("..").join(relative),
    ];
    candidates.into_iter().find(|p| p.is_dir())
}

fn list_gly_files(dir: &Path) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    let entries = fs::read_dir(dir).map_err(|e| format!("Cannot read directory: {e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("gly") {
            if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                files.push(name.to_string());
            }
        }
    }
    files.sort();
    Ok(files)
}

#[tauri::command]
pub fn list_corpus_texts() -> Result<Vec<String>, String> {
    let dir = locate_assets_dir("jsesh-texts/src/main/assets/jsesh-texts")
        .ok_or_else(|| "Corpus directory not found".to_string())?;
    list_gly_files(&dir)
}

#[tauri::command]
pub fn read_corpus_text(name: String) -> Result<GlyDocument, String> {
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err("Invalid corpus file name".to_string());
    }
    let dir = locate_assets_dir("jsesh-texts/src/main/assets/jsesh-texts")
        .ok_or_else(|| "Corpus directory not found".to_string())?;
    let content = fs::read_to_string(dir.join(&name))
        .map_err(|e| format!("Failed to read corpus text {name}: {e}"))?;
    Ok(parse_gly_document(&content))
}

#[tauri::command]
pub fn list_templates() -> Result<Vec<String>, String> {
    let dir = locate_assets_dir("jsesh-templates/src/main/assets/jsesh-templates")
        .ok_or_else(|| "Templates directory not found".to_string())?;
    list_gly_files(&dir)
}

#[tauri::command]
pub fn read_template_text(name: String) -> Result<GlyDocument, String> {
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err("Invalid template file name".to_string());
    }
    let dir = locate_assets_dir("jsesh-templates/src/main/assets/jsesh-templates")
        .ok_or_else(|| "Templates directory not found".to_string())?;
    let content = fs::read_to_string(dir.join(&name))
        .map_err(|e| format!("Failed to read template {name}: {e}"))?;
    Ok(parse_gly_document(&content))
}

// ---- Phase 5: Parallel Corpus/Folder Search, Glossary, Preferences, Clipboard & Multi-Window ----

fn app_data_file(app: &AppHandle, file_name: &str) -> PathBuf {
    app.path()
        .app_config_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("jsesh-tauri"))
        .join(file_name)
}

fn with_glossary_mut<T>(
    app: &AppHandle,
    f: impl FnOnce(&mut Glossary, &Path) -> Result<T, String>,
) -> Result<T, String> {
    let path = app_data_file(app, "glossary.txt");
    let mutex = GLOSSARY_CACHE.get_or_init(|| Mutex::new(None));
    let mut guard = mutex
        .lock()
        .map_err(|_| "Glossary lock poisoned".to_string())?;
    if guard.is_none() {
        *guard = Some(Glossary::load_or_default(&path));
    }
    f(guard.as_mut().expect("initialized glossary"), &path)
}

#[tauri::command]
pub fn search_corpus_mdc(options: CorpusSearchOptions) -> Result<CorpusSearchResponse, String> {
    let dir = locate_assets_dir("jsesh-texts/src/main/assets/jsesh-texts")
        .ok_or_else(|| "Corpus directory not found".to_string())?;
    search_folder_mdc(dir.to_string_lossy().to_string(), options)
}

#[tauri::command]
pub fn search_folder_mdc(
    folder: String,
    options: CorpusSearchOptions,
) -> Result<CorpusSearchResponse, String> {
    let dir = PathBuf::from(&folder);
    if !dir.is_dir() {
        return Err(format!("Search folder does not exist: {folder}"));
    }
    let provider_mutex = GLYPH_PROVIDER.get_or_init(|| Mutex::new(None));
    let mut provider_guard = provider_mutex
        .lock()
        .map_err(|_| "Glyph provider lock poisoned".to_string())?;
    if provider_guard.is_none() {
        if let Ok(gdir) = glyph_data_dir() {
            if let Ok(p) = GlyphIndexProvider::load_from_dir(&gdir) {
                *provider_guard = Some(p);
            }
        }
    }
    let sign_mutex = SIGN_DATABASE.get_or_init(|| Mutex::new(None));
    let mut sign_guard = sign_mutex
        .lock()
        .map_err(|_| "Sign database lock poisoned".to_string())?;
    if sign_guard.is_none() {
        if let Ok(gdir) = glyph_data_dir() {
            if let Ok(db) = SignDatabase::load_from_dir(&gdir) {
                *sign_guard = Some(db);
            }
        }
    }
    Ok(search_directory(
        &dir,
        &options,
        provider_guard.as_ref(),
        sign_guard.as_ref(),
    ))
}

#[tauri::command]
pub fn glossary_list(app: AppHandle, query: Option<String>) -> Result<Vec<GlossaryEntry>, String> {
    with_glossary_mut(&app, |g, _| {
        Ok(match query.as_deref() {
            Some(q) if !q.trim().is_empty() => g.search(q),
            _ => g.all_entries(),
        })
    })
}

#[tauri::command]
pub fn glossary_lookup(app: AppHandle, key: String) -> Result<Vec<GlossaryEntry>, String> {
    with_glossary_mut(&app, |g, _| Ok(g.get(&key)))
}

#[tauri::command]
pub fn glossary_add(
    app: AppHandle,
    key: String,
    mdc: String,
) -> Result<Vec<GlossaryEntry>, String> {
    with_glossary_mut(&app, |g, path| {
        g.add(&key, &mdc)?;
        g.save_to_path(path)?;
        Ok(g.all_entries())
    })
}

#[tauri::command]
pub fn glossary_remove(
    app: AppHandle,
    key: String,
    mdc: String,
) -> Result<Vec<GlossaryEntry>, String> {
    with_glossary_mut(&app, |g, path| {
        if g.remove(&key, &mdc) {
            g.save_to_path(path)?;
        }
        Ok(g.all_entries())
    })
}

#[tauri::command]
pub fn load_preferences(app: AppHandle) -> Result<UserPreferences, String> {
    let path = app_data_file(&app, "preferences.json");
    Ok(UserPreferences::load_or_default(&path))
}

#[tauri::command]
pub fn save_preferences(app: AppHandle, prefs: UserPreferences) -> Result<(), String> {
    let path = app_data_file(&app, "preferences.json");
    prefs.save_to_path(&path)
}

#[tauri::command]
pub fn record_recent_file(
    app: AppHandle,
    entry: RecentFileEntry,
) -> Result<Vec<RecentFileEntry>, String> {
    let path = app_data_file(&app, "preferences.json");
    let mut prefs = UserPreferences::load_or_default(&path);
    prefs.record_recent(entry);
    prefs.save_to_path(&path)?;
    Ok(prefs.recent_files)
}

#[tauri::command]
pub fn copy_to_clipboard_text(text: String) -> Result<(), String> {
    copy_text_to_clipboard(&text)
}

#[tauri::command]
pub fn copy_to_clipboard_unicode(input: String) -> Result<UnicodeExportResult, String> {
    let res = export_unicode(input)?;
    copy_text_to_clipboard(&res.text)?;
    Ok(res)
}

#[tauri::command]
pub fn copy_to_clipboard_svg(
    input: String,
    options: Option<RenderRequestOptions>,
) -> Result<(), String> {
    let rendered = render_mdc_svg(input, options)?;
    copy_text_to_clipboard(&rendered.svg)
}

#[tauri::command]
pub fn copy_to_clipboard_png(
    input: String,
    options: Option<RenderRequestOptions>,
    scale: Option<f64>,
) -> Result<(), String> {
    let opts = options.unwrap_or_default();
    let rendered = with_glyph_provider(|provider| {
        export_mdc_png(&input, provider, &opts, scale.unwrap_or(3.0))
    })?;
    copy_rgba_image_to_clipboard(&rendered)
}

#[tauri::command]
pub fn open_new_window(app: AppHandle, title: Option<String>) -> Result<String, String> {
    let id = WINDOW_COUNTER.fetch_add(1, Ordering::Relaxed);
    let label = format!("doc-{id}");
    let win_title = title.unwrap_or_else(|| format!("JSesh — Untitled {id}.gly"));
    WebviewWindowBuilder::new(&app, &label, WebviewUrl::App("index.html".into()))
        .title(&win_title)
        .inner_size(1360.0, 860.0)
        .min_inner_size(960.0, 640.0)
        .build()
        .map_err(|e| format!("Failed to open new window: {e}"))?;
    Ok(label)
}

#[tauri::command]
pub fn set_window_title_dirty(
    window: WebviewWindow,
    title: String,
    dirty: bool,
) -> Result<(), String> {
    let display = if dirty {
        format!("• {title} — JSesh")
    } else {
        format!("{title} — JSesh")
    };
    window
        .set_title(&display)
        .map_err(|e| format!("Failed to set window title: {e}"))
}
