//! Pure-Rust multi-format export pipeline (`SVG`, `PNG`, `PDF`, `RTF`, `Unicode`).

use std::collections::HashMap;
use std::path::Path;
use std::str::FromStr;
use std::sync::{Arc, OnceLock, RwLock};

use crate::base64;
use crate::document_preferences::document_preferences_from_map;
use crate::embedded_signs::embedded_signs_from_map;
use crate::glyphs::GlyphProvider;
use crate::io::{parse_jsesh_header, write_jsesh_header};
use crate::mdcreader::{parse_mdc_structural_with_options, MdcDialect};
use crate::model::{
    HieroglyphicText, RunningAnnotationKind, TextDirection, TextOrientation, TopItem,
    TopItemState, Zone,
};
use crate::render::cartouches::draw_cartouche_geometry;
use crate::render::glyph_drawer::{
    is_special_symbol, EmbeddedGlyphOverlay, HieroglyphDrawer,
};
use crate::render::layout::zone_style;
use crate::render::path::{
    concatenate, path_bounds, rotation, scaling, transform_path, translation, Matrix, PathSegment,
    IDENTITY,
};
use crate::render::sign_annotations::SvgSignAnnotationOptions;
use crate::render::style::{
    apply_document_preferences, apply_font_preferences, philology_width, shading_code,
    symbol_codes, FontDescription, FontPreferences, JSeshStyle, PageTextPosition, ShadingMode,
    NO_PAGE,
};
use crate::render::svg::SignAnnotations;
use crate::render::symbols::special_symbol_strokes;
use crate::render::text::{
    alphabetic_chars_from_mdc, display_string, is_run_right_to_left, layout_page_decorations,
    InstalledTextMeasurer, TextMeasurer,
};
use crate::render::view::{MDCView, Rect, ViewModel};
use crate::render::{default_glyph_provider, lay_out_model, LaidOutText, RenderOptions};
use crate::unicode::{MdCToUnicodeConverter, MdCToUnicodeOptions};
use crate::writer::{to_mdc, to_mdc_top_item};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Svg,
    Png,
    Pdf,
    Eps,
    Rtf,
    Html,
    Unicode,
    /// Enhanced Metafile, as JSesh 7.11's "Export as EMF".
    Emf,
    /// Placeable Windows Metafile, as JSesh 7.11's "Export as WMF".
    Wmf,
    /// Macintosh PICT 2, as JSesh 7.11's "Export as MacPict".
    MacPict,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Png => "png",
            Self::Pdf => "pdf",
            Self::Eps => "eps",
            Self::Rtf => "rtf",
            Self::Html => "html",
            Self::Unicode => "txt",
            Self::Emf => "emf",
            Self::Wmf => "wmf",
            Self::MacPict => "pct",
        }
    }

    pub fn mime_type(self) -> &'static str {
        match self {
            Self::Svg => "image/svg+xml",
            Self::Png => "image/png",
            Self::Pdf => "application/pdf",
            Self::Eps => "application/postscript",
            Self::Rtf => "application/rtf",
            Self::Html => "text/html; charset=utf-8",
            Self::Unicode => "text/plain; charset=utf-8",
            Self::Emf => "image/emf",
            Self::Wmf => "image/wmf",
            Self::MacPict => "image/x-pict",
        }
    }

    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.trim().trim_start_matches('.').to_ascii_lowercase().as_str() {
            "svg" => Some(Self::Svg),
            "png" => Some(Self::Png),
            "pdf" => Some(Self::Pdf),
            "eps" => Some(Self::Eps),
            "rtf" => Some(Self::Rtf),
            "html" | "htm" => Some(Self::Html),
            "txt" | "unicode" | "utf8" => Some(Self::Unicode),
            "emf" => Some(Self::Emf),
            "wmf" => Some(Self::Wmf),
            "pct" | "pict" | "macpict" => Some(Self::MacPict),
            _ => None,
        }
    }
}

impl FromStr for ExportFormat {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_extension(s).ok_or_else(|| format!("Unsupported export format: {s}"))
    }
}

#[derive(Debug, Clone)]
pub struct SvgExportOptions {
    pub scale: Option<f64>,
    pub cadrat_height: Option<f64>,
    pub title: Option<String>,
    pub id_prefix: Option<String>,
    pub background: bool,
    pub show_kerning_marks: bool,
    pub show_tabs: bool,
    pub show_line_breaks: bool,
    pub show_zone_limits: bool,
    pub show_page_limits: bool,
    pub include_mdc: bool,
    pub mdc_metadata: Option<String>,
    pub annotate_signs: bool,
    pub sign_annotations: Option<SvgSignAnnotationOptions>,
    pub style: Option<JSeshStyle>,
    pub font_preferences: Option<FontPreferences>,
    pub justified: Option<bool>,
    pub philology_is_sign: bool,
    pub dialect: MdcDialect,
}

impl Default for SvgExportOptions {
    fn default() -> Self {
        Self {
            scale: None,
            cadrat_height: None,
            title: None,
            id_prefix: None,
            background: false,
            show_kerning_marks: false,
            show_tabs: false,
            show_line_breaks: false,
            show_zone_limits: false,
            show_page_limits: false,
            include_mdc: true,
            mdc_metadata: None,
            annotate_signs: false,
            sign_annotations: None,
            style: None,
            font_preferences: None,
            justified: None,
            philology_is_sign: true,
            dialect: MdcDialect::Other,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PngExportOptions {
    pub scale: f64,
    pub cadrat_height: Option<f64>,
    pub background: Option<String>,
    pub padding: f64,
    pub style: Option<JSeshStyle>,
    pub font_preferences: Option<FontPreferences>,
    pub justified: Option<bool>,
    /// Safety cap on the image width in pixels, as
    /// `jsesh.render.draw.MDCDrawingFacade.setMaxSize`. The picture is cropped
    /// when it is wider.
    pub max_width: Option<usize>,
    /// Safety cap on the image height in pixels; see [`PngExportOptions::max_width`].
    pub max_height: Option<usize>,
    pub philology_is_sign: bool,
    pub dialect: MdcDialect,
}

impl Default for PngExportOptions {
    fn default() -> Self {
        Self {
            scale: 2.0,
            cadrat_height: None,
            background: Some("#ffffff".to_string()),
            padding: 2.0,
            style: None,
            font_preferences: None,
            justified: None,
            max_width: None,
            max_height: None,
            philology_is_sign: true,
            dialect: MdcDialect::Other,
        }
    }
}

/// Standard PDF page formats used when the document does not define paginated geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfPageSize {
    A3,
    A4,
    A5,
    Letter,
    Legal,
}

impl PdfPageSize {
    fn dimensions(self) -> (f64, f64) {
        match self {
            Self::A3 => (841.89, 1190.55),
            Self::A4 => (595.28, 841.89),
            Self::A5 => (419.53, 595.28),
            Self::Letter => (612.0, 792.0),
            Self::Legal => (612.0, 1008.0),
        }
    }
}

impl FromStr for PdfPageSize {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_uppercase().as_str() {
            "A3" => Ok(Self::A3),
            "A4" => Ok(Self::A4),
            "A5" => Ok(Self::A5),
            "LETTER" => Ok(Self::Letter),
            "LEGAL" => Ok(Self::Legal),
            _ => Err(format!("Unsupported PDF page size: {value}")),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PdfExportOptions {
    pub scale: f64,
    pub cadrat_height: Option<f64>,
    pub paginated: bool,
    /// Standard page format; ignored when the document itself is paginated.
    pub page_size: PdfPageSize,
    /// Add alternating footer page numbers to generated PDF pages.
    pub show_page_numbers: bool,
    /// Force a single page sized to the rendered content and suppress page decorations.
    pub encapsulated: bool,
    pub title: Option<String>,
    pub author: Option<String>,
    pub keywords: Option<String>,
    pub background: bool,
    pub padding: f64,
    pub style: Option<JSeshStyle>,
    pub font_preferences: Option<FontPreferences>,
    pub justified: Option<bool>,
    /// Embed original MdC source in the PDF `/Subject` metadata (`Content-type: application/jsesh2007\n\n...`).
    pub embed_mdc: bool,
    /// Optional explicit MdC override for `/Subject` metadata (falls back to input MdC when `None`).
    pub mdc_source: Option<String>,
    pub philology_is_sign: bool,
    pub dialect: MdcDialect,
}

impl Default for PdfExportOptions {
    fn default() -> Self {
        Self {
            scale: 1.0,
            cadrat_height: None,
            paginated: false,
            page_size: PdfPageSize::A4,
            show_page_numbers: true,
            encapsulated: false,
            title: None,
            author: None,
            keywords: None,
            background: false,
            padding: 2.0,
            style: None,
            font_preferences: None,
            justified: None,
            embed_mdc: true,
            mdc_source: None,
            philology_is_sign: true,
            dialect: MdcDialect::Other,
        }
    }
}

#[derive(Debug, Clone)]
pub struct EpsExportOptions {
    pub scale: f64,
    pub cadrat_height: Option<f64>,
    pub title: Option<String>,
    pub background: bool,
    pub padding: f64,
    pub style: Option<JSeshStyle>,
    pub font_preferences: Option<FontPreferences>,
    pub justified: Option<bool>,
    pub philology_is_sign: bool,
    pub dialect: MdcDialect,
}

impl Default for EpsExportOptions {
    fn default() -> Self {
        Self {
            scale: 1.0,
            cadrat_height: None,
            title: None,
            background: false,
            padding: 2.0,
            style: None,
            font_preferences: None,
            justified: None,
            philology_is_sign: true,
            dialect: MdcDialect::Other,
        }
    }
}

/// Options of the EMF, WMF and Mac PICT exports. As in JSesh 7.11, the
/// picture is the text at `scale` (or with quadrats `cadrat_height` points
/// high), on a white background, with no margin.
#[derive(Debug, Clone)]
pub struct MetafileExportOptions {
    pub scale: f64,
    pub cadrat_height: Option<f64>,
    pub style: Option<JSeshStyle>,
    pub font_preferences: Option<FontPreferences>,
    pub justified: Option<bool>,
    pub philology_is_sign: bool,
    pub dialect: MdcDialect,
}

impl Default for MetafileExportOptions {
    fn default() -> Self {
        Self {
            scale: 1.0,
            cadrat_height: None,
            style: None,
            font_preferences: None,
            justified: None,
            philology_is_sign: true,
            dialect: MdcDialect::Other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtfExportMode {
    OneLargePicture,
    GroupedCadrats,
    PicturePerCadrat,
}

#[derive(Debug, Clone)]
pub struct RtfExportOptions {
    pub mode: RtfExportMode,
    pub respect_text_layout: bool,
    pub cadrat_height: f64,
    pub png_scale: f64,
    pub style: Option<JSeshStyle>,
    pub font_preferences: Option<FontPreferences>,
    pub justified: Option<bool>,
    pub philology_is_sign: bool,
    pub dialect: MdcDialect,
}

impl Default for RtfExportOptions {
    fn default() -> Self {
        Self {
            mode: RtfExportMode::OneLargePicture,
            respect_text_layout: true,
            cadrat_height: 18.0,
            png_scale: 2.0,
            style: None,
            font_preferences: None,
            justified: None,
            philology_is_sign: true,
            dialect: MdcDialect::Other,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ExportOptions {
    pub svg: SvgExportOptions,
    pub png: PngExportOptions,
    pub pdf: PdfExportOptions,
    pub eps: EpsExportOptions,
    pub rtf: RtfExportOptions,
    pub metafile: MetafileExportOptions,
    pub unicode: MdCToUnicodeOptions,
}

// ============================================================
// Public Export Functions
// ============================================================

fn resolve_svg_sign_annotations(options: &SvgExportOptions) -> Option<SignAnnotations<'static>> {
    if let Some(opts) = &options.sign_annotations {
        if opts.is_empty() {
            None
        } else {
            Some(SignAnnotations::Options(opts.clone()))
        }
    } else if options.annotate_signs {
        Some(SignAnnotations::Options(SvgSignAnnotationOptions::code_only()))
    } else {
        None
    }
}

pub fn export_to_svg(mdc: &str, options: &SvgExportOptions) -> Result<String, String> {
    export_to_svg_with_glyphs(mdc, options, None)
}

pub fn export_to_svg_with_glyphs(
    mdc: &str,
    options: &SvgExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<String, String> {
    let mdc_metadata = if !options.include_mdc {
        None
    } else if options.mdc_metadata.is_some() {
        options.mdc_metadata.clone()
    } else if !mdc.is_empty() {
        Some(mdc.to_string())
    } else {
        None
    };
    let render_opts = RenderOptions {
        glyphs,
        style: options.style.clone(),
        font_preferences: options.font_preferences.clone(),
        justified: options.justified,
        scale: options.scale,
        cadrat_height: options.cadrat_height,
        title: options.title.clone(),
        id_prefix: options.id_prefix.clone(),
        background: options.background,
        show_kerning_marks: options.show_kerning_marks,
        show_tabs: options.show_tabs,
        show_line_breaks: options.show_line_breaks,
        show_zone_limits: options.show_zone_limits,
        show_page_limits: options.show_page_limits,
        mdc_metadata,
        sign_annotations: resolve_svg_sign_annotations(options),
        philology_is_sign: options.philology_is_sign,
        dialect: options.dialect,
        ..RenderOptions::default()
    };
    crate::render::render_mdc_to_svg(mdc, &render_opts)
}

pub fn export_model_to_svg(
    text: &HieroglyphicText,
    options: &SvgExportOptions,
) -> Result<String, String> {
    export_model_to_svg_with_glyphs(text, options, None)
}

pub fn export_model_to_svg_with_glyphs(
    text: &HieroglyphicText,
    options: &SvgExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<String, String> {
    let render_opts = RenderOptions {
        glyphs,
        style: options.style.clone(),
        font_preferences: options.font_preferences.clone(),
        justified: options.justified,
        scale: options.scale,
        cadrat_height: options.cadrat_height,
        title: options.title.clone(),
        id_prefix: options.id_prefix.clone(),
        background: options.background,
        show_kerning_marks: options.show_kerning_marks,
        show_tabs: options.show_tabs,
        show_line_breaks: options.show_line_breaks,
        show_zone_limits: options.show_zone_limits,
        show_page_limits: options.show_page_limits,
        mdc_metadata: if options.include_mdc {
            options.mdc_metadata.clone()
        } else {
            None
        },
        sign_annotations: resolve_svg_sign_annotations(options),
        ..RenderOptions::default()
    };
    crate::render::render_hieroglyphic_text_to_svg(text, &render_opts)
}

pub fn export_to_png(mdc: &str, options: &PngExportOptions) -> Result<Vec<u8>, String> {
    export_to_png_with_glyphs(mdc, options, None)
}

pub fn export_to_png_with_glyphs(
    mdc: &str,
    options: &PngExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<Vec<u8>, String> {
    let (properties, _) = parse_jsesh_header(mdc);
    let text = parse_mdc_structural_with_options(mdc, options.dialect, options.philology_is_sign)
        .map_err(|e| format!("{e:?}"))?;
    with_laid_out_text_with_glyphs_and_style(
        &text,
        &properties,
        options.style.as_ref(),
        options.font_preferences.as_ref(),
        glyphs,
        |style| {
            if let Some(j) = options.justified {
                style.options.justified = j;
            }
        },
        |laid_out| render_laid_out_to_png(laid_out, options),
    )
}

pub fn export_model_to_png(
    text: &HieroglyphicText,
    options: &PngExportOptions,
) -> Result<Vec<u8>, String> {
    export_model_to_png_with_glyphs(text, options, None)
}

pub fn export_model_to_png_with_glyphs(
    text: &HieroglyphicText,
    options: &PngExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<Vec<u8>, String> {
    with_laid_out_text_with_glyphs_and_style(
        text,
        &text.metadata.header_properties,
        options.style.as_ref(),
        options.font_preferences.as_ref(),
        glyphs,
        |style| {
            if let Some(j) = options.justified {
                style.options.justified = j;
            }
        },
        |laid_out| render_laid_out_to_png(laid_out, options),
    )
}

pub fn export_to_png_base64(mdc: &str, options: &PngExportOptions) -> Result<String, String> {
    export_to_png_base64_with_glyphs(mdc, options, None)
}

pub fn export_to_png_base64_with_glyphs(
    mdc: &str,
    options: &PngExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<String, String> {
    let bytes = export_to_png_with_glyphs(mdc, options, glyphs)?;
    Ok(base64::encode(&bytes))
}

pub fn export_to_pdf(mdc: &str, options: &PdfExportOptions) -> Result<Vec<u8>, String> {
    export_to_pdf_with_glyphs(mdc, options, None)
}

pub fn export_to_pdf_with_glyphs(
    mdc: &str,
    options: &PdfExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<Vec<u8>, String> {
    let (properties, _) = parse_jsesh_header(mdc);
    let text = parse_mdc_structural_with_options(mdc, options.dialect, options.philology_is_sign)
        .map_err(|e| format!("{e:?}"))?;
    with_laid_out_text_with_glyphs_and_style(
        &text,
        &properties,
        options.style.as_ref(),
        options.font_preferences.as_ref(),
        glyphs,
        |style| {
            if let Some(j) = options.justified {
                style.options.justified = j;
            }
            if options.encapsulated {
                style.geometry.page = NO_PAGE;
                style.options.paged = false;
            }
        },
        |laid_out| Ok(render_laid_out_to_pdf(laid_out, options, Some(mdc))),
    )
}

pub fn export_model_to_pdf(
    text: &HieroglyphicText,
    options: &PdfExportOptions,
) -> Result<Vec<u8>, String> {
    export_model_to_pdf_with_glyphs(text, options, None)
}

pub fn export_model_to_pdf_with_glyphs(
    text: &HieroglyphicText,
    options: &PdfExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<Vec<u8>, String> {
    let default_mdc = if options.embed_mdc && options.mdc_source.is_none() {
        let body = to_mdc(text);
        if text.metadata.header_properties.is_empty() {
            Some(body)
        } else {
            Some(format!(
                "{}{}",
                write_jsesh_header(&text.metadata.header_properties),
                body
            ))
        }
    } else {
        None
    };
    with_laid_out_text_with_glyphs_and_style(
        text,
        &text.metadata.header_properties,
        options.style.as_ref(),
        options.font_preferences.as_ref(),
        glyphs,
        |style| {
            if let Some(j) = options.justified {
                style.options.justified = j;
            }
            if options.encapsulated {
                style.geometry.page = NO_PAGE;
                style.options.paged = false;
            }
        },
        |laid_out| Ok(render_laid_out_to_pdf(laid_out, options, default_mdc.as_deref())),
    )
}

pub fn export_to_eps(mdc: &str, options: &EpsExportOptions) -> Result<String, String> {
    export_to_eps_with_glyphs(mdc, options, None)
}

pub fn export_to_eps_with_glyphs(
    mdc: &str,
    options: &EpsExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<String, String> {
    let (properties, _) = parse_jsesh_header(mdc);
    let text = parse_mdc_structural_with_options(mdc, options.dialect, options.philology_is_sign)
        .map_err(|e| format!("{e:?}"))?;
    with_laid_out_text_with_glyphs_and_style(
        &text,
        &properties,
        options.style.as_ref(),
        options.font_preferences.as_ref(),
        glyphs,
        |style| {
            if let Some(j) = options.justified {
                style.options.justified = j;
            }
        },
        |laid_out| Ok(render_laid_out_to_eps(laid_out, options)),
    )
}

pub fn export_model_to_eps(
    text: &HieroglyphicText,
    options: &EpsExportOptions,
) -> Result<String, String> {
    export_model_to_eps_with_glyphs(text, options, None)
}

pub fn export_model_to_eps_with_glyphs(
    text: &HieroglyphicText,
    options: &EpsExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<String, String> {
    with_laid_out_text_with_glyphs_and_style(
        text,
        &text.metadata.header_properties,
        options.style.as_ref(),
        options.font_preferences.as_ref(),
        glyphs,
        |style| {
            if let Some(j) = options.justified {
                style.options.justified = j;
            }
        },
        |laid_out| Ok(render_laid_out_to_eps(laid_out, options)),
    )
}

/// Exports a text as an EMF, WMF or Mac PICT picture (`format` must be one
/// of them).
pub fn export_to_metafile(
    mdc: &str,
    format: ExportFormat,
    options: &MetafileExportOptions,
) -> Result<Vec<u8>, String> {
    export_to_metafile_with_glyphs(mdc, format, options, None)
}

pub fn export_to_metafile_with_glyphs(
    mdc: &str,
    format: ExportFormat,
    options: &MetafileExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<Vec<u8>, String> {
    let text = parse_mdc_structural_with_options(mdc, options.dialect, options.philology_is_sign)
        .map_err(|e| format!("{e:?}"))?;
    export_model_to_metafile_with_glyphs(&text, format, options, glyphs)
}

pub fn export_model_to_metafile(
    text: &HieroglyphicText,
    format: ExportFormat,
    options: &MetafileExportOptions,
) -> Result<Vec<u8>, String> {
    export_model_to_metafile_with_glyphs(text, format, options, None)
}

pub fn export_model_to_metafile_with_glyphs(
    text: &HieroglyphicText,
    format: ExportFormat,
    options: &MetafileExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<Vec<u8>, String> {
    if !matches!(format, ExportFormat::Emf | ExportFormat::Wmf | ExportFormat::MacPict) {
        return Err(format!("{} is not a metafile format", format.extension()));
    }
    // `ExportData.getExportedMdC()`, which EMF keeps as its description.
    let comment = to_mdc(text);
    with_laid_out_text_with_glyphs_and_style(
        text,
        &text.metadata.header_properties,
        options.style.as_ref(),
        options.font_preferences.as_ref(),
        glyphs,
        |style| {
            if let Some(j) = options.justified {
                style.options.justified = j;
            }
        },
        |laid_out| Ok(render_laid_out_to_metafile(laid_out, format, options, &comment, None)),
    )
}

/// As [export_model_to_metafile_with_glyphs], and the drawing calls made, as
/// [crate::metafile::Recorder] writes them down. For comparing with JSesh.
#[doc(hidden)]
pub fn trace_model_to_metafile(
    text: &HieroglyphicText,
    format: ExportFormat,
    options: &MetafileExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<(Vec<u8>, String), String> {
    let comment = to_mdc(text);
    let log = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let bytes = with_laid_out_text_with_glyphs_and_style(
        text,
        &text.metadata.header_properties,
        options.style.as_ref(),
        options.font_preferences.as_ref(),
        glyphs,
        |style| {
            if let Some(j) = options.justified {
                style.options.justified = j;
            }
        },
        |laid_out| {
            Ok(render_laid_out_to_metafile(
                laid_out,
                format,
                options,
                &comment,
                Some(log.clone()),
            ))
        },
    )?;
    let log = log.borrow().clone();
    Ok((bytes, log))
}

pub fn export_to_rtf(mdc: &str, options: &RtfExportOptions) -> Result<String, String> {
    export_to_rtf_with_glyphs(mdc, options, None)
}

pub fn export_to_rtf_with_glyphs(
    mdc: &str,
    options: &RtfExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<String, String> {
    let text = parse_mdc_structural_with_options(mdc, options.dialect, options.philology_is_sign)
        .map_err(|e| format!("{e:?}"))?;
    export_model_to_rtf_with_glyphs(&text, options, glyphs)
}

pub fn export_model_to_rtf(
    text: &HieroglyphicText,
    options: &RtfExportOptions,
) -> Result<String, String> {
    export_model_to_rtf_with_glyphs(text, options, None)
}

pub fn export_model_to_rtf_with_glyphs(
    text: &HieroglyphicText,
    options: &RtfExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<String, String> {
    render_model_to_rtf(text, options, glyphs)
}

pub fn export_to_html(mdc: &str, options: &SvgExportOptions) -> Result<String, String> {
    export_to_html_with_glyphs(mdc, options, None)
}

pub fn export_to_html_with_glyphs(
    mdc: &str,
    options: &SvgExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<String, String> {
    let svg = export_to_svg_with_glyphs(mdc, options, glyphs)?;
    let title = options
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("JSesh Export");
    let escaped_title = title
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    Ok(format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>{escaped_title}</title>\n<style>body{{margin:24px;font-family:system-ui,sans-serif;background:#fff;color:#111;}}svg{{max-width:100%;height:auto;}}</style>\n</head>\n<body>\n{svg}\n</body>\n</html>\n"
    ))
}

pub fn export_mdc(
    mdc: &str,
    format: ExportFormat,
    options: &ExportOptions,
) -> Result<Vec<u8>, String> {
    export_mdc_with_glyphs(mdc, format, options, None)
}

pub fn export_mdc_with_glyphs(
    mdc: &str,
    format: ExportFormat,
    options: &ExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<Vec<u8>, String> {
    match format {
        ExportFormat::Svg => {
            export_to_svg_with_glyphs(mdc, &options.svg, glyphs).map(|s| s.into_bytes())
        }
        ExportFormat::Png => export_to_png_with_glyphs(mdc, &options.png, glyphs),
        ExportFormat::Pdf => export_to_pdf_with_glyphs(mdc, &options.pdf, glyphs),
        ExportFormat::Eps => {
            export_to_eps_with_glyphs(mdc, &options.eps, glyphs).map(|s| s.into_bytes())
        }
        ExportFormat::Rtf => {
            export_to_rtf_with_glyphs(mdc, &options.rtf, glyphs).map(|s| s.into_bytes())
        }
        ExportFormat::Html => {
            export_to_html_with_glyphs(mdc, &options.svg, glyphs).map(|s| s.into_bytes())
        }
        ExportFormat::Emf | ExportFormat::Wmf | ExportFormat::MacPict => {
            export_to_metafile_with_glyphs(mdc, format, &options.metafile, glyphs)
        }
        ExportFormat::Unicode => MdCToUnicodeConverter::with_options(options.unicode)
            .convert_mdc_to_unicode(mdc)
            .map(|s| s.into_bytes())
            .map_err(|e| format!("{e:?}")),
    }
}

pub fn export_to_file(
    mdc: &str,
    path: &Path,
    format: Option<ExportFormat>,
    options: &ExportOptions,
) -> Result<(), String> {
    export_to_file_with_glyphs(mdc, path, format, options, None)
}

pub fn export_to_file_with_glyphs(
    mdc: &str,
    path: &Path,
    format: Option<ExportFormat>,
    options: &ExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<(), String> {
    let fmt = match format {
        Some(f) => f,
        None => path
            .extension()
            .and_then(|e| e.to_str())
            .and_then(ExportFormat::from_extension)
            .ok_or_else(|| {
                format!(
                    "Cannot infer export format from path: {}",
                    path.to_string_lossy()
                )
            })?,
    };
    let bytes = export_mdc_with_glyphs(mdc, fmt, options, glyphs)?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Unable to create parent directory: {e}"))?;
        }
    }
    std::fs::write(path, bytes).map_err(|e| format!("Unable to write export file: {e}"))
}

#[allow(dead_code)]
fn with_laid_out_text<F, R>(
    text: &HieroglyphicText,
    properties: &[(String, String)],
    custom_style: Option<&JSeshStyle>,
    f: F,
) -> Result<R, String>
where
    F: FnOnce(&LaidOutText<'_>) -> Result<R, String>,
{
    with_laid_out_text_with_glyphs(text, properties, custom_style, None, None, f)
}

fn with_laid_out_text_with_glyphs<F, R>(
    text: &HieroglyphicText,
    properties: &[(String, String)],
    custom_style: Option<&JSeshStyle>,
    font_preferences: Option<&FontPreferences>,
    glyphs: Option<&dyn GlyphProvider>,
    f: F,
) -> Result<R, String>
where
    F: FnOnce(&LaidOutText<'_>) -> Result<R, String>,
{
    with_laid_out_text_with_glyphs_and_style(
        text,
        properties,
        custom_style,
        font_preferences,
        glyphs,
        |_| {},
        f,
    )
}

fn with_laid_out_text_with_glyphs_and_style<F, R, U>(
    text: &HieroglyphicText,
    properties: &[(String, String)],
    custom_style: Option<&JSeshStyle>,
    font_preferences: Option<&FontPreferences>,
    glyphs: Option<&dyn GlyphProvider>,
    update_style: U,
    f: F,
) -> Result<R, String>
where
    F: FnOnce(&LaidOutText<'_>) -> Result<R, String>,
    U: FnOnce(&mut JSeshStyle),
{
    let base_glyphs: &dyn GlyphProvider = glyphs.unwrap_or_else(|| default_glyph_provider());
    let embedded = embedded_signs_from_map(properties);
    let embedded_opt = (!embedded.signs.is_empty()).then_some(&embedded);
    let overlay = EmbeddedGlyphOverlay::new(base_glyphs, embedded_opt);
    let base_style = JSeshStyle::default();
    let mut style = if properties.is_empty() {
        base_style
    } else {
        let prefs = document_preferences_from_map(properties);
        apply_document_preferences(&prefs, &base_style)
    };
    if let Some(custom) = custom_style {
        style = custom.clone();
    }
    if let Some(fp) = font_preferences {
        apply_font_preferences(fp, &mut style);
    }
    update_style(&mut style);
    let measurer = InstalledTextMeasurer;
    let laid_out = lay_out_model(text, style, &overlay, &measurer)?;
    f(&laid_out)
}

// ============================================================
// Color Parsing & Shared Vector Scene Walker
// ============================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rgba {
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}

impl Rgba {
    const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    const BLACK: Self = Self::new(0, 0, 0, 255);
    const TRANSPARENT: Self = Self::new(0, 0, 0, 0);

    fn parse(spec: &str) -> Self {
        let s = spec.trim();
        if let Some(hex) = s.strip_prefix('#') {
            if hex.len() == 6 {
                if let (Ok(r), Ok(g), Ok(b)) = (
                    u8::from_str_radix(&hex[0..2], 16),
                    u8::from_str_radix(&hex[2..4], 16),
                    u8::from_str_radix(&hex[4..6], 16),
                ) {
                    return Self::new(r, g, b, 255);
                }
            } else if hex.len() == 3 {
                let b_arr = hex.as_bytes();
                let nibble = |c: u8| -> Option<u8> {
                    let v = match c {
                        b'0'..=b'9' => c - b'0',
                        b'a'..=b'f' => c - b'a' + 10,
                        b'A'..=b'F' => c - b'A' + 10,
                        _ => return None,
                    };
                    Some(v * 17)
                };
                if let (Some(r), Some(g), Some(b)) =
                    (nibble(b_arr[0]), nibble(b_arr[1]), nibble(b_arr[2]))
                {
                    return Self::new(r, g, b, 255);
                }
            }
        }
        if let Some(inner) = s.strip_prefix("rgba(").and_then(|v| v.strip_suffix(')')) {
            let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
            if parts.len() == 4 {
                if let (Ok(r), Ok(g), Ok(b), Ok(a)) = (
                    parts[0].parse::<f64>(),
                    parts[1].parse::<f64>(),
                    parts[2].parse::<f64>(),
                    parts[3].parse::<f64>(),
                ) {
                    return Self::new(
                        r.clamp(0.0, 255.0).round() as u8,
                        g.clamp(0.0, 255.0).round() as u8,
                        b.clamp(0.0, 255.0).round() as u8,
                        (a.clamp(0.0, 1.0) * 255.0).round() as u8,
                    );
                }
            }
        }
        if let Some(inner) = s.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
            let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
            if parts.len() == 3 {
                if let (Ok(r), Ok(g), Ok(b)) = (
                    parts[0].parse::<f64>(),
                    parts[1].parse::<f64>(),
                    parts[2].parse::<f64>(),
                ) {
                    return Self::new(
                        r.clamp(0.0, 255.0).round() as u8,
                        g.clamp(0.0, 255.0).round() as u8,
                        b.clamp(0.0, 255.0).round() as u8,
                        255,
                    );
                }
            }
        }
        match s.to_ascii_lowercase().as_str() {
            "white" => Self::new(255, 255, 255, 255),
            "red" => Self::new(255, 0, 0, 255),
            "blue" => Self::new(0, 0, 255, 255),
            "green" => Self::new(0, 128, 0, 255),
            "gray" | "grey" => Self::new(128, 128, 128, 255),
            "none" | "transparent" => Self::TRANSPARENT,
            _ => Self::BLACK,
        }
    }
}

#[derive(Debug, Clone)]
enum DrawCmd {
    FillPath {
        segments: Vec<PathSegment>,
        color: Rgba,
        even_odd: bool,
    },
    StrokePath {
        segments: Vec<PathSegment>,
        color: Rgba,
        width: f64,
        cap_square: bool,
        dashed: Option<(f64, f64)>,
        allow_subpixel: bool,
    },
    Text {
        text: String,
        x: f64,
        y: f64,
        size: f64,
        family: String,
        bold: bool,
        italic: bool,
        color: Rgba,
    },
}

struct Scene {
    width: f64,
    height: f64,
    commands: Vec<DrawCmd>,
    page_break_ranges: Vec<(f64, f64)>,
}

struct SceneCollector<'a> {
    style: JSeshStyle,
    drawer: &'a HieroglyphDrawer<'a>,
    measurer: &'a dyn TextMeasurer,
    drawing_state: TopItemState,
    pending_underline: Option<(f64, f64)>,
    hatched: Vec<Rect>,
    commands: Vec<DrawCmd>,
    page_break_ranges: Vec<(f64, f64)>,
    show_page_breaks: bool,
}

fn page_decoration_commands(
    laid_out: &LaidOutText<'_>,
    page_number: usize,
    page_top: f64,
) -> Vec<DrawCmd> {
    let font = &laid_out.style.fonts.plain_font;
    let color = Rgba::parse(&laid_out.style.painting.black_color);
    let bold = font.weight.eq_ignore_ascii_case("bold");
    let italic = font.style.eq_ignore_ascii_case("italic");
    layout_page_decorations(&laid_out.style, laid_out.measurer, page_number, page_top)
        .into_iter()
        .map(|dec| DrawCmd::Text {
            text: dec.text,
            x: dec.x,
            y: dec.y,
            size: font.size,
            family: font.family.clone(),
            bold,
            italic,
            color,
        })
        .collect()
}

fn page_number_command(
    page_number: usize,
    page_width: f64,
    page_height: f64,
    scale: f64,
    tx: f64,
    ty: f64,
) -> DrawCmd {
    let text = page_number.to_string();
    let text_width = text.chars().count() as f64 * 6.67;
    let x = if page_number % 2 == 1 {
        36.0
    } else {
        page_width - 36.0 - text_width
    };
    DrawCmd::Text {
        text,
        x: x - tx / scale,
        y: page_height - 16.0 - ty / scale,
        size: 12.0,
        family: "'Times New Roman', Times, serif".to_string(),
        bold: false,
        italic: false,
        color: Rgba::BLACK,
    }
}

impl<'a> SceneCollector<'a> {
    fn collect(laid_out: &'a LaidOutText<'a>) -> Scene {
        Self::collect_with_decorations(laid_out, true)
    }

    fn collect_with_decorations(
        laid_out: &'a LaidOutText<'a>,
        include_page_decorations: bool,
    ) -> Scene {
        Self::collect_pdf_scene(laid_out, include_page_decorations, true)
    }

    fn collect_pdf_scene(
        laid_out: &'a LaidOutText<'a>,
        include_page_decorations: bool,
        show_page_breaks: bool,
    ) -> Scene {
        let mut collector = Self {
            style: laid_out.style.clone(),
            drawer: &laid_out.drawer,
            measurer: laid_out.measurer,
            drawing_state: TopItemState::default(),
            pending_underline: None,
            hatched: Vec::new(),
            commands: Vec::new(),
            page_break_ranges: Vec::new(),
            show_page_breaks,
        };
        collector.walk_view(&laid_out.view, 0, IDENTITY, false, None, None);
        if !collector.hatched.is_empty() {
            // `append_hatched_lines` draws diagonals `x + y = k * period`, so `period = 3.0`
            // matches Java `Shader.java` (horizontal/vertical spacing 3.0, perpendicular 3/√2).
            let period = 3.0;
            let hatch_color = Rgba::parse(&collector.style.painting.black_color);
            let mut hatch_segments = Vec::new();
            for rect in &collector.hatched {
                append_hatched_lines(rect, period, &mut hatch_segments);
            }
            if !hatch_segments.is_empty() {
                collector.commands.push(DrawCmd::StrokePath {
                    segments: hatch_segments,
                    color: hatch_color,
                    width: 0.5,
                    cap_square: false,
                    dashed: None,
                    allow_subpixel: true,
                });
            }
        }
        if include_page_decorations
            && laid_out.style.geometry.page.is_paginated()
            && laid_out.style.geometry.page_decoration.is_defined()
        {
            let page = laid_out.style.geometry.page;
            let page_count = page.page_count(laid_out.view.height);
            for page_idx in 0..page_count {
                let page_number = page_idx + 1;
                let page_top = page_idx as f64 * page.page_stride();
                collector
                    .commands
                    .extend(page_decoration_commands(laid_out, page_number, page_top));
            }
        }
        Scene {
            width: laid_out.view.width.ceil() + 2.0,
            height: laid_out.view.height.ceil() + 2.0,
            commands: collector.commands,
            page_break_ranges: collector.page_break_ranges,
        }
    }

    fn walk_view(
        &mut self,
        v: &MDCView,
        depth: usize,
        ctm: Matrix,
        parent_is_zone_content: bool,
        parent_direction: Option<TextDirection>,
        next_sibling: Option<&MDCView>,
    ) {
        if is_top_item_view(&v.model) && (depth == 1 || parent_is_zone_content) {
            self.drawing_state = v.model.state();
        }
        let outer_style = self.style.clone();
        if let ViewModel::ZoneContent(zone) = &v.model {
            self.style = zone_style(&outer_style, &zone.properties, f64::NAN, f64::NAN);
        }

        let painting = &self.style.painting;
        let base_color = if self.drawing_state.is_red && !painting.underline_red {
            painting.red_color.clone()
        } else {
            painting.black_color.clone()
        };
        let underline = self.pending_underline.take();

        self.emit_element(v, &base_color, ctm, false, underline, parent_direction, next_sibling);

        let inner_ctm = concatenate(ctm, scaling(v.x_scale, v.y_scale));
        let is_zone_content = matches!(v.model, ViewModel::ZoneContent(_));
        let group_alphabetic_runs = v.orientation.unwrap_or(self.style.options.text_orientation)
            == TextOrientation::Horizontal;
        let mut i = 0usize;
        while i < v.subviews.len() {
            let b = v.get_subview_bounds(i);
            if group_alphabetic_runs {
                if let ViewModel::AlphabeticCharacter(first) = &v.subviews[i].model {
                    let first_text = display_string(first, &self.style.fonts);
                    if !is_run_right_to_left(std::slice::from_ref(&first_text)) {
                        let mut text = first_text;
                        let mut end = i + 1;
                        let mut prev_bounds = b;
                        while end < v.subviews.len() {
                            let Some(ViewModel::AlphabeticCharacter(next)) =
                                v.subviews.get(end).map(|view| &view.model)
                            else {
                                break;
                            };
                            let next_bounds = v.get_subview_bounds(end);
                            if !first.is_same_script_as(next)
                                || first.state != next.state
                                || (next_bounds.y - b.y).abs() > 1e-3
                                || (next_bounds.x - (prev_bounds.x + prev_bounds.width)).abs()
                                    > 1e-2
                            {
                                break;
                            }
                            let next_text = display_string(next, &self.style.fonts);
                            if is_run_right_to_left(std::slice::from_ref(&next_text)) {
                                break;
                            }
                            text.push_str(&next_text);
                            prev_bounds = next_bounds;
                            end += 1;
                        }
                        if end > i + 1 {
                            if depth == 0 || is_zone_content {
                                self.drawing_state = first.state;
                            }
                            let run_color = if self.drawing_state.is_red
                                && !self.style.painting.underline_red
                            {
                                self.style.painting.red_color.clone()
                            } else {
                                self.style.painting.black_color.clone()
                            };
                            let font = self.style.fonts.for_script(first.script).clone();
                            let metrics = self.measurer.character_metrics(
                                &self.style.fonts,
                                first.script,
                                &text,
                            );
                            let sub_ctm = concatenate(inner_ctm, translation(b.x, b.y));
                            self.push_text(text, 0.0, metrics.ascent, &font, &run_color, sub_ctm);
                            i = end;
                            continue;
                        }
                    }
                }
            }
            let sub_ctm = concatenate(inner_ctm, translation(b.x, b.y));
            if depth == 0
                && matches!(&v.subviews[i].model, ViewModel::PageBreak(_))
                && i + 1 < v.subviews.len()
            {
                let next_bounds = v.get_subview_bounds(i + 1);
                self.page_break_ranges.push((b.y, next_bounds.y));
            }
            self.pending_underline = self.underline_for(v, i, depth);
            let next = v.subviews.get(i + 1);
            self.walk_view(
                &v.subviews[i],
                depth + 1,
                sub_ctm,
                is_zone_content,
                Some(v.direction),
                next,
            );
            i += 1;
        }

        self.emit_element(v, &base_color, ctm, true, underline, parent_direction, next_sibling);
        self.style = outer_style;
    }

    fn underline_for(&self, parent: &MDCView, i: usize, parent_depth: usize) -> Option<(f64, f64)> {
        if !self.style.painting.underline_red {
            return None;
        }
        let is_red_quadrat = |view: &MDCView| -> bool {
            matches!(&view.model, ViewModel::Cadrat { model, .. } if model.state.is_red)
        };
        if !is_red_quadrat(&parent.subviews[i])
            || !(parent_depth + 1 == 1 || matches!(parent.model, ViewModel::ZoneContent(_)))
        {
            return None;
        }
        let mut left = 0.0;
        let mut right = 0.0;
        if let Some(next_view) = parent.subviews.get(i + 1) {
            if is_red_quadrat(next_view) {
                let here = parent.get_subview_bounds(i);
                let next = parent.get_subview_bounds(i + 1);
                if next.y < here.y + here.height && here.y < next.y + next.height {
                    if next.x >= here.x + here.width {
                        right = next.x - (here.x + here.width);
                    } else if next.x + next.width <= here.x {
                        left = here.x - (next.x + next.width);
                    }
                }
            }
        }
        Some((left, right))
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_element(
        &mut self,
        v: &MDCView,
        base_color: &str,
        ctm: Matrix,
        postfix: bool,
        underline: Option<(f64, f64)>,
        parent_direction: Option<TextDirection>,
        next_sibling: Option<&MDCView>,
    ) {
        let mut color = base_color.to_string();
        let ctm_scale = ctm_avg_scale(ctm);

        match &v.model {
            ViewModel::AlphabeticCharacter(c) => {
                if !postfix {
                    return;
                }
                let s = display_string(c, &self.style.fonts);
                if s.trim().is_empty() {
                    return;
                }
                let m = self.measurer.character_metrics(&self.style.fonts, c.script, &s);
                let font = self.style.fonts.for_script(c.script).clone();
                self.push_text(s, 0.0, m.ascent, &font, &color, ctm);
            }
            ViewModel::Cartouche(c) => {
                if !postfix {
                    return;
                }
                let orientation = v.orientation.unwrap_or(self.style.options.text_orientation);
                let geom = draw_cartouche_geometry(
                    c,
                    &self.style,
                    v.width,
                    v.height,
                    v.direction,
                    orientation,
                );
                let rgba = Rgba::parse(&color);
                if !geom.lines.is_empty() {
                    self.commands.push(DrawCmd::StrokePath {
                        segments: transform_path(&geom.lines, ctm),
                        color: rgba,
                        width: geom.line_width * ctm_scale,
                        cap_square: true,
                        dashed: None,
                        allow_subpixel: false,
                    });
                }
                if !geom.fine_lines.is_empty() {
                    self.commands.push(DrawCmd::StrokePath {
                        segments: transform_path(&geom.fine_lines, ctm),
                        color: rgba,
                        width: geom.fine_line_width * ctm_scale,
                        cap_square: true,
                        dashed: None,
                        allow_subpixel: false,
                    });
                }
                if !geom.fills.is_empty() {
                    self.commands.push(DrawCmd::FillPath {
                        segments: transform_path(&geom.fills, ctm),
                        color: rgba,
                        even_odd: false,
                    });
                }
            }
            ViewModel::Cadrat { model, .. } => {
                if postfix {
                    self.do_shade(v, model.shading, ctm, parent_direction, next_sibling);
                } else if let Some((left, right)) = underline {
                    let g = &self.style.geometry;
                    let y = v.height + g.underline_gap;
                    let segs = transform_path(
                        &[PathSegment::M(-left, y), PathSegment::L(v.width + right, y)],
                        ctm,
                    );
                    self.commands.push(DrawCmd::StrokePath {
                        segments: segs,
                        color: Rgba::parse(&color),
                        width: g.fine_line_width * ctm_scale,
                        cap_square: true,
                        dashed: None,
                        allow_subpixel: false,
                    });
                }
            }
            ViewModel::Hieroglyph(info) => {
                if !postfix {
                    if let Some(shading_str) = info
                        .model
                        .modifiers
                        .iter()
                        .find(|m| m.name == "shading")
                        .and_then(|m| m.value.as_deref())
                    {
                        if shading_str.parse::<i32>().is_ok() {
                            self.do_shade(
                                v,
                                parse_shading(shading_str),
                                ctm,
                                parent_direction,
                                next_sibling,
                            );
                        }
                    }
                    return;
                }
                for m in &info.model.modifiers {
                    if let Some(tag_color) = self.style.painting.color_map.get(&m.name) {
                        color = tag_color.clone();
                    }
                }
                if info.has_modifier_boolean("red") && !self.style.painting.underline_red {
                    color = self.style.painting.red_color.clone();
                }
                if info.has_modifier_boolean("i") {
                    color = self.style.painting.gray_color.clone();
                }
                match info.symbol_code {
                    symbol_codes::SMALLTEXT => {
                        let font = self.style.small_text_font();
                        let r = self
                            .measurer
                            .small_text_dimensions(&font, &info.small_text);
                        let sub_ctm = concatenate(ctm, scaling(v.x_scale, v.y_scale));
                        self.push_text(
                            info.small_text.clone(),
                            0.0,
                            r.height,
                            &font,
                            &color,
                            sub_ctm,
                        );
                    }
                    symbol_codes::REDPOINT => {
                        let base_scale = self.drawer.scale_from_font_to_style(&self.style);
                        let red = self.style.painting.red_color.clone();
                        self.emit_sign(v, info.code(), 0, false, base_scale, &red, ctm);
                    }
                    symbol_codes::HALFSPACE | symbol_codes::FULLSPACE => {}
                    symbol_codes::FULLSHADE
                    | symbol_codes::VERTICALSHADE
                    | symbol_codes::HORIZONTALSHADE
                    | symbol_codes::QUATERSHADE => {
                        self.shade_area(&[Rect::new(0.0, 0.0, v.width, v.height)], ctm);
                    }
                    _ => {
                        let special = (symbol_codes::BEGINERASE..=symbol_codes::ENDDUBIOUS)
                            .contains(&info.symbol_code);
                        let reversed = info.is_reversed
                            != (v.direction == TextDirection::RightToLeft);
                        let base_sign_scale = if special {
                            1.0
                        } else {
                            self.drawer.scale_from_font_to_style(&self.style)
                        };
                        self.emit_sign(
                            v,
                            info.code(),
                            info.angle,
                            reversed,
                            base_sign_scale,
                            &color,
                            ctm,
                        );
                    }
                }
            }
            ViewModel::HRule(h) => {
                if !postfix {
                    return;
                }
                let g = &self.style.geometry;
                let w = v.width;
                let rtl = v.direction == TextDirection::RightToLeft;
                let start_frac = h.start_pos as f64 / 100.0;
                let end_frac = h.end_pos as f64 / 100.0;
                let start = if rtl { 1.0 - end_frac } else { start_frac };
                let end = if rtl { 1.0 - start_frac } else { end_frac };
                let stroke = if h.line_type == 'L' {
                    g.wide_line_width
                } else {
                    g.fine_line_width
                };
                self.commands.push(DrawCmd::StrokePath {
                    segments: transform_path(
                        &[PathSegment::M(start * w, 0.0), PathSegment::L(end * w, 0.0)],
                        ctm,
                    ),
                    color: Rgba::parse(&color),
                    width: stroke * ctm_scale,
                    cap_square: true,
                    dashed: None,
                    allow_subpixel: false,
                });
            }
            ViewModel::RunningAnnotation(a) => {
                if !postfix {
                    return;
                }
                let g = &self.style.geometry;
                let horizontal = v.orientation.unwrap_or(self.style.options.text_orientation)
                    == TextOrientation::Horizontal;
                let length = if horizontal { v.width } else { v.height };
                let across = if horizontal { v.height } else { v.width } / 2.0;
                if length <= 0.0 {
                    return;
                }
                let point = |along: f64, cross: f64| -> (f64, f64) {
                    if horizontal {
                        (along, cross)
                    } else {
                        (cross, along)
                    }
                };
                let (a1, a2) = (point(0.0, across), point(length, across));
                let mut segs = vec![PathSegment::M(a1.0, a1.1), PathSegment::L(a2.0, a2.1)];
                if a.annotation_kind == RunningAnnotationKind::Haplography {
                    let head = (g.max_cadrat_height / 5.0).min(length / 2.0);
                    let p1 = point(head, across - head / 2.0);
                    let p2 = point(0.0, across);
                    let p3 = point(head, across + head / 2.0);
                    segs.push(PathSegment::M(p1.0, p1.1));
                    segs.push(PathSegment::L(p2.0, p2.1));
                    segs.push(PathSegment::L(p3.0, p3.1));
                    let q1 = point(length - head, across - head / 2.0);
                    let q2 = point(length, across);
                    let q3 = point(length - head, across + head / 2.0);
                    segs.push(PathSegment::M(q1.0, q1.1));
                    segs.push(PathSegment::L(q2.0, q2.1));
                    segs.push(PathSegment::L(q3.0, q3.1));
                    self.commands.push(DrawCmd::StrokePath {
                        segments: transform_path(&segs, ctm),
                        color: Rgba::parse(&color),
                        width: g.fine_line_width * ctm_scale,
                        cap_square: true,
                        dashed: None,
                        allow_subpixel: false,
                    });
                } else {
                    let dash = (g.fine_line_width * 4.0).max(g.max_cadrat_height / 20.0);
                    self.commands.push(DrawCmd::StrokePath {
                        segments: transform_path(&segs, ctm),
                        color: Rgba::parse(&color),
                        width: g.fine_line_width * ctm_scale,
                        cap_square: false,
                        dashed: Some((dash * ctm_scale, dash * ctm_scale)),
                        allow_subpixel: false,
                    });
                }
            }
            ViewModel::PageBreak(_) => {
                if !postfix
                    || self.style.options.paged
                    || self.style.geometry.page.is_paginated()
                    || !self.show_page_breaks
                {
                    return;
                }
                self.commands.push(DrawCmd::StrokePath {
                    segments: transform_path(
                        &[
                            PathSegment::M(-10000.0, 0.0),
                            PathSegment::L(10000.0, 0.0),
                        ],
                        ctm,
                    ),
                    color: Rgba::parse(&color),
                    width: self.style.geometry.fine_line_width * ctm_scale,
                    cap_square: true,
                    dashed: None,
                    allow_subpixel: false,
                });
            }
            ViewModel::Philology(ptype) => {
                if !postfix {
                    return;
                }
                let w = philology_width(*ptype);
                let font = self.style.fonts.plain_font.clone();
                let left_s = bracket_str(ptype * 2);
                let right_s = bracket_str(ptype * 2 + 1);
                let sy = v.height / font.size;
                let left_ctm = concatenate(
                    ctm,
                    concatenate(translation(0.0, v.height * 0.8), scaling(1.0, sy)),
                );
                let right_ctm = concatenate(
                    ctm,
                    concatenate(translation(v.width - w, v.height * 0.8), scaling(1.0, sy)),
                );
                self.push_text(left_s.to_string(), 0.0, 0.0, &font, &color, left_ctm);
                self.push_text(right_s.to_string(), 0.0, 0.0, &font, &color, right_ctm);
            }
            ViewModel::Superscript(s) => {
                if !postfix {
                    return;
                }
                let font = self.style.superscript_font(s);
                let dims = self.measurer.small_text_dimensions(&font, s);
                let ascent = dims.ascent.unwrap_or(dims.height * 0.8);
                self.push_text(s.clone(), 0.0, ascent, &font, &color, ctm);
                let segs = transform_path(
                    &[
                        PathSegment::M(dims.width / 2.0, dims.height + self.style.geometry.small_skip),
                        PathSegment::L(dims.width / 2.0, v.internal_height()),
                    ],
                    ctm,
                );
                self.commands.push(DrawCmd::StrokePath {
                    segments: segs,
                    color: Rgba::parse(&color),
                    width: self.style.geometry.fine_line_width * ctm_scale,
                    cap_square: true,
                    dashed: None,
                    allow_subpixel: false,
                });
            }
            ViewModel::Zone(zone) => {
                if !postfix {
                    return;
                }
                if zone.properties.frame {
                    let w = self.style.geometry.cartouche_line_width;
                    let rect = rect_segments(w / 2.0, w / 2.0, v.width - w, v.height - w);
                    self.commands.push(DrawCmd::StrokePath {
                        segments: transform_path(&rect, ctm),
                        color: Rgba::parse(&color),
                        width: w * ctm_scale,
                        cap_square: true,
                        dashed: None,
                        allow_subpixel: false,
                    });
                }
                if zone.properties.separator.is_some() {
                    self.emit_separators(v, zone, &color, ctm);
                }
            }
            _ => {}
        }
    }

    fn emit_sign(
        &mut self,
        v: &MDCView,
        code: &str,
        angle: i32,
        reversed: bool,
        base_sign_scale: f64,
        color: &str,
        ctm: Matrix,
    ) {
        let sign_ctm = if reversed {
            concatenate(ctm, [-1.0, 0.0, 0.0, 1.0, v.width, 0.0])
        } else {
            ctm
        };
        let rgba = Rgba::parse(color);
        if self.drawer.is_known(code) {
            if is_special_symbol(code) {
                let scale = ctm_avg_scale(sign_ctm);
                for (path, stroke) in
                    special_symbol_strokes(code, angle, v.width, v.height, v.x_scale, v.y_scale)
                {
                    self.commands.push(DrawCmd::StrokePath {
                        segments: transform_path(&path, sign_ctm),
                        color: rgba,
                        width: stroke * scale,
                        cap_square: true,
                        dashed: None,
                        allow_subpixel: false,
                    });
                }
            } else if let Some(shape) = self.drawer.cached_shape(code) {
                let mut m = concatenate(
                    sign_ctm,
                    scaling(base_sign_scale * v.x_scale, base_sign_scale * v.y_scale),
                );
                if angle != 0 {
                    let b = path_bounds(&transform_path(&shape.parsed, rotation(angle as f64)));
                    m = concatenate(
                        m,
                        concatenate(translation(-b.min_x(), -b.min_y()), rotation(angle as f64)),
                    );
                }
                self.commands.push(DrawCmd::FillPath {
                    segments: transform_path(&shape.parsed, m),
                    color: rgba,
                    even_odd: shape.even_odd,
                });
            }
        } else {
            let font = self.style.small_text_font();
            let r = self.measurer.small_text_dimensions(&font, code);
            let red = self.style.painting.red_color.clone();
            let text_ctm = concatenate(sign_ctm, scaling(v.x_scale, v.y_scale));
            self.push_text(code.to_string(), 0.0, r.height, &font, &red, text_ctm);
        }
    }

    fn emit_separators(&mut self, v: &MDCView, zone: &Zone, color: &str, ctm: Matrix) {
        let Some(sep) = zone.properties.separator else {
            return;
        };
        let Some(content) = v.subviews.first() else {
            return;
        };
        if content.separators.is_empty() {
            return;
        }
        let zscale = crate::render::layout::zone_scale_factor(&zone.properties);
        let thickness = (sep as f64 * self.style.geometry.percent_unit()) * zscale;
        let horizontal = content.orientation.unwrap_or(TextOrientation::Horizontal)
            == TextOrientation::Horizontal;
        let x0 = content.position.x;
        let y0 = content.position.y;
        let mut segs = Vec::new();
        for &pos in &content.separators {
            if horizontal {
                segs.push(PathSegment::M(x0, y0 + pos * zscale));
                segs.push(PathSegment::L(x0 + content.width, y0 + pos * zscale));
            } else {
                let x = content
                    .layout_to_drawing(Rect::new(pos, 0.0, 0.0, 0.0))
                    .x
                    * zscale;
                segs.push(PathSegment::M(x0 + x, y0));
                segs.push(PathSegment::L(x0 + x, y0 + content.height));
            }
        }
        self.commands.push(DrawCmd::StrokePath {
            segments: transform_path(&segs, ctm),
            color: Rgba::parse(color),
            width: thickness * ctm_avg_scale(ctm),
            cap_square: true,
            dashed: None,
            allow_subpixel: false,
        });
    }

    fn do_shade(
        &mut self,
        v: &MDCView,
        mut local_shading: u8,
        ctm: Matrix,
        parent_direction: Option<TextDirection>,
        next_sibling: Option<&MDCView>,
    ) {
        let shaded = self.drawing_state.is_shaded;
        if shaded {
            local_shading = shading_code::FULL;
        }
        if local_shading == shading_code::NONE {
            return;
        }
        let left_to_right = parent_direction == Some(TextDirection::LeftToRight);
        let (top_start, top_end, bottom_start, bottom_end) = if left_to_right {
            (
                shading_code::TOP_START,
                shading_code::TOP_END,
                shading_code::BOTTOM_START,
                shading_code::BOTTOM_END,
            )
        } else {
            (
                shading_code::TOP_END,
                shading_code::TOP_START,
                shading_code::BOTTOM_END,
                shading_code::BOTTOM_START,
            )
        };
        let w = v.width / 2.0;
        let h = v.height / 2.0;
        let mut areas = Vec::new();
        if (local_shading & top_start) != 0 {
            areas.push(Rect::new(0.0, 0.0, w, h));
        }
        if (local_shading & top_end) != 0 {
            areas.push(Rect::new(w, 0.0, w, h));
        }
        if (local_shading & bottom_start) != 0 {
            areas.push(Rect::new(0.0, h, w, h));
        }
        if (local_shading & bottom_end) != 0 {
            areas.push(Rect::new(w, h, w, h));
        }
        let orientation = v.orientation.unwrap_or(self.style.options.text_orientation);
        if let Some(next) = next_sibling {
            if shaded
                && orientation == TextOrientation::Horizontal
                && !matches!(next.model, ViewModel::LineBreak(_) | ViewModel::PageBreak(_))
                && next.model.state().is_shaded
                && next.position.y < v.position.y + v.height
                && v.position.y < next.position.y + next.height
            {
                let outer_width = next.position.x - v.position.x - v.width;
                if outer_width > 0.0 {
                    if parent_direction == Some(TextDirection::RightToLeft) {
                        areas.push(Rect::new(-outer_width, 0.0, outer_width, v.height));
                    } else {
                        areas.push(Rect::new(v.width, 0.0, outer_width, v.height));
                    }
                }
            }
        }
        self.shade_area(&areas, ctm);
    }

    fn shade_area(&mut self, areas: &[Rect], ctm: Matrix) {
        if self.style.painting.shading_style == ShadingMode::GrayShading {
            let mut segs = Vec::new();
            for r in areas {
                segs.extend(rect_segments(r.x, r.y, r.width, r.height));
            }
            if !segs.is_empty() {
                self.commands.push(DrawCmd::FillPath {
                    segments: transform_path(&segs, ctm),
                    color: Rgba::parse(&self.style.painting.gray_color),
                    even_odd: false,
                });
            }
        } else {
            for r in areas {
                let bounds = path_bounds(&transform_path(
                    &rect_segments(r.x, r.y, r.width, r.height),
                    ctm,
                ));
                if !bounds.is_empty() {
                    self.hatched.push(bounds);
                }
            }
        }
    }

    fn push_text(
        &mut self,
        text: String,
        x: f64,
        y: f64,
        font: &FontDescription,
        color: &str,
        ctm: Matrix,
    ) {
        if text.trim().is_empty() {
            return;
        }
        let gx = ctm[0] * x + ctm[2] * y + ctm[4];
        let gy = ctm[1] * x + ctm[3] * y + ctm[5];
        let sy = (ctm[2] * ctm[2] + ctm[3] * ctm[3]).sqrt().max(1e-6);
        self.commands.push(DrawCmd::Text {
            text,
            x: gx,
            y: gy,
            size: font.size * sy,
            family: font.family.clone(),
            bold: font.weight == "bold",
            italic: font.style == "italic",
            color: Rgba::parse(color),
        });
    }
}

fn ctm_avg_scale(m: Matrix) -> f64 {
    let sx = (m[0] * m[0] + m[1] * m[1]).sqrt();
    let sy = (m[2] * m[2] + m[3] * m[3]).sqrt();
    ((sx + sy) * 0.5).max(1e-6)
}

fn rect_segments(x: f64, y: f64, w: f64, h: f64) -> Vec<PathSegment> {
    vec![
        PathSegment::M(x, y),
        PathSegment::L(x + w, y),
        PathSegment::L(x + w, y + h),
        PathSegment::L(x, y + h),
        PathSegment::Z,
    ]
}

fn append_hatched_lines(rect: &Rect, period: f64, out: &mut Vec<PathSegment>) {
    if rect.width <= 0.0 || rect.height <= 0.0 || period <= 0.0 {
        return;
    }
    let min_c = rect.min_x() + rect.min_y();
    let max_c = rect.max_x() + rect.max_y();
    let start_k = (min_c / period).floor() as i64;
    let end_k = (max_c / period).ceil() as i64;
    for k in start_k..=end_k {
        let c = k as f64 * period;
        let x0 = rect.min_x().max(c - rect.max_y());
        let x1 = rect.max_x().min(c - rect.min_y());
        if x1 > x0 {
            out.push(PathSegment::M(x0, c - x0));
            out.push(PathSegment::L(x1, c - x1));
        }
    }
}

fn is_top_item_view(model: &ViewModel) -> bool {
    matches!(
        model,
        ViewModel::Cadrat { .. }
            | ViewModel::Hieroglyph(_)
            | ViewModel::Insert(_)
            | ViewModel::Cartouche(_)
            | ViewModel::AlphabeticCharacter(_)
            | ViewModel::LineBreak(_)
            | ViewModel::PageBreak(_)
            | ViewModel::Tab(_)
            | ViewModel::HRule(_)
            | ViewModel::RunningAnnotation(_)
    )
}

fn bracket_str(code: i32) -> &'static str {
    match code {
        symbol_codes::BEGINERASE => "[",
        symbol_codes::ENDERASE => "]",
        symbol_codes::BEGINEDITORADDITION => "<",
        symbol_codes::ENDEDITORADDITION => ">",
        symbol_codes::BEGINEDITORSUPERFLUOUS => "{",
        symbol_codes::ENDEDITORSUPERFLUOUS => "}",
        symbol_codes::BEGINPREVIOUSLYREADABLE => "[|",
        symbol_codes::ENDPREVIOUSLYREADABLE => "|]",
        symbol_codes::BEGINSCRIBEADDITION => "'",
        symbol_codes::ENDSCRIBEADDITION => "'",
        _ => "??",
    }
}

fn parse_shading(s: &str) -> u8 {
    let mut result = 0u8;
    for c in s.chars() {
        match c {
            '1' => result |= shading_code::TOP_START,
            '2' => result |= shading_code::TOP_END,
            '3' => result |= shading_code::BOTTOM_START,
            '4' => result |= shading_code::BOTTOM_END,
            _ => {}
        }
    }
    result
}

// ============================================================
// Pure-Rust PNG Rasterizer + Uncompressed DEFLATE Encoder
// ============================================================

fn render_laid_out_to_png(
    laid_out: &LaidOutText<'_>,
    options: &PngExportOptions,
) -> Result<Vec<u8>, String> {
    let scene = SceneCollector::collect(laid_out);
    let scale = match options.cadrat_height {
        Some(h) if laid_out.style.geometry.standard_sign_height > 0.0 => {
            h / laid_out.style.geometry.standard_sign_height
        }
        _ => options.scale,
    }
    .max(0.05);

    let mut px_w = ((scene.width * scale).ceil() as usize).clamp(1, 16384);
    let mut px_h = ((scene.height * scale).ceil() as usize).clamp(1, 16384);
    if let Some(max) = options.max_width {
        px_w = px_w.min(max.max(1));
    }
    if let Some(max) = options.max_height {
        px_h = px_h.min(max.max(1));
    }
    let bg = options
        .background
        .as_deref()
        .map(Rgba::parse)
        .unwrap_or(Rgba::TRANSPARENT);
    let mut canvas = RasterCanvas::new(px_w, px_h, bg);
    let tx = (options.padding - 1.0).max(0.0) * scale;
    let ty = (options.padding - 1.0).max(0.0) * scale;
    let xform = concatenate(translation(tx, ty), scaling(scale, scale));

    for cmd in &scene.commands {
        match cmd {
            DrawCmd::FillPath {
                segments,
                color,
                even_odd,
            } => {
                let pts = flatten_subpaths(&transform_path(segments, xform));
                canvas.fill_subpaths(&pts, *color, *even_odd);
            }
            DrawCmd::StrokePath {
                segments,
                color,
                width,
                cap_square,
                dashed,
                allow_subpixel,
            } => {
                let pts = flatten_subpaths(&transform_path(segments, xform));
                let min_w = if *allow_subpixel { 0.25 } else { 0.75 };
                let scaled_w = (*width * scale).max(min_w);
                let scaled_dash = dashed.map(|(a, b)| (a * scale, b * scale));
                canvas.stroke_subpaths(&pts, *color, scaled_w, *cap_square, scaled_dash);
            }
            DrawCmd::Text {
                text,
                x,
                y,
                size,
                family,
                bold,
                italic,
                color,
            } => {
                canvas.draw_text(
                    text,
                    *x * scale + tx,
                    *y * scale + ty,
                    *size * scale,
                    family,
                    *bold,
                    *italic,
                    *color,
                );
            }
        }
    }

    Ok(encode_png_rgba(px_w as u32, px_h as u32, &canvas.pixels))
}

struct RasterCanvas {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

impl RasterCanvas {
    fn new(width: usize, height: usize, bg: Rgba) -> Self {
        let mut pixels = vec![0u8; width * height * 4];
        if bg.a != 0 {
            for px in pixels.chunks_exact_mut(4) {
                px[0] = bg.r;
                px[1] = bg.g;
                px[2] = bg.b;
                px[3] = bg.a;
            }
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    fn blend_pixel(&mut self, x: usize, y: usize, color: Rgba, coverage: f64) {
        if x >= self.width || y >= self.height || coverage <= 0.0 || color.a == 0 {
            return;
        }
        let src_a = (color.a as f64 / 255.0) * coverage.clamp(0.0, 1.0);
        if src_a <= 0.0 {
            return;
        }
        let idx = (y * self.width + x) * 4;
        let dst_r = self.pixels[idx] as f64;
        let dst_g = self.pixels[idx + 1] as f64;
        let dst_b = self.pixels[idx + 2] as f64;
        let dst_a = self.pixels[idx + 3] as f64 / 255.0;

        let out_a = src_a + dst_a * (1.0 - src_a);
        if out_a <= 1e-6 {
            return;
        }
        let out_r = (color.r as f64 * src_a + dst_r * dst_a * (1.0 - src_a)) / out_a;
        let out_g = (color.g as f64 * src_a + dst_g * dst_a * (1.0 - src_a)) / out_a;
        let out_b = (color.b as f64 * src_a + dst_b * dst_a * (1.0 - src_a)) / out_a;
        self.pixels[idx] = out_r.clamp(0.0, 255.0).round() as u8;
        self.pixels[idx + 1] = out_g.clamp(0.0, 255.0).round() as u8;
        self.pixels[idx + 2] = out_b.clamp(0.0, 255.0).round() as u8;
        self.pixels[idx + 3] = (out_a * 255.0).clamp(0.0, 255.0).round() as u8;
    }

    fn fill_subpaths(&mut self, subpaths: &[Subpath], color: Rgba, even_odd: bool) {
        if subpaths.is_empty() || color.a == 0 {
            return;
        }
        let mut edges = Vec::new();
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;

        for sp in subpaths {
            if sp.points.len() < 2 {
                continue;
            }
            for p in &sp.points {
                min_x = min_x.min(p.0);
                max_x = max_x.max(p.0);
                min_y = min_y.min(p.1);
                max_y = max_y.max(p.1);
            }
            let count = sp.points.len();
            for i in 0..count {
                let a = sp.points[i];
                let b = if i + 1 < count {
                    sp.points[i + 1]
                } else {
                    sp.points[0]
                };
                if (a.1 - b.1).abs() < 1e-9 {
                    continue;
                }
                if a.1 < b.1 {
                    edges.push((a.0, a.1, b.0, b.1, 1i32));
                } else {
                    edges.push((b.0, b.1, a.0, a.1, -1i32));
                }
            }
        }
        if edges.is_empty() {
            return;
        }
        let py_start = (min_y.floor() as isize).max(0) as usize;
        let py_end = ((max_y.ceil() as isize) + 1).min(self.height as isize).max(0) as usize;
        let px_start = (min_x.floor() as isize).max(0) as usize;
        let px_end = ((max_x.ceil() as isize) + 1).min(self.width as isize).max(0) as usize;
        if py_start >= py_end || px_start >= px_end {
            return;
        }

        const SUB: usize = 4;
        let row_len = px_end - px_start;
        let mut row_cov = vec![0u8; row_len];
        let mut hits: Vec<(f64, i32)> = Vec::new();

        for py in py_start..py_end {
            row_cov.fill(0);
            for sy in 0..SUB {
                let sample_y = py as f64 + (sy as f64 + 0.5) / SUB as f64;
                hits.clear();
                for &(x0, y0, x1, y1, dir) in &edges {
                    if sample_y >= y0 && sample_y < y1 {
                        let t = (sample_y - y0) / (y1 - y0);
                        hits.push((x0 + (x1 - x0) * t, dir));
                    }
                }
                if hits.is_empty() {
                    continue;
                }
                hits.sort_by(|a, b| a.0.total_cmp(&b.0));
                if even_odd {
                    for pair in hits.chunks_exact(2) {
                        Self::accumulate_span(pair[0].0, pair[1].0, px_start, px_end, &mut row_cov);
                    }
                } else {
                    let mut winding = 0i32;
                    let mut span_start = 0.0;
                    for &(hx, dir) in &hits {
                        let prev = winding;
                        winding += dir;
                        if prev == 0 && winding != 0 {
                            span_start = hx;
                        } else if prev != 0 && winding == 0 {
                            Self::accumulate_span(span_start, hx, px_start, px_end, &mut row_cov);
                        }
                    }
                }
            }
            for (i, &cov) in row_cov.iter().enumerate() {
                if cov > 0 {
                    self.blend_pixel(px_start + i, py, color, cov as f64 / (SUB * SUB) as f64);
                }
            }
        }
    }

    fn accumulate_span(x0: f64, x1: f64, px_start: usize, px_end: usize, row_cov: &mut [u8]) {
        if x1 <= px_start as f64 || x0 >= px_end as f64 || x1 <= x0 {
            return;
        }
        let s_start = (x0.floor() as isize).max(px_start as isize) as usize;
        let s_end = ((x1.ceil() as isize) + 1).min(px_end as isize).max(px_start as isize) as usize;
        for px in s_start..s_end {
            let mut hits = 0u8;
            for sx in 0..4 {
                let sample_x = px as f64 + (sx as f64 + 0.5) / 4.0;
                if sample_x >= x0 && sample_x < x1 {
                    hits += 1;
                }
            }
            row_cov[px - px_start] = row_cov[px - px_start].saturating_add(hits);
        }
    }

    fn stroke_subpaths(
        &mut self,
        subpaths: &[Subpath],
        color: Rgba,
        width: f64,
        cap_square: bool,
        dashed: Option<(f64, f64)>,
    ) {
        if subpaths.is_empty() || color.a == 0 || width <= 0.0 {
            return;
        }
        let half = width * 0.5;
        let mut quads = Vec::new();
        for sp in subpaths {
            let n = sp.points.len();
            if n < 2 {
                continue;
            }
            let seg_count = if sp.closed { n } else { n - 1 };
            let mut dash_pos: f64 = 0.0;
            for i in 0..seg_count {
                let a = sp.points[i];
                let b = sp.points[(i + 1) % n];
                let dx = b.0 - a.0;
                let dy = b.1 - a.1;
                let len = dx.hypot(dy);
                if len < 1e-6 {
                    continue;
                }
                if let Some((on, off)) = dashed {
                    let period = (on + off).max(1e-3);
                    let mut pos = 0.0;
                    while pos < len {
                        let phase = (dash_pos + pos).rem_euclid(period);
                        // A phase within rounding distance of the end of an
                        // "on" span is treated as the start of the "off"
                        // span: adding the tiny remaining step would not
                        // change `pos` and the loop would never advance.
                        let on_span = phase < on && on - phase > 1e-9;
                        let remaining = if on_span { on - phase } else { period - phase };
                        let step = if remaining > 1e-9 { remaining } else { period };
                        let end = (pos + step).min(len);
                        if end <= pos {
                            break;
                        }
                        if on_span {
                            let t0 = pos / len;
                            let t1 = end / len;
                            let p0 = (a.0 + dx * t0, a.1 + dy * t0);
                            let p1 = (a.0 + dx * t1, a.1 + dy * t1);
                            quads.push(stroke_segment_quad(p0, p1, half, false));
                        }
                        pos = end;
                    }
                    dash_pos += len;
                } else {
                    let extend = cap_square || sp.closed || (i > 0 && i + 1 < seg_count);
                    quads.push(stroke_segment_quad(a, b, half, extend));
                }
            }
        }
        self.fill_subpaths(&quads, color, false);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text(
        &mut self,
        text: &str,
        x: f64,
        baseline_y: f64,
        size: f64,
        family: &str,
        bold: bool,
        italic: bool,
        color: Rgba,
    ) {
        if size <= 0.5 || color.a == 0 || text.is_empty() {
            return;
        }
        let (outline_segments, fallback_rects) =
            text_outline(text, x, baseline_y, size, family, bold, italic);
        if !outline_segments.is_empty() {
            let subpaths = flatten_subpaths(&outline_segments);
            self.fill_subpaths(&subpaths, color, false);
        }
        if !fallback_rects.is_empty() {
            self.fill_subpaths(&fallback_rects, color, false);
        }
    }
}

/// The outline of a line of text, as the system fonts draw it: the glyph
/// outlines, and squares of a 5×7 bitmap font for the characters no font
/// has.
fn text_outline(
    text: &str,
    x: f64,
    baseline_y: f64,
    size: f64,
    family: &str,
    bold: bool,
    italic: bool,
) -> (Vec<PathSegment>, Vec<Subpath>) {
        let cache = SystemFontCache::global();
        let primary_id = cache.resolve_face(family, bold, italic);
        let primary_data = primary_id.and_then(|id| cache.face_data(id));
        let primary_face = primary_data
            .as_ref()
            .and_then(|arc| ttf_parser::Face::parse(&arc.0, arc.1).ok());

        let mut cursor_x = x;
        let mut prev_glyph: Option<(fontdb::ID, ttf_parser::GlyphId)> = None;
        let mut outline_segments: Vec<PathSegment> = Vec::new();
        let mut fallback_rects: Vec<Subpath> = Vec::new();

        for ch in text.chars() {
            if ch == '\r' || ch == '\n' {
                continue;
            }
            let primary_gid = primary_face
                .as_ref()
                .and_then(|f| f.glyph_index(ch))
                .filter(|g| g.0 != 0);

            if let (Some(face_id), Some(face), Some(gid)) =
                (primary_id, primary_face.as_ref(), primary_gid)
            {
                let upem = face.units_per_em().max(1) as f64;
                let font_scale = size / upem;
                if let Some((prev_id, prev_gid)) = prev_glyph {
                    if prev_id == face_id {
                        cursor_x += kerning_px(face, prev_gid, gid, font_scale);
                    }
                }
                let mut builder = GlyphOutlineBuilder {
                    origin_x: cursor_x,
                    baseline_y,
                    scale: font_scale,
                    segments: Vec::new(),
                };
                face.outline_glyph(gid, &mut builder);
                outline_segments.extend(builder.segments);
                cursor_x += face.glyph_hor_advance(gid).unwrap_or(0) as f64 * font_scale;
                prev_glyph = Some((face_id, gid));
                continue;
            }

            if let Some(fb_id) = cache.fallback_face_for_char(ch, bold, italic) {
                if let Some(fb_data) = cache.face_data(fb_id) {
                    if let Ok(fb_face) = ttf_parser::Face::parse(&fb_data.0, fb_data.1) {
                        if let Some(gid) = fb_face.glyph_index(ch).filter(|g| g.0 != 0) {
                            let upem = fb_face.units_per_em().max(1) as f64;
                            let font_scale = size / upem;
                            if let Some((prev_id, prev_gid)) = prev_glyph {
                                if prev_id == fb_id {
                                    cursor_x += kerning_px(&fb_face, prev_gid, gid, font_scale);
                                }
                            }
                            let mut builder = GlyphOutlineBuilder {
                                origin_x: cursor_x,
                                baseline_y,
                                scale: font_scale,
                                segments: Vec::new(),
                            };
                            fb_face.outline_glyph(gid, &mut builder);
                            outline_segments.extend(builder.segments);
                            cursor_x +=
                                fb_face.glyph_hor_advance(gid).unwrap_or(0) as f64 * font_scale;
                            prev_glyph = Some((fb_id, gid));
                            continue;
                        }
                    }
                }
            }

            // Last-resort 5x7 monochrome bitmap fallback when no system font supports `ch`.
            prev_glyph = None;
            let px_scale = (size / 7.0).max(0.5);
            let ascii = ascii_fallback(ch);
            if ascii == b' ' {
                cursor_x += 4.0 * px_scale;
                continue;
            }
            let top_y = baseline_y - 7.0 * px_scale;
            let rows = glyph_5x7(ascii);
            for (ry, row) in rows.iter().enumerate() {
                for rx in 0..5 {
                    if (row >> (4 - rx)) & 1 != 0 {
                        let gx = cursor_x + rx as f64 * px_scale;
                        let gy = top_y + ry as f64 * px_scale;
                        fallback_rects.push(Subpath {
                            points: vec![
                                (gx, gy),
                                (gx + px_scale, gy),
                                (gx + px_scale, gy + px_scale),
                                (gx, gy + px_scale),
                            ],
                            closed: true,
                        });
                    }
                }
            }
            cursor_x += 6.0 * px_scale;
        }

    (outline_segments, fallback_rects)
}

struct SystemFontCache {
    db: fontdb::Database,
    face_bytes: RwLock<HashMap<fontdb::ID, Option<Arc<(Vec<u8>, u32)>>>>,
    query_cache: RwLock<HashMap<(String, bool, bool), Option<fontdb::ID>>>,
    fallback_cache: RwLock<HashMap<(char, bool, bool), Option<fontdb::ID>>>,
}

impl SystemFontCache {
    fn global() -> &'static Self {
        static CACHE: OnceLock<SystemFontCache> = OnceLock::new();
        CACHE.get_or_init(|| {
            let mut db = fontdb::Database::new();
            db.load_system_fonts();
            Self {
                db,
                face_bytes: RwLock::new(HashMap::new()),
                query_cache: RwLock::new(HashMap::new()),
                fallback_cache: RwLock::new(HashMap::new()),
            }
        })
    }

    fn resolve_face(&self, family_css: &str, bold: bool, italic: bool) -> Option<fontdb::ID> {
        let key = (family_css.to_string(), bold, italic);
        if let Ok(guard) = self.query_cache.read() {
            if let Some(&cached) = guard.get(&key) {
                return cached;
            }
        }
        let parsed_names: Vec<String> = family_css
            .split(',')
            .map(|part| part.trim().trim_matches(|c| c == '\'' || c == '"').trim().to_string())
            .filter(|name| !name.is_empty())
            .collect();
        let mut families: Vec<fontdb::Family<'_>> = Vec::with_capacity(parsed_names.len() + 8);
        for name in &parsed_names {
            match name.to_ascii_lowercase().as_str() {
                "serif" => families.push(fontdb::Family::Serif),
                "sans-serif" => families.push(fontdb::Family::SansSerif),
                "monospace" => families.push(fontdb::Family::Monospace),
                "cursive" => families.push(fontdb::Family::Cursive),
                "fantasy" => families.push(fontdb::Family::Fantasy),
                _ => families.push(fontdb::Family::Name(name.as_str())),
            }
        }
        families.extend_from_slice(&[
            fontdb::Family::Serif,
            fontdb::Family::Name("Times New Roman"),
            fontdb::Family::Name("Times"),
            fontdb::Family::Name("Georgia"),
            fontdb::Family::Name("Liberation Serif"),
            fontdb::Family::Name("DejaVu Serif"),
            fontdb::Family::Name("Noto Serif"),
            fontdb::Family::SansSerif,
        ]);
        let query = fontdb::Query {
            families: &families,
            weight: if bold {
                fontdb::Weight::BOLD
            } else {
                fontdb::Weight::NORMAL
            },
            stretch: fontdb::Stretch::Normal,
            style: if italic {
                fontdb::Style::Italic
            } else {
                fontdb::Style::Normal
            },
        };
        let found = self.db.query(&query).or_else(|| {
            self.db
                .faces()
                .find(|face| !is_excluded_fallback_face(face))
                .map(|face| face.id)
        });
        if let Ok(mut guard) = self.query_cache.write() {
            guard.insert(key, found);
        }
        found
    }

    fn face_data(&self, id: fontdb::ID) -> Option<Arc<(Vec<u8>, u32)>> {
        if let Ok(guard) = self.face_bytes.read() {
            if let Some(cached) = guard.get(&id) {
                return cached.clone();
            }
        }
        let loaded = self
            .db
            .with_face_data(id, |data, index| Arc::new((data.to_vec(), index)));
        if let Ok(mut guard) = self.face_bytes.write() {
            guard.insert(id, loaded.clone());
        }
        loaded
    }

    fn fallback_face_for_char(&self, ch: char, bold: bool, italic: bool) -> Option<fontdb::ID> {
        let key = (ch, bold, italic);
        if let Ok(guard) = self.fallback_cache.read() {
            if let Some(&cached) = guard.get(&key) {
                return cached;
            }
        }
        let target_weight = if bold {
            fontdb::Weight::BOLD.0
        } else {
            fontdb::Weight::NORMAL.0
        };
        let target_style = if italic {
            fontdb::Style::Italic
        } else {
            fontdb::Style::Normal
        };
        let mut candidates: Vec<(i32, fontdb::ID)> = self
            .db
            .faces()
            .filter(|face| !is_excluded_fallback_face(face))
            .map(|face| {
                let mut score = 100i32;
                let primary_name = face
                    .families
                    .first()
                    .map(|(name, _)| name.as_str())
                    .unwrap_or("");
                if matches!(
                    primary_name,
                    "Times New Roman"
                        | "Times"
                        | "Georgia"
                        | "Charis SIL"
                        | "Gentium"
                        | "Gentium Plus"
                        | "Palatino"
                        | "Liberation Serif"
                        | "DejaVu Serif"
                        | "Noto Serif"
                ) {
                    score -= 40;
                } else if matches!(
                    primary_name,
                    "Lucida Grande"
                        | "Arial Unicode MS"
                        | "Geneva"
                        | "Helvetica"
                        | "Arial"
                        | "DejaVu Sans"
                        | "Noto Sans"
                ) {
                    score -= 25;
                }
                if face.style == target_style {
                    score -= 10;
                }
                let weight_diff = (face.weight.0 as i32 - target_weight as i32).abs();
                score += weight_diff / 50;
                (score, face.id)
            })
            .collect();
        candidates.sort_by_key(|(score, _)| *score);

        let mut found = None;
        for (_, id) in candidates {
            let has_glyph = self
                .db
                .with_face_data(id, |data, index| {
                    ttf_parser::Face::parse(data, index)
                        .ok()
                        .and_then(|f| f.glyph_index(ch))
                        .is_some_and(|g| g.0 != 0)
                })
                .unwrap_or(false);
            if has_glyph {
                found = Some(id);
                break;
            }
        }
        if let Ok(mut guard) = self.fallback_cache.write() {
            guard.insert(key, found);
        }
        found
    }
}

fn is_excluded_fallback_face(face: &fontdb::FaceInfo) -> bool {
    face.families.iter().any(|(name, _)| {
        let lower = name.to_ascii_lowercase();
        lower.contains("lastresort")
            || lower.contains("emoji")
            || lower.contains("dingbat")
            || lower.contains("wingding")
            || lower.contains("webding")
    })
}

fn kerning_px(
    face: &ttf_parser::Face<'_>,
    left: ttf_parser::GlyphId,
    right: ttf_parser::GlyphId,
    font_scale: f64,
) -> f64 {
    if let Some(kern) = face.tables().kern {
        for subtable in kern.subtables {
            if subtable.horizontal && !subtable.variable {
                if let Some(k) = subtable.glyphs_kerning(left, right) {
                    return k as f64 * font_scale;
                }
            }
        }
    }
    0.0
}

struct GlyphOutlineBuilder {
    origin_x: f64,
    baseline_y: f64,
    scale: f64,
    segments: Vec<PathSegment>,
}

impl ttf_parser::OutlineBuilder for GlyphOutlineBuilder {
    fn move_to(&mut self, x: f32, y: f32) {
        self.segments.push(PathSegment::M(
            self.origin_x + x as f64 * self.scale,
            self.baseline_y - y as f64 * self.scale,
        ));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.segments.push(PathSegment::L(
            self.origin_x + x as f64 * self.scale,
            self.baseline_y - y as f64 * self.scale,
        ));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.segments.push(PathSegment::Q(
            self.origin_x + x1 as f64 * self.scale,
            self.baseline_y - y1 as f64 * self.scale,
            self.origin_x + x as f64 * self.scale,
            self.baseline_y - y as f64 * self.scale,
        ));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.segments.push(PathSegment::C(
            self.origin_x + x1 as f64 * self.scale,
            self.baseline_y - y1 as f64 * self.scale,
            self.origin_x + x2 as f64 * self.scale,
            self.baseline_y - y2 as f64 * self.scale,
            self.origin_x + x as f64 * self.scale,
            self.baseline_y - y as f64 * self.scale,
        ));
    }

    fn close(&mut self) {
        self.segments.push(PathSegment::Z);
    }
}

fn stroke_segment_quad(a: (f64, f64), b: (f64, f64), half: f64, extend_caps: bool) -> Subpath {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len = dx.hypot(dy).max(1e-9);
    let ux = dx / len;
    let uy = dy / len;
    let nx = -uy * half;
    let ny = ux * half;
    let ext = if extend_caps { half } else { 0.0 };
    let sx = a.0 - ux * ext;
    let sy = a.1 - uy * ext;
    let ex = b.0 + ux * ext;
    let ey = b.1 + uy * ext;
    Subpath {
        points: vec![
            (sx + nx, sy + ny),
            (ex + nx, ey + ny),
            (ex - nx, ey - ny),
            (sx - nx, sy - ny),
        ],
        closed: true,
    }
}

#[derive(Debug, Clone)]
struct Subpath {
    points: Vec<(f64, f64)>,
    closed: bool,
}

fn flatten_subpaths(segments: &[PathSegment]) -> Vec<Subpath> {
    let mut result = Vec::new();
    let mut current: Vec<(f64, f64)> = Vec::new();
    let mut cur = (0.0, 0.0);
    let mut start = (0.0, 0.0);

    for seg in segments {
        match *seg {
            PathSegment::M(x, y) => {
                if current.len() >= 2 {
                    result.push(Subpath {
                        points: std::mem::take(&mut current),
                        closed: false,
                    });
                } else {
                    current.clear();
                }
                cur = (x, y);
                start = cur;
                current.push(cur);
            }
            PathSegment::L(x, y) => {
                cur = (x, y);
                current.push(cur);
            }
            PathSegment::Q(x1, y1, x2, y2) => {
                flatten_quad(cur, (x1, y1), (x2, y2), 0, &mut current);
                cur = (x2, y2);
            }
            PathSegment::C(x1, y1, x2, y2, x3, y3) => {
                flatten_cubic(cur, (x1, y1), (x2, y2), (x3, y3), 0, &mut current);
                cur = (x3, y3);
            }
            PathSegment::Z => {
                if current.len() >= 2 {
                    result.push(Subpath {
                        points: std::mem::take(&mut current),
                        closed: true,
                    });
                } else {
                    current.clear();
                }
                cur = start;
            }
        }
    }
    if current.len() >= 2 {
        result.push(Subpath {
            points: current,
            closed: false,
        });
    }
    result
}

fn flatten_quad(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    depth: u8,
    out: &mut Vec<(f64, f64)>,
) {
    let mx = (p0.0 + p2.0) * 0.5;
    let my = (p0.1 + p2.1) * 0.5;
    let err = (p1.0 - mx).hypot(p1.1 - my);
    if depth >= 9 || err < 0.25 {
        out.push(p2);
        return;
    }
    let q0 = ((p0.0 + p1.0) * 0.5, (p0.1 + p1.1) * 0.5);
    let q1 = ((p1.0 + p2.0) * 0.5, (p1.1 + p2.1) * 0.5);
    let mid = ((q0.0 + q1.0) * 0.5, (q0.1 + q1.1) * 0.5);
    flatten_quad(p0, q0, mid, depth + 1, out);
    flatten_quad(mid, q1, p2, depth + 1, out);
}

fn flatten_cubic(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
    depth: u8,
    out: &mut Vec<(f64, f64)>,
) {
    let dx = p3.0 - p0.0;
    let dy = p3.1 - p0.1;
    let d1 = ((p1.0 - p3.0) * dy - (p1.1 - p3.1) * dx).abs();
    let d2 = ((p2.0 - p3.0) * dy - (p2.1 - p3.1) * dx).abs();
    let len2 = dx * dx + dy * dy;
    let flat = if len2 < 1e-9 {
        (p1.0 - p0.0).hypot(p1.1 - p0.1) + (p2.0 - p0.0).hypot(p2.1 - p0.1) < 0.25
    } else {
        (d1 + d2) * (d1 + d2) < 0.0625 * len2
    };
    if depth >= 9 || flat {
        out.push(p3);
        return;
    }
    let m01 = ((p0.0 + p1.0) * 0.5, (p0.1 + p1.1) * 0.5);
    let m12 = ((p1.0 + p2.0) * 0.5, (p1.1 + p2.1) * 0.5);
    let m23 = ((p2.0 + p3.0) * 0.5, (p2.1 + p3.1) * 0.5);
    let m012 = ((m01.0 + m12.0) * 0.5, (m01.1 + m12.1) * 0.5);
    let m123 = ((m12.0 + m23.0) * 0.5, (m12.1 + m23.1) * 0.5);
    let mid = ((m012.0 + m123.0) * 0.5, (m012.1 + m123.1) * 0.5);
    flatten_cubic(p0, m01, m012, mid, depth + 1, out);
    flatten_cubic(mid, m123, m23, p3, depth + 1, out);
}

/// The zlib level of the PNG data. For these pictures (glyphs on a plain
/// background), the fastest level already gives smaller files than JSesh's,
/// and the stronger ones cost several times more time for a third less.
const PNG_COMPRESSION_LEVEL: u8 = 1;

/// Encode `rgba` (8 bits per channel, rows top to bottom) as an RGBA PNG.
///
/// The rows are not filtered: on glyphs drawn on a plain background, the
/// PNG filters make the data larger and slower to compress.
fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let stride = width as usize * 4;
    let mut raw = Vec::with_capacity((stride + 1) * height as usize);
    for row in rgba.chunks_exact(stride.max(1)).take(height as usize) {
        raw.push(0); // Filter: None
        raw.extend_from_slice(row);
    }
    let zlib = miniz_oxide::deflate::compress_to_vec_zlib(&raw, PNG_COMPRESSION_LEVEL);

    let mut png = Vec::with_capacity(zlib.len() + 64);
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 6; // color type RGBA
    ihdr[10] = 0;
    ihdr[11] = 0;
    ihdr[12] = 0;
    write_png_chunk(&mut png, b"IHDR", &ihdr);
    write_png_chunk(&mut png, b"IDAT", &zlib);
    write_png_chunk(&mut png, b"IEND", &[]);
    png
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let mut crc = 0xFFFF_FFFFu32;
    crc = crc32_update(crc, chunk_type);
    crc = crc32_update(crc, data);
    out.extend_from_slice(&(!crc).to_be_bytes());
}

/// The CRC-32 table of PNG (polynomial 0xEDB88320), one entry per byte.
const CRC32_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        table[n] = c;
        n += 1;
    }
    table
};

fn crc32_update(mut crc: u32, bytes: &[u8]) -> u32 {
    for &b in bytes {
        crc = CRC32_TABLE[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc
}

// ============================================================
// Pure-Rust PDF 1.4 Writer
// ============================================================

const PDF_SUBJECT_CONTENT_TYPE_HEADER: &str = "Content-type: application/jsesh2007\n\n";

fn render_laid_out_to_pdf(
    laid_out: &LaidOutText<'_>,
    options: &PdfExportOptions,
    default_mdc: Option<&str>,
) -> Vec<u8> {
    let page_spec = laid_out.style.geometry.page;
    let paginated = !options.encapsulated
        && (options.paginated || page_spec.is_paginated())
        && page_spec.is_paginated();
    let scene = SceneCollector::collect_pdf_scene(laid_out, !paginated, false);
    let scale = match options.cadrat_height {
        Some(h) if laid_out.style.geometry.standard_sign_height > 0.0 => {
            h / laid_out.style.geometry.standard_sign_height
        }
        _ => options.scale,
    }
    .max(0.05);

    let pad = (options.padding - 1.0).max(0.0) * scale;

    let (page_w, page_h, page_streams) = if paginated {
        let pw = page_spec.page_width * scale;
        let ph = page_spec.page_height * scale;
        let stride = page_spec.page_stride();
        let total_pages = page_spec.page_count(laid_out.view.height);
        let mut streams = Vec::with_capacity(total_pages);
        for page_idx in 0..total_pages {
            let y_offset = page_idx as f64 * stride;
            let mut decs = page_decoration_commands(laid_out, page_idx + 1, y_offset);
            if options.show_page_numbers
                && laid_out.style.geometry.page_decoration.number_position == PageTextPosition::None
            {
                decs.push(page_number_command(
                    page_idx + 1,
                    page_spec.page_width,
                    page_spec.page_height,
                    scale,
                    0.0,
                    -y_offset * scale,
                ));
            }
            streams.push(build_pdf_page_stream(
                &scene,
                &decs,
                pw,
                ph,
                scale,
                0.0,
                -y_offset * scale,
                true,
                options.background.then(|| Rgba::parse(&laid_out.style.painting.background_color)),
            ));
        }
        (pw, ph, streams)
    } else if options.encapsulated {
        let pw = (scene.width * scale + pad * 2.0).max(1.0);
        let ph = (scene.height * scale + pad * 2.0).max(1.0);
        let stream = build_pdf_page_stream(
            &scene,
            &[],
            pw,
            ph,
            scale,
            pad,
            pad,
            false,
            options.background.then(|| Rgba::parse(&laid_out.style.painting.background_color)),
        );
        (pw, ph, vec![stream])
    } else {
        let (base_w, base_h) = options.page_size.dimensions();
        let pw = base_w * scale;
        let ph = base_h * scale;
        let margin = 32.0 * scale;
        let mut page_starts = vec![0.0];
        let mut breaks = scene.page_break_ranges.clone();
        breaks.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, end) in breaks {
            if end > page_starts.last().copied().unwrap_or_default() + f64::EPSILON
                && end < scene.height
            {
                page_starts.push(end);
            }
        }
        let streams = page_starts
            .iter()
            .enumerate()
            .map(|(index, page_start)| {
                let tx = margin;
                let ty = margin - page_start * scale;
                let page_number = options
                    .show_page_numbers
                    .then(|| page_number_command(index + 1, base_w, base_h, scale, tx, ty));
                let commands = page_number.into_iter().collect::<Vec<_>>();
                build_pdf_page_stream(
                    &scene,
                    &commands,
                    pw,
                    ph,
                    scale,
                    tx,
                    ty,
                    true,
                    options.background.then(|| {
                        Rgba::parse(&laid_out.style.painting.background_color)
                    }),
                )
            })
            .collect();
        (pw, ph, streams)
    };

    let subject = options
        .embed_mdc
        .then(|| options.mdc_source.as_deref().or(default_mdc))
        .flatten()
        .filter(|mdc| !mdc.is_empty())
        .map(|mdc| format!("{PDF_SUBJECT_CONTENT_TYPE_HEADER}{mdc}"));

    assemble_pdf(
        page_w,
        page_h,
        &page_streams,
        options.title.as_deref(),
        options.author.as_deref(),
        options.keywords.as_deref(),
        subject.as_deref(),
    )
}

fn render_laid_out_to_eps(laid_out: &LaidOutText<'_>, options: &EpsExportOptions) -> String {
    let scene = SceneCollector::collect(laid_out);
    let scale = match options.cadrat_height {
        Some(h) if laid_out.style.geometry.standard_sign_height > 0.0 => {
            h / laid_out.style.geometry.standard_sign_height
        }
        _ => options.scale,
    }
    .max(0.05);

    let pad = (options.padding - 1.0).max(0.0) * scale;
    let page_w = (scene.width * scale + pad * 2.0).max(1.0);
    let page_h = (scene.height * scale + pad * 2.0).max(1.0);
    let bbox_w = page_w.ceil() as i64;
    let bbox_h = page_h.ceil() as i64;

    let mut eps = String::new();
    eps.push_str("%!PS-Adobe-3.0 EPSF-3.0\n");
    eps.push_str("%%Creator: jsesh-rust\n");
    if let Some(title) = options.title.as_deref().filter(|t| !t.is_empty()) {
        let safe_title = title.replace(['\r', '\n'], " ");
        eps.push_str(&format!("%%Title: {safe_title}\n"));
    }
    eps.push_str(&format!("%%BoundingBox: 0 0 {bbox_w} {bbox_h}\n"));
    eps.push_str(&format!(
        "%%HiResBoundingBox: 0 0 {} {}\n",
        pdf_num(page_w),
        pdf_num(page_h)
    ));
    eps.push_str("%%LanguageLevel: 2\n%%Pages: 1\n%%EndComments\n");
    eps.push_str("gsave\n/m {moveto} bind def\n/l {lineto} bind def\n/c {curveto} bind def\n/h {closepath} bind def\n");

    if options.background {
        let bg = Rgba::parse(&laid_out.style.painting.background_color);
        if bg.a > 0 {
            eps.push_str(&format!(
                "{} {} {} setrgbcolor 0 0 {} {} rectfill\n",
                pdf_num(bg.r as f64 / 255.0),
                pdf_num(bg.g as f64 / 255.0),
                pdf_num(bg.b as f64 / 255.0),
                pdf_num(page_w),
                pdf_num(page_h)
            ));
        }
    }

    let to_eps_xy = |x: f64, y: f64| -> (f64, f64) {
        let px = pad + x * scale;
        let py = page_h - (pad + y * scale);
        (px, py)
    };

    for cmd in &scene.commands {
        match cmd {
            DrawCmd::FillPath {
                segments,
                color,
                even_odd,
            } => {
                if color.a == 0 || segments.is_empty() {
                    continue;
                }
                eps.push_str(&format!(
                    "newpath\n{} {} {} setrgbcolor\n",
                    pdf_num(color.r as f64 / 255.0),
                    pdf_num(color.g as f64 / 255.0),
                    pdf_num(color.b as f64 / 255.0)
                ));
                write_pdf_path(&mut eps, segments, &to_eps_xy);
                eps.push_str(if *even_odd { "eofill\n" } else { "fill\n" });
            }
            DrawCmd::StrokePath {
                segments,
                color,
                width,
                cap_square,
                dashed,
                ..
            } => {
                if color.a == 0 || segments.is_empty() {
                    continue;
                }
                eps.push_str(&format!(
                    "gsave\n{} {} {} setrgbcolor {} setlinewidth {} setlinecap 0 setlinejoin\n",
                    pdf_num(color.r as f64 / 255.0),
                    pdf_num(color.g as f64 / 255.0),
                    pdf_num(color.b as f64 / 255.0),
                    pdf_num((*width * scale).max(0.1)),
                    if *cap_square { 2 } else { 0 }
                ));
                if let Some((on, off)) = dashed {
                    eps.push_str(&format!(
                        "[{} {}] 0 setdash\n",
                        pdf_num(on * scale),
                        pdf_num(off * scale)
                    ));
                }
                eps.push_str("newpath\n");
                write_pdf_path(&mut eps, segments, &to_eps_xy);
                eps.push_str("stroke\ngrestore\n");
            }
            DrawCmd::Text {
                text,
                x,
                y,
                size,
                bold,
                italic,
                color,
                ..
            } => {
                if color.a == 0 || text.trim().is_empty() {
                    continue;
                }
                let (px, py) = to_eps_xy(*x, *y);
                let font_name = match (*bold, *italic) {
                    (true, _) => "/Times-Bold",
                    (false, true) => "/Times-Italic",
                    _ => "/Times-Roman",
                };
                eps.push_str(&format!(
                    "gsave\n{} {} {} setrgbcolor\n{font_name} findfont {} scalefont setfont\n{} {} m ({}) show\ngrestore\n",
                    pdf_num(color.r as f64 / 255.0),
                    pdf_num(color.g as f64 / 255.0),
                    pdf_num(color.b as f64 / 255.0),
                    pdf_num((*size * scale).max(1.0)),
                    pdf_num(px),
                    pdf_num(py),
                    pdf_escape_text(text)
                ));
            }
        }
    }

    eps.push_str("grestore\n%%Trailer\n%%EOF\n");
    eps
}

/// Draws a text as JSesh 7.11's `SelectionExporter` does: a picture the size
/// of the scaled view, cleared to white, then the view drawn at the export
/// scale. Strokes are given to the format as strokes: EMF and PICT turn them
/// into outlines (`BasicStroke.createStrokedShape`), WMF draws them with a
/// pen.
fn render_laid_out_to_metafile(
    laid_out: &LaidOutText<'_>,
    format: ExportFormat,
    options: &MetafileExportOptions,
    comment: &str,
    trace: Option<std::rc::Rc<std::cell::RefCell<String>>>,
) -> Vec<u8> {
    use crate::awt_geom::stroker::{CAP_BUTT, CAP_SQUARE};
    use crate::awt_geom::{WIND_EVEN_ODD, WIND_NON_ZERO};
    use crate::metafile::{
        EmfGraphics, MetafileGraphics, PictGraphics, Rgb, Shape, Stroke, WmfGraphics,
    };

    let scene = SceneCollector::collect(laid_out);
    let scale = match options.cadrat_height {
        Some(h) if laid_out.style.geometry.standard_sign_height > 0.0 => {
            h / laid_out.style.geometry.standard_sign_height
        }
        _ => options.scale,
    }
    .max(0.05);
    let width = scene.width * scale;
    let height = scene.height * scale;
    let mut g: Box<dyn MetafileGraphics> = match format {
        ExportFormat::Emf => Box::new(EmfGraphics::new(width, height, Some("JSesh"), Some(comment))),
        ExportFormat::Wmf => Box::new(WmfGraphics::new(width, height)),
        _ => Box::new(PictGraphics::new()),
    };
    if let Some(log) = trace {
        log.borrow_mut().push_str(&format!(
            "N {} {width:?} {height:?} {}\n",
            format.extension(),
            comment.bytes().map(|b| format!("{b:02x}")).collect::<String>()
        ));
        g = Box::new(crate::metafile::Recorder::new(g, log));
    }
    let rgb = |c: Rgba| Rgb::new(c.r, c.g, c.b);
    g.set_color(rgb(Rgba::parse(&laid_out.style.painting.black_color)));
    g.set_background(Rgb::WHITE);
    g.clear_rect(0, 0, width as i32 + 1, height as i32 + 1);
    g.scale(scale, scale);

    for cmd in &scene.commands {
        match cmd {
            DrawCmd::FillPath {
                segments,
                color,
                even_odd,
            } => {
                if color.a == 0 || segments.is_empty() {
                    continue;
                }
                let segs = awt_segments(segments);
                g.set_color(rgb(*color));
                g.fill(&Shape::Path {
                    segments: &segs,
                    winding_rule: if *even_odd { WIND_EVEN_ODD } else { WIND_NON_ZERO },
                });
            }
            DrawCmd::StrokePath {
                segments,
                color,
                width,
                cap_square,
                dashed,
                ..
            } => {
                if color.a == 0 || segments.is_empty() {
                    continue;
                }
                let mut segs = awt_segments(segments);
                if let Some((on, off)) = dashed {
                    segs = dash_segments(&segs, *on, *off);
                }
                g.set_color(rgb(*color));
                g.set_stroke(Stroke {
                    width: *width as f32,
                    cap: if *cap_square { CAP_SQUARE } else { CAP_BUTT },
                });
                g.draw(&Shape::Path {
                    segments: &segs,
                    winding_rule: WIND_NON_ZERO,
                });
            }
            DrawCmd::Text {
                text,
                x,
                y,
                size,
                family,
                bold,
                italic,
                color,
            } => {
                if *size <= 0.5 || color.a == 0 || text.is_empty() {
                    continue;
                }
                let (outline, fallback) = text_outline(text, *x, *y, *size, family, *bold, *italic);
                let mut segs = awt_segments(&outline);
                for sub in &fallback {
                    for (i, &(px, py)) in sub.points.iter().enumerate() {
                        segs.push(awt_segment(
                            if i == 0 {
                                crate::awt_geom::curve::SEG_MOVETO
                            } else {
                                crate::awt_geom::curve::SEG_LINETO
                            },
                            &[px, py],
                        ));
                    }
                    segs.push(awt_segment(crate::awt_geom::curve::SEG_CLOSE, &[]));
                }
                if segs.is_empty() {
                    continue;
                }
                g.set_color(rgb(*color));
                g.fill(&Shape::Path {
                    segments: &segs,
                    winding_rule: WIND_NON_ZERO,
                });
            }
        }
    }
    g.finish()
}

fn awt_segment(kind: i32, coords: &[f64]) -> crate::awt_geom::Segment {
    let mut c = [0.0; 6];
    c[..coords.len()].copy_from_slice(coords);
    crate::awt_geom::Segment { kind, coords: c }
}

/// A path as `Path2D.Double.getPathIterator(null)` gives it, once built
/// with `moveTo`, `lineTo`… (which drops a `moveTo` followed by another one,
/// and a repeated `closePath`).
fn awt_segments(segments: &[PathSegment]) -> Vec<crate::awt_geom::Segment> {
    let mut path = crate::awt_geom::Path2D::new_double(crate::awt_geom::WIND_NON_ZERO);
    for s in segments {
        let _ = match *s {
            PathSegment::M(x, y) => {
                path.move_to(x, y);
                Ok(())
            }
            PathSegment::L(x, y) => path.line_to(x, y),
            PathSegment::Q(a, b, x, y) => path.quad_to(a, b, x, y),
            PathSegment::C(a, b, c, d, x, y) => path.curve_to(a, b, c, d, x, y),
            PathSegment::Z => path.close_path(),
        };
    }
    path.segments()
}


/// Cuts a path into dashes `on` long, `off` apart (curves flattened first),
/// as a `BasicStroke` dash array `{on, off}` would.
fn dash_segments(
    segments: &[crate::awt_geom::Segment],
    on: f64,
    off: f64,
) -> Vec<crate::awt_geom::Segment> {
    use crate::awt_geom::curve::{SEG_CLOSE, SEG_LINETO, SEG_MOVETO};
    if on <= 0.0 || off < 0.0 {
        return segments.to_vec();
    }
    let flat = crate::awt_geom::path::flatten(segments, 0.05, 10);
    let mut out = Vec::new();
    let (mut cx, mut cy, mut sx, mut sy) = (0.0, 0.0, 0.0, 0.0);
    // Position in the dash pattern, and whether the pen is down.
    let mut phase = 0.0;
    let mut drawing = true;
    let mut pen_at: Option<(f64, f64)> = None;
    for seg in &flat {
        let (tx, ty) = match seg.kind {
            SEG_MOVETO => {
                cx = seg.coords[0];
                cy = seg.coords[1];
                sx = cx;
                sy = cy;
                phase = 0.0;
                drawing = true;
                pen_at = None;
                continue;
            }
            SEG_LINETO => (seg.coords[0], seg.coords[1]),
            SEG_CLOSE => (sx, sy),
            _ => continue,
        };
        let len = ((tx - cx).powi(2) + (ty - cy).powi(2)).sqrt();
        let mut done = 0.0;
        while done < len {
            let period = if drawing { on } else { off };
            let step = (period - phase).min(len - done);
            let t0 = done / len;
            let t1 = (done + step) / len;
            if drawing {
                let a = (cx + (tx - cx) * t0, cy + (ty - cy) * t0);
                let b = (cx + (tx - cx) * t1, cy + (ty - cy) * t1);
                if pen_at != Some(a) {
                    out.push(awt_segment(SEG_MOVETO, &[a.0, a.1]));
                }
                out.push(awt_segment(SEG_LINETO, &[b.0, b.1]));
                pen_at = Some(b);
            }
            done += step;
            phase += step;
            if phase >= period {
                phase = 0.0;
                drawing = !drawing;
                if !drawing {
                    pen_at = None;
                }
            }
        }
        cx = tx;
        cy = ty;
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn build_pdf_page_stream(
    scene: &Scene,
    extra_commands: &[DrawCmd],
    page_w: f64,
    page_h: f64,
    scale: f64,
    tx: f64,
    ty: f64,
    clip_to_page: bool,
    background: Option<Rgba>,
) -> (Vec<u8>, Vec<(String, f64)>) {
    let mut s = String::new();
    let mut gs_entries: Vec<(String, f64)> = Vec::new();
    let mut alpha_map: HashMap<u8, String> = HashMap::new();

    let mut gs_for_alpha = |a: u8| -> Option<String> {
        if a == 255 {
            return None;
        }
        if let Some(name) = alpha_map.get(&a) {
            return Some(name.clone());
        }
        let name = format!("GS{}", gs_entries.len() + 1);
        gs_entries.push((name.clone(), a as f64 / 255.0));
        alpha_map.insert(a, name.clone());
        Some(name)
    };

    if let Some(bg) = background {
        if bg.a > 0 {
            s.push_str(&format!(
                "{} {} {} rg 0 0 {} {} re f\n",
                pdf_num(bg.r as f64 / 255.0),
                pdf_num(bg.g as f64 / 255.0),
                pdf_num(bg.b as f64 / 255.0),
                pdf_num(page_w),
                pdf_num(page_h)
            ));
        }
    }

    if clip_to_page {
        s.push_str(&format!(
            "0 0 {} {} re W n\n",
            pdf_num(page_w),
            pdf_num(page_h)
        ));
    }

    let to_pdf_xy = |x: f64, y: f64| -> (f64, f64) {
        let px = tx + x * scale;
        let py = page_h - (ty + y * scale);
        (px, py)
    };

    for cmd in scene.commands.iter().chain(extra_commands.iter()) {
        match cmd {
            DrawCmd::FillPath {
                segments,
                color,
                even_odd,
            } => {
                if color.a == 0 || segments.is_empty() {
                    continue;
                }
                s.push_str("q\n");
                if let Some(gs) = gs_for_alpha(color.a) {
                    s.push_str(&format!("/{gs} gs\n"));
                }
                s.push_str(&format!(
                    "{} {} {} rg\n",
                    pdf_num(color.r as f64 / 255.0),
                    pdf_num(color.g as f64 / 255.0),
                    pdf_num(color.b as f64 / 255.0)
                ));
                write_pdf_path(&mut s, segments, &to_pdf_xy);
                s.push_str(if *even_odd { "f*\nQ\n" } else { "f\nQ\n" });
            }
            DrawCmd::StrokePath {
                segments,
                color,
                width,
                cap_square,
                dashed,
                ..
            } => {
                if color.a == 0 || segments.is_empty() {
                    continue;
                }
                s.push_str("q\n");
                if let Some(gs) = gs_for_alpha(color.a) {
                    s.push_str(&format!("/{gs} gs\n"));
                }
                s.push_str(&format!(
                    "{} {} {} RG {} w {} J 0 j 10 M\n",
                    pdf_num(color.r as f64 / 255.0),
                    pdf_num(color.g as f64 / 255.0),
                    pdf_num(color.b as f64 / 255.0),
                    pdf_num((*width * scale).max(0.1)),
                    if *cap_square { 2 } else { 0 }
                ));
                if let Some((on, off)) = dashed {
                    s.push_str(&format!(
                        "[{} {}] 0 d\n",
                        pdf_num(on * scale),
                        pdf_num(off * scale)
                    ));
                }
                write_pdf_path(&mut s, segments, &to_pdf_xy);
                s.push_str("S\nQ\n");
            }
            DrawCmd::Text {
                text,
                x,
                y,
                size,
                bold,
                italic,
                color,
                ..
            } => {
                if color.a == 0 || text.trim().is_empty() {
                    continue;
                }
                let (px, py) = to_pdf_xy(*x, *y);
                let font_key = match (*bold, *italic) {
                    (true, _) => "/F3",
                    (false, true) => "/F4",
                    _ => "/F2",
                };
                s.push_str(&format!(
                    "q\n{} {} {} rg\nBT {font_key} {} Tf 1 0 0 1 {} {} Tm ({}) Tj ET\nQ\n",
                    pdf_num(color.r as f64 / 255.0),
                    pdf_num(color.g as f64 / 255.0),
                    pdf_num(color.b as f64 / 255.0),
                    pdf_num((*size * scale).max(1.0)),
                    pdf_num(px),
                    pdf_num(py),
                    pdf_escape_text(text)
                ));
            }
        }
    }

    (s.into_bytes(), gs_entries)
}

pub(crate) fn write_pdf_path<F>(out: &mut String, segments: &[PathSegment], map_xy: &F)
where
    F: Fn(f64, f64) -> (f64, f64),
{
    let mut cx = 0.0;
    let mut cy = 0.0;
    for seg in segments {
        match *seg {
            PathSegment::M(x, y) => {
                let (px, py) = map_xy(x, y);
                out.push_str(&format!("{} {} m\n", pdf_num(px), pdf_num(py)));
                cx = x;
                cy = y;
            }
            PathSegment::L(x, y) => {
                let (px, py) = map_xy(x, y);
                out.push_str(&format!("{} {} l\n", pdf_num(px), pdf_num(py)));
                cx = x;
                cy = y;
            }
            PathSegment::Q(x1, y1, x2, y2) => {
                let c1x = cx + (2.0 / 3.0) * (x1 - cx);
                let c1y = cy + (2.0 / 3.0) * (y1 - cy);
                let c2x = x2 + (2.0 / 3.0) * (x1 - x2);
                let c2y = y2 + (2.0 / 3.0) * (y1 - y2);
                let (p1x, p1y) = map_xy(c1x, c1y);
                let (p2x, p2y) = map_xy(c2x, c2y);
                let (p3x, p3y) = map_xy(x2, y2);
                out.push_str(&format!(
                    "{} {} {} {} {} {} c\n",
                    pdf_num(p1x),
                    pdf_num(p1y),
                    pdf_num(p2x),
                    pdf_num(p2y),
                    pdf_num(p3x),
                    pdf_num(p3y)
                ));
                cx = x2;
                cy = y2;
            }
            PathSegment::C(x1, y1, x2, y2, x3, y3) => {
                let (p1x, p1y) = map_xy(x1, y1);
                let (p2x, p2y) = map_xy(x2, y2);
                let (p3x, p3y) = map_xy(x3, y3);
                out.push_str(&format!(
                    "{} {} {} {} {} {} c\n",
                    pdf_num(p1x),
                    pdf_num(p1y),
                    pdf_num(p2x),
                    pdf_num(p2y),
                    pdf_num(p3x),
                    pdf_num(p3y)
                ));
                cx = x3;
                cy = y3;
            }
            PathSegment::Z => {
                out.push_str("h\n");
            }
        }
    }
}

fn assemble_pdf(
    page_w: f64,
    page_h: f64,
    page_streams: &[(Vec<u8>, Vec<(String, f64)>)],
    title: Option<&str>,
    author: Option<&str>,
    keywords: Option<&str>,
    subject: Option<&str>,
) -> Vec<u8> {
    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let mut offsets: Vec<usize> = vec![0]; // 1-indexed objects; slot 0 unused
    let mut push_obj = |body: &[u8], out: &mut Vec<u8>| -> usize {
        let id = offsets.len();
        offsets.push(out.len());
        out.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        if !body.ends_with(b"\n") {
            out.push(b'\n');
        }
        out.extend_from_slice(b"endobj\n");
        id
    };

    // Reserve IDs: 1 = Catalog, 2 = Pages, 3..=6 = Type1 Fonts, 7 = Info.
    let num_pages = page_streams.len().max(1);
    // Java's PDF exporter always sets the Creator metadata.
    let has_info = true;
    let first_page_id = if has_info { 8 } else { 7 };
    let page_ids: Vec<usize> = (0..num_pages).map(|i| first_page_id + i * 2).collect();
    let kids = page_ids
        .iter()
        .map(|id| format!("{id} 0 R"))
        .collect::<Vec<_>>()
        .join(" ");

    push_obj(b"<< /Type /Catalog /Pages 2 0 R >>", &mut pdf);
    push_obj(
        format!("<< /Type /Pages /Kids [ {kids} ] /Count {num_pages} >>").as_bytes(),
        &mut pdf,
    );
    push_obj(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        &mut pdf,
    );
    push_obj(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman >>",
        &mut pdf,
    );
    push_obj(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Times-Bold >>",
        &mut pdf,
    );
    push_obj(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Times-Italic >>",
        &mut pdf,
    );
    let info_id = if has_info {
        let mut entries = Vec::new();
        if let Some(t) = title {
            entries.push(format!("/Title {}", pdf_encode_info_string(t)));
        }
        if let Some(a) = author {
            entries.push(format!("/Author {}", pdf_encode_info_string(a)));
        }
        if let Some(k) = keywords {
            entries.push(format!("/Keywords {}", pdf_encode_info_string(k)));
        }
        if let Some(s) = subject {
            entries.push(format!("/Subject {}", pdf_encode_info_string(s)));
        }
        entries.push("/Creator (JSesh)".to_string());
        entries.push("/Producer (jsesh-rust)".to_string());
        let info_dict = format!("<< {} >>", entries.join(" "));
        Some(push_obj(info_dict.as_bytes(), &mut pdf))
    } else {
        None
    };

    for (idx, (stream, gs_entries)) in page_streams.iter().enumerate() {
        let content_id = first_page_id + idx * 2 + 1;
        let gs_dict = if gs_entries.is_empty() {
            String::new()
        } else {
            let items = gs_entries
                .iter()
                .map(|(name, a)| format!("/{name} << /ca {} /CA {} >>", pdf_num(*a), pdf_num(*a)))
                .collect::<Vec<_>>()
                .join(" ");
            format!(" /ExtGState << {items} >>")
        };
        let page_dict = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R /F4 6 0 R >>{gs_dict} >> /Contents {content_id} 0 R >>",
            pdf_num(page_w),
            pdf_num(page_h)
        );
        push_obj(page_dict.as_bytes(), &mut pdf);

        let mut content_obj = format!("<< /Length {} >>\nstream\n", stream.len()).into_bytes();
        content_obj.extend_from_slice(stream);
        if !stream.ends_with(b"\n") {
            content_obj.push(b'\n');
        }
        content_obj.extend_from_slice(b"endstream");
        push_obj(&content_obj, &mut pdf);
    }

    let xref_offset = pdf.len();
    let total_objs = offsets.len();
    pdf.extend_from_slice(format!("xref\n0 {total_objs}\n").as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for &off in &offsets[1..] {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    let info_ref = info_id
        .map(|id| format!(" /Info {id} 0 R"))
        .unwrap_or_default();
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {total_objs} /Root 1 0 R{info_ref} >>\nstartxref\n{xref_offset}\n%%EOF\n"
        )
        .as_bytes(),
    );
    pdf
}

pub(crate) fn pdf_num(n: f64) -> String {
    let r = (n * 1000.0).round() / 1000.0;
    if r == 0.0 {
        "0".to_string()
    } else {
        let s = format!("{r:.3}");
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        if trimmed == "-0" || trimmed.is_empty() {
            "0".to_string()
        } else {
            trimmed.to_string()
        }
    }
}

fn pdf_escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let c = ascii_fallback(ch) as char;
        match c {
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\\' => out.push_str("\\\\"),
            '\r' | '\n' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

pub(crate) fn pdf_encode_info_string(text: &str) -> String {
    let is_printable_ascii = text.chars().all(|ch| {
        matches!(ch, '\n' | '\r' | '\t') || (ch.is_ascii() && (ch as u32) >= 0x20 && (ch as u32) <= 0x7E)
    });
    if is_printable_ascii {
        let mut out = String::with_capacity(text.len() + 2);
        out.push('(');
        for ch in text.chars() {
            match ch {
                '(' => out.push_str("\\("),
                ')' => out.push_str("\\)"),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                _ => out.push(ch),
            }
        }
        out.push(')');
        out
    } else {
        let mut out = String::from("<FEFF");
        for unit in text.encode_utf16() {
            out.push_str(&format!("{unit:04X}"));
        }
        out.push('>');
        out
    }
}

// ============================================================
// Pure-Rust RTF Writer (PNG \pict + Formatted Text)
// ============================================================

fn rtf_primary_font_name(family: &str, fallback: &str) -> String {
    let first = family
        .split(',')
        .next()
        .map(|s| s.trim().trim_matches(|c| c == '\'' || c == '"').trim())
        .filter(|s| !s.is_empty());
    match first {
        Some(name) => name
            .chars()
            .filter(|c| !matches!(c, '{' | '}' | '\\' | ';'))
            .collect(),
        None => fallback.to_string(),
    }
}

fn resolve_rtf_base_style(
    header_properties: &[(String, String)],
    options: &RtfExportOptions,
) -> JSeshStyle {
    let base_style = JSeshStyle::default();
    let mut style = if header_properties.is_empty() {
        base_style
    } else {
        let prefs = document_preferences_from_map(header_properties);
        apply_document_preferences(&prefs, &base_style)
    };
    if let Some(custom) = options.style.as_ref() {
        style = custom.clone();
    }
    if let Some(fp) = options.font_preferences.as_ref() {
        apply_font_preferences(fp, &mut style);
    }
    style
}

fn should_export_rtf_as_one_picture(options: &RtfExportOptions, style: &JSeshStyle) -> bool {
    options.mode == RtfExportMode::OneLargePicture
        || (options.respect_text_layout
            && (style.options.text_direction == TextDirection::RightToLeft
                || style.options.text_orientation == TextOrientation::Vertical))
}

fn render_model_to_rtf(
    text: &HieroglyphicText,
    options: &RtfExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<String, String> {
    let rtf_style = resolve_rtf_base_style(&text.metadata.header_properties, options);
    let base_font_name = rtf_primary_font_name(&rtf_style.fonts.plain_font.family, "Times New Roman");
    let translit_font_name =
        rtf_primary_font_name(&rtf_style.fonts.transliteration_font.family, "Helvetica");
    let base_fs = ((rtf_style.fonts.plain_font.size * 2.0).round() as u32).max(2);

    let mut rtf = format!(
        "{{\\rtf1\\ansi\\ansicpg1252\\deff0\\nouicompat\
         {{\\fonttbl{{\\f0\\froman {base_font_name};}}{{\\f1\\fnil {translit_font_name};}}}}\
         \\pard\\plain\\f0\\fs{base_fs} "
    );

    if should_export_rtf_as_one_picture(options, &rtf_style) {
        let png_opts = PngExportOptions {
            scale: options.png_scale,
            cadrat_height: Some(options.cadrat_height * options.png_scale),
            background: Some("#ffffff".to_string()),
            padding: 2.0,
            style: options.style.clone(),
            font_preferences: options.font_preferences.clone(),
            justified: options.justified,
            max_width: None,
            max_height: None,
            ..PngExportOptions::default()
        };
        let png = export_model_to_png_with_glyphs(text, &png_opts, glyphs)?;
        append_rtf_png(&mut rtf, &png, options.png_scale);
    } else {
        let group_mode = options.mode == RtfExportMode::GroupedCadrats;
        // Chunked RTF embeds inline pictures in standard LTR horizontal reading order.
        let mut chunk_style = rtf_style.clone();
        chunk_style.options.text_direction = TextDirection::LeftToRight;
        chunk_style.options.text_orientation = TextOrientation::Horizontal;
        let mut buffer: Vec<TopItem> = Vec::new();
        for item in &text.top_items {
            match item {
                TopItem::LineBreak(_) => {
                    flush_rtf_items(
                        &mut rtf,
                        &mut buffer,
                        &text.metadata.header_properties,
                        &chunk_style,
                        options,
                        glyphs,
                    )?;
                    rtf.push_str("\\par\n");
                }
                TopItem::PageBreak(_) => {
                    flush_rtf_items(
                        &mut rtf,
                        &mut buffer,
                        &text.metadata.header_properties,
                        &chunk_style,
                        options,
                        glyphs,
                    )?;
                    rtf.push_str("\\page\n");
                }
                TopItem::AlphabeticText(alpha) => {
                    flush_rtf_items(
                        &mut rtf,
                        &mut buffer,
                        &text.metadata.header_properties,
                        &chunk_style,
                        options,
                        glyphs,
                    )?;
                    let script_code = alpha.script.as_deref().unwrap_or("l");
                    append_rtf_alphabetic(
                        &mut rtf,
                        script_code,
                        &alpha.text,
                        Some(&rtf_style),
                        None,
                    );
                }
                other => {
                    buffer.push(other.clone());
                    if !group_mode {
                        flush_rtf_items(
                            &mut rtf,
                            &mut buffer,
                            &text.metadata.header_properties,
                            &chunk_style,
                            options,
                            glyphs,
                        )?;
                    }
                }
            }
        }
        flush_rtf_items(
            &mut rtf,
            &mut buffer,
            &text.metadata.header_properties,
            &chunk_style,
            options,
            glyphs,
        )?;
    }

    rtf.push('}');
    Ok(rtf)
}

fn flush_rtf_items(
    rtf: &mut String,
    items: &mut Vec<TopItem>,
    header_properties: &[(String, String)],
    chunk_style: &JSeshStyle,
    options: &RtfExportOptions,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<(), String> {
    if items.is_empty() {
        return Ok(());
    }
    let drained = std::mem::take(items);
    let mdc_body = drained
        .iter()
        .map(to_mdc_top_item)
        .collect::<Vec<_>>()
        .join("-");
    if mdc_body.trim().is_empty() {
        return Ok(());
    }
    let chunk_model = HieroglyphicText {
        top_items: drained,
        metadata: crate::model::ModelMetadata {
            title: None,
            author: None,
            creation_date: None,
            commentary: None,
            header_properties: header_properties.to_vec(),
        },
    };
    let png_opts = PngExportOptions {
        scale: options.png_scale,
        cadrat_height: Some(options.cadrat_height * options.png_scale),
        background: Some("#ffffff".to_string()),
        padding: 2.0,
        style: Some(chunk_style.clone()),
        font_preferences: options.font_preferences.clone(),
        justified: options.justified,
        max_width: None,
        max_height: None,
        ..PngExportOptions::default()
    };
    let png = export_model_to_png_with_glyphs(&chunk_model, &png_opts, glyphs)?;
    append_rtf_png(rtf, &png, options.png_scale);
    rtf.push(' ');
    Ok(())
}

fn append_rtf_png(rtf: &mut String, png: &[u8], scale: f64) {
    let (px_w, px_h) = read_png_dimensions(png).unwrap_or((1, 1));
    let s = scale.max(0.05);
    let goal_w = ((px_w as f64 / s) * 20.0).round().max(20.0) as u32;
    let goal_h = ((px_h as f64 / s) * 20.0).round().max(20.0) as u32;
    rtf.push_str(&format!(
        "{{\\pict\\pngblip\\picw{px_w}\\pich{px_h}\\picwgoal{goal_w}\\pichgoal{goal_h} "
    ));
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for &b in png {
        rtf.push(HEX[(b >> 4) as usize] as char);
        rtf.push(HEX[(b & 0x0F) as usize] as char);
    }
    rtf.push('}');
}

fn read_png_dimensions(png: &[u8]) -> Option<(u32, u32)> {
    if png.len() < 24 || &png[0..8] != b"\x89PNG\r\n\x1a\n" || &png[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
    let h = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
    Some((w, h))
}

fn append_rtf_alphabetic(
    rtf: &mut String,
    script_code: &str,
    text: &str,
    custom_style: Option<&JSeshStyle>,
    font_preferences: Option<&FontPreferences>,
) {
    let mut style = custom_style.cloned().unwrap_or_default();
    if let Some(fp) = font_preferences {
        apply_font_preferences(fp, &mut style);
    }
    let fonts = &style.fonts;
    let chars = alphabetic_chars_from_mdc(script_code, text, TopItemState::default());
    let rendered: String = chars
        .iter()
        .map(|c| display_string(c, fonts))
        .collect();
    let translit_fs = ((fonts.transliteration_font.size * 2.0).round() as u32).max(2);
    let translit_prefix = format!("{{\\f1\\fs{translit_fs}\\i ");
    let (prefix, suffix) = match script_code {
        "b" => ("{\\b ", "}"),
        "i" => ("{\\i ", "}"),
        "t" => (translit_prefix.as_str(), "}"),
        _ => ("", ""),
    };
    rtf.push_str(prefix);
    for ch in rendered.chars() {
        match ch {
            '\\' => rtf.push_str("\\\\"),
            '{' => rtf.push_str("\\{"),
            '}' => rtf.push_str("\\}"),
            '\n' => rtf.push_str("\\line "),
            c if c.is_ascii() => rtf.push(c),
            c => {
                let code = c as i32;
                rtf.push_str(&format!("\\u{code}?"));
            }
        }
    }
    rtf.push_str(suffix);
}

// ============================================================
// Minimal 5x7 Bitmap Font Fallback for Rasterized Text
// ============================================================

fn ascii_fallback(ch: char) -> u8 {
    if ch.is_ascii() && (ch as u8) >= 0x20 && (ch as u8) <= 0x7E {
        return ch as u8;
    }
    match ch {
        '\u{2014}' | '\u{2013}' => b'-',
        '\u{A722}' | '\u{A723}' => b'A',
        '\u{A724}' | '\u{A725}' => b'a',
        '\u{A7BC}' => b'I',
        '\u{A7BD}' => b'i',
        'Ḥ' => b'H',
        'ḥ' => b'h',
        'Ḫ' => b'H',
        'ḫ' => b'x',
        'Š' => b'S',
        'š' => b's',
        'Ḳ' => b'Q',
        'ḳ' => b'q',
        'Ṯ' => b'T',
        'ṯ' => b't',
        'Ḏ' => b'D',
        'ḏ' => b'd',
        _ => b'?',
    }
}

fn glyph_5x7(c: u8) -> [u8; 7] {
    match c {
        b'0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        b'1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        b'2' => [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F],
        b'3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        b'4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        b'5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        b'6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        b'7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        b'8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        b'9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        b'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        b'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        b'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        b'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        b'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        b'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        b'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        b'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        b'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        b'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        b'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        b'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        b'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        b'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        b'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        b'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        b'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        b'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        b'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        b'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        b'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        b'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        b'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        b'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        b'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        b'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        b'a' => [0x00, 0x00, 0x0E, 0x01, 0x0F, 0x11, 0x0F],
        b'b' => [0x10, 0x10, 0x1E, 0x11, 0x11, 0x11, 0x1E],
        b'c' => [0x00, 0x00, 0x0F, 0x10, 0x10, 0x10, 0x0F],
        b'd' => [0x01, 0x01, 0x0F, 0x11, 0x11, 0x11, 0x0F],
        b'e' => [0x00, 0x00, 0x0E, 0x11, 0x1F, 0x10, 0x0E],
        b'f' => [0x06, 0x08, 0x1E, 0x08, 0x08, 0x08, 0x08],
        b'g' => [0x00, 0x00, 0x0F, 0x11, 0x0F, 0x01, 0x0E],
        b'h' => [0x10, 0x10, 0x1E, 0x11, 0x11, 0x11, 0x11],
        b'i' => [0x04, 0x00, 0x0C, 0x04, 0x04, 0x04, 0x0E],
        b'j' => [0x02, 0x00, 0x06, 0x02, 0x02, 0x12, 0x0C],
        b'k' => [0x10, 0x10, 0x12, 0x14, 0x18, 0x14, 0x12],
        b'l' => [0x0C, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        b'm' => [0x00, 0x00, 0x1A, 0x15, 0x15, 0x11, 0x11],
        b'n' => [0x00, 0x00, 0x1E, 0x11, 0x11, 0x11, 0x11],
        b'o' => [0x00, 0x00, 0x0E, 0x11, 0x11, 0x11, 0x0E],
        b'p' => [0x00, 0x00, 0x1E, 0x11, 0x1E, 0x10, 0x10],
        b'q' => [0x00, 0x00, 0x0F, 0x11, 0x0F, 0x01, 0x01],
        b'r' => [0x00, 0x00, 0x16, 0x19, 0x10, 0x10, 0x10],
        b's' => [0x00, 0x00, 0x0F, 0x10, 0x0E, 0x01, 0x1E],
        b't' => [0x08, 0x08, 0x1E, 0x08, 0x08, 0x09, 0x06],
        b'u' => [0x00, 0x00, 0x11, 0x11, 0x11, 0x13, 0x0D],
        b'v' => [0x00, 0x00, 0x11, 0x11, 0x11, 0x0A, 0x04],
        b'w' => [0x00, 0x00, 0x11, 0x11, 0x15, 0x15, 0x0A],
        b'x' => [0x00, 0x00, 0x11, 0x0A, 0x04, 0x0A, 0x11],
        b'y' => [0x00, 0x00, 0x11, 0x11, 0x0F, 0x01, 0x0E],
        b'z' => [0x00, 0x00, 0x1F, 0x02, 0x04, 0x08, 0x1F],
        b'.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        b',' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x08],
        b':' => [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00],
        b'-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        b'_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F],
        b'[' => [0x0E, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0E],
        b']' => [0x0E, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0E],
        b'<' => [0x02, 0x04, 0x08, 0x10, 0x08, 0x04, 0x02],
        b'>' => [0x08, 0x04, 0x02, 0x01, 0x02, 0x04, 0x08],
        b'{' => [0x06, 0x08, 0x08, 0x10, 0x08, 0x08, 0x06],
        b'}' => [0x0C, 0x02, 0x02, 0x01, 0x02, 0x02, 0x0C],
        b'|' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        b'\'' => [0x04, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00],
        b'(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        b')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        b'?' => [0x0E, 0x11, 0x02, 0x04, 0x04, 0x00, 0x04],
        b'!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        b'/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        _ => [0x1F, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1F],
    }
}

#[cfg(test)]
mod eps_tests {
    use super::*;

    #[test]
    fn exports_valid_eps_vector_output() {
        let eps = export_to_eps(
            "A1-G17",
            &EpsExportOptions {
                title: Some("Test EPS".to_string()),
                background: true,
                ..EpsExportOptions::default()
            },
        )
        .unwrap();
        assert!(eps.starts_with("%!PS-Adobe-3.0 EPSF-3.0"));
        assert!(eps.contains("%%Title: Test EPS"));
        assert!(eps.contains("%%BoundingBox: 0 0 "));
        assert!(eps.contains("rectfill"));
        assert!(eps.contains("fill") || eps.contains("eofill"));
        assert!(eps.ends_with("%%EOF\n"));
        let bytes = export_mdc("A1", ExportFormat::Eps, &ExportOptions::default()).unwrap();
        assert!(bytes.starts_with(b"%!PS-Adobe-3.0 EPSF-3.0"));
    }
}

#[cfg(test)]
mod png_tests {
    use super::*;

    /// Decodes an RGBA PNG written by [`encode_png_rgba`], checking each
    /// chunk's CRC, and returns its width, height and pixels.
    fn decode(png: &[u8]) -> (u32, u32, Vec<u8>) {
        assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");
        let (mut pos, mut width, mut height, mut idat) = (8, 0, 0, Vec::new());
        while pos < png.len() {
            let len = u32::from_be_bytes(png[pos..pos + 4].try_into().unwrap()) as usize;
            let kind = &png[pos + 4..pos + 8];
            let data = &png[pos + 8..pos + 8 + len];
            let crc = u32::from_be_bytes(png[pos + 8 + len..pos + 12 + len].try_into().unwrap());
            assert_eq!(!crc32_update(crc32_update(0xFFFF_FFFF, kind), data), crc);
            match kind {
                b"IHDR" => {
                    width = u32::from_be_bytes(data[0..4].try_into().unwrap());
                    height = u32::from_be_bytes(data[4..8].try_into().unwrap());
                    assert_eq!(&data[8..10], &[8, 6]);
                }
                b"IDAT" => idat.extend_from_slice(data),
                _ => {}
            }
            pos += 12 + len;
        }
        let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&idat).unwrap();
        let stride = width as usize * 4;
        let mut pixels = vec![0u8; stride * height as usize];
        for y in 0..height as usize {
            let filter = raw[y * (stride + 1)];
            let line = &raw[y * (stride + 1) + 1..(y + 1) * (stride + 1)];
            assert_eq!(filter, 0, "rows are not filtered");
            pixels[y * stride..(y + 1) * stride].copy_from_slice(line);
        }
        (width, height, pixels)
    }

    #[test]
    fn crc_matches_the_png_specification() {
        // The CRC of the IEND chunk type, as in every PNG file.
        assert_eq!(!crc32_update(0xFFFF_FFFF, b"IEND"), 0xAE42_6082);
    }

    #[test]
    fn encoded_pixels_decode_unchanged() {
        let (w, h) = (37u32, 23u32);
        let pixels: Vec<u8> = (0..w * h * 4)
            .map(|i| ((i * 7919) % 251) as u8 ^ if i % 13 == 0 { 0xFF } else { 0 })
            .collect();
        assert_eq!(decode(&encode_png_rgba(w, h, &pixels)), (w, h, pixels));
    }

    #[test]
    fn exported_text_is_compressed() {
        let png = export_to_png("A1-G17-<-N5->", &PngExportOptions::default()).unwrap();
        let (w, h, pixels) = decode(&png);
        assert_eq!(pixels.len(), (w * h * 4) as usize);
        assert!(pixels.chunks(4).any(|p| p[0] < 128), "some glyph pixels");
        assert!(png.len() * 4 < pixels.len(), "{} bytes for {} pixels", png.len(), w * h);
    }
}
