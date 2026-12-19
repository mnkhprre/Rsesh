//! Phase 4 rendering, layout, optical insertion, and SVG output.

pub mod cartouches;
pub mod geometry;
pub mod glyph_drawer;
pub mod insert;
pub mod layout;
pub mod path;
pub mod sign_annotations;
pub mod style;
pub mod svg;
pub mod svg_writer;
pub mod symbols;
pub mod text;
pub mod view;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;

use crate::document_preferences::document_preferences_from_map;
use crate::embedded_signs::embedded_signs_from_map;
use crate::glyphs::{FileGlyphProvider, GlyphIndex, GlyphProvider, GlyphShape};
use crate::io::parse_jsesh_header;
use crate::mdcreader::{parse_mdc_structural_with_options, MdcDialect};
use crate::model::{HieroglyphicText, ModelError, ModelResult};
use crate::render::glyph_drawer::{EmbeddedGlyphOverlay, HieroglyphDrawer};
use crate::render::layout::{build_view, LayoutContext};
use crate::render::sign_annotations::{SignAnnotator, SvgSignAnnotationOptions};
use crate::render::style::{
    apply_document_preferences, apply_font_preferences, FontPreferences, JSeshStyle,
};
use crate::render::svg::{DrawContext, SignAnnotations, SvgOptions};
use crate::render::text::{InstalledTextMeasurer, TextMeasurer};
use crate::render::view::MDCView;

/// Bounding rectangle produced by [`get_mdc_bounds`] and [`get_hieroglyphic_text_bounds`],
/// matching `MDCDrawingFacade.getBounds` in Java.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RenderBounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub struct RenderOptions<'a> {
    pub glyphs: Option<&'a dyn GlyphProvider>,
    pub style: Option<JSeshStyle>,
    pub measurer: Option<&'a dyn TextMeasurer>,
    pub scale: Option<f64>,
    pub cadrat_height: Option<f64>,
    pub title: Option<String>,
    pub id_prefix: Option<String>,
    pub background: bool,
    pub attributes: Option<String>,
    pub show_kerning_marks: bool,
    pub show_tabs: bool,
    pub show_line_breaks: bool,
    pub show_zone_limits: bool,
    pub show_page_limits: bool,
    pub sign_annotations: Option<SignAnnotations<'a>>,
    pub mdc_metadata: Option<String>,
    pub font_preferences: Option<FontPreferences>,
    pub justified: Option<bool>,
    /// Whether philological brackets (`[[`, `[&`, etc.) are parsed as signs (`MDCDrawingFacade.setPhilologySign`).
    pub philology_is_sign: bool,
    /// MdC dialect used when parsing raw MdC text.
    pub dialect: MdcDialect,
    /// Draw only the top-level items meeting this rectangle (see
    /// [SvgOptions::visible_region]).
    pub visible_region: Option<crate::render::view::Rect>,
}

impl<'a> Default for RenderOptions<'a> {
    fn default() -> Self {
        Self {
            glyphs: None,
            style: None,
            measurer: None,
            scale: None,
            cadrat_height: None,
            title: None,
            id_prefix: None,
            background: false,
            attributes: None,
            show_kerning_marks: false,
            show_tabs: false,
            show_line_breaks: false,
            show_zone_limits: false,
            show_page_limits: false,
            sign_annotations: None,
            mdc_metadata: None,
            font_preferences: None,
            justified: None,
            philology_is_sign: true,
            dialect: MdcDialect::Other,
            visible_region: None,
        }
    }
}

pub struct LaidOutText<'a> {
    pub style: JSeshStyle,
    pub view: MDCView,
    pub drawer: HieroglyphDrawer<'a>,
    pub measurer: &'a dyn TextMeasurer,
}

struct FallbackGlyphProvider {
    index: GlyphIndex,
}

impl FallbackGlyphProvider {
    fn new() -> Self {
        let mut glyphs = HashMap::new();
        glyphs.insert("A1".to_string(), serde_json::json!([10.5, 18.0]));
        glyphs.insert("A2".to_string(), serde_json::json!([11.0, 18.0]));
        glyphs.insert("G17".to_string(), serde_json::json!([14.0, 18.0]));
        glyphs.insert("N5".to_string(), serde_json::json!([12.0, 12.0]));
        glyphs.insert("N35".to_string(), serde_json::json!([18.0, 4.0]));
        Self {
            index: GlyphIndex {
                format: 1,
                canonical: HashMap::new(),
                ligatures: serde_json::Value::Null,
                glyphs,
            },
        }
    }
}

impl GlyphProvider for FallbackGlyphProvider {
    fn canonical_code(&self, code: &str) -> String {
        self.index.canonical_code(code)
    }

    fn shape(&self, code: &str) -> ModelResult<GlyphShape> {
        let (w, h) = self
            .size_f64(code)
            .ok_or_else(|| ModelError::ParserError(format!("unknown glyph {code}")))?;
        Ok(GlyphShape {
            d: format!("M0 0h{w}v{h}h-{w}Z"),
            even_odd: false,
        })
    }

    fn codes(&self) -> Vec<String> {
        self.index.codes()
    }

    fn size(&self, code: &str) -> Option<(f32, f32)> {
        self.size_f64(code).map(|(w, h)| (w as f32, h as f32))
    }

    fn size_f64(&self, code: &str) -> Option<(f64, f64)> {
        self.index.size_f64(code)
    }
}

fn find_default_glyphs_dir() -> Option<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let candidates = [
        manifest_dir.join("data").join("glyphs-data"),
        PathBuf::from("data").join("glyphs-data"),
        // Development fallbacks (data generated by `jseshJsExport`).
        manifest_dir.join("public").join("glyphs-data"),
        manifest_dir
            .join("..")
            .join("jsesh-js")
            .join("packages")
            .join("glyphs")
            .join("data"),
    ];
    candidates
        .into_iter()
        .find(|p| p.join("glyph-index.json").is_file())
}

pub fn default_glyph_provider() -> &'static dyn GlyphProvider {
    static FILE_PROVIDER: OnceLock<Option<FileGlyphProvider>> = OnceLock::new();
    static FALLBACK: OnceLock<FallbackGlyphProvider> = OnceLock::new();

    if let Some(provider) = FILE_PROVIDER.get_or_init(|| {
        find_default_glyphs_dir()
            .and_then(|dir| dir.to_str().and_then(|s| FileGlyphProvider::new(s).ok()))
    }) {
        provider
    } else {
        FALLBACK.get_or_init(FallbackGlyphProvider::new)
    }
}

pub fn lay_out_model<'a>(
    text: &HieroglyphicText,
    style: JSeshStyle,
    glyphs: &'a dyn GlyphProvider,
    measurer: &'a dyn TextMeasurer,
) -> Result<LaidOutText<'a>, String> {
    let drawer = HieroglyphDrawer::new(glyphs)?;
    let ctx = LayoutContext {
        style: &style,
        drawer: &drawer,
        measurer,
    };
    let view = build_view(text, &ctx);
    Ok(LaidOutText {
        style,
        view,
        drawer,
        measurer,
    })
}

/// Lays out a text like [lay_out_model], reusing the views of a previous
/// layout of the same text for the top items an edit left unchanged (see
/// [layout::build_view_reusing]). `previous` is the view of the previous
/// layout and the record this function returned with it.
pub fn lay_out_model_reusing<'a>(
    text: &HieroglyphicText,
    style: JSeshStyle,
    glyphs: &'a dyn GlyphProvider,
    measurer: &'a dyn TextMeasurer,
    previous: Option<(MDCView, layout::TopItemViewReuse)>,
) -> Result<(LaidOutText<'a>, layout::TopItemViewReuse), String> {
    let drawer = HieroglyphDrawer::new(glyphs)?;
    let ctx = LayoutContext {
        style: &style,
        drawer: &drawer,
        measurer,
    };
    let (view, reuse) = layout::build_view_reusing(text, &ctx, previous);
    Ok((
        LaidOutText {
            style,
            view,
            drawer,
            measurer,
        },
        reuse,
    ))
}

pub fn draw_laid_out_text(laid_out: &LaidOutText<'_>, options: &RenderOptions<'_>) -> String {
    try_draw_laid_out_text(laid_out, options)
        .expect("valid sign annotation modifier configuration")
}

/// Draws as SVG a view laid out earlier with `style` (by [lay_out_model] or
/// [lay_out_model_reusing]), without laying the text out again. The editor
/// uses it to draw another part of the text when it scrolls.
pub fn draw_view_to_svg(
    view: &MDCView,
    style: &JSeshStyle,
    glyphs: &dyn GlyphProvider,
    measurer: &dyn TextMeasurer,
    options: &RenderOptions<'_>,
) -> Result<String, String> {
    let drawer = HieroglyphDrawer::new(glyphs)?;
    let scale = match options.cadrat_height {
        Some(h) => Some(h / style.geometry.standard_sign_height),
        None => options.scale,
    };
    let ctx = DrawContext {
        style,
        drawer: &drawer,
        measurer,
    };
    svg::try_draw_svg(view, &ctx, &svg_options(options, scale))
}

fn svg_options<'o>(options: &'o RenderOptions<'_>, scale: Option<f64>) -> SvgOptions<'o> {
    SvgOptions {
        scale,
        title: options.title.clone(),
        id_prefix: options.id_prefix.clone(),
        background: options.background,
        attributes: options.attributes.clone(),
        show_kerning_marks: options.show_kerning_marks,
        show_tabs: options.show_tabs,
        show_line_breaks: options.show_line_breaks,
        show_zone_limits: options.show_zone_limits,
        show_page_limits: options.show_page_limits,
        sign_annotations: options.sign_annotations.as_ref().map(|a| match a {
            SignAnnotations::Options(o) => SignAnnotations::Options(o.clone()),
            SignAnnotations::Custom(c) => SignAnnotations::Custom(*c),
        }),
        mdc_metadata: options.mdc_metadata.clone(),
        visible_region: options.visible_region,
    }
}

pub fn try_draw_laid_out_text(
    laid_out: &LaidOutText<'_>,
    options: &RenderOptions<'_>,
) -> Result<String, String> {
    let scale = match options.cadrat_height {
        Some(h) => Some(h / laid_out.style.geometry.standard_sign_height),
        None => options.scale,
    };
    let svg_opts = svg_options(options, scale);
    let ctx = DrawContext {
        style: &laid_out.style,
        drawer: &laid_out.drawer,
        measurer: laid_out.measurer,
    };
    svg::try_draw_svg(&laid_out.view, &ctx, &svg_opts)
}

fn resolve_style_for_render(
    properties: &[(String, String)],
    options: &RenderOptions<'_>,
) -> JSeshStyle {
    let base_style = JSeshStyle::default();
    let mut style = if properties.is_empty() {
        base_style
    } else {
        let prefs = document_preferences_from_map(properties);
        apply_document_preferences(&prefs, &base_style)
    };
    if let Some(custom) = &options.style {
        style = custom.clone();
    }
    if let Some(fp) = &options.font_preferences {
        apply_font_preferences(fp, &mut style);
    }
    if let Some(justified) = options.justified {
        style.options.justified = justified;
    }
    style
}

/// Computes the scaled bounding box for a laid-out text at `(x, y)` using
/// Java `MDCDrawingFacade.ViewAndBounds` dimensions.
pub fn bounds_for_laid_out(
    laid_out: &LaidOutText<'_>,
    x: f64,
    y: f64,
    options: &RenderOptions<'_>,
) -> RenderBounds {
    let scale = match options.cadrat_height {
        Some(h) if laid_out.style.geometry.standard_sign_height > 0.0 => {
            h / laid_out.style.geometry.standard_sign_height
        }
        _ => options.scale.unwrap_or(1.0),
    };
    RenderBounds {
        x,
        y,
        width: (laid_out.view.width * scale).ceil() + 2.0,
        height: (laid_out.view.height * scale).ceil() + 2.0,
    }
}

pub fn with_laid_out_hieroglyphic_text<F, R>(
    text: &HieroglyphicText,
    options: &RenderOptions<'_>,
    f: F,
) -> Result<R, String>
where
    F: FnOnce(&LaidOutText<'_>) -> Result<R, String>,
{
    let base_glyphs: &dyn GlyphProvider = match options.glyphs {
        Some(g) => g,
        None => default_glyph_provider(),
    };
    let embedded = embedded_signs_from_map(&text.metadata.header_properties);
    let embedded_opt = (!embedded.signs.is_empty()).then_some(&embedded);
    let overlay = EmbeddedGlyphOverlay::new(base_glyphs, embedded_opt);
    let style = resolve_style_for_render(&text.metadata.header_properties, options);
    let default_measurer = InstalledTextMeasurer;
    let measurer = options.measurer.unwrap_or(&default_measurer);
    let laid_out = lay_out_model(text, style, &overlay, measurer)?;
    f(&laid_out)
}

pub fn with_laid_out_mdc<F, R>(
    source: &str,
    options: &RenderOptions<'_>,
    f: F,
) -> Result<R, String>
where
    F: FnOnce(&LaidOutText<'_>) -> Result<R, String>,
{
    let (properties, _) = parse_jsesh_header(source);
    let text = parse_mdc_structural_with_options(source, options.dialect, options.philology_is_sign)
        .map_err(|e| format!("{e:?}"))?;
    let base_glyphs: &dyn GlyphProvider = match options.glyphs {
        Some(g) => g,
        None => default_glyph_provider(),
    };
    let embedded = embedded_signs_from_map(&properties);
    let embedded_opt = (!embedded.signs.is_empty()).then_some(&embedded);
    let overlay = EmbeddedGlyphOverlay::new(base_glyphs, embedded_opt);
    let style = resolve_style_for_render(&properties, options);
    let default_measurer = InstalledTextMeasurer;
    let measurer = options.measurer.unwrap_or(&default_measurer);
    let laid_out = lay_out_model(&text, style, &overlay, measurer)?;
    f(&laid_out)
}

/// Computes the bounds of a [`HieroglyphicText`] without drawing it
/// (`MDCDrawingFacade.getBounds(HieroglyphicText, x, y)`).
pub fn get_hieroglyphic_text_bounds(
    text: &HieroglyphicText,
    x: f64,
    y: f64,
    options: &RenderOptions<'_>,
) -> Result<RenderBounds, String> {
    with_laid_out_hieroglyphic_text(text, options, |laid_out| {
        Ok(bounds_for_laid_out(laid_out, x, y, options))
    })
}

/// Computes the bounds of an MdC string without drawing it
/// (`MDCDrawingFacade.getBounds(String, x, y)`).
pub fn get_mdc_bounds(
    source: &str,
    x: f64,
    y: f64,
    options: &RenderOptions<'_>,
) -> Result<RenderBounds, String> {
    with_laid_out_mdc(source, options, |laid_out| {
        Ok(bounds_for_laid_out(laid_out, x, y, options))
    })
}

pub fn render_hieroglyphic_text_to_svg(
    text: &HieroglyphicText,
    options: &RenderOptions<'_>,
) -> Result<String, String> {
    with_laid_out_hieroglyphic_text(text, options, |laid_out| {
        try_draw_laid_out_text(laid_out, options)
    })
}

pub fn render_mdc_to_svg(source: &str, options: &RenderOptions<'_>) -> Result<String, String> {
    let opts_with_defaults = RenderOptions {
        glyphs: options.glyphs,
        style: options.style.clone(),
        measurer: options.measurer,
        scale: options.scale,
        cadrat_height: options.cadrat_height,
        title: options.title.clone().or_else(|| Some(source.to_string())),
        id_prefix: options.id_prefix.clone(),
        background: options.background,
        attributes: options.attributes.clone(),
        show_kerning_marks: options.show_kerning_marks,
        show_tabs: options.show_tabs,
        show_line_breaks: options.show_line_breaks,
        show_zone_limits: options.show_zone_limits,
        show_page_limits: options.show_page_limits,
        sign_annotations: options.sign_annotations.as_ref().map(|a| match a {
            SignAnnotations::Options(o) => SignAnnotations::Options(o.clone()),
            SignAnnotations::Custom(c) => SignAnnotations::Custom(*c),
        }),
        mdc_metadata: options.mdc_metadata.clone(),
        font_preferences: options.font_preferences.clone(),
        justified: options.justified,
        philology_is_sign: options.philology_is_sign,
        dialect: options.dialect,
        visible_region: options.visible_region,
    };
    with_laid_out_mdc(source, &opts_with_defaults, |laid_out| {
        try_draw_laid_out_text(laid_out, &opts_with_defaults)
    })
}

/// Renders a parsed `HieroglyphicText` into an SVG string with `data-jsesh-code` sign annotations.
pub fn render_to_svg(text: &HieroglyphicText) -> String {
    let glyphs = default_glyph_provider();
    let measurer = InstalledTextMeasurer;
    let style = JSeshStyle::default();
    let Ok(laid_out) = lay_out_model(text, style, glyphs, &measurer) else {
        return String::new();
    };
    let options = RenderOptions {
        sign_annotations: Some(SignAnnotations::Options(SvgSignAnnotationOptions::code_only())),
        ..RenderOptions::default()
    };
    draw_laid_out_text(&laid_out, &options)
}

pub fn render_to_svg_with_annotator(
    text: &HieroglyphicText,
    annotator: &dyn SignAnnotator,
) -> String {
    let glyphs = default_glyph_provider();
    let measurer = InstalledTextMeasurer;
    let style = JSeshStyle::default();
    let Ok(laid_out) = lay_out_model(text, style, glyphs, &measurer) else {
        return String::new();
    };
    let options = RenderOptions {
        sign_annotations: Some(SignAnnotations::Custom(annotator)),
        ..RenderOptions::default()
    };
    draw_laid_out_text(&laid_out, &options)
}
