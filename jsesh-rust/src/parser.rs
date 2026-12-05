use crate::model::*;

pub fn parse_mdc(mdc: &str) -> ModelResult<HieroglyphicText> {
    // Strip JSesh header lines (++...) for basic compatibility.
    let cleaned: String = mdc
        .lines()
        .filter(|line| !line.trim_start().starts_with("++"))
        .collect::<Vec<_>>()
        .join("\n");
    let tokens: Vec<&str> = cleaned.split_whitespace().collect();

    let mut text = HieroglyphicText {
        top_items: Vec::new(),
        metadata: ModelMetadata {
            title: None,
            author: None,
            creation_date: None,
            commentary: None,
        },
    };

    for token in tokens {
        if token.is_empty() {
            continue;
        }

        // Basic structural tokens (Phase 1/2 minimal)
        if token == "-" || token == "!" {
            text.top_items.push(TopItem::LineBreak);
            continue;
        }
        if token == ".." {
            text.top_items.push(TopItem::PageBreak);
            continue;
        }

        // Split simple compound tokens like A1-A2-G17 or A1*B1:Z2
        let parts: Vec<&str> = token
            .split(|c: char| c == '-' || c == '*' || c == ':' || c == '&')
            .filter(|p| !p.is_empty())
            .collect();
        for part in parts {
            // Strip common MdC markers/modifiers while keeping sign code.
            // This is a compatibility shim (not full parser).
            let mut buf = String::new();
            let mut modifiers: Vec<Modifier> = Vec::new();
            let mut chars = part.chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    // cartouche / brackets / grouping markers
                    '<' | '>' | '[' | ']' | '(' | ')' | '{' | '}' => continue,
                    // separator-like markers
                    '-' | '!' | '.' => continue,
                    // modifiers: capture marker and optional following digits/arg
                    '\\' | '~' | '#' => {
                        let mut arg = String::new();
                        while let Some(&n) = chars.peek() {
                            if n.is_alphanumeric() || n == '+' || n == '-' { arg.push(n); chars.next(); } else { break; }
                        }
                        let name = match c {
                            '\\' => "backslash".to_string(),
                            '~' => "shading".to_string(),
                            '#' => "comment".to_string(),
                            _ => c.to_string(),
                        };
                        modifiers.push(Modifier { name, value: if arg.is_empty() { None } else { Some(arg) } });
                    }
                    // sign code chars
                    c if c.is_alphanumeric() || c == '\'' => buf.push(c),
                    _ => {}
                }
            }
            let clean = buf;
            if clean.is_empty() { continue; }
            let first_char = clean.chars().next().unwrap_or('\0');
            if first_char.is_ascii_digit() {
                // likely a number annotation, skip
                continue;
            }
            if first_char.is_alphanumeric() || first_char == '\'' {
                if clean.chars().all(|c| c.is_alphanumeric() || c == '\'') {
                    let mdc_code = match ManuelDeCodage::parse(&clean) {
                        Ok(v) => v,
                        Err(_) => continue, // be tolerant in basic mode
                    };
                    let hieroglyph = Hieroglyph {
                        id: uuid::Uuid::new_v4(),
                        sign_code: mdc_code,
                        sub_type: HieroglyphSubType::Regular,
                        orientation: TextOrientation::Horizontal,
                        size: 1.0,
                        in_ligature: false,
                        position: HieroglyphPosition::Absolute { x: 0.0, y: 0.0 },
                        modifiers,
                    };
                    text.top_items.push(TopItem::Hieroglyph(hieroglyph));
                }
            }
        }
    }

    Ok(text)
}
