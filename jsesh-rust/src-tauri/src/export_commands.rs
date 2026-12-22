use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use jsesh_rust::GlyphProvider;

use crate::state::{
    default_glyph_data_dir, normalize_optional_dir, resolve_font_preferences, resolve_justified,
    resolve_philology_and_dialect, resolve_user_glyph_dir, EditorManagerState, GlyphProviderState,
    NEXT_WINDOW_ID,
};

pub(crate) fn generate_svg_from_model_with_provider(
    text: &jsesh_rust::HieroglyphicText,
    glyphs: &dyn GlyphProvider,
) -> Result<String, String> {
    let options = jsesh_rust::RenderOptions {
        glyphs: Some(glyphs),
        ..jsesh_rust::RenderOptions::default()
    };
    jsesh_rust::render_hieroglyphic_text_to_svg(text, &options)
}

/// Render a HieroglyphicText model to SVG using the cached Rust glyph provider.
#[tauri::command]
pub(crate) fn render_to_svg(
    app: tauri::AppHandle,
    state: tauri::State<GlyphProviderState>,
    model_json: String,
) -> Result<String, String> {
    let text = serde_json::from_str::<jsesh_rust::HieroglyphicText>(&model_json)
        .map_err(|e| format!("Invalid model JSON: {}", e))?;
    let data_path = default_glyph_data_dir(Some(&app));
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, None)?
    };
    generate_svg_from_model_with_provider(&text, &*provider)
}

/// Render an MdC document string directly to SVG using the cached Rust glyph provider.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_mdc_to_svg(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<GlyphProviderState>,
    editor_mgr: tauri::State<EditorManagerState>,
    mdc: String,
    scale: Option<f64>,
    cadrat_height: Option<f64>,
    background: Option<bool>,
    data_dir: Option<String>,
    user_dir: Option<String>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    justified: Option<bool>,
    philology_is_sign: Option<bool>,
    dialect: Option<jsesh_rust::MdcDialect>,
) -> Result<String, String> {
    let data_path =
        normalize_optional_dir(data_dir).unwrap_or_else(|| default_glyph_data_dir(Some(&app)));
    let user_path = resolve_user_glyph_dir(user_dir, &editor_mgr, window.label());
    let font_prefs = resolve_font_preferences(font_preferences, &editor_mgr, window.label());
    let justified_opt = Some(resolve_justified(justified, &editor_mgr, window.label()));
    let (phil_sign, resolved_dialect) =
        resolve_philology_and_dialect(philology_is_sign, dialect, &editor_mgr, window.label());
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, user_path)?
    };
    let options = jsesh_rust::RenderOptions {
        glyphs: Some(&*provider),
        scale,
        cadrat_height,
        background: background.unwrap_or(false),
        mdc_metadata: Some(mdc.clone()),
        font_preferences: font_prefs,
        justified: justified_opt,
        philology_is_sign: phil_sign,
        dialect: resolved_dialect,
        ..jsesh_rust::RenderOptions::default()
    };
    jsesh_rust::render_mdc_to_svg(&mdc, &options)
}

pub(crate) fn render_mdc_batch_to_svg_with_dialect_helper(
    provider: &dyn GlyphProvider,
    header_properties: &[(String, String)],
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    mdcs: &[String],
    cadrat_height: Option<f64>,
    philology_is_sign: bool,
    dialect: jsesh_rust::MdcDialect,
) -> std::collections::HashMap<String, String> {
    let embedded = jsesh_rust::embedded_signs::embedded_signs_from_map(header_properties);
    let embedded_opt = (!embedded.signs.is_empty()).then_some(&embedded);
    let overlay = jsesh_rust::render::glyph_drawer::EmbeddedGlyphOverlay::new(provider, embedded_opt);
    let height = cadrat_height.filter(|h| *h > 0.0 && h.is_finite()).unwrap_or(28.0);
    let mut out = std::collections::HashMap::with_capacity(mdcs.len());
    for mdc in mdcs {
        if out.contains_key(mdc) {
            continue;
        }
        let opts = jsesh_rust::RenderOptions {
            glyphs: Some(&overlay),
            cadrat_height: Some(height),
            background: false,
            font_preferences: font_preferences.clone(),
            philology_is_sign,
            dialect,
            ..jsesh_rust::RenderOptions::default()
        };
        if let Ok(svg) = jsesh_rust::render_mdc_to_svg(mdc, &opts) {
            out.insert(mdc.clone(), svg);
        }
    }
    out
}

#[allow(dead_code)]
pub(crate) fn render_mdc_batch_to_svg_helper(
    provider: &dyn GlyphProvider,
    header_properties: &[(String, String)],
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    mdcs: &[String],
    cadrat_height: Option<f64>,
) -> std::collections::HashMap<String, String> {
    render_mdc_batch_to_svg_with_dialect_helper(
        provider,
        header_properties,
        font_preferences,
        mdcs,
        cadrat_height,
        true,
        jsesh_rust::MdcDialect::Other,
    )
}

/// Render multiple small MdC snippets to SVG thumbnails in a single IPC call.
#[tauri::command]
pub(crate) fn render_mdc_batch_to_svg(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<GlyphProviderState>,
    editor_mgr: tauri::State<EditorManagerState>,
    mdcs: Vec<String>,
    cadrat_height: Option<f64>,
) -> Result<std::collections::HashMap<String, String>, String> {
    let data_path = default_glyph_data_dir(Some(&app));
    let (user_path, font_prefs, header_props, phil_sign, dialect) = {
        let guard = editor_mgr
            .0
            .lock()
            .map_err(|e| format!("Editor lock error: {e}"))?;
        let win = guard.get(window.label());
        (
            win.and_then(|w| w.user_glyph_dir.clone()),
            win.and_then(|w| w.font_preferences.clone()),
            win.map(|w| w.header_properties.clone()).unwrap_or_default(),
            win.map(|w| w.philology_is_sign).unwrap_or(true),
            win.map(|w| w.dialect).unwrap_or(jsesh_rust::MdcDialect::Other),
        )
    };
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, user_path)?
    };
    Ok(render_mdc_batch_to_svg_with_dialect_helper(
        &*provider,
        &header_props,
        font_prefs,
        &mdcs,
        cadrat_height,
        phil_sign,
        dialect,
    ))
}

/// Convert an MdC document string to Unicode 17 (UAX #57) text.
#[tauri::command]
pub(crate) fn export_to_unicode(
    mdc: String,
    include_format_controls: Option<bool>,
    include_approximations: Option<bool>,
    rtl: Option<bool>,
) -> Result<String, String> {
    let converter =
        jsesh_rust::MdCToUnicodeConverter::with_options(jsesh_rust::MdCToUnicodeOptions {
            include_format_control_chars: include_format_controls.unwrap_or(true),
            include_approximations: include_approximations.unwrap_or(false),
            text_direction: if rtl.unwrap_or(false) {
                jsesh_rust::TextDirection::RightToLeft
            } else {
                jsesh_rust::TextDirection::LeftToRight
            },
        });
    converter
        .convert_mdc_to_unicode(&mdc)
        .map_err(|e| format!("{e:?}"))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn export_to_png_base64_with_dialect_helper(
    glyphs: &dyn GlyphProvider,
    mdc: &str,
    scale: Option<f64>,
    cadrat_height: Option<f64>,
    background: Option<String>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    justified: Option<bool>,
    philology_is_sign: bool,
    dialect: jsesh_rust::MdcDialect,
) -> Result<String, String> {
    let options = jsesh_rust::PngExportOptions {
        scale: scale.unwrap_or(2.0),
        cadrat_height,
        background: match background {
            Some(s) if s.eq_ignore_ascii_case("transparent") || s.is_empty() => None,
            Some(s) => Some(s),
            None => Some("#ffffff".to_string()),
        },
        font_preferences,
        justified,
        philology_is_sign,
        dialect,
        ..jsesh_rust::PngExportOptions::default()
    };
    jsesh_rust::export_to_png_base64_with_glyphs(mdc, &options, Some(glyphs))
}

pub(crate) fn export_to_png_base64_helper(
    glyphs: &dyn GlyphProvider,
    mdc: &str,
    scale: Option<f64>,
    cadrat_height: Option<f64>,
    background: Option<String>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    justified: Option<bool>,
) -> Result<String, String> {
    export_to_png_base64_with_dialect_helper(
        glyphs,
        mdc,
        scale,
        cadrat_height,
        background,
        font_preferences,
        justified,
        true,
        jsesh_rust::MdcDialect::Other,
    )
}

/// Render an MdC document string to a Base64-encoded RGBA PNG using the cached glyph provider.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn export_to_png_base64(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<GlyphProviderState>,
    editor_mgr: tauri::State<EditorManagerState>,
    mdc: String,
    scale: Option<f64>,
    cadrat_height: Option<f64>,
    background: Option<String>,
    data_dir: Option<String>,
    user_dir: Option<String>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    justified: Option<bool>,
    philology_is_sign: Option<bool>,
    dialect: Option<jsesh_rust::MdcDialect>,
) -> Result<String, String> {
    let data_path =
        normalize_optional_dir(data_dir).unwrap_or_else(|| default_glyph_data_dir(Some(&app)));
    let user_path = resolve_user_glyph_dir(user_dir, &editor_mgr, window.label());
    let font_prefs = resolve_font_preferences(font_preferences, &editor_mgr, window.label());
    let justified_opt = Some(resolve_justified(justified, &editor_mgr, window.label()));
    let (phil_sign, resolved_dialect) =
        resolve_philology_and_dialect(philology_is_sign, dialect, &editor_mgr, window.label());
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, user_path)?
    };
    export_to_png_base64_with_dialect_helper(
        &*provider,
        &mdc,
        scale,
        cadrat_height,
        background,
        font_prefs,
        justified_opt,
        phil_sign,
        resolved_dialect,
    )
}

fn parse_rtf_mode(mode: &str) -> jsesh_rust::RtfExportMode {
    match mode.trim().to_ascii_lowercase().as_str() {
        "grouped" | "grouped_cadrats" | "grouped-cadrats" => {
            jsesh_rust::RtfExportMode::GroupedCadrats
        }
        "per_cadrat" | "picture_per_cadrat" | "picture-per-cadrat" => {
            jsesh_rust::RtfExportMode::PicturePerCadrat
        }
        _ => jsesh_rust::RtfExportMode::OneLargePicture,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn export_document_file_with_dialect_helper(
    glyphs: &dyn GlyphProvider,
    mdc: &str,
    path: &Path,
    format: Option<String>,
    scale: Option<f64>,
    cadrat_height: Option<f64>,
    paginated: Option<bool>,
    rtf_mode: Option<String>,
    rtf_respect_text_layout: Option<bool>,
    background: Option<bool>,
    transparent: Option<bool>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    title: Option<String>,
    author: Option<String>,
    keywords: Option<String>,
    page_size: Option<String>,
    show_page_numbers: Option<bool>,
    encapsulated: Option<bool>,
    justified: Option<bool>,
    svg_include_mdc: Option<bool>,
    svg_annotations: Option<jsesh_rust::render::sign_annotations::SvgSignAnnotationOptions>,
    philology_is_sign: bool,
    dialect: jsesh_rust::MdcDialect,
) -> Result<(), String> {
    let fmt = match format.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(f) => Some(f.parse::<jsesh_rust::ExportFormat>()?),
        None => None,
    };
    let mut options = jsesh_rust::ExportOptions::default();
    options.svg.philology_is_sign = philology_is_sign;
    options.svg.dialect = dialect;
    options.png.philology_is_sign = philology_is_sign;
    options.png.dialect = dialect;
    options.pdf.philology_is_sign = philology_is_sign;
    options.pdf.dialect = dialect;
    options.eps.philology_is_sign = philology_is_sign;
    options.eps.dialect = dialect;
    options.rtf.philology_is_sign = philology_is_sign;
    options.rtf.dialect = dialect;
    options.metafile.philology_is_sign = philology_is_sign;
    options.metafile.dialect = dialect;
    if let Some(s) = scale {
        options.svg.scale = Some(s);
        options.png.scale = s;
        options.pdf.scale = s;
        options.eps.scale = s;
        options.metafile.scale = s;
    }
    if let Some(h) = cadrat_height {
        options.svg.cadrat_height = Some(h);
        options.png.cadrat_height = Some(h);
        options.pdf.cadrat_height = Some(h);
        options.eps.cadrat_height = Some(h);
        options.metafile.cadrat_height = Some(h);
        options.rtf.cadrat_height = h;
    }
    if let Some(p) = paginated {
        options.pdf.paginated = p;
    }
    options.pdf.title = title;
    options.pdf.author = author;
    options.pdf.keywords = keywords;
    if let Some(size) = page_size {
        options.pdf.page_size = size.parse::<jsesh_rust::export::PdfPageSize>()?;
    }
    if let Some(show) = show_page_numbers {
        options.pdf.show_page_numbers = show;
    }
    if let Some(value) = encapsulated {
        options.pdf.encapsulated = value;
    }
    if let Some(value) = background {
        options.svg.background = value;
        options.pdf.background = value;
        options.eps.background = value;
    }
    if let Some(value) = transparent {
        options.png.background = if value {
            None
        } else {
            Some("#ffffff".to_string())
        };
    }
    if let Some(mode) = rtf_mode.as_deref() {
        options.rtf.mode = parse_rtf_mode(mode);
    }
    if let Some(respect) = rtf_respect_text_layout {
        options.rtf.respect_text_layout = respect;
    }
    if let Some(fp) = font_preferences {
        options.svg.font_preferences = Some(fp.clone());
        options.png.font_preferences = Some(fp.clone());
        options.pdf.font_preferences = Some(fp.clone());
        options.eps.font_preferences = Some(fp.clone());
        options.metafile.font_preferences = Some(fp.clone());
        options.rtf.font_preferences = Some(fp);
    }
    if let Some(j) = justified {
        options.svg.justified = Some(j);
        options.png.justified = Some(j);
        options.pdf.justified = Some(j);
        options.eps.justified = Some(j);
        options.metafile.justified = Some(j);
        options.rtf.justified = Some(j);
    }
    if let Some(include_mdc) = svg_include_mdc {
        options.svg.include_mdc = include_mdc;
    }
    if let Some(sign_annotations) = svg_annotations {
        options.svg.sign_annotations = Some(sign_annotations);
    }
    jsesh_rust::export_to_file_with_glyphs(mdc, path, fmt, &options, Some(glyphs))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn export_document_file_helper(
    glyphs: &dyn GlyphProvider,
    mdc: &str,
    path: &Path,
    format: Option<String>,
    scale: Option<f64>,
    cadrat_height: Option<f64>,
    paginated: Option<bool>,
    rtf_mode: Option<String>,
    rtf_respect_text_layout: Option<bool>,
    background: Option<bool>,
    transparent: Option<bool>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    title: Option<String>,
    author: Option<String>,
    keywords: Option<String>,
    page_size: Option<String>,
    show_page_numbers: Option<bool>,
    encapsulated: Option<bool>,
    justified: Option<bool>,
    svg_include_mdc: Option<bool>,
    svg_annotations: Option<jsesh_rust::render::sign_annotations::SvgSignAnnotationOptions>,
) -> Result<(), String> {
    export_document_file_with_dialect_helper(
        glyphs,
        mdc,
        path,
        format,
        scale,
        cadrat_height,
        paginated,
        rtf_mode,
        rtf_respect_text_layout,
        background,
        transparent,
        font_preferences,
        title,
        author,
        keywords,
        page_size,
        show_page_numbers,
        encapsulated,
        justified,
        svg_include_mdc,
        svg_annotations,
        true,
        jsesh_rust::MdcDialect::Other,
    )
}

/// Export an MdC document string to a file (`svg`, `png`, `pdf`, `rtf`, `html`, or `txt`).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn export_document_file(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<GlyphProviderState>,
    editor_mgr: tauri::State<EditorManagerState>,
    mdc: String,
    path: String,
    format: Option<String>,
    scale: Option<f64>,
    cadrat_height: Option<f64>,
    paginated: Option<bool>,
    rtf_mode: Option<String>,
    rtf_respect_text_layout: Option<bool>,
    background: Option<bool>,
    transparent: Option<bool>,
    data_dir: Option<String>,
    user_dir: Option<String>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    title: Option<String>,
    author: Option<String>,
    keywords: Option<String>,
    page_size: Option<String>,
    show_page_numbers: Option<bool>,
    encapsulated: Option<bool>,
    justified: Option<bool>,
    svg_include_mdc: Option<bool>,
    svg_annotations: Option<jsesh_rust::render::sign_annotations::SvgSignAnnotationOptions>,
    philology_is_sign: Option<bool>,
    dialect: Option<jsesh_rust::MdcDialect>,
) -> Result<(), String> {
    let data_path =
        normalize_optional_dir(data_dir).unwrap_or_else(|| default_glyph_data_dir(Some(&app)));
    let user_path = resolve_user_glyph_dir(user_dir, &editor_mgr, window.label());
    let font_prefs = resolve_font_preferences(font_preferences, &editor_mgr, window.label());
    let justified_opt = Some(resolve_justified(justified, &editor_mgr, window.label()));
    let (phil_sign, resolved_dialect) =
        resolve_philology_and_dialect(philology_is_sign, dialect, &editor_mgr, window.label());
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, user_path)?
    };
    export_document_file_with_dialect_helper(
        &*provider,
        &mdc,
        Path::new(&path),
        format,
        scale,
        cadrat_height,
        paginated,
        rtf_mode,
        rtf_respect_text_layout,
        background,
        transparent,
        font_prefs,
        title,
        author,
        keywords,
        page_size,
        show_page_numbers,
        encapsulated,
        justified_opt,
        svg_include_mdc,
        svg_annotations,
        phil_sign,
        resolved_dialect,
    )
}

pub(crate) fn next_quick_pdf_filename(folder: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder)
        .map_err(|e| format!("Unable to create Quick PDF folder: {e}"))?;
    let mut max_id = 0u64;
    if let Ok(entries) = std::fs::read_dir(folder) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name_str) = name.to_str() else {
                continue;
            };
            let lower = name_str.to_ascii_lowercase();
            if let Some(num_part) = lower
                .strip_prefix("jsesh")
                .and_then(|s| s.strip_suffix(".pdf"))
            {
                if !num_part.is_empty() && num_part.bytes().all(|b| b.is_ascii_digit()) {
                    if let Ok(n) = num_part.parse::<u64>() {
                        max_id = max_id.max(n);
                    }
                }
            }
        }
    }
    let next = max_id + 1;
    Ok(folder.join(format!("jsesh{next:06}.pdf")))
}

pub(crate) fn quick_pdf_export_with_dialect_helper(
    glyphs: &dyn GlyphProvider,
    folder: &Path,
    mdc: &str,
    cadrat_height: Option<f64>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    justified: Option<bool>,
    philology_is_sign: bool,
    dialect: jsesh_rust::MdcDialect,
) -> Result<String, String> {
    let target = next_quick_pdf_filename(folder)?;
    let mut options = jsesh_rust::ExportOptions::default();
    options.pdf.paginated = false;
    options.pdf.encapsulated = true;
    options.pdf.show_page_numbers = false;
    options.pdf.cadrat_height = Some(cadrat_height.unwrap_or(18.0));
    options.pdf.background = false;
    options.pdf.font_preferences = font_preferences;
    options.pdf.justified = justified;
    options.pdf.philology_is_sign = philology_is_sign;
    options.pdf.dialect = dialect;
    jsesh_rust::export_to_file_with_glyphs(
        mdc,
        &target,
        Some(jsesh_rust::ExportFormat::Pdf),
        &options,
        Some(glyphs),
    )?;
    Ok(target.to_string_lossy().to_string())
}

#[allow(dead_code)]
pub(crate) fn quick_pdf_export_helper(
    glyphs: &dyn GlyphProvider,
    folder: &Path,
    mdc: &str,
    cadrat_height: Option<f64>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    justified: Option<bool>,
) -> Result<String, String> {
    quick_pdf_export_with_dialect_helper(
        glyphs,
        folder,
        mdc,
        cadrat_height,
        font_preferences,
        justified,
        true,
        jsesh_rust::MdcDialect::Other,
    )
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn quick_pdf_export_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<GlyphProviderState>,
    editor_mgr: tauri::State<EditorManagerState>,
    folder: String,
    mdc: String,
    selection_mdc: Option<String>,
    cadrat_height: Option<f64>,
    user_dir: Option<String>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    justified: Option<bool>,
    philology_is_sign: Option<bool>,
    dialect: Option<jsesh_rust::MdcDialect>,
) -> Result<String, String> {
    let trimmed_folder = folder.trim();
    if trimmed_folder.is_empty() {
        return Err("Quick PDF export folder is not configured".to_string());
    }
    let data_path = default_glyph_data_dir(Some(&app));
    let user_path = resolve_user_glyph_dir(user_dir, &editor_mgr, window.label());
    let font_prefs = resolve_font_preferences(font_preferences, &editor_mgr, window.label());
    let justified_opt = Some(resolve_justified(justified, &editor_mgr, window.label()));
    let (phil_sign, resolved_dialect) =
        resolve_philology_and_dialect(philology_is_sign, dialect, &editor_mgr, window.label());
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, user_path)?
    };
    let effective_mdc = match selection_mdc.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(sel) => {
            let (props, _) = jsesh_rust::parse_jsesh_header(&mdc);
            if props.is_empty() {
                sel.to_string()
            } else {
                format!("{}{}", jsesh_rust::write_jsesh_header(&props), sel)
            }
        }
        None => mdc,
    };
    quick_pdf_export_with_dialect_helper(
        &*provider,
        Path::new(trimmed_folder),
        &effective_mdc,
        cadrat_height,
        font_prefs,
        justified_opt,
        phil_sign,
        resolved_dialect,
    )
}

pub(crate) const JSESH_FRAGMENT_UTI: &str = "org.qenherkhopeshef.jsesh.fragment";

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClipboardCopyPrefs {
    pub(crate) rtf: bool,
    pub(crate) pdf: bool,
    pub(crate) image: bool,
    pub(crate) text: bool,
    #[serde(default)]
    pub(crate) text_format: String,
    #[serde(default)]
    pub(crate) unicode_approximations: bool,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EditorClipboardCopyRequest {
    pub(crate) format: Option<String>,
    pub(crate) cut: Option<bool>,
    pub(crate) cadrat_height: Option<f64>,
    pub(crate) user_dir: Option<String>,
    pub(crate) font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    pub(crate) justified: Option<bool>,
    pub(crate) rtf_mode: Option<String>,
    pub(crate) rtf_respect_text_layout: Option<bool>,
    pub(crate) clipboard_prefs: Option<ClipboardCopyPrefs>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EditorClipboardCopyResponse {
    pub(crate) copied: bool,
    pub(crate) formats: Vec<String>,
    pub(crate) message: String,
    pub(crate) header: String,
    pub(crate) snapshot: Option<crate::editor_commands::EditorSnapshot>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ClipboardBundle {
    pub(crate) fragment_json: Option<String>,
    pub(crate) plain_text: Option<String>,
    pub(crate) rtf: Option<Vec<u8>>,
    pub(crate) pdf: Option<Vec<u8>>,
    pub(crate) png: Option<Vec<u8>>,
    pub(crate) formats: Vec<String>,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClipboardReadPayload {
    pub(crate) fragment_b64: Option<String>,
    pub(crate) rtf_b64: Option<String>,
    pub(crate) pdf_b64: Option<String>,
    pub(crate) text: Option<String>,
}

fn is_embedded_sign_header_key(key: &str) -> bool {
    key == "JSesh_max_embedded_sign_id" || key.starts_with("JSesh_embedded_sign_")
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_clipboard_bundle(
    provider: &dyn GlyphProvider,
    items: &[jsesh_rust::TopItem],
    philology_is_sign: bool,
    header_properties: &[(String, String)],
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    justified: Option<bool>,
    cadrat_height: Option<f64>,
    rtl: bool,
    rtf_mode: Option<&str>,
    rtf_respect_text_layout: bool,
    explicit_format: Option<&str>,
    prefs: &ClipboardCopyPrefs,
) -> Result<ClipboardBundle, String> {
    if items.is_empty() {
        return Ok(ClipboardBundle::default());
    }

    let h = cadrat_height
        .filter(|v| *v > 0.0 && v.is_finite())
        .unwrap_or(18.0);
    let source_embedded = jsesh_rust::embedded_signs::embedded_signs_from_map(header_properties);
    let fragment =
        jsesh_rust::embedded_signs::JSeshFragment::from_items(items, philology_is_sign, &source_embedded);

    let mut effective_header_props: Vec<(String, String)> = header_properties
        .iter()
        .filter(|(k, _)| !is_embedded_sign_header_key(k))
        .cloned()
        .collect();
    if !fragment.signs.is_empty() {
        let restricted = jsesh_rust::embedded_signs::EmbeddedSigns {
            max_id: source_embedded.max_id,
            signs: fragment.signs.clone(),
        };
        effective_header_props.extend(jsesh_rust::embedded_signs::embedded_signs_to_map(&restricted));
    }

    let effective_header = if effective_header_props.is_empty() {
        String::new()
    } else {
        jsesh_rust::write_jsesh_header(&effective_header_props)
    };
    let effective_mdc = if effective_header.is_empty() {
        fragment.mdc.clone()
    } else {
        format!("{effective_header}{}", fragment.mdc)
    };

    let mut cleaned_items = items.to_vec();
    jsesh_rust::embedded_signs::strip_sid_in_items(&mut cleaned_items);
    let model = jsesh_rust::HieroglyphicText {
        top_items: cleaned_items,
        metadata: jsesh_rust::ModelMetadata {
            header_properties: effective_header_props,
            ..Default::default()
        },
    };

    let make_unicode = |include_controls: bool| -> String {
        let converter =
            jsesh_rust::MdCToUnicodeConverter::with_options(jsesh_rust::MdCToUnicodeOptions {
                include_format_control_chars: include_controls,
                include_approximations: prefs.unicode_approximations,
                text_direction: if rtl {
                    jsesh_rust::TextDirection::RightToLeft
                } else {
                    jsesh_rust::TextDirection::LeftToRight
                },
            });
        converter.convert_to_unicode(&model)
    };

    let make_pdf = || -> Result<Vec<u8>, String> {
        let mut opts = jsesh_rust::PdfExportOptions::default();
        opts.paginated = false;
        opts.encapsulated = true;
        opts.show_page_numbers = false;
        opts.cadrat_height = Some(h);
        opts.background = false;
        opts.font_preferences = font_preferences.clone();
        opts.justified = justified;
        opts.philology_is_sign = philology_is_sign;
        opts.embed_mdc = true;
        opts.mdc_source = Some(effective_mdc.clone());
        jsesh_rust::export_model_to_pdf_with_glyphs(&model, &opts, Some(provider))
    };

    let make_rtf = || -> Result<Vec<u8>, String> {
        let mut opts = jsesh_rust::RtfExportOptions::default();
        opts.cadrat_height = h;
        opts.font_preferences = font_preferences.clone();
        opts.justified = justified;
        opts.philology_is_sign = philology_is_sign;
        if let Some(mode) = rtf_mode {
            opts.mode = parse_rtf_mode(mode);
        }
        opts.respect_text_layout = rtf_respect_text_layout;
        let rtf = jsesh_rust::export_model_to_rtf_with_glyphs(&model, &opts, Some(provider))?;
        Ok(rtf.into_bytes())
    };

    let make_png = || -> Result<Vec<u8>, String> {
        let opts = jsesh_rust::PngExportOptions {
            scale: 2.0,
            cadrat_height: Some(h),
            background: None,
            font_preferences: font_preferences.clone(),
            justified,
            philology_is_sign,
            ..jsesh_rust::PngExportOptions::default()
        };
        jsesh_rust::export_model_to_png_with_glyphs(&model, &opts, Some(provider))
    };

    let make_svg = || -> Result<String, String> {
        let opts = jsesh_rust::SvgExportOptions {
            cadrat_height: Some(h),
            background: false,
            mdc_metadata: Some(effective_mdc.clone()),
            font_preferences: font_preferences.clone(),
            justified,
            philology_is_sign,
            ..jsesh_rust::SvgExportOptions::default()
        };
        jsesh_rust::export_model_to_svg_with_glyphs(&model, &opts, Some(provider))
    };

    let mut bundle = ClipboardBundle::default();
    if let Some(fmt) = explicit_format
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
    {
        match fmt.as_str() {
            "mdc" => {
                bundle.plain_text = Some(fragment.mdc);
                bundle.formats.push("mdc".to_string());
            }
            "unicode" => {
                bundle.plain_text = Some(make_unicode(false));
                bundle.formats.push("unicode".to_string());
            }
            "unicode17" => {
                bundle.plain_text = Some(make_unicode(true));
                bundle.formats.push("unicode17".to_string());
            }
            "svg" => {
                bundle.plain_text = Some(make_svg()?);
                bundle.formats.push("svg".to_string());
            }
            "pdf" => {
                bundle.pdf = Some(make_pdf()?);
                bundle.formats.push("pdf".to_string());
            }
            "rtf" => {
                bundle.rtf = Some(make_rtf()?);
                bundle.formats.push("rtf".to_string());
            }
            "png" => {
                bundle.png = Some(make_png()?);
                bundle.formats.push("png".to_string());
            }
            other => return Err(format!("Unsupported clipboard format: {other}")),
        }
        return Ok(bundle);
    }

    let fragment_json = serde_json::to_string(&fragment)
        .map_err(|e| format!("Failed to serialize clipboard fragment: {e}"))?;
    bundle.fragment_json = Some(fragment_json);
    bundle.formats.push("fragment".to_string());

    if prefs.rtf {
        bundle.rtf = Some(make_rtf()?);
        bundle.formats.push("rtf".to_string());
    }
    if prefs.pdf {
        bundle.pdf = Some(make_pdf()?);
        bundle.formats.push("pdf".to_string());
    }
    if prefs.image {
        bundle.png = Some(make_png()?);
        bundle.formats.push("png".to_string());
    }
    if prefs.text {
        let text_value = match prefs.text_format.trim().to_ascii_lowercase().as_str() {
            "unicode" => make_unicode(false),
            "unicode17" => make_unicode(true),
            _ => fragment.mdc,
        };
        bundle.plain_text = Some(text_value);
        bundle.formats.push("text".to_string());
    }

    Ok(bundle)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_clipboard_bytes_with_dialect(
    provider: &dyn GlyphProvider,
    format: &str,
    mdc: &str,
    cadrat_height: Option<f64>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    justified: Option<bool>,
    rtf_mode: Option<String>,
    rtf_respect_text_layout: Option<bool>,
    philology_is_sign: bool,
    dialect: jsesh_rust::MdcDialect,
) -> Result<(&'static str, Vec<u8>), String> {
    let h = cadrat_height
        .filter(|v| *v > 0.0 && v.is_finite())
        .unwrap_or(18.0);
    match format.trim().to_ascii_lowercase().as_str() {
        "pdf" => {
            let mut opts = jsesh_rust::PdfExportOptions::default();
            opts.paginated = false;
            opts.encapsulated = true;
            opts.show_page_numbers = false;
            opts.cadrat_height = Some(h);
            opts.background = false;
            opts.font_preferences = font_preferences;
            opts.justified = justified;
            opts.philology_is_sign = philology_is_sign;
            opts.dialect = dialect;
            let bytes = jsesh_rust::export_to_pdf_with_glyphs(mdc, &opts, Some(provider))?;
            Ok(("pdf", bytes))
        }
        "rtf" => {
            let mut opts = jsesh_rust::RtfExportOptions::default();
            opts.cadrat_height = h;
            opts.font_preferences = font_preferences;
            opts.justified = justified;
            opts.philology_is_sign = philology_is_sign;
            opts.dialect = dialect;
            if let Some(mode) = rtf_mode.as_deref() {
                opts.mode = parse_rtf_mode(mode);
            }
            if let Some(respect) = rtf_respect_text_layout {
                opts.respect_text_layout = respect;
            }
            let rtf = jsesh_rust::export_to_rtf_with_glyphs(mdc, &opts, Some(provider))?;
            Ok(("rtf", rtf.into_bytes()))
        }
        other => Err(format!("Unsupported formatted clipboard format: {other}")),
    }
}

#[allow(clippy::too_many_arguments, dead_code)]
pub(crate) fn render_clipboard_bytes(
    provider: &dyn GlyphProvider,
    format: &str,
    mdc: &str,
    cadrat_height: Option<f64>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    justified: Option<bool>,
    rtf_mode: Option<String>,
    rtf_respect_text_layout: Option<bool>,
) -> Result<(&'static str, Vec<u8>), String> {
    render_clipboard_bytes_with_dialect(
        provider,
        format,
        mdc,
        cadrat_height,
        font_preferences,
        justified,
        rtf_mode,
        rtf_respect_text_layout,
        true,
        jsesh_rust::MdcDialect::Other,
    )
}

/// PowerShell, without the console window a graphical application would
/// otherwise open for it.
#[cfg(target_os = "windows")]
fn hidden_powershell() -> std::process::Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = std::process::Command::new("powershell");
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

pub(crate) fn write_clipboard_bundle_to_os(bundle: &ClipboardBundle) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let mut entries: Vec<(&'static str, &[u8])> = Vec::new();
        if let Some(fragment) = &bundle.fragment_json {
            entries.push((JSESH_FRAGMENT_UTI, fragment.as_bytes()));
        }
        if let Some(rtf) = &bundle.rtf {
            entries.push(("public.rtf", rtf.as_slice()));
        }
        if let Some(pdf) = &bundle.pdf {
            entries.push(("com.adobe.pdf", pdf.as_slice()));
        }
        if let Some(png) = &bundle.png {
            entries.push(("public.png", png.as_slice()));
        }
        if let Some(txt) = &bundle.plain_text {
            entries.push(("public.utf8-plain-text", txt.as_bytes()));
        }
        if entries.is_empty() {
            return Ok(());
        }

        let mut temp_paths: Vec<PathBuf> = Vec::with_capacity(entries.len());
        let mut args: Vec<String> = Vec::with_capacity(entries.len() * 2);
        for (uti, bytes) in entries {
            let tmp = std::env::temp_dir().join(format!(
                "jsesh-clip-{}-{}.bin",
                std::process::id(),
                NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed),
            ));
            if let Err(e) = std::fs::write(&tmp, bytes) {
                for p in &temp_paths {
                    let _ = std::fs::remove_file(p);
                }
                return Err(format!("Failed writing clipboard temp: {e}"));
            }
            args.push(tmp.to_string_lossy().to_string());
            args.push(uti.to_string());
            temp_paths.push(tmp);
        }

        let script = r#"
ObjC.import('AppKit');
ObjC.import('Foundation');
function run(argv) {
    var types = [];
    var items = [];
    for (var i = 0; i + 1 < argv.length; i += 2) {
        var data = $.NSData.dataWithContentsOfFile(argv[i]);
        if (!data) { throw new Error('Could not read temp data'); }
        var uti = argv[i + 1];
        types.push(uti);
        items.push({ uti: uti, data: data });
    }
    var pb = $.NSPasteboard.generalPasteboard;
    pb.clearContents;
    pb.declareTypesOwner(types, null);
    for (var j = 0; j < items.length; j++) {
        if (!pb.setDataForType(items[j].data, items[j].uti)) {
            throw new Error('Pasteboard setDataForType failed for ' + items[j].uti);
        }
    }
}
"#;
        let output = std::process::Command::new("/usr/bin/osascript")
            .arg("-l")
            .arg("JavaScript")
            .arg("-e")
            .arg(script)
            .args(&args)
            .output();
        for p in &temp_paths {
            let _ = std::fs::remove_file(p);
        }
        let out = output.map_err(|e| format!("osascript failed: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "Clipboard write failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        return Ok(());
    }

    #[cfg(target_os = "linux")]
    {
        use std::io::Write;
        let primary: Option<(&str, &[u8])> = if let Some(png) = &bundle.png {
            if bundle.plain_text.is_none() && bundle.rtf.is_none() && bundle.pdf.is_none() {
                Some(("image/png", png.as_slice()))
            } else {
                bundle
                    .plain_text
                    .as_deref()
                    .map(|t| ("text/plain;charset=utf-8", t.as_bytes()))
                    .or_else(|| bundle.rtf.as_deref().map(|b| ("text/rtf", b)))
                    .or_else(|| bundle.pdf.as_deref().map(|b| ("application/pdf", b)))
                    .or(Some(("image/png", png.as_slice())))
            }
        } else {
            bundle
                .plain_text
                .as_deref()
                .map(|t| ("text/plain;charset=utf-8", t.as_bytes()))
                .or_else(|| bundle.rtf.as_deref().map(|b| ("text/rtf", b)))
                .or_else(|| bundle.pdf.as_deref().map(|b| ("application/pdf", b)))
                .or_else(|| {
                    bundle
                        .fragment_json
                        .as_deref()
                        .map(|j| ("application/x-jsesh-fragment", j.as_bytes()))
                })
        };
        let Some((mime, bytes)) = primary else {
            return Ok(());
        };
        for (cmd, args) in [
            ("wl-copy", vec!["--type", mime]),
            ("xclip", vec!["-selection", "clipboard", "-t", mime]),
        ] {
            if let Ok(mut child) = std::process::Command::new(cmd)
                .args(&args)
                .stdin(std::process::Stdio::piped())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(bytes);
                }
                if child.wait().is_ok_and(|s| s.success()) {
                    return Ok(());
                }
            }
        }
        return Err("Clipboard copy requires wl-copy or xclip".to_string());
    }

    #[cfg(target_os = "windows")]
    {
        let mut temp_paths: Vec<PathBuf> = Vec::new();
        let mut lines = vec![
            "Add-Type -AssemblyName System.Windows.Forms;".to_string(),
            "$do = New-Object System.Windows.Forms.DataObject;".to_string(),
        ];
        let mut push_bytes = |format_name: &str, bytes: &[u8], as_stream: bool| -> Result<(), String> {
            let tmp = std::env::temp_dir().join(format!(
                "jsesh-clip-{}-{}.bin",
                std::process::id(),
                NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed),
            ));
            std::fs::write(&tmp, bytes).map_err(|e| format!("Failed writing clipboard temp: {e}"))?;
            let path_escaped = tmp.to_string_lossy().replace('\'', "''");
            temp_paths.push(tmp);
            if as_stream {
                lines.push(format!(
                    "$b = [System.IO.File]::ReadAllBytes('{path_escaped}'); $do.SetData('{format_name}', (New-Object System.IO.MemoryStream(,$b)));"
                ));
            } else {
                lines.push(format!(
                    "$b = [System.IO.File]::ReadAllBytes('{path_escaped}'); $do.SetData('{format_name}', $b);"
                ));
            }
            Ok(())
        };
        let mut write_res: Result<(), String> = Ok(());
        if let Some(fragment) = &bundle.fragment_json {
            write_res = push_bytes("JSeshFragment", fragment.as_bytes(), false);
        }
        if write_res.is_ok() {
            if let Some(rtf) = &bundle.rtf {
                // The readers of this format look for a final NUL; without it,
                // they also take the bytes which happen to follow in memory.
                let mut terminated = rtf.clone();
                terminated.push(0);
                write_res = push_bytes("Rich Text Format", &terminated, true);
            }
        }
        if write_res.is_ok() {
            if let Some(pdf) = &bundle.pdf {
                write_res = push_bytes("Portable Document Format", pdf, true);
            }
        }
        if write_res.is_ok() {
            if let Some(png) = &bundle.png {
                write_res = push_bytes("PNG", png, true);
            }
        }
        if write_res.is_ok() {
            if let Some(txt) = &bundle.plain_text {
                let tmp = std::env::temp_dir().join(format!(
                    "jsesh-clip-{}-{}.txt",
                    std::process::id(),
                    NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed),
                ));
                if let Err(e) = std::fs::write(&tmp, txt.as_bytes()) {
                    write_res = Err(format!("Failed writing clipboard temp: {e}"));
                } else {
                    let path_escaped = tmp.to_string_lossy().replace('\'', "''");
                    temp_paths.push(tmp);
                    lines.push(format!(
                        "$t = [System.IO.File]::ReadAllText('{path_escaped}', [System.Text.Encoding]::UTF8); $do.SetText($t, [System.Windows.Forms.TextDataFormat]::UnicodeText);"
                    ));
                }
            }
        }
        if let Err(e) = write_res {
            for p in &temp_paths {
                let _ = std::fs::remove_file(p);
            }
            return Err(e);
        }
        lines.push("[System.Windows.Forms.Clipboard]::SetDataObject($do, $true);".to_string());
        let ps = lines.join(" ");
        let out = hidden_powershell()
            .args(["-STA", "-NoProfile", "-Command", &ps])
            .output();
        for p in &temp_paths {
            let _ = std::fs::remove_file(p);
        }
        let out = out.map_err(|e| format!("PowerShell clipboard failed: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "Clipboard write failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        return Ok(());
    }

    #[allow(unreachable_code)]
    Err("Clipboard write unsupported on this OS".to_string())
}

pub(crate) fn read_clipboard_from_os() -> Result<ClipboardReadPayload, String> {
    #[cfg(target_os = "macos")]
    {
        let script = r#"
ObjC.import('AppKit');
ObjC.import('Foundation');
function run() {
    var pb = $.NSPasteboard.generalPasteboard;
    function b64(uti) {
        var d = pb.dataForType(uti);
        if (!d || d.isNil()) return null;
        return ObjC.unwrap(d.base64EncodedStringWithOptions(0));
    }
    var txt = pb.stringForType('public.utf8-plain-text');
    return JSON.stringify({
        fragmentB64: b64('org.qenherkhopeshef.jsesh.fragment'),
        rtfB64: b64('public.rtf'),
        pdfB64: b64('com.adobe.pdf'),
        text: (txt && !txt.isNil()) ? ObjC.unwrap(txt) : null
    });
}
"#;
        let out = std::process::Command::new("/usr/bin/osascript")
            .arg("-l")
            .arg("JavaScript")
            .arg("-e")
            .arg(script)
            .output()
            .map_err(|e| format!("osascript clipboard read failed: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "Clipboard read failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        let payload: ClipboardReadPayload = serde_json::from_slice(&out.stdout)
            .map_err(|e| format!("Invalid clipboard JSON: {e}"))?;
        return Ok(payload);
    }

    #[cfg(target_os = "linux")]
    {
        let read_mime = |mime: &str| -> Option<Vec<u8>> {
            for (cmd, args) in [
                ("wl-paste", vec!["--no-newline", "--type", mime]),
                ("xclip", vec!["-selection", "clipboard", "-o", "-t", mime]),
            ] {
                if let Ok(out) = std::process::Command::new(cmd).args(&args).output() {
                    if out.status.success() && !out.stdout.is_empty() {
                        return Some(out.stdout);
                    }
                }
            }
            None
        };
        let fragment_b64 =
            read_mime("application/x-jsesh-fragment").map(|b| jsesh_rust::base64::encode(&b));
        let rtf_b64 = read_mime("text/rtf")
            .or_else(|| read_mime("application/rtf"))
            .map(|b| jsesh_rust::base64::encode(&b));
        let pdf_b64 = read_mime("application/pdf").map(|b| jsesh_rust::base64::encode(&b));
        let text = read_mime("text/plain;charset=utf-8")
            .or_else(|| read_mime("text/plain"))
            .and_then(|b| String::from_utf8(b).ok());
        return Ok(ClipboardReadPayload {
            fragment_b64,
            rtf_b64,
            pdf_b64,
            text,
        });
    }

    #[cfg(target_os = "windows")]
    {
        // The output is read as UTF-8 below: PowerShell writes in the OEM code
        // page unless told otherwise, which loses transliteration letters.
        let ps = r#"
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false;
Add-Type -AssemblyName System.Windows.Forms;
$do = [System.Windows.Forms.Clipboard]::GetDataObject();
function ReadBytes($fmt) {
    if ($null -eq $do -or -not $do.GetDataPresent($fmt)) { return $null }
    $v = $do.GetData($fmt);
    if ($v -is [byte[]]) { return [Convert]::ToBase64String($v) }
    if ($v -is [System.IO.MemoryStream]) { return [Convert]::ToBase64String($v.ToArray()) }
    if ($v -is [string]) { return [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes($v)) }
    return $null
}
$txt = if ($null -ne $do -and $do.GetDataPresent([System.Windows.Forms.DataFormats]::UnicodeText)) { [System.Windows.Forms.Clipboard]::GetText([System.Windows.Forms.TextDataFormat]::UnicodeText) } else { $null };
@{
    fragmentB64 = ReadBytes('JSeshFragment');
    rtfB64 = ReadBytes('Rich Text Format');
    pdfB64 = ReadBytes('Portable Document Format');
    text = $txt;
} | ConvertTo-Json -Compress
"#;
        let out = hidden_powershell()
            .args(["-STA", "-NoProfile", "-Command", ps])
            .output()
            .map_err(|e| format!("PowerShell clipboard read failed: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "Clipboard read failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        let payload: ClipboardReadPayload = serde_json::from_slice(&out.stdout)
            .map_err(|e| format!("Invalid clipboard JSON: {e}"))?;
        return Ok(payload);
    }

    #[allow(unreachable_code)]
    Ok(ClipboardReadPayload::default())
}

pub(crate) fn write_formatted_bytes_to_clipboard(kind: &str, bytes: &[u8]) -> Result<(), String> {
    let mut bundle = ClipboardBundle::default();
    match kind {
        "pdf" => bundle.pdf = Some(bytes.to_vec()),
        "rtf" => bundle.rtf = Some(bytes.to_vec()),
        "png" => bundle.png = Some(bytes.to_vec()),
        _ => return Err(format!("Unsupported clipboard type: {kind}")),
    }
    write_clipboard_bundle_to_os(&bundle)
}

#[tauri::command]
pub(crate) fn editor_copy_to_clipboard_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<GlyphProviderState>,
    editor_mgr: tauri::State<EditorManagerState>,
    request: EditorClipboardCopyRequest,
) -> Result<EditorClipboardCopyResponse, String> {
    let is_cut = request.cut.unwrap_or(false);
    let data_path = default_glyph_data_dir(Some(&app));
    let (
        user_path,
        font_prefs,
        justified,
        rtl,
        philology_is_sign,
        header_props,
        items,
        has_selection,
    ) = {
        let guard = editor_mgr
            .0
            .lock()
            .map_err(|e| format!("Editor lock error: {e}"))?;
        let Some(win) = guard.get(window.label()) else {
            return Ok(EditorClipboardCopyResponse {
                copied: false,
                formats: Vec::new(),
                message: "Nothing to copy".to_string(),
                header: String::new(),
                snapshot: None,
            });
        };
        let selected = win.session.selected_items();
        let has_sel = !selected.is_empty();
        let items = if has_sel {
            selected
        } else if is_cut {
            Vec::new()
        } else {
            win.session.text().top_items.clone()
        };
        (
            request
                .user_dir
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .or_else(|| win.user_glyph_dir.clone()),
            request
                .font_preferences
                .clone()
                .or_else(|| win.font_preferences.clone()),
            Some(request.justified.unwrap_or(win.justified)),
            win.session.is_right_to_left(),
            win.philology_is_sign,
            win.header_properties.clone(),
            items,
            has_sel,
        )
    };

    if items.is_empty() {
        return Ok(EditorClipboardCopyResponse {
            copied: false,
            formats: Vec::new(),
            message: if is_cut {
                "Nothing selected to cut".to_string()
            } else {
                "Nothing to copy".to_string()
            },
            header: crate::editor_commands::header_string_from_properties(&header_props),
            snapshot: None,
        });
    }

    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path.clone(), user_path)?
    };

    let prefs = request.clipboard_prefs.unwrap_or(ClipboardCopyPrefs {
        rtf: true,
        pdf: false,
        image: false,
        text: true,
        text_format: "mdc".to_string(),
        unicode_approximations: false,
    });
    let bundle = build_clipboard_bundle(
        &*provider,
        &items,
        philology_is_sign,
        &header_props,
        font_prefs,
        justified,
        request.cadrat_height,
        rtl,
        request.rtf_mode.as_deref(),
        request.rtf_respect_text_layout.unwrap_or(true),
        request.format.as_deref(),
        &prefs,
    )?;

    if bundle.formats.is_empty() {
        return Ok(EditorClipboardCopyResponse {
            copied: false,
            formats: Vec::new(),
            message: "No clipboard formats enabled in Preferences".to_string(),
            header: crate::editor_commands::header_string_from_properties(&header_props),
            snapshot: None,
        });
    }

    write_clipboard_bundle_to_os(&bundle)?;

    if is_cut && has_selection {
        let mut guard = editor_mgr
            .0
            .lock()
            .map_err(|e| format!("Editor lock error: {e}"))?;
        if let Some(win_state) = guard.get_mut(window.label()) {
            win_state.insertion_session = None;
            let ch = win_state.session.delete();
            crate::editor_commands::sync_header_sign_id_property(win_state);
            crate::editor_commands::sync_editor_menus(&app, win_state);
            let layout = ch.map(|c| c.layout).unwrap_or(false);
            let header =
                crate::editor_commands::header_string_from_properties(&win_state.header_properties);
            let snapshot = crate::editor_commands::build_editor_snapshot(
                win_state,
                layout,
                &state.0,
                data_path,
            )?;
            return Ok(EditorClipboardCopyResponse {
                copied: true,
                formats: bundle.formats,
                message: "Cut selection".to_string(),
                header,
                snapshot: Some(snapshot),
            });
        }
    }

    let message = match request.format.as_deref() {
        Some("pdf") => "Copied PDF to clipboard".to_string(),
        Some("rtf") => "Copied RTF to clipboard".to_string(),
        Some("png") => "Copied PNG image".to_string(),
        Some("svg") => "Copied SVG".to_string(),
        Some("mdc") => "Copied MdC".to_string(),
        Some("unicode") => "Copied Plain Unicode".to_string(),
        Some("unicode17") => "Copied Unicode V17".to_string(),
        _ => "Copied to clipboard".to_string(),
    };
    Ok(EditorClipboardCopyResponse {
        copied: true,
        formats: bundle.formats,
        message,
        header: crate::editor_commands::header_string_from_properties(&header_props),
        snapshot: None,
    })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn copy_formatted_to_clipboard_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<GlyphProviderState>,
    editor_mgr: tauri::State<EditorManagerState>,
    format: String,
    mdc: String,
    selection_mdc: Option<String>,
    cadrat_height: Option<f64>,
    user_dir: Option<String>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    justified: Option<bool>,
    rtf_mode: Option<String>,
    rtf_respect_text_layout: Option<bool>,
) -> Result<(), String> {
    let data_path = default_glyph_data_dir(Some(&app));
    let user_path = resolve_user_glyph_dir(user_dir, &editor_mgr, window.label());
    let font_prefs = resolve_font_preferences(font_preferences, &editor_mgr, window.label());
    let justified_opt = Some(resolve_justified(justified, &editor_mgr, window.label()));
    let (phil_sign, dialect) =
        resolve_philology_and_dialect(None, None, &editor_mgr, window.label());
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, user_path)?
    };
    let effective_mdc = match selection_mdc.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(sel) => {
            let (props, _) = jsesh_rust::parse_jsesh_header(&mdc);
            if props.is_empty() {
                sel.to_string()
            } else {
                format!("{}{}", jsesh_rust::write_jsesh_header(&props), sel)
            }
        }
        None => mdc,
    };
    let (kind, bytes) = render_clipboard_bytes_with_dialect(
        &*provider,
        &format,
        &effective_mdc,
        cadrat_height,
        font_prefs,
        justified_opt,
        rtf_mode,
        rtf_respect_text_layout,
        phil_sign,
        dialect,
    )?;
    write_formatted_bytes_to_clipboard(kind, &bytes)
}
