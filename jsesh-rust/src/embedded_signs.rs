//! Embedded signs stored in a document's JSesh header.
//!
//! Port of `jsesh-js/packages/core/src/document/embedded-signs.ts`
//! (`jsesh.document.embeddedsigns.EmbeddedSignList` +
//! `jsesh.io.document.EmbeddedSignsHeaderCodec`).
//!
//! Each sign is a header property
//! `JSesh_embedded_sign_signN <variantOf|-> v0 <base64(description)|-> <svg> <rendering>`
//! where `v0` is the storage format version; `JSesh_max_embedded_sign_id` is
//! the highest number ever used. `svg` and `rendering` are base64-encoded,
//! not compressed; `rendering` decodes to `EmbeddedSignRendering` JSON.
//!
//! Bounded scope: read/write the header; not yet wired into the sign database.

use serde::{Deserialize, Serialize};

const CODE_PREFIX: &str = "sign";
const MAX_ID: &str = "JSesh_max_embedded_sign_id";
const SIGN_PREFIX: &str = "JSesh_embedded_sign_";
const NONE: &str = "-";
/// The version of the storage format of a sign; a sign in another version is skipped.
pub const EMBEDDED_SIGN_FORMAT_VERSION: &str = "v0";

/// One embedded sign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmbeddedSign {
    /// `sign1`, `sign2`...
    pub code: String,
    /// The Gardiner code the sign is a variant of, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_of: Option<String>,
    /// A description, possibly empty.
    pub description: String,
    /// The user's SVG file, base64-encoded, as in the header.
    pub svg: String,
    /// The drawing as JSesh reads it (`EmbeddedSignRendering` JSON, base64).
    pub rendering: String,
}

/// The embedded signs of a document.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct EmbeddedSigns {
    /// The highest number ever given to a sign (numbers are not reused).
    pub max_id: u32,
    /// The signs, by increasing number.
    pub signs: Vec<EmbeddedSign>,
}

/// The drawing of an embedded sign (`EmbeddedSignRendering`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmbeddedSignRendering {
    pub w: f64,
    pub h: f64,
    pub d: String,
    /// x, y, width, height and gravity (`s/c/e` then `t/c/b`), as in `@jsesh/glyphs`.
    pub zones: Vec<Option<(f64, f64, f64, f64, String)>>,
}

/// Convert a `LigatureZone` to the embedded-sign `[x, y, w, h, gravity]` tuple.
fn embedded_zone(zone: crate::glyphs::LigatureZone) -> (f64, f64, f64, f64, String) {
    let horizontal = match zone.horizontal_gravity {
        crate::glyphs::HorizontalGravity::Start => 's',
        crate::glyphs::HorizontalGravity::Center => 'c',
        crate::glyphs::HorizontalGravity::End => 'e',
    };
    let vertical = match zone.vertical_gravity {
        crate::glyphs::VerticalGravity::Top => 't',
        crate::glyphs::VerticalGravity::Center => 'c',
        crate::glyphs::VerticalGravity::Bottom => 'b',
    };
    let gravity = [horizontal, vertical].into_iter().collect();
    (zone.x, zone.y, zone.width, zone.height, gravity)
}

/// Build a `renderingData` cache from SVG bytes using Java `ShapeChar` scaling.
pub fn rendering_data_from_svg(svg_bytes: &[u8]) -> Result<EmbeddedSignRendering, String> {
    let (shape, w, h) = crate::sign_import::svg_bytes_to_shape_and_size_java(svg_bytes)?;
    let contours = crate::render::geometry::contours_from_path(&shape.d);
    let fill_rule = if shape.even_odd {
        i_overlay::core::fill_rule::FillRule::EvenOdd
    } else {
        i_overlay::core::fill_rule::FillRule::NonZero
    };
    let zone_builder =
        crate::ligature_zone_builder::LigatureZoneBuilder::new(contours, w, h, fill_rule);
    let zones = (0..3)
        .map(|index| zone_builder.get_ligature_area(index).map(embedded_zone))
        .collect();
    Ok(EmbeddedSignRendering {
        w,
        h,
        d: shape.d,
        zones,
    })
}

/// The number of an embedded sign code (`12` for `sign12`), if it is one.
pub fn embedded_sign_id(code: &str) -> Option<u32> {
    let num = code.strip_prefix(CODE_PREFIX)?;
    // `[1-9][0-9]{0,8}`
    if num.is_empty() || num.len() > 9 || !num.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if num.starts_with('0') {
        return None;
    }
    num.parse::<u32>().ok()
}

/// Is `code` of the form `sign<n>`?
pub fn is_embedded_sign_code(code: &str) -> bool {
    embedded_sign_id(code).is_some()
}

fn map_get<'a>(map: &'a [(String, String)], key: &str) -> Option<&'a str> {
    map.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// Reads embedded signs from header properties. Malformed signs and signs in an
/// unknown format version are skipped. Encoded data is not checked.
pub fn embedded_signs_from_map(properties: &[(String, String)]) -> EmbeddedSigns {
    let mut by_id: Vec<(u32, EmbeddedSign)> = Vec::new();
    let mut max_id = 0u32;
    for (key, value) in properties {
        if !key.starts_with(SIGN_PREFIX) {
            continue;
        }
        let code = key[SIGN_PREFIX.len()..].to_string();
        let Some(id) = embedded_sign_id(&code) else {
            continue;
        };
        let parts: Vec<&str> = value.trim().split_whitespace().collect();
        let malformed = parts.len() != 5 || parts[1] != EMBEDDED_SIGN_FORMAT_VERSION;
        if malformed {
            continue; // (reference warns; we skip silently)
        }
        let description = if parts[2] == NONE {
            String::new()
        } else {
            crate::base64::decode_to_string(parts[2]).unwrap_or_default()
        };
        let sign = EmbeddedSign {
            code,
            variant_of: if parts[0] == NONE {
                None
            } else {
                Some(parts[0].to_string())
            },
            description,
            svg: parts[3].to_string(),
            rendering: parts[4].to_string(),
        };
        by_id.push((id, sign));
        max_id = max_id.max(id);
    }
    let declared = map_get(properties, MAX_ID)
        .and_then(|s| s.trim().parse::<u32>().ok())
        .unwrap_or(0);
    max_id = max_id.max(declared);
    by_id.sort_by_key(|(id, _)| *id);
    EmbeddedSigns {
        max_id,
        signs: by_id.into_iter().map(|(_, s)| s).collect(),
    }
}

/// The header properties of embedded signs (empty if there has never been one).
pub fn embedded_signs_to_map(signs: &EmbeddedSigns) -> Vec<(String, String)> {
    let mut result: Vec<(String, String)> = Vec::new();
    if signs.max_id > 0 {
        result.push((MAX_ID.to_string(), signs.max_id.to_string()));
    }
    for s in &signs.signs {
        let description = if s.description.is_empty() {
            NONE.to_string()
        } else {
            crate::base64::encode(s.description.as_bytes())
        };
        let variant_of = s.variant_of.clone().unwrap_or_else(|| NONE.to_string());
        result.push((
            format!("{SIGN_PREFIX}{}", s.code),
            format!(
                "{variant_of} {EMBEDDED_SIGN_FORMAT_VERSION} {description} {} {}",
                s.svg, s.rendering
            ),
        ));
    }
    result
}

/// The code the next sign added to `signs` would get.
pub fn next_embedded_sign_code(signs: &EmbeddedSigns) -> String {
    format!("{CODE_PREFIX}{}", signs.max_id + 1)
}

/// The user's SVG file of a sign, byte for byte.
pub fn embedded_sign_svg(sign: &EmbeddedSign) -> Vec<u8> {
    crate::base64::decode(&sign.svg).unwrap_or_default()
}

/// The drawing of a sign, as JSesh reads it.
pub fn embedded_sign_rendering(sign: &EmbeddedSign) -> Option<EmbeddedSignRendering> {
    let json = crate::base64::decode_to_string(&sign.rendering)?;
    serde_json::from_str(&json).ok()
}

pub fn is_valid_variant_of(code: &str) -> bool {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return true;
    }
    trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

impl EmbeddedSigns {
    pub fn add_sign_from_svg(
        &mut self,
        svg_bytes: &[u8],
        variant_of: Option<&str>,
        description: &str,
    ) -> Result<EmbeddedSign, String> {
        let cleaned_variant = variant_of
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(ref v) = cleaned_variant {
            if !is_valid_variant_of(v) {
                return Err(format!("Invalid base Gardiner code: '{v}'"));
            }
        }
        let code = next_embedded_sign_code(self);
        self.max_id += 1;
        let rendering = rendering_data_from_svg(svg_bytes)?;
        let rendering_json = serde_json::to_string(&rendering)
            .map_err(|e| format!("Failed to encode embedded sign rendering: {e}"))?;
        let sign = EmbeddedSign {
            code,
            variant_of: cleaned_variant,
            description: description.trim().to_string(),
            svg: crate::base64::encode(svg_bytes),
            rendering: crate::base64::encode(rendering_json.as_bytes()),
        };
        self.signs.push(sign.clone());
        Ok(sign)
    }

    pub fn update_sign(
        &mut self,
        code: &str,
        variant_of: Option<&str>,
        description: &str,
    ) -> Result<(), String> {
        let cleaned_variant = variant_of
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(ref v) = cleaned_variant {
            if !is_valid_variant_of(v) {
                return Err(format!("Invalid base Gardiner code: '{v}'"));
            }
        }
        let Some(sign) = self.signs.iter_mut().find(|s| s.code == code) else {
            return Err(format!("Embedded sign '{code}' not found"));
        };
        sign.variant_of = cleaned_variant;
        sign.description = description.trim().to_string();
        Ok(())
    }

    pub fn remove_sign(&mut self, code: &str) -> bool {
        let before = self.signs.len();
        self.signs.retain(|s| s.code != code);
        self.signs.len() != before
    }
}

fn push_unique_code(list: &mut Vec<String>, code: &str) {
    if !list.iter().any(|existing| existing == code) {
        list.push(code.to_string());
    }
}

fn canonical_variant_key(code: &str) -> String {
    let bytes = code.as_bytes();
    if bytes.len() > 1
        && matches!(bytes[bytes.len() - 1], b'H' | b'V')
        && bytes[bytes.len() - 2].is_ascii_digit()
    {
        let mut normalized = code[..bytes.len() - 1].to_string();
        normalized.push((bytes[bytes.len() - 1] as char).to_ascii_lowercase());
        normalized
    } else {
        code.to_string()
    }
}

fn codes_match_variant(candidate: &str, variant_of: &str) -> bool {
    candidate.eq_ignore_ascii_case(variant_of)
        || canonical_variant_key(candidate).eq_ignore_ascii_case(&canonical_variant_key(variant_of))
}

/// Extends a base possibility list with the document's embedded signs
/// (`EmbeddedSignPossibilityRepository.getPossibilityListFor`).
///
/// An embedded sign whose `variant_of` is `X` is proposed when the user types
/// `X` itself or when any candidate already in the list matches `X`.
pub fn extend_possibilities_with_embedded(
    base_list: Vec<String>,
    code: &str,
    embedded: &EmbeddedSigns,
) -> Vec<String> {
    if embedded.signs.is_empty() {
        return base_list;
    }
    let mut result = base_list;
    if embedded.signs.iter().any(|s| s.code == code) {
        push_unique_code(&mut result, code);
    }
    for sign in &embedded.signs {
        let Some(ref variant_of) = sign.variant_of else {
            continue;
        };
        let matches_typed = codes_match_variant(code, variant_of);
        let matches_candidate = result
            .iter()
            .any(|candidate| codes_match_variant(candidate, variant_of));
        if matches_typed || matches_candidate {
            push_unique_code(&mut result, &sign.code);
        }
    }
    result
}

pub fn count_embedded_sign_uses(text: &crate::model::HieroglyphicText, code: &str) -> usize {
    fn count_in_items(items: &[crate::model::TopItem], target: &str) -> usize {
        let mut total = 0usize;
        for item in items {
            total += count_in_item(item, target);
        }
        total
    }

    fn count_in_item(item: &crate::model::TopItem, target: &str) -> usize {
        use crate::model::TopItem;
        match item {
            TopItem::Hieroglyph(h) => usize::from(h.sign_code.code == target),
            TopItem::Cadrat(c) => {
                if !c.h_boxes.is_empty() {
                    c.h_boxes
                        .iter()
                        .map(|b| count_in_items(&b.elements, target))
                        .sum()
                } else {
                    count_in_items(&c.children, target)
                }
            }
            TopItem::Cartouche(c) => count_in_items(&c.text.top_items, target),
            TopItem::Zone(z) => count_in_items(&z.content.items, target),
            TopItem::ComplexLigature(l) => {
                usize::from(l.hieroglyph.sign_code.code == target)
                    + l.before_group
                        .as_deref()
                        .map_or(0, |b| count_in_item(b, target))
                    + l.after_group
                        .as_deref()
                        .map_or(0, |a| count_in_item(a, target))
            }
            TopItem::SubCadrat(s) => count_in_items(&s.content, target),
            TopItem::Ligature(l) => l
                .hieroglyphs
                .iter()
                .filter(|h| h.sign_code.code == target)
                .count(),
            TopItem::AbsoluteGroup(g) => g
                .hieroglyphs
                .iter()
                .filter(|h| h.sign_code.code == target)
                .count(),
            TopItem::Overwrite(o) => {
                usize::from(o.first.sign_code.code == target)
                    + usize::from(o.second.sign_code.code == target)
            }
            TopItem::Insert(i) => {
                count_in_items(&i.first_items, target) + count_in_items(&i.second_items, target)
            }
            TopItem::Stack(s) => {
                count_in_items(&s.first_items, target) + count_in_items(&s.second_items, target)
            }
            TopItem::Philology(p) => count_in_items(&p.content, target),
            _ => 0,
        }
    }

    count_in_items(&text.top_items, code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mdcreader::parse_mdc_structural;

    #[test]
    fn adds_updates_counts_and_removes_embedded_signs() {
        let mut signs = EmbeddedSigns::default();
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 18"><path d="M0 0 L12 0 L12 18 L0 18 Z"/></svg>"#;
        let added = signs
            .add_sign_from_svg(svg, Some("A1"), "Custom seated man")
            .unwrap();
        assert_eq!(added.code, "sign1");
        assert_eq!(signs.max_id, 1);
        let r = embedded_sign_rendering(&added).unwrap();
        assert!((r.w - 12.0).abs() < 1e-3);
        assert!((r.h - 18.0).abs() < 1e-3);

        signs.update_sign("sign1", Some("A2"), "Updated").unwrap();
        assert_eq!(signs.signs[0].variant_of.as_deref(), Some("A2"));
        assert_eq!(signs.signs[0].description, "Updated");

        let doc = parse_mdc_structural("sign1-A1*sign1-G17").unwrap();
        assert_eq!(count_embedded_sign_uses(&doc, "sign1"), 2);
        assert_eq!(count_embedded_sign_uses(&doc, "sign2"), 0);

        assert!(signs.remove_sign("sign1"));
        assert!(!signs.remove_sign("sign1"));
        assert_eq!(signs.max_id, 1);
        assert_eq!(next_embedded_sign_code(&signs), "sign2");
    }

    #[test]
    fn rendering_data_from_svg_matches_java_embedded_signs() {
        let triangle = r#"<svg xmlns='http://www.w3.org/2000/svg' width='1600' height='1800'><path d='M 0 1800 L 800 0 L 1600 1800 Z'/></svg>"#;
        let rendering = rendering_data_from_svg(triangle.as_bytes()).expect("rendering");
        assert_eq!(rendering.w, 16.0);
        assert_eq!(rendering.h, 18.0);
        let first = rendering.zones[0].as_ref().expect("first zone");
        let second = rendering.zones[1].as_ref().expect("second zone");
        assert_eq!((first.0, first.1, first.2, first.3), (-3.5, 9.0, 4.0, 4.5));
        assert_eq!(first.4, "ec");
        assert_eq!(
            (second.0, second.1, second.2, second.3),
            (12.6875, 0.0, 8.0, 7.2)
        );
        assert_eq!(second.4, "st");
        assert!(rendering.zones[2].is_none());

        let hole = r#"<svg xmlns='http://www.w3.org/2000/svg' width='500' height='1200'><path d='M 0 0 L 500 0 L 500 1200 L 0 1200 Z M 100 100 L 100 1100 L 400 1100 L 400 100 Z'/></svg>"#;
        let rendering = rendering_data_from_svg(hole.as_bytes()).expect("rendering with hole");
        assert_eq!(rendering.w, 5.0);
        assert_eq!(rendering.h, 12.0);
        assert!(rendering.zones.iter().all(Option::is_none));
    }

    #[test]
    fn rendering_d_contour_geometry_matches_java_even_when_order_differs() {
        use crate::render::geometry::{contours_equal, contours_from_path};
        use i_overlay::core::fill_rule::FillRule;

        let triangle = r#"<svg xmlns='http://www.w3.org/2000/svg' width='1600' height='1800'><path d='M 0 1800 L 800 0 L 1600 1800 Z'/></svg>"#;
        let rendering = rendering_data_from_svg(triangle.as_bytes()).expect("triangle rendering");
        let actual = contours_from_path(&rendering.d);
        let java = vec![vec![(8.0, 0.0), (0.0, 18.0), (16.0, 18.0)]];
        assert!(contours_equal(&actual, &java, FillRule::NonZero));

        let hole = r#"<svg xmlns='http://www.w3.org/2000/svg' width='500' height='1200'><path d='M 0 0 L 500 0 L 500 1200 L 0 1200 Z M 100 100 L 100 1100 L 400 1100 L 400 100 Z'/></svg>"#;
        let rendering = rendering_data_from_svg(hole.as_bytes()).expect("hole rendering");
        let actual = contours_from_path(&rendering.d);
        let java = vec![
            vec![(4.0, 1.0), (4.0, 11.0), (1.0, 11.0), (1.0, 1.0)],
            vec![(0.0, 0.0), (0.0, 12.0), (5.0, 12.0), (5.0, 0.0)],
        ];
        assert!(contours_equal(&actual, &java, FillRule::NonZero));
    }

    #[test]
    fn extends_possibility_list_with_embedded_variants_and_transitive_signs() {
        let mut signs = EmbeddedSigns::default();
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 18"><path d="M0 0 L12 0 L12 18 L0 18 Z"/></svg>"#;
        signs
            .add_sign_from_svg(svg, Some("Y5"), "Custom mn")
            .unwrap();
        signs
            .add_sign_from_svg(svg, Some("sign1"), "Variant of sign1")
            .unwrap();

        assert_eq!(
            extend_possibilities_with_embedded(vec!["Y5".into()], "Y5", &signs),
            vec!["Y5", "sign1", "sign2"]
        );
        assert_eq!(
            extend_possibilities_with_embedded(vec!["Y5".into(), "M17".into()], "mn", &signs),
            vec!["Y5", "M17", "sign1", "sign2"]
        );
        assert_eq!(
            extend_possibilities_with_embedded(vec!["sign1".into()], "sign1", &signs),
            vec!["sign1", "sign2"]
        );
        assert_eq!(
            extend_possibilities_with_embedded(vec!["A1".into()], "A1", &signs),
            vec!["A1"]
        );
    }
}
