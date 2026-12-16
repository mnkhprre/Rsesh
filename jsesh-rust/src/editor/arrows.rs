//! Cursor movement policies for arrow keys (`jsesh.ui.editor.arrows.ArrowKeyPolicy`).

use serde::{Deserialize, Serialize};

/// What a policy needs to know about the text being edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArrowContext {
    pub is_right_to_left: bool,
    pub is_vertical: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArrowDirection {
    #[default]
    Ltr,
    Rtl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArrowOrientation {
    #[default]
    Horizontal,
    Vertical,
}

/// What an arrow key does, in logical terms (`ArrowKeyMode.Command`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArrowCommand {
    /// Next stop in the text (or in the column, in vertical text).
    Next,
    /// Previous stop in the text (or in the column, in vertical text).
    Previous,
    /// First stop of the next line (or of the next column, in vertical text).
    NextLine,
    /// First stop of the previous line (or column).
    PreviousLine,
}

/// How arrow keys move the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ArrowKeyPolicy {
    /// Arrows follow the screen (RTL swaps Left/Right; vertical also enables Up/Down).
    Visual,
    /// Arrows follow a fixed direction/orientation regardless of text properties.
    Logical {
        #[serde(default)]
        direction: ArrowDirection,
        #[serde(default)]
        orientation: ArrowOrientation,
    },
}

impl Default for ArrowKeyPolicy {
    fn default() -> Self {
        Self::Logical {
            direction: ArrowDirection::Ltr,
            orientation: ArrowOrientation::Horizontal,
        }
    }
}

impl ArrowKeyPolicy {
    pub fn visual() -> Self {
        Self::Visual
    }

    pub fn logical(direction: ArrowDirection, orientation: ArrowOrientation) -> Self {
        Self::Logical {
            direction,
            orientation,
        }
    }

    /// What `key` does, according to the policy and the text being edited.
    ///
    /// Visual arrows follow the screen: in horizontal text Left/Right move in
    /// the line and Up/Down change line; in vertical text Up/Down move in the
    /// column and Left/Right change column, the direction deciding which side
    /// the next column is on.
    pub fn resolve(&self, key: &str, context: &ArrowContext) -> Option<ArrowCommand> {
        let ltr = !context.is_right_to_left;
        match self {
            Self::Visual => match key {
                "ArrowRight" if context.is_vertical => Some(if ltr {
                    ArrowCommand::NextLine
                } else {
                    ArrowCommand::PreviousLine
                }),
                "ArrowLeft" if context.is_vertical => Some(if ltr {
                    ArrowCommand::PreviousLine
                } else {
                    ArrowCommand::NextLine
                }),
                "ArrowRight" => Some(if ltr {
                    ArrowCommand::Next
                } else {
                    ArrowCommand::Previous
                }),
                "ArrowLeft" => Some(if ltr {
                    ArrowCommand::Previous
                } else {
                    ArrowCommand::Next
                }),
                "ArrowDown" if context.is_vertical => Some(ArrowCommand::Next),
                "ArrowUp" if context.is_vertical => Some(ArrowCommand::Previous),
                "ArrowDown" => Some(ArrowCommand::NextLine),
                "ArrowUp" => Some(ArrowCommand::PreviousLine),
                _ => None,
            },
            Self::Logical {
                direction,
                orientation,
            } => {
                let ltr = *direction == ArrowDirection::Ltr;
                match orientation {
                    ArrowOrientation::Horizontal => match key {
                        "ArrowRight" => Some(if ltr {
                            ArrowCommand::Next
                        } else {
                            ArrowCommand::Previous
                        }),
                        "ArrowLeft" => Some(if ltr {
                            ArrowCommand::Previous
                        } else {
                            ArrowCommand::Next
                        }),
                        "ArrowDown" => Some(ArrowCommand::NextLine),
                        "ArrowUp" => Some(ArrowCommand::PreviousLine),
                        _ => None,
                    },
                    ArrowOrientation::Vertical => match key {
                        "ArrowDown" => Some(ArrowCommand::Next),
                        "ArrowUp" => Some(ArrowCommand::Previous),
                        "ArrowRight" => Some(if ltr {
                            ArrowCommand::NextLine
                        } else {
                            ArrowCommand::PreviousLine
                        }),
                        "ArrowLeft" => Some(if ltr {
                            ArrowCommand::PreviousLine
                        } else {
                            ArrowCommand::NextLine
                        }),
                        _ => None,
                    },
                }
            }
        }
    }

    /// Whether a word-level Left/Right arrow press moves logically forward
    /// (`WordMoves` / `ArrowKeyMode.isWordMoveForward` / `VisualArrowKeyPolicy`).
    pub fn is_word_move_forward(&self, left_key: bool, context: &ArrowContext) -> bool {
        match self {
            Self::Visual => left_key != !context.is_right_to_left,
            Self::Logical { direction, .. } => left_key != (*direction == ArrowDirection::Ltr),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve_all(policy: ArrowKeyPolicy, context: ArrowContext) -> [Option<ArrowCommand>; 4] {
        [
            policy.resolve("ArrowRight", &context),
            policy.resolve("ArrowLeft", &context),
            policy.resolve("ArrowDown", &context),
            policy.resolve("ArrowUp", &context),
        ]
    }

    #[test]
    fn logical_resolution_matches_the_direction_and_orientation() {
        use ArrowCommand::*;
        let cases = [
            (ArrowDirection::Ltr, ArrowOrientation::Horizontal, [Next, Previous, NextLine, PreviousLine]),
            (ArrowDirection::Rtl, ArrowOrientation::Horizontal, [Previous, Next, NextLine, PreviousLine]),
            (ArrowDirection::Ltr, ArrowOrientation::Vertical, [NextLine, PreviousLine, Next, Previous]),
            (ArrowDirection::Rtl, ArrowOrientation::Vertical, [PreviousLine, NextLine, Next, Previous]),
        ];
        for (direction, orientation, expected) in cases {
            let policy = ArrowKeyPolicy::logical(direction, orientation);
            let got = resolve_all(policy, ArrowContext::default());
            assert_eq!(got, expected.map(Some), "{direction:?} {orientation:?}");
        }
    }

    #[test]
    fn visual_resolution_follows_the_screen() {
        use ArrowCommand::*;
        let ltr = ArrowContext::default();
        let rtl = ArrowContext {
            is_right_to_left: true,
            is_vertical: false,
        };
        let ltr_columns = ArrowContext {
            is_right_to_left: false,
            is_vertical: true,
        };
        let rtl_columns = ArrowContext {
            is_right_to_left: true,
            is_vertical: true,
        };
        let policy = ArrowKeyPolicy::visual();
        assert_eq!(
            resolve_all(policy, ltr),
            [Some(Next), Some(Previous), Some(NextLine), Some(PreviousLine)]
        );
        assert_eq!(
            resolve_all(policy, rtl),
            [Some(Previous), Some(Next), Some(NextLine), Some(PreviousLine)]
        );
        assert_eq!(
            resolve_all(policy, ltr_columns),
            [Some(NextLine), Some(PreviousLine), Some(Next), Some(Previous)]
        );
        assert_eq!(
            resolve_all(policy, rtl_columns),
            [Some(PreviousLine), Some(NextLine), Some(Next), Some(Previous)]
        );
    }

    #[test]
    fn non_arrow_keys_are_not_resolved() {
        assert_eq!(
            ArrowKeyPolicy::default().resolve("Home", &ArrowContext::default()),
            None
        );
    }

    #[test]
    fn word_move_direction_matches_visual_and_logical_policies() {
        let ltr = ArrowContext::default();
        let rtl = ArrowContext {
            is_right_to_left: true,
            is_vertical: false,
        };
        let visual = ArrowKeyPolicy::visual();
        assert!(visual.is_word_move_forward(false, &ltr));
        assert!(!visual.is_word_move_forward(true, &ltr));
        assert!(visual.is_word_move_forward(true, &rtl));
        assert!(!visual.is_word_move_forward(false, &rtl));

        let logical_rtl = ArrowKeyPolicy::logical(ArrowDirection::Rtl, ArrowOrientation::Vertical);
        assert!(logical_rtl.is_word_move_forward(true, &ltr));
        assert!(!logical_rtl.is_word_move_forward(false, &ltr));
    }
}
