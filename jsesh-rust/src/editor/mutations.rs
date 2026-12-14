//! Document and selection mutations for `EditorSession` (ported from `App.vue`).

use uuid::Uuid;

use crate::editor::session::{
    is_cadrat_groupable, item_mdc, resolve_scope_items, EditorSession,
};
use crate::glyphs::GlyphProvider;
use crate::layout_settings::{LayoutDirection, LayoutOrientation, SettingValue};
use crate::mdcreader::parse_mdc_structural;
use crate::model::{
    Cadrat, HBox, Hieroglyph, HieroglyphPosition, HieroglyphicText, Insert, Ligature, Modifier,
    TopItem, TopItemState, Zone,
};
use crate::render::glyph_drawer::resolve_hieroglyph_info;
use crate::render::insert::{
    enlarged_frame, fit_insertion, FitRequest, HorizontalSide, VerticalSide, ViewOutlineExtractor,
};
use crate::render::style::JSeshStyle;
use crate::render::text::InstalledTextMeasurer;
use crate::render::view::Rect;
use crate::render::{default_glyph_provider, lay_out_model};
use crate::shared_vocabulary::{InsertionDirection, WordEnding};
use crate::writer::to_mdc_with_options;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MutationOutcome {
    pub applied: bool,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FindOutcome {
    pub found: bool,
    pub item_index: Option<usize>,
    pub span: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoneParametersPayload {
    pub layout: String,
    pub dir: String,
    pub scale: i32,
    #[serde(default)]
    pub width: Option<i32>,
    #[serde(default)]
    pub height: Option<i32>,
    #[serde(default)]
    pub tab_gap: Option<i32>,
    #[serde(default)]
    pub separator: Option<i32>,
    pub frame: bool,
    pub fill: bool,
}

fn target_two_or_selection(session: &EditorSession) -> Option<(Vec<usize>, usize, usize)> {
    let (scope_path, start, end) = session.effective_scope_selection();
    if end - start >= 2 {
        return Some((scope_path, start, end));
    }
    if end == start && session.is_in_scope_gap() {
        let c = session.caret();
        if c >= 2 {
            return Some((scope_path, c - 2, c));
        }
    }
    None
}

fn visit_top_items_mut(items: &mut [TopItem], visitor: &mut impl FnMut(&mut TopItem)) {
    for item in items.iter_mut() {
        visit_top_item_mut(item, visitor);
    }
}

fn visit_top_item_mut(item: &mut TopItem, visitor: &mut impl FnMut(&mut TopItem)) {
    visitor(item);
    match item {
        TopItem::Cadrat(c) => {
            if !c.h_boxes.is_empty() {
                for hbox in &mut c.h_boxes {
                    visit_top_items_mut(&mut hbox.elements, visitor);
                }
                c.children = c
                    .h_boxes
                    .iter()
                    .flat_map(|hbox| hbox.elements.iter().cloned())
                    .collect();
            } else {
                visit_top_items_mut(&mut c.children, visitor);
            }
        }
        TopItem::Cartouche(c) => visit_top_items_mut(&mut c.text.top_items, visitor),
        TopItem::Zone(z) => visit_top_items_mut(&mut z.content.items, visitor),
        TopItem::ComplexLigature(l) => {
            if let Some(before) = &mut l.before_group {
                visit_top_item_mut(before, visitor);
            }
            if let Some(after) = &mut l.after_group {
                visit_top_item_mut(after, visitor);
            }
        }
        TopItem::SubCadrat(s) => visit_top_items_mut(&mut s.content, visitor),
        TopItem::Insert(i) => {
            visit_top_items_mut(&mut i.first_items, visitor);
            visit_top_items_mut(&mut i.second_items, visitor);
        }
        TopItem::Stack(s) => {
            visit_top_items_mut(&mut s.first_items, visitor);
            visit_top_items_mut(&mut s.second_items, visitor);
        }
        TopItem::Philology(p) => visit_top_items_mut(&mut p.content, visitor),
        _ => {}
    }
}

fn visit_hieroglyphs_mut(item: &mut TopItem, visitor: &mut impl FnMut(&mut Hieroglyph)) {
    visit_top_item_mut(item, &mut |node| match node {
        TopItem::Hieroglyph(h) => visitor(h),
        TopItem::ComplexLigature(l) => visitor(&mut l.hieroglyph),
        TopItem::Ligature(l) => {
            for h in &mut l.hieroglyphs {
                visitor(h);
            }
        }
        TopItem::AbsoluteGroup(g) => {
            for h in &mut g.hieroglyphs {
                visitor(h);
            }
        }
        TopItem::Overwrite(o) => {
            visitor(&mut o.first);
            visitor(&mut o.second);
        }
        _ => {}
    });
}

fn visit_text_hieroglyphs_mut(
    text: &mut HieroglyphicText,
    visitor: &mut impl FnMut(&mut Hieroglyph),
) {
    for item in &mut text.top_items {
        visit_hieroglyphs_mut(item, visitor);
    }
}

fn strip_sid(h: &mut Hieroglyph) -> bool {
    let before = h.modifiers.len();
    h.modifiers.retain(|m| m.name != "sid");
    h.modifiers.len() != before
}

fn set_hieroglyph_angle(h: &mut Hieroglyph, angle: i32) {
    let normalized = angle.rem_euclid(360);
    let was_transposed = h.modifiers.iter().any(|m| m.name == "t");
    let already_reversed = h
        .modifiers
        .iter()
        .any(|m| m.name.is_empty() && m.value.is_none());
    h.modifiers
        .retain(|m| !matches!(m.name.as_str(), "R" | "r" | "t"));
    if was_transposed && !already_reversed {
        h.modifiers.push(Modifier {
            name: String::new(),
            value: None,
        });
    }
    if normalized != 0 {
        h.modifiers.push(Modifier {
            name: "R".to_string(),
            value: Some(normalized.to_string()),
        });
    }
}

fn set_hieroglyph_reversed(h: &mut Hieroglyph, reversed: bool) {
    let mut updated = Vec::with_capacity(h.modifiers.len() + 1);
    for m in &h.modifiers {
        if m.name.is_empty() && m.value.is_none() {
            continue;
        }
        if m.name == "t" {
            updated.push(Modifier {
                name: "r".to_string(),
                value: m.value.clone(),
            });
            continue;
        }
        updated.push(m.clone());
    }
    if reversed {
        updated.push(Modifier {
            name: String::new(),
            value: None,
        });
    }
    h.modifiers = updated;
}

fn set_hieroglyph_scale(h: &mut Hieroglyph, percent: i32) {
    h.modifiers
        .retain(|m| !((m.name.is_empty() || m.name == "s") && m.value.is_some()));
    let (x, y) = match h.position {
        HieroglyphPosition::Absolute { x, y } => (x, y),
        HieroglyphPosition::Relative { dx, dy } => (dx, dy),
    };
    if x == 0.0 && y == 0.0 {
        h.size = 1.0;
        if percent != 100 {
            h.modifiers.push(Modifier {
                name: String::new(),
                value: Some(percent.to_string()),
            });
        }
    } else {
        h.size = percent as f32 / 100.0;
    }
}

fn replace_target_items_in_scope(
    session: &mut EditorSession,
    scope_path: &[usize],
    start: usize,
    end: usize,
    items: Vec<TopItem>,
) {
    let updated_mdc = to_mdc_with_options(
        &HieroglyphicText {
            top_items: items,
            ..Default::default()
        },
        session.philology_is_sign(),
    );
    session.select_range_in_scope(scope_path, start, end);
    session.insert_mdc(&updated_mdc);
}

fn mutate_target_items<F>(
    session: &mut EditorSession,
    status_label: &str,
    mutator: F,
) -> MutationOutcome
where
    F: FnOnce(&mut Vec<TopItem>) -> Result<(), String>,
{
    let Some((scope_path, start, end)) = session.target_slice_in_scope() else {
        return MutationOutcome {
            applied: false,
            message: "Select a sign or place the cursor after one".to_string(),
        };
    };
    let mut items = resolve_scope_items(session.text(), &scope_path)
        .map(|s| s[start..end].to_vec())
        .unwrap_or_default();
    if let Err(msg) = mutator(&mut items) {
        return MutationOutcome {
            applied: false,
            message: msg,
        };
    }
    replace_target_items_in_scope(session, &scope_path, start, end, items);
    MutationOutcome {
        applied: true,
        message: status_label.to_string(),
    }
}

/// The selected MdC with `sid` modifiers stripped (matching `selectedMdc` in `App.vue`).
pub fn selected_mdc(session: &EditorSession) -> String {
    let (scope_path, start, end) = session.effective_scope_selection();
    if end <= start {
        return String::new();
    }
    let slice = resolve_scope_items(session.text(), &scope_path)
        .map(|s| s[start..end].to_vec())
        .unwrap_or_default();
    let mut text = HieroglyphicText {
        top_items: slice,
        ..Default::default()
    };
    visit_text_hieroglyphs_mut(&mut text, &mut |h| {
        strip_sid(h);
    });
    to_mdc_with_options(&text, session.philology_is_sign())
}

/// The target range's MdC string (for Edit Group dialog).
pub fn target_group_mdc(session: &EditorSession) -> Option<String> {
    let (scope_path, start, end) = session.target_slice_in_scope()?;
    let items = resolve_scope_items(session.text(), &scope_path)?[start..end].to_vec();
    let mdc = to_mdc_with_options(
        &HieroglyphicText {
            top_items: items,
            ..Default::default()
        },
        session.philology_is_sign(),
    );
    Some(mdc.trim_end_matches('-').trim().to_string())
}

pub fn apply_shading_mask(session: &mut EditorSession, mask: u8) -> MutationOutcome {
    let label = if mask == 0 {
        "Shading cleared".to_string()
    } else {
        format!("Applied shading #{mask}")
    };
    mutate_target_items(session, &label, |items| {
        for item in items.iter_mut() {
            if mask != 0 && !matches!(item, TopItem::Cadrat(_)) && is_cadrat_groupable(item) {
                let inner = item.clone();
                let st = inner.state();
                *item = TopItem::Cadrat(Cadrat {
                    id: Uuid::new_v4(),
                    children: vec![inner.clone()],
                    size: 1.0,
                    shading: mask,
                    state: st,
                    h_boxes: vec![HBox {
                        elements: vec![inner],
                    }],
                });
            } else {
                visit_top_item_mut(item, &mut |node| {
                    if let TopItem::Cadrat(c) = node {
                        c.shading = mask;
                    }
                    if mask == 0 {
                        let mut st = node.state();
                        st.is_shaded = false;
                        node.set_state(st);
                    }
                });
            }
        }
        Ok(())
    })
}

pub fn apply_rotation_angle(session: &mut EditorSession, angle: i32) -> MutationOutcome {
    let normalized = angle.rem_euclid(360);
    mutate_target_items(session, &format!("Rotated {normalized}°"), |items| {
        let mut any = false;
        for item in items.iter_mut() {
            visit_hieroglyphs_mut(item, &mut |h| {
                set_hieroglyph_angle(h, normalized);
                any = true;
            });
        }
        if !any {
            return Err("No hieroglyph in target range".to_string());
        }
        Ok(())
    })
}

pub fn apply_reverse_sign(session: &mut EditorSession) -> MutationOutcome {
    mutate_target_items(session, "Toggled sign orientation", |items| {
        let mut first_reversed: Option<bool> = None;
        for item in items.iter_mut() {
            visit_hieroglyphs_mut(item, &mut |h| {
                if first_reversed.is_none() {
                    first_reversed = Some(resolve_hieroglyph_info(h).is_reversed);
                }
            });
        }
        let Some(current) = first_reversed else {
            return Err("No hieroglyph in target range".to_string());
        };
        let target = !current;
        for item in items.iter_mut() {
            visit_hieroglyphs_mut(item, &mut |h| set_hieroglyph_reversed(h, target));
        }
        Ok(())
    })
}

pub fn apply_sign_size(session: &mut EditorSession, percent: i32) -> MutationOutcome {
    if percent <= 0 {
        return MutationOutcome {
            applied: false,
            message: "Sign size must be positive".to_string(),
        };
    }
    mutate_target_items(session, &format!("Sign size {percent}%"), |items| {
        let mut any = false;
        for item in items.iter_mut() {
            visit_hieroglyphs_mut(item, &mut |h| {
                set_hieroglyph_scale(h, percent);
                any = true;
            });
        }
        if !any {
            return Err("No hieroglyph in target range".to_string());
        }
        Ok(())
    })
}

pub fn paint_selection_color(session: &mut EditorSession, red: bool) -> MutationOutcome {
    let label = if red {
        "Painted in red"
    } else {
        "Painted in black"
    };
    mutate_target_items(session, label, |items| {
        for item in items.iter_mut() {
            let mut st = item.state();
            st.is_red = red;
            item.set_state(st);
        }
        Ok(())
    })
}

pub fn set_word_ending(session: &mut EditorSession, ending: WordEnding) -> MutationOutcome {
    let ending_label = match ending {
        WordEnding::None => "NONE",
        WordEnding::WordEnd => "WORD_END",
        WordEnding::SentenceEnd => "SENTENCE_END",
    };
    mutate_target_items(session, &format!("Word ending: {ending_label}"), |items| {
        for item in items.iter_mut().rev() {
            let mut total = 0usize;
            visit_hieroglyphs_mut(item, &mut |_| total += 1);
            if total > 0 {
                let mut idx = 0usize;
                visit_hieroglyphs_mut(item, &mut |h| {
                    idx += 1;
                    if idx == total {
                        h.ending_code = ending;
                    }
                });
                return Ok(());
            }
        }
        Err("No hieroglyph in target range".to_string())
    })
}

pub fn toggle_grammar(session: &mut EditorSession) -> MutationOutcome {
    mutate_target_items(session, "Toggled grammar", |items| {
        let mut first_grammar: Option<bool> = None;
        for item in items.iter_mut() {
            visit_hieroglyphs_mut(item, &mut |h| {
                if first_grammar.is_none() {
                    first_grammar = Some(h.is_grammar);
                }
            });
        }
        let Some(current) = first_grammar else {
            return Err("No hieroglyph in target range".to_string());
        };
        let next = !current;
        for item in items.iter_mut() {
            visit_hieroglyphs_mut(item, &mut |h| h.is_grammar = next);
        }
        Ok(())
    })
}

pub fn toggle_sign_modifier(
    session: &mut EditorSession,
    mod_name: &str,
    label: &str,
) -> MutationOutcome {
    let mod_name = mod_name.trim();
    if !matches!(mod_name, "red" | "l" | "i") {
        return MutationOutcome {
            applied: false,
            message: format!("Unsupported sign flag: {mod_name}"),
        };
    }
    let mut enable_flag = true;
    let outcome = mutate_target_items(session, label, |items| {
        let mut first_present: Option<bool> = None;
        for item in items.iter_mut() {
            visit_hieroglyphs_mut(item, &mut |h| {
                if first_present.is_none() {
                    first_present = Some(
                        h.modifiers
                            .iter()
                            .any(|m| m.name == mod_name && m.value.is_none()),
                    );
                }
            });
        }
        let Some(current) = first_present else {
            return Err("No hieroglyph in target range".to_string());
        };
        let target = !current;
        enable_flag = target;
        for item in items.iter_mut() {
            visit_hieroglyphs_mut(item, &mut |h| {
                h.modifiers
                    .retain(|m| !(m.name == mod_name && m.value.is_none()));
                if target {
                    h.modifiers.push(Modifier {
                        name: mod_name.to_string(),
                        value: None,
                    });
                }
            });
        }
        Ok(())
    });
    if outcome.applied {
        MutationOutcome {
            applied: true,
            message: format!(
                "{}: {}",
                label,
                if enable_flag { "on" } else { "off" }
            ),
        }
    } else {
        outcome
    }
}

fn is_half_space_hbox(hbox: &HBox) -> bool {
    hbox.elements.len() == 1
        && matches!(&hbox.elements[0], TopItem::Hieroglyph(h) if h.sign_code.code == ".")
}

pub fn center_target_group(session: &mut EditorSession) -> MutationOutcome {
    let Some((scope_path, start, end)) = session.target_slice_in_scope() else {
        return MutationOutcome {
            applied: false,
            message: "Select or place cursor after a sign or group to center".to_string(),
        };
    };
    let slice = resolve_scope_items(session.text(), &scope_path)
        .map(|s| s[start..end].to_vec())
        .unwrap_or_default();
    if slice.len() == 1 {
        if let TopItem::Cadrat(c) = &slice[0] {
            if c.h_boxes.len() >= 3
                && is_half_space_hbox(&c.h_boxes[0])
                && is_half_space_hbox(&c.h_boxes[c.h_boxes.len() - 1])
            {
                let mut unwrapped = c.clone();
                unwrapped.h_boxes = unwrapped.h_boxes[1..unwrapped.h_boxes.len() - 1].to_vec();
                unwrapped.children = unwrapped
                    .h_boxes
                    .iter()
                    .flat_map(|hbox| hbox.elements.iter().cloned())
                    .collect();
                replace_target_items_in_scope(
                    session,
                    &scope_path,
                    start,
                    end,
                    vec![TopItem::Cadrat(unwrapped)],
                );
                return MutationOutcome {
                    applied: true,
                    message: "Removed vertical centering".to_string(),
                };
            }
        }
    }
    if !slice.iter().all(is_cadrat_groupable) {
        return MutationOutcome {
            applied: false,
            message: "Selected items cannot be centered vertically".to_string(),
        };
    }
    let inner = slice
        .iter()
        .map(item_mdc)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(":");
    if inner.is_empty() {
        return MutationOutcome {
            applied: false,
            message: "Nothing to center".to_string(),
        };
    }
    session.select_range_in_scope(&scope_path, start, end);
    session.insert_mdc(&format!(".:{inner}:."));
    MutationOutcome {
        applied: true,
        message: "Centered vertically".to_string(),
    }
}

fn extract_single_hieroglyph_mdc(item: &TopItem) -> Option<String> {
    match item {
        TopItem::Hieroglyph(_) => Some(item_mdc(item)),
        TopItem::Cadrat(c)
            if c.h_boxes.len() == 1
                && c.h_boxes[0].elements.len() == 1
                && matches!(c.h_boxes[0].elements[0], TopItem::Hieroglyph(_)) =>
        {
            Some(item_mdc(&c.h_boxes[0].elements[0]))
        }
        TopItem::Cadrat(c)
            if c.h_boxes.is_empty()
                && c.children.len() == 1
                && matches!(c.children[0], TopItem::Hieroglyph(_)) =>
        {
            Some(item_mdc(&c.children[0]))
        }
        _ => None,
    }
}

fn format_legacy_inner_group(items: &[TopItem]) -> Option<String> {
    if items.is_empty() || !items.iter().all(is_cadrat_groupable) {
        return None;
    }
    if items.len() == 1 {
        let single = &items[0];
        let mdc = item_mdc(single);
        if mdc.is_empty() {
            return None;
        }
        return match single {
            TopItem::Hieroglyph(_)
            | TopItem::Philology(_)
            | TopItem::SubCadrat(_)
            | TopItem::Insert(_)
            | TopItem::Stack(_)
            | TopItem::Kerning(_)
            | TopItem::Ligature(_)
            | TopItem::AbsoluteGroup(_)
            | TopItem::Overwrite(_) => Some(mdc),
            _ => Some(format!("({mdc})")),
        };
    }
    let joined = items
        .iter()
        .map(item_mdc)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if joined.is_empty() {
        None
    } else {
        Some(format!("({joined})"))
    }
}

pub fn legacy_ligature(session: &mut EditorSession, group_before: bool) -> MutationOutcome {
    let Some((scope_path, start, end)) = target_two_or_selection(session) else {
        return MutationOutcome {
            applied: false,
            message: "Select or place cursor after two items for a legacy ligature".to_string(),
        };
    };
    let slice = resolve_scope_items(session.text(), &scope_path)
        .map(|s| s[start..end].to_vec())
        .unwrap_or_default();
    let mdc = if group_before {
        let Some(anchor) = extract_single_hieroglyph_mdc(&slice[slice.len() - 1]) else {
            return MutationOutcome {
                applied: false,
                message: "The last item for ^^^ must be a single hieroglyph".to_string(),
            };
        };
        let Some(before) = format_legacy_inner_group(&slice[..slice.len() - 1]) else {
            return MutationOutcome {
                applied: false,
                message: "Preceding items cannot form a ^^^ ligature".to_string(),
            };
        };
        format!("{before}^^^{anchor}")
    } else {
        let Some(anchor) = extract_single_hieroglyph_mdc(&slice[0]) else {
            return MutationOutcome {
                applied: false,
                message: "The first item for &&& must be a single hieroglyph".to_string(),
            };
        };
        let Some(after) = format_legacy_inner_group(&slice[1..]) else {
            return MutationOutcome {
                applied: false,
                message: "Following items cannot form a &&& ligature".to_string(),
            };
        };
        format!("{anchor}&&&{after}")
    };
    session.select_range_in_scope(&scope_path, start, end);
    let change = session.insert_mdc(&mdc);
    if change.layout {
        MutationOutcome {
            applied: true,
            message: if group_before {
                "Applied group-before-sign ligature (^^^)".to_string()
            } else {
                "Applied sign-before-group ligature (&&&)".to_string()
            },
        }
    } else {
        MutationOutcome {
            applied: false,
            message: session
                .state()
                .error
                .unwrap_or_else(|| format!("Invalid legacy ligature: {mdc}")),
        }
    }
}

pub fn toggle_fill_tab_cell(session: &mut EditorSession) -> MutationOutcome {
    mutate_target_items(session, "Toggled cartouche cell fill", |items| {
        let mut any = false;
        for item in items.iter_mut() {
            match item {
                TopItem::Cartouche(cart) => {
                    cart.fill = !cart.fill;
                    any = true;
                }
                TopItem::Cadrat(cadrat) => {
                    if !cadrat.h_boxes.is_empty() {
                        if cadrat.h_boxes.len() == 1 && cadrat.h_boxes[0].elements.len() == 1 {
                            if let TopItem::Cartouche(cart) = &mut cadrat.h_boxes[0].elements[0] {
                                cart.fill = !cart.fill;
                                cadrat.children = vec![TopItem::Cartouche(cart.clone())];
                                any = true;
                            }
                        }
                    } else if cadrat.children.len() == 1 {
                        if let TopItem::Cartouche(cart) = &mut cadrat.children[0] {
                            cart.fill = !cart.fill;
                            any = true;
                        }
                    }
                }
                _ => {}
            }
        }
        if !any {
            return Err("Place the cursor after or select a cartouche".to_string());
        }
        Ok(())
    })
}

fn parse_cartouche_spec(spec: Option<&str>) -> (char, u8, u8) {
    let raw = spec.map(str::trim).unwrap_or("");
    if raw.is_empty() {
        return ('c', 1, 2);
    }
    let parts: Vec<&str> = raw.split(':').collect();
    let t = parts[0]
        .chars()
        .next()
        .map(|c| c.to_ascii_lowercase())
        .filter(|c| matches!(c, 'c' | 's' | 'h' | 'f' | 'g'))
        .unwrap_or('c');
    let start = parts
        .get(1)
        .and_then(|s| s.parse::<u8>().ok())
        .filter(|&d| d <= 3)
        .unwrap_or(1);
    let end = parts
        .get(2)
        .and_then(|s| s.parse::<u8>().ok())
        .filter(|&d| d <= 3)
        .unwrap_or(2);
    (t, start, end)
}

fn format_cartouche_tags(kind: char, start: u8, end: u8) -> (String, String) {
    if start == 1 && end == 2 {
        let open = if kind == 'c' {
            "<-".to_string()
        } else {
            format!("<{}-", kind.to_ascii_uppercase())
        };
        return (open, "->".to_string());
    }
    let t = if kind == 'c' {
        String::new()
    } else {
        kind.to_string()
    };
    (format!("<{t}{start}-"), format!("-{t}{end}>"))
}

pub fn wrap_selection_in_cartouche(
    session: &mut EditorSession,
    type_code: Option<&str>,
) -> MutationOutcome {
    let (kind, start_part, end_part) = parse_cartouche_spec(type_code);
    let (open, close) = format_cartouche_tags(kind, start_part, end_part);
    let Some((scope_path, start, end)) = session.target_slice_in_scope() else {
        session.insert_mdc(&format!("{open}A1{close}"));
        return MutationOutcome {
            applied: true,
            message: "Inserted cartouche".to_string(),
        };
    };
    let items = resolve_scope_items(session.text(), &scope_path)
        .map(|s| s[start..end].to_vec())
        .unwrap_or_default();
    let inner = to_mdc_with_options(
        &HieroglyphicText {
            top_items: items,
            ..Default::default()
        },
        session.philology_is_sign(),
    )
    .trim_end_matches('-')
    .trim()
    .to_string();
    let inner = if inner.is_empty() {
        "A1".to_string()
    } else {
        inner
    };
    session.select_range_in_scope(&scope_path, start, end);
    session.insert_mdc(&format!("{open}{inner}{close}"));
    MutationOutcome {
        applied: true,
        message: "Wrapped in enclosure".to_string(),
    }
}

pub fn wrap_selection_in_philology(session: &mut EditorSession, kind: &str) -> MutationOutcome {
    let Some((open, close)) = (match kind {
        "erased" => Some(("[[", "]]")),
        "superfluous" => Some(("[{", "}]")),
        "readable" => Some(("[\"", "\"]")),
        "scribe" => Some(("['", "']")),
        "editor" => Some(("[&", "&]")),
        "minor" => Some(("[(", ")]")),
        "dubious" => Some(("[?", "?]")),
        _ => None,
    }) else {
        return MutationOutcome {
            applied: false,
            message: format!("Unknown philology kind: {kind}"),
        };
    };
    let Some((scope_path, start, end)) = session.target_slice_in_scope() else {
        session.insert_mdc(&format!("{open}-..-{close}"));
        return MutationOutcome {
            applied: true,
            message: format!("Inserted {kind} markup"),
        };
    };
    let items = resolve_scope_items(session.text(), &scope_path)
        .map(|s| s[start..end].to_vec())
        .unwrap_or_default();
    let raw_inner = to_mdc_with_options(
        &HieroglyphicText {
            top_items: items,
            ..Default::default()
        },
        session.philology_is_sign(),
    );
    let inner = raw_inner.trim_end_matches('-').trim();
    let inner = if inner.is_empty() { ".." } else { inner };
    session.select_range_in_scope(&scope_path, start, end);
    session.insert_mdc(&format!("{open}-{inner}-{close}"));
    MutationOutcome {
        applied: true,
        message: format!("Applied philology ({open}…{close})"),
    }
}

fn push_exploded_inner_element(el: &TopItem, out: &mut Vec<TopItem>) {
    match el {
        TopItem::Ligature(l) => {
            for h in &l.hieroglyphs {
                out.push(TopItem::Hieroglyph(h.clone()));
            }
        }
        TopItem::SubCadrat(s) => out.extend(s.content.iter().cloned()),
        TopItem::Philology(p) => out.extend(p.content.iter().cloned()),
        other => out.push(other.clone()),
    }
}

pub fn explode_target_group(session: &mut EditorSession) -> MutationOutcome {
    let Some((scope_path, start, end)) = session.target_slice_in_scope() else {
        return MutationOutcome {
            applied: false,
            message: "Select or place cursor after a group to explode".to_string(),
        };
    };
    let slice = resolve_scope_items(session.text(), &scope_path)
        .map(|s| s[start..end].to_vec())
        .unwrap_or_default();
    let mut out_items: Vec<TopItem> = Vec::new();
    for raw in &slice {
        match raw {
            TopItem::Cartouche(cart) => out_items.extend(cart.text.top_items.iter().cloned()),
            TopItem::Stack(stack) => {
                out_items.extend(stack.first_items.iter().cloned());
                out_items.extend(stack.second_items.iter().cloned());
            }
            TopItem::Insert(ins) => {
                out_items.extend(ins.first_items.iter().cloned());
                out_items.extend(ins.second_items.iter().cloned());
            }
            TopItem::SubCadrat(sub) => out_items.extend(sub.content.iter().cloned()),
            TopItem::Philology(p) => out_items.extend(p.content.iter().cloned()),
            TopItem::Ligature(l) => {
                for h in &l.hieroglyphs {
                    out_items.push(TopItem::Hieroglyph(h.clone()));
                }
            }
            TopItem::Cadrat(cadrat) => {
                let single_elem = if cadrat.h_boxes.len() == 1 && cadrat.h_boxes[0].elements.len() == 1
                {
                    Some(&cadrat.h_boxes[0].elements[0])
                } else if cadrat.h_boxes.is_empty() && cadrat.children.len() == 1 {
                    Some(&cadrat.children[0])
                } else {
                    None
                };
                match single_elem {
                    Some(TopItem::Cartouche(cart)) => {
                        out_items.extend(cart.text.top_items.iter().cloned());
                    }
                    Some(TopItem::Stack(stack)) => {
                        out_items.extend(stack.first_items.iter().cloned());
                        out_items.extend(stack.second_items.iter().cloned());
                    }
                    Some(TopItem::Insert(ins)) => {
                        out_items.extend(ins.first_items.iter().cloned());
                        out_items.extend(ins.second_items.iter().cloned());
                    }
                    Some(TopItem::SubCadrat(sub)) => {
                        out_items.extend(sub.content.iter().cloned());
                    }
                    Some(TopItem::Philology(p)) => out_items.extend(p.content.iter().cloned()),
                    _ => {
                        if cadrat.h_boxes.len() > 1 {
                            for hbox in &cadrat.h_boxes {
                                if hbox.elements.len() == 1 {
                                    out_items.push(hbox.elements[0].clone());
                                } else if !hbox.elements.is_empty() {
                                    out_items.push(TopItem::Cadrat(Cadrat {
                                        id: uuid::Uuid::new_v4(),
                                        children: Vec::new(),
                                        size: 1.0,
                                        shading: 0,
                                        state: TopItemState::default(),
                                        h_boxes: vec![hbox.clone()],
                                    }));
                                }
                            }
                        } else if !cadrat.h_boxes.is_empty() {
                            for hbox in &cadrat.h_boxes {
                                for el in &hbox.elements {
                                    push_exploded_inner_element(el, &mut out_items);
                                }
                            }
                        } else {
                            for el in &cadrat.children {
                                push_exploded_inner_element(el, &mut out_items);
                            }
                        }
                    }
                }
            }
            other => out_items.push(other.clone()),
        }
    }
    if out_items.is_empty() {
        return MutationOutcome {
            applied: false,
            message: "Nothing to explode in selection".to_string(),
        };
    }
    replace_target_items_in_scope(session, &scope_path, start, end, out_items);
    MutationOutcome {
        applied: true,
        message: "Exploded group".to_string(),
    }
}

pub fn stack_target_group(session: &mut EditorSession) -> MutationOutcome {
    let Some((scope_path, start, end)) = target_two_or_selection(session) else {
        return MutationOutcome {
            applied: false,
            message: "Select or place cursor after two quadrats to stack".to_string(),
        };
    };
    let items = resolve_scope_items(session.text(), &scope_path)
        .map(|s| s[start..end].to_vec())
        .unwrap_or_default();
    let first_mdc = to_mdc_with_options(
        &HieroglyphicText {
            top_items: vec![items[0].clone()],
            ..Default::default()
        },
        session.philology_is_sign(),
    )
    .trim_end_matches('-')
    .trim()
    .to_string();
    let second_mdc = to_mdc_with_options(
        &HieroglyphicText {
            top_items: items[1..].to_vec(),
            ..Default::default()
        },
        session.philology_is_sign(),
    )
    .trim_end_matches('-')
    .trim()
    .to_string();
    session.select_range_in_scope(&scope_path, start, end);
    session.insert_mdc(&format!("%stack({first_mdc},{second_mdc})"));
    MutationOutcome {
        applied: true,
        message: "Stacked quadrats".to_string(),
    }
}

fn collect_hieroglyphs_from_item(item: &TopItem, out: &mut Vec<Hieroglyph>) {
    match item {
        TopItem::Hieroglyph(h) => out.push(h.clone()),
        TopItem::Cadrat(c) => {
            if !c.h_boxes.is_empty() {
                for hb in &c.h_boxes {
                    for el in &hb.elements {
                        collect_hieroglyphs_from_item(el, out);
                    }
                }
            } else {
                for el in &c.children {
                    collect_hieroglyphs_from_item(el, out);
                }
            }
        }
        TopItem::Ligature(l) => out.extend(l.hieroglyphs.iter().cloned()),
        TopItem::AbsoluteGroup(g) => out.extend(g.hieroglyphs.iter().cloned()),
        TopItem::Overwrite(o) => {
            out.push(o.first.clone());
            out.push(o.second.clone());
        }
        TopItem::SubCadrat(s) => {
            for it in &s.content {
                collect_hieroglyphs_from_item(it, out);
            }
        }
        TopItem::Philology(p) => {
            for it in &p.content {
                collect_hieroglyphs_from_item(it, out);
            }
        }
        TopItem::Insert(i) => {
            for it in &i.first_items {
                collect_hieroglyphs_from_item(it, out);
            }
            for it in &i.second_items {
                collect_hieroglyphs_from_item(it, out);
            }
        }
        TopItem::Stack(s) => {
            for it in &s.first_items {
                collect_hieroglyphs_from_item(it, out);
            }
            for it in &s.second_items {
                collect_hieroglyphs_from_item(it, out);
            }
        }
        TopItem::ComplexLigature(cl) => {
            if let Some(b) = &cl.before_group {
                collect_hieroglyphs_from_item(b, out);
            }
            out.push(cl.hieroglyph.clone());
            if let Some(a) = &cl.after_group {
                collect_hieroglyphs_from_item(a, out);
            }
        }
        TopItem::Cartouche(cart) => {
            for it in &cart.text.top_items {
                collect_hieroglyphs_from_item(it, out);
            }
        }
        _ => {}
    }
}

/// Extracts all individual signs from the selection (or previous items) into a flat ligature (`a&b&c`).
pub fn ligature_elements(session: &mut EditorSession) -> MutationOutcome {
    let range = target_two_or_selection(session).or_else(|| session.target_slice_in_scope());
    let Some((scope_path, start, end)) = range else {
        return MutationOutcome {
            applied: false,
            message: "Select signs or a compound quadrat to ligature".to_string(),
        };
    };
    let slice = resolve_scope_items(session.text(), &scope_path)
        .map(|s| s[start..end].to_vec())
        .unwrap_or_default();
    let mut glyphs = Vec::new();
    for item in &slice {
        collect_hieroglyphs_from_item(item, &mut glyphs);
    }
    if glyphs.len() < 2 {
        return MutationOutcome {
            applied: false,
            message: "Select at least two signs to ligature".to_string(),
        };
    }
    let is_red = slice.first().is_some_and(|it| it.state().is_red);
    let lig = TopItem::Ligature(Ligature {
        hieroglyphs: glyphs,
        state: TopItemState {
            is_red,
            is_shaded: false,
        },
    });
    replace_target_items_in_scope(session, &scope_path, start, end, vec![lig]);
    MutationOutcome {
        applied: true,
        message: "Created ligature from elements".to_string(),
    }
}

fn direction_sides(dir: InsertionDirection) -> (HorizontalSide, VerticalSide) {
    match dir {
        InsertionDirection::Start => (HorizontalSide::Left, VerticalSide::Center),
        InsertionDirection::End => (HorizontalSide::Right, VerticalSide::Center),
        InsertionDirection::Top => (HorizontalSide::Center, VerticalSide::Top),
        InsertionDirection::Bottom => (HorizontalSide::Center, VerticalSide::Bottom),
        InsertionDirection::TopStart => (HorizontalSide::Left, VerticalSide::Top),
        InsertionDirection::BottomStart => (HorizontalSide::Left, VerticalSide::Bottom),
        InsertionDirection::TopEnd => (HorizontalSide::Right, VerticalSide::Top),
        InsertionDirection::BottomEnd => (HorizontalSide::Right, VerticalSide::Bottom),
        InsertionDirection::Center => (HorizontalSide::Center, VerticalSide::Center),
    }
}

pub fn group_as_insertion(session: &mut EditorSession) -> MutationOutcome {
    group_as_insertion_with_glyphs(session, default_glyph_provider())
}

pub fn group_as_insertion_with_glyphs(
    session: &mut EditorSession,
    glyphs: &dyn GlyphProvider,
) -> MutationOutcome {
    let Some((scope_path, start, end)) = target_two_or_selection(session) else {
        return MutationOutcome {
            applied: false,
            message: "Select or place cursor after two quadrats to insert".to_string(),
        };
    };
    let slice = resolve_scope_items(session.text(), &scope_path)
        .map(|s| s[start..end].to_vec())
        .unwrap_or_default();
    if slice.len() != 2 || !slice.iter().all(is_cadrat_groupable) {
        return MutationOutcome {
            applied: false,
            message: "Insertion requires exactly two hieroglyphic groups".to_string(),
        };
    }

    let first_items = vec![slice[0].clone()];
    let second_items = vec![slice[1].clone()];
    let is_red = slice[0].state().is_red;

    let style = JSeshStyle::default();
    let measurer = InstalledTextMeasurer;
    let first_model = HieroglyphicText {
        top_items: first_items.clone(),
        ..Default::default()
    };
    let second_model = HieroglyphicText {
        top_items: second_items.clone(),
        ..Default::default()
    };

    let mut best_dir = InsertionDirection::TopEnd;
    let mut best_target: u8 = 1;
    let mut best_scale: f64 = -1.0;

    if let (Ok(l1), Ok(l2)) = (
        lay_out_model(&first_model, style.clone(), glyphs, &measurer),
        lay_out_model(&second_model, style.clone(), glyphs, &measurer),
    ) {
        if let (Some(v1), Some(v2)) = (l1.view.subviews.first(), l2.view.subviews.first()) {
            let base_scale = style.geometry.standard_sign_height / l1.drawer.get_height_of_a1().max(1e-6);
            let extractor = ViewOutlineExtractor::new(
                &l1.drawer,
                base_scale,
                crate::model::TextDirection::LeftToRight,
            );
            let s1 = extractor.outlines(v1);
            let s2 = extractor.outlines(v2);
            let b1 = Rect::new(0.0, 0.0, v1.width.max(1.0), v1.height.max(1.0));
            let b2 = Rect::new(0.0, 0.0, v2.width.max(1.0), v2.height.max(1.0));

            let candidates = [
                InsertionDirection::BottomStart,
                InsertionDirection::BottomEnd,
                InsertionDirection::TopEnd,
                InsertionDirection::TopStart,
                InsertionDirection::Bottom,
                InsertionDirection::Top,
                InsertionDirection::End,
                InsertionDirection::Start,
                InsertionDirection::Center,
            ];
            for target in [1u8, 2u8] {
                let (main_shapes, main_box, ins_shapes, ins_box) = if target == 1 {
                    (&s1, b1, &s2, b2)
                } else {
                    (&s2, b2, &s1, b1)
                };
                for dir in candidates {
                    let (h_side, v_side) = direction_sides(dir);
                    let frame = enlarged_frame(main_box, ins_box, h_side, v_side, 0.0, 0.0);
                    let placement = fit_insertion(
                        &FitRequest {
                            target: main_shapes,
                            frame,
                            inserted: ins_shapes,
                            inserted_box: ins_box,
                            horizontal: h_side,
                            vertical: v_side,
                        },
                        32,
                        1,
                    );
                    if placement.fits && placement.scale > best_scale + 1e-6 {
                        best_scale = placement.scale;
                        best_dir = dir;
                        best_target = target;
                    }
                }
            }
        }
    }

    let inserted = TopItem::Insert(Insert {
        direction: best_dir,
        target: best_target,
        options: Vec::new(),
        first_items,
        second_items,
        state: TopItemState {
            is_red,
            is_shaded: false,
        },
    });
    replace_target_items_in_scope(session, &scope_path, start, end, vec![inserted]);
    MutationOutcome {
        applied: true,
        message: format!("Inserted group (dir={})", best_dir.code()),
    }
}

pub fn edit_target_group_mdc(session: &mut EditorSession, edited_mdc: &str) -> MutationOutcome {
    let Some((scope_path, start, end)) = session.target_slice_in_scope() else {
        return MutationOutcome {
            applied: false,
            message: "Select a group or place cursor after one to edit".to_string(),
        };
    };
    if edited_mdc.trim().is_empty() {
        return MutationOutcome {
            applied: false,
            message: "Empty MdC".to_string(),
        };
    }
    if let Err(err) = parse_mdc_structural(edited_mdc) {
        return MutationOutcome {
            applied: false,
            message: format!("Invalid MdC: {err:?}"),
        };
    }
    session.select_range_in_scope(&scope_path, start, end);
    session.insert_mdc(edited_mdc);
    MutationOutcome {
        applied: true,
        message: "Updated group MdC".to_string(),
    }
}

pub fn set_current_line_mdc(session: &mut EditorSession, edited_mdc: &str) -> MutationOutcome {
    let parsed = match parse_mdc_structural(edited_mdc) {
        Ok(text) => text,
        Err(err) => {
            return MutationOutcome {
                applied: false,
                message: format!("Invalid MdC: {err:?}"),
            };
        }
    };
    session.replace_current_line(&parsed.top_items);
    MutationOutcome {
        applied: true,
        message: "Updated current line MdC".to_string(),
    }
}

fn zone_at_path<'a>(text: &'a HieroglyphicText, zone_path: &[usize]) -> Option<&'a Zone> {
    let (item_idx, scope_path) = zone_path.split_last()?;
    let items = resolve_scope_items(text, scope_path)?;
    match items.get(*item_idx)? {
        TopItem::Zone(z) => Some(z),
        _ => None,
    }
}

fn zone_at_path_mut<'a>(
    text: &'a mut HieroglyphicText,
    zone_path: &[usize],
) -> Option<&'a mut Zone> {
    let (item_idx, scope_path) = zone_path.split_last()?;
    let items = crate::editor::session::resolve_scope_items_mut(text, scope_path)?;
    match items.get_mut(*item_idx)? {
        TopItem::Zone(z) => Some(z),
        _ => None,
    }
}

pub fn current_zone_params(session: &EditorSession) -> Option<ZoneParametersPayload> {
    let zone_path = session.innermost_zone_path()?;
    let zone = zone_at_path(session.text(), &zone_path)?;
    let layout = zone
        .properties
        .layout_settings
        .iter()
        .find(|(k, _)| k == "layout")
        .and_then(|(_, v)| match v {
            SettingValue::Orientation(LayoutOrientation::Vertical) => Some("columns"),
            SettingValue::Orientation(LayoutOrientation::Horizontal) => Some("lines"),
            _ => None,
        })
        .unwrap_or("lines")
        .to_string();
    let dir = zone
        .properties
        .layout_settings
        .iter()
        .find(|(k, _)| k == "dir")
        .and_then(|(_, v)| match v {
            SettingValue::Direction(LayoutDirection::RightToLeft) => Some("rl"),
            SettingValue::Direction(LayoutDirection::LeftToRight) => Some("lr"),
            _ => None,
        })
        .unwrap_or("lr")
        .to_string();
    Some(ZoneParametersPayload {
        layout,
        dir,
        scale: zone.properties.scale.unwrap_or(100),
        width: zone.properties.width,
        height: zone.properties.height,
        tab_gap: zone.properties.tab_gap,
        separator: zone.properties.separator,
        frame: zone.properties.frame,
        fill: zone.properties.fill,
    })
}

pub fn edit_current_zone_params(
    session: &mut EditorSession,
    params: &ZoneParametersPayload,
) -> MutationOutcome {
    let Some(zone_path) = session.innermost_zone_path() else {
        return MutationOutcome {
            applied: false,
            message: "Cursor is not inside a zone".to_string(),
        };
    };
    let mut updated_text = session.text().clone();
    let Some(zone) = zone_at_path_mut(&mut updated_text, &zone_path) else {
        return MutationOutcome {
            applied: false,
            message: "Zone not found".to_string(),
        };
    };

    let orientation = if params.layout == "columns" {
        LayoutOrientation::Vertical
    } else {
        LayoutOrientation::Horizontal
    };
    let direction = if params.dir == "rl" {
        LayoutDirection::RightToLeft
    } else {
        LayoutDirection::LeftToRight
    };
    zone.orientation = match orientation {
        LayoutOrientation::Vertical => crate::model::TextOrientation::Vertical,
        LayoutOrientation::Horizontal => crate::model::TextOrientation::Horizontal,
    };
    zone.properties
        .layout_settings
        .retain(|(k, _)| k != "layout" && k != "dir");
    zone.properties
        .layout_settings
        .push(("layout".to_string(), SettingValue::Orientation(orientation)));
    zone.properties
        .layout_settings
        .push(("dir".to_string(), SettingValue::Direction(direction)));
    zone.properties.scale = if params.scale > 0 && params.scale != 100 {
        Some(params.scale)
    } else {
        None
    };
    if params.width.is_some() {
        zone.properties.width = params.width;
    }
    if params.height.is_some() {
        zone.properties.height = params.height;
    }
    if params.tab_gap.is_some() {
        zone.properties.tab_gap = params.tab_gap;
    }
    if params.separator.is_some() {
        zone.properties.separator = params.separator;
    }
    zone.properties.frame = params.frame;
    zone.properties.fill = params.fill;

    let caret_path = session.caret_path().to_vec();
    session.replace_text_with_path(updated_text, caret_path, true);
    MutationOutcome {
        applied: true,
        message: "Updated zone settings".to_string(),
    }
}

pub fn unwrap_current_zone(session: &mut EditorSession) -> MutationOutcome {
    let Some(zone_path) = session.innermost_zone_path() else {
        return MutationOutcome {
            applied: false,
            message: "Cursor is not inside a zone".to_string(),
        };
    };
    let Some((&z_idx, parent_scope)) = zone_path.split_last() else {
        return MutationOutcome {
            applied: false,
            message: "Zone not found".to_string(),
        };
    };
    let mut updated_text = session.text().clone();
    let Some(parent_items) =
        crate::editor::session::resolve_scope_items_mut(&mut updated_text, parent_scope)
    else {
        return MutationOutcome {
            applied: false,
            message: "Parent scope not found".to_string(),
        };
    };
    let Some(TopItem::Zone(zone)) = parent_items.get(z_idx).cloned() else {
        return MutationOutcome {
            applied: false,
            message: "Zone not found".to_string(),
        };
    };
    let inner_items = zone.content.items;
    let inner_len = inner_items.len();
    parent_items.splice(z_idx..=z_idx, inner_items);

    let zone_scope_len = zone_path.len() + 1;
    let old_path = session.caret_path();
    let mut new_path = parent_scope.to_vec();
    if old_path.len() > zone_scope_len {
        let k = old_path[zone_scope_len].min(inner_len);
        new_path.push(z_idx + k);
        new_path.extend_from_slice(&old_path[zone_scope_len + 1..]);
    } else {
        new_path.push(z_idx + inner_len);
    }

    session.replace_text_with_path(updated_text, new_path, true);
    MutationOutcome {
        applied: true,
        message: "Unwrapped zone".to_string(),
    }
}

pub fn select_current_zone(session: &mut EditorSession) -> MutationOutcome {
    let Some(zone_path) = session.innermost_zone_path() else {
        return MutationOutcome {
            applied: false,
            message: "Cursor is not inside a zone".to_string(),
        };
    };
    let mut zone_scope = zone_path;
    zone_scope.push(0);
    let len = resolve_scope_items(session.text(), &zone_scope)
        .map(|s| s.len())
        .unwrap_or(0);
    session.select_range_in_scope(&zone_scope, 0, len);
    MutationOutcome {
        applied: true,
        message: "Selected current zone".to_string(),
    }
}

pub fn move_to_parent_zone(session: &mut EditorSession) -> MutationOutcome {
    let Some(zone_path) = session.innermost_zone_path() else {
        return MutationOutcome {
            applied: false,
            message: "Cursor is not inside a zone".to_string(),
        };
    };
    session.move_caret_path(zone_path, false);
    MutationOutcome {
        applied: true,
        message: "Moved to parent scope".to_string(),
    }
}

pub fn number_sign_ids(session: &mut EditorSession) -> MutationOutcome {
    session
        .sign_ids_mut()
        .set_policy(crate::io::SignIdPolicy::Numbered);
    session.replace_whole_text_preserving_sign_ids();
    let mut numbered_count = 0usize;
    let mut snapshot = session.text().clone();
    visit_text_hieroglyphs_mut(&mut snapshot, &mut |h| {
        if crate::io::SignIdManager::is_numberable(h)
            && crate::io::SignIdManager::get_id(h) > 0
        {
            numbered_count += 1;
        }
    });
    MutationOutcome {
        applied: true,
        message: format!("Numbered {numbered_count} signs"),
    }
}

pub fn strip_sign_ids(session: &mut EditorSession) -> MutationOutcome {
    let mut removed = 0usize;
    let mut before = session.text().clone();
    visit_text_hieroglyphs_mut(&mut before, &mut |h| {
        if crate::io::SignIdManager::is_numberable(h)
            && crate::io::SignIdManager::get_id(h) > 0
        {
            removed += 1;
        }
    });
    session
        .sign_ids_mut()
        .set_policy(crate::io::SignIdPolicy::Strip);
    session.replace_whole_text_preserving_sign_ids();
    MutationOutcome {
        applied: true,
        message: format!("Removed sign IDs from {removed} signs"),
    }
}

pub fn find_in_document(
    session: &mut EditorSession,
    query: &str,
    last_found_index: Option<usize>,
    continue_from_last: bool,
) -> (FindOutcome, String) {
    let empty_embedded = crate::embedded_signs::EmbeddedSigns::default();
    let empty_db = crate::signs::InMemorySignDatabase::new();
    find_in_document_with_options(
        session,
        query,
        last_found_index,
        continue_from_last,
        crate::search::SearchQueryMode::Auto,
        &empty_embedded,
        &empty_db,
    )
}

pub fn find_in_document_with_options(
    session: &mut EditorSession,
    query: &str,
    last_found_index: Option<usize>,
    continue_from_last: bool,
    mode: crate::search::SearchQueryMode,
    embedded: &crate::embedded_signs::EmbeddedSigns,
    db: &dyn crate::signs::SignDatabase,
) -> (FindOutcome, String) {
    let needle = query.trim();
    if needle.is_empty() {
        return (
            FindOutcome {
                found: false,
                item_index: None,
                span: 0,
            },
            String::new(),
        );
    }
    let items_len = session.text().top_items.len();
    if items_len == 0 {
        return (
            FindOutcome {
                found: false,
                item_index: None,
                span: 0,
            },
            "Document is empty".to_string(),
        );
    }
    let matches = match crate::search::run_document_search(session.text(), embedded, db, needle, mode)
    {
        Ok(matches) => matches,
        Err(err) => {
            return (
                FindOutcome {
                    found: false,
                    item_index: None,
                    span: 0,
                },
                err,
            );
        }
    };
    if matches.is_empty() {
        return (
            FindOutcome {
                found: false,
                item_index: None,
                span: 0,
            },
            format!("Not found: \"{query}\""),
        );
    }
    let start_idx = match last_found_index {
        Some(prev) if continue_from_last => (prev + 1) % items_len,
        _ => 0,
    };
    let chosen = matches
        .iter()
        .find(|m| m.start_pos >= start_idx)
        .or_else(|| matches.first())
        .copied()
        .expect("matches verified non-empty");
    let span = chosen.span().max(1);
    let sel_end = (chosen.start_pos + span).min(items_len);
    session.move_caret(chosen.start_pos, false);
    session.move_caret(sel_end, true);
    (
        FindOutcome {
            found: true,
            item_index: Some(chosen.start_pos),
            span,
        },
        format!(
            "Found \"{query}\" at quadrat {} ({} {})",
            chosen.start_pos + 1,
            matches.len(),
            if matches.len() == 1 { "match" } else { "matches" }
        ),
    )
}

pub fn set_top_item_state(item: &mut TopItem, state: TopItemState) {
    item.set_state(state);
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GroupEditorSign {
    pub code: String,
    pub x: i32,
    pub y: i32,
    pub scale_percent: i32,
    pub angle: i32,
    pub reversed: bool,
}

pub fn parse_group_for_visual_editor(
    mdc: &str,
    glyphs: &dyn crate::glyphs::GlyphProvider,
) -> Result<Vec<GroupEditorSign>, String> {
    let text = parse_mdc_structural(mdc).map_err(|e| format!("{e:?}"))?;
    if let [TopItem::AbsoluteGroup(g)] = text.top_items.as_slice() {
        return Ok(g
            .hieroglyphs
            .iter()
            .map(|h| {
                let info = resolve_hieroglyph_info(h);
                GroupEditorSign {
                    code: info.model.sign_code.code,
                    x: info.explicit_x.round() as i32,
                    y: info.explicit_y.round() as i32,
                    scale_percent: info.scale.max(10),
                    angle: info.angle.rem_euclid(360),
                    reversed: info.is_reversed,
                }
            })
            .collect());
    }

    let style = crate::render::style::JSeshStyle::default();
    let gscale = (style.geometry.standard_sign_height / 1000.0).max(1e-6);
    let measurer = crate::render::text::InstalledTextMeasurer;
    let laid_out = crate::render::lay_out_model(&text, style, glyphs, &measurer)?;

    fn collect_leaf_signs(
        view: &crate::render::view::MDCView,
        ctm: crate::render::path::Matrix,
        gscale: f64,
        out: &mut Vec<GroupEditorSign>,
    ) {
        if let crate::render::view::ViewModel::Hieroglyph(info) = &view.model {
            let scale_pct = (((ctm[0].abs() * view.x_scale) + (ctm[3].abs() * view.y_scale))
                * 0.5
                * 100.0)
                .round()
                .max(10.0) as i32;
            out.push(GroupEditorSign {
                code: info.model.sign_code.code.clone(),
                x: (ctm[4] / gscale).round() as i32,
                y: (ctm[5] / gscale).round() as i32,
                scale_percent: scale_pct,
                angle: info.angle.rem_euclid(360),
                reversed: info.is_reversed,
            });
            return;
        }
        let inner_ctm = crate::render::path::concatenate(
            ctm,
            crate::render::path::scaling(view.x_scale, view.y_scale),
        );
        for i in 0..view.subviews.len() {
            let b = view.get_subview_bounds(i);
            let sub_ctm = crate::render::path::concatenate(
                inner_ctm,
                crate::render::path::translation(b.x, b.y),
            );
            collect_leaf_signs(&view.subviews[i], sub_ctm, gscale, out);
        }
    }

    let mut out = Vec::new();
    collect_leaf_signs(&laid_out.view, crate::render::path::IDENTITY, gscale, &mut out);
    Ok(out)
}

pub fn serialize_group_from_visual_editor(signs: &[GroupEditorSign]) -> String {
    signs
        .iter()
        .filter(|s| !s.code.trim().is_empty())
        .map(|s| {
            let mut out = s.code.trim().to_string();
            let angle = s.angle.rem_euclid(360);
            if angle != 0 {
                out.push_str(&format!("\\R{angle}"));
            }
            if s.reversed {
                out.push('\\');
            }
            let scale = s.scale_percent.clamp(10, 500);
            out.push_str(&format!("{{{{{},{},{scale}}}}}", s.x, s.y));
            out
        })
        .collect::<Vec<_>>()
        .join("**")
}

#[cfg(test)]
mod visual_group_tests {
    use super::*;

    #[test]
    fn round_trips_visual_group_signs() {
        let signs = vec![
            GroupEditorSign {
                code: "G17".to_string(),
                x: 0,
                y: 0,
                scale_percent: 100,
                angle: 0,
                reversed: false,
            },
            GroupEditorSign {
                code: "X1".to_string(),
                x: 450,
                y: 620,
                scale_percent: 75,
                angle: 90,
                reversed: true,
            },
        ];
        let mdc = serialize_group_from_visual_editor(&signs);
        assert_eq!(mdc, "G17{{0,0,100}}**X1\\R90\\{{450,620,75}}");
        let glyphs = crate::render::default_glyph_provider();
        let parsed = parse_group_for_visual_editor(&mdc, glyphs).unwrap();
        assert_eq!(parsed, signs);

        let exploded = parse_group_for_visual_editor("p:t", glyphs).unwrap();
        assert_eq!(exploded.len(), 2);
        assert_eq!(exploded[0].code, "p");
        assert_eq!(exploded[1].code, "t");
        assert!(exploded[1].y > exploded[0].y);
    }
}

#[cfg(test)]
mod ported_menu_mutations_tests {
    use super::*;

    #[test]
    fn cartouche_variants_preserve_part_codes() {
        let mut session = EditorSession::new();
        assert!(session.set_mdc("r:a", false));
        let outcome = wrap_selection_in_cartouche(&mut session, Some("s:2:1"));
        assert!(outcome.applied);
        assert_eq!(session.state().mdc, "<s2-r:a-s1>");

        let mut session_h = EditorSession::new();
        assert!(session_h.set_mdc("n", false));
        let outcome_h = wrap_selection_in_cartouche(&mut session_h, Some("h:3:0"));
        assert!(outcome_h.applied);
        assert_eq!(session_h.state().mdc, "<h3-n-h0>");

        let mut session_c = EditorSession::new();
        assert!(session_c.set_mdc("A1", false));
        let outcome_c = wrap_selection_in_cartouche(&mut session_c, Some("c:1:1"));
        assert!(outcome_c.applied);
        assert_eq!(session_c.state().mdc, "<1-A1-1>");
    }

    #[test]
    fn ligature_elements_collects_signs_across_compounds() {
        let mut session = EditorSession::new();
        assert!(session.set_mdc("p:t-A1", false));
        session.move_caret_path(vec![2], false);
        let outcome = ligature_elements(&mut session);
        assert!(outcome.applied);
        assert_eq!(session.state().mdc, "p&t&A1");
    }

    #[test]
    fn group_as_insertion_creates_insert_item_for_two_quadrats() {
        let mut session = EditorSession::new();
        assert!(session.set_mdc("D21-X1", false));
        session.move_caret_path(vec![2], false);
        let outcome = group_as_insertion(&mut session);
        assert!(outcome.applied);
        assert!(
            matches!(session.text().top_items.as_slice(), [TopItem::Insert(_)]),
            "expected TopItem::Insert, got: {}",
            session.state().mdc
        );
    }

    #[test]
    fn zone_edit_select_parent_and_unwrap_roundtrip() {
        let mut session = EditorSession::new();
        assert!(session.set_mdc("%zone[layout=lines,dir=lr](A1-B1)-G17", false));
        // Caret at 0..2 inside zone content
        session.move_caret_path(vec![0, 0, 1], false);
        let params = current_zone_params(&session).expect("caret is inside zone");
        assert_eq!(params.layout, "lines");
        assert_eq!(params.dir, "lr");

        let mut next = params;
        next.layout = "columns".to_string();
        next.dir = "rl".to_string();
        next.frame = true;
        let edit_out = edit_current_zone_params(&mut session, &next);
        assert!(edit_out.applied);
        let reread = current_zone_params(&session).unwrap();
        assert_eq!(reread.layout, "columns");
        assert_eq!(reread.dir, "rl");
        assert!(reread.frame);

        let sel_out = select_current_zone(&mut session);
        assert!(sel_out.applied);
        assert_eq!(selected_mdc(&session), "A1-B1");

        let unwrap_out = unwrap_current_zone(&mut session);
        assert!(unwrap_out.applied);
        assert_eq!(session.state().mdc, "A1-B1-G17");

        // Re-enter nested zone and move_to_parent_zone exits to outer scope
        assert!(session.set_mdc("%zone(A1)-G17", false));
        session.move_caret_path(vec![0, 0, 1], false);
        assert!(session.state().in_zone);
        let parent_out = move_to_parent_zone(&mut session);
        assert!(parent_out.applied);
        assert!(!session.state().in_zone);
        assert_eq!(session.caret_path(), &[0]);
    }
}
