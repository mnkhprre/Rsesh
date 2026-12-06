//! Editor state machine, arrow policies, geometry, dynamic tabs, and AST mutations.

pub mod arrows;
pub mod geometry;
pub mod mutations;
pub mod session;
pub mod tabs;

pub use arrows::{ArrowContext, ArrowDirection, ArrowKeyPolicy, ArrowOrientation};
pub use geometry::{
    caret_area, item_areas, item_areas_for_text, position_at, Area, TextFlow, CARET_THICKNESS,
};
pub use mutations::{
    apply_reverse_sign, apply_rotation_angle, apply_shading_mask, apply_sign_size,
    center_target_group, edit_target_group_mdc, explode_target_group, find_in_document,
    find_in_document_with_options, legacy_ligature, number_sign_ids, paint_selection_color,
    parse_group_for_visual_editor, selected_mdc, serialize_group_from_visual_editor,
    set_word_ending, stack_target_group, strip_sign_ids, target_group_mdc, toggle_fill_tab_cell,
    toggle_grammar, toggle_sign_modifier, wrap_selection_in_cartouche,
    wrap_selection_in_philology, FindOutcome, GroupEditorSign, MutationOutcome,
};
pub use session::{
    is_cadrat_groupable, item_mdc, EditorChange, EditorOptions, EditorSession, EditorState,
    InputMode, KeyInput, PossibilityProvider,
};
pub use tabs::{
    edit_tab_line, line_bounds, move_tab_in_line, set_tab_alignment_in_line, tab_near_caret,
    TabLineEdit,
};
