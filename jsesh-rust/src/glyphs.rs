/// Glyph/sign infrastructure (Phase 5 minimal).
///
/// Loads the glyph index exported by `jseshJsExport`
/// (`jsesh-js/packages/glyphs/data/glyph-index.json`).
use crate::model::{ModelError, ModelResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Glyph index data (subset matching exported `glyph-index.json`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GlyphIndex {
    #[serde(default)]
    pub format: i64,
    /// Canonical code mapping (phonetic -> Gardiner, etc.).
    #[serde(default)]
    pub canonical: HashMap<String, String>,
    /// Predefined ligatures.
    #[serde(default)]
    pub ligatures: serde_json::Value,
    /// Signs by canonical code. Values are `[w,h]` or `[w,h,zones]`.
    #[serde(default)]
    pub glyphs: HashMap<String, serde_json::Value>,
}

impl GlyphIndex {
    /// All canonical sign codes.
    pub fn codes(&self) -> Vec<String> {
        self.glyphs.keys().cloned().collect()
    }

    /// Number of signs.
    pub fn len(&self) -> usize {
        self.glyphs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.glyphs.is_empty()
    }

    /// Resolve canonical code.
    pub fn canonical_code(&self, code: &str) -> String {
        self.canonical
            .get(code)
            .cloned()
            .unwrap_or_else(|| code.to_string())
    }
}

/// A loaded glyph shape (SVG path data).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct GlyphShape {
    /// SVG path data.
    #[serde(default)]
    pub d: String,
}

/// File name (without extension) for a sign in the `glyphs/` folder.
///
/// Mirrors `@jsesh/glyphs` `fileNameForCode`: lowercase + digits kept,
/// uppercase -> `_` + lowercase, other chars -> `-hex-`.
pub fn file_name_for_code(code: &str) -> String {
    let mut result = String::new();
    for c in code.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            result.push(c);
        } else if c.is_ascii_uppercase() {
            result.push('_');
            result.push(c.to_ascii_lowercase());
        } else {
            result.push('-');
            result.push_str(&format!("{:x}", c as u32));
            result.push('-');
        }
    }
    result
}

/// Load a single glyph shape JSON (`glyphs/<file>.json`).
pub fn load_glyph_shape(glyphs_dir: &str, code: &str) -> ModelResult<GlyphShape> {
    let name = file_name_for_code(code);
    let path = format!("{}/{}.json", glyphs_dir.trim_end_matches('/'), name);
    let data = std::fs::read_to_string(&path)
        .map_err(|e| ModelError::ParserError(format!("read glyph shape {code}: {e}")))?;
    let shape: GlyphShape = serde_json::from_str(&data)
        .map_err(|e| ModelError::ParserError(format!("parse glyph shape {code}: {e}")))?;
    Ok(shape)
}

/// Provider of glyph shapes (Phase 5).
pub trait GlyphProvider {
    /// Resolve canonical code.
    fn canonical_code(&self, code: &str) -> String;
    /// Load a glyph shape by (canonical) code.
    fn shape(&self, code: &str) -> ModelResult<GlyphShape>;
    /// All known canonical codes.
    fn codes(&self) -> Vec<String>;
    /// Native glyph size (width, height) if known (Phase 5).
    fn size(&self, _code: &str) -> Option<(f32, f32)> {
        None
    }
}

/// File-based provider reading `glyph-index.json` + `glyphs/*.json`.
///
/// Faz 3: **lazy** `glyphs/*.json` loading + in-memory cache, optional
/// `user_glyphs_dir` (a user font directory; its `glyphs/` checked first).
pub struct FileGlyphProvider {
    pub index: GlyphIndex,
    pub glyphs_dir: String,
    /// Optional user font directory (glyphs read first if present there).
    pub user_glyphs_dir: Option<String>,
    /// Embedded document signs (`embedded-signs`; checked for `signN`).
    pub embedded: Option<crate::embedded_signs::EmbeddedSigns>,
    /// Lazy shape cache keyed by canonical code.
    cache: std::sync::Mutex<HashMap<String, GlyphShape>>,
}

impl FileGlyphProvider {
    pub fn new(data_dir: &str) -> ModelResult<Self> {
        let trimmed = data_dir.trim_end_matches('/');
        let index = load_glyph_index(&format!("{trimmed}/glyph-index.json"))?;
        Ok(Self {
            index,
            glyphs_dir: format!("{trimmed}/glyphs"),
            user_glyphs_dir: None,
            embedded: None,
            cache: std::sync::Mutex::new(HashMap::new()),
        })
    }

    /// Use a user font directory (`glyphs/*.json` there checked first).
    pub fn with_user_font_directory(mut self, dir: impl Into<String>) -> Self {
        self.user_glyphs_dir = Some(dir.into());
        self
    }

    /// Use embedded document signs (`embedded-signs`; checked for `signN`).
    pub fn with_embedded_signs(mut self, embedded: crate::embedded_signs::EmbeddedSigns) -> Self {
        self.embedded = Some(embedded);
        self
    }

    /// Clear the lazy cache.
    pub fn clear_cache(&self) {
        if let Ok(mut cache) = self.cache.lock() {
            cache.clear();
        }
    }

    /// Number of cached shapes.
    pub fn cached_len(&self) -> usize {
        self.cache.lock().map(|c| c.len()).unwrap_or(0)
    }
}

impl GlyphProvider for FileGlyphProvider {
    fn canonical_code(&self, code: &str) -> String {
        self.index.canonical_code(code)
    }
    fn shape(&self, code: &str) -> ModelResult<GlyphShape> {
        let canonical = self.index.canonical_code(code);
        // 1. cache
        if let Ok(cache) = self.cache.lock() {
            if let Some(shape) = cache.get(&canonical) {
                return Ok(shape.clone());
            }
        }
        // 2. embedded document signs (`signN`)
        if let Some(embedded) = &self.embedded {
            if let Some(sign) = embedded.signs.iter().find(|s| s.code == canonical) {
                let shape = match crate::embedded_signs::embedded_sign_rendering(sign) {
                    Some(r) => GlyphShape { d: r.d },
                    None => GlyphShape { d: String::new() },
                };
                if let Ok(mut cache) = self.cache.lock() {
                    cache.insert(canonical, shape.clone());
                }
                return Ok(shape);
            }
        }
        // 3. user font directory first
        let mut result: Option<GlyphShape> = None;
        if let Some(user_dir) = &self.user_glyphs_dir {
            let user_glyphs = format!("{}/glyphs", user_dir.trim_end_matches('/'));
            if let Ok(shape) = load_glyph_shape(&user_glyphs, &canonical) {
                result = Some(shape);
            }
        }
        // 3. built-in `glyphs/`
        let shape = match result {
            Some(shape) => shape,
            None => load_glyph_shape(&self.glyphs_dir, &canonical)?,
        };
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(canonical, shape.clone());
        }
        Ok(shape)
    }
    fn codes(&self) -> Vec<String> {
        self.index.codes()
    }
    fn size(&self, code: &str) -> Option<(f32, f32)> {
        let canonical = self.index.canonical_code(code);
        let entry = self.index.glyphs.get(&canonical)?;
        let arr = entry.as_array()?;
        let w = arr.first()?.as_f64()? as f32;
        let h = arr.get(1)?.as_f64()? as f32;
        Some((w, h))
    }
}

/// Load a `glyph-index.json` file.
pub fn load_glyph_index(path: &str) -> ModelResult<GlyphIndex> {
    let data = std::fs::read_to_string(path)
        .map_err(|e| ModelError::ParserError(format!("read glyph-index: {e}")))?;
    let index: GlyphIndex = serde_json::from_str(&data)
        .map_err(|e| ModelError::ParserError(format!("parse glyph-index: {e}")))?;
    Ok(index)
}
