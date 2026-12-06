//! Regression tests for undo/redo correctness in `jsesh_rust::undo`.

use jsesh_rust::{
    add_hieroglyph_with_undo, create_hieroglyph, parse_mdc, redo_change,
    remove_hieroglyph_with_undo, undo_change, ChangeObserver, DocumentOperations, DocumentState,
    TextOrientation, TopItem,
};

fn hieroglyph_count(text: &jsesh_rust::HieroglyphicText) -> usize {
    text.top_items
        .iter()
        .filter(|i| matches!(i, TopItem::Hieroglyph(_)))
        .count()
}

#[test]
fn undo_redo_add_round_trip() {
    let mut doc = parse_mdc("A1").expect("parse");
    let mut obs = ChangeObserver::new(100);

    let added = create_hieroglyph("G17").expect("g17");
    let position = doc.top_items.len();
    doc.top_items.push(TopItem::Hieroglyph(added.clone()));
    obs.record_add(added.clone(), position);

    assert!(obs.can_undo(), "record_add should enable undo");
    assert_eq!(doc.top_items.len(), 2);

    undo_change(&mut doc, &mut obs).expect("undo add");
    assert_eq!(doc.top_items.len(), 1, "undo add should remove element");
    assert!(obs.can_redo(), "after undo, redo should be available");
    assert!(!obs.can_undo(), "history position back to start");

    redo_change(&mut doc, &mut obs).expect("redo add");
    assert_eq!(doc.top_items.len(), 2);
    match doc.top_items.last() {
        Some(TopItem::Hieroglyph(h)) => assert_eq!(h.sign_code.code, added.sign_code.code),
        _ => panic!("expected re-added hieroglyph"),
    }
    assert!(!obs.can_redo());
    assert!(obs.can_undo());
}

#[test]
fn undo_remove_restores_original_element_not_placeholder() {
    let mut doc = parse_mdc("A1 G17 N35").expect("parse");
    let mut obs = ChangeObserver::new(100);

    let position = 1;
    let removed = doc.top_items.remove(position);
    obs.record_remove(removed, position);
    assert_eq!(doc.top_items.len(), 2);

    undo_change(&mut doc, &mut obs).expect("undo remove");
    assert_eq!(doc.top_items.len(), 3);
    match &doc.top_items[1] {
        TopItem::Hieroglyph(h) => {
            assert_eq!(
                h.sign_code.code, "G17",
                "original element restored, not A1 placeholder"
            );
        }
        _ => panic!("expected hieroglyph at restored position"),
    }
}

#[test]
fn undo_redo_modify_orientation_and_size() {
    let mut doc = parse_mdc("A1").expect("parse");
    let mut obs = ChangeObserver::new(100);

    let id = match &doc.top_items[0] {
        TopItem::Hieroglyph(h) => h.id,
        _ => panic!("expected hieroglyph"),
    };

    // apply modification to the model + record it
    if let TopItem::Hieroglyph(h) = &mut doc.top_items[0] {
        h.size = 2.0;
        h.orientation = TextOrientation::Vertical;
    }
    obs.record_modify(
        id,
        TextOrientation::Horizontal,
        1.0,
        TextOrientation::Vertical,
        2.0,
    );

    // undo -> old
    undo_change(&mut doc, &mut obs).expect("undo modify");
    if let TopItem::Hieroglyph(h) = &doc.top_items[0] {
        assert_eq!(h.orientation, TextOrientation::Horizontal);
        assert_eq!(h.size, 1.0);
    } else {
        panic!("expected hieroglyph");
    }

    // redo -> new
    redo_change(&mut doc, &mut obs).expect("redo modify");
    if let TopItem::Hieroglyph(h) = &doc.top_items[0] {
        assert_eq!(h.orientation, TextOrientation::Vertical);
        assert_eq!(h.size, 2.0);
    } else {
        panic!("expected hieroglyph");
    }
}

#[test]
fn undo_redo_reorder() {
    let mut doc = parse_mdc("A1 A2 G17").expect("parse");
    let mut obs = ChangeObserver::new(100);

    let id = match &doc.top_items[0] {
        TopItem::Hieroglyph(h) => h.id,
        _ => panic!("expected hieroglyph"),
    };

    // move first item to end (old=0, new=2)
    let item = doc.top_items.remove(0);
    doc.top_items.insert(2, item);
    obs.record_reorder(id, 0, 2);

    // undo -> back to front
    undo_change(&mut doc, &mut obs).expect("undo reorder");
    match &doc.top_items[0] {
        TopItem::Hieroglyph(h) => assert_eq!(h.sign_code.code, "A1"),
        _ => panic!("expected hieroglyph"),
    }

    // redo -> moved to end
    redo_change(&mut doc, &mut obs).expect("redo reorder");
    match &doc.top_items[2] {
        TopItem::Hieroglyph(h) => assert_eq!(h.sign_code.code, "A1"),
        _ => panic!("expected hieroglyph"),
    }
}

#[test]
fn new_change_truncates_redo_tail() {
    let mut doc = parse_mdc("A1").expect("parse");
    let mut obs = ChangeObserver::new(100);

    let a = create_hieroglyph("A2").expect("a2");
    doc.top_items.push(TopItem::Hieroglyph(a.clone()));
    obs.record_add(a, 1);

    // undo the add
    undo_change(&mut doc, &mut obs).expect("undo");
    assert!(obs.can_redo());
    assert_eq!(doc.top_items.len(), 1);

    // a new change should discard the redo tail
    let b = create_hieroglyph("G17").expect("g17");
    doc.top_items.push(TopItem::Hieroglyph(b.clone()));
    obs.record_add(b, 1);

    assert!(
        !obs.can_redo(),
        "redo tail should be truncated by new change"
    );
    assert!(redo_change(&mut doc, &mut obs).is_err());
    assert_eq!(doc.top_items.len(), 2);
}

#[test]
fn undo_without_history_errors() {
    let mut doc = parse_mdc("A1").expect("parse");
    let mut obs = ChangeObserver::new(100);
    assert!(undo_change(&mut doc, &mut obs).is_err());
    assert!(redo_change(&mut doc, &mut obs).is_err());
}

#[test]
fn document_state_add_remove_undo_redo() {
    let mut state = DocumentState::new();

    add_hieroglyph_with_undo(&mut state, "A1").expect("add A1");
    add_hieroglyph_with_undo(&mut state, "G17").expect("add G17");
    assert_eq!(hieroglyph_count(state.document()), 2);
    assert!(state.can_undo());

    // remove G17
    let id = match state.document().top_items.last() {
        Some(TopItem::Hieroglyph(h)) => h.id,
        _ => panic!("expected hieroglyph"),
    };
    remove_hieroglyph_with_undo(&mut state, &id).expect("remove");
    assert_eq!(hieroglyph_count(state.document()), 1);

    // undo remove -> G17 back
    <DocumentState as DocumentOperations>::undo(&mut state).expect("undo remove");
    assert_eq!(hieroglyph_count(state.document()), 2);
    match state.document().top_items.last() {
        Some(TopItem::Hieroglyph(h)) => assert_eq!(h.sign_code.code, "G17"),
        _ => panic!("expected G17 restored"),
    }

    // undo add G17
    <DocumentState as DocumentOperations>::undo(&mut state).expect("undo add");
    assert_eq!(hieroglyph_count(state.document()), 1);

    // redo add G17
    <DocumentState as DocumentOperations>::redo(&mut state).expect("redo add");
    assert_eq!(hieroglyph_count(state.document()), 2);
}
