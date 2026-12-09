use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use jsesh_rust::palette::{
    FamilyOption, PaletteController, PaletteControllerOptions, PaletteState, PaletteStorage,
};
use serde::Serialize;

use crate::state::SignDatabaseState;

pub(crate) struct PaletteStorageState(pub(crate) Arc<dyn PaletteStorage>);

#[derive(Default)]
pub(crate) struct PaletteControllerManager(pub(crate) Mutex<HashMap<String, PaletteController>>);

pub(crate) struct FilePaletteStorage {
    path: PathBuf,
    lists: Mutex<HashMap<String, Vec<String>>>,
}

impl FilePaletteStorage {
    pub(crate) fn load(path: PathBuf) -> Result<Self, String> {
        let lists = match std::fs::read(&path) {
            Ok(contents) => serde_json::from_slice(&contents)
                .map_err(|error| format!("Unable to read palette storage: {error}"))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => HashMap::new(),
            Err(error) => return Err(format!("Unable to read palette storage: {error}")),
        };
        Ok(Self {
            path,
            lists: Mutex::new(lists),
        })
    }

    fn persist(&self, lists: &HashMap<String, Vec<String>>) -> Result<(), String> {
        let contents = serde_json::to_vec(lists)
            .map_err(|error| format!("Unable to serialize palette storage: {error}"))?;
        let temporary_path = self.path.with_extension("tmp");
        std::fs::write(&temporary_path, contents)
            .map_err(|error| format!("Unable to write palette storage: {error}"))?;
        std::fs::rename(&temporary_path, &self.path)
            .map_err(|error| format!("Unable to replace palette storage: {error}"))
    }
}

impl PaletteStorage for FilePaletteStorage {
    fn load(&self, key: &str) -> Result<Vec<String>, String> {
        self.lists
            .lock()
            .map(|lists| lists.get(key).cloned().unwrap_or_default())
            .map_err(|error| format!("Palette storage lock error: {error}"))
    }

    fn save(&self, key: &str, codes: &[String]) -> Result<(), String> {
        let mut lists = self
            .lists
            .lock()
            .map_err(|error| format!("Palette storage lock error: {error}"))?;
        let previous = lists.insert(key.to_string(), codes.to_vec());
        if let Err(error) = self.persist(&lists) {
            if let Some(previous) = previous {
                lists.insert(key.to_string(), previous);
            } else {
                lists.remove(key);
            }
            return Err(error);
        }
        Ok(())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PaletteResponse {
    state: PaletteState,
    family_options: Vec<FamilyOption>,
    chosen_code: Option<String>,
}

#[tauri::command]
pub(crate) fn apply_palette_action(
    window: tauri::Window,
    controllers: tauri::State<PaletteControllerManager>,
    database: tauri::State<SignDatabaseState>,
    storage: tauri::State<PaletteStorageState>,
    action: String,
    value: Option<String>,
    enabled: Option<bool>,
    offset: Option<isize>,
) -> Result<String, String> {
    let mut controllers = controllers
        .0
        .lock()
        .map_err(|error| format!("Palette controller lock error: {error}"))?;
    if !controllers.contains_key(window.label()) {
        let controller = PaletteController::new(
            Arc::clone(&database.0),
            PaletteControllerOptions {
                storage: Some(Arc::clone(&storage.0)),
                ..PaletteControllerOptions::default()
            },
        )?;
        controllers.insert(window.label().to_string(), controller);
    }
    let controller = controllers
        .get_mut(window.label())
        .ok_or_else(|| "Palette controller was not initialized".to_string())?;
    let mut chosen_code = None;
    match action.as_str() {
        "snapshot" => {}
        "setFamily" => controller.set_family(
            value
                .as_deref()
                .ok_or_else(|| "setFamily requires a value".to_string())?,
        )?,
        "setShowAllVariants" => controller.set_show_all_variants(
            enabled.ok_or_else(|| "setShowAllVariants requires enabled".to_string())?,
        )?,
        "setTag" => controller.set_tag(
            value
                .as_deref()
                .ok_or_else(|| "setTag requires a value".to_string())?,
        )?,
        "setSecondaryTag" => controller.set_secondary_tag(
            value
                .as_deref()
                .ok_or_else(|| "setSecondaryTag requires a value".to_string())?,
        )?,
        "search" => controller.search(value.as_deref().unwrap_or_default()),
        "showVariants" => controller.show_variants(),
        "showContaining" => controller.show_containing(),
        "filterContaining" => controller.filter_containing(
            value
                .as_deref()
                .ok_or_else(|| "filterContaining requires a value".to_string())?,
        ),
        "reveal" => controller.reveal(
            value
                .as_deref()
                .ok_or_else(|| "reveal requires a value".to_string())?,
        ),
        "select" => controller.select(
            value
                .as_deref()
                .ok_or_else(|| "select requires a value".to_string())?,
        ),
        "moveSelection" => controller
            .move_selection(offset.ok_or_else(|| "moveSelection requires an offset".to_string())?),
        "back" => controller.back(),
        "setInUserPalette" => controller.set_in_user_palette(
            enabled.ok_or_else(|| "setInUserPalette requires enabled".to_string())?,
            value.as_deref(),
        )?,
        "choose" => {
            chosen_code = value
                .clone()
                .or_else(|| controller.state().selected.clone());
            controller.choose(chosen_code.as_deref())?;
        }
        _ => return Err(format!("Unknown palette action: {action}")),
    }
    let response = PaletteResponse {
        state: controller.state().clone(),
        family_options: controller
            .family_options()
            .map_err(|error| format!("{error:?}"))?,
        chosen_code,
    };
    serde_json::to_string(&response).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jsesh_rust::palette::{PaletteSignInfo, VariantInfo};

    #[test]
    fn palette_response_serializes_vue_field_names() {
        let response = PaletteResponse {
            state: PaletteState {
                family: "A".to_string(),
                show_all_variants: true,
                tags: Vec::new(),
                tag: String::new(),
                secondary_tags: Vec::new(),
                secondary_tag: String::new(),
                containing_options: Vec::new(),
                displayed: vec!["A1".to_string()],
                selected: Some("A1".to_string()),
                info: Some(PaletteSignInfo {
                    code: "A1".to_string(),
                    values: Vec::new(),
                    tags: Vec::new(),
                    variants: vec![VariantInfo {
                        code: "A1A".to_string(),
                        variant_type: "FULL".to_string(),
                        type_label: "full variant".to_string(),
                    }],
                    parts: Vec::new(),
                    description: String::new(),
                    in_user_palette: true,
                }),
                can_go_back: true,
            },
            family_options: vec![FamilyOption {
                value: "A".to_string(),
                label: "A. People".to_string(),
            }],
            chosen_code: Some("A1".to_string()),
        };
        let json = serde_json::to_value(response).expect("palette response should serialize");
        assert_eq!(json["state"]["showAllVariants"], true);
        assert_eq!(json["state"]["info"]["inUserPalette"], true);
        assert_eq!(json["state"]["info"]["variants"][0]["type"], "FULL");
        assert_eq!(json["familyOptions"][0]["value"], "A");
        assert_eq!(json["chosenCode"], "A1");
    }

    #[test]
    fn file_palette_storage_persists_lists() {
        let directory =
            std::env::temp_dir().join(format!("jsesh-palette-storage-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).expect("temporary directory should be created");
        let path = directory.join("palette.json");
        let storage = FilePaletteStorage::load(path.clone()).expect("storage should load");
        storage
            .save("jsesh-palette-last", &["A1".to_string(), "B1".to_string()])
            .expect("list should be saved");

        let reloaded = FilePaletteStorage::load(path).expect("saved storage should load");
        assert_eq!(
            reloaded
                .load("jsesh-palette-last")
                .expect("list should load"),
            vec!["A1".to_string(), "B1".to_string()]
        );
        std::fs::remove_dir_all(directory).expect("temporary directory should be removed");
    }
}
