use jsesh_rust::document_preferences::DocumentPreferences;
use jsesh_rust::layout_settings::{LayoutDirection, LayoutOrientation, SettingValue};
use jsesh_rust::model::{TextDirection, TextOrientation};
use jsesh_rust::render::path::{parse_path, path_bounds, rotation, transform_path, PathSegment};
use jsesh_rust::render::style::{
    apply_document_preferences, apply_font_preferences, FontPreferences, JSeshStyle,
    PageDecoration, PageTextPosition, ShadingMode, YodChoice,
};

#[test]
fn cubic_and_quadratic_bezier_bounds_compute_exact_extrema() {
    // Quadratic Bezier from (0, 0) through control (5, 10) to (10, 0): max y is 5.0 at t=0.5
    let quad = parse_path("M0 0 Q5 10 10 0");
    let qb = path_bounds(&quad);
    assert!((qb.min_x() - 0.0).abs() < 1e-9);
    assert!((qb.max_x() - 10.0).abs() < 1e-9);
    assert!((qb.min_y() - 0.0).abs() < 1e-9);
    assert!((qb.max_y() - 5.0).abs() < 1e-9);

    // Cubic Bezier whose curve bulges past endpoints in X: (0,0) -> (15,0), (15,10), (0,10)
    // At t=0.5, x = 3*(0.5)*(0.25)*15 + 3*(0.25)*(0.5)*15 = 11.25
    let cubic = parse_path("M0 0 C15 0 15 10 0 10 Z");
    let cb = path_bounds(&cubic);
    assert!((cb.min_x() - 0.0).abs() < 1e-9);
    assert!((cb.max_x() - 11.25).abs() < 1e-9);
    assert!((cb.max_y() - 10.0).abs() < 1e-9);

    // Rotation + relative h/v parsing
    let rect = parse_path("M0 0 h10 v20 h-10 Z");
    let rotated = transform_path(&rect, rotation(90.0));
    let rb = path_bounds(&rotated);
    assert!((rb.width - 20.0).abs() < 1e-6);
    assert!((rb.height - 10.0).abs() < 1e-6);
    assert!(matches!(rect[1], PathSegment::L(10.0, 0.0)));
}

#[test]
fn apply_document_preferences_updates_geometry_painting_and_layout_options() {
    let mut prefs = DocumentPreferences::default();
    prefs.unit = 24.0;
    prefs.page_width = 500.0;
    prefs.page_height = 700.0;
    prefs.margin_left = 20.0;
    prefs.margin_right = 25.0;
    prefs.margin_top = 30.0;
    prefs.margin_bottom = 35.0;
    prefs.use_lines_for_shading = true;
    prefs.use_underline_for_red = true;
    prefs
        .settings
        .set("dir", SettingValue::Direction(LayoutDirection::RightToLeft));
    prefs
        .settings
        .set("layout", SettingValue::Orientation(LayoutOrientation::Vertical));
    prefs
        .settings
        .set("retrograde", SettingValue::Flag(true));
    prefs
        .settings
        .set("quadratheight", SettingValue::Length(125.0));

    let base = JSeshStyle::default();
    let styled = apply_document_preferences(&prefs, &base);

    assert_eq!(styled.geometry.unit, 24.0);
    assert!(styled.geometry.page.is_paginated());
    assert_eq!(styled.geometry.left_margin, 20.0);
    assert_eq!(styled.geometry.top_margin, 30.0);
    assert_eq!(styled.painting.shading_style, ShadingMode::LineHatching);
    assert!(styled.painting.underline_red);
    assert_eq!(styled.options.text_direction, TextDirection::RightToLeft);
    assert_eq!(styled.options.text_orientation, TextOrientation::Vertical);
    assert!(styled.options.retrograde);
    assert_eq!(styled.options.quadrat_direction(), TextDirection::LeftToRight);
    assert!((styled.geometry.max_cadrat_height - 30.0).abs() < 1e-6);
}

#[test]
fn page_decoration_combines_title_and_number_and_alternates_even_pages() {
    let same_pos = PageDecoration {
        number_position: PageTextPosition::TopRight,
        title_position: PageTextPosition::TopRight,
        title: "Stela".to_string(),
        alternate: true,
    };
    assert!(same_pos.is_defined());
    assert_eq!(
        same_pos.text_at(PageTextPosition::TopRight, 1).as_deref(),
        Some("Stela \u{2014} 1")
    );
    assert_eq!(same_pos.text_at(PageTextPosition::TopLeft, 1), None);
    assert_eq!(same_pos.text_at(PageTextPosition::TopRight, 2), None);
    assert_eq!(
        same_pos.text_at(PageTextPosition::TopLeft, 2).as_deref(),
        Some("Stela \u{2014} 2")
    );

    let split_pos = PageDecoration {
        number_position: PageTextPosition::BottomCenter,
        title_position: PageTextPosition::TopLeft,
        title: "Book".to_string(),
        alternate: true,
    };
    assert_eq!(
        split_pos.text_at(PageTextPosition::TopRight, 2).as_deref(),
        Some("Book")
    );
    assert_eq!(
        split_pos.text_at(PageTextPosition::BottomCenter, 2).as_deref(),
        Some("2")
    );
}

#[test]
fn apply_font_preferences_updates_fonts_unicode_embedded_and_yod() {
    let mut style = JSeshStyle::default();
    let prefs = FontPreferences {
        base_font: Some("Palatino".to_string()),
        base_font_size: Some(24.0),
        transliteration_font: Some("Georgia".to_string()),
        transliteration_font_size: Some(15.0),
        use_unicode: Some(false),
        use_embedded_font: Some(false),
        yod_choice: Some("PLAIN_J".to_string()),
    };
    apply_font_preferences(&prefs, &mut style);

    assert!(style.fonts.plain_font.family.contains("Palatino"));
    assert_eq!(style.fonts.plain_font.size, 24.0);
    assert_eq!(style.fonts.super_script_font.size, 10.0);
    assert!(!style.fonts.transliteration_font.family.contains("CharisSIL"));
    assert!(style.fonts.transliteration_font.family.contains("Georgia"));
    assert_eq!(style.fonts.transliteration_font.size, 15.0);
    assert!(!style.fonts.translit_unicode);
    assert_eq!(style.fonts.yod_choice, YodChoice::PlainJ);

    let mut reembedded = style.clone();
    apply_font_preferences(
        &FontPreferences {
            use_embedded_font: Some(true),
            use_unicode: Some(true),
            yod_choice: Some("U0486".to_string()),
            ..Default::default()
        },
        &mut reembedded,
    );
    assert!(reembedded
        .fonts
        .transliteration_font
        .family
        .starts_with("CharisSIL, "));
    assert!(reembedded.fonts.translit_unicode);
    assert_eq!(reembedded.fonts.yod_choice, YodChoice::U0486);
}
