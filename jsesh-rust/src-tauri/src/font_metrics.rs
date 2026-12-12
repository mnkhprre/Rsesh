//! Font metrics measured by the webview, used to place alphabetic text.
//!
//! JSesh lays alphabetic text out with real font metrics: the width of a run
//! comes from the same text engine that draws it. The Rust port cannot call
//! that engine, so the frontend measures the fonts once with a canvas and sends
//! the advances back here; [`jsesh_rust::render::text::InstalledTextMeasurer`]
//! then uses them for layout, the editor and every export.
//!
//! Measuring at a reference size keeps the payload small: advances are stored
//! as fractions of the font size, so a document rendered at another size needs
//! no new measurement. Only a change of family, style or weight does.

use jsesh_rust::render::style::{
    apply_font_preferences, FontPreferences, FontSpecification, JSeshStyle,
};
use jsesh_rust::render::text::{
    font_metrics_key, font_metrics_reference_css, install_font_metrics, FontMetricsTable,
};

/// One font the frontend must measure.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct FontMetricsTarget {
    /// Opaque lookup key, fed back unchanged with the measurements.
    pub(crate) key: String,
    /// The CSS `font` shorthand to measure with.
    pub(crate) css: String,
}

fn style_for(font_preferences: Option<&FontPreferences>) -> JSeshStyle {
    let mut style = JSeshStyle::default();
    if let Some(prefs) = font_preferences {
        apply_font_preferences(prefs, &mut style);
    }
    style
}

fn targets_for(fonts: &FontSpecification) -> Vec<FontMetricsTarget> {
    let mut targets: Vec<FontMetricsTarget> = Vec::new();
    for font in [
        &fonts.plain_font,
        &fonts.bold_font,
        &fonts.italic_font,
        &fonts.super_script_font,
        &fonts.transliteration_font,
    ] {
        let key = font_metrics_key(font);
        if targets.iter().any(|target| target.key == key) {
            continue;
        }
        targets.push(FontMetricsTarget {
            css: font_metrics_reference_css(font),
            key,
        });
    }
    targets
}

/// The distinct fonts used for alphabetic text, with the CSS to measure them.
///
/// The frontend measures each one, then calls [`set_font_metrics`]. Sizes are
/// left out on purpose: they scale the advances linearly.
#[tauri::command]
pub(crate) fn font_metrics_targets(
    font_preferences: Option<FontPreferences>,
) -> Vec<FontMetricsTarget> {
    let style = style_for(font_preferences.as_ref());
    targets_for(&style.fonts)
}

/// Install the advances and vertical metrics the frontend measured.
///
/// Returns the number of measured fonts. An empty table (or none at all) makes
/// the port fall back to its crude built-in character widths.
#[tauri::command]
pub(crate) fn set_font_metrics(json: String) -> Result<usize, String> {
    let table = FontMetricsTable::from_json(&json)?;
    Ok(install_font_metrics(Some(table)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_style_needs_one_measurement_per_font_family_and_style() {
        // Plain, bold and italic share one family; the transliteration font has
        // CharisSIL in front. The superscript font is italic at a smaller size,
        // so it adds no target of its own.
        let style = style_for(None);
        let targets = targets_for(&style.fonts);
        let keys: Vec<&str> = targets.iter().map(|t| t.key.as_str()).collect();
        assert_eq!(targets.len(), 4, "{keys:?}");
        assert!(keys
            .iter()
            .any(|key| key.starts_with("normal|normal|'Times")));
        assert!(keys.iter().any(|key| key.starts_with("normal|bold|")));
        assert!(keys
            .iter()
            .any(|key| key.starts_with("italic|normal|'Times")));
        assert!(keys
            .iter()
            .any(|key| key.starts_with("normal|normal|CharisSIL")));
        for target in &targets {
            assert!(target.css.contains("100px"), "{}", target.css);
            assert!(target
                .css
                .ends_with(&target.key.rsplit('|').next().unwrap()[..]));
        }
    }

    #[test]
    fn custom_font_preferences_change_the_targets() {
        let prefs = FontPreferences {
            base_font: Some("Sans Serif".to_string()),
            transliteration_font: Some("Sans Serif".to_string()),
            use_embedded_font: Some(false),
            ..FontPreferences::default()
        };
        let style = style_for(Some(&prefs));
        let targets = targets_for(&style.fonts);
        for target in &targets {
            assert!(
                target.key.contains("sans-serif") || target.key.contains("Sans Serif"),
                "{}",
                target.key
            );
            assert!(!target.key.contains("CharisSIL"), "{}", target.key);
        }
    }
}
