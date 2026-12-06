//! Faz 2 `DocumentPreferences` + `LayoutSettings`.

use jsesh_rust::document_preferences::*;
use jsesh_rust::layout_settings::*;

#[test]
fn defaults_match_reference() {
    let prefs = DocumentPreferences::default();
    assert_eq!(prefs.unit, 18.0);
    assert_eq!(prefs.small_body_scale_limit, 12.0);
    assert!(!prefs.use_lines_for_shading);
    assert_eq!(prefs.page_number_position, "NONE");
    assert_eq!(prefs.page_title, "");
    assert_eq!(prefs.settings.dir, LayoutDirection::LeftToRight);
    assert_eq!(prefs.settings.layout, LayoutOrientation::Horizontal);
    assert!(prefs.settings.fitsigns);
    assert!(prefs.settings.honourmaxquadratwidth);
    assert_eq!(prefs.settings.quadratheight, 100.0);
    assert_eq!(
        prefs.settings.quadratwidth,
        normalise_length(22.0 / 18.0 * 100.0)
    );
}

#[test]
fn parse_layout_setting_reads_kinds() {
    assert_eq!(
        parse_layout_setting("linegap", "12.5"),
        Some(SettingValue::Length(12.5))
    );
    assert_eq!(parse_layout_setting("linegap", "-3"), None);
    assert_eq!(
        parse_layout_setting("fitsigns", "yes"),
        Some(SettingValue::Flag(true))
    );
    assert_eq!(
        parse_layout_setting("fitsigns", "no"),
        Some(SettingValue::Flag(false))
    );
    assert_eq!(
        parse_layout_setting("layout", "columns"),
        Some(SettingValue::Orientation(LayoutOrientation::Vertical))
    );
    assert_eq!(
        parse_layout_setting("dir", "rl"),
        Some(SettingValue::Direction(LayoutDirection::RightToLeft))
    );
    assert_eq!(parse_layout_setting("not_a_setting", "x"), None);
    assert_eq!(
        format_layout_setting("fitsigns", SettingValue::Flag(true)),
        "yes"
    );
    assert_eq!(
        format_layout_setting("dir", SettingValue::Direction(LayoutDirection::RightToLeft)),
        "rl"
    );
    assert_eq!(format_length(18.0), "18");
    assert_eq!(format_length(7.2), "7.2");
}

#[test]
fn inner_quadrat_gap_inherits_quadrat_gap() {
    let map = vec![("JSesh_quadratgap".to_string(), "5".to_string())];
    let prefs = document_preferences_from_map(&map);
    assert_eq!(prefs.settings.quadratgap, 5.0);
    assert_eq!(prefs.settings.innerquadratgap, 5.0);
}

#[test]
fn reads_header_properties_tolerantly() {
    let map = vec![
        ("JSesh_unit".to_string(), "20".to_string()),
        ("JSesh_linegap".to_string(), "10".to_string()),
        ("JSesh_fitsigns".to_string(), "no".to_string()),
        ("JSesh_dir".to_string(), "rl".to_string()),
        ("JSesh_layout".to_string(), "columns".to_string()),
        ("JSesh_shading".to_string(), "lines".to_string()),
        ("JSesh_redsigns".to_string(), "underline".to_string()),
        ("JSesh_smallbodylimit".to_string(), "9".to_string()),
        (
            "JSesh_unknown_future_key".to_string(),
            "whatever".to_string(),
        ),
        ("JSesh_linegap_bad".to_string(), "nope".to_string()),
    ];
    let prefs = document_preferences_from_map(&map);
    assert_eq!(prefs.unit, 20.0);
    assert_eq!(prefs.settings.linegap, 10.0);
    assert!(!prefs.settings.fitsigns);
    assert_eq!(prefs.settings.dir, LayoutDirection::RightToLeft);
    assert_eq!(prefs.settings.layout, LayoutOrientation::Vertical);
    assert!(prefs.use_lines_for_shading);
    assert!(prefs.use_underline_for_red);
    assert_eq!(prefs.small_body_scale_limit, 9.0);
}

#[test]
fn preferences_map_round_trips_sorted() {
    let mut prefs = DocumentPreferences::default();
    prefs.settings.dir = LayoutDirection::RightToLeft;
    prefs.settings.linegap = 10.0;
    prefs.use_lines_for_shading = true;
    let map = document_preferences_to_map(&prefs);
    // sorted by key
    let keys: Vec<&String> = map.iter().map(|(k, _)| k).collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);
    assert!(map
        .iter()
        .any(|(k, v)| k == "JSesh_shading" && v == "lines"));
    assert!(map.iter().any(|(k, v)| k == "JSesh_unit" && v == "18"));

    let back = document_preferences_from_map(&map);
    assert_eq!(back.settings.dir, LayoutDirection::RightToLeft);
    assert_eq!(back.settings.linegap, 10.0);
    assert!(back.use_lines_for_shading);
    assert_eq!(back.unit, prefs.unit);
}

#[test]
fn reads_legacy_points_based_header_without_unit() {
    let map = vec![
        ("JSesh_max_quadrantHeight".to_string(), "20".to_string()),
        ("JSesh_line_skip".to_string(), "4".to_string()),
        ("JSesh_small_sign_centered".to_string(), "true".to_string()),
        (
            "JSesh_page_direction".to_string(),
            "RIGHT_TO_LEFT".to_string(),
        ),
        ("JSesh_page_orientation".to_string(), "VERTICAL".to_string()),
    ];
    let prefs = document_preferences_from_map(&map);
    assert_eq!(prefs.unit, 20.0);
    assert_eq!(prefs.settings.quadratheight, 100.0); // 20pt / 20 unit = 100%
    assert_eq!(prefs.settings.linegap, 20.0); // 4pt / 20 unit = 20%
    assert_eq!(prefs.settings.columnquadratgap, 20.0); // legacy JSesh_line_skip
    assert!(prefs.settings.centresmallsigns); // JSesh_small_sign_centered
    assert_eq!(prefs.settings.dir, LayoutDirection::RightToLeft);
    assert_eq!(prefs.settings.layout, LayoutOrientation::Vertical);
}

#[test]
fn writes_legacy_keys_alongside_modern_ones() {
    let prefs = DocumentPreferences::default();
    let map = document_preferences_to_map(&prefs);
    assert!(
        map.iter().any(|(k, _)| k == "JSesh_line_skip"),
        "legacy line skip"
    );
    assert!(map
        .iter()
        .any(|(k, v)| k == "JSesh_page_direction" && v == "LEFT_TO_RIGHT"));
    assert!(map
        .iter()
        .any(|(k, v)| k == "JSesh_page_orientation" && v == "HORIZONTAL"));
    assert!(map.iter().any(|(k, _)| k == "JSesh_small_body_scale_limit"));
    assert!(map.iter().any(|(k, _)| k == "JSesh_use_lines_for_shading"));
    assert!(map.iter().any(|(k, _)| k == "JSesh_small_sign_centered"));
    // modern keys still present
    assert!(map.iter().any(|(k, _)| k == "JSesh_dir"));
    assert!(map.iter().any(|(k, _)| k == "JSesh_unit"));
}

#[test]
fn reads_legacy_lefttoright_without_underscores() {
    // real JSesh `.gly` uses `JSesh_page_direction LEFTTORIGHT`
    let map = vec![(
        "JSesh_page_direction".to_string(),
        "LEFTTORIGHT".to_string(),
    )];
    let prefs = document_preferences_from_map(&map);
    assert_eq!(prefs.settings.dir, LayoutDirection::LeftToRight);

    let map = vec![(
        "JSesh_page_direction".to_string(),
        "RIGHTTOLEFT".to_string(),
    )];
    let prefs = document_preferences_from_map(&map);
    assert_eq!(prefs.settings.dir, LayoutDirection::RightToLeft);
}
