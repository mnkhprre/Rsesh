use jsesh_rust::{parse_mdc, render_to_svg};

#[test]
fn renders_svg_for_simple_text() {
    let doc = parse_mdc("A1 A2 G17").expect("parse");
    let svg = render_to_svg(&doc);
    assert!(svg.starts_with("<svg"));
    assert!(svg.ends_with("</svg>"));
    assert!(svg.contains("A1"));
    assert!(svg.contains("G17"));
}

#[test]
fn renders_linebreak_and_cartouche() {
    let doc = parse_mdc("A1 - N35").expect("parse");
    let svg = render_to_svg(&doc);
    assert!(svg.contains("<svg"));
    assert!(svg.contains("A1"));
    assert!(svg.contains("N35"));
}

#[test]
fn renders_latin_runs_as_natively_spaced_svg_text() {
    let svg =
        jsesh_rust::render::render_mdc_to_svg("+lAfter+s", &jsesh_rust::RenderOptions::default())
            .expect("render Latin text");

    assert!(svg.contains(">After</text>"), "{svg}");
    assert!(!svg.contains(">A</text>"));
}

#[test]
fn renders_numeric_line_numbers_in_regular_type() {
    let svg = jsesh_rust::render::render_mdc_to_svg(
        "|12-A1",
        &jsesh_rust::RenderOptions::default(),
    )
    .expect("render line number");

    assert!(svg.contains(">12</text>"), "{svg}");
    assert!(svg.contains("font:normal normal 7.2px"), "{svg}");
    assert!(!svg.contains("font:italic normal 7.2px"), "{svg}");
}

#[test]
fn renders_latin_runs_as_natively_spaced_svg_text_in_rtl_documents() {
    let text = "After 2154.10 until the 261.20 texts are fragmentary. \
        Please use this text in justify text format.";
    let mdc = format!("++JSesh_dir rl +s\n+l{text}+s");
    let svg = jsesh_rust::render::render_mdc_to_svg(&mdc, &jsesh_rust::RenderOptions::default())
        .expect("render RTL Latin text");

    assert!(svg.contains(">After </text>"), "{svg}");
    assert!(svg.contains(">2154.10 </text>"), "{svg}");
    assert!(!svg.contains(">A</text>"));
}

#[test]
fn justifies_wrapped_latin_text_between_words() {
    let mdc = "+lalpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi+s-![align=justify]";
    let mut style = jsesh_rust::render::style::JSeshStyle::default();
    style.geometry.wrap_width = 96.0;
    let mut unaligned_style = style.clone();
    unaligned_style.options.ignore_line_alignment = true;

    let justified = jsesh_rust::render::render_mdc_to_svg(
        mdc,
        &jsesh_rust::RenderOptions {
            style: Some(style),
            ..jsesh_rust::RenderOptions::default()
        },
    )
    .expect("render justified Latin text");
    let unaligned = jsesh_rust::render::render_mdc_to_svg(
        mdc,
        &jsesh_rust::RenderOptions {
            style: Some(unaligned_style),
            ..jsesh_rust::RenderOptions::default()
        },
    )
    .expect("render unaligned Latin text");

    assert_ne!(justified, unaligned);
}

#[test]
fn render_mdc_to_svg_draws_show_marks_when_enabled() {
    let mdc = "A1-%zone[layout=lines](G17)-!-N35-!!-X1";
    let base = jsesh_rust::render::render_mdc_to_svg(mdc, &jsesh_rust::RenderOptions::default())
        .expect("render base");
    let with_marks = jsesh_rust::render::render_mdc_to_svg(
        mdc,
        &jsesh_rust::RenderOptions {
            show_line_breaks: true,
            show_zone_limits: true,
            show_page_limits: true,
            ..jsesh_rust::RenderOptions::default()
        },
    )
    .expect("render marks");

    assert!(!base.contains("#1e64e6"));
    assert!(with_marks.contains("#1e64e6"));
    assert!(with_marks.len() > base.len());
}

#[test]
fn render_mdc_to_svg_draws_paginated_decorations_and_applies_font_preferences() {
    let mdc = "++JSesh_page_width 120 +s\n\
        ++JSesh_page_height 40 +s\n\
        ++JSesh_margin_left 5 +s\n\
        ++JSesh_margin_right 5 +s\n\
        ++JSesh_margin_top 5 +s\n\
        ++JSesh_margin_bottom 5 +s\n\
        ++JSesh_page_number_position TOP_RIGHT +s\n\
        ++JSesh_page_title_position TOP_RIGHT +s\n\
        ++JSesh_page_title Stela +s\n\
        ++JSesh_page_texts_alternate true +s\n\
        +tanj+s-!-A1-!-A1";
    let svg = jsesh_rust::render::render_mdc_to_svg(
        mdc,
        &jsesh_rust::RenderOptions {
            font_preferences: Some(jsesh_rust::render::style::FontPreferences {
                base_font: Some("Palatino".to_string()),
                transliteration_font: Some("Georgia".to_string()),
                use_unicode: Some(false),
                use_embedded_font: Some(false),
                ..Default::default()
            }),
            ..jsesh_rust::RenderOptions::default()
        },
    )
    .expect("render paginated svg");

    assert!(svg.contains("Stela \u{2014} 1"));
    assert!(svg.contains("Stela \u{2014} 2"));
    assert!(svg.contains("Palatino"));
    assert!(svg.contains("Georgia"));
    assert!(!svg.contains("CharisSIL"));
    assert!(svg.contains(">anj</text>"));
    assert!(!svg.contains('\u{A725}'));
}
