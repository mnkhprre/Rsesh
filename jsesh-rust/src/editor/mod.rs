//! Editor state machine, arrow policies, geometry, dynamic tabs, and AST mutations.

pub mod arrows;
pub mod geometry;
pub mod mutations;
pub mod session;
pub mod tabs;

pub use arrows::{
    ArrowCommand, ArrowContext, ArrowDirection, ArrowKeyPolicy, ArrowOrientation,
};
pub use geometry::{
    area_around_for_text, area_around_for_view, caret_area, caret_area_for_path,
    caret_area_for_path_with_view, caret_boxes_for_path, caret_boxes_for_path_with_view,
    cursor_lines_for_path, cursor_lines_for_path_with_view, item_areas, item_areas_for_scope,
    item_areas_for_scope_with_view, item_areas_for_text, point_in_areas,
    point_in_selection_for_view, position_at, position_at_for_text, position_at_for_view,
    selection_boxes_for_session, selection_boxes_for_view, Area, CaretLine, TextFlow,
    CARET_THICKNESS,
};
pub use mutations::{
    apply_reverse_sign, apply_rotation_angle, apply_shading_mask, apply_sign_shading_mask,
    apply_sign_size, cancel_choice_of_insertion, cartouche_fill_at_caret, center_target_group,
    change_insertion_enlargement_with_glyphs, current_zone_params, edit_current_zone_params,
    edit_target_group_mdc, explode_target_group, find_in_document, find_in_document_with_options,
    group_as_insertion, group_as_insertion_with_glyphs, has_insertion_before_caret,
    legacy_ligature, ligature_elements, move_to_parent_zone, number_sign_ids,
    paint_selection_color, parse_group_for_visual_editor,
    parse_group_for_visual_editor_with_options,
    prepare_choice_of_insertion_with_glyphs, select_current_zone, select_insertion,
    select_insertion_direction, selected_mdc, serialize_group_from_visual_editor,
    set_cartouche_fill_at_caret, set_current_line_mdc, set_word_ending, shade_zone,
    stack_target_group, strip_sign_ids, target_group_mdc, toggle_fill_tab_cell, toggle_grammar,
    toggle_sign_modifier, unwrap_current_zone, wrap_selection_in_cartouche,
    wrap_selection_in_philology, FindOutcome, GroupEditorSign, InsertionChoice,
    InsertionSessionState, MutationOutcome, ZoneParametersPayload, MAX_INSERTION_ENLARGEMENT,
};
pub use session::{
    active_scope_prefix, canonicalize_path, collect_all_stops, increment_line_number,
    is_cadrat_groupable, item_mdc, resolve_scope_items, resolve_scope_items_mut, CaretGranularity,
    CartoucheFillState, DocumentLoadOutcome, EditorChange, EditorOptions, EditorSession,
    EditorState, InputMode, KeyInput, PossibilityProvider,
};
pub use tabs::{
    edit_tab_line, line_bounds, move_tab_in_line, set_tab_alignment_in_line, tab_near_caret,
    TabLineEdit,
};
