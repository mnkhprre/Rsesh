/// MDC writer (Phase 3, Faz 2 canonical subset): model -> MDC string.
///
/// Port direction of `jsesh-js` `MdCModelWriter`. Correct Manuel de Codage
/// for the currently supported model subset (line/page breaks `!`/`!!`,
/// `?N`, `+script…+s`, `%tab`, `{l…}`/`{L…}`, `%zone`, `%haplography`,
/// `%lacuna`, sign modifiers, cartouche/cadrat/complex-ligature grouping).
/// Full `JSESH1` output and `.gly`-exact round-trip are a follow-up.

use crate::model::*;

/// Serialize a hieroglyphic text back to MDC.
pub fn to_mdc(text: &HieroglyphicText) -> String {
    let mut parts: Vec<String> = Vec::new();
    for item in &text.top_items {
        write_top_item(&mut parts, item);
    }
    parts.join(" ")
}

/// Serialize as a full `.gly` document: JSesh header + `+s` + body.
///
/// Uses [`crate::io::write_jsesh_header`]; the body is `to_mdc`.
pub fn to_mdc_document(text: &HieroglyphicText) -> String {
    let header = crate::io::write_jsesh_header(&[]);
    format!("{header}+s {}\n", to_mdc(text))
}

fn write_top_item(parts: &mut Vec<String>, item: &TopItem) {
    match item {
        TopItem::Hieroglyph(h) => parts.push(hieroglyph_mdc(h)),
        TopItem::LineBreak => parts.push("!".to_string()),
        TopItem::PageBreak => parts.push("!!".to_string()),
        TopItem::Cartouche(c) => {
            let inner = to_mdc(&c.text);
            parts.push(format!("{} {} {}>", cartouche_open(&c.kind), inner, cartouche_close(&c.kind)));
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
            let name = if z.name.is_empty() {
                String::new()
            } else {
                format!("name={}", z.name)
            };
            if name.is_empty() {
                parts.push(format!("%zone({inner})"));
            } else {
                parts.push(format!("%zone[{name}]({inner})"));
            }
        }
        TopItem::AbsoluteTab(n) => parts.push(format!("?{n}")),
        TopItem::Tab(_) => parts.push("%tab".to_string()),
        TopItem::HRule => parts.push("{l0,100}".to_string()),
        TopItem::AlphabeticText(t) => parts.push(alphabetic_mdc(t)),
        TopItem::RunningAnnotation(a) => parts.push(match a.annotation_kind {
            RunningAnnotationKind::Haplography => "%haplography".to_string(),
            RunningAnnotationKind::Lacuna => "%lacuna".to_string(),
            RunningAnnotationKind::Other => String::new(),
        }),
        TopItem::ComplexLigature(l) => parts.push(l.signs.join("*")),
        TopItem::SubCadrat(s) => parts.push(format!("({})", render_children(&s.content))),
        TopItem::Ligature(l) => parts.push(
            l.hieroglyphs.iter().map(|h| hieroglyph_mdc(h)).collect::<Vec<_>>().join("&"),
        ),
        TopItem::AbsoluteGroup(g) => parts.push(
            g.hieroglyphs.iter().map(|h| hieroglyph_mdc(h)).collect::<Vec<_>>().join("&&"),
        ),
        TopItem::Overwrite(o) => {
            parts.push(format!("{}##{}", hieroglyph_mdc(&o.first), hieroglyph_mdc(&o.second)))
        }
        TopItem::Insert(_) => parts.push("%insert".to_string()),
        TopItem::Stack(_) => parts.push("%stack".to_string()),
        TopItem::Kerning(k) => parts.push(
            match k.axis { ModelKerningAxis::Horizontal => "%hkern", ModelKerningAxis::Vertical => "%vkern" }
                .to_string(),
        ),
        TopItem::Philology(p) => parts.push(format!("[[{}]]", render_children(&p.content))),
        TopItem::Other => {}
    }
}

fn hieroglyph_mdc(h: &Hieroglyph) -> String {
    let mut out = String::new();
    if h.is_grammar {
        out.push('=');
    }
    out.push_str(&h.sign_code.code);
    for m in &h.modifiers {
        out.push('\\');
        out.push_str(&m.name);
        if let Some(v) = &m.value {
            out.push_str(v);
        }
    }
    out
}

fn alphabetic_mdc(t: &AlphabeticText) -> String {
    match &t.script {
        Some(script) if !script.is_empty() => format!("+{}{}+s", script, t.text),
        _ => t.text.clone(),
    }
}

fn cartouche_open(kind: &CartoucheKind) -> &'static str {
    match kind {
        CartoucheKind::Normal => "<",
        CartoucheKind::Serekh => "<s",
        CartoucheKind::Enclosure => "<g",
    }
}

fn cartouche_close(kind: &CartoucheKind) -> &'static str {
    match kind {
        CartoucheKind::Normal => "",
        CartoucheKind::Serekh => "s",
        CartoucheKind::Enclosure => "g",
    }
}

fn render_children(children: &[TopItem]) -> String {
    let tmp = HieroglyphicText {
        top_items: children.to_vec(),
        metadata: ModelMetadata::default(),
    };
    to_mdc(&tmp)
}
