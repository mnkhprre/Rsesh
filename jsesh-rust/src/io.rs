/// Document I/O: `.gly` read/write + JSesh `++JSesh_… +s` header codec.
///
/// Faz 2 `io`. A leading `++JSesh_xxx value +s` header (as in `.gly` files) is
/// stripped for parsing; `write_gly` re-emits one. UTF-8 (with an optional
/// byte-order mark) is supported. Full `DocumentPreferences`, `LayoutSettings`,
/// MacRoman decoding and `embedded-signs` are a follow-up.

use crate::model::*;
use crate::mdcreader::parse_mdc;
use crate::writer::to_mdc;

/// The prefix of a JSesh header property line.
pub const JSESH_INFO_PREFIX: &str = "++JSesh_";
/// The version written in `JSesh_Info` (matches `jsesh-js` `writeJSeshHeader`).
pub const HEADER_VERSION: &str = "2.0";

/// The value of a header line `++JSesh_xxx value +s`: the text between the
/// property name and the final ` +s` (may contain spaces); a line without the
/// final ` +s` gives its first word.
fn header_value(line: &str) -> String {
    let start = line.find(' ');
    if let Some(start) = start {
        if line.ends_with(" +s") && line.len() >= start + 4 {
            return line[start + 1..line.len() - 3].to_string();
        }
    }
    line.split(' ').nth(1).unwrap_or("").to_string()
}

/// Split a JSesh file into its header properties and MdC body.
///
/// Properties are kept as strings keyed by their full name (e.g.
/// `JSesh_page_direction`). A leading byte-order mark is ignored. Port of
/// `stripJSeshHeader` in `jsesh-js/packages/core/src/document/header.ts`.
pub fn parse_jsesh_header(source: &str) -> (Vec<(String, String)>, &str) {
    let mut pos = 0;
    if let Some(rest) = source.strip_prefix('\u{feff}') {
        pos = source.len() - rest.len();
    }
    let mut properties: Vec<(String, String)> = Vec::new();
    while source[pos..].starts_with(JSESH_INFO_PREFIX) {
        let rest = &source[pos..];
        let end = rest.find(|c| c == '\n' || c == '\r').unwrap_or(rest.len());
        let line = &rest[..end];
        // key: first token after "++"
        let key = line
            .split(' ')
            .next()
            .unwrap_or("")
            .trim_start_matches("++")
            .to_string();
        let value = header_value(line);
        properties.push((key, value));
        pos += end;
        if pos < source.len() {
            if source[pos..].starts_with("\r\n") {
                pos += 2;
            } else {
                pos += 1;
            }
        }
    }
    (properties, &source[pos..])
}

/// Write a JSesh header for `properties` (the `JSesh_Info` line first).
/// Mirrors `writeJSeshHeader`.
pub fn write_jsesh_header(properties: &[(String, String)]) -> String {
    let mut result = format!("++JSesh_Info {HEADER_VERSION} +s\n");
    for (key, value) in properties {
        if key != "JSesh_Info" {
            result.push_str(&format!("++{key} {value} +s\n"));
        }
    }
    result
}

/// Read a `.gly`/MDC file into a model (JSesh header tolerant, UTF-8 + BOM).
pub fn read_gly(path: &str) -> ModelResult<HieroglyphicText> {
    let bytes = std::fs::read(path).map_err(|e| ModelError::ParserError(format!("read {path}: {e}")))?;
    // UTF-8 with an optional BOM; `parse_jsesh_header`/`parse_mdc` skip a BOM.
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text).to_string();
    parse_mdc(&text)
}

/// Write a model to a `.gly` file with a JSesh header + minimal MDC body.
pub fn write_gly(path: &str, text: &HieroglyphicText) -> ModelResult<()> {
    let header = write_jsesh_header(&[]);
    let mdc = to_mdc(text);
    std::fs::write(path, format!("{header}{mdc}"))
        .map_err(|e| ModelError::ParserError(format!("write {path}: {e}")))
}
