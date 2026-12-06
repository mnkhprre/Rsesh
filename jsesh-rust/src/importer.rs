//! PDF & RTF MdC document importers (`jsesh.io.importer.pdf` & `jsesh.io.importer.rtf`).
//!
//! Ports:
//! - `PDFImporter` (`import_mdc_from_pdf_bytes`): extracts MdC stored in PDF `/Info` `/Subject`
//!   prefixed by `Content-type: application/jsesh...`.
//! - `RTFLexer`, `RTFReader`, `RTFImporter` (`import_mdc_from_rtf_bytes`): extracts MdC stored in
//!   EMF header comments (`"JSesh\0<mdc>"`) inside `\pict\emfblip` groups.

use std::path::Path;

use crate::io::decode_windows_1252;

pub const PDF_CONTENT_TYPE_PREFIX: &str = "Content-type: application/jsesh";

/// Supported import container formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportedDocumentFormat {
    Pdf,
    Rtf,
}

impl ImportedDocumentFormat {
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.trim().trim_start_matches('.').to_ascii_lowercase().as_str() {
            "pdf" => Some(Self::Pdf),
            "rtf" => Some(Self::Rtf),
            _ => None,
        }
    }

    pub fn detect_from_bytes(bytes: &[u8]) -> Option<Self> {
        let trimmed = trim_leading_ascii_ws(bytes);
        if trimmed.starts_with(b"{\\rtf") {
            return Some(Self::Rtf);
        }
        let head = &bytes[..bytes.len().min(1024)];
        if find_subslice(head, b"%PDF-", 0).is_some() {
            return Some(Self::Pdf);
        }
        None
    }
}

/// Imported MdC source together with the detected container format.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ImportedDocument {
    pub format: ImportedDocumentFormat,
    pub mdc: String,
}

/// Imports MdC from a `.pdf` or `.rtf` file on disk.
pub fn import_mdc_from_file(path: &Path) -> Result<ImportedDocument, String> {
    let bytes = std::fs::read(path)
        .map_err(|e| format!("Unable to read import file {}: {e}", path.display()))?;
    let ext = path.extension().and_then(|e| e.to_str());
    import_mdc_from_bytes(&bytes, ext)
}

/// Imports MdC from raw `.pdf` or `.rtf` bytes, using `hint_extension` or magic bytes.
pub fn import_mdc_from_bytes(
    bytes: &[u8],
    hint_extension: Option<&str>,
) -> Result<ImportedDocument, String> {
    let format = ImportedDocumentFormat::detect_from_bytes(bytes)
        .or_else(|| hint_extension.and_then(ImportedDocumentFormat::from_extension))
        .ok_or_else(|| "Unsupported import format: expected a PDF or RTF file".to_string())?;

    let mdc = match format {
        ImportedDocumentFormat::Pdf => import_mdc_from_pdf_bytes(bytes)?,
        ImportedDocumentFormat::Rtf => import_mdc_from_rtf_bytes(bytes)?,
    };
    Ok(ImportedDocument { format, mdc })
}

// ============================================================
// PDF Importer (`PDFImporter`)
// ============================================================

/// Extracts embedded JSesh MdC metadata from a PDF file's `/Subject` field.
pub fn import_mdc_from_pdf_bytes(bytes: &[u8]) -> Result<String, String> {
    let head = &bytes[..bytes.len().min(1024)];
    if find_subslice(head, b"%PDF-", 0).is_none() {
        return Err("Invalid PDF file: missing %PDF- header".to_string());
    }

    let mut subject_candidates = Vec::new();

    // Check trailers from last to first (incremental updates override earlier trailers).
    let trailer_positions = find_all_subslice(bytes, b"trailer");
    for pos in trailer_positions.into_iter().rev() {
        if !is_pdf_token_boundary_before(bytes, pos) {
            continue;
        }
        let after = skip_pdf_ws_and_comments(bytes, pos + b"trailer".len());
        if bytes.get(after..after + 2) != Some(b"<<") {
            continue;
        }
        if let Some(info_val_pos) = extract_dict_entry_value(bytes, after, b"Info") {
            if let Some((obj_num, gen_num)) = parse_pdf_indirect_ref(bytes, info_val_pos) {
                if let Some(info_body) = find_pdf_object_body(bytes, obj_num, gen_num) {
                    let dict_start = skip_pdf_ws_and_comments(bytes, info_body);
                    if bytes.get(dict_start..dict_start + 2) == Some(b"<<") {
                        if let Some(subj_val_pos) =
                            extract_dict_entry_value(bytes, dict_start, b"Subject")
                        {
                            if let Some(subj) = resolve_pdf_string_value(bytes, subj_val_pos) {
                                subject_candidates.push(subj);
                            }
                        }
                    }
                }
            } else if bytes.get(info_val_pos..info_val_pos + 2) == Some(b"<<") {
                if let Some(subj_val_pos) =
                    extract_dict_entry_value(bytes, info_val_pos, b"Subject")
                {
                    if let Some(subj) = resolve_pdf_string_value(bytes, subj_val_pos) {
                        subject_candidates.push(subj);
                    }
                }
            }
        }
    }

    // Fallback: scan uncompressed `/Subject` dictionary entries when xref streams omit `trailer`.
    if subject_candidates.is_empty() {
        for pos in find_all_subslice(bytes, b"/Subject").into_iter().rev() {
            let after_key = pos + b"/Subject".len();
            let Some(&next) = bytes.get(after_key) else {
                continue;
            };
            if !is_pdf_ws(next) && !is_pdf_delimiter(next) {
                continue;
            }
            let val_pos = skip_pdf_ws_and_comments(bytes, after_key);
            if let Some(subj) = resolve_pdf_string_value(bytes, val_pos) {
                subject_candidates.push(subj);
            }
        }
    }

    for subject in subject_candidates {
        if subject.starts_with(PDF_CONTENT_TYPE_PREFIX) {
            return extract_mdc_from_pdf_subject(&subject);
        }
    }

    Err("No JSesh MdC data found in PDF (/Subject metadata missing)".to_string())
}

fn extract_mdc_from_pdf_subject(subject: &str) -> Result<String, String> {
    if let Some(idx) = subject.find("\r\n\r\n") {
        return Ok(subject[idx + 4..].to_string());
    }
    if let Some(idx) = subject.find("\n\n") {
        return Ok(subject[idx + 2..].to_string());
    }
    Err("PDF /Subject JSesh metadata header is malformed".to_string())
}

fn trim_leading_ascii_ws(mut bytes: &[u8]) -> &[u8] {
    while let Some(&b) = bytes.first() {
        if b.is_ascii_whitespace() {
            bytes = &bytes[1..];
        } else {
            break;
        }
    }
    bytes
}

fn is_pdf_ws(b: u8) -> bool {
    matches!(b, 0x00 | b'\t' | b'\n' | 0x0C | b'\r' | b' ')
}

fn is_pdf_delimiter(b: u8) -> bool {
    matches!(
        b,
        b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
    )
}

fn is_pdf_token_boundary_before(bytes: &[u8], pos: usize) -> bool {
    pos == 0 || is_pdf_ws(bytes[pos - 1]) || is_pdf_delimiter(bytes[pos - 1])
}

fn skip_pdf_ws_and_comments(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() {
        if is_pdf_ws(bytes[i]) {
            i += 1;
        } else if bytes[i] == b'%' {
            while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
                i += 1;
            }
        } else {
            break;
        }
    }
    i
}

fn find_subslice(haystack: &[u8], needle: &[u8], start: usize) -> Option<usize> {
    if needle.is_empty() || start + needle.len() > haystack.len() {
        return None;
    }
    haystack[start..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|rel| start + rel)
}

fn find_all_subslice(haystack: &[u8], needle: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some(found) = find_subslice(haystack, needle, pos) {
        out.push(found);
        pos = found + needle.len().max(1);
    }
    out
}

fn parse_pdf_uint(bytes: &[u8], start: usize) -> Option<(u64, usize)> {
    let mut i = start;
    let mut val = 0u64;
    let mut digits = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        val = val.checked_mul(10)?.checked_add((bytes[i] - b'0') as u64)?;
        i += 1;
        digits += 1;
    }
    (digits > 0).then_some((val, i))
}

fn parse_pdf_indirect_ref(bytes: &[u8], start: usize) -> Option<(u64, u64)> {
    let i = skip_pdf_ws_and_comments(bytes, start);
    let (obj_num, next) = parse_pdf_uint(bytes, i)?;
    let i = skip_pdf_ws_and_comments(bytes, next);
    if i == next {
        return None;
    }
    let (gen_num, next2) = parse_pdf_uint(bytes, i)?;
    let i = skip_pdf_ws_and_comments(bytes, next2);
    if i == next2 {
        return None;
    }
    if bytes.get(i) == Some(&b'R')
        && bytes
            .get(i + 1)
            .is_none_or(|&b| is_pdf_ws(b) || is_pdf_delimiter(b))
    {
        Some((obj_num, gen_num))
    } else {
        None
    }
}

fn find_pdf_object_body(bytes: &[u8], obj_num: u64, gen_num: u64) -> Option<usize> {
    let marker_obj = obj_num.to_string().into_bytes();
    let mut found_body = None;
    for pos in find_all_subslice(bytes, &marker_obj) {
        if !is_pdf_token_boundary_before(bytes, pos) {
            continue;
        }
        let after_obj_num = pos + marker_obj.len();
        if bytes.get(after_obj_num).is_some_and(u8::is_ascii_digit) {
            continue;
        }
        let gen_start = skip_pdf_ws_and_comments(bytes, after_obj_num);
        if gen_start == after_obj_num {
            continue;
        }
        let Some((parsed_gen, after_gen)) = parse_pdf_uint(bytes, gen_start) else {
            continue;
        };
        if parsed_gen != gen_num {
            continue;
        }
        let kw_start = skip_pdf_ws_and_comments(bytes, after_gen);
        if kw_start == after_gen {
            continue;
        }
        if bytes.get(kw_start..kw_start + 3) == Some(b"obj")
            && bytes
                .get(kw_start + 3)
                .is_none_or(|&b| is_pdf_ws(b) || is_pdf_delimiter(b))
        {
            found_body = Some(kw_start + 3);
        }
    }
    found_body
}

fn extract_dict_entry_value(bytes: &[u8], dict_start: usize, key: &[u8]) -> Option<usize> {
    if bytes.get(dict_start..dict_start + 2) != Some(b"<<") {
        return None;
    }
    let mut i = dict_start + 2;
    let mut dict_depth = 1usize;
    let mut array_depth = 0usize;

    while i < bytes.len() && dict_depth > 0 {
        i = skip_pdf_ws_and_comments(bytes, i);
        if i >= bytes.len() {
            break;
        }
        if bytes.get(i..i + 2) == Some(b"<<") {
            dict_depth += 1;
            i += 2;
            continue;
        }
        if bytes.get(i..i + 2) == Some(b">>") {
            dict_depth -= 1;
            i += 2;
            continue;
        }
        match bytes[i] {
            b'(' => {
                if let Some((_, next)) = parse_pdf_literal_string(bytes, i) {
                    i = next;
                } else {
                    break;
                }
            }
            b'<' => {
                if let Some((_, next)) = parse_pdf_hex_string(bytes, i) {
                    i = next;
                } else {
                    break;
                }
            }
            b'[' => {
                array_depth += 1;
                i += 1;
            }
            b']' => {
                array_depth = array_depth.saturating_sub(1);
                i += 1;
            }
            b'/' => {
                let name_start = i + 1;
                let mut name_end = name_start;
                while name_end < bytes.len()
                    && !is_pdf_ws(bytes[name_end])
                    && !is_pdf_delimiter(bytes[name_end])
                {
                    name_end += 1;
                }
                if dict_depth == 1 && array_depth == 0 && &bytes[name_start..name_end] == key {
                    return Some(skip_pdf_ws_and_comments(bytes, name_end));
                }
                i = name_end;
            }
            _ => {
                i += 1;
            }
        }
    }
    None
}

fn resolve_pdf_string_value(bytes: &[u8], value_start: usize) -> Option<String> {
    let pos = skip_pdf_ws_and_comments(bytes, value_start);
    if bytes.get(pos) == Some(&b'(') {
        let (raw, _) = parse_pdf_literal_string(bytes, pos)?;
        return Some(decode_pdf_text_bytes(&raw));
    }
    if bytes.get(pos) == Some(&b'<') && bytes.get(pos..pos + 2) != Some(b"<<") {
        let (raw, _) = parse_pdf_hex_string(bytes, pos)?;
        return Some(decode_pdf_text_bytes(&raw));
    }
    if let Some((obj_num, gen_num)) = parse_pdf_indirect_ref(bytes, pos) {
        let body = find_pdf_object_body(bytes, obj_num, gen_num)?;
        let inner = skip_pdf_ws_and_comments(bytes, body);
        if bytes.get(inner) == Some(&b'(') {
            let (raw, _) = parse_pdf_literal_string(bytes, inner)?;
            return Some(decode_pdf_text_bytes(&raw));
        }
        if bytes.get(inner) == Some(&b'<') && bytes.get(inner..inner + 2) != Some(b"<<") {
            let (raw, _) = parse_pdf_hex_string(bytes, inner)?;
            return Some(decode_pdf_text_bytes(&raw));
        }
    }
    None
}

fn parse_pdf_literal_string(bytes: &[u8], start: usize) -> Option<(Vec<u8>, usize)> {
    if bytes.get(start) != Some(&b'(') {
        return None;
    }
    let mut out = Vec::new();
    let mut i = start + 1;
    let mut depth = 1usize;

    while i < bytes.len() {
        let b = bytes[i];
        match b {
            b'(' => {
                depth += 1;
                out.push(b);
                i += 1;
            }
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some((out, i + 1));
                }
                out.push(b);
                i += 1;
            }
            b'\\' => {
                i += 1;
                if i >= bytes.len() {
                    break;
                }
                match bytes[i] {
                    b'n' => {
                        out.push(b'\n');
                        i += 1;
                    }
                    b'r' => {
                        out.push(b'\r');
                        i += 1;
                    }
                    b't' => {
                        out.push(b'\t');
                        i += 1;
                    }
                    b'b' => {
                        out.push(0x08);
                        i += 1;
                    }
                    b'f' => {
                        out.push(0x0C);
                        i += 1;
                    }
                    b'(' | b')' | b'\\' => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                    b'\r' => {
                        i += 1;
                        if bytes.get(i) == Some(&b'\n') {
                            i += 1;
                        }
                    }
                    b'\n' => {
                        i += 1;
                    }
                    b'0'..=b'7' => {
                        let mut val = (bytes[i] - b'0') as u16;
                        i += 1;
                        for _ in 0..2 {
                            if let Some(&d) = bytes.get(i) {
                                if (b'0'..=b'7').contains(&d) {
                                    val = (val << 3) | ((d - b'0') as u16);
                                    i += 1;
                                    continue;
                                }
                            }
                            break;
                        }
                        out.push((val & 0xFF) as u8);
                    }
                    other => {
                        out.push(other);
                        i += 1;
                    }
                }
            }
            _ => {
                out.push(b);
                i += 1;
            }
        }
    }
    None
}

fn parse_pdf_hex_string(bytes: &[u8], start: usize) -> Option<(Vec<u8>, usize)> {
    if bytes.get(start) != Some(&b'<') || bytes.get(start..start + 2) == Some(b"<<") {
        return None;
    }
    let mut nibbles = Vec::new();
    let mut i = start + 1;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'>' {
            if nibbles.len() % 2 == 1 {
                nibbles.push(0);
            }
            let out = nibbles
                .chunks_exact(2)
                .map(|pair| (pair[0] << 4) | pair[1])
                .collect();
            return Some((out, i + 1));
        }
        if !is_pdf_ws(b) {
            let v = hex_nibble(b)?;
            nibbles.push(v);
        }
        i += 1;
    }
    None
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn decode_pdf_text_bytes(raw: &[u8]) -> String {
    if raw.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = raw[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if let Some(rest) = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        if let Ok(s) = std::str::from_utf8(rest) {
            return s.to_string();
        }
    }
    if let Ok(s) = std::str::from_utf8(raw) {
        return s.to_string();
    }
    decode_windows_1252(raw)
}

// ============================================================
// RTF Importer (`RTFLexer` + `RTFReader` + `RTFImporter`)
// ============================================================

#[derive(Debug, Clone, PartialEq, Eq)]
enum RtfToken {
    OpenGroup,
    CloseGroup,
    ControlWord { word: String, param: Option<i64> },
    ControlSymbol(u8),
    Char(u8),
    Eof,
}

struct RtfLexer<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> RtfLexer<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn take_raw_bytes(&mut self, count: usize) -> &'a [u8] {
        let end = self.pos.saturating_add(count).min(self.bytes.len());
        let slice = &self.bytes[self.pos..end];
        self.pos = end;
        slice
    }

    fn next_token(&mut self) -> RtfToken {
        let Some(&b) = self.bytes.get(self.pos) else {
            return RtfToken::Eof;
        };
        match b {
            b'{' => {
                self.pos += 1;
                RtfToken::OpenGroup
            }
            b'}' => {
                self.pos += 1;
                RtfToken::CloseGroup
            }
            b'\\' => {
                self.pos += 1;
                let Some(&next) = self.bytes.get(self.pos) else {
                    return RtfToken::Eof;
                };
                if next.is_ascii_alphabetic() {
                    let word_start = self.pos;
                    while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_alphabetic()
                    {
                        self.pos += 1;
                    }
                    let word = String::from_utf8_lossy(&self.bytes[word_start..self.pos])
                        .to_string();
                    let param = if self.pos < self.bytes.len()
                        && (self.bytes[self.pos].is_ascii_digit()
                            || (self.bytes[self.pos] == b'-'
                                && self
                                    .bytes
                                    .get(self.pos + 1)
                                    .is_some_and(u8::is_ascii_digit)))
                    {
                        let num_start = self.pos;
                        if self.bytes[self.pos] == b'-' {
                            self.pos += 1;
                        }
                        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                            self.pos += 1;
                        }
                        std::str::from_utf8(&self.bytes[num_start..self.pos])
                            .ok()
                            .and_then(|s| s.parse::<i64>().ok())
                    } else {
                        None
                    };
                    if self.bytes.get(self.pos) == Some(&b' ') {
                        self.pos += 1;
                    }
                    RtfToken::ControlWord { word, param }
                } else {
                    self.pos += 1;
                    RtfToken::ControlSymbol(next)
                }
            }
            _ => {
                self.pos += 1;
                RtfToken::Char(b)
            }
        }
    }
}

/// Extracts embedded JSesh MdC strings from EMF picture comments inside an RTF file.
pub fn import_mdc_from_rtf_bytes(bytes: &[u8]) -> Result<String, String> {
    let trimmed = trim_leading_ascii_ws(bytes);
    if !trimmed.starts_with(b"{\\rtf") {
        return Err("Invalid RTF file: missing {\\rtf header".to_string());
    }

    let mut lexer = RtfLexer::new(trimmed);
    let mut mdc_strings = Vec::new();
    match lexer.next_token() {
        RtfToken::OpenGroup => read_rtf_group(&mut lexer, &mut mdc_strings),
        _ => return Err("Invalid RTF file: expected opening group".to_string()),
    }

    if mdc_strings.is_empty() {
        return Err("No JSesh MdC data found in RTF (missing EMF JSesh comment)".to_string());
    }

    let mut out = String::new();
    for s in mdc_strings {
        out.push_str(&s);
        if !s.ends_with('-') {
            out.push('-');
        }
        out.push_str("!\n");
    }
    Ok(out)
}

fn read_rtf_group(lexer: &mut RtfLexer<'_>, mdc_strings: &mut Vec<String>) {
    let mut is_emf_blip = false;
    let mut hex_buffer = Vec::new();
    let mut binary_buffer: Option<Vec<u8>> = None;

    loop {
        match lexer.next_token() {
            RtfToken::Eof | RtfToken::CloseGroup => break,
            RtfToken::OpenGroup => read_rtf_group(lexer, mdc_strings),
            RtfToken::ControlWord { word, param } => {
                if word == "emfblip" {
                    is_emf_blip = true;
                } else if word == "bin" {
                    if let Some(len) = param.filter(|&n| n > 0) {
                        let raw = lexer.take_raw_bytes(len as usize);
                        if is_emf_blip {
                            binary_buffer
                                .get_or_insert_with(Vec::new)
                                .extend_from_slice(raw);
                        }
                    }
                }
            }
            RtfToken::ControlSymbol(_) => {}
            RtfToken::Char(b) => {
                if is_emf_blip && b.is_ascii_hexdigit() {
                    hex_buffer.push(b);
                }
            }
        }
    }

    if is_emf_blip {
        let emf_bytes = if let Some(bin) = binary_buffer {
            bin
        } else {
            let mut decoded = Vec::with_capacity(hex_buffer.len() / 2);
            for pair in hex_buffer.chunks_exact(2) {
                if let (Some(hi), Some(lo)) = (hex_nibble(pair[0]), hex_nibble(pair[1])) {
                    decoded.push((hi << 4) | lo);
                }
            }
            decoded
        };
        if let Some(mdc) = extract_jsesh_mdc_from_emf(&emf_bytes) {
            mdc_strings.push(mdc);
        }
    }
}

fn extract_jsesh_mdc_from_emf(emf: &[u8]) -> Option<String> {
    // EMF header stores description WCHAR length at offset 60 and byte offset at 64 (little-endian).
    if emf.len() < 68 {
        return None;
    }
    let length = u32::from_le_bytes([emf[60], emf[61], emf[62], emf[63]]) as usize;
    let offset = u32::from_le_bytes([emf[64], emf[65], emf[66], emf[67]]) as usize;
    if length == 0 {
        return None;
    }
    let byte_len = length.checked_mul(2)?;
    let end = offset.checked_add(byte_len)?;
    if end > emf.len() {
        return None;
    }
    let units: Vec<u16> = emf[offset..end]
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let comment = String::from_utf16_lossy(&units);
    let rest = comment.strip_prefix("JSesh\0")?;
    let mdc = rest.split('\0').next().unwrap_or("");
    Some(mdc.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{export_model_to_pdf, export_to_pdf, PdfExportOptions};
    use crate::mdcreader::parse_mdc_structural;

    fn build_emf_with_description(description: &str) -> Vec<u8> {
        let utf16: Vec<u16> = description.encode_utf16().collect();
        let offset = 88usize;
        let mut emf = vec![0u8; offset + utf16.len() * 2];
        let total_len = emf.len() as u32;
        // EMR_HEADER record type = 1
        emf[0..4].copy_from_slice(&1u32.to_le_bytes());
        emf[4..8].copy_from_slice(&total_len.to_le_bytes());
        emf[60..64].copy_from_slice(&(utf16.len() as u32).to_le_bytes());
        emf[64..68].copy_from_slice(&(offset as u32).to_le_bytes());
        for (idx, unit) in utf16.iter().enumerate() {
            let p = offset + idx * 2;
            emf[p..p + 2].copy_from_slice(&unit.to_le_bytes());
        }
        emf
    }

    fn hex_encode(bytes: &[u8]) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(bytes.len() * 2);
        for &b in bytes {
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
        out
    }

    #[test]
    fn pdf_export_and_import_round_trip_mdc_and_headers() {
        let mdc = "++JSesh_Info 2.0 +s\n++JSesh_page_direction RIGHT_TO_LEFT +s\nA1-(G17:t)-<-N5->\n";
        let pdf = export_to_pdf(
            mdc,
            &PdfExportOptions {
                title: Some("Sample (Test)".to_string()),
                ..PdfExportOptions::default()
            },
        )
        .expect("pdf export");
        let imported = import_mdc_from_pdf_bytes(&pdf).expect("pdf import");
        assert_eq!(imported, mdc);

        let model = parse_mdc_structural("i-w-r:a").expect("parse");
        let model_pdf =
            export_model_to_pdf(&model, &PdfExportOptions::default()).expect("model pdf");
        let imported_model = import_mdc_from_pdf_bytes(&model_pdf).expect("model pdf import");
        assert_eq!(imported_model, "i-w-r:a");
    }

    #[test]
    fn pdf_import_supports_utf16be_hex_subject_and_rejects_missing_metadata() {
        let mdc = "+lḥtp+s-R4:X1*Q3";
        let pdf = export_to_pdf(mdc, &PdfExportOptions::default()).expect("pdf export");
        assert!(String::from_utf8_lossy(&pdf).contains("/Subject <FEFF"));
        let imported = import_mdc_from_pdf_bytes(&pdf).expect("utf16be pdf import");
        assert_eq!(imported, mdc);

        let plain_pdf = export_to_pdf(
            "A1-G17",
            &PdfExportOptions {
                embed_mdc: false,
                ..PdfExportOptions::default()
            },
        )
        .expect("pdf without mdc");
        let err = import_mdc_from_pdf_bytes(&plain_pdf).expect_err("should fail");
        assert!(err.contains("No JSesh MdC data found"));
    }

    #[test]
    fn rtf_import_extracts_single_and_multiple_emf_pictures_and_ignores_other_groups() {
        let emf1 = hex_encode(&build_emf_with_description("JSesh\0A1-G17\0"));
        let emf2 = hex_encode(&build_emf_with_description("JSesh\0p:t-\0"));
        let rtf = format!(
            "{{\\rtf1\\ansi{{\\pict{{\\*\\blipuid deadbeef}}\\emfblip\\picw100\\pich200\n{emf1}}}\
             {{\\pict\\pngblip 89504e47}}\
             {{\\pict\\emfblip\\picwgoal300 {emf2}}}}}"
        );
        let imported = import_mdc_from_rtf_bytes(rtf.as_bytes()).expect("rtf import");
        assert_eq!(imported, "A1-G17-!\np:t-!\n");

        let no_mdc_rtf = b"{\\rtf1\\ansi Hello world}";
        assert!(import_mdc_from_rtf_bytes(no_mdc_rtf).is_err());
    }

    #[test]
    fn file_import_detects_format_and_reads_from_disk() {
        let dir = std::env::temp_dir().join(format!("jsesh-import-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pdf_path = dir.join("sample.pdf");
        let pdf = export_to_pdf("R4:X1*Q3", &PdfExportOptions::default()).unwrap();
        std::fs::write(&pdf_path, pdf).unwrap();

        let imported = import_mdc_from_file(&pdf_path).unwrap();
        assert_eq!(imported.format, ImportedDocumentFormat::Pdf);
        assert_eq!(imported.mdc, "R4:X1*Q3");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
