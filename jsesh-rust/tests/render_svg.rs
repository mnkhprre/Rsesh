use jsesh_rust::{parse_mdc, render_to_svg};

fn line_right_edges(view: &jsesh_rust::render::view::MDCView) -> Vec<f64> {
    let mut edges = Vec::new();
    let mut current = f64::NEG_INFINITY;
    for subview in &view.subviews {
        if matches!(subview.model, jsesh_rust::render::view::ViewModel::LineBreak(_)) {
            if current.is_finite() {
                edges.push(current);
                current = f64::NEG_INFINITY;
            }
        } else if subview.width > 0.0 {
            current = current.max(subview.position.x + subview.width);
        }
    }
    if current.is_finite() {
        edges.push(current);
    }
    edges
}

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
fn trailing_alignment_marker_does_not_add_an_extra_visual_line() {
    let mdc = "A1-![align=justify]";
    let mut style = jsesh_rust::render::style::JSeshStyle::default();
    style.geometry.wrap_width = 200.0;
    let justify = jsesh_rust::mdcreader::parse_mdc_structural(mdc).expect("parse justification");
    let explicit_break = jsesh_rust::mdcreader::parse_mdc_structural("A1-!").expect("parse line break");
    let plain = jsesh_rust::mdcreader::parse_mdc_structural("A1").expect("parse plain line");
    let provider = jsesh_rust::render::default_glyph_provider();
    let measurer = jsesh_rust::render::text::ApproximateTextMeasurer;
    let justified = jsesh_rust::render::lay_out_model(
        &justify,
        style.clone(),
        provider,
        &measurer,
    )
    .expect("layout trailing justification");
    let explicit_break = jsesh_rust::render::lay_out_model(
        &explicit_break,
        style.clone(),
        jsesh_rust::render::default_glyph_provider(),
        &measurer,
    )
    .expect("layout explicit break");
    let plain = jsesh_rust::render::lay_out_model(
        &plain,
        style,
        jsesh_rust::render::default_glyph_provider(),
        &measurer,
    )
    .expect("layout plain line");

    assert_eq!(justified.view.height, plain.view.height);
    assert_eq!(justified.view.height, explicit_break.view.height);
    assert_eq!(justified.view.width, explicit_break.view.width);
    assert!(justified.view.subviews.iter().any(|view| matches!(
        view.model,
        jsesh_rust::render::view::ViewModel::LineBreak(ref line_break)
            if line_break.alignment == jsesh_rust::LineAlignment::Justify
    )));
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
fn justification_does_not_expand_spaces_inside_latin_text_runs() {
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

    assert_eq!(justified, unaligned);
}

#[test]
fn justifies_mixed_hieroglyph_and_latin_line_to_the_following_line_edge() {
    let mdc = "A1-+lalpha beta+s-![align=justify]-A1-A1-A1-A1-A1-A1-A1-!";
    let text = jsesh_rust::mdcreader::parse_mdc_structural(mdc).expect("parse mixed text");
    let provider = jsesh_rust::render::default_glyph_provider();
    let measurer = jsesh_rust::render::text::ApproximateTextMeasurer;
    let style = jsesh_rust::render::style::JSeshStyle::default();
    let justified = jsesh_rust::render::lay_out_model(
        &text,
        style.clone(),
        provider,
        &measurer,
    )
    .expect("layout justified mixed text");
    let justified_edges = line_right_edges(&justified.view);

    let mut unaligned_style = style;
    unaligned_style.options.ignore_line_alignment = true;
    let unaligned = jsesh_rust::render::lay_out_model(
        &text,
        unaligned_style,
        jsesh_rust::render::default_glyph_provider(),
        &measurer,
    )
    .expect("layout unaligned mixed text");
    let unaligned_edges = line_right_edges(&unaligned.view);

    assert_eq!(justified_edges.len(), 2, "{justified_edges:?}");
    assert_eq!(unaligned_edges.len(), 2, "{unaligned_edges:?}");
    assert!((justified_edges[0] - justified_edges[1]).abs() < 1e-6);
    assert!(justified_edges[0] > unaligned_edges[0] + 1e-6);
}

#[test]
fn render_mdc_to_svg_respects_legacy_line_hatching_preference() {
    let mdc = "++JSesh_use_lines_for_shading true +s\nA1#1234";
    let svg = jsesh_rust::render::render_mdc_to_svg(mdc, &jsesh_rust::RenderOptions::default())
        .expect("render legacy line hatching preference");

    assert!(svg.contains("-hatching"), "{svg}");
    assert!(!svg.contains("fill=\"rgba(153, 153, 153, 0.3)\""), "{svg}");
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

fn shading_rects_from_svg(svg: &str) -> Vec<(f64, f64, f64, f64)> {
    let mut rects = Vec::new();
    let needle = "fill=\"rgba(153, 153, 153, 0.3)\"";
    let mut rest = svg;
    while let Some(pos) = rest.find(needle) {
        let before = &rest[..pos];
        if let Some(d_start) = before.rfind("d=\"") {
            let d = &before[d_start + 3..];
            if let Some(d_end) = d.find('"') {
                let path = &d[..d_end];
                for seg in path.split('M').skip(1) {
                    if let Some(h_idx) = seg.find('h') {
                        let xy = &seg[..h_idx];
                        let tail = &seg[h_idx + 1..];
                        let mut xy_nums = xy
                            .split_whitespace()
                            .filter_map(|t| t.parse::<f64>().ok());
                        let (Some(x), Some(y)) = (xy_nums.next(), xy_nums.next()) else {
                            continue;
                        };
                        if let Some(v_idx) = tail.find('v') {
                            let w_str = &tail[..v_idx];
                            let v_tail = &tail[v_idx + 1..];
                            let h_str = v_tail.split('h').next().unwrap_or("");
                            if let (Ok(w), Ok(h)) = (w_str.parse::<f64>(), h_str.parse::<f64>()) {
                                rects.push((x, y, w, h));
                            }
                        }
                    }
                }
            }
        }
        rest = &rest[pos + needle.len()..];
    }
    rects
}

#[test]
fn non_mutating_justified_option_aligns_lines_and_columns_without_mutating_mdc() {
    let mdc = "A1-A2-G17-N35-X1-!-A1-A2-G17-N35-X1-Q3";
    let doc = parse_mdc(mdc).expect("parse");
    let canonical_before = jsesh_rust::to_mdc(&doc);

    let mut style = jsesh_rust::render::style::JSeshStyle::default();
    style.options.justified = true;
    let model = jsesh_rust::mdcreader::parse_mdc_structural(mdc).expect("parse structural");
    let provider = jsesh_rust::render::default_glyph_provider();
    let measurer = jsesh_rust::render::text::ApproximateTextMeasurer;

    let justified = jsesh_rust::render::lay_out_model(&model, style, provider, &measurer)
        .expect("layout justified");
    let edges = line_right_edges(&justified.view);
    assert_eq!(edges.len(), 2, "{edges:?}");
    assert!((edges[0] - edges[1]).abs() < 1e-6, "{edges:?}");
    assert_eq!(jsesh_rust::to_mdc(&doc), canonical_before);

    // Short heading line (space > 0.5 * minimal_length) centers rather than spreading edge-to-edge.
    let heading_mdc = "A1-!-A1-A2-G17-N35-X1-Q3-D21-D4";
    let heading_model = jsesh_rust::mdcreader::parse_mdc_structural(heading_mdc).expect("heading");
    let mut heading_style = jsesh_rust::render::style::JSeshStyle::default();
    heading_style.options.justified = true;
    let heading_layout = jsesh_rust::render::lay_out_model(
        &heading_model,
        heading_style,
        jsesh_rust::render::default_glyph_provider(),
        &measurer,
    )
    .expect("layout heading");
    let first_sign_x = heading_layout
        .view
        .subviews
        .iter()
        .find(|sv| sv.width > 0.0)
        .expect("first sign")
        .position
        .x;
    assert!(
        first_sign_x > heading_layout.style.geometry.left_margin + 10.0,
        "short single-unit line should be centered, x={first_sign_x}"
    );

    // Wrapping mode only justifies soft-wrapped lines, leaving explicit-break lines unstretched.
    let wrap_mdc = "A1-A2-G17-N35-X1-Q3-D21-D4-!-A1-A2";
    let wrap_model = jsesh_rust::mdcreader::parse_mdc_structural(wrap_mdc).expect("wrap model");
    let mut wrap_style = jsesh_rust::render::style::JSeshStyle::default();
    wrap_style.geometry.wrap_width = 100.0;
    wrap_style.options.justified = true;
    let wrap_layout = jsesh_rust::render::lay_out_model(
        &wrap_model,
        wrap_style,
        jsesh_rust::render::default_glyph_provider(),
        &measurer,
    )
    .expect("wrap justified layout");
    let wrap_edges = line_right_edges(&wrap_layout.view);
    assert_eq!(wrap_edges.len(), 2, "{wrap_edges:?}");
    let expected_wrap_right =
        wrap_layout.style.geometry.left_margin + wrap_layout.style.geometry.max_line_width();
    assert!(
        (wrap_edges[0] - expected_wrap_right).abs() < 1e-6,
        "soft-wrapped first line should reach wrap edge ({expected_wrap_right}): {wrap_edges:?}"
    );
    assert!(
        wrap_edges[1] < expected_wrap_right - 20.0,
        "short final line should stay unjustified: {wrap_edges:?}"
    );

    // Vertical columns also justify bottom edges when justified=true.
    let col_mdc = "++JSesh_layout columns +s\nA1-A2-!-A1-A2-G17-N35";
    let col_plain = jsesh_rust::render::render_mdc_to_svg(
        col_mdc,
        &jsesh_rust::RenderOptions::default(),
    )
    .expect("render plain columns");
    let col_just = jsesh_rust::render::render_mdc_to_svg(
        col_mdc,
        &jsesh_rust::RenderOptions {
            justified: Some(true),
            ..jsesh_rust::RenderOptions::default()
        },
    )
    .expect("render justified columns");
    assert_ne!(col_plain, col_just);
}

#[test]
fn shaded_gap_stops_before_unshaded_or_break_and_handles_scaled_or_rtl_cadrats() {
    let opts = jsesh_rust::RenderOptions {
        cadrat_height: Some(18.0),
        justified: Some(true),
        ..jsesh_rust::RenderOptions::default()
    };

    // `#b-A1-A2-#e` followed by unshaded `G17`: gap between A1 and A2 is shaded, gap before G17 is not.
    let mixed_svg = jsesh_rust::render::render_mdc_to_svg(
        "#b-A1-A2-#e-G17-!-A1-A2-G17-X1-Q3",
        &opts,
    )
    .expect("render mixed shaded justified");
    let plain_svg = jsesh_rust::render::render_mdc_to_svg(
        "#b-A1-A2-#e-G17-!-A1-A2-G17-X1-Q3",
        &jsesh_rust::RenderOptions {
            cadrat_height: Some(18.0),
            justified: Some(false),
            ..jsesh_rust::RenderOptions::default()
        },
    )
    .expect("render mixed shaded plain");
    let mixed_rects = shading_rects_from_svg(&mixed_svg);
    let plain_rects = shading_rects_from_svg(&plain_svg);
    // 4 quarters for A1 + 1 full-height gap(A1..A2) + 4 quarters for A2 = 9 rects (no gap after A2).
    assert_eq!(mixed_rects.len(), 9, "{mixed_rects:?}");
    assert_eq!(plain_rects.len(), 9, "{plain_rects:?}");
    let mixed_gaps: Vec<_> = mixed_rects.iter().filter(|r| r.3 > 10.0).collect();
    let plain_gaps: Vec<_> = plain_rects.iter().filter(|r| r.3 > 10.0).collect();
    assert_eq!(mixed_gaps.len(), 1, "{mixed_gaps:?}");
    assert_eq!(plain_gaps.len(), 1, "{plain_gaps:?}");
    assert!(
        mixed_gaps[0].2 > plain_gaps[0].2 + 1.0,
        "gap between A1 and A2 should widen under justification: just={:?} plain={:?}",
        mixed_gaps[0],
        plain_gaps[0]
    );

    // Line break inside `#b...#e` must not draw an inter-cadrat gap box after A1.
    let break_svg = jsesh_rust::render::render_mdc_to_svg("#b-A1-!-#e-A2", &opts)
        .expect("render break inside shading");
    let break_rects = shading_rects_from_svg(&break_svg);
    assert_eq!(break_rects.len(), 4, "expected only 4 quarter rects for A1, got {break_rects:?}");
    assert!(break_rects.iter().all(|r| r.3 < 10.0), "{break_rects:?}");

    // Scaled-down cadrat (`A1*A1*A1` has x_scale < 1.0): gap rect draws from `v.width` with width `outer_width`.
    let scaled_svg = jsesh_rust::render::render_mdc_to_svg(
        "#b-A1*A1*A1-A2-#e-!-A1-A2-G17-N35",
        &opts,
    )
    .expect("render scaled shaded justified");
    let scaled_rects = shading_rects_from_svg(&scaled_svg);
    assert_eq!(scaled_rects.len(), 9, "{scaled_rects:?}");
    let scaled_gap = scaled_rects[4];
    let first_cadrat_width = scaled_rects[0].2 + scaled_rects[1].2;
    assert!(
        scaled_gap.3 > 10.0
            && (scaled_gap.0 - first_cadrat_width).abs() < 0.05
            && scaled_gap.2 > 1.0,
        "scaled cadrat gap rect should start at v.width in local space: gap={scaled_gap:?}, w={first_cadrat_width}"
    );

    // RTL shading gap starts at `-outer_width` to the left of `v` in drawing space.
    let rtl_svg = jsesh_rust::render::render_mdc_to_svg(
        "++JSesh_dir rl +s\n#b-A1-A2-#e-!-A1-A2-G17-N35",
        &opts,
    )
    .expect("render rtl shaded justified");
    let rtl_rects = shading_rects_from_svg(&rtl_svg);
    assert_eq!(rtl_rects.len(), 9, "{rtl_rects:?}");
    let rtl_gap = rtl_rects[4];
    assert!(
        rtl_gap.3 > 10.0 && rtl_gap.0 < 0.0 && (rtl_gap.0 + rtl_gap.2).abs() < 0.05,
        "RTL gap rect should extend left from 0 by outer_width: {rtl_gap:?}"
    );
}

#[test]
fn render_mdc_and_bounds_honor_philology_is_sign_and_scale_like_drawing_facade() {
    let mdc = "[[-A1-G17-]]";
    let as_signs_svg = jsesh_rust::render::render_mdc_to_svg(
        mdc,
        &jsesh_rust::RenderOptions {
            philology_is_sign: true,
            ..jsesh_rust::RenderOptions::default()
        },
    )
    .expect("philology_is_sign=true svg");
    let as_philology_svg = jsesh_rust::render::render_mdc_to_svg(
        mdc,
        &jsesh_rust::RenderOptions {
            philology_is_sign: false,
            ..jsesh_rust::RenderOptions::default()
        },
    )
    .expect("philology_is_sign=false svg");
    assert_ne!(as_signs_svg, as_philology_svg);

    let bounds_1x = jsesh_rust::get_mdc_bounds(
        "A1-G17",
        10.0,
        20.0,
        &jsesh_rust::RenderOptions::default(),
    )
    .expect("1x bounds");
    assert_eq!(bounds_1x.x, 10.0);
    assert_eq!(bounds_1x.y, 20.0);
    assert!(bounds_1x.width > 2.0 && bounds_1x.height > 2.0);

    let bounds_2x = jsesh_rust::get_mdc_bounds(
        "A1-G17",
        10.0,
        20.0,
        &jsesh_rust::RenderOptions {
            scale: Some(2.0),
            ..jsesh_rust::RenderOptions::default()
        },
    )
    .expect("2x bounds");
    assert!(bounds_2x.width > bounds_1x.width * 1.7);
    assert!(bounds_2x.height > bounds_1x.height * 1.7);

    let parsed = jsesh_rust::mdcreader::parse_mdc_structural("A1-G17").expect("parse");
    let model_bounds_18 = jsesh_rust::get_hieroglyphic_text_bounds(
        &parsed,
        0.0,
        0.0,
        &jsesh_rust::RenderOptions {
            cadrat_height: Some(18.0),
            ..jsesh_rust::RenderOptions::default()
        },
    )
    .expect("model bounds 18");
    let model_bounds_36 = jsesh_rust::get_hieroglyphic_text_bounds(
        &parsed,
        0.0,
        0.0,
        &jsesh_rust::RenderOptions {
            cadrat_height: Some(36.0),
            ..jsesh_rust::RenderOptions::default()
        },
    )
    .expect("model bounds 36");
    assert!(
        model_bounds_36.height > model_bounds_18.height * 1.7
            && model_bounds_36.width > model_bounds_18.width * 1.7,
        "18={model_bounds_18:?}, 36={model_bounds_36:?}"
    );
}

