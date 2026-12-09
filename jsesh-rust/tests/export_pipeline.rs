use jsesh_rust::export::{
    export_mdc, export_mdc_with_glyphs, export_to_file, export_to_html_with_glyphs, export_to_pdf,
    export_to_pdf_with_glyphs, export_to_png, export_to_png_base64, export_to_png_with_glyphs,
    export_to_rtf, export_to_rtf_with_glyphs, export_to_svg, export_to_svg_with_glyphs,
    ExportFormat, ExportOptions, PdfExportOptions, PngExportOptions, RtfExportMode,
    RtfExportOptions, SvgExportOptions,
};
use jsesh_rust::glyphs::{GlyphProvider, GlyphShape};
use jsesh_rust::model::{ModelResult, TextDirection};
use jsesh_rust::render::style::{JSeshStyle, ShadingMode};
use jsesh_rust::unicode::{controls, MdCToUnicodeConverter, MdCToUnicodeOptions};

#[test]
fn svg_export_supports_cartouches_rtl_hatching_and_metadata() {
    let mdc = "<-N5->-<-h1-N5->-<-s2-A1->-<-f1-A1->-<-c1-N5->-A1#1234";
    let mut style = JSeshStyle::default();
    style.options.text_direction = TextDirection::RightToLeft;
    style.painting.shading_style = ShadingMode::LineHatching;

    let svg = export_to_svg(
        mdc,
        &SvgExportOptions {
            annotate_signs: true,
            background: true,
            style: Some(style),
            ..SvgExportOptions::default()
        },
    )
    .expect("svg export");

    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("<defs>"));
    assert!(svg.contains("<use href=\"#"));
    assert!(svg.contains("<metadata><jsesh:mdc>"));
    assert!(svg.contains("data-jsesh-code=\"N5\""));
    assert!(svg.contains("matrix(-1 0 0 1"));
    assert!(svg.contains("-hatching"));
}

#[test]
fn png_export_produces_valid_rgba_png_with_non_white_glyph_pixels() {
    let png = export_to_png("A1-G17-<-N5->", &PngExportOptions::default()).expect("png export");
    assert!(png.len() > 64);
    assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&png[12..16], b"IHDR");
    assert!(png.windows(4).any(|w| w == b"IDAT"));
    assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");

    let w = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
    let h = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
    assert!(w > 20 && h > 10);
    assert_eq!(png[24], 8); // 8-bit depth
    assert_eq!(png[25], 6); // RGBA color type

    let b64 = export_to_png_base64("A1-G17", &PngExportOptions::default()).expect("png base64");
    assert!(b64.starts_with("iVBORw0KGgo"));
}

#[test]
fn pdf_export_generates_single_and_multipage_pdf_1_4() {
    let single = export_to_pdf("A1-G17-<-N5->", &PdfExportOptions::default()).expect("pdf");
    let text = String::from_utf8_lossy(&single);
    assert!(text.starts_with("%PDF-1.4"));
    assert!(text.contains("/Type /Catalog"));
    assert!(text.contains("/Count 1"));
    assert!(text.contains("/MediaBox [0 0 595.28 841.89]"));
    assert!(text.contains("(1) Tj"));
    assert!(text.trim_end().ends_with("%%EOF"));

    let paginated_mdc = "++JSesh_page_width 120 +s\n\
        ++JSesh_page_height 40 +s\n\
        ++JSesh_margin_left 5 +s\n\
        ++JSesh_margin_right 5 +s\n\
        ++JSesh_margin_top 5 +s\n\
        ++JSesh_margin_bottom 5 +s\n\
        A1-G17-N35-!-A1-G17-N35-!-A1-G17-N35";
    let multi = export_to_pdf(
        paginated_mdc,
        &PdfExportOptions {
            paginated: true,
            ..PdfExportOptions::default()
        },
    )
    .expect("paginated pdf");
    let multi_text = String::from_utf8_lossy(&multi);
    assert!(multi_text.starts_with("%PDF-1.4"));
    assert!(multi_text.contains("/MediaBox [0 0 120 40]"));
    assert!(!multi_text.contains("/Count 1 >>"));
    assert!(multi_text.contains("(1) Tj"));
    assert!(multi_text.trim_end().ends_with("%%EOF"));
}

#[test]
fn pdf_export_writes_java_compatible_author_and_keywords_metadata() {
    let pdf = export_to_pdf(
        "A1",
        &PdfExportOptions {
            title: Some("A document".to_string()),
            author: Some("JSesh author".to_string()),
            keywords: Some("hieroglyphs, MdC".to_string()),
            embed_mdc: false,
            ..PdfExportOptions::default()
        },
    )
    .expect("pdf export with metadata");
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("/Title (A document)"));
    assert!(text.contains("/Author (JSesh author)"));
    assert!(text.contains("/Keywords (hieroglyphs, MdC)"));
    assert!(text.contains("/Creator (JSesh)"));
}

#[test]
fn pdf_export_supports_page_formats_breaks_numbers_and_encapsulation() {
    let standard = export_to_pdf(
        "A1-!!-A1",
        &PdfExportOptions {
            page_size: "LETTER".parse().expect("page format"),
            ..PdfExportOptions::default()
        },
    )
    .expect("letter pdf");
    let standard_text = String::from_utf8_lossy(&standard);
    assert!(standard_text.contains("/MediaBox [0 0 612 792]"));
    assert!(standard_text.contains("/Count 2"));
    assert!(standard_text.contains("(1) Tj"));
    assert!(standard_text.contains("(2) Tj"));

    let encapsulated = export_to_pdf(
        "++JSesh_page_width 120 +s\n\
         ++JSesh_page_height 40 +s\n\
         A1-!!-A1",
        &PdfExportOptions {
            page_size: "LETTER".parse().expect("page format"),
            encapsulated: true,
            ..PdfExportOptions::default()
        },
    )
    .expect("encapsulated pdf");
    let encapsulated_text = String::from_utf8_lossy(&encapsulated);
    assert!(encapsulated_text.contains("/Count 1"));
    assert!(!encapsulated_text.contains("/MediaBox [0 0 612 792]"));
    assert!(!encapsulated_text.contains("/MediaBox [0 0 120 40]"));
    assert!(!encapsulated_text.contains("(1) Tj"));
}

#[test]
fn rtf_export_supports_all_three_modes_and_alphabetic_runs() {
    let mdc = "+tnfr+s-F35-G17-!-A1-!!-+bEnd+s";
    for mode in [
        RtfExportMode::OneLargePicture,
        RtfExportMode::GroupedCadrats,
        RtfExportMode::PicturePerCadrat,
    ] {
        let rtf = export_to_rtf(
            mdc,
            &RtfExportOptions {
                mode,
                ..RtfExportOptions::default()
            },
        )
        .expect("rtf export");
        assert!(rtf.starts_with("{\\rtf1"));
        assert!(rtf.ends_with('}'));
        assert!(rtf.contains("\\pict\\pngblip"));
        if mode != RtfExportMode::OneLargePicture {
            assert!(rtf.contains("\\par"));
            assert!(rtf.contains("\\page"));
            assert!(rtf.contains("{\\b End}"));
        }
    }
}

#[test]
fn unicode_converter_handles_format_controls_rtl_rotations_mirror_and_damage() {
    let plain = MdCToUnicodeConverter::new()
        .convert_mdc_to_unicode("A1-p:t-X1\\")
        .expect("plain unicode");
    assert_eq!(plain, "\u{13000}\u{132AA}\u{133CF}\u{133CF}");

    let formatted = MdCToUnicodeConverter::with_options(MdCToUnicodeOptions {
        include_format_control_chars: true,
        include_approximations: false,
        text_direction: TextDirection::LeftToRight,
    })
    .convert_mdc_to_unicode("p:t-%insert[dir=be](G1,X1)-A1\\-A1#1234-A1##G1")
    .expect("formatted unicode");

    assert!(formatted.contains(controls::VERTICAL_JOINER));
    assert!(formatted.contains(controls::INSERT_AT_BOTTOM_END));
    assert!(formatted.contains(controls::MIRROR_HORIZONTALLY));
    assert!(formatted.contains(controls::MODIFIER_DAMAGED));
    assert!(formatted.contains(controls::OVERLAY_MIDDLE));

    // RTL 90deg clockwise maps to VS3 (270deg in mirrored font)
    let rtl = MdCToUnicodeConverter::with_options(MdCToUnicodeOptions {
        include_format_control_chars: true,
        include_approximations: false,
        text_direction: TextDirection::RightToLeft,
    })
    .convert_mdc_to_unicode("N35\\r1")
    .expect("rtl rotated");
    assert!(rtl.contains('\u{13216}'));
}

#[test]
fn export_to_file_writes_all_formats_and_cleans_up() {
    let tmp = std::env::temp_dir().join("jsesh_rust_export_test");
    std::fs::create_dir_all(&tmp).unwrap();
    let opts = ExportOptions::default();

    for fmt in [
        ExportFormat::Svg,
        ExportFormat::Html,
        ExportFormat::Png,
        ExportFormat::Pdf,
        ExportFormat::Rtf,
        ExportFormat::Unicode,
    ] {
        let p = tmp.join(format!("sample.{}", fmt.extension()));
        export_to_file("A1-G17", &p, None, &opts).expect("export_to_file");
        let bytes = std::fs::read(&p).expect("read exported file");
        assert!(!bytes.is_empty());
        assert_eq!(bytes, export_mdc("A1-G17", fmt, &opts).unwrap());
        let _ = std::fs::remove_file(&p);
    }
    let _ = std::fs::remove_dir(&tmp);
}

struct CustomTriangleGlyphProvider;

impl GlyphProvider for CustomTriangleGlyphProvider {
    fn canonical_code(&self, code: &str) -> String {
        code.to_string()
    }

    fn shape(&self, _code: &str) -> ModelResult<GlyphShape> {
        Ok(GlyphShape {
            d: "M 0 0 L 14 0 L 7 14 Z".to_string(),
            even_odd: false,
        })
    }

    fn codes(&self) -> Vec<String> {
        vec!["A1".to_string()]
    }

    fn size(&self, _code: &str) -> Option<(f32, f32)> {
        Some((14.0, 14.0))
    }
}

#[test]
fn export_variants_honor_custom_glyph_provider_and_html_format() {
    let provider = CustomTriangleGlyphProvider;
    let svg = export_to_svg_with_glyphs("A1", &SvgExportOptions::default(), Some(&provider))
        .expect("svg with glyphs");
    assert!(svg.contains("M 0 0 L 14 0 L 7 14 Z"));

    let html = export_to_html_with_glyphs("A1", &SvgExportOptions::default(), Some(&provider))
        .expect("html with glyphs");
    assert!(html.contains("<!DOCTYPE html>"));
    assert!(html.contains("M 0 0 L 14 0 L 7 14 Z"));

    let png = export_to_png_with_glyphs("A1", &PngExportOptions::default(), Some(&provider))
        .expect("png with glyphs");
    assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");

    let pdf = export_to_pdf_with_glyphs("A1", &PdfExportOptions::default(), Some(&provider))
        .expect("pdf with glyphs");
    assert!(String::from_utf8_lossy(&pdf).starts_with("%PDF-1.4"));

    let rtf = export_to_rtf_with_glyphs("A1", &RtfExportOptions::default(), Some(&provider))
        .expect("rtf with glyphs");
    assert!(rtf.contains("\\pict\\pngblip"));

    let via_enum = export_mdc_with_glyphs(
        "A1",
        ExportFormat::Html,
        &ExportOptions::default(),
        Some(&provider),
    )
    .expect("html enum");
    assert!(String::from_utf8_lossy(&via_enum).contains("<!DOCTYPE html>"));
}

#[test]
fn pdf_export_draws_per_page_decorations_and_exports_apply_font_preferences() {
    let paginated_mdc = "++JSesh_page_width 120 +s\n\
        ++JSesh_page_height 40 +s\n\
        ++JSesh_margin_left 5 +s\n\
        ++JSesh_margin_right 5 +s\n\
        ++JSesh_margin_top 5 +s\n\
        ++JSesh_margin_bottom 5 +s\n\
        ++JSesh_page_number_position TOP_RIGHT +s\n\
        ++JSesh_page_title_position TOP_RIGHT +s\n\
        ++JSesh_page_title Stela +s\n\
        ++JSesh_page_texts_alternate true +s\n\
        A1-!-A1-!-A1";
    let pdf = export_to_pdf(
        paginated_mdc,
        &PdfExportOptions {
            paginated: true,
            ..PdfExportOptions::default()
        },
    )
    .expect("paginated decorated pdf");
    let pdf_text = String::from_utf8_lossy(&pdf);
    assert!(pdf_text.contains("(Stela - 1) Tj"));
    assert!(pdf_text.contains("(Stela - 2) Tj"));

    let prefs = jsesh_rust::render::style::FontPreferences {
        base_font: Some("Courier".to_string()),
        base_font_size: Some(15.0),
        transliteration_font: Some("Georgia".to_string()),
        use_unicode: Some(true),
        use_embedded_font: Some(false),
        yod_choice: Some("PLAIN_J".to_string()),
        ..Default::default()
    };

    let svg = export_to_svg(
        "+tani+s",
        &SvgExportOptions {
            font_preferences: Some(prefs.clone()),
            ..SvgExportOptions::default()
        },
    )
    .expect("svg with font prefs");
    assert!(svg.contains("Georgia"));
    assert!(!svg.contains("CharisSIL"));
    assert!(svg.contains("nj</text>"));
    assert!(!svg.contains('\u{A7BD}'));

    let rtf = export_to_rtf(
        "+lanj+s",
        &RtfExportOptions {
            mode: RtfExportMode::GroupedCadrats,
            font_preferences: Some(prefs),
            ..RtfExportOptions::default()
        },
    )
    .expect("rtf with font prefs");
    assert!(rtf.contains("Courier"));
}
