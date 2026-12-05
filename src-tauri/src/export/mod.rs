//! Native Rust multi-format export pipelines (Phase 4):
//! - Unicode 17 (UAX #57 Egyptian Hieroglyph Format Controls)
//! - Pure-Rust Vector PDF 1.4
//! - Pure-Rust 4×4 Supersampled RGBA PNG
//! - Native RTF 1.5 (embedded PNG + Unicode 17 text)

pub mod gardiner_unicode;
pub mod pdf;
pub mod png;
pub mod rtf;
pub mod unicode;

use crate::glyphs::GlyphIndexProvider;
use crate::mdc::document::parse_gly_document;
use crate::mdcreader::parse_mdc_model;
use crate::render::glyphs::HieroglyphDrawer;
use crate::render::{layout_mdc_text, RenderRequestOptions};

use self::pdf::{draw_pdf, PdfExportOptions};
use self::png::{draw_png, PngExportOptions, RenderedPng};
use self::rtf::{build_rtf_document, RtfExportOptions};
use self::unicode::{export_to_unicode, UnicodeExportResult};

/// Converts an MdC or `.gly` string to Unicode 17 Egyptian Hieroglyphs with UAX #57 controls.
pub fn export_mdc_unicode(
    input: &str,
    provider: Option<&GlyphIndexProvider>,
) -> Result<UnicodeExportResult, String> {
    let doc = parse_gly_document(input);
    let model = parse_mdc_model(&doc.mdc).map_err(|e| e.to_string())?;
    Ok(export_to_unicode(&model, provider))
}

/// Renders an MdC or `.gly` string directly to Vector PDF 1.4 bytes in Rust.
pub fn export_mdc_pdf(
    input: &str,
    provider: &mut GlyphIndexProvider,
    render_opts: &RenderRequestOptions,
    scale: f64,
) -> Result<Vec<u8>, String> {
    let doc = parse_gly_document(input);
    let (view, style, _) = layout_mdc_text(input, provider, render_opts)?;
    let drawer = HieroglyphDrawer::new(provider)?;
    let pdf_opts = PdfExportOptions {
        scale,
        title: "JSesh Hieroglyphic Document".to_string(),
        mdc_source: doc.mdc,
        background: render_opts.background.unwrap_or(true),
    };
    Ok(draw_pdf(&view, &style, &drawer, &pdf_opts))
}

/// Rasterizes an MdC or `.gly` string directly to an anti-aliased RGBA PNG in Rust.
pub fn export_mdc_png(
    input: &str,
    provider: &mut GlyphIndexProvider,
    render_opts: &RenderRequestOptions,
    scale: f64,
) -> Result<RenderedPng, String> {
    let (view, style, _) = layout_mdc_text(input, provider, render_opts)?;
    let drawer = HieroglyphDrawer::new(provider)?;
    let png_opts = PngExportOptions {
        scale,
        opaque_background: render_opts.background.unwrap_or(true),
    };
    Ok(draw_png(&view, &style, &drawer, &png_opts))
}

/// Generates an RTF 1.5 document embedding a high-DPI PNG graphic and Unicode 17 text.
pub fn export_mdc_rtf(
    input: &str,
    provider: &mut GlyphIndexProvider,
    render_opts: &RenderRequestOptions,
) -> Result<String, String> {
    let doc = parse_gly_document(input);
    let (view, style, _) = layout_mdc_text(input, provider, render_opts)?;
    let drawer = HieroglyphDrawer::new(provider)?;
    let png = draw_png(
        &view,
        &style,
        &drawer,
        &PngExportOptions {
            scale: 3.0,
            opaque_background: true,
        },
    );
    let unicode = export_mdc_unicode(input, Some(provider))?;
    let rtf_opts = RtfExportOptions {
        title: "JSesh Hieroglyphic Document".to_string(),
        width_pt: view.width * 1.5,
        height_pt: view.height * 1.5,
        include_unicode_text: true,
        include_mdc_caption: false,
    };
    Ok(build_rtf_document(
        Some(&png.bytes),
        &unicode.text,
        &doc.mdc,
        &rtf_opts,
    ))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::glyphs::{GlyphEntry, GlyphIndexData, SignShape};

    fn test_provider() -> GlyphIndexProvider {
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
        provider
    }

    #[test]
    fn exports_valid_pdf_png_rtf_and_unicode() {
        let mut provider = test_provider();
        let opts = RenderRequestOptions::default();

        let pdf = export_mdc_pdf("<-ra-n->", &mut provider, &opts, 1.5).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4\n"));
        assert!(pdf.ends_with(b"%%EOF\n"));

        let png = export_mdc_png("<-ra-n->", &mut provider, &opts, 2.0).unwrap();
        assert_eq!(&png.bytes[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert!(png.width > 20 && png.height > 20);

        let rtf = export_mdc_rtf("<-ra-n->", &mut provider, &opts).unwrap();
        assert!(rtf.starts_with("{\\rtf1\\ansi"));
        assert!(rtf.contains("\\pngblip"));

        let uni = export_mdc_unicode("<-ra-n->", Some(&provider)).unwrap();
        assert_eq!(uni.mapped_signs, 2);
        assert!(uni.text.contains('\u{131F3}')); // N5 sun disk
    }
}
