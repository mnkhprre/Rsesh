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

/// How arrow keys move the cursor: +1 forward, -1 backward, or `None` if ignored.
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

    pub fn step(&self, key: &str, context: &ArrowContext) -> Option<i32> {
        match self {
            Self::Visual => match key {
                "ArrowRight" => Some(if context.is_right_to_left { -1 } else { 1 }),
                "ArrowLeft" => Some(if context.is_right_to_left { 1 } else { -1 }),
                "ArrowDown" if context.is_vertical => Some(1),
                "ArrowUp" if context.is_vertical => Some(-1),
                _ => None,
            },
            Self::Logical {
                direction,
                orientation,
            } => {
                let forward = match direction {
                    ArrowDirection::Ltr => 1,
                    ArrowDirection::Rtl => -1,
                };
                match orientation {
                    ArrowOrientation::Horizontal => match key {
                        "ArrowRight" => Some(forward),
                        "ArrowLeft" => Some(-forward),
                        _ => None,
                    },
                    ArrowOrientation::Vertical => match key {
                        "ArrowDown" => Some(1),
                        "ArrowUp" => Some(-1),
                        _ => None,
                    },
                }
            }
        }
    }
}
