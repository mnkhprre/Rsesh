//! JSesh Rust layout & SVG rendering engine (Phase 4).
//!
//! End-to-end native pipeline:
//! `MdC / .gly` → `mdcreader::parse_mdc_model` → `glyphs::GlyphIndexProvider`
//! → `render::layout::build_view` → `render::svg::draw_svg`.

pub mod cartouches;
pub mod glyphs;
pub mod insert;
pub mod kerning_packer;
pub mod layout;
pub mod path;
pub mod style;
pub mod svg;
pub mod svg_writer;
pub mod symbols;
pub mod view;

use serde::{Deserialize, Serialize};

use crate::glyphs::GlyphIndexProvider;
use crate::mdc::document::parse_gly_document;
use crate::mdcreader::parse_mdc_model;
use crate::render::glyphs::{collect_canonical_codes, HieroglyphDrawer};
use crate::render::layout::build_view;
use crate::render::style::{JSeshStyle, ShadingMode};
use crate::render::svg::{draw_svg, SvgOptions};
use crate::render::view::{MDCView, TextDirection, TextOrientation};

/// High-level render request options passed from Tauri IPC or CLI callers.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderRequestOptions {
    #[serde(default)]
    pub direction: Option<TextDirection>,
    #[serde(default)]
    pub orientation: Option<TextOrientation>,
    #[serde(default)]
    pub cadrat_height: Option<f64>,
    #[serde(default)]
    pub line_hatching: Option<bool>,
    #[serde(default)]
    pub background: Option<bool>,
    #[serde(default)]
    pub include_metadata: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderedSvgResult {
    pub svg: String,
    pub width: f64,
    pub height: f64,
    pub top_views: usize,
    pub loaded_glyphs: usize,
}

/// Builds an `MDCView` layout tree from MdC (or `.gly`) text using `provider`.
pub fn layout_mdc_text(
    input: &str,
    provider: &mut GlyphIndexProvider,
    opts: &RenderRequestOptions,
) -> Result<(MDCView, JSeshStyle, usize), String> {
    let doc = parse_gly_document(input);
    let model = parse_mdc_model(&doc.mdc).map_err(|e| e.to_string())?;
    let mut style = JSeshStyle::default();
    style.apply_gly_headers(&doc.headers);

    if let Some(dir) = opts.direction {
        style.options.text_direction = dir;
    }
    if let Some(orient) = opts.orientation {
        style.options.text_orientation = orient;
    }
    if let Some(ch) = opts.cadrat_height {
        if ch > 0.0 {
            let scale = ch / style.geometry.max_cadrat_height;
            style.geometry.max_cadrat_height = ch;
            style.geometry.standard_sign_height *= scale;
            style.geometry.max_cadrat_width *= scale;
        }
    }
    if let Some(hatching) = opts.line_hatching {
        style.painting.shading_style = if hatching {
            ShadingMode::LineHatching
        } else {
            ShadingMode::GrayShading
        };
    }

    let codes = collect_canonical_codes(&model, provider);
    let code_refs: Vec<&str> = codes.iter().map(String::as_str).collect();
    provider.load_shapes(code_refs);

    let drawer = HieroglyphDrawer::new(provider)?;
    let view = build_view(&model, &style, &drawer);
    Ok((view, style, codes.len()))
}

/// Renders an MdC (or `.gly`) string directly into a standalone SVG in Rust.
pub fn render_mdc_to_svg(
    input: &str,
    provider: &mut GlyphIndexProvider,
    opts: &RenderRequestOptions,
) -> Result<RenderedSvgResult, String> {
    let doc = parse_gly_document(input);
    let (view, style, loaded_glyphs) = layout_mdc_text(input, provider, opts)?;
    let drawer = HieroglyphDrawer::new(provider)?;
    let svg_opts = SvgOptions {
        scale: 1.0,
        title: Some(doc.mdc.clone()),
        id_prefix: "jsesh".to_string(),
        background: opts.background.unwrap_or(false),
        mdc_metadata: if opts.include_metadata.unwrap_or(true) {
            Some(doc.mdc)
        } else {
            None
        },
    };
    let svg = draw_svg(&view, &style, &drawer, &svg_opts);
    Ok(RenderedSvgResult {
        svg,
        width: view.width,
        height: view.height,
        top_views: view.sub_views.len(),
        loaded_glyphs,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::glyphs::{GlyphEntry, GlyphIndexData, SignShape};

    #[test]
    fn renders_standalone_svg_with_cartouche_and_metadata() {
        let mut canonical = HashMap::new();
        canonical.insert("ra".into(), "N5".into());
        canonical.insert("n".into(), "N35".into());
        let mut glyphs = HashMap::new();
        glyphs.insert("A1".into(), GlyphEntry::Basic(13.0, 18.0));
        glyphs.insert("N5".into(), GlyphEntry::Basic(10.0, 10.0));
        glyphs.insert("N35".into(), GlyphEntry::Basic(18.0, 4.0));

        let mut provider = GlyphIndexProvider::from_index(
            GlyphIndexData {
                format: 1,
                canonical,
                ligatures: vec![],
                glyphs,
            },
            None,
        );
        provider.insert_shape(
            "N5",
            SignShape {
                d: "M0 0L10 0L10 10L0 10Z".into(),
                even_odd: None,
            },
        );
        provider.insert_shape(
            "N35",
            SignShape {
                d: "M0 0L18 0L18 4L0 4Z".into(),
                even_odd: None,
            },
        );

        let res = render_mdc_to_svg(
            "<-ra-n->",
            &mut provider,
            &RenderRequestOptions::default(),
        )
        .unwrap();
        assert!(res.svg.starts_with("<svg "));
        assert!(res.svg.contains("<jsesh:mdc>"));
        assert!(res.svg.contains("<use href=\"#jsesh-s0\""));
        assert!(res.width > 20.0);
        assert!(res.height > 18.0);
    }
}
