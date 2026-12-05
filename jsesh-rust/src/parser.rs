use crate::model::*;

pub fn parse_mdc(mdc: &str) -> ModelResult<HieroglyphicText> {
    let tokens: Vec<&str> = mdc.split_whitespace().collect();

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
        // Check if it's a sign code (alphanumeric)
        let first_char = token.chars().next().unwrap_or('\0');
        if first_char.is_alphanumeric() || first_char == '\'' {
            // Check all characters are alphanumeric or apostrophe
            if token.chars().all(|c| c.is_alphanumeric() || c == '\'') {
                let mdc_code = ManuelDeCodage::parse(token)?;
                let hieroglyph = Hieroglyph {
                    id: uuid::Uuid::new_v4(),
                    sign_code: mdc_code,
                    sub_type: HieroglyphSubType::Regular,
                    orientation: TextOrientation::Horizontal,
                    size: 1.0,
                    in_ligature: false,
                    position: HieroglyphPosition::Absolute { x: 0.0, y: 0.0 },
                };
                text.top_items.push(TopItem::Hieroglyph(hieroglyph));
            }
        }
    }

    Ok(text)
}
