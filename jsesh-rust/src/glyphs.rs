/// Glyph/sign infrastructure.
///
/// Loads the glyph index exported by `jseshJsExport`
/// (`jsesh-js/packages/glyphs/data/glyph-index.json`) and lazily loads
/// `glyphs/*.json` with caching, embedded document signs, and optional user
/// font directory overrides.
use crate::model::{ModelError, ModelResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

/// Horizontal alignment of a ligature zone relative to the host sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum HorizontalGravity {
    Start,
    Center,
    End,
}

/// Vertical alignment of a ligature zone relative to the host sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum VerticalGravity {
    Top,
    Center,
    Bottom,
}

/// Where a sign can receive another sign in a ligature (`jsesh.glyphs.shape.LigatureZone`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LigatureZone {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub horizontal_gravity: HorizontalGravity,
    pub vertical_gravity: VerticalGravity,
}

impl LigatureZone {
    pub fn scaled(&self, scale: f64) -> Self {
        Self {
            x: self.x * scale,
            y: self.y * scale,
            width: self.width * scale,
            height: self.height * scale,
            horizontal_gravity: self.horizontal_gravity,
            vertical_gravity: self.vertical_gravity,
        }
    }
}

/// A sign's explicit place in a predefined ligature (`ExplicitPosition`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ExplicitPosition {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

fn parse_zone_tuple(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    gravity: &str,
) -> Option<LigatureZone> {
    let mut chars = gravity.chars();
    let h = match chars.next()? {
        's' | 'S' => HorizontalGravity::Start,
        'c' | 'C' => HorizontalGravity::Center,
        'e' | 'E' => HorizontalGravity::End,
        _ => return None,
    };
    let v = match chars.next()? {
        't' | 'T' => VerticalGravity::Top,
        'c' | 'C' => VerticalGravity::Center,
        'b' | 'B' => VerticalGravity::Bottom,
        _ => return None,
    };
    Some(LigatureZone {
        x,
        y,
        width,
        height,
        horizontal_gravity: h,
        vertical_gravity: v,
    })
}

fn parse_zone_value(value: &serde_json::Value) -> Option<LigatureZone> {
    let arr = value.as_array()?;
    let x = arr.first()?.as_f64()?;
    let y = arr.get(1)?.as_f64()?;
    let width = arr.get(2)?.as_f64()?;
    let height = arr.get(3)?.as_f64()?;
    let gravity = arr.get(4)?.as_str()?;
    parse_zone_tuple(x, y, width, height, gravity)
}

fn parse_ligatures_map(value: &serde_json::Value) -> HashMap<Vec<String>, Vec<ExplicitPosition>> {
    let mut map = HashMap::new();
    let Some(entries) = value.as_array() else {
        return map;
    };
    for entry in entries {
        let Some(pair) = entry.as_array() else {
            continue;
        };
        let (Some(codes_val), Some(pos_val)) = (pair.first(), pair.get(1)) else {
            continue;
        };
        let Some(code_arr) = codes_val.as_array() else {
            continue;
        };
        let Some(pos_arr) = pos_val.as_array() else {
            continue;
        };
        let codes: Option<Vec<String>> = code_arr
            .iter()
            .map(|c| c.as_str().map(str::to_string))
            .collect();
        let positions: Option<Vec<ExplicitPosition>> = pos_arr
            .iter()
            .map(|p| {
                let coords = p.as_array()?;
                Some(ExplicitPosition {
                    x: coords.first()?.as_f64()?,
                    y: coords.get(1)?.as_f64()?,
                    scale: coords.get(2)?.as_f64()?,
                })
            })
            .collect();
        if let (Some(c), Some(p)) = (codes, positions) {
            map.insert(c, p);
        }
    }
    map
}

/// Glyph index data matching exported `glyph-index.json`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GlyphIndex {
    #[serde(default)]
    pub format: i64,
    /// Canonical code mapping (phonetic -> Gardiner, etc.).
    #[serde(default)]
    pub canonical: HashMap<String, String>,
    /// Predefined ligatures (`[codes, [[x, y, scale], ...]]`).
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

    /// Resolve canonical code (`ManuelDeCodage.getCanonicalCode`):
    /// maps phonetic codes via `canonical` and lowercases a trailing `H`/`V` after a digit.
    pub fn canonical_code(&self, code: &str) -> String {
        if let Some(result) = self.canonical.get(code) {
            return result.clone();
        }
        let bytes = code.as_bytes();
        if bytes.len() > 1
            && (bytes[bytes.len() - 1] == b'H' || bytes[bytes.len() - 1] == b'V')
            && bytes[bytes.len() - 2].is_ascii_digit()
        {
            let mut fixed = code[..code.len() - 1].to_string();
            fixed.push((bytes[bytes.len() - 1] as char).to_ascii_lowercase());
            if let Some(result) = self.canonical.get(&fixed) {
                return result.clone();
            }
            return fixed;
        }
        code.to_string()
    }

    /// Native glyph size `(width, height)` for a canonical code, if known (`f64`).
    pub fn size_f64(&self, code: &str) -> Option<(f64, f64)> {
        let entry = self.glyphs.get(code)?;
        let arr = entry.as_array()?;
        let w = arr.first()?.as_f64()?;
        let h = arr.get(1)?.as_f64()?;
        Some((w, h))
    }

    /// Native glyph size `(width, height)` for a canonical code, if known.
    pub fn size(&self, code: &str) -> Option<(f32, f32)> {
        let (w, h) = self.size_f64(code)?;
        Some((w as f32, h as f32))
    }

    /// Ligature zone `index` (`0`: before, `1`: after, `2`: below) for a canonical code.
    pub fn ligature_zone(&self, code: &str, index: usize) -> Option<LigatureZone> {
        let arr = self.glyphs.get(code)?.as_array()?;
        let zones = arr.get(2)?.as_array()?;
        let zone = zones.get(index)?;
        if zone.is_null() {
            return None;
        }
        parse_zone_value(zone)
    }

    /// Predefined explicit positions for a sequence of canonical sign codes, if any.
    pub fn ligature_positions<S: AsRef<str>>(&self, codes: &[S]) -> Option<Vec<ExplicitPosition>> {
        let entries = self.ligatures.as_array()?;
        for entry in entries {
            let pair = entry.as_array()?;
            let entry_codes = pair.first()?.as_array()?;
            if entry_codes.len() != codes.len() {
                continue;
            }
            let matches = entry_codes
                .iter()
                .zip(codes.iter())
                .all(|(expected, actual)| expected.as_str() == Some(actual.as_ref()));
            if matches {
                return pair
                    .get(1)?
                    .as_array()?
                    .iter()
                    .map(|p| {
                        let coords = p.as_array()?;
                        Some(ExplicitPosition {
                            x: coords.first()?.as_f64()?,
                            y: coords.get(1)?.as_f64()?,
                            scale: coords.get(2)?.as_f64()?,
                        })
                    })
                    .collect();
            }
        }
        None
    }
}

/// A loaded glyph shape (SVG path data).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct GlyphShape {
    /// SVG path data.
    #[serde(default)]
    pub d: String,
    /// Whether the SVG path uses the even-odd fill rule (`evenOdd` in JSON).
    #[serde(default, rename = "evenOdd")]
    pub even_odd: bool,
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

fn load_glyph_shape_from_dir(dir: &Path, code: &str) -> ModelResult<GlyphShape> {
    let name = file_name_for_code(code);
    let path = dir.join(format!("{name}.json"));
    let data = std::fs::read_to_string(&path)
        .map_err(|e| ModelError::ParserError(format!("read glyph shape {code}: {e}")))?;
    let shape: GlyphShape = serde_json::from_str(&data)
        .map_err(|e| ModelError::ParserError(format!("parse glyph shape {code}: {e}")))?;
    Ok(shape)
}

fn load_user_glyph_entry(user_root: &Path, code: &str) -> Option<(GlyphShape, Option<(f64, f64)>)> {
    for dir in [user_root.join("glyphs"), user_root.to_path_buf()] {
        if let Ok(shape) = load_glyph_shape_from_dir(&dir, code) {
            let bounds = crate::render::path::path_bounds(&crate::render::path::parse_path(&shape.d));
            let size = (!bounds.is_empty()).then_some((bounds.width, bounds.height));
            return Some((shape, size));
        }
        let mut svg_candidates = Vec::new();
        if crate::sign_import::is_valid_glyph_code(code) {
            svg_candidates.push(dir.join(format!("{code}.svg")));
        }
        let hashed = file_name_for_code(code);
        svg_candidates.push(dir.join(format!("{hashed}.svg")));
        for svg_path in svg_candidates {
            if let Ok(bytes) = std::fs::read(&svg_path) {
                if let Ok((shape, w, h)) = crate::sign_import::svg_bytes_to_shape_and_size(&bytes) {
                    return Some((shape, Some((w, h))));
                }
            }
        }
    }
    None
}

/// Load a single glyph shape JSON (`glyphs/<file>.json`).
pub fn load_glyph_shape(glyphs_dir: &str, code: &str) -> ModelResult<GlyphShape> {
    load_glyph_shape_from_dir(Path::new(glyphs_dir), code)
}

/// Provider of glyph shapes.
pub trait GlyphProvider {
    /// Resolve canonical code.
    fn canonical_code(&self, code: &str) -> String;
    /// Load a glyph shape by (canonical or phonetic) code.
    fn shape(&self, code: &str) -> ModelResult<GlyphShape>;
    /// All known canonical codes.
    fn codes(&self) -> Vec<String>;
    /// Native glyph size (width, height) if known.
    fn size(&self, _code: &str) -> Option<(f32, f32)> {
        None
    }
    /// Native glyph size (width, height) at full `f64` precision, if known.
    fn size_f64(&self, code: &str) -> Option<(f64, f64)> {
        self.size(code).map(|(w, h)| (w as f64, h as f64))
    }
    /// Ligature zone `index` (`0`: before, `1`: after, `2`: below) if known.
    fn ligature_zone(&self, _code: &str, _index: usize) -> Option<LigatureZone> {
        None
    }
    /// Predefined explicit positions for a ligature sequence, if any.
    fn ligature_positions(&self, _codes: &[&str]) -> Option<Vec<ExplicitPosition>> {
        None
    }
}

/// File-based provider reading `glyph-index.json` + `glyphs/*.json`.
///
/// Provides **lazy** `glyphs/*.json` loading + in-memory cache, optional
/// `user_glyphs_dir` (user font directory checked before built-in glyphs),
/// and embedded document signs (`signN`).
pub struct FileGlyphProvider {
    pub index: GlyphIndex,
    pub glyphs_dir: String,
    /// Optional user font directory (`<dir>/glyphs/*.json` or `<dir>/*.json` checked first).
    pub user_glyphs_dir: Option<String>,
    /// Embedded document signs (`embedded-signs`; checked for `signN`).
    pub embedded: Option<crate::embedded_signs::EmbeddedSigns>,
    /// Parsed predefined ligature lookup keyed by canonical sign code sequence.
    ligatures: HashMap<Vec<String>, Vec<ExplicitPosition>>,
    /// Lazy shape cache keyed by canonical code.
    cache: std::sync::Mutex<HashMap<String, GlyphShape>>,
    /// Cached user-dir glyph dimensions keyed by canonical code.
    user_sizes: std::sync::Mutex<HashMap<String, Option<(f64, f64)>>>,
}

impl FileGlyphProvider {
    pub fn new(data_dir: &str) -> ModelResult<Self> {
        let root = Path::new(data_dir);
        let index_path = root.join("glyph-index.json");
        let index = load_glyph_index(index_path.to_str().ok_or_else(|| {
            ModelError::ParserError("invalid glyph-index path encoding".to_string())
        })?)?;
        let ligatures = parse_ligatures_map(&index.ligatures);
        let glyphs_dir = root.join("glyphs").to_string_lossy().into_owned();
        Ok(Self {
            index,
            glyphs_dir,
            user_glyphs_dir: None,
            embedded: None,
            ligatures,
            cache: std::sync::Mutex::new(HashMap::new()),
            user_sizes: std::sync::Mutex::new(HashMap::new()),
        })
    }

    /// Use a user font directory (`<dir>/glyphs/*.json` or `<dir>/*.json` checked first).
    pub fn with_user_font_directory(mut self, dir: impl Into<String>) -> Self {
        self.user_glyphs_dir = Some(dir.into());
        self
    }

    /// Replace or clear the user font directory and invalidate the shape cache.
    pub fn set_user_font_directory(&mut self, dir: Option<String>) {
        self.user_glyphs_dir = dir;
        self.clear_cache();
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
        if let Ok(mut sizes) = self.user_sizes.lock() {
            sizes.clear();
        }
    }

    /// Number of cached shapes.
    pub fn cached_len(&self) -> usize {
        self.cache.lock().map(|c| c.len()).unwrap_or(0)
    }

    fn find_embedded(&self, code: &str) -> Option<&crate::embedded_signs::EmbeddedSign> {
        let embedded = self.embedded.as_ref()?;
        if let Some(id) = crate::embedded_signs::embedded_sign_id(code) {
            return embedded
                .signs
                .iter()
                .find(|s| crate::embedded_signs::embedded_sign_id(&s.code) == Some(id));
        }
        embedded.signs.iter().find(|s| s.code == code)
    }
}

impl GlyphProvider for FileGlyphProvider {
    fn canonical_code(&self, code: &str) -> String {
        if let Some(sign) = self.find_embedded(code) {
            return sign.code.clone();
        }
        self.index.canonical_code(code)
    }

    fn shape(&self, code: &str) -> ModelResult<GlyphShape> {
        let canonical = self.canonical_code(code);
        // 1. cache
        if let Ok(cache) = self.cache.lock() {
            if let Some(shape) = cache.get(&canonical) {
                return Ok(shape.clone());
            }
        }
        // 2. embedded document signs (`signN`)
        if let Some(sign) = self.find_embedded(&canonical) {
            let shape = match crate::embedded_signs::embedded_sign_rendering(sign) {
                Some(r) => GlyphShape {
                    d: r.d,
                    even_odd: false,
                },
                None => GlyphShape::default(),
            };
            if let Ok(mut cache) = self.cache.lock() {
                cache.insert(canonical, shape.clone());
            }
            return Ok(shape);
        }
        // 3. user font directory first (`<user_dir>/glyphs/*.json|.svg`, then `<user_dir>/*.json|.svg`)
        let mut result: Option<GlyphShape> = None;
        if let Some(user_dir) = &self.user_glyphs_dir {
            let user_root = Path::new(user_dir);
            if let Some((shape, size)) = load_user_glyph_entry(user_root, &canonical) {
                if let Ok(mut sizes) = self.user_sizes.lock() {
                    sizes.insert(canonical.clone(), size);
                }
                result = Some(shape);
            }
        }
        // 4. built-in `glyphs/`
        let shape = match result {
            Some(shape) => shape,
            None => load_glyph_shape_from_dir(Path::new(&self.glyphs_dir), &canonical)?,
        };
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(canonical, shape.clone());
        }
        Ok(shape)
    }

    fn codes(&self) -> Vec<String> {
        let mut codes = self.index.codes();
        if let Some(user_dir) = &self.user_glyphs_dir {
            let user_root = Path::new(user_dir);
            for dir in [user_root.join("glyphs"), user_root.to_path_buf()] {
                if let Ok(entries) = std::fs::read_dir(dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path
                            .extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
                        {
                            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                                if !codes.iter().any(|c| c == stem) {
                                    codes.push(stem.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some(embedded) = &self.embedded {
            for sign in &embedded.signs {
                if !self.index.glyphs.contains_key(&sign.code) {
                    codes.push(sign.code.clone());
                }
            }
        }
        codes
    }

    fn size_f64(&self, code: &str) -> Option<(f64, f64)> {
        let canonical = self.canonical_code(code);
        if let Some(sign) = self.find_embedded(&canonical) {
            let rendering = crate::embedded_signs::embedded_sign_rendering(sign)?;
            return Some((rendering.w, rendering.h));
        }
        if let Some(user_dir) = &self.user_glyphs_dir {
            if let Ok(sizes) = self.user_sizes.lock() {
                if let Some(cached) = sizes.get(&canonical) {
                    if cached.is_some() {
                        return *cached;
                    }
                    return self.index.size_f64(&canonical);
                }
            }
            if let Some((shape, size)) = load_user_glyph_entry(Path::new(user_dir), &canonical) {
                if let Ok(mut cache) = self.cache.lock() {
                    cache.insert(canonical.clone(), shape);
                }
                if let Ok(mut sizes) = self.user_sizes.lock() {
                    sizes.insert(canonical.clone(), size);
                }
                if size.is_some() {
                    return size;
                }
            } else if let Ok(mut sizes) = self.user_sizes.lock() {
                sizes.insert(canonical.clone(), None);
            }
        }
        self.index.size_f64(&canonical)
    }

    fn size(&self, code: &str) -> Option<(f32, f32)> {
        self.size_f64(code).map(|(w, h)| (w as f32, h as f32))
    }

    fn ligature_zone(&self, code: &str, index: usize) -> Option<LigatureZone> {
        let canonical = self.canonical_code(code);
        if let Some(sign) = self.find_embedded(&canonical) {
            let rendering = crate::embedded_signs::embedded_sign_rendering(sign)?;
            let zone = rendering.zones.get(index)?.as_ref()?;
            return parse_zone_tuple(zone.0, zone.1, zone.2, zone.3, &zone.4);
        }
        self.index.ligature_zone(&canonical, index)
    }

    fn ligature_positions(&self, codes: &[&str]) -> Option<Vec<ExplicitPosition>> {
        let canonical_codes: Vec<String> = codes.iter().map(|c| self.canonical_code(c)).collect();
        self.ligatures.get(&canonical_codes).cloned()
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

#[cfg(test)]
mod user_svg_tests {
    use super::*;

    #[test]
    fn loads_custom_svg_from_user_glyph_directory() {
        let root = std::env::temp_dir().join(format!("jsesh_user_svg_{}", std::process::id()));
        let user_dir = root.join("user");
        let built_in_dir = root.join("builtin");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&user_dir).unwrap();
        std::fs::create_dir_all(built_in_dir.join("glyphs")).unwrap();
        std::fs::write(
            built_in_dir.join("glyph-index.json"),
            r#"{"glyphs":{"A1":{"w":15.0,"h":18.0}},"phonetic":{},"ligatures":{}}"#,
        )
        .unwrap();
        std::fs::write(
            built_in_dir.join("glyphs").join("_a1.json"),
            r#"{"d":"M0 0L15 0L15 18L0 18Z"}"#,
        )
        .unwrap();
        std::fs::write(
            user_dir.join("Z99.svg"),
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 18"><path d="M0 0 H9 V18 H0 Z"/></svg>"#,
        )
        .unwrap();

        let provider = FileGlyphProvider::new(built_in_dir.to_str().unwrap())
            .unwrap()
            .with_user_font_directory(user_dir.to_str().unwrap());
        let shape = provider.shape("Z99").unwrap();
        assert!(!shape.d.is_empty());
        let sz = provider.size_f64("Z99").unwrap();
        assert!((sz.0 - 9.0).abs() < 1e-3);
        assert!((sz.1 - 18.0).abs() < 1e-3);
        assert!(provider.codes().iter().any(|c| c == "Z99"));

        let _ = std::fs::remove_dir_all(&root);
    }
}
