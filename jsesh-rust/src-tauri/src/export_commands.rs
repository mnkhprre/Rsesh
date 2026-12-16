use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use jsesh_rust::GlyphProvider;

use crate::state::{
    default_glyph_data_dir, normalize_optional_dir, resolve_font_preferences, resolve_justified,
    resolve_user_glyph_dir, EditorManagerState, GlyphProviderState, NEXT_WINDOW_ID,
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
) -> Result<String, String> {
    let data_path =
        normalize_optional_dir(data_dir).unwrap_or_else(|| default_glyph_data_dir(Some(&app)));
    let user_path = resolve_user_glyph_dir(user_dir, &editor_mgr, window.label());
    let font_prefs = resolve_font_preferences(font_preferences, &editor_mgr, window.label());
    let justified_opt = Some(resolve_justified(justified, &editor_mgr, window.label()));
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
        ..jsesh_rust::RenderOptions::default()
    };
    jsesh_rust::render_mdc_to_svg(&mdc, &options)
}

pub(crate) fn render_mdc_batch_to_svg_helper(
    provider: &dyn GlyphProvider,
    header_properties: &[(String, String)],
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    mdcs: &[String],
    cadrat_height: Option<f64>,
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
            ..jsesh_rust::RenderOptions::default()
        };
        if let Ok(svg) = jsesh_rust::render_mdc_to_svg(mdc, &opts) {
            out.insert(mdc.clone(), svg);
        }
    }
    out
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
    let (user_path, font_prefs, header_props) = {
        let guard = editor_mgr
            .0
            .lock()
            .map_err(|e| format!("Editor lock error: {e}"))?;
        let win = guard.get(window.label());
        (
            win.and_then(|w| w.user_glyph_dir.clone()),
            win.and_then(|w| w.font_preferences.clone()),
            win.map(|w| w.header_properties.clone()).unwrap_or_default(),
        )
    };
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, user_path)?
    };
    Ok(render_mdc_batch_to_svg_helper(
        &*provider,
        &header_props,
        font_prefs,
        &mdcs,
        cadrat_height,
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

pub(crate) fn export_to_png_base64_helper(
    glyphs: &dyn GlyphProvider,
    mdc: &str,
    scale: Option<f64>,
    cadrat_height: Option<f64>,
    background: Option<String>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    justified: Option<bool>,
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
        ..jsesh_rust::PngExportOptions::default()
    };
    jsesh_rust::export_to_png_base64_with_glyphs(mdc, &options, Some(glyphs))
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
) -> Result<String, String> {
    let data_path =
        normalize_optional_dir(data_dir).unwrap_or_else(|| default_glyph_data_dir(Some(&app)));
    let user_path = resolve_user_glyph_dir(user_dir, &editor_mgr, window.label());
    let font_prefs = resolve_font_preferences(font_preferences, &editor_mgr, window.label());
    let justified_opt = Some(resolve_justified(justified, &editor_mgr, window.label()));
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, user_path)?
    };
    export_to_png_base64_helper(
        &*provider,
        &mdc,
        scale,
        cadrat_height,
        background,
        font_prefs,
        justified_opt,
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
) -> Result<(), String> {
    let fmt = match format.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(f) => Some(f.parse::<jsesh_rust::ExportFormat>()?),
        None => None,
    };
    let mut options = jsesh_rust::ExportOptions::default();
    if let Some(s) = scale {
        options.svg.scale = Some(s);
        options.png.scale = s;
        options.pdf.scale = s;
        options.eps.scale = s;
    }
    if let Some(h) = cadrat_height {
        options.svg.cadrat_height = Some(h);
        options.png.cadrat_height = Some(h);
        options.pdf.cadrat_height = Some(h);
        options.eps.cadrat_height = Some(h);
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
        options.rtf.font_preferences = Some(fp);
    }
    if let Some(j) = justified {
        options.svg.justified = Some(j);
        options.png.justified = Some(j);
        options.pdf.justified = Some(j);
        options.eps.justified = Some(j);
        options.rtf.justified = Some(j);
    }
    jsesh_rust::export_to_file_with_glyphs(mdc, path, fmt, &options, Some(glyphs))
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
) -> Result<(), String> {
    let data_path =
        normalize_optional_dir(data_dir).unwrap_or_else(|| default_glyph_data_dir(Some(&app)));
    let user_path = resolve_user_glyph_dir(user_dir, &editor_mgr, window.label());
    let font_prefs = resolve_font_preferences(font_preferences, &editor_mgr, window.label());
    let justified_opt = Some(resolve_justified(justified, &editor_mgr, window.label()));
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, user_path)?
    };
    export_document_file_helper(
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

pub(crate) fn quick_pdf_export_helper(
    glyphs: &dyn GlyphProvider,
    folder: &Path,
    mdc: &str,
    cadrat_height: Option<f64>,
    font_preferences: Option<jsesh_rust::render::style::FontPreferences>,
    justified: Option<bool>,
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
    jsesh_rust::export_to_file_with_glyphs(
        mdc,
        &target,
        Some(jsesh_rust::ExportFormat::Pdf),
        &options,
        Some(glyphs),
    )?;
    Ok(target.to_string_lossy().to_string())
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
) -> Result<String, String> {
    let trimmed_folder = folder.trim();
    if trimmed_folder.is_empty() {
        return Err("Quick PDF export folder is not configured".to_string());
    }
    let data_path = default_glyph_data_dir(Some(&app));
    let user_path = resolve_user_glyph_dir(user_dir, &editor_mgr, window.label());
    let font_prefs = resolve_font_preferences(font_preferences, &editor_mgr, window.label());
    let justified_opt = Some(resolve_justified(justified, &editor_mgr, window.label()));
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
    quick_pdf_export_helper(
        &*provider,
        Path::new(trimmed_folder),
        &effective_mdc,
        cadrat_height,
        font_prefs,
        justified_opt,
    )
}

#[allow(clippy::too_many_arguments)]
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
            let bytes = jsesh_rust::export_to_pdf_with_glyphs(mdc, &opts, Some(provider))?;
            Ok(("pdf", bytes))
        }
        "rtf" => {
            let mut opts = jsesh_rust::RtfExportOptions::default();
            opts.cadrat_height = h;
            opts.font_preferences = font_preferences;
            opts.justified = justified;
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

pub(crate) fn write_formatted_bytes_to_clipboard(kind: &str, bytes: &[u8]) -> Result<(), String> {
    if cfg!(target_os = "macos") {
        let uti = match kind {
            "pdf" => "com.adobe.pdf",
            "rtf" => "public.rtf",
            _ => return Err(format!("Unsupported clipboard type: {kind}")),
        };
        let ext = if kind == "pdf" { "pdf" } else { "rtf" };
        let tmp = std::env::temp_dir().join(format!(
            "jsesh-clip-{}-{}.{}",
            std::process::id(),
            NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed),
            ext
        ));
        std::fs::write(&tmp, bytes).map_err(|e| format!("Failed writing clipboard temp: {e}"))?;
        let script = r#"
ObjC.import('AppKit');
ObjC.import('Foundation');
function run(argv) {
    var data = $.NSData.dataWithContentsOfFile(argv[0]);
    if (!data) { throw new Error('Could not read temp data'); }
    var pb = $.NSPasteboard.generalPasteboard;
    pb.clearContents;
    var ok = pb.setDataForType(data, argv[1]);
    if (!ok) { throw new Error('Pasteboard setDataForType failed'); }
}
"#;
        let output = std::process::Command::new("/usr/bin/osascript")
            .arg("-l")
            .arg("JavaScript")
            .arg("-e")
            .arg(script)
            .arg(tmp.to_string_lossy().as_ref())
            .arg(uti)
            .output();
        let _ = std::fs::remove_file(&tmp);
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
        let mime = if kind == "pdf" {
            "application/pdf"
        } else {
            "text/rtf"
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
        let format_name = if kind == "pdf" {
            "Portable Document Format"
        } else {
            "Rich Text Format"
        };
        let ext = if kind == "pdf" { "pdf" } else { "rtf" };
        let tmp = std::env::temp_dir().join(format!(
            "jsesh-clip-{}-{}.{}",
            std::process::id(),
            NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed),
            ext
        ));
        std::fs::write(&tmp, bytes).map_err(|e| format!("Failed writing clipboard temp: {e}"))?;
        let ps = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $b = [System.IO.File]::ReadAllBytes('{}'); $ms = New-Object System.IO.MemoryStream(,$b); [System.Windows.Forms.Clipboard]::SetData('{}', $ms)",
            tmp.to_string_lossy().replace('\'', "''"),
            format_name
        );
        let out = std::process::Command::new("powershell")
            .args(["-STA", "-NoProfile", "-Command", &ps])
            .output();
        let _ = std::fs::remove_file(&tmp);
        let out = out.map_err(|e| format!("PowerShell clipboard failed: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "Clipboard write failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        // pbcopy only accepts plain text. Use JXA's AppKit bridge so the
        // pasteboard receives the actual RTF/PDF UTI and not a file path.
        let encoded = jsesh_rust::base64::encode(bytes);
        let uti = if kind == "pdf" { "com.adobe.pdf" } else { "public.rtf" };
        let script = r#"
ObjC.import('AppKit');
const args = $.NSProcessInfo.processInfo.arguments;
const payload = args.objectAtIndex(args.count - 2);
const uti = args.objectAtIndex(args.count - 1);
const data = $.NSData.alloc.initWithBase64EncodedStringOptions($(payload), 0);
if (!data) throw new Error('Unable to decode clipboard payload');
const pasteboard = $.NSPasteboard.generalPasteboard;
pasteboard.clearContents;
if (!pasteboard.setDataForType(data, $(uti))) throw new Error('Unable to write the macOS pasteboard');
"#;
        let output = std::process::Command::new("osascript")
            .args(["-l", "JavaScript", "-e", script, "--", &encoded, uti])
            .output()
            .map_err(|e| format!("macOS pasteboard failed: {e}"))?;
        if output.status.success() {
            return Ok(());
        }
        return Err(format!(
            "macOS pasteboard failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    #[allow(unreachable_code)]
    Err(format!("Formatted clipboard ({kind}) unsupported on this OS"))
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
    let (kind, bytes) = render_clipboard_bytes(
        &*provider,
        &format,
        &effective_mdc,
        cadrat_height,
        font_prefs,
        justified_opt,
        rtf_mode,
        rtf_respect_text_layout,
    )?;
    write_formatted_bytes_to_clipboard(kind, &bytes)
}
