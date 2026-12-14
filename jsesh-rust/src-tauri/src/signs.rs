use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use jsesh_rust::{GlyphProvider, SignDatabase};

use crate::state::{
    default_glyph_data_dir, normalize_optional_dir, resolve_user_glyph_dir, EditorManagerState,
    GlyphProviderCache, GlyphProviderState, SignDatabaseState,
};

/// JSON payload for `SignInfo` sent over Tauri IPC (`code` serialized as a string).
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct SignInfoPayload {
    pub(crate) code: String,
    pub(crate) name_en: String,
    pub(crate) name_fr: Option<String>,
    pub(crate) unicode: Option<String>,
    pub(crate) category: jsesh_rust::SignCategory,
    pub(crate) sign_type: jsesh_rust::SignType,
    pub(crate) family: Option<String>,
    pub(crate) always_displayed: bool,
    pub(crate) values: Vec<String>,
    pub(crate) tags: Vec<String>,
    pub(crate) variants: Vec<jsesh_rust::SignVariant>,
    pub(crate) contains: Vec<String>,
    pub(crate) description: String,
}

impl From<jsesh_rust::SignInfo> for SignInfoPayload {
    fn from(info: jsesh_rust::SignInfo) -> Self {
        Self {
            code: info.code.code,
            name_en: info.name_en,
            name_fr: info.name_fr,
            unicode: info.unicode,
            category: info.category,
            sign_type: info.sign_type,
            family: info.family,
            always_displayed: info.always_displayed,
            values: info.values,
            tags: info.tags,
            variants: info.variants,
            contains: info.contains,
            description: info.description,
        }
    }
}

pub(crate) fn get_sign_info_json(db: &dyn SignDatabase, code: &str) -> Result<String, String> {
    let mdc_code = jsesh_rust::ManuelDeCodage::parse(code.trim()).map_err(|e| format!("{e:?}"))?;
    let sign = db.get_sign_by_code(&mdc_code).map_err(|e| format!("{e:?}"))?;
    serde_json::to_string(&SignInfoPayload::from(sign)).map_err(|e| e.to_string())
}

pub(crate) fn list_sign_info_json(db: &dyn SignDatabase) -> Result<String, String> {
    let signs: Vec<SignInfoPayload> = db
        .list_signs()
        .map_err(|e| format!("{e:?}"))?
        .into_iter()
        .map(SignInfoPayload::from)
        .collect();
    let count = signs.len();
    serde_json::to_string(&serde_json::json!({ "sign_count": count, "signs": signs }))
        .map_err(|e| e.to_string())
}

pub(crate) fn search_signs_json(db: &dyn SignDatabase, pattern: &str) -> Result<String, String> {
    let signs: Vec<SignInfoPayload> = db
        .search_signs(pattern)
        .map_err(|e| format!("{e:?}"))?
        .into_iter()
        .map(SignInfoPayload::from)
        .collect();
    serde_json::to_string(&signs).map_err(|e| e.to_string())
}

pub(crate) fn list_sign_families_json(db: &dyn SignDatabase) -> Result<String, String> {
    let families = db.list_sign_families().map_err(|e| format!("{e:?}"))?;
    serde_json::to_string(&families).map_err(|e| e.to_string())
}

pub(crate) fn list_basic_hieroglyph_groups_helper(
    db: &dyn SignDatabase,
) -> Result<Vec<jsesh_rust::BasicHieroglyphGroup>, String> {
    jsesh_rust::basic_hieroglyph_groups(db).map_err(|e| format!("{e:?}"))
}

pub(crate) fn list_signs_for_family_json(
    db: &dyn SignDatabase,
    family: &str,
    include_variants: bool,
) -> Result<String, String> {
    let signs: Vec<SignInfoPayload> = db
        .signs_for_family(family, include_variants)
        .map_err(|e| format!("{e:?}"))?
        .into_iter()
        .map(SignInfoPayload::from)
        .collect();
    serde_json::to_string(&signs).map_err(|e| e.to_string())
}

pub(crate) fn get_glyph_shape_json(
    cache: &Mutex<GlyphProviderCache>,
    code: &str,
    data_dir: PathBuf,
    user_dir: Option<PathBuf>,
) -> Result<String, String> {
    let provider = {
        let mut guard = cache
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_dir, user_dir)?
    };
    let shape = provider.shape(code).map_err(|e| format!("{e:?}"))?;
    serde_json::to_string(&shape).map_err(|e| e.to_string())
}

pub(crate) fn build_sign_info_editor_model(
    snapshot: jsesh_rust::SignInfoEditorSnapshot,
    sign_codes: Vec<String>,
) -> Result<jsesh_rust::SignInfoModel, String> {
    jsesh_rust::model_from_snapshot(snapshot, sign_codes)
}

#[tauri::command]
pub(crate) fn sync_sign_info_editor_model(
    state: tauri::State<Mutex<jsesh_rust::SignInfoModel>>,
    snapshot: String,
    sign_codes: Vec<String>,
) -> Result<(), String> {
    let snapshot: jsesh_rust::SignInfoEditorSnapshot = serde_json::from_str(&snapshot)
        .map_err(|error| format!("Invalid sign-info editor snapshot: {error}"))?;
    let updated = build_sign_info_editor_model(snapshot, sign_codes)?;
    let mut model = state
        .lock()
        .map_err(|error| format!("Sign-info model lock error: {error}"))?;
    *model = updated;
    Ok(())
}

#[tauri::command]
pub(crate) fn get_sign_info_editor_model(
    state: tauri::State<Mutex<jsesh_rust::SignInfoModel>>,
) -> Result<String, String> {
    let model = state
        .lock()
        .map_err(|error| format!("Sign-info model lock error: {error}"))?;
    let tags = model
        .tags()
        .into_iter()
        .map(|tag| {
            serde_json::json!({
                "name": tag,
                "userDefined": model.is_user_tag(tag).unwrap_or(false),
                "labels": model.labels_for_tag(tag).unwrap_or(&[]),
            })
        })
        .collect::<Vec<_>>();
    serde_json::to_string(&serde_json::json!({
        "codes": model.codes(),
        "signs": model.sign_info_list(),
        "tags": tags,
    }))
    .map_err(|error| error.to_string())
}

/// Get sign information for a given MDC code.
#[tauri::command]
pub(crate) fn get_sign_info(
    state: tauri::State<SignDatabaseState>,
    code: String,
) -> Result<String, String> {
    get_sign_info_json(&*state.0, &code)
}

/// List available sign info (`{"sign_count": N, "signs": [...]}`).
#[tauri::command]
pub(crate) fn list_sign_info(state: tauri::State<SignDatabaseState>) -> Result<String, String> {
    list_sign_info_json(&*state.0)
}

static SYSTEM_SIGN_INFO_SNAPSHOT_JSON: OnceLock<Result<String, String>> = OnceLock::new();

pub(crate) fn system_sign_info_snapshot_json() -> Result<String, String> {
    SYSTEM_SIGN_INFO_SNAPSHOT_JSON
        .get_or_init(|| {
            let model = jsesh_rust::system_sign_info_model().map_err(|error| error.to_string())?;
            let snapshot = jsesh_rust::snapshot_from_model(model);
            serde_json::to_string(&snapshot).map_err(|error| error.to_string())
        })
        .clone()
}

/// Return the bundled JSesh sign-description XML source.
#[tauri::command]
pub(crate) fn get_system_sign_descriptions_xml() -> String {
    jsesh_rust::system_sign_descriptions_xml().to_owned()
}

/// Return the system sign-description snapshot parsed in Rust from `signs_description.xml`.
#[tauri::command]
pub(crate) fn load_system_sign_info_snapshot() -> Result<String, String> {
    system_sign_info_snapshot_json()
}

/// Parse a sign-description XML string into the editor snapshot JSON format using Rust's XML reader.
#[tauri::command]
pub(crate) fn parse_sign_info_xml_command(
    xml: String,
    user_defined: Option<bool>,
) -> Result<String, String> {
    let model = jsesh_rust::sign_info_model_from_xml(&xml, user_defined.unwrap_or(true))
        .map_err(|error| error.to_string())?;
    let snapshot = jsesh_rust::snapshot_from_model(&model);
    serde_json::to_string(&snapshot).map_err(|error| error.to_string())
}

/// Serialize a sign-info editor JSON snapshot to JSesh `signs_description.xml` format via Rust.
#[tauri::command]
pub(crate) fn export_sign_info_xml_command(
    snapshot: String,
    sign_codes: Vec<String>,
) -> Result<String, String> {
    let snapshot: jsesh_rust::SignInfoEditorSnapshot = serde_json::from_str(&snapshot)
        .map_err(|error| format!("Invalid sign-info editor snapshot: {error}"))?;
    let model = jsesh_rust::model_from_snapshot(snapshot, sign_codes)?;
    Ok(jsesh_rust::sign_info_model_to_xml(&model))
}

/// Get element type information.
#[tauri::command]
pub(crate) fn get_element_type(element_type: String) -> Result<String, String> {
    let info = serde_json::json!({
        "type": element_type,
        "description": format!("Element type: {}", element_type)
    });
    serde_json::to_string(&info).map_err(|e| e.to_string())
}

/// Search signs by pattern in code, values, tags, variants, parts or description.
#[tauri::command]
pub(crate) fn search_signs(
    state: tauri::State<SignDatabaseState>,
    pattern: String,
) -> Result<String, String> {
    search_signs_json(&*state.0, &pattern)
}

/// List sign families `(letter, name)` (JSON).
#[tauri::command]
pub(crate) fn list_sign_families(
    state: tauri::State<SignDatabaseState>,
) -> Result<String, String> {
    list_sign_families_json(&*state.0)
}

/// List the ordered "Basic Hieroglyphs" popup menu groups (Gardiner families + shape groups).
#[tauri::command]
pub(crate) fn list_basic_hieroglyph_groups(
    state: tauri::State<SignDatabaseState>,
) -> Result<Vec<jsesh_rust::BasicHieroglyphGroup>, String> {
    list_basic_hieroglyph_groups_helper(&*state.0)
}

/// List signs belonging to a Gardiner family (`A`, `Aa`, `NL`, etc.).
#[tauri::command]
pub(crate) fn list_signs_for_family(
    state: tauri::State<SignDatabaseState>,
    family: String,
    include_variants: Option<bool>,
) -> Result<String, String> {
    list_signs_for_family_json(&*state.0, &family, include_variants.unwrap_or(true))
}

/// Get a glyph shape (`{d, evenOdd}` SVG path) for a sign code.
#[tauri::command]
pub(crate) fn get_glyph_shape(
    app: tauri::AppHandle,
    state: tauri::State<GlyphProviderState>,
    code: String,
    data_dir: Option<String>,
    user_dir: Option<String>,
) -> Result<String, String> {
    let data_path =
        normalize_optional_dir(data_dir).unwrap_or_else(|| default_glyph_data_dir(Some(&app)));
    let user_path = normalize_optional_dir(user_dir);
    get_glyph_shape_json(&state.0, &code, data_path, user_path)
}

pub(crate) fn render_sign_glyphs_batch_helper(
    provider: &dyn GlyphProvider,
    codes: &[String],
) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    for code in codes {
        let trimmed = code.trim();
        if trimmed.is_empty() || out.contains_key(code) {
            continue;
        }
        let Ok(shape) = provider.shape(trimmed) else {
            continue;
        };
        if shape.d.trim().is_empty() {
            continue;
        }
        let bounds =
            jsesh_rust::render::path::path_bounds(&jsesh_rust::render::path::parse_path(&shape.d));
        if bounds.is_empty() {
            continue;
        }
        let pad = (bounds.width.max(bounds.height) * 0.06).max(0.2);
        let vx = bounds.x - pad;
        let vy = bounds.y - pad;
        let vw = bounds.width + 2.0 * pad;
        let vh = bounds.height + 2.0 * pad;
        let rule = if shape.even_odd {
            r#" fill-rule="evenodd""#
        } else {
            ""
        };
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vx:.3} {vy:.3} {vw:.3} {vh:.3}" aria-hidden="true"><path d="{}"{rule} fill="currentColor"/></svg>"#,
            shape.d
        );
        out.insert(code.clone(), svg);
    }
    out
}

#[tauri::command]
pub(crate) fn render_sign_glyphs_batch(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<GlyphProviderState>,
    editor_mgr: tauri::State<EditorManagerState>,
    codes: Vec<String>,
    data_dir: Option<String>,
    user_dir: Option<String>,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    let data_path =
        normalize_optional_dir(data_dir).unwrap_or_else(|| default_glyph_data_dir(Some(&app)));
    let user_path = resolve_user_glyph_dir(user_dir, &editor_mgr, window.label());
    let provider = {
        let mut guard = state
            .0
            .lock()
            .map_err(|e| format!("Glyph provider lock error: {e}"))?;
        guard.get_or_load(data_path, user_path)?
    };
    Ok(render_sign_glyphs_batch_helper(&*provider, &codes))
}
