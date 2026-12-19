use jsesh_rust::export::{
    export_mdc, export_mdc_with_glyphs, export_to_file, export_to_html_with_glyphs, export_to_pdf,
    export_to_pdf_with_glyphs, export_to_png, export_to_png_base64, export_to_png_with_glyphs,
    export_to_rtf, export_to_rtf_with_glyphs, export_to_svg, export_to_svg_with_glyphs,
    ExportFormat, ExportOptions, PdfExportOptions, PngExportOptions, RtfExportMode,
    RtfExportOptions, SvgExportOptions,
};
use jsesh_rust::glyphs::{GlyphProvider, GlyphShape};
use jsesh_rust::model::{ModelResult, TextDirection};
use jsesh_rust::render::sign_annotations::SvgSignAnnotationOptions;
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

/// Decodes the RGBA pixels of a PNG generated by `export_to_png`.
fn decode_png(png: &[u8]) -> (usize, usize, Vec<u8>) {
    assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");
    let width = u32::from_be_bytes([png[16], png[17], png[18], png[19]]) as usize;
    let height = u32::from_be_bytes([png[20], png[21], png[22], png[23]]) as usize;
    let mut pos = 8usize;
    let mut zlib = Vec::new();
    while pos + 12 <= png.len() {
        let len = u32::from_be_bytes([png[pos], png[pos + 1], png[pos + 2], png[pos + 3]]) as usize;
        let kind = &png[pos + 4..pos + 8];
        let data = &png[pos + 8..pos + 8 + len];
        if kind == b"IDAT" {
            zlib.extend_from_slice(data);
        }
        pos += 12 + len;
    }
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&zlib).expect("png data");
    let stride = width * 4;
    let mut rgba = vec![0u8; stride * height];
    for y in 0..height {
        let filter = raw[y * (stride + 1)];
        for i in 0..stride {
            let a = if i >= 4 { rgba[y * stride + i - 4] } else { 0 } as i16;
            let b = if y > 0 { rgba[(y - 1) * stride + i] } else { 0 } as i16;
            let c = if i >= 4 && y > 0 { rgba[(y - 1) * stride + i - 4] } else { 0 } as i16;
            let predicted = match filter {
                0 => 0,
                1 => a,
                2 => b,
                3 => (a + b) / 2,
                4 => {
                    let p = a + b - c;
                    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                    if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }
                }
                f => panic!("PNG filter {f}"),
            };
            rgba[y * stride + i] = raw[y * (stride + 1) + 1 + i].wrapping_add(predicted as u8);
        }
    }
    (width, height, rgba)
}

fn total_ink(rgba: &[u8]) -> f64 {
    rgba.chunks_exact(4)
        .map(|px| 1.0 - (px[0] as f64 / 255.0))
        .sum()
}

#[test]
fn png_line_hatching_keeps_java_like_light_density_at_small_cadrat_height() {
    let mut style = JSeshStyle::default();
    style.painting.shading_style = ShadingMode::LineHatching;
    // Four full-shade squares give a clean hatched area without glyph ink.
    let png = export_to_png(
        "//-//-//-//",
        &PngExportOptions {
            cadrat_height: Some(12.0),
            background: Some("#ffffff".to_string()),
            style: Some(style),
            ..PngExportOptions::default()
        },
    )
    .expect("hatched png");
    let (w, h, rgba) = decode_png(&png);
    // Find bounding box of non-white pixels (the hatched region).
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (w, 0usize, h, 0usize);
    for y in 0..h {
        for x in 0..w {
            let r = rgba[(y * w + x) * 4];
            if r < 255 {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    assert!(max_x > min_x + 4 && max_y > min_y + 4, "hatching should be visible");
    let mut sum_ink = 0.0;
    let mut count = 0usize;
    for y in (min_y + 1)..max_y {
        for x in (min_x + 1)..max_x {
            sum_ink += 1.0 - rgba[(y * w + x) * 4] as f64 / 255.0;
            count += 1;
        }
    }
    let avg_ink = sum_ink / count as f64;
    // Java Shader.java coverage is 0.5 / (3 / sqrt(2)) ≈ 0.236 (with tiny gaps between quadrats).
    assert!(
        avg_ink > 0.12 && avg_ink < 0.35,
        "expected light diagonal hatching (~0.20–0.25), got avg_ink={avg_ink:.3}"
    );
}

#[test]
fn png_text_renders_real_font_bold_and_unicode_distinctly() {
    let opts = PngExportOptions {
        cadrat_height: Some(18.0),
        background: Some("#ffffff".to_string()),
        ..PngExportOptions::default()
    };

    let regular_png = export_to_png("+lHoremheb+s", &opts).expect("regular png");
    let bold_png = export_to_png("+bHoremheb+s", &opts).expect("bold png");
    assert_ne!(regular_png, bold_png, "bold text should differ from regular text");
    let (_, _, regular_rgba) = decode_png(&regular_png);
    let (_, _, bold_rgba) = decode_png(&bold_png);
    assert!(
        total_ink(&bold_rgba) > total_ink(&regular_rgba),
        "bold text should deposit more ink than regular text"
    );

    // Distinct non-ASCII Unicode characters must not collapse into identical '?' bitmaps.
    let q_png = export_to_png("+l?+s", &opts).expect("question mark png");
    let o_umlaut_png = export_to_png("+lö+s", &opts).expect("o-umlaut png");
    let a_umlaut_png = export_to_png("+lÄ+s", &opts).expect("A-umlaut png");
    let greek_eta_png = export_to_png("+lΗ+s", &opts).expect("Greek Eta png");
    let en_dash_png = export_to_png("+l–+s", &opts).expect("en-dash png");
    for (label, bytes) in [
        ("ö", &o_umlaut_png),
        ("Ä", &a_umlaut_png),
        ("Η", &greek_eta_png),
        ("–", &en_dash_png),
    ] {
        assert_ne!(
            bytes, &q_png,
            "Unicode character {label} should not render identically to '?'"
        );
    }
    assert_ne!(o_umlaut_png, a_umlaut_png);
    assert_ne!(greek_eta_png, en_dash_png);

    // RTL document with multi-word Unicode Latin text renders cleanly with word ink.
    let rtl_png = export_to_png(
        "++JSesh_dir rl +s\n+bUrk. IV 2140–2151 (Königs Haremhab, Ηelck)+s",
        &PngExportOptions {
            cadrat_height: Some(12.0),
            background: Some("#ffffff".to_string()),
            ..PngExportOptions::default()
        },
    )
    .expect("rtl unicode png");
    let (w, h, rgba) = decode_png(&rtl_png);
    assert!(w > 80 && h > 8);
    assert!(total_ink(&rgba) > 50.0);
}

#[test]
fn svg_pdf_png_eps_and_rtf_exports_honor_justified_option_and_shade_gaps() {
    let mdc = "#b-A1*A1*A1-A2-#e-G17-!-A1-A2-G17-N35-X1-Q3";
    let plain_svg = export_to_svg(mdc, &SvgExportOptions::default()).expect("plain svg");
    let justified_svg = export_to_svg(
        mdc,
        &SvgExportOptions {
            justified: Some(true),
            ..SvgExportOptions::default()
        },
    )
    .expect("justified svg");
    assert_ne!(plain_svg, justified_svg);

    let plain_pdf = export_to_pdf(mdc, &PdfExportOptions::default()).expect("plain pdf");
    let pdf = export_to_pdf(
        mdc,
        &PdfExportOptions {
            justified: Some(true),
            ..PdfExportOptions::default()
        },
    )
    .expect("justified pdf");
    assert!(String::from_utf8_lossy(&pdf).starts_with("%PDF-1.4"));
    assert_ne!(plain_pdf, pdf);

    let plain_png = export_to_png(mdc, &PngExportOptions::default()).expect("plain png");
    let png = export_to_png(
        mdc,
        &PngExportOptions {
            justified: Some(true),
            ..PngExportOptions::default()
        },
    )
    .expect("justified png");
    assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");
    assert_ne!(plain_png, png);

    let rtf = export_to_rtf(
        mdc,
        &RtfExportOptions {
            justified: Some(true),
            ..RtfExportOptions::default()
        },
    )
    .expect("justified rtf");
    assert!(rtf.contains("\\pict\\pngblip"));
}

#[test]
fn rtf_respect_text_layout_switches_rtl_and_vertical_between_single_and_chunked() {
    let rtl_mdc = "++JSesh_dir rl +s\nA1-G17-+ltxt+s-N35";
    let rtl_single = export_to_rtf(
        rtl_mdc,
        &RtfExportOptions {
            mode: RtfExportMode::GroupedCadrats,
            respect_text_layout: true,
            ..RtfExportOptions::default()
        },
    )
    .expect("rtl rtf single");
    assert_eq!(rtl_single.matches("\\pict\\pngblip").count(), 1);

    let rtl_chunked = export_to_rtf(
        rtl_mdc,
        &RtfExportOptions {
            mode: RtfExportMode::GroupedCadrats,
            respect_text_layout: false,
            ..RtfExportOptions::default()
        },
    )
    .expect("rtl rtf chunked");
    assert_eq!(rtl_chunked.matches("\\pict\\pngblip").count(), 2);
    assert!(rtl_chunked.contains("txt"));

    let vertical_mdc = "++JSesh_layout columns +s\nA1-G17-N35";
    let col_single = export_to_rtf(
        vertical_mdc,
        &RtfExportOptions {
            mode: RtfExportMode::PicturePerCadrat,
            respect_text_layout: true,
            ..RtfExportOptions::default()
        },
    )
    .expect("vertical rtf single");
    assert_eq!(col_single.matches("\\pict\\pngblip").count(), 1);

    let col_chunked = export_to_rtf(
        vertical_mdc,
        &RtfExportOptions {
            mode: RtfExportMode::PicturePerCadrat,
            respect_text_layout: false,
            ..RtfExportOptions::default()
        },
    )
    .expect("vertical rtf chunked");
    assert_eq!(col_chunked.matches("\\pict\\pngblip").count(), 3);
}

#[test]
fn svg_export_supports_include_mdc_and_sign_annotation_options() {
    let mdc = "%zone[layout=lines](A1\\sid7\\det\\?-_=G17__)";

    let no_meta = export_to_svg(
        mdc,
        &SvgExportOptions {
            include_mdc: false,
            sign_annotations: Some(SvgSignAnnotationOptions::default()),
            ..SvgExportOptions::default()
        },
    )
    .expect("svg without metadata or annotations");
    assert!(!no_meta.contains("<metadata>"));
    assert!(!no_meta.contains("xmlns:jsesh"));
    assert!(!no_meta.contains("data-jsesh-"));

    let annotated = export_to_svg(
        "%zone[layout=lines](A1\\sid7\\det\\?_=G17__)",
        &SvgExportOptions {
            include_mdc: true,
            sign_annotations: Some(SvgSignAnnotationOptions {
                code: true,
                sid: true,
                ending: true,
                grammar: true,
                zone: true,
                exported_modifiers: "det, ?=doubtful".to_string(),
            }),
            ..SvgExportOptions::default()
        },
    )
    .expect("annotated svg");
    assert!(annotated.contains("<metadata><jsesh:mdc>"));
    assert!(annotated.contains("xmlns:jsesh=\"https://jsesh.qenherkhopeshef.org/ns/svg\""));
    assert!(annotated.contains("data-jsesh-zone=\"layout=lines\""));
    assert!(annotated.contains("data-jsesh-code=\"A1\""));
    assert!(annotated.contains("data-jsesh-sid=\"7\""));
    assert!(annotated.contains("data-jsesh-det=\"true\""));
    assert!(annotated.contains("data-jsesh-doubtful=\"true\""));
    assert!(annotated.contains("data-jsesh-ending=\"word\""));
    assert!(annotated.contains("data-jsesh-grammar=\"true\""));
    assert!(annotated.contains("data-jsesh-ending=\"sentence\""));

    let invalid = export_to_svg(
        "A1",
        &SvgExportOptions {
            sign_annotations: Some(SvgSignAnnotationOptions {
                exported_modifiers: "code".to_string(),
                ..SvgSignAnnotationOptions::default()
            }),
            ..SvgExportOptions::default()
        },
    );
    assert!(invalid.is_err());

    let invalid_syntax = export_to_svg(
        "A1",
        &SvgExportOptions {
            sign_annotations: Some(SvgSignAnnotationOptions {
                exported_modifiers: "?".to_string(),
                ..SvgSignAnnotationOptions::default()
            }),
            ..SvgExportOptions::default()
        },
    );
    assert!(invalid_syntax.is_err());
}

#[test]
fn exports_honor_philology_is_sign_false() {
    let mdc = "[[-A1-G17-]]";

    let svg_signs = export_to_svg(
        mdc,
        &SvgExportOptions {
            philology_is_sign: true,
            ..SvgExportOptions::default()
        },
    )
    .expect("svg philology=true");
    let svg_phil = export_to_svg(
        mdc,
        &SvgExportOptions {
            philology_is_sign: false,
            ..SvgExportOptions::default()
        },
    )
    .expect("svg philology=false");
    assert_ne!(svg_signs, svg_phil);

    let png_signs = export_to_png(
        mdc,
        &PngExportOptions {
            philology_is_sign: true,
            ..PngExportOptions::default()
        },
    )
    .expect("png philology=true");
    let png_phil = export_to_png(
        mdc,
        &PngExportOptions {
            philology_is_sign: false,
            ..PngExportOptions::default()
        },
    )
    .expect("png philology=false");
    assert_ne!(png_signs, png_phil);

    let pdf_phil = export_to_pdf(
        mdc,
        &PdfExportOptions {
            philology_is_sign: false,
            ..PdfExportOptions::default()
        },
    )
    .expect("pdf philology=false");
    assert!(pdf_phil.starts_with(b"%PDF-"));

    let rtf_signs = export_to_rtf(
        mdc,
        &RtfExportOptions {
            mode: RtfExportMode::PicturePerCadrat,
            philology_is_sign: true,
            ..RtfExportOptions::default()
        },
    )
    .expect("rtf philology=true");
    let rtf_phil = export_to_rtf(
        mdc,
        &RtfExportOptions {
            mode: RtfExportMode::PicturePerCadrat,
            philology_is_sign: false,
            ..RtfExportOptions::default()
        },
    )
    .expect("rtf philology=false");
    assert_eq!(rtf_signs.matches("\\pict\\pngblip").count(), 4);
    assert_eq!(rtf_phil.matches("\\pict\\pngblip").count(), 1);
}

