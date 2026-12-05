/// Document I/O (Phase 6 minimal): `.gly` read/write in Rust.

use crate::model::*;
use crate::mdcreader::parse_mdc;
use crate::writer::to_mdc;

/// Read a `.gly`/MDC file into a model (basic JSesh header tolerant parser).
pub fn read_gly(path: &str) -> ModelResult<HieroglyphicText> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| ModelError::ParserError(format!("read {path}: {e}")))?;
    parse_mdc(&text)
}

/// Write a model to a `.gly` file (basic MDC writer; no full JSesh header yet).
pub fn write_gly(path: &str, text: &HieroglyphicText) -> ModelResult<()> {
    let mdc = to_mdc(text);
    std::fs::write(path, mdc).map_err(|e| ModelError::ParserError(format!("write {path}: {e}")))
}
