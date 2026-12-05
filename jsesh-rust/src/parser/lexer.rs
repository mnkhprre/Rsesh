//! Hand-written lexer for the Manuel de Codage (MdC) token stream.
//!
//! The lexer turns a raw MdC string (possibly containing JSesh `++` header
//! lines) into a flat token stream: hieroglyph signs (with modifiers) and the
//! structural break tokens. It deliberately knows nothing about the document
//! model.

use crate::parser::symbols;

/// A sign modifier as written in the source, e.g. rotation `\R270`, shading `~`
/// or comment `#1234`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AstModifier {
    /// Modifier name (e.g. "rotation", "shading", "comment").
    pub name: String,
    /// Optional modifier argument (e.g. "R270", "1234").
    pub value: Option<String>,
}

impl AstModifier {
    pub fn new(name: impl Into<String>, value: Option<String>) -> Self {
        AstModifier {
            name: name.into(),
            value,
        }
    }
}

/// A token produced by the lexer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// A hieroglyph sign carrying the modifiers attached to its source token.
    Sign {
        code: String,
        modifiers: Vec<AstModifier>,
    },
    /// A line break (source `-` or `!`).
    LineBreak,
    /// A page break (source `..`).
    PageBreak,
}

/// Strip JSesh header lines (`++...`) from the source.
fn strip_headers(mdc: &str) -> String {
    let lines: Vec<&str> = mdc
        .lines()
        .filter(|line| !line.trim_start().starts_with("++"))
        .collect();
    lines.join("\n")
}

/// Parse a single (already compound-split) source part into a sign code plus
/// its modifiers. Returns `None` for empty or pure number-annotation parts.
fn parse_sign_part(part: &str) -> Option<(String, Vec<AstModifier>)> {
    let mut code = String::new();
    let mut modifiers = Vec::new();
    let mut chars = part.chars().peekable();
    while let Some(&c) = chars.peek() {
        chars.next(); // consume the character under the cursor
        match c {
            '\\' | '~' | '#' => {
                let mut arg = String::new();
                while let Some(&n) = chars.peek() {
                    if n.is_alphanumeric() || n == '+' || n == '-' {
                        arg.push(n);
                        chars.next();
                    } else {
                        break;
                    }
                }
                let name = match c {
                    '\\' => "backslash".to_string(),
                    '~' => "shading".to_string(),
                    '#' => "comment".to_string(),
                    _ => c.to_string(),
                };
                modifiers.push(AstModifier::new(
                    name,
                    if arg.is_empty() { None } else { Some(arg) },
                ));
            }
            // grouping / separator-like markers are ignored
            '<' | '>' | '[' | ']' | '(' | ')' | '{' | '}' | '.' | '!' => {}
            c if c.is_alphanumeric() || c == '\'' => code.push(c),
            _ => {}
        }
    }
    if code.is_empty() {
        return None;
    }
    // Number annotations (e.g. "1234") are not signs.
    if code.chars().next().unwrap().is_ascii_digit() {
        return None;
    }
    Some((code, modifiers))
}

/// Lex an MdC string into a token stream.
pub fn lex(mdc: &str) -> Vec<Token> {
    let cleaned = strip_headers(mdc);
    let mut tokens = Vec::new();
    for group in cleaned.split_whitespace() {
        if group == "-" || group == "!" {
            tokens.push(Token::LineBreak);
            continue;
        }
        if group == ".." {
            tokens.push(Token::PageBreak);
            continue;
        }
        for part in symbols::split_compound(group) {
            if let Some((code, modifiers)) = parse_sign_part(&part) {
                tokens.push(Token::Sign { code, modifiers });
            }
        }
    }
    tokens
}
