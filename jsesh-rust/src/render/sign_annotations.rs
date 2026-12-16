//! Annotations of signs and zones in SVG output (`data-jsesh-*`).
//! Port of `jsesh-js/packages/core/src/render/sign-annotations.ts`.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::layout_settings::{format_layout_setting, SettingValue, LAYOUT_SETTINGS};
use crate::model::{Hieroglyph, ModelWordEnding, Zone};

pub const SIGN_ANNOTATION_PREFIX: &str = "data-jsesh-";

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SvgSignAnnotationOptions {
    pub code: bool,
    pub sid: bool,
    pub ending: bool,
    pub grammar: bool,
    pub zone: bool,
    #[serde(alias = "exportedModifiers")]
    pub exported_modifiers: String,
}

impl SvgSignAnnotationOptions {
    pub fn default_annotations() -> Self {
        Self {
            code: true,
            sid: true,
            ending: false,
            grammar: false,
            zone: true,
            exported_modifiers: String::new(),
        }
    }

    pub fn code_only() -> Self {
        Self {
            code: true,
            ..Self::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        !self.code
            && !self.sid
            && !self.ending
            && !self.grammar
            && !self.zone
            && self.exported_modifiers.trim().is_empty()
    }
}

pub fn check_modifier_list(list: &str) -> Option<String> {
    parse_modifier_list(list).err()
}

pub trait SignAnnotator {
    fn sign(&self, h: &Hieroglyph) -> Vec<(String, String)>;
    fn zone(&self, _z: &Zone) -> Vec<(String, String)> {
        Vec::new()
    }
}

pub fn is_valid_annotation_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_lowercase() {
        return false;
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

pub fn parse_modifier_list(list: &str) -> Result<Vec<(String, String)>, String> {
    let reserved: HashSet<&str> = ["code", "sid", "ending", "grammar", "zone"]
        .into_iter()
        .collect();
    let mut result = Vec::new();
    let mut seen_modifiers = HashSet::new();
    let mut used_attrs: HashMap<String, String> = HashMap::new();

    for raw in list.split(',') {
        let entry = raw.trim();
        if entry.is_empty() {
            continue;
        }
        let (modifier, attribute) = if let Some(eq) = entry.find('=') {
            (entry[..eq].trim(), entry[eq + 1..].trim().to_string())
        } else {
            (entry, entry.to_ascii_lowercase())
        };
        if modifier.is_empty() {
            return Err(format!("missing modifier name in \"{entry}\""));
        }
        if !is_valid_annotation_name(&attribute) {
            return Err(format!(
                "invalid attribute name \"{attribute}\" (lower-case letters, digits and '-' only; use name=attribute)"
            ));
        }
        if reserved.contains(attribute.as_str()) {
            return Err(format!("reserved attribute name \"{attribute}\""));
        }
        if !seen_modifiers.insert(modifier.to_string()) {
            return Err(format!("modifier \"{modifier}\" listed twice"));
        }
        if let Some(prev) = used_attrs.get(&attribute) {
            return Err(format!(
                "modifiers \"{prev}\" and \"{modifier}\" both give attribute \"{attribute}\""
            ));
        }
        used_attrs.insert(attribute.clone(), modifier.to_string());
        result.push((
            modifier.to_string(),
            format!("{SIGN_ANNOTATION_PREFIX}{attribute}"),
        ));
    }
    Ok(result)
}

pub struct ConfigurableSignAnnotator<F>
where
    F: Fn(&str) -> String,
{
    options: SvgSignAnnotationOptions,
    exported: HashMap<String, String>,
    canonical_code: F,
}

impl<F> ConfigurableSignAnnotator<F>
where
    F: Fn(&str) -> String,
{
    pub fn new(options: SvgSignAnnotationOptions, canonical_code: F) -> Result<Self, String> {
        let pairs = parse_modifier_list(&options.exported_modifiers)?;
        let exported = pairs.into_iter().collect();
        Ok(Self {
            options,
            exported,
            canonical_code,
        })
    }
}

impl<F> SignAnnotator for ConfigurableSignAnnotator<F>
where
    F: Fn(&str) -> String,
{
    fn sign(&self, h: &Hieroglyph) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        if self.options.code {
            let k = format!("{SIGN_ANNOTATION_PREFIX}code");
            seen.insert(k.clone());
            out.push((k, (self.canonical_code)(&h.sign_code.code)));
        }
        if self.options.sid {
            if let Some(sid) = h
                .modifiers
                .iter()
                .find(|m| m.name == "sid")
                .and_then(|m| m.value.as_deref())
                .and_then(|v| v.parse::<i32>().ok())
            {
                let k = format!("{SIGN_ANNOTATION_PREFIX}sid");
                seen.insert(k.clone());
                out.push((k, sid.to_string()));
            }
        }
        if self.options.ending {
            let val = match h.ending_code {
                ModelWordEnding::WordEnd => Some("word"),
                ModelWordEnding::SentenceEnd => Some("sentence"),
                ModelWordEnding::None => None,
            };
            if let Some(v) = val {
                let k = format!("{SIGN_ANNOTATION_PREFIX}ending");
                seen.insert(k.clone());
                out.push((k, v.to_string()));
            }
        }
        if self.options.grammar && h.is_grammar {
            let k = format!("{SIGN_ANNOTATION_PREFIX}grammar");
            seen.insert(k.clone());
            out.push((k, "true".to_string()));
        }
        for m in &h.modifiers {
            if let Some(attr) = self.exported.get(&m.name) {
                if seen.insert(attr.clone()) {
                    let v = m.value.clone().unwrap_or_else(|| "true".to_string());
                    out.push((attr.clone(), v));
                }
            }
        }
        out
    }

    fn zone(&self, z: &Zone) -> Vec<(String, String)> {
        if self.options.zone {
            vec![(
                format!("{SIGN_ANNOTATION_PREFIX}zone"),
                zone_mdc_options(z),
            )]
        } else {
            Vec::new()
        }
    }
}

pub fn zone_mdc_options(zone: &Zone) -> String {
    let mut options = Vec::new();
    for definition in LAYOUT_SETTINGS {
        if let Some((_, value)) = zone
            .properties
            .layout_settings
            .iter()
            .find(|(name, _)| name == definition.name)
        {
            let value = match value {
                SettingValue::Length(length) => SettingValue::Length(length.round()),
                other => *other,
            };
            options.push(format!(
                "{}={}",
                definition.name,
                format_layout_setting(definition.name, value)
            ));
        }
    }
    for (name, value) in [
        ("scale", zone.properties.scale),
        ("width", zone.properties.width),
        ("height", zone.properties.height),
        ("tabgap", zone.properties.tab_gap),
        ("separator", zone.properties.separator),
    ] {
        if let Some(v) = value {
            options.push(format!("{name}={v}"));
        }
    }
    if zone.properties.frame {
        options.push("frame".to_string());
    }
    if zone.properties.fill {
        options.push("fill=yes".to_string());
    }
    options.join(",")
}
