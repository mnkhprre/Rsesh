use jsesh_rust::document_preferences::DocumentPreferences;
use jsesh_rust::layout_settings::{LayoutDirection, LayoutOrientation, SettingValue};
use jsesh_rust::model::{TextDirection, TextOrientation};
use jsesh_rust::render::path::{parse_path, path_bounds, rotation, transform_path, PathSegment};
use jsesh_rust::render::style::{apply_document_preferences, JSeshStyle, ShadingMode};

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
