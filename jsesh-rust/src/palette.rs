//! Headless sign-palette state machine ported from `@jsesh/palette`.

use crate::model::{ModelError, ModelResult, SignVariantType};
use crate::signs::SignDatabase;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

pub const LAST_USED_KEY: &str = "jsesh-palette-last";
pub const USER_PALETTE_KEY: &str = "jsesh-palette-user";
const HISTORY_SIZE: usize = 6;

/// Non-Gardiner family identifiers used by the palette.
pub struct PseudoFamily;

impl PseudoFamily {
    pub const LAST_USED: &'static str = "*last";
    pub const USER_PALETTE: &'static str = "*user";
    pub const ALL: &'static str = "*all";
    pub const TALL_NARROW: &'static str = "*tallNarrow";
    pub const LOW_BROAD: &'static str = "*lowBroad";
    pub const LOW_NARROW: &'static str = "*lowNarrow";
}

/// Labels used by palette state that are not supplied by the sign database.
#[derive(Debug, Clone)]
pub struct PaletteLabels {
    pub last_used: String,
    pub user_palette: String,
    pub all_signs: String,
    pub tall_narrow_signs: String,
    pub low_broad_signs: String,
    pub low_narrow_signs: String,
    pub all_tags: String,
    pub other_tags: String,
    pub variant_types: HashMap<String, String>,
}

impl Default for PaletteLabels {
    fn default() -> Self {
        Self {
            last_used: "Latest signs".to_string(),
            user_palette: "User palette".to_string(),
            all_signs: "All signs".to_string(),
            tall_narrow_signs: "Tall narrow signs".to_string(),
            low_broad_signs: "Low broad signs".to_string(),
            low_narrow_signs: "Low narrow signs".to_string(),
            all_tags: "All".to_string(),
            other_tags: "Others".to_string(),
            variant_types: HashMap::from([
                ("FULL".to_string(), "full variant".to_string()),
                ("PARTIAL".to_string(), "partial variant".to_string()),
                ("OTHER".to_string(), "other variant".to_string()),
                ("NO".to_string(), "graphical variant only".to_string()),
                ("UNSPECIFIED".to_string(), "variant".to_string()),
            ]),
        }
    }
}

/// Persistence boundary for the latest signs and user palette.
pub trait PaletteStorage: Send + Sync {
    fn load(&self, key: &str) -> Result<Vec<String>, String>;
    fn save(&self, key: &str, codes: &[String]) -> Result<(), String>;
}

/// In-memory palette storage, useful for embedders and tests.
#[derive(Default)]
pub struct MemoryPaletteStorage {
    lists: std::sync::Mutex<HashMap<String, Vec<String>>>,
}

impl MemoryPaletteStorage {
    pub fn with_initial(lists: HashMap<String, Vec<String>>) -> Self {
        Self {
            lists: std::sync::Mutex::new(lists),
        }
    }
}

impl PaletteStorage for MemoryPaletteStorage {
    fn load(&self, key: &str) -> Result<Vec<String>, String> {
        self.lists
            .lock()
            .map(|lists| lists.get(key).cloned().unwrap_or_default())
            .map_err(|error| format!("Palette storage lock error: {error}"))
    }

    fn save(&self, key: &str, codes: &[String]) -> Result<(), String> {
        self.lists
            .lock()
            .map_err(|error| format!("Palette storage lock error: {error}"))?
            .insert(key.to_string(), codes.to_vec());
        Ok(())
    }
}

/// Construction options for [`PaletteController`].
pub struct PaletteControllerOptions {
    pub storage: Option<Arc<dyn PaletteStorage>>,
    pub labels: PaletteLabels,
    pub initial_family: String,
}

impl Default for PaletteControllerOptions {
    fn default() -> Self {
        Self {
            storage: None,
            labels: PaletteLabels::default(),
            initial_family: "A".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilyOption {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VariantInfo {
    pub code: String,
    #[serde(rename = "type")]
    pub variant_type: String,
    pub type_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaletteSignInfo {
    pub code: String,
    pub values: Vec<String>,
    pub tags: Vec<String>,
    pub variants: Vec<VariantInfo>,
    pub parts: Vec<String>,
    pub description: String,
    pub in_user_palette: bool,
}

/// Immutable view of the current palette selection and filters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaletteState {
    pub family: String,
    pub show_all_variants: bool,
    pub tags: Vec<String>,
    pub tag: String,
    pub secondary_tags: Vec<String>,
    pub secondary_tag: String,
    pub containing_options: Vec<String>,
    pub displayed: Vec<String>,
    pub selected: Option<String>,
    pub info: Option<PaletteSignInfo>,
    pub can_go_back: bool,
}

type StateListener = Arc<dyn Fn(&PaletteState) + Send + Sync>;
type ChosenListener = Arc<dyn Fn(&str) + Send + Sync>;

/// Headless state machine for browsing families, tags, variants and containing signs.
pub struct PaletteController {
    database: Arc<dyn SignDatabase>,
    storage: Arc<dyn PaletteStorage>,
    labels: PaletteLabels,
    last_used: Vec<String>,
    user_palette: Vec<String>,
    history: Vec<String>,
    variant_set: Option<HashSet<String>>,
    part_set: Option<HashSet<String>>,
    family: String,
    show_all_variants: bool,
    tags: Vec<String>,
    tag: String,
    secondary_tags: Vec<String>,
    secondary_tag: String,
    containing_options: Vec<String>,
    displayed: Vec<String>,
    selected: Option<String>,
    cached_state: Option<PaletteState>,
    state_listeners: BTreeMap<u64, StateListener>,
    chosen_listeners: BTreeMap<u64, ChosenListener>,
    next_listener_id: u64,
}

impl PaletteController {
    pub fn new(
        database: Arc<dyn SignDatabase>,
        options: PaletteControllerOptions,
    ) -> Result<Self, String> {
        let storage = options
            .storage
            .unwrap_or_else(|| Arc::new(MemoryPaletteStorage::default()));
        let mut controller = Self {
            database,
            last_used: ordered_unique(storage.load(LAST_USED_KEY)?),
            user_palette: ordered_unique(storage.load(USER_PALETTE_KEY)?),
            storage,
            labels: options.labels,
            history: Vec::new(),
            variant_set: None,
            part_set: None,
            family: options.initial_family,
            show_all_variants: false,
            tags: Vec::new(),
            tag: String::new(),
            secondary_tags: Vec::new(),
            secondary_tag: String::new(),
            containing_options: Vec::new(),
            displayed: Vec::new(),
            selected: None,
            cached_state: None,
            state_listeners: BTreeMap::new(),
            chosen_listeners: BTreeMap::new(),
            next_listener_id: 1,
        };
        controller.select_category()?;
        Ok(controller)
    }

    /// Returns the same snapshot until the controller changes.
    pub fn state(&mut self) -> &PaletteState {
        if self.cached_state.is_none() {
            self.cached_state = Some(self.snapshot());
        }
        self.cached_state
            .as_ref()
            .expect("state snapshot initialized")
    }

    pub fn family_options(&self) -> ModelResult<Vec<FamilyOption>> {
        let labels = &self.labels;
        let mut options = vec![
            FamilyOption {
                value: PseudoFamily::LAST_USED.to_string(),
                label: labels.last_used.clone(),
            },
            FamilyOption {
                value: PseudoFamily::USER_PALETTE.to_string(),
                label: labels.user_palette.clone(),
            },
        ];
        options.extend(self.database.list_sign_families()?.into_iter().map(
            |(code, description)| FamilyOption {
                value: code.clone(),
                label: format!("{code}. {description}"),
            },
        ));
        options.extend([
            FamilyOption {
                value: PseudoFamily::ALL.to_string(),
                label: labels.all_signs.clone(),
            },
            FamilyOption {
                value: PseudoFamily::TALL_NARROW.to_string(),
                label: labels.tall_narrow_signs.clone(),
            },
            FamilyOption {
                value: PseudoFamily::LOW_BROAD.to_string(),
                label: labels.low_broad_signs.clone(),
            },
            FamilyOption {
                value: PseudoFamily::LOW_NARROW.to_string(),
                label: labels.low_narrow_signs.clone(),
            },
        ]);
        Ok(options)
    }

    pub fn subscribe<F>(&mut self, listener: F) -> u64
    where
        F: Fn(&PaletteState) + Send + Sync + 'static,
    {
        let id = self.new_listener_id();
        self.state_listeners.insert(id, Arc::new(listener));
        id
    }

    pub fn on_sign_chosen<F>(&mut self, listener: F) -> u64
    where
        F: Fn(&str) + Send + Sync + 'static,
    {
        let id = self.new_listener_id();
        self.chosen_listeners.insert(id, Arc::new(listener));
        id
    }

    pub fn unsubscribe(&mut self, id: u64) -> bool {
        self.state_listeners.remove(&id).is_some() || self.chosen_listeners.remove(&id).is_some()
    }

    pub fn set_family(&mut self, family: impl Into<String>) -> Result<(), String> {
        self.family = family.into();
        self.select_category()
    }

    pub fn set_show_all_variants(&mut self, show: bool) -> Result<(), String> {
        self.show_all_variants = show;
        self.select_category()
    }

    pub fn set_tag(&mut self, tag: impl Into<String>) -> Result<(), String> {
        self.tag = tag.into();
        let signs = self.signs_for_tag(&self.tag).map_err(model_error_message)?;
        let tags = signs
            .iter()
            .flat_map(|code| self.database.tags_for_sign(code))
            .filter(|value| value != &self.tag)
            .collect::<BTreeSet<_>>();
        self.set_displayed_signs(signs, false);
        self.secondary_tags = if tags.is_empty() {
            Vec::new()
        } else {
            std::iter::once(String::new()).chain(tags).collect()
        };
        self.secondary_tag.clear();
        self.changed();
        Ok(())
    }

    pub fn set_secondary_tag(&mut self, secondary: impl Into<String>) -> Result<(), String> {
        self.secondary_tag = secondary.into();
        let mut signs = self.signs_for_tag(&self.tag).map_err(model_error_message)?;
        if !self.secondary_tag.is_empty() {
            signs.retain(|code| {
                self.database
                    .tags_for_sign(code)
                    .contains(&self.secondary_tag)
            });
        }
        self.set_displayed_signs(signs, false);
        self.changed();
        Ok(())
    }

    pub fn search(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let codes = if looks_like_sign_code(text) {
            let mut codes = self.database.suitable_signs_for_code(text);
            codes.extend(self.database.codes_starting_with(text));
            ordered_unique(codes)
        } else {
            self.database.possibility_for(text)
        };
        self.select_no_family();
        self.set_displayed_signs(codes.clone(), false);
        if let Some(first) = codes.first() {
            self.select(first.clone());
        } else {
            self.changed();
        }
    }

    pub fn show_variants(&mut self) {
        let Some(selected) = self.selected.clone() else {
            return;
        };
        let variants = self
            .variant_set
            .get_or_insert_with(|| HashSet::from([selected]));
        self.part_set = None;
        for code in variants.clone() {
            variants.extend(
                self.database
                    .variants_for(&code)
                    .into_iter()
                    .map(|variant| variant.code),
            );
        }
        let mut displayed = variants.iter().cloned().collect::<Vec<_>>();
        self.sort_codes(&mut displayed);
        self.select_no_family();
        self.set_displayed_signs(displayed, true);
        self.changed();
    }

    pub fn show_containing(&mut self) {
        let Some(selected) = self.selected.clone() else {
            return;
        };
        let containing = self
            .part_set
            .get_or_insert_with(|| HashSet::from([selected]));
        self.variant_set = None;
        for code in containing.clone() {
            containing.extend(self.database.signs_containing(&code));
        }
        let mut displayed = containing.iter().cloned().collect::<Vec<_>>();
        self.sort_codes(&mut displayed);
        self.select_no_family();
        self.set_displayed_signs(displayed, true);
        self.changed();
    }

    pub fn filter_containing(&mut self, code: &str) {
        if code.is_empty() {
            return;
        }
        let mut closure = HashSet::new();
        let mut todo = vec![code.to_string()];
        while let Some(sign) = todo.pop() {
            if closure.insert(sign.clone()) {
                todo.extend(self.database.signs_containing(&sign));
            }
        }
        self.select_no_family();
        let displayed = self
            .displayed
            .iter()
            .filter(|code| closure.contains(*code))
            .cloned()
            .collect();
        self.set_displayed_signs(displayed, false);
        self.changed();
    }

    pub fn reveal(&mut self, code: impl Into<String>) {
        let code = code.into();
        if !self.displayed.contains(&code) {
            self.select_no_family();
            let mut displayed = vec![code.clone()];
            displayed.extend(self.displayed.clone());
            self.set_displayed_signs(displayed, false);
        }
        self.select(code);
    }

    pub fn select(&mut self, code: impl Into<String>) {
        let code = code.into();
        if self.history.last() != Some(&code) {
            self.history.push(code.clone());
            if self.history.len() > HISTORY_SIZE {
                self.history.remove(0);
            }
        }
        self.selected = Some(code);
        self.changed();
    }

    pub fn move_selection(&mut self, offset: isize) {
        if self.displayed.is_empty() {
            return;
        }
        let index = self
            .selected
            .as_ref()
            .and_then(|code| self.displayed.iter().position(|shown| shown == code))
            .map(|index| index as isize)
            .unwrap_or(-1);
        let target = (index + offset).clamp(0, self.displayed.len() as isize - 1) as usize;
        self.select(self.displayed[target].clone());
    }

    pub fn back(&mut self) {
        if self.history.len() < 2 {
            return;
        }
        self.history.pop();
        let code = self
            .history
            .last()
            .cloned()
            .expect("history has prior sign");
        if !self.displayed.contains(&code) {
            self.select_no_family();
            let mut displayed = vec![code.clone()];
            displayed.extend(self.displayed.clone());
            self.set_displayed_signs(displayed, false);
        }
        self.selected = Some(code);
        self.changed();
    }

    pub fn set_in_user_palette(
        &mut self,
        in_palette: bool,
        code: Option<&str>,
    ) -> Result<(), String> {
        let Some(code) = code.map(str::to_string).or_else(|| self.selected.clone()) else {
            return Ok(());
        };
        let mut updated = self.user_palette.clone();
        if in_palette {
            ordered_insert(&mut updated, code);
        } else {
            updated.retain(|item| item != &code);
        }
        self.storage.save(USER_PALETTE_KEY, &updated)?;
        self.user_palette = updated;
        if self.family == PseudoFamily::USER_PALETTE {
            self.select_category()?;
        } else {
            self.changed();
        }
        Ok(())
    }

    pub fn choose(&mut self, code: Option<&str>) -> Result<(), String> {
        let Some(code) = code.map(str::to_string).or_else(|| self.selected.clone()) else {
            return Ok(());
        };
        let mut updated = self.last_used.clone();
        ordered_insert(&mut updated, code.clone());
        self.storage.save(LAST_USED_KEY, &updated)?;
        self.last_used = updated;
        for listener in self.chosen_listeners.values().cloned().collect::<Vec<_>>() {
            listener(&code);
        }
        Ok(())
    }

    fn select_category(&mut self) -> Result<(), String> {
        let signs = self.signs_in_family().map_err(model_error_message)?;
        self.set_displayed_signs(signs.clone(), false);
        let tags = signs
            .iter()
            .flat_map(|code| self.database.tags_for_sign(code))
            .collect::<BTreeSet<_>>();
        self.tags = if self.family.is_empty() {
            Vec::new()
        } else {
            std::iter::once(self.labels.all_tags.clone())
                .chain(tags)
                .chain(std::iter::once(self.labels.other_tags.clone()))
                .collect()
        };
        self.tag = if self.family.is_empty() {
            String::new()
        } else {
            self.labels.all_tags.clone()
        };
        self.secondary_tags.clear();
        self.secondary_tag.clear();
        self.changed();
        Ok(())
    }

    fn signs_in_family(&self) -> ModelResult<Vec<String>> {
        match self.family.as_str() {
            "" => Ok(Vec::new()),
            PseudoFamily::LAST_USED => {
                let mut signs = self.last_used.clone();
                self.sort_codes(&mut signs);
                Ok(signs)
            }
            PseudoFamily::USER_PALETTE => {
                let mut signs = self.user_palette.clone();
                self.sort_codes(&mut signs);
                Ok(signs)
            }
            PseudoFamily::ALL => self.database.codes_for_family("", true),
            PseudoFamily::TALL_NARROW => Ok(self.database.tall_narrow_signs()),
            PseudoFamily::LOW_BROAD => Ok(self.database.low_broad_signs()),
            PseudoFamily::LOW_NARROW => Ok(self.database.low_narrow_signs()),
            family => self
                .database
                .codes_for_family(family, self.show_all_variants),
        }
    }

    fn signs_for_tag(&self, tag: &str) -> ModelResult<Vec<String>> {
        let signs = self.signs_in_family()?;
        if tag == self.labels.all_tags {
            return Ok(signs);
        }
        if tag == self.labels.other_tags {
            return Ok(signs
                .into_iter()
                .filter(|code| self.database.tags_for_sign(code).is_empty())
                .collect());
        }
        Ok(signs
            .into_iter()
            .filter(|code| {
                self.database
                    .tags_for_sign(code)
                    .iter()
                    .any(|item| item == tag)
            })
            .collect())
    }

    fn select_no_family(&mut self) {
        self.family.clear();
        self.tags.clear();
        self.tag.clear();
        self.secondary_tags.clear();
        self.secondary_tag.clear();
    }

    fn set_displayed_signs(&mut self, codes: Vec<String>, keep_closures: bool) {
        if !keep_closures {
            self.variant_set = None;
            self.part_set = None;
        }
        self.displayed = codes;
        if self
            .selected
            .as_ref()
            .is_none_or(|selected| !self.displayed.contains(selected))
        {
            self.selected = self.displayed.first().cloned();
        }
        let parts = self
            .displayed
            .iter()
            .flat_map(|code| self.database.signs_in(code))
            .collect::<BTreeSet<_>>();
        let mut parts = parts.into_iter().collect::<Vec<_>>();
        self.sort_codes(&mut parts);
        self.containing_options = if parts.is_empty() {
            Vec::new()
        } else {
            std::iter::once(String::new()).chain(parts).collect()
        };
    }

    fn snapshot(&self) -> PaletteState {
        PaletteState {
            family: self.family.clone(),
            show_all_variants: self.show_all_variants,
            tags: self.tags.clone(),
            tag: self.tag.clone(),
            secondary_tags: self.secondary_tags.clone(),
            secondary_tag: self.secondary_tag.clone(),
            containing_options: self.containing_options.clone(),
            displayed: self.displayed.clone(),
            selected: self.selected.clone(),
            info: self.selected.as_deref().map(|code| self.sign_info(code)),
            can_go_back: self.history.len() >= 2,
        }
    }

    fn sign_info(&self, code: &str) -> PaletteSignInfo {
        let variants = self
            .database
            .variants_for(code)
            .into_iter()
            .map(|variant| {
                let type_code = variant_type_code(variant.variant_type);
                VariantInfo {
                    code: variant.code,
                    type_label: self
                        .labels
                        .variant_types
                        .get(type_code)
                        .cloned()
                        .unwrap_or_else(|| type_code.to_string()),
                    variant_type: type_code.to_string(),
                }
            })
            .collect();
        PaletteSignInfo {
            code: code.to_string(),
            values: self.database.values_for(code),
            tags: self.database.tags_for_sign(code),
            variants,
            parts: self.database.signs_in(code),
            description: self.database.description_for(code),
            in_user_palette: self.user_palette.contains(&code.to_string()),
        }
    }

    fn sort_codes(&self, codes: &mut [String]) {
        codes.sort_by(|left, right| self.database.compare_codes(left, right));
    }

    fn changed(&mut self) {
        self.cached_state = Some(self.snapshot());
        let state_listeners = self.state_listeners.values().cloned().collect::<Vec<_>>();
        if !state_listeners.is_empty() {
            let snapshot = self
                .cached_state
                .as_ref()
                .expect("state snapshot initialized");
            for listener in state_listeners {
                listener(snapshot);
            }
        }
    }

    fn new_listener_id(&mut self) -> u64 {
        let id = self.next_listener_id;
        self.next_listener_id = self.next_listener_id.wrapping_add(1).max(1);
        id
    }
}

fn variant_type_code(variant_type: SignVariantType) -> &'static str {
    match variant_type {
        SignVariantType::Full => "FULL",
        SignVariantType::Partial => "PARTIAL",
        SignVariantType::Other => "OTHER",
        SignVariantType::No => "NO",
        SignVariantType::Unspecified => "UNSPECIFIED",
    }
}

fn looks_like_sign_code(value: &str) -> bool {
    let mut chars = value.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && chars.any(|ch| ch.is_ascii_digit())
}

fn ordered_unique(codes: Vec<String>) -> Vec<String> {
    let mut unique = Vec::new();
    for code in codes {
        ordered_insert(&mut unique, code);
    }
    unique
}

fn ordered_insert(codes: &mut Vec<String>, code: String) {
    if !codes.contains(&code) {
        codes.push(code);
    }
}

fn model_error_message(error: ModelError) -> String {
    format!("{error:?}")
}
