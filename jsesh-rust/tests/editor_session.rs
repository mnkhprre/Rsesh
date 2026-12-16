use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use jsesh_rust::editor::{
    apply_reverse_sign, apply_rotation_angle, apply_shading_mask, apply_sign_shading_mask,
    apply_sign_size, caret_area,
    cartouche_fill_at_caret, center_target_group, explode_target_group, find_in_document,
    increment_line_number, item_areas_for_text, legacy_ligature, number_sign_ids,
    paint_selection_color, position_at,
    selected_mdc, set_cartouche_fill_at_caret, stack_target_group, strip_sign_ids,
    toggle_fill_tab_cell, toggle_sign_modifier, Area, ArrowDirection, ArrowKeyPolicy,
    ArrowOrientation, CartoucheFillState, EditorChange, EditorOptions, EditorSession, InputMode,
    KeyInput, TextFlow,
};
use jsesh_rust::glyphs::FileGlyphProvider;
use jsesh_rust::mdcreader::parse_mdc_structural;
use jsesh_rust::model::{DynamicTab, LineAlignment, TextDirection, TextOrientation, TopItem};
use jsesh_rust::render::glyph_drawer::EmbeddedGlyphOverlay;
use jsesh_rust::render::lay_out_model;
use jsesh_rust::render::style::JSeshStyle;
use jsesh_rust::render::text::ApproximateTextMeasurer;
use jsesh_rust::tab_line::TabLine;

fn type_keys(session: &mut EditorSession, keys: &str) {
    for ch in keys.chars() {
        session.handle_key(&KeyInput {
            key: ch.to_string(),
            ..Default::default()
        });
    }
}

fn key(k: &str) -> KeyInput {
    KeyInput {
        key: k.to_string(),
        ..Default::default()
    }
}

fn shift_key(k: &str) -> KeyInput {
    KeyInput {
        key: k.to_string(),
        shift_key: true,
        ..Default::default()
    }
}

#[test]
fn logical_arrows_move_logically_regardless_of_text_direction() {
    let configs = [
        EditorOptions::default(),
        EditorOptions {
            text_direction: Some(TextDirection::RightToLeft),
            text_orientation: None,
        },
        EditorOptions {
            text_direction: None,
            text_orientation: Some(TextOrientation::Vertical),
        },
    ];
    for options in configs {
        let mut s = EditorSession::new();
        s.set_mdc("n-p-d", false);
        s.set_options(options);
        s.move_caret(1, false);
        s.handle_key(&key("ArrowRight"));
        assert_eq!(s.state().caret, 2);
        s.handle_key(&key("ArrowLeft"));
        assert_eq!(s.state().caret, 1);
    }
}

#[test]
fn logical_arrows_swap_horizontal_when_rtl_and_change_line_or_column_in_vertical_mode() {
    let mut s = EditorSession::new();
    s.set_mdc("n-p-d", false);
    s.move_caret(1, false);
    s.arrow_policy = ArrowKeyPolicy::logical(ArrowDirection::Rtl, ArrowOrientation::Horizontal);
    s.handle_key(&key("ArrowRight"));
    assert_eq!(s.state().caret, 0);
    s.handle_key(&key("ArrowLeft"));
    assert_eq!(s.state().caret, 1);

    // Vertical mode: Up/Down move in the column, Left/Right change column.
    s.arrow_policy = ArrowKeyPolicy::logical(ArrowDirection::Ltr, ArrowOrientation::Vertical);
    s.handle_key(&key("ArrowDown"));
    assert_eq!(s.state().caret, 2);
    s.handle_key(&key("ArrowUp"));
    assert_eq!(s.state().caret, 1);
    s.handle_key(&key("ArrowRight"));
    assert_eq!(s.state().caret, 3);
    s.handle_key(&key("ArrowLeft"));
    assert_eq!(s.state().caret, 0);
}

#[test]
fn logical_arrows_change_line_with_up_and_down() {
    let mut s = EditorSession::new();
    s.set_mdc("A1-A2-!B1-B2-!C1", false);
    for policy in [
        ArrowKeyPolicy::logical(ArrowDirection::Ltr, ArrowOrientation::Horizontal),
        ArrowKeyPolicy::logical(ArrowDirection::Rtl, ArrowOrientation::Horizontal),
        ArrowKeyPolicy::visual(),
    ] {
        s.arrow_policy = policy;
        s.move_caret(1, false);
        s.handle_key(&key("ArrowDown"));
        assert_eq!(s.state().caret, 3, "{policy:?}");
        s.handle_key(&key("ArrowDown"));
        assert_eq!(s.state().caret, 6, "{policy:?}");
        s.handle_key(&key("ArrowDown"));
        assert_eq!(s.state().caret, 7, "{policy:?}");
        s.handle_key(&key("ArrowUp"));
        assert_eq!(s.state().caret, 3, "{policy:?}");
        s.handle_key(&key("ArrowUp"));
        assert_eq!(s.state().caret, 0, "{policy:?}");
        s.handle_key(&key("ArrowUp"));
        assert_eq!(s.state().caret, 0, "{policy:?}");
    }
}

#[test]
fn vertical_arrows_follow_the_lines_of_a_zone_and_leave_it() {
    let mut s = EditorSession::new();
    s.set_mdc("A1-%zone(B1!B2!B3)-A2!C1", false);
    s.move_caret_path(vec![1, 0, 3], false);
    s.handle_key(&key("ArrowDown"));
    assert_eq!(s.state().caret_path, vec![1, 0, 4]);
    s.handle_key(&key("ArrowUp"));
    assert_eq!(s.state().caret_path, vec![1, 0, 2]);
    s.handle_key(&key("ArrowUp"));
    assert_eq!(s.state().caret_path, vec![1, 0, 0]);

    // Last line of the zone: down continues in the text around it.
    s.set_mdc("A1-%zone(B1!B2)-A2!C1", false);
    s.move_caret_path(vec![1, 0, 3], false);
    s.handle_key(&key("ArrowDown"));
    assert_eq!(s.state().caret_path, vec![4]);
    // First line of the zone, on the first line of the text: up goes before it.
    s.set_mdc("A1-%zone(B1!B2)-A2!C1", false);
    s.move_caret_path(vec![1, 0, 1], false);
    s.handle_key(&key("ArrowUp"));
    assert_eq!(s.state().caret_path, vec![0]);
}

#[test]
fn shift_down_extends_the_selection_to_the_next_line() {
    let mut s = EditorSession::new();
    s.set_mdc("A1-A2-!B1", false);
    s.move_caret(1, false);
    s.handle_key(&shift_key("ArrowDown"));
    assert_eq!(s.state().caret_path, vec![3]);
    assert_eq!(s.state().selection, 2);
    assert_eq!(s.state().selection_start, 1);
    assert_eq!(s.state().selection_end, 3);

    // Shift+Up goes back to the marked position, then deselects.
    s.handle_key(&shift_key("ArrowUp"));
    assert_eq!(s.state().caret_path, vec![0]);
    assert_eq!(s.state().selection, 1);
}

#[test]
fn visual_arrows_follow_rtl_and_vertical_text() {
    let mut s = EditorSession::new();
    s.arrow_policy = ArrowKeyPolicy::visual();
    s.set_options(EditorOptions {
        text_direction: Some(TextDirection::RightToLeft),
        text_orientation: None,
    });
    s.set_mdc("a-b-c", false);
    s.handle_key(&key("Home"));
    s.handle_key(&key("ArrowLeft"));
    assert_eq!(s.state().caret, 1);

    let mut v = EditorSession::new();
    v.set_mdc("a-b-c", false);
    v.arrow_policy = ArrowKeyPolicy::visual();
    v.set_options(EditorOptions {
        text_direction: None,
        text_orientation: Some(TextOrientation::Vertical),
    });
    v.move_caret(1, false);
    v.handle_key(&key("ArrowDown"));
    assert_eq!(v.state().caret, 2);
    v.handle_key(&key("ArrowRight"));
    assert_eq!(v.state().caret, 3);
}

fn session_with_lists() -> EditorSession {
    let mut lists: HashMap<&'static str, Vec<&'static str>> = HashMap::new();
    lists.insert("i", vec!["i", "A1", "M17"]);
    lists.insert("t", vec!["t", "X1"]);

    let mut s = EditorSession::new();
    s.set_possibilities(Arc::new(move |code| {
        lists
            .get(code)
            .map(|v| v.iter().map(|s| (*s).to_string()).collect())
            .unwrap_or_else(|| vec![code.to_string()])
    }));
    s
}

#[test]
fn possibility_lists_cycle_and_preserve_grouping() {
    let mut s = session_with_lists();
    type_keys(&mut s, "i ");
    assert_eq!(s.state().mdc, "i");
    type_keys(&mut s, " ");
    assert_eq!(s.state().mdc, "A1");
    type_keys(&mut s, " ");
    assert_eq!(s.state().mdc, "M17");
    type_keys(&mut s, " ");
    assert_eq!(s.state().mdc, "i");
    assert_eq!(s.state().length, 1);

    let mut s2 = session_with_lists();
    type_keys(&mut s2, "p-n:");
    type_keys(&mut s2, "t  ");
    assert_eq!(s2.state().mdc, "p-n:X1");
    type_keys(&mut s2, " ");
    assert_eq!(s2.state().mdc, "p-n:t");
}

#[test]
fn possibility_cycle_undoes_in_one_step_and_replaces_selection_once() {
    let mut s = session_with_lists();
    type_keys(&mut s, "n-i  ");
    assert_eq!(s.state().mdc, "n-A1");
    s.undo();
    assert_eq!(s.state().mdc, "n");

    let mut s2 = session_with_lists();
    s2.set_mdc("n-p-d", false);
    s2.move_caret(2, false);
    s2.move_caret(1, true);
    type_keys(&mut s2, "i  ");
    assert_eq!(s2.state().mdc, "n-A1-d");
}

#[test]
fn possibility_cycling_stops_after_other_actions_or_insert_sign() {
    let mut s = session_with_lists();
    type_keys(&mut s, "i ");
    s.handle_key(&key("ArrowLeft"));
    s.handle_key(&key("ArrowRight"));
    type_keys(&mut s, " ");
    assert_eq!(s.state().mdc, "i");
    type_keys(&mut s, "i-");
    type_keys(&mut s, "n ");
    assert_eq!(s.state().mdc, "i-i-n");

    let mut s2 = session_with_lists();
    s2.insert_sign("i");
    type_keys(&mut s2, " ");
    assert_eq!(s2.state().mdc, "i");
    type_keys(&mut s2, "i-");
    type_keys(&mut s2, " ");
    assert_eq!(s2.state().mdc, "i-i");
    type_keys(&mut s2, "i:");
    type_keys(&mut s2, "t ");
    assert_eq!(s2.state().mdc, "i-i-i:t");
}

#[test]
fn typing_separators_ligatures_breaks_and_errors() {
    let mut s = EditorSession::new();
    type_keys(&mut s, "nfr-A1 ");
    assert_eq!(s.state().mdc, "nfr-A1");
    assert_eq!(s.state().length, 2);
    assert_eq!(s.state().caret, 2);

    let mut s2 = EditorSession::new();
    type_keys(&mut s2, "p:t ");
    assert_eq!(s2.state().mdc, "p:t");
    assert_eq!(s2.state().length, 1);

    let mut s3 = EditorSession::new();
    type_keys(&mut s3, "a&b !");
    assert_eq!(s3.state().mdc.trim(), "a&b-!");

    let mut s4 = EditorSession::new();
    type_keys(&mut s4, "nf");
    assert_eq!(s4.state().code, "nf");
    s4.handle_key(&key("Backspace"));
    assert_eq!(s4.state().code, "n");
    s4.handle_key(&key("Escape"));
    assert_eq!(s4.state().code, "");

    let mut s5 = EditorSession::new();
    type_keys(&mut s5, "nfr ");
    s5.type_character("(");
    s5.handle_key(&key(" "));
    assert!(s5
        .state()
        .error
        .as_deref()
        .unwrap_or_default()
        .contains("Can't read"));
    assert_eq!(s5.state().mdc, "nfr");

    let mut s6 = EditorSession::new();
    type_keys(&mut s6, "p:");
    s6.insert_sign("t");
    assert_eq!(s6.state().mdc, "p:t");
}

#[test]
fn editing_undo_redo_selection_grouping_and_shortcuts() {
    let mut s = EditorSession::new();
    s.set_mdc("nfr-A1", false);
    s.handle_key(&key("Backspace"));
    assert_eq!(s.state().mdc, "nfr");
    assert!(s.state().can_undo);
    s.undo();
    assert_eq!(s.state().mdc, "nfr-A1");
    assert!(s.state().can_redo);
    s.redo();
    assert_eq!(s.state().mdc, "nfr");

    let mut s2 = EditorSession::new();
    s2.set_mdc("a-b-c", false);
    s2.handle_key(&key("Home"));
    s2.handle_key(&shift_key("ArrowRight"));
    s2.handle_key(&shift_key("ArrowRight"));
    let st = s2.state();
    assert_eq!(st.caret, 2);
    assert_eq!(st.selection, 2);
    assert_eq!(st.selection_start, 0);
    assert_eq!(st.selection_end, 2);
    s2.handle_key(&key("Delete"));
    assert_eq!(s2.state().mdc, "c");

    let mut s3 = EditorSession::new();
    s3.set_mdc("p-t", false);
    s3.group(":");
    assert_eq!(s3.state().mdc, "p:t");
    s3.cartouche();
    assert!(s3.state().mdc.contains('<'));
    s3.undo();
    s3.toggle_red();
    assert!(s3.state().mdc.contains("$r"));

    let mut s4 = EditorSession::new();
    assert!(!s4
        .handle_key(&KeyInput {
            key: "c".to_string(),
            meta_key: true,
            ..Default::default()
        })
        .0);
    assert!(!s4.handle_key(&key("F5")).0);
}

#[test]
fn change_flags_distinguish_layout_and_navigation() {
    let mut s = EditorSession::new();
    let ch1 = s.set_text(parse_mdc_structural("a-b").unwrap(), false);
    assert_eq!(ch1, EditorChange { layout: true });
    let (handled, ch2) = s.handle_key(&key("ArrowLeft"));
    assert!(handled);
    assert_eq!(ch2, Some(EditorChange { layout: false }));
    let ch3 = s.type_character("n");
    assert_eq!(ch3, EditorChange { layout: false });
}

#[test]
fn geometry_position_at_caret_area_and_alphabetic_item_areas() {
    let areas = vec![
        Area {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 20.0,
        },
        Area {
            x: 10.0,
            y: 0.0,
            width: 10.0,
            height: 20.0,
        },
    ];
    let flow = TextFlow {
        vertical: false,
        right_to_left: false,
    };
    assert_eq!(position_at(&areas, 1.0, 5.0, flow), 0);
    assert_eq!(position_at(&areas, 8.0, 5.0, flow), 1);
    assert_eq!(position_at(&areas, 100.0, 5.0, flow), 2);
    assert_eq!(position_at(&[], 3.0, 3.0, flow), 0);

    assert_eq!(
        position_at(
            &areas,
            1.0,
            5.0,
            TextFlow {
                vertical: false,
                right_to_left: true
            }
        ),
        1
    );

    let c1 = caret_area(&areas, 1, flow, 20.0, 6.0);
    assert_eq!(c1.x, 8.0);
    assert_eq!(c1.y, 0.0);
    let c2 = caret_area(&areas, 2, flow, 20.0, 6.0);
    assert_eq!(c2.x, 20.0);
    let c_empty = caret_area(&[], 0, flow, 20.0, 6.0);
    assert_eq!(c_empty.x, 6.0);
    assert_eq!(c_empty.y, 6.0);
    assert_eq!(c_empty.height, 20.0);

    // Multi-character alphabetic run maps 1-to-1 with text.top_items
    let text = parse_mdc_structural("A1-+lhello+s-B1").unwrap();
    let glyphs_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/glyphs-data");
    let provider = FileGlyphProvider::new(glyphs_dir.to_str().unwrap()).unwrap();
    let overlay = EmbeddedGlyphOverlay::new(&provider, None);
    let laid_out = lay_out_model(
        &text,
        JSeshStyle::default(),
        &overlay,
        &ApproximateTextMeasurer,
    )
    .unwrap();
    let mapped = item_areas_for_text(&text, &laid_out, 40.0);
    assert_eq!(mapped.len(), text.top_items.len());
}

#[test]
fn dynamic_tabs_and_tab_line_helpers() {
    let mut s = EditorSession::new();
    s.set_mdc("A1-B1", false);
    s.move_caret(1, false);
    s.insert_tab();
    assert_eq!(s.state().mdc, "A1-%tab-B1");
    assert_eq!(s.state().caret, 2);
    s.undo();
    assert_eq!(s.state().mdc, "A1-B1");

    let mut s2 = EditorSession::new();
    s2.set_mdc("A1-%tab-B1", false);
    s2.move_caret(2, false);
    assert!(s2.move_tab_to_next_stop());
    assert_eq!(s2.state().mdc, "A1-%tab[n=2]-B1");
    assert_eq!(s2.state().caret, 2);
    s2.undo();
    assert_eq!(s2.state().mdc, "A1-%tab-B1");

    let mut after = EditorSession::new();
    after.set_mdc("A1-%tab-B1", false);
    after.move_caret(1, false);
    assert!(after.move_tab_to_next_stop());
    assert_eq!(after.state().mdc, "A1-%tab[n=2]-B1");

    let mut selected = EditorSession::new();
    selected.set_mdc("%tab-A1-%tab-B1", false);
    selected.move_caret(4, false);
    for _ in 0..4 {
        selected.handle_key(&shift_key("ArrowLeft"));
    }
    assert!(selected.move_tab_to_next_stop());
    assert_eq!(selected.state().mdc, "%tab[n=2]-A1-%tab-B1");

    let mut multi_line = EditorSession::new();
    multi_line.set_mdc("%tab-A1-!%tab-B1", false);
    multi_line.move_caret(1, false);
    assert!(multi_line.move_tab_to_next_stop());
    assert_eq!(multi_line.state().mdc, "%tab[n=2]-A1-!\n%tab-B1");

    let mut no_tab = EditorSession::new();
    no_tab.set_mdc("A1-B1-%tab", false);
    no_tab.move_caret(1, false);
    assert!(!no_tab.move_tab_to_next_stop());
    assert!(!no_tab.state().can_undo);

    let mut first = EditorSession::new();
    first.set_mdc("%tab-A1", false);
    first.move_caret(1, false);
    assert!(!first.move_tab_to_previous_stop());
    assert!(!first.state().can_undo);

    let mut aligned = EditorSession::new();
    aligned.set_mdc("A1-%tab-B1", false);
    aligned.move_caret(2, false);
    assert!(aligned.set_tab_alignment(LineAlignment::End));
    assert_eq!(aligned.state().mdc, "A1-%tab[align=end]-B1");
    assert!(!aligned.set_tab_alignment(LineAlignment::End));
    assert!(aligned.set_tab_alignment(LineAlignment::Start));
    assert_eq!(aligned.state().mdc, "A1-%tab-B1");

    let mut line_aligned = EditorSession::new();
    line_aligned.set_mdc("A1-!B1", false);
    line_aligned.move_caret(1, false);
    assert!(line_aligned.set_line_alignment(LineAlignment::Justify));
    let parsed = parse_mdc_structural(&line_aligned.state().mdc).unwrap();
    assert!(matches!(
        parsed.top_items.get(1),
        Some(TopItem::LineBreak(b)) if b.alignment == LineAlignment::Justify
    ));
    assert!(!line_aligned.set_line_alignment(LineAlignment::Justify));
    assert!(line_aligned.set_line_alignment(LineAlignment::Start));
    let parsed = parse_mdc_structural(&line_aligned.state().mdc).unwrap();
    assert!(matches!(
        parsed.top_items.get(1),
        Some(TopItem::LineBreak(b)) if b.alignment == LineAlignment::Start
    ));

    let mut final_line = EditorSession::new();
    final_line.set_mdc("A1-B1", false);
    assert!(final_line.set_line_alignment(LineAlignment::Justify));
    let parsed = parse_mdc_structural(&final_line.state().mdc).unwrap();
    assert!(matches!(
        parsed.top_items.last(),
        Some(TopItem::LineBreak(b)) if b.alignment == LineAlignment::Justify
    ));

    // Direct TabLine helper check
    let parsed = parse_mdc_structural("A1-%tab-B1-%tab-C1").unwrap();
    let stops = TabLine::stop_indexes(&parsed.top_items);
    assert_eq!(stops, vec![0, 1, 0, 2, 0]);
    let moved = TabLine::move_tab(&parsed.top_items, 1, 1).unwrap();
    match &moved[1] {
        TopItem::Tab(DynamicTab { index, .. }) => assert_eq!(*index, 2),
        other => panic!("expected tab, got {:?}", other),
    }
}

#[test]
fn document_mutations_handle_unwrapped_signs_scaling_ids_and_find() {
    let mut s = EditorSession::new();
    s.set_mdc("A1\\sid123-B1", false);
    s.handle_key(&key("Home"));
    s.handle_key(&shift_key("ArrowRight"));
    assert_eq!(selected_mdc(&s), "A1");

    // Shading mask on unwrapped single sign
    let mut shade = EditorSession::new();
    shade.set_mdc("A1", false);
    let out = apply_shading_mask(&mut shade, 0b1111);
    assert!(out.applied);
    assert!(shade.state().mdc.contains("#1234"));
    let clear = apply_shading_mask(&mut shade, 0);
    assert!(clear.applied);
    assert_eq!(shade.state().mdc, "A1");

    // Rotation + reverse interaction
    let mut rot = EditorSession::new();
    rot.set_mdc("G1", false);
    assert!(apply_rotation_angle(&mut rot, 90).applied);
    assert!(rot.state().mdc.contains("\\R90"));
    assert!(apply_reverse_sign(&mut rot).applied);
    assert!(rot.state().mdc.contains("\\R90"));
    assert!(rot.state().mdc.contains('\\'));

    // Sign size without double \50
    let mut sz = EditorSession::new();
    sz.set_mdc("A1", false);
    assert!(apply_sign_size(&mut sz, 50).applied);
    assert_eq!(sz.state().mdc, "A1\\50");

    // Stack & explode
    let mut grp = EditorSession::new();
    grp.set_mdc("p-t", false);
    grp.handle_key(&key("Home"));
    grp.handle_key(&shift_key("ArrowRight"));
    grp.handle_key(&shift_key("ArrowRight"));
    assert!(stack_target_group(&mut grp).applied);
    assert_eq!(grp.state().mdc, "%stack(p,t)");
    assert!(explode_target_group(&mut grp).applied);
    assert_eq!(grp.state().mdc, "p-t");

    // Explode absolute group, complex ligature, and overwrite (GroupExploder parity)
    let mut abs_grp = EditorSession::new();
    abs_grp.set_mdc("A1{{10,20,50}}**B1{{30,40,80}}", false);
    assert!(explode_target_group(&mut abs_grp).applied);
    assert_eq!(abs_grp.state().mdc, "A1-B1");

    let mut complex_lig = EditorSession::new();
    complex_lig.set_mdc("p^^^t&&&n", false);
    assert!(explode_target_group(&mut complex_lig).applied);
    assert_eq!(complex_lig.state().mdc, "p-t-n");

    let mut overwrite = EditorSession::new();
    overwrite.set_mdc("A1##B1", false);
    assert!(explode_target_group(&mut overwrite).applied);
    assert_eq!(overwrite.state().mdc, "A1-B1");

    // Sign IDs & Find
    assert!(number_sign_ids(&mut grp).applied);
    assert!(grp.state().mdc.contains("\\sid1"));
    assert!(grp.state().mdc.contains("\\sid2"));
    assert!(strip_sign_ids(&mut grp).applied);
    assert!(!grp.state().mdc.contains("\\sid"));

    let (found, _msg) = find_in_document(&mut grp, "t", None, false);
    assert!(found.found);
    assert_eq!(found.item_index, Some(1));
}

#[test]
fn sign_shading_mask_modifies_last_sign_or_selection() {
    let mut single = EditorSession::new();
    single.set_mdc("A1", false);
    assert!(apply_sign_shading_mask(&mut single, 0b1111).applied);
    assert_eq!(single.state().mdc, "A1\\shading1234");
    assert!(apply_sign_shading_mask(&mut single, 0b0011).applied);
    assert_eq!(single.state().mdc, "A1\\shading12");
    assert!(apply_sign_shading_mask(&mut single, 0).applied);
    assert_eq!(single.state().mdc, "A1");

    // Without selection on a multi-sign cadrat, only the last sign is shaded (Java doShadeSign).
    let mut cadrat = EditorSession::new();
    cadrat.set_mdc("p:t", false);
    assert!(apply_sign_shading_mask(&mut cadrat, 0b0101).applied);
    assert_eq!(cadrat.state().mdc, "p:t\\shading13");

    // With selection, every sign in the selection receives the shading modifier.
    let mut selected = EditorSession::new();
    selected.set_mdc("p-t", false);
    selected.handle_key(&key("Home"));
    selected.handle_key(&shift_key("ArrowRight"));
    selected.handle_key(&shift_key("ArrowRight"));
    assert!(apply_sign_shading_mask(&mut selected, 0b1100).applied);
    assert_eq!(selected.state().mdc, "p\\shading34-t\\shading34");
}

#[test]
fn input_modes_handle_alphabetic_runs_line_numbers_and_backspace() {
    let mut s = EditorSession::new();

    // Latin mode types into +l...+s and Backspace removes char-by-char
    s.set_input_mode(InputMode::Latin);
    type_keys(&mut s, "abc");
    assert_eq!(s.state().mdc, "+labc+s");
    s.handle_key(&key("Backspace"));
    assert_eq!(s.state().mdc, "+lab+s");

    // Uppercase transliteration prefixes '^' for one letter and reverts to Transliteration
    s.set_input_mode(InputMode::UppercaseTransliteration);
    assert_eq!(s.state().input_mode, InputMode::UppercaseTransliteration);
    type_keys(&mut s, "h");
    assert_eq!(s.state().input_mode, InputMode::Transliteration);
    type_keys(&mut s, "tp");
    assert!(s.state().mdc.contains("+t^htp+s"));

    // Line number mode & next line number helper
    let mut lines = EditorSession::new();
    lines.set_input_mode(InputMode::LineNumber);
    type_keys(&mut lines, "12");
    assert_eq!(lines.state().mdc, "|12-");
    lines.handle_key(&key("Backspace"));
    assert_eq!(lines.state().mdc, "|1-");
    lines.insert_next_line_number();
    assert!(lines.state().mdc.contains("|2-"));
}

#[test]
fn sign_flags_center_group_and_legacy_ligature_mutations_work() {
    let mut s = EditorSession::new();
    s.set_mdc("A1", false);
    assert!(toggle_sign_modifier(&mut s, "red", "Red sign flag").applied);
    assert!(s.state().mdc.contains("\\red"));
    assert!(toggle_sign_modifier(&mut s, "red", "Red sign flag").applied);
    assert!(!s.state().mdc.contains("\\red"));

    assert!(toggle_sign_modifier(&mut s, "l", "Wide sign flag").applied);
    assert!(s.state().mdc.contains("\\l"));
    assert!(toggle_sign_modifier(&mut s, "i", "Ignored sign flag").applied);
    assert!(s.state().mdc.contains("\\i"));

    // Center vertically wraps and unwraps .:inner:.
    let mut centered = EditorSession::new();
    centered.set_mdc("A1", false);
    assert!(center_target_group(&mut centered).applied);
    assert_eq!(centered.state().mdc, ".:A1:.");
    assert!(center_target_group(&mut centered).applied);
    assert_eq!(centered.state().mdc, "A1");

    // Legacy ligatures (^^^ and &&&)
    let mut lig = EditorSession::new();
    lig.set_mdc("A1-G17", false);
    lig.handle_key(&key("Home"));
    lig.handle_key(&shift_key("ArrowRight"));
    lig.handle_key(&shift_key("ArrowRight"));
    assert!(legacy_ligature(&mut lig, true).applied);
    assert_eq!(lig.state().mdc, "A1^^^G17");

    let mut lig2 = EditorSession::new();
    lig2.set_mdc("A1-G17", false);
    lig2.handle_key(&key("Home"));
    lig2.handle_key(&shift_key("ArrowRight"));
    lig2.handle_key(&shift_key("ArrowRight"));
    assert!(legacy_ligature(&mut lig2, false).applied);
    assert_eq!(lig2.state().mdc, "A1&&&G17");
}

#[test]
fn line_alignment_matches_java_editor_workflow() {
    let compact = |s: &EditorSession| s.state().mdc.split_whitespace().collect::<String>();

    // Reading alignment per line, including mixed selection and line-start boundary.
    let mut s = EditorSession::new();
    s.set_mdc("A1-![align=center]B1-!C1", false);
    s.move_caret(0, false);
    assert_eq!(s.get_line_alignment_at_caret(), Some(LineAlignment::Center));
    s.move_caret(3, false);
    assert_eq!(s.get_line_alignment_at_caret(), Some(LineAlignment::Start));
    s.select_range_in_scope(&[], 0, 3);
    assert_eq!(s.get_line_alignment_at_caret(), None);
    s.select_range_in_scope(&[], 0, 2);
    assert_eq!(s.get_line_alignment_at_caret(), Some(LineAlignment::Center));

    // Multi-line selection updates all touched lines in one undo step and keeps selection.
    let mut multi = EditorSession::new();
    multi.set_mdc("A1-!B1-!C1-!", false);
    multi.select_range_in_scope(&[], 1, 4);
    assert!(multi.set_line_alignment(LineAlignment::Justify));
    assert_eq!(compact(&multi), "A1-![align=justify]B1-![align=justify]C1-!");
    assert_eq!(multi.get_line_alignment_at_caret(), Some(LineAlignment::Justify));
    assert_eq!(multi.selection_range(), (1, 4));
    multi.undo();
    assert_eq!(compact(&multi), "A1-!B1-!C1-!");

    // Last line inherits alignment from previous line: no extra break when matching,
    // and gets an explicit break when changed back to Start.
    let mut inherit = EditorSession::new();
    inherit.set_mdc("A1-!B1", false);
    inherit.select_range_in_scope(&[], 0, 3);
    assert!(inherit.set_line_alignment(LineAlignment::Justify));
    assert_eq!(compact(&inherit), "A1-![align=justify]B1");

    inherit.move_caret(3, false);
    assert_eq!(inherit.get_line_alignment_at_caret(), Some(LineAlignment::Justify));
    assert!(!inherit.set_line_alignment(LineAlignment::Justify));
    assert!(inherit.set_line_alignment(LineAlignment::Start));
    assert_eq!(compact(&inherit), "A1-![align=justify]B1-!");

    // Inside a zone, alignment edits the zone's lines; inside a cartouche, the enclosing lines.
    let mut zoned = EditorSession::new();
    zoned.set_mdc("A1-%zone(B1-!B2)-A2", false);
    zoned.move_caret_path(vec![1, 0, 0], false);
    assert!(zoned.set_line_alignment(LineAlignment::End));
    assert_eq!(compact(&zoned), "A1-%zone(B1-![align=end]B2)-A2");
    zoned.move_caret(2, false);
    assert_eq!(zoned.get_line_alignment_at_caret(), Some(LineAlignment::End));
    zoned.move_caret_path(vec![2], false);
    assert_eq!(zoned.get_line_alignment_at_caret(), Some(LineAlignment::Start));

    let mut cartouched = EditorSession::new();
    cartouched.set_mdc("<-A1->-!B1", false);
    cartouched.move_caret_path(vec![0, 0, 1], false);
    assert!(cartouched.set_line_alignment(LineAlignment::Justify));
    assert_eq!(compact(&cartouched), "<-A1->-![align=justify]B1");

    // Inserting a line break keeps the current line's alignment (including inherited alignment).
    let mut split = EditorSession::new();
    split.set_mdc("A1-A2-![align=justify]B1", false);
    split.move_caret(1, false);
    split.insert_new_line();
    assert_eq!(compact(&split), "A1-![align=justify]A2-![align=justify]B1");

    let mut end_line = EditorSession::new();
    end_line.set_mdc("A1-![align=justify]B1", false);
    end_line.move_caret(3, false);
    end_line.insert_new_line();
    assert_eq!(compact(&end_line), "A1-![align=justify]B1-![align=justify]");

    // Page break inside a zone becomes a line break keeping the zone line's alignment.
    let mut zone_page = EditorSession::new();
    zone_page.set_mdc("%zone(A1-![align=justify]B1)", false);
    zone_page.move_caret_path(vec![0, 0, 3], false);
    zone_page.insert_page_break();
    assert_eq!(compact(&zone_page), "%zone(A1-![align=justify]B1-![align=justify])");
}

#[test]
fn editor_state_exposes_line_alignment_and_zone_flow_at_caret() {
    let mut session = EditorSession::new();
    session.set_mdc(
        "A1-![align=justify]B1-!%zone[layout=columns,dir=rl](C1-![align=center]D1)",
        false,
    );

    // Line 1: Justify, document default horizontal LTR.
    session.move_caret(0, false);
    let st = session.state();
    assert_eq!(st.line_alignment, Some(LineAlignment::Justify));
    assert!(!st.caret_vertical);
    assert!(!st.caret_right_to_left);

    // Mixed selection spanning line 1 (Justify) and line 2 (Start) -> None.
    session.move_caret(3, true);
    assert_eq!(session.state().line_alignment, None);

    // Inside vertical RTL zone: caret flow reflects zone, alignment reflects zone's column.
    session.move_caret_path(vec![4, 0, 0], false);
    let zone_st = session.state();
    assert_eq!(zone_st.line_alignment, Some(LineAlignment::Center));
    assert!(zone_st.caret_vertical);
    assert!(zone_st.caret_right_to_left);

    // Back outside the zone: returns to horizontal LTR.
    session.move_caret_path(vec![5], false);
    let outside = session.state();
    assert!(!outside.caret_vertical);
    assert!(!outside.caret_right_to_left);
}

#[test]
fn possibility_list_remembers_last_choice_across_accept_and_separator() {
    let mut s = session_with_lists();
    type_keys(&mut s, "i ");
    assert_eq!(s.state().mdc, "i");
    type_keys(&mut s, " ");
    assert_eq!(s.state().mdc, "A1");
    type_keys(&mut s, " ");
    assert_eq!(s.state().mdc, "M17");

    // Typing `i ` later starts with the last chosen candidate (`M17`).
    type_keys(&mut s, "i ");
    assert_eq!(s.state().mdc, "M17-M17");

    // Non-cycling separator (`-`) also uses the remembered choice.
    type_keys(&mut s, "i-");
    assert_eq!(s.state().mdc, "M17-M17-M17");

    // Explicit `select_possibility` updates remembered choice even when cycling back to 0.
    type_keys(&mut s, "i ");
    assert!(s.select_possibility(0));
    assert_eq!(s.state().mdc, "M17-M17-M17-i");
    type_keys(&mut s, "i ");
    assert_eq!(s.state().mdc, "M17-M17-M17-i-i");
}

#[test]
fn comma_shortcut_types_ff1_in_hieroglyphs_mode() {
    let mut s = EditorSession::new();
    s.handle_key(&key(","));
    assert_eq!(s.state().code, "Ff1");
    type_keys(&mut s, " ");
    assert_eq!(s.state().mdc, "Ff1");

    // In Latin mode `,` stays literal text instead of mapping to Ff1.
    s.set_input_mode(InputMode::Latin);
    s.handle_key(&key(","));
    assert!(s.state().mdc.contains("+l,+s"));
}

#[test]
fn caret_toggles_uppercase_transliteration_when_typed() {
    let mut s = EditorSession::new();
    s.set_input_mode(InputMode::Transliteration);
    let (handled, change) = s.handle_key(&key("^"));
    assert!(handled);
    assert_eq!(change, Some(EditorChange { layout: false }));
    assert_eq!(s.state().input_mode, InputMode::UppercaseTransliteration);

    type_keys(&mut s, "h");
    assert_eq!(s.state().input_mode, InputMode::Transliteration);
    assert_eq!(s.state().mdc, "+t^h+s");

    type_keys(&mut s, "tp");
    assert_eq!(s.state().mdc, "+t^htp+s");
}

#[test]
fn word_navigation_and_selection_follow_arrow_policies() {
    let mut s = EditorSession::new();
    s.set_mdc("A1-+lhello+s-+l +s-+lworld+s-G17", false);
    s.move_caret(0, false);

    // Ctrl+ArrowRight steps past A1, then jumps across whitespace + `hello`? Wait:
    // item 0 = A1, item 1 = `hello`, item 2 = ` `, item 3 = `world`, item 4 = G17.
    let mut ctrl_right = key("ArrowRight");
    ctrl_right.ctrl_key = true;
    s.handle_key(&ctrl_right);
    assert_eq!(s.state().caret, 1);

    s.handle_key(&ctrl_right);
    assert_eq!(s.state().caret, 2);

    // From gap before whitespace ` `, next word skips ` ` AND `world` in one jump!
    s.handle_key(&ctrl_right);
    assert_eq!(s.state().caret, 4);

    // Alt+Shift+ArrowLeft selects `world` (stopping before ` `).
    let mut alt_shift_left = key("ArrowLeft");
    alt_shift_left.alt_key = true;
    alt_shift_left.shift_key = true;
    s.handle_key(&alt_shift_left);
    assert_eq!(s.selection_range(), (3, 4));
    assert_eq!(s.state().caret, 3);

    // In Visual RTL mode, Alt+ArrowLeft moves logically forward (next word).
    s.set_options(EditorOptions {
        text_direction: Some(TextDirection::RightToLeft),
        text_orientation: Some(TextOrientation::Horizontal),
    });
    s.arrow_policy = ArrowKeyPolicy::visual();
    s.move_caret(2, false);
    let mut alt_left = key("ArrowLeft");
    alt_left.alt_key = true;
    s.handle_key(&alt_left);
    assert_eq!(s.state().caret, 4);
}

#[test]
fn select_current_line_excludes_line_break_and_respects_zones() {
    let mut s = EditorSession::new();
    s.set_mdc("A1-G17-!N35-D21-!X1", false);
    s.move_caret(1, false);
    s.select_current_line();
    assert_eq!(s.selection_range(), (0, 2));

    s.move_caret(4, false);
    s.select_current_line();
    assert_eq!(s.selection_range(), (3, 5));

    let mut zoned = EditorSession::new();
    zoned.set_mdc("A1-%zone(B1-B2-!C1)-A2", false);
    zoned.move_caret_path(vec![1, 0, 1], false);
    zoned.select_current_line();
    assert_eq!(zoned.state().caret_path, vec![1, 0, 2]);
    assert_eq!(zoned.selection_range(), (0, 2));
}

#[test]
fn insert_plain_text_respects_mode_line_endings_and_undo() {
    let mut s = EditorSession::new();
    s.set_mdc("A1-B1-C1", false);
    s.move_caret(1, false);
    s.move_caret(2, true);

    // Empty input makes no edits and pushes no undo step.
    let empty_change = s.insert_plain_text("");
    assert!(!empty_change.layout);
    assert!(!s.state().can_undo);

    // In Hieroglyphs mode, plain text inserts Latin (`+l...+s`) replacing selection.
    let changed = s.insert_plain_text("hello\r\nworld\rline3\n");
    assert!(changed.layout);
    assert_eq!(
        s.state().mdc,
        "A1-+lhello+s-!\n+lworld+s-!\n+lline3+s-!\nC1"
    );
    assert!(s.undo().is_some());
    assert_eq!(s.state().mdc, "A1-B1-C1");

    // In Italic and Transliteration modes, uses active script; LineNumber falls back to Latin.
    s.move_caret(3, false);
    s.set_input_mode(InputMode::Italic);
    s.insert_plain_text("note");
    assert_eq!(s.state().mdc, "A1-B1-C1-+inote+s");

    s.set_input_mode(InputMode::Transliteration);
    s.insert_plain_text("htp");
    assert_eq!(s.state().mdc, "A1-B1-C1-+inote+s-+thtp+s");

    s.set_input_mode(InputMode::LineNumber);
    s.insert_plain_text("ref");
    assert_eq!(s.state().mdc, "A1-B1-C1-+inote+s-+thtp+s-+lref+s");
}

#[test]
fn select_current_page_and_text_page_respect_page_breaks_and_scopes() {
    let mut s = EditorSession::new();
    s.set_mdc("A1-!G17-!!N35-!D21-!!X1", false);
    s.move_caret(2, false); // after `!`, before G17 on page 1
    s.select_current_page();
    assert_eq!(s.selection_range(), (0, 3)); // A1, !, G17 (stops before `!!`)

    s.move_caret(5, false); // before `!` on page 2 (N35 is 4, `!` is 5, D21 is 6)
    s.select_current_page();
    assert_eq!(s.selection_range(), (4, 7)); // N35, !, D21

    // Inside a cartouche on top-level page 2:
    // top_items = [A1(0), !!(1), <-B1-C1->(2), G17(3), !!(4), X1(5)]
    s.set_mdc("A1-!!<-B1-C1->-G17-!!X1", false);
    s.move_caret_path(vec![2, 0, 1], false);
    s.select_current_page();
    assert_eq!(s.state().caret_path, vec![2, 0, 2]);
    assert_eq!(s.selection_range(), (0, 2));

    s.move_caret_path(vec![2, 0, 1], false);
    s.select_current_text_page();
    assert_eq!(s.state().caret_path, vec![4]);
    assert_eq!(s.selection_range(), (2, 4));
}

#[test]
fn original_document_coordinates_tracks_line_numbers_across_zones() {
    let mut s = EditorSession::new();
    s.set_mdc(
        "A1-|r° 3-G17-%zone[layout=lines](B1-|v° 1-B2-|v° 2-B3)-D21",
        false,
    );

    // Before first line number -> empty coordinates.
    s.move_caret_path(vec![1], false);
    assert_eq!(s.original_document_coordinates(), "");
    assert_eq!(s.state().original_coordinates, "");

    // After `|r° 3` -> "r° 3".
    s.move_caret_path(vec![2], false);
    assert_eq!(s.original_document_coordinates(), "r° 3");

    // Inside zone before `|v° 1` -> falls back to outer `r° 3`.
    s.move_caret_path(vec![3, 0, 1], false);
    assert_eq!(s.original_document_coordinates(), "r° 3");

    // Inside zone after `|v° 1` (and before `|v° 2`) -> "v° 1".
    s.move_caret_path(vec![3, 0, 3], false);
    assert_eq!(s.original_document_coordinates(), "v° 1");
    assert_eq!(s.state().original_coordinates, "v° 1");

    // After leaving the zone -> picks up the last line number inside the zone (`v° 2`).
    s.move_caret_path(vec![4], false);
    assert_eq!(s.original_document_coordinates(), "v° 2");
}

#[test]
fn cartouche_fill_state_and_toggle_work_inside_after_and_across_selections() {
    let mut s = EditorSession::new();
    s.set_mdc("A1", false);
    assert_eq!(cartouche_fill_at_caret(&s), CartoucheFillState::None);
    assert!(!toggle_fill_tab_cell(&mut s).applied);

    // Caret inside a cartouche resolves to that cartouche and preserves inner caret_path.
    assert!(s.set_mdc("<-A1-B1->", false));
    s.move_caret_path(vec![0, 0, 1], false);
    assert_eq!(cartouche_fill_at_caret(&s), CartoucheFillState::Off);
    assert_eq!(s.state().cartouche_fill, CartoucheFillState::Off);

    let on_res = toggle_fill_tab_cell(&mut s);
    assert!(on_res.applied);
    assert_eq!(s.state().mdc, "<-A1-B1->[fill]");
    assert_eq!(s.state().caret_path, vec![0, 0, 1]);
    assert_eq!(cartouche_fill_at_caret(&s), CartoucheFillState::On);

    let off_res = toggle_fill_tab_cell(&mut s);
    assert!(off_res.applied);
    assert_eq!(s.state().mdc, "<-A1-B1->");
    assert_eq!(s.state().caret_path, vec![0, 0, 1]);
    assert_eq!(cartouche_fill_at_caret(&s), CartoucheFillState::Off);

    // Single undo restores filled state and caret.
    assert!(s.undo().is_some());
    assert_eq!(s.state().mdc, "<-A1-B1->[fill]");
    assert_eq!(s.state().caret_path, vec![0, 0, 1]);

    // Mixed selection reports Mixed, toggles to On, and preserves selection.
    assert!(s.set_mdc("<-A1->[fill]-<-B1->", false));
    s.select_range_in_scope(&[], 0, 2);
    assert_eq!(cartouche_fill_at_caret(&s), CartoucheFillState::Mixed);
    assert!(toggle_fill_tab_cell(&mut s).applied);
    assert_eq!(s.state().mdc, "<-A1->[fill]-<-B1->[fill]");
    assert_eq!(s.selection_range(), (0, 2));
    assert_eq!(cartouche_fill_at_caret(&s), CartoucheFillState::On);

    assert!(set_cartouche_fill_at_caret(&mut s, false).applied);
    assert_eq!(s.state().mdc, "<-A1->-<-B1->");
    assert_eq!(cartouche_fill_at_caret(&s), CartoucheFillState::Off);

    // Non-lone stacked cartouche inside a cadrat is ignored; zoned cartouche works.
    assert!(s.set_mdc("A1:<-B1->", false));
    s.move_caret(1, false);
    assert_eq!(cartouche_fill_at_caret(&s), CartoucheFillState::None);

    assert!(s.set_mdc("%zone(<-A1->)", false));
    s.move_caret_path(vec![0, 0, 0, 0, 1], false);
    assert_eq!(cartouche_fill_at_caret(&s), CartoucheFillState::Off);
    assert!(toggle_fill_tab_cell(&mut s).applied);
    assert_eq!(s.state().mdc, "%zone(<-A1->[fill])");
    assert_eq!(s.state().caret_path, vec![0, 0, 0, 0, 1]);
}

#[test]
fn paint_selection_color_and_toggle_red_recurse_into_zones() {
    let mut s = EditorSession::new();
    assert!(s.set_mdc("%zone(A1-!B1)", false));
    s.select_range_in_scope(&[], 0, 1);

    assert!(paint_selection_color(&mut s, true).applied);
    assert_eq!(s.state().mdc, "%zone($r-A1-$b-!\n$r-B1$b-)");

    s.select_range_in_scope(&[], 0, 1);
    assert!(paint_selection_color(&mut s, false).applied);
    assert_eq!(s.state().mdc, "%zone(A1-!\nB1)");

    s.move_caret(1, false);
    assert!(s.toggle_red().layout);
    assert_eq!(s.state().mdc, "%zone($r-A1-$b-!\n$r-B1$b-)");
    assert!(s.toggle_red().layout);
    assert_eq!(s.state().mdc, "%zone(A1-!\nB1)");
}

#[test]
fn legacy_ligature_combines_into_two_sided_complex_ligature() {
    let mut s = EditorSession::new();
    assert!(s.set_mdc("i^^^D2-X1", false));
    s.move_caret(2, false);
    let right_join = legacy_ligature(&mut s, false);
    assert!(right_join.applied);
    assert_eq!(s.state().mdc, "i^^^D2&&&X1");

    // Cannot fill an already occupied &&& slot.
    assert!(s.set_mdc("i^^^D2&&&X1-Z1", false));
    s.move_caret(2, false);
    assert!(!legacy_ligature(&mut s, false).applied);

    // Filling the open ^^^ slot from the left succeeds.
    assert!(s.set_mdc("i-D2&&&X1", false));
    s.move_caret(2, false);
    let left_join = legacy_ligature(&mut s, true);
    assert!(left_join.applied);
    assert_eq!(s.state().mdc, "i^^^D2&&&X1");

    // Cannot fill an already occupied ^^^ slot.
    assert!(s.set_mdc("Z1-i^^^D2&&&X1", false));
    s.move_caret(2, false);
    assert!(!legacy_ligature(&mut s, true).applied);
}

#[test]
fn shift_enter_inserts_page_break_and_mod_shift_a_is_not_select_all() {
    let compact = |sess: &EditorSession| sess.state().mdc.replace('\n', "");
    let mut s = EditorSession::new();
    type_keys(&mut s, "A1");
    let mut shift_enter = key("Enter");
    shift_enter.shift_key = true;
    let (handled, change) = s.handle_key(&shift_enter);
    assert!(handled);
    assert_eq!(change, Some(EditorChange { layout: true }));
    type_keys(&mut s, "G17 ");
    assert_eq!(compact(&s), "A1-!!G17");

    // In Latin mode, plain Enter inserts a line break while Shift+Enter inserts a page break.
    let mut alpha = EditorSession::new();
    alpha.set_input_mode(InputMode::Latin);
    type_keys(&mut alpha, "hi");
    assert!(alpha.handle_key(&key("Enter")).0);
    type_keys(&mut alpha, "a");
    assert!(alpha.handle_key(&shift_enter).0);
    type_keys(&mut alpha, "b");
    assert_eq!(compact(&alpha), "+lhi+s-!+la+s-!!+lb+s");

    // Shift+Enter inside a zone falls back to a line break just like insert_page_break().
    let mut zoned = EditorSession::new();
    zoned.set_mdc("%zone(A1-G17)", false);
    zoned.move_caret_path(vec![0, 0, 1], false);
    assert!(zoned.handle_key(&shift_enter).0);
    assert_eq!(compact(&zoned), "%zone(A1-!G17)");

    // Ctrl/Meta+Shift+A must not trigger select_all so the host shortcut can toggle inner cursor.
    s.move_caret(1, false);
    let mut mod_shift_a = key("a");
    mod_shift_a.ctrl_key = true;
    mod_shift_a.shift_key = true;
    let (handled_mod_shift_a, change_mod_shift_a) = s.handle_key(&mod_shift_a);
    assert!(!handled_mod_shift_a);
    assert_eq!(change_mod_shift_a, None);
    assert_eq!(s.selection_range(), (1, 1));

    let mut mod_a = key("a");
    mod_a.ctrl_key = true;
    assert!(s.handle_key(&mod_a).0);
    assert_eq!(s.selection_range(), (0, s.state().length));
}

#[test]
fn inner_cursor_editing_inserts_deletes_undoes_and_edits_cartouches() {
    let inner_session = |mdc: &str| {
        let mut s = EditorSession::new();
        assert!(s.set_mdc(mdc, false));
        s.set_inner_cursor(true);
        s
    };

    // Typing inserts inside a row.
    let mut s = inner_session("A1*B1*D1");
    s.move_caret_path(vec![0, 0, 1], false);
    type_keys(&mut s, "C1 ");
    assert_eq!(s.state().mdc, "A1*C1*B1*D1");
    assert_eq!(s.state().caret_path, vec![0, 0, 2]);

    // Successive insertions stay inside the quadrat.
    type_keys(&mut s, "E1 ");
    assert_eq!(s.state().mdc, "A1*C1*E1*B1*D1");
    assert_eq!(s.state().caret_path, vec![0, 0, 3]);

    // Undo and redo restore the inner edit.
    let mut undo_s = inner_session("A1*B1*D1");
    undo_s.move_caret_path(vec![0, 0, 1], false);
    type_keys(&mut undo_s, "C1 ");
    assert!(undo_s.undo().is_some());
    assert_eq!(undo_s.state().mdc, "A1*B1*D1");
    assert!(undo_s.redo().is_some());
    assert_eq!(undo_s.state().mdc, "A1*C1*B1*D1");

    // Typing between rows and inside a ligature.
    let mut row_lig = inner_session("A1:B1-C1&D1");
    row_lig.move_caret_path(vec![0, 1], false);
    type_keys(&mut row_lig, "E1 ");
    assert_eq!(row_lig.state().mdc, "A1:E1:B1-C1&D1");
    row_lig.move_caret_path(vec![1, 0, 0, 1], false);
    type_keys(&mut row_lig, "F1 ");
    assert_eq!(row_lig.state().mdc, "A1:E1:B1-C1&F1&D1");

    // Separators are not needed or retained at inner positions; immediate Backspace deletes C1.
    let mut sep_s = inner_session("A1*B1");
    sep_s.move_caret_path(vec![0, 0, 1], false);
    type_keys(&mut sep_s, "C1:");
    assert_eq!(sep_s.state().mdc, "A1*C1*B1");
    assert_eq!(sep_s.state().separator, " ");
    assert!(sep_s.backspace().is_some());
    assert_eq!(sep_s.state().mdc, "A1*B1");

    // Backspace removes the element before the inner cursor.
    let mut bs_s = inner_session("X1-A1*B1*C1-Y1");
    bs_s.move_caret_path(vec![1, 0, 2], false);
    assert!(bs_s.backspace().is_some());
    assert_eq!(bs_s.state().mdc, "X1-A1*C1-Y1");
    assert_eq!(bs_s.state().caret_path, vec![1, 0, 1]);

    // Backspace keeps the cursor inside the row when one sign is left.
    let mut one_left = inner_session("X1-A1*B1-Y1");
    one_left.move_caret_path(vec![1, 0, 1], false);
    assert!(one_left.backspace().is_some());
    assert_eq!(one_left.state().mdc, "X1-B1-Y1");
    assert_eq!(one_left.state().caret_path, vec![1, 0, 0]);
    assert!(!one_left.is_in_scope_gap());

    // Typing at the end of a row appends to the row.
    let mut row_end = inner_session("X1-A1*B1-Y1");
    row_end.move_caret_path(vec![1, 0, 2], false);
    type_keys(&mut row_end, "C1 D1 ");
    assert_eq!(row_end.state().mdc, "X1-A1*B1*C1*D1-Y1");
    assert_eq!(row_end.state().caret_path, vec![1, 0, 4]);

    // Typing at the start of a row prepends to the row.
    let mut row_start = inner_session("X1-A1*B1-Y1");
    row_start.move_caret_path(vec![1, 0, 0], false);
    type_keys(&mut row_start, "C1 ");
    assert_eq!(row_start.state().mdc, "X1-C1*A1*B1-Y1");
    assert_eq!(row_start.state().caret_path, vec![1, 0, 1]);

    // Typing at the bottom of a quadrat adds a row.
    let mut row_bottom = inner_session("X1-A1*B1-Y1");
    row_bottom.move_caret_path(vec![1, 1], false);
    type_keys(&mut row_bottom, "C1 ");
    assert_eq!(row_bottom.state().mdc, "X1-A1*B1:C1-Y1");
    assert_eq!(row_bottom.state().caret_path, vec![1, 2]);

    // Typing outside the quadrat adds a top-level quadrat.
    let mut outside = inner_session("X1-A1*B1-Y1");
    outside.move_caret_path(vec![2], false);
    type_keys(&mut outside, "C1 ");
    assert_eq!(outside.state().mdc, "X1-A1*B1-C1-Y1");

    // Backspace and Delete do nothing beyond row edges.
    let mut edges = inner_session("X1-A1*B1-Y1");
    edges.move_caret_path(vec![1, 0, 0], false);
    assert!(edges.backspace().is_none());
    assert_eq!(edges.state().mdc, "X1-A1*B1-Y1");
    assert_eq!(edges.state().caret_path, vec![1, 0, 0]);
    edges.move_caret_path(vec![1, 0, 2], false);
    assert!(edges.delete().is_none());
    assert_eq!(edges.state().mdc, "X1-A1*B1-Y1");
    assert_eq!(edges.state().caret_path, vec![1, 0, 2]);

    // Delete removes the element after the inner cursor and undo restores it.
    let mut del_s = inner_session("A1*B1*C1*D1");
    del_s.move_caret_path(vec![0, 0, 2], false);
    assert!(del_s.delete().is_some());
    assert_eq!(del_s.state().mdc, "A1*B1*D1");
    assert_eq!(del_s.state().caret_path, vec![0, 0, 2]);
    assert!(del_s.undo().is_some());
    assert_eq!(del_s.state().mdc, "A1*B1*C1*D1");

    // Editing inside a cartouche inserts, retains inner scope, and backspaces cleanly.
    let mut cart = inner_session("<-A1-B1->");
    cart.move_caret_path(vec![0, 0, 1], false);
    type_keys(&mut cart, "C1 ");
    assert_eq!(cart.state().mdc, "<-A1-C1-B1->");
    assert!(cart.backspace().is_some());
    assert_eq!(cart.state().mdc, "<-A1-B1->");
    assert_eq!(cart.state().caret_path, vec![0, 0, 1]);
}

#[test]
fn line_number_helper_increments_structured_and_cross_zone_line_numbers() {
    assert_eq!(increment_line_number(""), "");
    assert_eq!(increment_line_number("2"), "3");
    assert_eq!(increment_line_number("99"), "100");
    assert_eq!(increment_line_number("009"), "10");
    assert_eq!(increment_line_number("[24]"), "[25]");
    assert_eq!(increment_line_number("12 vo 5"), "12 vo 6");
    assert_eq!(increment_line_number("12 vo 29"), "12 vo 30");
    assert_eq!(increment_line_number("12,2"), "12,3");
    assert_eq!(increment_line_number("vo"), "vo");

    let mut s = EditorSession::new();
    s.insert_next_line_number();
    assert_eq!(s.state().mdc, "|1-");

    let mut structured = EditorSession::new();
    structured.set_mdc("|12 vo 29-A1", false);
    structured.move_caret(2, false);
    structured.insert_next_line_number();
    assert_eq!(structured.state().mdc, "|12 vo 29-A1-|12 vo 30-");

    let mut hyphenated = EditorSession::new();
    hyphenated.set_mdc("|12\\-5-A1", false);
    hyphenated.move_caret(2, false);
    hyphenated.insert_next_line_number();
    assert_eq!(hyphenated.state().mdc, "|12\\-5-A1-|12\\-6-");

    // Picks up the previous line number across a preceding zone.
    let mut across_zone = EditorSession::new();
    across_zone.set_mdc("%zone[layout=columns](|12,2-A1)-B1", false);
    across_zone.move_caret(2, false);
    across_zone.insert_next_line_number();
    assert_eq!(
        across_zone.state().mdc,
        "%zone[layout=columns](|12,2-A1)-B1-|12,3-"
    );
}



