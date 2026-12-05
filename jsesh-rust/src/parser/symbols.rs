//! Sign-code (Gardner / Manuel de Codage) handling for the lexer and parser.
//!
//! The codes travel through the parser layer as plain strings so that the
//! lexer/parser stay free of any document-model dependency.

/// Characters that separate a compound MdC sign token into several signs
/// (e.g. the compound `A1-A2-G17`).
pub const COMPOUND_SEPARATORS: &[char] = &['-', '*', ':', '&'];

/// Split a compound sign token into its constituent sign codes.
///
/// Example: `"A1-A2-G17"` -> `["A1", "A2", "G17"]`.
pub fn split_compound(token: &str) -> Vec<String> {
    token
        .split(COMPOUND_SEPARATORS)
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty())
        .collect()
}
