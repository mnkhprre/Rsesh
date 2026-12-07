//! Pure-Rust XML reader and writer for JSesh `signs_description.xml` files.

use crate::sign_info_editor::{
    property_names, EditableSignInfo, SignInfoEditorError, SignInfoModel, SignInfoProperty,
    XMLInfoProperty,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

const SYSTEM_SIGN_DESCRIPTIONS_XML: &str =
    include_str!("../resources/jsesh/glyphs/resources/signs_description.xml");

const DOCTYPE_PUBLIC: &str = "-//ORG/QENHERKHOPESHEF//DTD SIGNDESCRIPTION 1.0";
const DOCTYPE_SYSTEM: &str = "sign_description.dtd";

static SYSTEM_MODEL_CACHE: OnceLock<Result<SignInfoModel, SignDescriptionXmlError>> =
    OnceLock::new();

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignDescriptionXmlError {
    MalformedXml(String),
    UnexpectedRoot(String),
    MissingRoot,
    UnhandledElement(String),
    UnexpectedClosingTag { expected: String, found: String },
    UnclosedTag(String),
    MissingAttribute { element: String, attribute: String },
    Editor(SignInfoEditorError),
}

impl std::fmt::Display for SignDescriptionXmlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MalformedXml(msg) => write!(f, "Malformed sign description XML: {msg}"),
            Self::UnexpectedRoot(tag) => {
                write!(f, "Expected a <signs> root element, found <{tag}>")
            }
            Self::MissingRoot => write!(f, "Missing <signs> root element"),
            Self::UnhandledElement(tag) => write!(f, "Unhandled sign description element: {tag}"),
            Self::UnexpectedClosingTag { expected, found } => {
                write!(f, "Expected </{expected}>, found </{found}>")
            }
            Self::UnclosedTag(tag) => write!(f, "Unclosed XML element <{tag}>"),
            Self::MissingAttribute { element, attribute } => {
                write!(f, "Element <{element}> is missing required attribute `{attribute}`")
            }
            Self::Editor(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for SignDescriptionXmlError {}

impl From<SignInfoEditorError> for SignDescriptionXmlError {
    fn from(value: SignInfoEditorError) -> Self {
        Self::Editor(value)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SignInfoEditorSnapshot {
    #[serde(default)]
    pub signs: BTreeMap<String, SignInfoEditorSign>,
    #[serde(default)]
    pub tags: Vec<SignInfoEditorTag>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SignInfoEditorSign {
    #[serde(default)]
    pub always_display: bool,
    #[serde(default)]
    pub always_display_user_defined: bool,
    #[serde(default)]
    pub transliterations: Vec<SignInfoEditorTransliteration>,
    #[serde(default)]
    pub parts: Vec<SignInfoEditorPart>,
    #[serde(default)]
    pub variants: Vec<SignInfoEditorVariant>,
    #[serde(default)]
    pub descriptions: Vec<SignInfoEditorDescription>,
    #[serde(default)]
    pub tags: Vec<SignInfoEditorSignTag>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SignInfoEditorTransliteration {
    pub value: String,
    #[serde(rename = "type")]
    pub value_type: String,
    #[serde(rename = "use")]
    pub use_kind: String,
    pub user_defined: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SignInfoEditorPart {
    pub code: String,
    pub user_defined: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SignInfoEditorVariant {
    pub base_sign: String,
    pub is_similar: bool,
    pub degree: String,
    pub user_defined: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SignInfoEditorDescription {
    pub lang: String,
    pub content: String,
    pub user_defined: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SignInfoEditorSignTag {
    pub name: String,
    pub user_defined: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SignInfoEditorTag {
    pub name: String,
    #[serde(default)]
    pub user_defined: bool,
    #[serde(default)]
    pub labels: Vec<SignInfoEditorTagLabel>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SignInfoEditorTagLabel {
    pub lang: String,
    pub label: String,
    pub user_defined: bool,
}

/// Returns the bundled JSesh system sign descriptions XML source.
pub fn system_sign_descriptions_xml() -> &'static str {
    SYSTEM_SIGN_DESCRIPTIONS_XML
}

/// Returns the cached system `SignInfoModel` parsed from `signs_description.xml`.
pub fn system_sign_info_model() -> Result<&'static SignInfoModel, &'static SignDescriptionXmlError> {
    SYSTEM_MODEL_CACHE
        .get_or_init(|| {
            let mut model = SignInfoModel::from_codes(Vec::new());
            parse_sign_descriptions_into_model(SYSTEM_SIGN_DESCRIPTIONS_XML, false, &mut model)?;
            model.clear_dirty_flag();
            Ok(model)
        })
        .as_ref()
}

/// Parses sign-description XML into a fresh `SignInfoModel`.
pub fn sign_info_model_from_xml(
    xml: &str,
    user_defined: bool,
) -> Result<SignInfoModel, SignDescriptionXmlError> {
    let mut model = SignInfoModel::from_codes(Vec::new());
    parse_sign_descriptions_into_model(xml, user_defined, &mut model)?;
    model.clear_dirty_flag();
    Ok(model)
}

/// Parses sign-description XML into an existing `SignInfoModel`, matching `SignDescriptionReader` + `SignInfoModelBuilder`.
pub fn parse_sign_descriptions_into_model(
    xml: &str,
    user_defined: bool,
    model: &mut SignInfoModel,
) -> Result<(), SignDescriptionXmlError> {
    let mut reader = XmlSaxReader::new(xml);
    let mut handler = SignDescriptionHandler {
        model,
        user_defined,
        current_sign: None,
        current_lang: "en".to_owned(),
        in_sign_description: false,
        current_text: String::new(),
        seen_root: false,
        stack: Vec::new(),
    };
    reader.parse(&mut handler)?;
    if !handler.seen_root {
        return Err(SignDescriptionXmlError::MissingRoot);
    }
    if let Some(unclosed) = handler.stack.pop() {
        return Err(SignDescriptionXmlError::UnclosedTag(unclosed));
    }
    Ok(())
}

/// Serializes the user-defined entries of `model` to JSesh sign-description XML, matching `SignInfoModelXMLWriter`.
pub fn sign_info_model_to_xml(model: &SignInfoModel) -> String {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str(&format!(
        "<!DOCTYPE signs PUBLIC \"{}\" \"{}\">\n",
        DOCTYPE_PUBLIC, DOCTYPE_SYSTEM
    ));
    out.push_str("<signs>\n");

    for sign_info in model.sign_info_list() {
        write_sign_info(&mut out, sign_info);
    }
    for tag in model.tags() {
        write_tag_info(&mut out, tag, model);
    }

    out.push_str("</signs>\n");
    out
}

fn write_sign_info(out: &mut String, sign_info: &EditableSignInfo) {
    let has_user_content = sign_info.is_always_display_provided_by_user()
        || sign_info
            .property_list()
            .iter()
            .any(XMLInfoProperty::is_user_definition);
    if !has_user_content {
        return;
    }

    out.push_str("  <sign sign=\"");
    push_escaped_attr(out, sign_info.code());
    out.push('"');
    if sign_info.is_always_display() && sign_info.is_always_display_provided_by_user() {
        out.push_str(" alwaysDisplay=\"y\"");
    }
    out.push_str(">\n");

    for prop in sign_info.property_list() {
        if !prop.is_user_definition() {
            continue;
        }
        out.push_str("    <");
        out.push_str(prop.name());
        for (name, value) in prop.attributes() {
            out.push(' ');
            out.push_str(name);
            out.push_str("=\"");
            push_escaped_attr(out, value);
            out.push('"');
        }
        if prop.content().is_empty() {
            out.push_str("/>\n");
        } else {
            out.push('>');
            push_escaped_text(out, prop.content());
            out.push_str("</");
            out.push_str(prop.name());
            out.push_str(">\n");
        }
    }

    out.push_str("  </sign>\n");
}

fn write_tag_info(out: &mut String, tag: &str, model: &SignInfoModel) {
    if model.is_user_tag(tag).unwrap_or(false) {
        out.push_str("  <tagCategory tag=\"");
        push_escaped_attr(out, tag);
        out.push_str("\"/>\n");
    }
    if let Some(labels) = model.labels_for_tag(tag) {
        for prop in labels {
            if !prop.is_user_definition() {
                continue;
            }
            out.push_str("  <tagLabel");
            for (name, value) in prop.attributes() {
                out.push(' ');
                out.push_str(name);
                out.push_str("=\"");
                push_escaped_attr(out, value);
                out.push('"');
            }
            out.push_str("/>\n");
        }
    }
}

fn push_escaped_attr(out: &mut String, value: &str) {
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
}

fn push_escaped_text(out: &mut String, value: &str) {
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
}

/// Converts a `SignInfoModel` into the JSON snapshot consumed by `SignInfoEditor.vue`.
pub fn snapshot_from_model(model: &SignInfoModel) -> SignInfoEditorSnapshot {
    let mut signs = BTreeMap::new();
    let mut undeclared_tags = BTreeSet::new();

    for sign in model.sign_info_list() {
        let props = sign.property_list();
        if !sign.is_always_display()
            && !sign.is_always_display_provided_by_user()
            && props.is_empty()
        {
            continue;
        }
        let mut entry = SignInfoEditorSign {
            always_display: sign.is_always_display(),
            always_display_user_defined: sign.is_always_display_provided_by_user(),
            ..Default::default()
        };

        for prop in props {
            let user_defined = prop.is_user_definition();
            match prop.name() {
                "hasTransliteration" => {
                    entry.transliterations.push(SignInfoEditorTransliteration {
                        value: prop.attribute("transliteration").unwrap_or_default().to_owned(),
                        value_type: non_empty_attr(prop, "type", "phonogram"),
                        use_kind: non_empty_attr(prop, "use", "palette"),
                        user_defined,
                    });
                }
                "contains" => {
                    entry.parts.push(SignInfoEditorPart {
                        code: prop.attribute("partCode").unwrap_or_default().to_owned(),
                        user_defined,
                    });
                }
                "variantOf" => {
                    entry.variants.push(SignInfoEditorVariant {
                        base_sign: prop.attribute("baseSign").unwrap_or_default().to_owned(),
                        is_similar: prop.attribute("isSimilar") == Some("y"),
                        degree: non_empty_attr(prop, "linguistic", "unspecified"),
                        user_defined,
                    });
                }
                "signDescription" => {
                    entry.descriptions.push(SignInfoEditorDescription {
                        lang: non_empty_attr(prop, "lang", "en"),
                        content: prop.content().to_owned(),
                        user_defined,
                    });
                }
                "hasTag" => {
                    let tag_name = prop.attribute("tag").unwrap_or_default().to_owned();
                    if !tag_name.is_empty() && !model.defines_tag(&tag_name) {
                        undeclared_tags.insert(tag_name.clone());
                    }
                    entry.tags.push(SignInfoEditorSignTag {
                        name: tag_name,
                        user_defined,
                    });
                }
                _ => {}
            }
        }

        signs.insert(sign.code().to_owned(), entry);
    }

    let mut tags: Vec<SignInfoEditorTag> = model
        .tags()
        .into_iter()
        .map(|name| {
            let labels = model
                .labels_for_tag(name)
                .unwrap_or(&[])
                .iter()
                .map(|prop| SignInfoEditorTagLabel {
                    lang: non_empty_attr(prop, "lang", "en"),
                    label: prop.attribute("label").unwrap_or_default().to_owned(),
                    user_defined: prop.is_user_definition(),
                })
                .collect();
            SignInfoEditorTag {
                name: name.to_owned(),
                user_defined: model.is_user_tag(name).unwrap_or(false),
                labels,
            }
        })
        .collect();

    for name in undeclared_tags {
        tags.push(SignInfoEditorTag {
            name,
            user_defined: false,
            labels: Vec::new(),
        });
    }
    tags.sort_by(|left, right| left.name.cmp(&right.name));

    SignInfoEditorSnapshot { signs, tags }
}

fn non_empty_attr(prop: &XMLInfoProperty, name: &str, default: &str) -> String {
    prop.attribute(name)
        .filter(|value| !value.is_empty())
        .unwrap_or(default)
        .to_owned()
}

/// Builds a `SignInfoModel` from a `SignInfoEditor.vue` JSON snapshot.
pub fn model_from_snapshot(
    snapshot: SignInfoEditorSnapshot,
    sign_codes: Vec<String>,
) -> Result<SignInfoModel, String> {
    let codes = sign_codes
        .into_iter()
        .chain(snapshot.signs.keys().cloned())
        .collect::<BTreeSet<_>>();
    let mut model = SignInfoModel::from_codes(codes.into_iter().collect::<Vec<_>>());

    for tag in snapshot.tags {
        model.add_tag_category(tag.name.clone(), tag.user_defined);
        for label in tag.labels {
            let mut property =
                XMLInfoProperty::named(property_names::TAG_LABEL, label.user_defined);
            property.set_attribute(property_names::TAG, &tag.name);
            property.set_attribute("lang", label.lang);
            property.set_attribute("label", label.label);
            model
                .add_tag_label(property)
                .map_err(|error| error.to_string())?;
        }
    }

    for (code, record) in snapshot.signs {
        for item in record.transliterations {
            let mut property = sign_info_property("hasTransliteration", &code, item.user_defined);
            property.set_attribute("transliteration", item.value);
            property.set_attribute("type", item.value_type);
            property.set_attribute("use", item.use_kind);
            model.add(property).map_err(|error| error.to_string())?;
        }
        for item in record.parts {
            let mut property = sign_info_property("contains", &code, item.user_defined);
            property.set_attribute("partCode", item.code);
            model.add(property).map_err(|error| error.to_string())?;
        }
        for item in record.variants {
            let mut property = sign_info_property("variantOf", &code, item.user_defined);
            property.set_attribute("baseSign", item.base_sign);
            property.set_attribute("isSimilar", if item.is_similar { "y" } else { "n" });
            property.set_attribute("linguistic", item.degree);
            model.add(property).map_err(|error| error.to_string())?;
        }
        for item in record.descriptions {
            let mut property =
                XMLInfoProperty::new("signDescription", item.content, item.user_defined);
            property.set_attribute("sign", &code);
            property.set_attribute("lang", item.lang);
            model.add(property).map_err(|error| error.to_string())?;
        }
        for item in record.tags {
            let mut property = sign_info_property("hasTag", &code, item.user_defined);
            property.set_attribute("tag", item.name);
            model.add(property).map_err(|error| error.to_string())?;
        }

        let mut property_always = false;
        if let Some(sign) = model.sign_mut(&code) {
            sign.set_always_display(record.always_display);
            sign.set_always_display_provided_by_user(record.always_display_user_defined);
            property_always = true;
        }
        if !property_always && (record.always_display || record.always_display_user_defined) {
            model.set_sign_always_display(&code, record.always_display_user_defined);
            if let Some(sign) = model.sign_mut(&code) {
                sign.set_always_display(record.always_display);
            }
        }
    }

    model.clear_dirty_flag();
    Ok(model)
}

fn sign_info_property(name: &str, code: &str, user_defined: bool) -> XMLInfoProperty {
    let mut property = XMLInfoProperty::named(name, user_defined);
    property.set_attribute("sign", code);
    property
}

struct SignDescriptionHandler<'a> {
    model: &'a mut SignInfoModel,
    user_defined: bool,
    current_sign: Option<String>,
    current_lang: String,
    in_sign_description: bool,
    current_text: String,
    seen_root: bool,
    stack: Vec<String>,
}

impl<'a> SignDescriptionHandler<'a> {
    fn update_current_sign(&mut self, attrs: &[(String, String)]) {
        if let Some(sign) = attr_value(attrs, "sign") {
            self.current_sign = Some(sign.to_owned());
        }
        if attr_value(attrs, "alwaysDisplay") == Some("y") {
            if let Some(code) = self.current_sign.as_deref() {
                self.model.set_sign_always_display(code, self.user_defined);
            }
        }
    }

    fn require_current_sign(&self) -> Result<&str, SignDescriptionXmlError> {
        self.current_sign
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or(SignDescriptionXmlError::Editor(
                SignInfoEditorError::MissingSignCode,
            ))
    }

    fn start_element(
        &mut self,
        qname: &str,
        attrs: &[(String, String)],
        self_closing: bool,
    ) -> Result<(), SignDescriptionXmlError> {
        if self.stack.is_empty() {
            if self.seen_root {
                return Err(SignDescriptionXmlError::MalformedXml(format!(
                    "Unexpected element <{qname}> outside root <signs>"
                )));
            }
            if qname != "signs" {
                return Err(SignDescriptionXmlError::UnexpectedRoot(qname.to_owned()));
            }
            self.seen_root = true;
            if !self_closing {
                self.stack.push(qname.to_owned());
            }
            return Ok(());
        }

        if !self_closing {
            self.stack.push(qname.to_owned());
        }

        match qname {
            "signs" => {}
            "sign" => {
                self.update_current_sign(attrs);
            }
            "hasTransliteration" => {
                self.update_current_sign(attrs);
                let code = self.require_current_sign()?.to_owned();
                let mut prop = SignInfoProperty::named("hasTransliteration", self.user_defined);
                prop.set_attribute(property_names::SIGN, code);
                if let Some(v) = attr_value(attrs, "transliteration") {
                    prop.set_attribute("transliteration", v);
                }
                if let Some(v) = attr_value(attrs, "use") {
                    prop.set_attribute("use", v);
                }
                if let Some(v) = attr_value(attrs, "type") {
                    prop.set_attribute("type", v);
                }
                self.model.add(prop)?;
            }
            "variantOf" => {
                self.update_current_sign(attrs);
                let code = self.require_current_sign()?.to_owned();
                let mut prop = SignInfoProperty::named("variantOf", self.user_defined);
                prop.set_attribute(property_names::SIGN, code);
                if let Some(v) = attr_value(attrs, "baseSign") {
                    prop.set_attribute("baseSign", v);
                }
                if let Some(v) = attr_value(attrs, "isSimilar") {
                    prop.set_attribute("isSimilar", v);
                }
                if let Some(v) = attr_value(attrs, "linguistic") {
                    prop.set_attribute("linguistic", v);
                }
                // JSesh's `addVariant` registers the base sign before the sign itself.
                if let Some(base) = attr_value(attrs, "baseSign") {
                    self.model.register_code(base);
                }
                self.model.add(prop)?;
            }
            "isPartOf" => {
                self.update_current_sign(attrs);
                let part_code = self.require_current_sign()?.to_owned();
                let base_sign = attr_value(attrs, "baseSign").ok_or_else(|| {
                    SignDescriptionXmlError::MissingAttribute {
                        element: "isPartOf".to_owned(),
                        attribute: "baseSign".to_owned(),
                    }
                })?;
                let mut prop = SignInfoProperty::named("contains", self.user_defined);
                // JSesh's `addPartOf` registers the part before the containing sign.
                self.model.register_code(&part_code);
                prop.set_attribute(property_names::SIGN, base_sign);
                prop.set_attribute("partCode", part_code);
                self.model.add(prop)?;
            }
            "contains" => {
                self.update_current_sign(attrs);
                let base_sign = self.require_current_sign()?.to_owned();
                let part_code = attr_value(attrs, "partCode").ok_or_else(|| {
                    SignDescriptionXmlError::MissingAttribute {
                        element: "contains".to_owned(),
                        attribute: "partCode".to_owned(),
                    }
                })?;
                let mut prop = SignInfoProperty::named("contains", self.user_defined);
                // JSesh's `addPartOf` registers the part before the containing sign.
                self.model.register_code(part_code);
                prop.set_attribute(property_names::SIGN, base_sign);
                prop.set_attribute("partCode", part_code);
                self.model.add(prop)?;
            }
            "signDescription" => {
                self.update_current_sign(attrs);
                self.current_lang = attr_value(attrs, "lang").unwrap_or("en").to_owned();
                self.current_text.clear();
                self.in_sign_description = true;
                if self_closing {
                    self.finish_sign_description()?;
                }
            }
            "hasTag" => {
                self.update_current_sign(attrs);
                let code = self.require_current_sign()?.to_owned();
                let mut prop = SignInfoProperty::named(property_names::HAS_TAG, self.user_defined);
                prop.set_attribute(property_names::SIGN, code);
                if let Some(tag) = attr_value(attrs, property_names::TAG) {
                    prop.set_attribute(property_names::TAG, tag);
                }
                self.model.add(prop)?;
            }
            "tagCategory" => {
                let tag = attr_value(attrs, property_names::TAG).ok_or_else(|| {
                    SignDescriptionXmlError::MissingAttribute {
                        element: "tagCategory".to_owned(),
                        attribute: "tag".to_owned(),
                    }
                })?;
                self.model.add_tag_category(tag, self.user_defined);
            }
            "tagLabel" => {
                let tag = attr_value(attrs, property_names::TAG).ok_or_else(|| {
                    SignDescriptionXmlError::MissingAttribute {
                        element: "tagLabel".to_owned(),
                        attribute: "tag".to_owned(),
                    }
                })?;
                let lang = attr_value(attrs, "lang").unwrap_or("en");
                let label = attr_value(attrs, "label").unwrap_or("");
                self.model
                    .add_tag_label_values(tag, lang, label, self.user_defined)?;
            }
            "isDeterminative" => {
                self.update_current_sign(attrs);
                let code = self.require_current_sign()?.to_owned();
                // JSesh's `addDeterminativeValue` registers the sign.
                self.model.register_code(&code);
            }
            "phantom" => {
                self.update_current_sign(attrs);
            }
            "determinativeCategory" => {}
            other => return Err(SignDescriptionXmlError::UnhandledElement(other.to_owned())),
        }

        Ok(())
    }

    fn finish_sign_description(&mut self) -> Result<(), SignDescriptionXmlError> {
        let code = self.require_current_sign()?.to_owned();
        let text = std::mem::take(&mut self.current_text);
        let mut prop = SignInfoProperty::new("signDescription", text, self.user_defined);
        prop.set_attribute(property_names::SIGN, code);
        prop.set_attribute("lang", self.current_lang.clone());
        self.model.add(prop)?;
        self.in_sign_description = false;
        Ok(())
    }

    fn characters(&mut self, text: &str) {
        if self.in_sign_description {
            self.current_text.push_str(text);
        }
    }

    fn end_element(&mut self, qname: &str) -> Result<(), SignDescriptionXmlError> {
        let Some(expected) = self.stack.pop() else {
            return Err(SignDescriptionXmlError::UnexpectedClosingTag {
                expected: "<none>".to_owned(),
                found: qname.to_owned(),
            });
        };
        if expected != qname {
            return Err(SignDescriptionXmlError::UnexpectedClosingTag {
                expected,
                found: qname.to_owned(),
            });
        }
        if qname == "signDescription" {
            self.finish_sign_description()?;
        }
        Ok(())
    }
}

fn attr_value<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
}

struct XmlSaxReader<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> XmlSaxReader<'a> {
    fn new(input: &'a str) -> Self {
        let mut pos = 0;
        if input.starts_with('\u{feff}') {
            pos = '\u{feff}'.len_utf8();
        }
        Self {
            input,
            bytes: input.as_bytes(),
            pos,
        }
    }

    fn parse(&mut self, handler: &mut SignDescriptionHandler<'_>) -> Result<(), SignDescriptionXmlError> {
        while self.pos < self.bytes.len() {
            if self.bytes[self.pos] == b'<' {
                self.parse_markup(handler)?;
            } else {
                let start = self.pos;
                while self.pos < self.bytes.len() && self.bytes[self.pos] != b'<' {
                    self.pos += 1;
                }
                let raw = &self.input[start..self.pos];
                if handler.in_sign_description {
                    let decoded = decode_entities(raw)?;
                    handler.characters(&decoded);
                } else if raw.bytes().any(|b| !b.is_ascii_whitespace()) && handler.stack.is_empty() {
                    return Err(SignDescriptionXmlError::MalformedXml(
                        "Unexpected text content outside root element".to_owned(),
                    ));
                }
            }
        }
        Ok(())
    }

    fn parse_markup(&mut self, handler: &mut SignDescriptionHandler<'_>) -> Result<(), SignDescriptionXmlError> {
        let rest = &self.input[self.pos..];
        if rest.starts_with("<!--") {
            let Some(end) = rest.find("-->") else {
                return Err(SignDescriptionXmlError::MalformedXml(
                    "Unterminated XML comment".to_owned(),
                ));
            };
            self.pos += end + 3;
            return Ok(());
        }
        if rest.starts_with("<?") {
            let Some(end) = rest.find("?>") else {
                return Err(SignDescriptionXmlError::MalformedXml(
                    "Unterminated XML processing instruction".to_owned(),
                ));
            };
            self.pos += end + 2;
            return Ok(());
        }
        if rest.starts_with("<![CDATA[") {
            let Some(end) = rest.find("]]>") else {
                return Err(SignDescriptionXmlError::MalformedXml(
                    "Unterminated CDATA section".to_owned(),
                ));
            };
            handler.characters(&rest[9..end]);
            self.pos += end + 3;
            return Ok(());
        }
        if rest.starts_with("<!DOCTYPE") || rest.starts_with("<!doctype") {
            self.skip_doctype()?;
            return Ok(());
        }
        if rest.starts_with("</") {
            self.pos += 2;
            let name = self.read_name()?;
            self.skip_whitespace();
            if self.peek_byte() != Some(b'>') {
                return Err(SignDescriptionXmlError::MalformedXml(format!(
                    "Expected '>' closing </{name}>"
                )));
            }
            self.pos += 1;
            return handler.end_element(name);
        }

        self.pos += 1; // '<'
        let name = self.read_name()?;
        let mut attrs = Vec::new();
        let self_closing;
        loop {
            self.skip_whitespace();
            if self.input[self.pos..].starts_with("/>") {
                self.pos += 2;
                self_closing = true;
                break;
            }
            if self.peek_byte() == Some(b'>') {
                self.pos += 1;
                self_closing = false;
                break;
            }
            let attr_name = self.read_name()?.to_owned();
            self.skip_whitespace();
            if self.peek_byte() != Some(b'=') {
                return Err(SignDescriptionXmlError::MalformedXml(format!(
                    "Expected '=' after attribute `{attr_name}` on <{name}>"
                )));
            }
            self.pos += 1;
            self.skip_whitespace();
            let raw_val = self.read_quoted_value()?;
            let val = decode_entities(raw_val)?;
            attrs.push((attr_name, val));
        }

        handler.start_element(name, &attrs, self_closing)
    }

    fn skip_doctype(&mut self) -> Result<(), SignDescriptionXmlError> {
        self.pos += 2; // "<!"
        let mut in_quote: Option<u8> = None;
        let mut bracket_depth = 0usize;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            if let Some(q) = in_quote {
                if b == q {
                    in_quote = None;
                }
            } else {
                match b {
                    b'"' | b'\'' => in_quote = Some(b),
                    b'[' => bracket_depth += 1,
                    b']' => bracket_depth = bracket_depth.saturating_sub(1),
                    b'>' if bracket_depth == 0 => return Ok(()),
                    _ => {}
                }
            }
        }
        Err(SignDescriptionXmlError::MalformedXml(
            "Unterminated DOCTYPE declaration".to_owned(),
        ))
    }

    fn read_name(&mut self) -> Result<&'a str, SignDescriptionXmlError> {
        let start = self.pos;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b':' | b'.') || b >= 0x80 {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(SignDescriptionXmlError::MalformedXml(
                "Expected XML identifier".to_owned(),
            ));
        }
        Ok(&self.input[start..self.pos])
    }

    fn read_quoted_value(&mut self) -> Result<&'a str, SignDescriptionXmlError> {
        let Some(quote) = self.peek_byte().filter(|b| *b == b'"' || *b == b'\'') else {
            return Err(SignDescriptionXmlError::MalformedXml(
                "Expected quoted XML attribute value".to_owned(),
            ));
        };
        self.pos += 1;
        let start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos] != quote {
            self.pos += 1;
        }
        if self.pos >= self.bytes.len() {
            return Err(SignDescriptionXmlError::MalformedXml(
                "Unterminated XML attribute value".to_owned(),
            ));
        }
        let val = &self.input[start..self.pos];
        self.pos += 1;
        Ok(val)
    }

    fn skip_whitespace(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek_byte(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }
}

fn decode_entities(input: &str) -> Result<String, SignDescriptionXmlError> {
    if !input.contains('&') {
        return Ok(input.to_owned());
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after_amp = &rest[amp + 1..];
        let Some(semi) = after_amp.find(';') else {
            return Err(SignDescriptionXmlError::MalformedXml(
                "Unterminated XML entity reference".to_owned(),
            ));
        };
        let entity = &after_amp[..semi];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                let code = u32::from_str_radix(&entity[2..], 16).map_err(|_| {
                    SignDescriptionXmlError::MalformedXml(format!("Invalid XML entity `&{entity};`"))
                })?;
                let ch = char::from_u32(code).ok_or_else(|| {
                    SignDescriptionXmlError::MalformedXml(format!("Invalid XML char `&{entity};`"))
                })?;
                out.push(ch);
            }
            _ if entity.starts_with('#') => {
                let code = entity[1..].parse::<u32>().map_err(|_| {
                    SignDescriptionXmlError::MalformedXml(format!("Invalid XML entity `&{entity};`"))
                })?;
                let ch = char::from_u32(code).ok_or_else(|| {
                    SignDescriptionXmlError::MalformedXml(format!("Invalid XML char `&{entity};`"))
                })?;
                out.push(ch);
            }
            _ => {
                return Err(SignDescriptionXmlError::MalformedXml(format!(
                    "Unknown XML entity `&{entity};`"
                )));
            }
        }
        rest = &after_amp[semi + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bundled_system_signs_description_xml() {
        let model = system_sign_info_model().expect("bundled signs_description.xml should parse");
        let a1 = model.sign("A1").expect("A1 should exist");
        assert!(a1.is_always_display());
        assert!(!a1.is_always_display_provided_by_user());
        assert!(a1
            .properties_named("hasTransliteration")
            .iter()
            .any(|p| p.attribute("transliteration") == Some("i")));
        assert!(a1
            .properties_named("hasTag")
            .iter()
            .any(|p| p.attribute("tag") == Some("seated")));

        let a5 = model.sign("A5").expect("A5 should exist");
        assert!(a5
            .properties_named("contains")
            .iter()
            .any(|p| p.attribute("partCode") == Some("Aa5")));
        assert!(model.defines_tag("seated"));
        assert!(!model.is_dirty());
    }

    #[test]
    fn supports_is_part_of_entities_cdata_and_xml_roundtrip() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE signs PUBLIC "-//ORG/QENHERKHOPESHEF//DTD SIGNDESCRIPTION 1.0" "sign_description.dtd">
<signs>
  <sign sign="A1" alwaysDisplay="y">
    <hasTransliteration sign="A1" transliteration="i" type="ideogram" use="keyboard"/>
    <variantOf sign="A1" baseSign="A1A" isSimilar="y" linguistic="partial"/>
    <signDescription sign="A1" lang="en">Man &amp; <![CDATA[text <ok>]]></signDescription>
    <hasTag sign="A1" tag="customTag"/>
  </sign>
  <isPartOf sign="Aa5" baseSign="A5"/>
  <tagCategory tag="customTag"/>
  <tagLabel tag="customTag" lang="en" label="Custom Tag"/>
</signs>"#;

        let model = sign_info_model_from_xml(xml, true).expect("parse user XML");
        let a1 = model.sign("A1").expect("A1");
        assert!(a1.is_always_display());
        assert!(a1.is_always_display_provided_by_user());
        assert_eq!(
            a1.properties_named("signDescription")[0].content(),
            "Man & text <ok>"
        );
        let a5 = model.sign("A5").expect("A5 from isPartOf");
        assert_eq!(
            a5.properties_named("contains")[0].attribute("partCode"),
            Some("Aa5")
        );

        let exported = sign_info_model_to_xml(&model);
        assert!(exported.contains("<!DOCTYPE signs PUBLIC \"-//ORG/QENHERKHOPESHEF//DTD SIGNDESCRIPTION 1.0\" \"sign_description.dtd\">"));
        assert!(exported.contains("<tagCategory tag=\"customTag\"/>"));
        assert!(exported.contains("<tagLabel label=\"Custom Tag\" lang=\"en\" tag=\"customTag\"/>"));
        assert!(exported.contains("Man &amp; text &lt;ok&gt;"));

        let reparsed = sign_info_model_from_xml(&exported, true).expect("reparse exported XML");
        assert_eq!(snapshot_from_model(&model), snapshot_from_model(&reparsed));
    }

    #[test]
    fn system_entries_are_excluded_when_writing_user_xml() {
        let mut model =
            sign_info_model_from_xml(system_sign_descriptions_xml(), false).unwrap();
        let _ = model.add_tag_label_values("seated", "tr", "oturan", true);
        let xml = sign_info_model_to_xml(&model);
        assert!(!xml.contains("sign=\"A1\""));
        assert!(xml.contains("label=\"oturan\""));
        assert!(!xml.contains("<tagCategory tag=\"seated\"/>"));
    }

    #[test]
    fn rejects_unknown_elements_and_malformed_xml() {
        assert!(matches!(
            sign_info_model_from_xml("<signs><unknown/></signs>", true),
            Err(SignDescriptionXmlError::UnhandledElement(tag)) if tag == "unknown"
        ));
        assert!(sign_info_model_from_xml("<other/>", true).is_err());
        assert!(sign_info_model_from_xml("<signs><sign sign=\"A1\"></signs>", true).is_err());
    }
}
