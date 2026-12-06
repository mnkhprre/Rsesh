use crate::layout_settings::{format_layout_setting, SettingValue, LAYOUT_SETTINGS};
/// MDC writer (Phase 3, Faz 2 canonical subset): model -> MDC string.
///
/// Port direction of `jsesh-js` `MdCModelWriter`. Correct Manuel de Codage
/// for the currently supported model subset (line/page breaks `!`/`!!`,
/// `?N`, `+script…+s`, `%tab`, `{l…}`/`{L…}`, `%zone`, `%haplography`,
/// `%lacuna`, sign modifiers, cartouche/cadrat/complex-ligature grouping).
/// The model and writer currently cover a subset of JSESH1 state semantics.
use crate::model::*;

/// Serialize a hieroglyphic text back to MDC.
pub fn to_mdc(text: &HieroglyphicText) -> String {
    let mut out = String::new();
    let mut wants_minus = true;
    for (index, item) in text.top_items.iter().enumerate() {
        if index > 0 && wants_minus {
            out.push('-');
        }
        let mut parts = Vec::new();
        write_top_item(&mut parts, item);
        out.push_str(&parts.join(" "));
        wants_minus = !matches!(item, TopItem::LineBreak | TopItem::PageBreak);
    }
    out
}

/// Serialize as a `.gly` document: JSesh header + MdC body.
///
/// Uses [`crate::io::write_jsesh_header`]; the body is `to_mdc`. When the model
/// carries [`ModelMetadata::header_properties`], they are emitted (best-effort
/// round-trip); otherwise a minimal default header is written.
pub fn to_mdc_document(text: &HieroglyphicText) -> String {
    let header = if text.metadata.header_properties.is_empty() {
        crate::io::write_jsesh_header(&[])
    } else {
        crate::io::write_jsesh_header(&text.metadata.header_properties)
    };
    format!("{header}{}", to_mdc(text))
}

fn write_top_item(parts: &mut Vec<String>, item: &TopItem) {
    match item {
        TopItem::Hieroglyph(h) => parts.push(hieroglyph_mdc(h)),
        TopItem::LineBreak => parts.push("!".to_string()),
        TopItem::PageBreak => parts.push("!!".to_string()),
        TopItem::Cartouche(c) => {
            let inner = to_mdc(&c.text);
            if inner.is_empty() {
                parts.push(format!("{}{}", cartouche_open(c), cartouche_close(c)));
            } else {
                parts.push(format!(
                    "{}{}{}",
                    cartouche_open(c),
                    inner,
                    cartouche_close(c)
                ));
            }
        }
        TopItem::Cadrat(c) => {
            let inner = render_cadrat(c);
            if inner.is_empty() {
                parts.push("( )".to_string());
            } else {
                parts.push(inner);
            }
        }
        TopItem::Zone(z) => {
            let inner = render_children(&z.content.items);
            let mut options = zone_mdc_options(z);
            if !z.name.is_empty() {
                options.insert(0, format!("name={}", z.name));
            }
            if options.is_empty() {
                parts.push(format!("%zone({inner})"));
            } else {
                parts.push(format!("%zone[{}]({inner})", options.join(",")));
            }
        }
        TopItem::AbsoluteTab(n) => parts.push(format!("?{n}")),
        TopItem::Tab(tab) => {
            let mut options = Vec::new();
            if tab.index > 0 {
                options.push(format!("n={}", tab.index));
            }
            if tab.alignment != LineAlignment::Start {
                options.push(format!("align={}", tab.alignment.mdc_name()));
            }
            if options.is_empty() {
                parts.push("%tab".to_string());
            } else {
                parts.push(format!("%tab[{}]", options.join(",")));
            }
        }
        TopItem::HRule => parts.push("{l0,100}".to_string()),
        TopItem::AlphabeticText(t) => parts.push(alphabetic_mdc(t)),
        TopItem::Superscript(s) => parts.push(format!("|{}", s.text)),
        TopItem::RunningAnnotation(a) => {
            let kind = a.annotation_kind.mdc_name();
            let size = if a.fill {
                "fill".to_string()
            } else {
                if a.percent > 0 {
                    a.percent.to_string()
                } else {
                    "100".to_string()
                }
            };
            parts.push(format!("%{kind}[size={size}]"));
        }
        TopItem::ComplexLigature(l) => {
            let mut out = String::new();
            if let Some(before) = &l.before_group {
                out.push_str(&render_top_item_inline(before));
                out.push_str("^^^");
            }
            out.push_str(&hieroglyph_mdc(&l.hieroglyph));
            if let Some(after) = &l.after_group {
                out.push_str("&&&");
                out.push_str(&render_top_item_inline(after));
            }
            parts.push(out);
        }
        TopItem::SubCadrat(s) => parts.push(format!("({})", render_children(&s.content))),
        TopItem::Ligature(l) => parts.push(
            l.hieroglyphs
                .iter()
                .map(hieroglyph_mdc)
                .collect::<Vec<_>>()
                .join("&"),
        ),
        TopItem::AbsoluteGroup(g) => parts.push(
            g.hieroglyphs
                .iter()
                .map(hieroglyph_mdc)
                .collect::<Vec<_>>()
                .join("**"),
        ),
        TopItem::Overwrite(o) => parts.push(format!(
            "{}##{}",
            hieroglyph_mdc(&o.first),
            hieroglyph_mdc(&o.second)
        )),
        TopItem::Insert(i) => parts.push(render_insert(i)),
        TopItem::Stack(s) => parts.push(format!(
            "%stack({},{})",
            render_children(&s.first_items),
            render_children(&s.second_items)
        )),
        TopItem::Kerning(k) => parts.push(render_kerning(k)),
        TopItem::Philology(p) => parts.push(render_philology(p)),
        TopItem::Other => {}
    }
}

fn zone_mdc_options(zone: &Zone) -> Vec<String> {
    let mut options = Vec::new();
    for definition in LAYOUT_SETTINGS {
        if let Some((_, value)) = zone
            .properties
            .layout_settings
            .iter()
            .find(|(name, _)| name == definition.name)
        {
            let value = match value {
                SettingValue::Length(length) => SettingValue::Length(length.round()),
                other => *other,
            };
            options.push(format!(
                "{}={}",
                definition.name,
                format_layout_setting(definition.name, value)
            ));
        }
    }

    for (name, value) in [
        ("scale", zone.properties.scale),
        ("width", zone.properties.width),
        ("height", zone.properties.height),
        ("tabgap", zone.properties.tab_gap),
        ("separator", zone.properties.separator),
    ] {
        if let Some(value) = value {
            options.push(format!("{name}={value}"));
        }
    }
    if zone.properties.frame {
        options.push("frame".to_string());
    }
    if zone.properties.fill {
        options.push("fill=yes".to_string());
    }
    options
}

fn hieroglyph_mdc(h: &Hieroglyph) -> String {
    let mut out = String::new();
    if h.is_grammar {
        out.push('=');
    }
    out.push_str(&h.sign_code.code);
    let scale = h.size * 100.0;
    let (x, y) = match &h.position {
        HieroglyphPosition::Absolute { x, y } => (*x, *y),
        HieroglyphPosition::Relative { dx, dy } => (*dx, *dy),
    };
    if x == 0.0 && y == 0.0 {
        if scale != 100.0 {
            out.push('\\');
            out.push_str(&format_mdc_number(scale));
        }
    }
    for m in &h.modifiers {
        out.push('\\');
        out.push_str(&m.name);
        if let Some(v) = &m.value {
            out.push_str(v);
        }
    }
    if x != 0.0 || y != 0.0 {
        out.push_str(&format!(
            "{{{{{},{},{}}}}}",
            format_mdc_number(x),
            format_mdc_number(y),
            format_mdc_number(scale)
        ));
    }
    match h.ending_code {
        ModelWordEnding::None => {}
        ModelWordEnding::WordEnd => out.push('_'),
        ModelWordEnding::SentenceEnd => out.push_str("__"),
    }
    out
}

fn format_mdc_number(value: f32) -> String {
    let rounded = value.round();
    let tolerance = value.abs().max(1.0) * f32::EPSILON * 2.0;
    if (value - rounded).abs() <= tolerance {
        format!("{rounded:.0}")
    } else {
        value.to_string()
    }
}

fn alphabetic_mdc(t: &AlphabeticText) -> String {
    match &t.script {
        Some(script) if !script.is_empty() => {
            let escaped = t.text.replace('\\', "\\\\").replace('+', "\\+");
            format!("+{}{}+s", script, escaped)
        }
        _ => t.text.clone(),
    }
}

fn cartouche_open(c: &Cartouche) -> String {
    let type_code = cartouche_type_code(c);
    if c.start_part == CartouchePart::First && c.end_part == CartouchePart::Second {
        format!("<{}-", type_code.to_ascii_uppercase())
    } else {
        format!("<{type_code}{}-", c.start_part.digit())
    }
}

fn cartouche_close(c: &Cartouche) -> String {
    if c.start_part == CartouchePart::First && c.end_part == CartouchePart::Second {
        "->".to_string()
    } else {
        format!("-{}{}>", cartouche_type_code(c), c.end_part.digit())
    }
}

fn cartouche_type_code(c: &Cartouche) -> String {
    if c.cartouche_type == CartoucheType::Cartouche {
        String::new()
    } else {
        c.cartouche_type.code().to_string()
    }
}

fn render_cadrat(c: &Cadrat) -> String {
    // Prefer h_boxes when they carry structure; fall back to children.
    let inner = if !c.h_boxes.is_empty() {
        c.h_boxes
            .iter()
            .map(|h| {
                h.elements
                    .iter()
                    .map(render_top_item_inline)
                    .collect::<Vec<_>>()
                    .join("*")
            })
            .collect::<Vec<_>>()
            .join(":")
    } else {
        render_children(&c.children)
    };
    let mut shading = String::new();
    for (bit, digit) in [(1, '1'), (2, '2'), (4, '3'), (8, '4')] {
        if c.shading & bit != 0 {
            shading.push(digit);
        }
    }
    if !shading.is_empty() {
        shading.insert(0, '#');
    }
    if inner.is_empty() {
        shading
    } else if shading.is_empty() {
        inner
    } else {
        format!("{inner}{shading}")
    }
}

fn render_top_item_inline(item: &TopItem) -> String {
    let mut parts = Vec::new();
    write_top_item(&mut parts, item);
    parts.join(" ")
}

fn render_children(children: &[TopItem]) -> String {
    let tmp = HieroglyphicText {
        top_items: children.to_vec(),
        metadata: ModelMetadata::default(),
    };
    to_mdc(&tmp)
}

fn render_insert(i: &Insert) -> String {
    let dir = i.direction.code();
    let mut opts = vec![format!("dir={dir}")];
    if i.target != 1 {
        opts.push(format!("target={}", i.target));
    }
    for (k, v) in &i.options {
        if v.is_empty() {
            opts.push(k.clone());
        } else {
            opts.push(format!("{k}={v}"));
        }
    }
    format!(
        "%insert[{}]({},{})",
        opts.join(","),
        render_children(&i.first_items),
        render_children(&i.second_items)
    )
}

fn render_kerning(k: &Kerning) -> String {
    let name = format!("%{}", k.axis.code());
    if k.options.is_empty() {
        return name;
    }
    let opts = k
        .options
        .iter()
        .map(|(key, value)| {
            if value.is_empty() {
                key.clone()
            } else {
                format!("{key}={value}")
            }
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("{name}[{opts}]")
}

fn render_philology(p: &Philology) -> String {
    let (open, close) = philology_markers(p.opening_kind, p.closing_kind);
    format!("{open}{}{}", render_children(&p.content), close)
}

fn philology_markers(
    open: ModelPhilologyKind,
    close: ModelPhilologyKind,
) -> (&'static str, &'static str) {
    // Best-effort canonical markers; preserves common cases.
    let o = match open {
        ModelPhilologyKind::ErasedSigns => "[[",
        ModelPhilologyKind::EditorSuperfluous => "[{",
        ModelPhilologyKind::PreviouslyReadable => "[\"",
        ModelPhilologyKind::ScribeAddition => "['",
        ModelPhilologyKind::EditorAddition => "[&",
        ModelPhilologyKind::MinorAddition => "[(",
        ModelPhilologyKind::Dubious => "[?",
    };
    let c = match close {
        ModelPhilologyKind::ErasedSigns => "]]",
        ModelPhilologyKind::EditorSuperfluous => "}]",
        ModelPhilologyKind::PreviouslyReadable => "\"]",
        ModelPhilologyKind::ScribeAddition => "']",
        ModelPhilologyKind::EditorAddition => "&]",
        ModelPhilologyKind::MinorAddition => ")]",
        ModelPhilologyKind::Dubious => "?]",
    };
    (o, c)
}
