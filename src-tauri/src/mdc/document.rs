//! `.gly` document header codec mirroring `jsesh.io.document.DocumentHeaderCodec`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlyDocument {
    pub headers: BTreeMap<String, String>,
    pub mdc: String,
}

/// Splits a `.gly` file into its `++JSesh_*` header properties and MdC body.
pub fn parse_gly_document(source: &str) -> GlyDocument {
    let mut headers = BTreeMap::new();
    let mut body_lines = Vec::new();
    let mut in_header = true;

    for line in source.lines() {
        let trimmed = line.trim();
        if in_header && trimmed.starts_with("++JSesh_") {
            let rest = trimmed.trim_start_matches("++").trim_end_matches("+s").trim();
            if let Some((key, value)) = rest.split_once(' ') {
                headers.insert(key.trim().to_string(), value.trim().to_string());
            } else {
                headers.insert(rest.to_string(), String::new());
            }
        } else {
            if !trimmed.is_empty() {
                in_header = false;
            }
            if !in_header {
                body_lines.push(line);
            }
        }
    }

    GlyDocument {
        headers,
        mdc: body_lines.join("\n").trim().to_string(),
    }
}

/// Serializes a `GlyDocument` back to standard JSesh `.gly` format.
pub fn serialize_gly_document(doc: &GlyDocument) -> String {
    let mut out = String::new();
    if !doc.headers.contains_key("JSesh_Info") {
        out.push_str("++JSesh_Info 2.0 +s\n");
    }
    for (key, value) in &doc.headers {
        if value.is_empty() {
            out.push_str(&format!("++{key} +s\n"));
        } else {
            out.push_str(&format!("++{key} {value} +s\n"));
        }
    }
    out.push_str(&doc.mdc);
    if !doc.mdc.ends_with('\n') {
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_gly_headers_and_body() {
        let raw = "++JSesh_Info 2.0 +s\n++JSesh_dir lr +s\ni-mn:n-Htp:t*p\n";
        let doc = parse_gly_document(raw);
        assert_eq!(doc.headers.get("JSesh_dir").map(String::as_str), Some("lr"));
        assert_eq!(doc.mdc, "i-mn:n-Htp:t*p");
        let serialized = serialize_gly_document(&doc);
        assert!(serialized.contains("++JSesh_dir lr +s"));
        assert!(serialized.contains("i-mn:n-Htp:t*p"));
    }
}
