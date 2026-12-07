//! Editable sign-description model used by the sign information editor.

use crate::sign_info_events::{
    SignInfoModelEvent, SignInfoModelEventListener, SignInfoModelEventSource, TagEvent,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub mod property_names {
    pub const SIGN: &str = "sign";
    pub const TAG: &str = "tag";
    pub const TAG_CATEGORY: &str = "tagCategory";
    pub const TAG_LABEL: &str = "tagLabel";
    pub const HAS_TAG: &str = "hasTag";
}

/// Notifies an owning model when a child value changes.
pub trait ChildListener: Send + Sync {
    fn child_changed(&self);
}

impl<F> ChildListener for F
where
    F: Fn() + Send + Sync,
{
    fn child_changed(&self) {
        self()
    }
}

/// An XML sign-description element and its attributes.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XMLInfoProperty {
    name: String,
    content: String,
    user_definition: bool,
    attributes: BTreeMap<String, String>,
    #[serde(skip)]
    parent: Option<Arc<dyn ChildListener>>,
}

impl Default for XMLInfoProperty {
    fn default() -> Self {
        Self::new("", "", false)
    }
}

impl XMLInfoProperty {
    pub fn new(name: impl Into<String>, content: impl Into<String>, user_definition: bool) -> Self {
        Self {
            name: name.into(),
            content: content.into(),
            user_definition,
            attributes: BTreeMap::new(),
            parent: None,
        }
    }

    pub fn named(name: impl Into<String>, user_definition: bool) -> Self {
        Self::new(name, "", user_definition)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
        self.notify_parent();
    }

    pub fn content(&self) -> &str {
        &self.content
    }

    pub fn set_content(&mut self, content: impl Into<String>) {
        self.content = content.into();
        self.notify_parent();
    }

    pub fn is_user_definition(&self) -> bool {
        self.user_definition
    }

    pub fn set_user_definition(&mut self, user_definition: bool) {
        self.user_definition = user_definition;
        self.notify_parent();
    }

    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).map(String::as_str)
    }

    pub fn attributes(&self) -> &BTreeMap<String, String> {
        &self.attributes
    }

    pub fn set_attribute(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let value = value.into();
        if self.attributes.get(&name) == Some(&value) {
            return;
        }
        self.attributes.insert(name, value);
        self.notify_parent();
    }

    pub fn remove_attribute(&mut self, name: &str) -> bool {
        let removed = self.attributes.remove(name).is_some();
        if removed {
            self.notify_parent();
        }
        removed
    }

    pub fn attribute_names(&self) -> impl Iterator<Item = &str> {
        self.attributes.keys().map(String::as_str)
    }

    pub fn set_parent(&mut self, parent: Option<Arc<dyn ChildListener>>) {
        self.parent = parent;
    }

    fn notify_parent(&self) {
        if let Some(parent) = &self.parent {
            parent.child_changed();
        }
    }

    fn detached_copy(&self) -> Self {
        Self {
            name: self.name.clone(),
            content: self.content.clone(),
            user_definition: self.user_definition,
            attributes: self.attributes.clone(),
            parent: None,
        }
    }
}

/// An XML property associated with a sign; its `sign` attribute selects the code.
pub type SignInfoProperty = XMLInfoProperty;

/// Editable metadata for one Gardiner sign.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditableSignInfo {
    code: String,
    always_display: bool,
    always_display_provided_by_user: bool,
    properties: Vec<SignInfoProperty>,
    #[serde(skip)]
    parent: Option<Arc<dyn ChildListener>>,
}

impl EditableSignInfo {
    pub fn new(code: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            always_display: false,
            always_display_provided_by_user: false,
            properties: Vec::new(),
            parent: None,
        }
    }

    /// Copies the sign and its properties without copying parent listeners.
    pub fn detached_copy(&self) -> Self {
        let mut copy = Self::new(self.code.clone());
        for property in &self.properties {
            copy.add(property.detached_copy());
        }
        copy
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn property_list(&self) -> &[SignInfoProperty] {
        &self.properties
    }

    pub fn properties_named(&self, name: &str) -> Vec<&SignInfoProperty> {
        self.properties
            .iter()
            .filter(|property| property.name() == name)
            .collect()
    }

    pub fn properties_named_mut(&mut self, name: &str) -> Vec<&mut SignInfoProperty> {
        self.properties
            .iter_mut()
            .filter(|property| property.name() == name)
            .collect()
    }

    pub fn add(&mut self, mut property: SignInfoProperty) {
        property.set_attribute(property_names::SIGN, self.code.clone());
        property.set_parent(self.parent.clone());
        self.properties.push(property);
        self.notify_parent();
    }

    /// Removes the exact property instance, returning whether it was present.
    pub fn remove(&mut self, property: &XMLInfoProperty) -> bool {
        let Some(index) = self
            .properties
            .iter()
            .position(|candidate| std::ptr::eq(candidate, property))
        else {
            return false;
        };
        let mut removed = self.properties.remove(index);
        removed.set_parent(None);
        self.notify_parent();
        true
    }

    pub fn add_attributes_of(&mut self, other: &EditableSignInfo) {
        for property in &other.properties {
            self.add(property.detached_copy());
        }
    }

    pub fn is_always_display(&self) -> bool {
        self.always_display
    }

    pub fn set_always_display(&mut self, always_display: bool) {
        self.always_display = always_display;
    }

    pub fn is_always_display_provided_by_user(&self) -> bool {
        self.always_display_provided_by_user
    }

    pub fn set_always_display_provided_by_user(&mut self, provided_by_user: bool) {
        self.always_display_provided_by_user = provided_by_user;
    }

    pub fn set_parent(&mut self, parent: Option<Arc<dyn ChildListener>>) {
        self.parent = parent.clone();
        for property in &mut self.properties {
            property.set_parent(parent.clone());
        }
    }

    fn notify_parent(&self) {
        if let Some(parent) = &self.parent {
            parent.child_changed();
        }
    }
}

/// Errors while changing editable sign-description metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignInfoEditorError {
    MissingSignCode,
    MissingTag(String),
    NotTagLabel,
}

impl std::fmt::Display for SignInfoEditorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingSignCode => write!(f, "sign property has no sign code"),
            Self::MissingTag(tag) => write!(f, "tag is not defined: {tag}"),
            Self::NotTagLabel => write!(f, "property is not a tag label"),
        }
    }
}

impl std::error::Error for SignInfoEditorError {}

struct TagInfo {
    user_defined: bool,
    labels: Vec<XMLInfoProperty>,
}

/// In-memory editing model for signs, tag categories, and translations.
pub struct SignInfoModel {
    codes: Vec<String>,
    signs: HashMap<String, EditableSignInfo>,
    /// Order in which codes were first requested, mirroring the insertion
    /// order of JSesh's `signInfoMap` (used to reproduce the `values` order of
    /// `sign-info.json`).
    creation_order: Vec<String>,
    /// Order in which signs received their first property, i.e. document order
    /// (used for the `keyboard` lists of `sign-info.json`).
    document_order: Vec<String>,
    tags: BTreeMap<String, TagInfo>,
    dirty: Arc<AtomicBool>,
    event_source: Arc<SignInfoModelEventSource>,
    listeners: BTreeMap<u64, Arc<dyn SignInfoModelEventListener>>,
    next_listener_id: u64,
}

impl SignInfoModel {
    /// Builds an editable model initialized with the supplied known sign codes.
    pub fn from_codes(codes: impl IntoIterator<Item = String>) -> Self {
        let mut codes: Vec<String> = codes
            .into_iter()
            .filter(|code| parse_gardiner_code(code).is_some())
            .collect();
        codes.sort_by(|left, right| compare_gardiner_codes(left, right));
        codes.dedup();
        let signs = codes
            .iter()
            .map(|code| (code.clone(), EditableSignInfo::new(code.clone())))
            .collect();
        let creation_order = codes.clone();
        Self {
            codes,
            signs,
            creation_order,
            document_order: Vec::new(),
            tags: BTreeMap::new(),
            dirty: Arc::new(AtomicBool::new(false)),
            event_source: Arc::new(SignInfoModelEventSource),
            listeners: BTreeMap::new(),
            next_listener_id: 0,
        }
    }

    pub fn add(&mut self, property: SignInfoProperty) -> Result<(), SignInfoEditorError> {
        let code = property
            .attribute(property_names::SIGN)
            .filter(|code| !code.is_empty())
            .ok_or(SignInfoEditorError::MissingSignCode)?
            .to_owned();
        let first_property = self
            .signs
            .get(&code)
            .map(|sign| sign.property_list().is_empty())
            .unwrap_or(true);
        if first_property {
            self.document_order.push(code.clone());
        }
        self.get_or_create_sign(&code).add(property);
        self.set_dirty_flag();
        Ok(())
    }

    pub fn add_tag_category(&mut self, tag: impl Into<String>, user_defined: bool) {
        self.get_or_create_tag_info(tag.into(), user_defined);
    }

    pub fn add_tag_label(&mut self, property: XMLInfoProperty) -> Result<(), SignInfoEditorError> {
        let tag = property
            .attribute(property_names::TAG)
            .ok_or_else(|| SignInfoEditorError::MissingTag(String::new()))?
            .to_owned();
        let user_defined = property.is_user_definition();
        let parent = self.dirty_listener();
        let mut property = property;
        property.set_parent(Some(parent));
        let info = self.get_or_create_tag_info(tag, user_defined);
        info.labels.push(property);
        self.set_dirty_flag();
        Ok(())
    }

    pub fn add_tag_label_values(
        &mut self,
        tag: &str,
        language: &str,
        label: &str,
        user_defined: bool,
    ) -> Result<(), SignInfoEditorError> {
        let mut property = XMLInfoProperty::named(property_names::TAG_LABEL, user_defined);
        property.set_attribute(property_names::TAG, tag);
        property.set_attribute("lang", language);
        property.set_attribute("label", label);
        self.add_tag_label(property)
    }

    pub fn labels_for_tag(&self, tag: &str) -> Option<&[XMLInfoProperty]> {
        self.tags.get(tag).map(|info| info.labels.as_slice())
    }

    pub fn is_user_tag(&self, tag: &str) -> Option<bool> {
        self.tags.get(tag).map(|info| info.user_defined)
    }

    pub fn tags(&self) -> Vec<&str> {
        self.tags.keys().map(String::as_str).collect()
    }

    pub fn codes(&self) -> &[String] {
        &self.codes
    }

    /// Sign codes in first-request order (JSesh `signInfoMap` insertion order).
    pub fn creation_order(&self) -> &[String] {
        &self.creation_order
    }

    /// Sign codes in the order they received their first property (document order).
    pub fn document_order(&self) -> &[String] {
        &self.document_order
    }

    /// Records `code` as known, in the order JSesh's `getSignInfo` would first
    /// create it. Used by the `sign-info.json` exporter to reproduce the
    /// iteration order of JSesh's `HashMap`.
    pub fn register_code(&mut self, code: &str) {
        self.get_or_create_sign(code);
    }

    pub fn first_code(&self) -> Option<&str> {
        self.codes.first().map(String::as_str)
    }

    pub fn last_code(&self) -> Option<&str> {
        self.codes.last().map(String::as_str)
    }

    pub fn code_after(&self, current: &str) -> Option<&str> {
        self.codes
            .iter()
            .find(|code| compare_gardiner_codes(code, current).is_gt())
            .map(String::as_str)
    }

    pub fn code_before(&self, current: &str) -> Option<&str> {
        self.codes
            .iter()
            .take_while(|code| compare_gardiner_codes(code, current).is_lt())
            .last()
            .map(String::as_str)
    }

    pub fn sign(&self, code: &str) -> Option<&EditableSignInfo> {
        self.signs.get(code)
    }

    pub fn sign_mut(&mut self, code: &str) -> Option<&mut EditableSignInfo> {
        self.signs.get_mut(code)
    }

    pub fn tags_for_family(&self, family: &str) -> Vec<String> {
        let tags = self
            .codes
            .iter()
            .filter(|code| {
                parse_gardiner_code(code)
                    .map(|parsed| parsed.family == family)
                    .unwrap_or(false)
            })
            .filter_map(|code| self.signs.get(code))
            .flat_map(|sign| sign.properties_named(property_names::HAS_TAG))
            .filter_map(|property| property.attribute(property_names::TAG))
            .map(str::to_owned);
        tags.collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    pub fn used_tags(&self) -> Vec<String> {
        self.codes
            .iter()
            .filter_map(|code| self.signs.get(code))
            .flat_map(|sign| sign.properties_named(property_names::HAS_TAG))
            .filter_map(|property| property.attribute(property_names::TAG))
            .map(str::to_owned)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    pub fn sign_info_list(&self) -> Vec<&EditableSignInfo> {
        let mut signs: Vec<_> = self.signs.values().collect();
        signs.sort_by(|left, right| compare_gardiner_codes(left.code(), right.code()));
        signs
    }

    pub fn set_sign_always_display(&mut self, code: &str, user_defined: bool) {
        let sign = self.get_or_create_sign(code);
        sign.set_always_display(true);
        sign.set_always_display_provided_by_user(user_defined);
        self.set_dirty_flag();
    }

    pub fn labels_for_tag_mut(&mut self, tag: &str) -> Option<&mut Vec<XMLInfoProperty>> {
        self.tags.get_mut(tag).map(|info| &mut info.labels)
    }

    pub fn remove_label(
        &mut self,
        property: &XMLInfoProperty,
    ) -> Result<bool, SignInfoEditorError> {
        if property.name() != property_names::TAG_LABEL {
            return Err(SignInfoEditorError::NotTagLabel);
        }
        let tag = property
            .attribute(property_names::TAG)
            .ok_or_else(|| SignInfoEditorError::MissingTag(String::new()))?;
        let info = self
            .tags
            .get_mut(tag)
            .ok_or_else(|| SignInfoEditorError::MissingTag(tag.to_owned()))?;
        let Some(index) = info
            .labels
            .iter()
            .position(|candidate| std::ptr::eq(candidate, property))
        else {
            return Ok(false);
        };
        let mut removed = info.labels.remove(index);
        removed.set_parent(None);
        self.set_dirty_flag();
        Ok(true)
    }

    pub fn defines_tag(&self, tag: &str) -> bool {
        self.tags.contains_key(tag)
    }

    pub fn can_remove_tag(&self, tag: &str) -> bool {
        self.is_user_tag(tag).unwrap_or(false) && !self.used_tags().iter().any(|used| used == tag)
    }

    pub fn remove_tag(&mut self, tag: &str) -> bool {
        if self.used_tags().iter().any(|used| used == tag) {
            return false;
        }
        self.set_dirty_flag();
        self.tags.remove(tag);
        self.notify_listeners(SignInfoModelEvent::Tag(TagEvent::new(
            self.event_source.clone(),
        )));
        true
    }

    pub fn event_source(&self) -> &Arc<SignInfoModelEventSource> {
        &self.event_source
    }

    pub fn add_event_listener<L>(&mut self, listener: Arc<L>) -> u64
    where
        L: SignInfoModelEventListener + 'static,
    {
        let id = self.next_listener_id;
        self.next_listener_id = self.next_listener_id.wrapping_add(1);
        self.listeners.insert(id, listener);
        id
    }

    pub fn remove_event_listener(&mut self, id: u64) -> bool {
        self.listeners.remove(&id).is_some()
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty.load(Ordering::Acquire)
    }

    pub fn clear_dirty_flag(&self) {
        self.dirty.store(false, Ordering::Release);
    }

    pub fn set_dirty_flag(&self) {
        self.dirty.store(true, Ordering::Release);
    }

    fn get_or_create_sign(&mut self, code: &str) -> &mut EditableSignInfo {
        let parent = self.dirty_listener();
        if !self.signs.contains_key(code) {
            self.creation_order.push(code.to_owned());
        }
        let sign = self
            .signs
            .entry(code.to_owned())
            .or_insert_with(|| EditableSignInfo::new(code));
        sign.set_parent(Some(parent));
        sign
    }

    fn get_or_create_tag_info(&mut self, tag: String, user_defined: bool) -> &mut TagInfo {
        if !self.tags.contains_key(&tag) {
            self.tags.insert(
                tag.clone(),
                TagInfo {
                    user_defined,
                    labels: Vec::new(),
                },
            );
            self.set_dirty_flag();
            self.notify_listeners(SignInfoModelEvent::Tag(TagEvent::new(
                self.event_source.clone(),
            )));
        }
        self.tags.get_mut(&tag).expect("tag inserted above")
    }

    fn dirty_listener(&self) -> Arc<dyn ChildListener> {
        let dirty = self.dirty.clone();
        Arc::new(move || dirty.store(true, Ordering::Release))
    }

    fn notify_listeners(&self, event: SignInfoModelEvent) {
        for listener in self.listeners.values() {
            listener.sign_info_model_changed(&event);
        }
    }
}

/// Creates the default editable model from the sign codes available to an app.
pub trait SignInfoModelFactory {
    fn build_default_model(&self) -> SignInfoModel;
}

impl<F> SignInfoModelFactory for F
where
    F: Fn() -> SignInfoModel,
{
    fn build_default_model(&self) -> SignInfoModel {
        self()
    }
}

#[derive(Clone)]
struct ParsedGardinerCode {
    user_id: u32,
    family: String,
    number: u32,
    variant: String,
}

fn parse_gardiner_code(code: &str) -> Option<ParsedGardinerCode> {
    let (user_id, code) = if let Some(rest) = code.strip_prefix("US") {
        let digit_count = rest.chars().take_while(char::is_ascii_digit).count();
        if digit_count == 0 {
            return None;
        }
        (rest[..digit_count].parse().ok()?, &rest[digit_count..])
    } else {
        (0, code)
    };

    let families = ["Aa", "Ff", "NL", "NU"];
    let family = families
        .iter()
        .find(|family| {
            code.get(..family.len())
                .map(|value| value.eq_ignore_ascii_case(family))
                .unwrap_or(false)
        })
        .map(|family| (*family).to_owned())
        .or_else(|| {
            code.chars()
                .next()
                .filter(char::is_ascii_uppercase)
                .map(|family| family.to_string())
        })?;
    let remainder = code.get(family.len()..)?;
    let digit_count = remainder.chars().take_while(char::is_ascii_digit).count();
    if digit_count == 0 {
        return None;
    }
    let number = remainder[..digit_count].parse().ok()?;
    let variant = &remainder[digit_count..];
    if !variant
        .chars()
        .all(|character| character.is_ascii_alphabetic())
    {
        return None;
    }

    Some(ParsedGardinerCode {
        user_id,
        family,
        number,
        variant: variant.to_ascii_lowercase(),
    })
}

fn compare_gardiner_codes(left: &str, right: &str) -> std::cmp::Ordering {
    const FAMILIES: &[&str] = &[
        "A", "B", "C", "D", "E", "F", "G", "H", "I", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
        "T", "U", "V", "W", "X", "Y", "Z", "Aa", "Ff", "NU", "NL",
    ];
    match (parse_gardiner_code(left), parse_gardiner_code(right)) {
        (Some(left_code), Some(right_code)) => {
            let family_order = |family: &str| FAMILIES.iter().position(|known| *known == family);
            family_order(&left_code.family)
                .cmp(&family_order(&right_code.family))
                .then(left_code.number.cmp(&right_code.number))
                .then(left_code.variant.cmp(&right_code.variant))
                .then(left_code.user_id.cmp(&right_code.user_id))
        }
        _ => left.cmp(right),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn model_factory_builds_a_default_model() {
        let factory = || SignInfoModel::from_codes(["A1".to_owned()]);

        let model = factory.build_default_model();

        assert_eq!(model.codes(), ["A1"]);
        assert!(!model.is_dirty());
    }

    #[test]
    fn nested_property_changes_mark_the_model_dirty() {
        let mut model = SignInfoModel::from_codes(["A1".to_owned()]);
        model.clear_dirty_flag();
        let mut property = SignInfoProperty::named("hasTag", true);
        property.set_attribute("sign", "A1");
        property.set_attribute("tag", "animal");
        model.add(property).unwrap();
        model.clear_dirty_flag();

        let sign = model.sign_mut("A1").unwrap();
        let property = sign
            .properties_named_mut("hasTag")
            .into_iter()
            .next()
            .unwrap();
        property.set_content("edited");

        assert!(model.is_dirty());
    }

    #[test]
    fn tag_changes_emit_events_and_used_tags_cannot_be_removed() {
        let mut model = SignInfoModel::from_codes(["A1".to_owned()]);
        let event_count = Arc::new(AtomicUsize::new(0));
        let count = event_count.clone();
        let expected_source = model.event_source().clone();
        let listener_id = model.add_event_listener(Arc::new(move |event: &SignInfoModelEvent| {
            assert!(Arc::ptr_eq(event.source(), &expected_source));
            count.fetch_add(1, Ordering::Relaxed);
        }));

        model.add_tag_category("animal", true);
        let mut property = SignInfoProperty::named("hasTag", true);
        property.set_attribute("sign", "A1");
        property.set_attribute("tag", "animal");
        model.add(property).unwrap();

        assert_eq!(event_count.load(Ordering::Relaxed), 1);
        assert!(!model.can_remove_tag("animal"));
        assert!(!model.remove_tag("animal"));
        assert!(model.remove_event_listener(listener_id));
    }

    #[test]
    fn codes_follow_gardiner_order_and_invalid_codes_are_ignored() {
        let model = SignInfoModel::from_codes(
            ["A10", "G17", "A2", "not-a-code"]
                .into_iter()
                .map(str::to_owned),
        );

        assert_eq!(model.codes(), ["A2", "A10", "G17"]);
        assert_eq!(model.code_after("A2"), Some("A10"));
        assert_eq!(model.code_before("A10"), Some("A2"));
    }

    #[test]
    fn xml_attributes_notify_only_when_the_value_changes() {
        let changes = Arc::new(AtomicUsize::new(0));
        let counter = changes.clone();
        let mut property = XMLInfoProperty::named("label", true);
        property.set_parent(Some(Arc::new(move || {
            counter.fetch_add(1, Ordering::Relaxed);
        })));

        property.set_attribute("lang", "en");
        property.set_attribute("lang", "en");
        property.remove_attribute("lang");

        assert_eq!(changes.load(Ordering::Relaxed), 2);
    }
}
