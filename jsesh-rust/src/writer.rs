/// MDC writer (Phase 3 minimal): model -> MDC string.

use crate::model::*;

/// Serialize a hieroglyphic text back to a basic MDC string.
///
/// This is a minimal round-trip writer for the currently supported model subset.
/// It is not a full JSesh-compatible MDC writer yet.
pub fn to_mdc(text: &HieroglyphicText) -> String {
    let mut parts: Vec<String> = Vec::new();
    for item in &text.top_items {
        match item {
            TopItem::Hieroglyph(h) => parts.push(h.sign_code.code.clone()),
            TopItem::LineBreak => parts.push("-".to_string()),
            TopItem::PageBreak => parts.push("..".to_string()),
            TopItem::Cartouche(c) => {
                let inner = to_mdc(&c.text);
                parts.push(format!("<{}>", inner));
            }
            TopItem::Cadrat(c) => {
                let inner = render_children(&c.children);
                if inner.is_empty() {
                    parts.push("( )".to_string());
                } else {
                    parts.push(format!("({})", inner));
                }
            }
            TopItem::Zone(z) => {
                let inner = render_children(&z.content.items);
                parts.push(format!("%zone[{}]({})", z.name, inner));
            }
            TopItem::AbsoluteTab(_) => parts.push("?".to_string()),
            TopItem::Tab(_) => parts.push("%tab".to_string()),
            TopItem::HRule => parts.push("%hr".to_string()),
            TopItem::AlphabeticText(t) => parts.push(t.text.clone()),
            TopItem::RunningAnnotation(_) => { /* skip */ }
            TopItem::ComplexLigature(l) => parts.push(l.signs.join("*")),
            TopItem::Other => {}
        }
    }
    parts.join(" ")
}

fn render_children(children: &[TopItem]) -> String {
    let tmp = HieroglyphicText {
        top_items: children.to_vec(),
        metadata: ModelMetadata::default(),
    };
    to_mdc(&tmp)
}
