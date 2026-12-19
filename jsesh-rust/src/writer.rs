/// MDC writer (Phase 3, Faz 2 canonical subset): model -> MDC string.
///
/// Port of `jsesh-js` `MdCModelWriter` (`JSESH1` dialect): line/page breaks
/// (`!`/`!!` with spacing and alignment), `?N`, `+script…+s`, `%tab`,
/// `{l…}`/`{L…}`, `%zone`, `%haplography`, `%lacuna`, sign modifiers,
/// cartouche/cadrat/complex-ligature grouping, and `$r`/`$b`/`#b`/`#e` state
/// toggles.
use crate::layout_settings::{format_layout_setting, SettingValue, LAYOUT_SETTINGS};
use crate::model::*;

/// Serialize a hieroglyphic text back to MDC (`JSESH1` dialect, editorial marks as signs).
pub fn to_mdc(text: &HieroglyphicText) -> String {
    to_mdc_with_options(text, true)
}

/// Serialize a hieroglyphic text back to MDC with explicit philology handling
/// (`editorial_marks_as_sign = true` for `JSESH1`, `false` for `TKSESH`).
pub fn to_mdc_with_options(text: &HieroglyphicText, editorial_marks_as_sign: bool) -> String {
    write_sequence(&text.top_items, editorial_marks_as_sign)
}

/// Serialize a sequence of top-level items (a part of a text) as
/// [`to_mdc_with_options`] writes a text made of them.
pub fn to_mdc_items(items: &[TopItem], editorial_marks_as_sign: bool) -> String {
    write_sequence(items, editorial_marks_as_sign)
}

/// Serialize a single top-level item back to MDC.
pub fn to_mdc_top_item(item: &TopItem) -> String {
    let mut out = String::new();
    let mut wants_minus = true;
    write_top_item(&mut out, &mut wants_minus, item, true);
    out
}

fn write_sequence(items: &[TopItem], editorial_marks_as_sign: bool) -> String {
    let mut out = String::new();
    let mut wants_minus = true;
    let mut state = TopItemState::default();
    let mut red_closer = false;
    let mut index = 0;
    while index < items.len() {
        let item = &items[index];
        // Java's model has no element for an empty text block, so it writes
        // neither the block nor a separator.
        if let TopItem::AlphabeticText(t) = item {
            if t.text.is_empty() && t.script.as_deref() != Some("+") {
                index += 1;
                continue;
            }
        }
        let new_state = match item {
            TopItem::LineBreak(_) | TopItem::PageBreak(_) | TopItem::Zone(_) => {
                TopItemState::default()
            }
            _ => item.state(),
        };
        if index > 0 && wants_minus {
            out.push('-');
        }
        wants_minus = true;
        red_closer = fix_toggles(&mut out, state, new_state, red_closer);
        // As in Java, consecutive characters of the same script and state form
        // one text block, even when the parser split them around `+s`.
        if let TopItem::AlphabeticText(first) = item {
            let mut text = first.text.clone();
            index += 1;
            // `script == "+"` is a comment (`++...`): Java keeps comments as
            // separate elements, so don't merge them into one block.
            if first.script.as_deref() != Some("+") {
                while let Some(TopItem::AlphabeticText(next)) = items.get(index) {
                    if next.script != first.script || next.state != first.state {
                        break;
                    }
                    text.push_str(&next.text);
                    index += 1;
                }
            }
            out.push_str(&alphabetic_mdc_parts(first.script.as_deref(), &text));
        } else {
            write_top_item(&mut out, &mut wants_minus, item, editorial_marks_as_sign);
            index += 1;
        }
        state = new_state;
    }
    fix_toggles(&mut out, state, TopItemState::default(), red_closer);
    out
}

fn fix_toggles(
    out: &mut String,
    state: TopItemState,
    new_state: TopItemState,
    mut red_closer: bool,
) -> bool {
    if new_state == state {
        return red_closer;
    }
    let close_gray = !new_state.is_shaded && state.is_shaded;
    let open_gray = new_state.is_shaded && !state.is_shaded;
    let close_red = !new_state.is_red && state.is_red;
    let open_red = new_state.is_red && !state.is_red;
    if close_gray && close_red {
        out.push_str(if red_closer { "$b-#e-" } else { "#e-$b-" });
    } else if close_gray {
        if state.is_red && red_closer {
            out.push_str("$b-#e-$r-");
            red_closer = true;
        } else {
            out.push_str("#e-");
        }
    } else if close_red {
        if state.is_shaded && !red_closer {
            out.push_str("#e-$b-#b-");
            red_closer = false;
        } else {
            out.push_str("$b-");
        }
    }
    if open_gray {
        out.push_str("#b-");
        red_closer = false;
    }
    if open_red {
        out.push_str("$r-");
        red_closer = true;
    }
    red_closer
}

/// Serialize as a `.gly` document: JSesh header + MdC body.
///
/// Uses the same preference, sign-ID, and embedded-sign codecs as the document
/// save path, preserving unmanaged header properties from the model.
pub fn to_mdc_document(text: &HieroglyphicText) -> String {
    let existing = &text.metadata.header_properties;
    let preferences = crate::document_preferences::document_preferences_from_map(existing);
    let embedded = crate::embedded_signs::embedded_signs_from_map(existing);
    let mut sign_ids = crate::io::SignIdManager::default();
    crate::io::sign_ids_from_map(existing, &mut sign_ids);
    if existing.iter().any(|(key, value)| {
        key == crate::io::SIGN_ID_MAX_KEY
            && value
                .trim()
                .parse::<i32>()
                .is_ok_and(|max_id| max_id >= 0)
    }) {
        sign_ids.set_policy(crate::io::SignIdPolicy::Numbered);
    }

    crate::io::prepare_gly_save(text, &preferences, &embedded, &sign_ids, true, existing).raw_text
}

fn write_top_item(
    out: &mut String,
    wants_minus: &mut bool,
    item: &TopItem,
    editorial_marks_as_sign: bool,
) {
    match item {
        TopItem::Hieroglyph(h) => out.push_str(&hieroglyph_mdc(h)),
        TopItem::LineBreak(b) => {
            out.push('!');
            if b.spacing != 100 {
                out.push_str(&format!("={}%", b.spacing));
            }
            if b.alignment != LineAlignment::Start {
                out.push_str(&format!("[align={}]", b.alignment.mdc_name()));
            }
            out.push('\n');
            *wants_minus = false;
        }
        TopItem::PageBreak(b) => {
            out.push_str("!!");
            if b.alignment != LineAlignment::Start {
                out.push_str(&format!("[align={}]", b.alignment.mdc_name()));
            }
            out.push('\n');
            *wants_minus = false;
        }
        TopItem::Cartouche(c) => {
            let inner = render_children(&c.text.top_items, editorial_marks_as_sign);
            out.push_str(&cartouche_open(c));
            out.push_str(&inner);
            out.push_str(&cartouche_close(c));
            if c.fill {
                out.push_str("[fill]");
            }
        }
        TopItem::Cadrat(c) => {
            let inner = render_cadrat(c, editorial_marks_as_sign);
            if inner.is_empty() {
                out.push_str("( )");
            } else {
                out.push_str(&inner);
            }
        }
        TopItem::Zone(z) => {
            let inner = write_sequence(&z.content.items, editorial_marks_as_sign);
            let mut options = zone_mdc_options(z);
            if !z.name.is_empty() {
                options.insert(0, format!("name={}", z.name));
            }
            if options.is_empty() {
                out.push_str(&format!("%zone({inner})"));
            } else {
                out.push_str(&format!("%zone[{}]({inner})", options.join(",")));
            }
            *wants_minus = true;
        }
        TopItem::AbsoluteTab(t) => out.push_str(&format!("?{}", t.stop_pos)),
        TopItem::Tab(tab) => {
            let mut options = Vec::new();
            if tab.index > 0 {
                options.push(format!("n={}", tab.index));
            }
            if tab.alignment != LineAlignment::Start {
                options.push(format!("align={}", tab.alignment.mdc_name()));
            }
            if options.is_empty() {
                out.push_str("%tab");
            } else {
                out.push_str(&format!("%tab[{}]", options.join(",")));
            }
        }
        TopItem::HRule(r) => out.push_str(&format!("{{{}{},{}}}", r.line_type, r.start_pos, r.end_pos)),
        TopItem::AlphabeticText(t) => out.push_str(&alphabetic_mdc(t)),
        TopItem::Superscript(s) => {
            let escaped = s.text.replace('\\', "\\\\").replace('-', "\\-");
            out.push_str(&format!("|{escaped}-"));
            *wants_minus = false;
        }
        TopItem::RunningAnnotation(a) => {
            let kind = a.annotation_kind.mdc_name();
            let size = if a.fill {
                "fill".to_string()
            } else if a.percent > 0 {
                a.percent.to_string()
            } else {
                "100".to_string()
            };
            out.push_str(&format!("%{kind}[size={size}]"));
        }
        TopItem::ComplexLigature(l) => {
            if let Some(before) = &l.before_group {
                out.push_str(&render_top_item_inline(before, editorial_marks_as_sign));
                out.push_str("^^^");
            }
            out.push_str(&hieroglyph_mdc(&l.hieroglyph));
            if let Some(after) = &l.after_group {
                out.push_str("&&&");
                out.push_str(&render_top_item_inline(after, editorial_marks_as_sign));
            }
        }
        TopItem::SubCadrat(s) => out.push_str(&format!(
            "({})",
            render_children(&s.content, editorial_marks_as_sign)
        )),
        TopItem::Ligature(l) => out.push_str(
            &l.hieroglyphs
                .iter()
                .map(hieroglyph_mdc)
                .collect::<Vec<_>>()
                .join("&"),
        ),
        TopItem::AbsoluteGroup(g) => out.push_str(
            &g.hieroglyphs
                .iter()
                .map(hieroglyph_mdc)
                .collect::<Vec<_>>()
                .join("**"),
        ),
        TopItem::Overwrite(o) => out.push_str(&format!(
            "{}##{}",
            hieroglyph_mdc(&o.first),
            hieroglyph_mdc(&o.second)
        )),
        TopItem::Insert(i) => out.push_str(&render_insert(i, editorial_marks_as_sign)),
        TopItem::Stack(s) => out.push_str(&format!(
            "%stack({},{})",
            render_children(&s.first_items, editorial_marks_as_sign),
            render_children(&s.second_items, editorial_marks_as_sign)
        )),
        TopItem::Kerning(k) => out.push_str(&render_kerning(k)),
        TopItem::Philology(p) => out.push_str(&render_philology(p, editorial_marks_as_sign)),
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
    let mut scale = h.size * 100.0;
    let (x, y) = match &h.position {
        HieroglyphPosition::Absolute { x, y } => (*x, *y),
        HieroglyphPosition::Relative { dx, dy } => (*dx, *dy),
    };
    let mut reversed = false;
    let mut angle = 0;
    let mut remaining = Vec::new();
    for modifier in &h.modifiers {
        let value = modifier.value.as_deref().and_then(|v| v.parse::<i32>().ok());
        match (modifier.name.as_str(), value) {
            ("", None) => reversed = true,
            ("", Some(value)) => scale = value as f32,
            ("r", Some(value)) => angle = (360 - value * 90).rem_euclid(360),
            ("t", Some(value)) => {
                angle = (360 - value * 90).rem_euclid(360);
                reversed = true;
            }
            ("R", Some(value)) => angle = value.rem_euclid(360),
            ("s", Some(value)) => {
                let mut scaled = 100.0;
                for _ in 0..value.max(0).min(64) {
                    scaled /= std::f64::consts::SQRT_2;
                }
                scale = scaled as i32 as f32;
            }
            _ => remaining.push(modifier),
        }
    }
    if reversed {
        out.push('\\');
    }
    if scale != 100.0 && x == 0.0 && y == 0.0 {
        out.push('\\');
        out.push_str(&format_mdc_number(scale));
    }
    if angle != 0 {
        out.push_str(&format!("\\R{angle}"));
    }
    for modifier in remaining {
        out.push('\\');
        out.push_str(&modifier.name);
        if let Some(value) = &modifier.value {
            out.push_str(value);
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
    alphabetic_mdc_parts(t.script.as_deref(), &t.text)
}

fn alphabetic_mdc_parts(script: Option<&str>, text: &str) -> String {
    match script {
        Some(script) if !script.is_empty() => {
            let escaped = text.replace('\\', "\\\\").replace('+', "\\+");
            format!("+{script}{escaped}+s")
        }
        _ => text.to_string(),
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

fn render_cadrat(c: &Cadrat, editorial_marks_as_sign: bool) -> String {
    let simplified = c.without_useless_sub_cadrats();
    let c = simplified.as_ref().unwrap_or(c);
    // Prefer h_boxes when they carry structure; fall back to children.
    let inner = if !c.h_boxes.is_empty() {
        c.h_boxes
            .iter()
            .map(|h| {
                h.elements
                    .iter()
                    .map(|el| render_top_item_inline(el, editorial_marks_as_sign))
                    .collect::<Vec<_>>()
                    .join("*")
            })
            .collect::<Vec<_>>()
            .join(":")
    } else {
        render_children(&c.children, editorial_marks_as_sign)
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

fn render_top_item_inline(item: &TopItem, editorial_marks_as_sign: bool) -> String {
    let mut out = String::new();
    let mut wants_minus = true;
    write_top_item(&mut out, &mut wants_minus, item, editorial_marks_as_sign);
    out
}

fn render_children(children: &[TopItem], editorial_marks_as_sign: bool) -> String {
    let mut out = String::new();
    let mut wants_minus = true;
    let mut index = 0;
    while index < children.len() {
        let item = &children[index];
        if let TopItem::AlphabeticText(t) = item {
            if t.text.is_empty() && t.script.as_deref() != Some("+") {
                index += 1;
                continue;
            }
        }
        if index > 0 && wants_minus {
            out.push('-');
        }
        wants_minus = true;
        if let TopItem::AlphabeticText(first) = item {
            let mut text = first.text.clone();
            index += 1;
            if first.script.as_deref() != Some("+") {
                while let Some(TopItem::AlphabeticText(next)) = children.get(index) {
                    if next.script != first.script || next.state != first.state {
                        break;
                    }
                    text.push_str(&next.text);
                    index += 1;
                }
            }
            out.push_str(&alphabetic_mdc_parts(first.script.as_deref(), &text));
        } else {
            write_top_item(&mut out, &mut wants_minus, item, editorial_marks_as_sign);
            index += 1;
        }
    }
    out
}

fn render_insert(i: &Insert, editorial_marks_as_sign: bool) -> String {
    let dir = i.direction.code();
    let mut opts = vec![format!("dir={dir}")];
    if i.target != 1 {
        opts.push(format!("target={}", i.target));
    }
    for (k, v) in &i.options {
        if k == "fit" {
            continue;
        }
        if v.is_empty() {
            opts.push(k.clone());
        } else {
            opts.push(format!("{k}={v}"));
        }
    }
    format!(
        "%insert[{}]({},{})",
        opts.join(","),
        render_children(&i.first_items, editorial_marks_as_sign),
        render_children(&i.second_items, editorial_marks_as_sign)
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

fn render_philology(p: &Philology, editorial_marks_as_sign: bool) -> String {
    let (open, close) = philology_markers(p.opening_kind, p.closing_kind);
    let inner = render_children(&p.content, editorial_marks_as_sign);
    if editorial_marks_as_sign {
        format!("({open}-{inner}-{close})")
    } else {
        format!("{open}-{inner}-{close}")
    }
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
