use crate::mdcreader::AstModelBuilder;
/// Document I/O: `.gly` read/write + JSesh `++JSesh_… +s` header codec.
///
/// Faz 2 `io`. A leading `++JSesh_xxx value +s` header (as in `.gly` files) is
/// stripped before parsing and preserved as raw metadata; `write_gly` re-emits
/// it. UTF-8 (with an optional BOM), MacRoman, and Windows-1252 input are
/// supported. Typed document preferences and embedded-sign extraction remain
/// separate from this structural parse path.
use crate::model::*;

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
    let version = properties
        .iter()
        .find(|(k, v)| k == "JSesh_Info" && !v.trim().is_empty())
        .map(|(_, v)| v.trim())
        .unwrap_or(HEADER_VERSION);
    let mut result = format!("++JSesh_Info {version} +s\n");
    for (key, value) in properties {
        if key != "JSesh_Info" {
            result.push_str(&format!("++{key} {value} +s\n"));
        }
    }
    result
}

/// Decode raw `.gly` bytes to a UTF-8 string (UTF-8 with optional BOM, else MacRoman/Windows-1252).
pub fn decode_gly_bytes(bytes: &[u8]) -> String {
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => decode_legacy_8bit(bytes),
    };
    text.strip_prefix('\u{feff}').unwrap_or(&text).to_string()
}

/// Read a `.gly`/MDC file into a structural model (JSesh header tolerant).
///
/// Header properties are preserved in [`ModelMetadata::header_properties`] so a
/// later write can re-emit them. Unlike [`crate::mdcreader::parse_mdc`], this
/// path retains supported cadrat and inner-group structure.
pub fn read_gly(path: &str) -> ModelResult<HieroglyphicText> {
    let bytes =
        std::fs::read(path).map_err(|e| ModelError::ParserError(format!("read {path}: {e}")))?;
    let text = decode_gly_bytes(&bytes);
    let (properties, body) = parse_jsesh_header(&text);
    let ast = crate::parser::parse_document(body)
        .map_err(|error| ModelError::ParserError(error.to_string()))?;
    let mut doc = AstModelBuilder::new().build(&ast);
    doc.metadata.header_properties = properties;
    Ok(doc)
}

/// Decode classic **MacRoman** bytes to a UTF-8 string.
///
/// 0x00–0x7F is ASCII; 0x80–0xFF maps to the MacRoman supplementary block
/// (`kCFStringEncodingMacRoman`). No external crate.
pub fn decode_mac_roman(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if b < 0x80 {
            out.push(b as char);
        } else {
            out.push(MAC_ROMAN[(b - 0x80) as usize]);
        }
    }
    out
}

/// Decode a Windows-1252 (Latin-1 superset) byte string.
pub fn decode_windows_1252(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if b < 0x80 {
            out.push(b as char);
        } else {
            out.push(WINDOWS_1252[(b - 0x80) as usize]);
        }
    }
    out
}

/// Heuristic: choose MacRoman or Windows-1252 for non-UTF-8 `.gly` files.
///
/// MacRoman uses 0x80-0xBF for accented letters and 0xC0-0xFF largely for math
/// symbols; Windows-1252/Latin-1 uses 0xC0-0xFF for common accented letters
/// (À-ÿ). Many legacy JSesh files on Windows are CP1252.
fn decode_legacy_8bit(bytes: &[u8]) -> String {
    let high_c0_ff = bytes.iter().filter(|&&b| b >= 0xC0).count();
    let high_80_9f = bytes
        .iter()
        .filter(|&&b| (0x80..=0x9F).contains(&b))
        .count();
    // If there are many C0-FF bytes, it's very likely Latin-1/CP1252.
    // MacRoman would map those to math symbols (¿,¬,√,ƒ,π,∫,Ω,æ,ø,…) which are rare.
    if high_c0_ff > high_80_9f {
        decode_windows_1252(bytes)
    } else {
        decode_mac_roman(bytes)
    }
}

/// MacRoman 0x80–0xFF mapping (Unicode scalar values).
const MAC_ROMAN: [char; 128] = [
    '\u{00C4}', '\u{00C5}', '\u{00C7}', '\u{00C9}', '\u{00D1}', '\u{00D6}', '\u{00DC}',
    '\u{00E1}', // 80
    '\u{00E0}', '\u{00E2}', '\u{00E4}', '\u{00E3}', '\u{00E5}', '\u{00E7}', '\u{00E9}',
    '\u{00E8}', // 88
    '\u{00EA}', '\u{00EB}', '\u{00ED}', '\u{00EC}', '\u{00EE}', '\u{00EF}', '\u{00F1}',
    '\u{00F3}', // 90
    '\u{00F2}', '\u{00F4}', '\u{00F6}', '\u{00F5}', '\u{00FA}', '\u{00F9}', '\u{00FB}',
    '\u{00FC}', // 98
    '\u{2020}', '\u{00B0}', '\u{00A2}', '\u{00A3}', '\u{00A7}', '\u{2022}', '\u{00B6}',
    '\u{00DF}', // A0
    '\u{00AE}', '\u{00A9}', '\u{2122}', '\u{00B4}', '\u{00A8}', '\u{2260}', '\u{00C6}',
    '\u{00D8}', // A8
    '\u{221E}', '\u{00B1}', '\u{2264}', '\u{2265}', '\u{00A5}', '\u{00B5}', '\u{2202}',
    '\u{2211}', // B0
    '\u{220F}', '\u{03C0}', '\u{222B}', '\u{00AA}', '\u{00BA}', '\u{03A9}', '\u{00E6}',
    '\u{00F8}', // B8
    '\u{00BF}', '\u{00A1}', '\u{00AC}', '\u{221A}', '\u{0192}', '\u{2248}', '\u{2206}',
    '\u{00AB}', // C0
    '\u{00BB}', '\u{2026}', '\u{00A0}', '\u{00C0}', '\u{00C3}', '\u{00D5}', '\u{0152}',
    '\u{0153}', // C8
    '\u{2013}', '\u{2014}', '\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}', '\u{00F7}',
    '\u{25CA}', // D0
    '\u{00FF}', '\u{0178}', '\u{2044}', '\u{20AC}', '\u{2039}', '\u{203A}', '\u{FB01}',
    '\u{FB02}', // D8
    '\u{2021}', '\u{00B7}', '\u{201A}', '\u{201E}', '\u{2030}', '\u{00C2}', '\u{00CA}',
    '\u{00C1}', // E0
    '\u{00CB}', '\u{00C8}', '\u{00CD}', '\u{00CE}', '\u{00CF}', '\u{00CC}', '\u{00D3}',
    '\u{00D4}', // E8
    '\u{F8FF}', '\u{00D2}', '\u{00DA}', '\u{00DB}', '\u{00D9}', '\u{0131}', '\u{02C6}',
    '\u{02DC}', // F0
    '\u{00AF}', '\u{02D8}', '\u{02D9}', '\u{02DA}', '\u{00B8}', '\u{02DD}', '\u{02DB}',
    '\u{02C7}', // F8
];

/// Windows-1252 0x80–0xFF mapping (Unicode scalar values).
const WINDOWS_1252: [char; 128] = [
    '\u{20AC}', '\u{FFFD}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}',
    '\u{2021}', // 80
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{FFFD}', '\u{017D}',
    '\u{FFFD}', // 88
    '\u{FFFD}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}',
    '\u{2014}', // 90
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{FFFD}', '\u{017E}',
    '\u{0178}', // 98
    '\u{00A0}', '\u{00A1}', '\u{00A2}', '\u{00A3}', '\u{00A4}', '\u{00A5}', '\u{00A6}',
    '\u{00A7}', // A0
    '\u{00A8}', '\u{00A9}', '\u{00AA}', '\u{00AB}', '\u{00AC}', '\u{00AD}', '\u{00AE}',
    '\u{00AF}', // A8
    '\u{00B0}', '\u{00B1}', '\u{00B2}', '\u{00B3}', '\u{00B4}', '\u{00B5}', '\u{00B6}',
    '\u{00B7}', // B0
    '\u{00B8}', '\u{00B9}', '\u{00BA}', '\u{00BB}', '\u{00BC}', '\u{00BD}', '\u{00BE}',
    '\u{00BF}', // B8
    '\u{00C0}', '\u{00C1}', '\u{00C2}', '\u{00C3}', '\u{00C4}', '\u{00C5}', '\u{00C6}',
    '\u{00C7}', // C0
    '\u{00C8}', '\u{00C9}', '\u{00CA}', '\u{00CB}', '\u{00CC}', '\u{00CD}', '\u{00CE}',
    '\u{00CF}', // C8
    '\u{00D0}', '\u{00D1}', '\u{00D2}', '\u{00D3}', '\u{00D4}', '\u{00D5}', '\u{00D6}',
    '\u{00D7}', // D0
    '\u{00D8}', '\u{00D9}', '\u{00DA}', '\u{00DB}', '\u{00DC}', '\u{00DD}', '\u{00DE}',
    '\u{00DF}', // D8
    '\u{00E0}', '\u{00E1}', '\u{00E2}', '\u{00E3}', '\u{00E4}', '\u{00E5}', '\u{00E6}',
    '\u{00E7}', // E0
    '\u{00E8}', '\u{00E9}', '\u{00EA}', '\u{00EB}', '\u{00EC}', '\u{00ED}', '\u{00EE}',
    '\u{00EF}', // E8
    '\u{00F0}', '\u{00F1}', '\u{00F2}', '\u{00F3}', '\u{00F4}', '\u{00F5}', '\u{00F6}',
    '\u{00F7}', // F0
    '\u{00F8}', '\u{00F9}', '\u{00FA}', '\u{00FB}', '\u{00FC}', '\u{00FD}', '\u{00FE}',
    '\u{00FF}', // F8
];

/// Write a model to a `.gly` file with a JSesh header + minimal MDC body.
pub fn write_gly(path: &str, text: &HieroglyphicText) -> ModelResult<()> {
    std::fs::write(path, crate::writer::to_mdc_document(text))
        .map_err(|e| ModelError::ParserError(format!("write {path}: {e}")))
}
