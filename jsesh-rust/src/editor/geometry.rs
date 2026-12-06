//! Where things are in a laid-out text, in CSS pixels (`jsesh-editor` geometry).

use serde::{Deserialize, Serialize};

use crate::model::{HieroglyphicText, TopItem};
use crate::render::text::alphabetic_chars_from_mdc;
use crate::render::view::Rect;
use crate::render::LaidOutText;

/// A rectangle, in pixels, from the top left corner of the picture.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// How the text flows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextFlow {
    pub vertical: bool,
    pub right_to_left: bool,
}

/// Thickness of the cursor, in pixels.
pub const CARET_THICKNESS: f64 = 2.0;

fn scaled_bounds(root_bounds: Rect, x_scale: f64, y_scale: f64, scale: f64) -> Area {
    Area {
        x: root_bounds.x * x_scale * scale,
        y: root_bounds.y * y_scale * scale,
        width: root_bounds.width * x_scale * scale,
        height: root_bounds.height * y_scale * scale,
    }
}

/// The area of each subview of the laid-out root view, in pixels, for quadrats of `cadrat_height` pixels.
pub fn item_areas(laid_out: &LaidOutText<'_>, cadrat_height: f64) -> Vec<Area> {
    let scale = cadrat_height / laid_out.style.geometry.standard_sign_height;
    let root = &laid_out.view;
    (0..root.subviews.len())
        .map(|i| scaled_bounds(root.get_subview_bounds(i), root.x_scale, root.y_scale, scale))
        .collect()
}

/// The area of each `TopItem` in `text`, aligned 1-to-1 with `text.top_items`.
///
/// Multi-character alphabetic runs emit multiple `AlphabeticCharacter` subviews in
/// `build_top_items_into`; this helper unions their bounds into one `Area` so
/// caret and selection indices always match `text.top_items`.
pub fn item_areas_for_text(
    text: &HieroglyphicText,
    laid_out: &LaidOutText<'_>,
    cadrat_height: f64,
) -> Vec<Area> {
    let scale = cadrat_height / laid_out.style.geometry.standard_sign_height;
    let root = &laid_out.view;
    let total_subviews = root.subviews.len();
    let mut subview_idx = 0usize;
    let mut result = Vec::with_capacity(text.top_items.len());

    for item in &text.top_items {
        match item {
            TopItem::AlphabeticText(t) if t.script.as_deref() != Some("+") => {
                let count = alphabetic_chars_from_mdc(
                    t.script.as_deref().unwrap_or("l"),
                    &t.text,
                    t.state,
                )
                .len();
                let mut combined: Option<Rect> = None;
                for _ in 0..count {
                    if subview_idx < total_subviews {
                        let b = root.get_subview_bounds(subview_idx);
                        combined = Some(match combined {
                            None => b,
                            Some(acc) => acc.union(b),
                        });
                        subview_idx += 1;
                    }
                }
                let area = match combined {
                    Some(rect) => scaled_bounds(rect, root.x_scale, root.y_scale, scale),
                    None => Area {
                        x: 0.0,
                        y: 0.0,
                        width: 0.0,
                        height: 0.0,
                    },
                };
                result.push(area);
            }
            TopItem::Other => {
                result.push(Area {
                    x: 0.0,
                    y: 0.0,
                    width: 0.0,
                    height: 0.0,
                });
            }
            _ => {
                if subview_idx < total_subviews {
                    let b = root.get_subview_bounds(subview_idx);
                    result.push(scaled_bounds(b, root.x_scale, root.y_scale, scale));
                    subview_idx += 1;
                } else {
                    result.push(Area {
                        x: 0.0,
                        y: 0.0,
                        width: 0.0,
                        height: 0.0,
                    });
                }
            }
        }
    }
    result
}

/// The cursor position (a number of top items) closest to a point of the picture:
/// before or after the nearest quadrat.
pub fn position_at(areas: &[Area], x: f64, y: f64, flow: TextFlow) -> usize {
    if areas.is_empty() {
        return 0;
    }
    let mut best = 0usize;
    let mut best_distance = f64::INFINITY;
    for (i, a) in areas.iter().enumerate() {
        let dx = (a.x - x).max(0.0).max(x - (a.x + a.width));
        let dy = (a.y - y).max(0.0).max(y - (a.y + a.height));
        // Being on the right line matters more than being near the quadrat.
        let distance = if flow.vertical {
            dx * 4.0 + dy
        } else {
            dy * 4.0 + dx
        };
        if distance < best_distance {
            best_distance = distance;
            best = i;
        }
    }
    let a = areas[best];
    let after = if flow.vertical {
        y > a.y + a.height / 2.0
    } else if flow.right_to_left {
        x < a.x + a.width / 2.0
    } else {
        x > a.x + a.width / 2.0
    };
    if after {
        best + 1
    } else {
        best
    }
}

/// The area of the cursor when it stands after `caret` top items.
///
/// `cadrat_height` is the height of a quadrat in pixels; `origin` is where the text
/// starts (the margin) in pixels, used when the text is empty.
pub fn caret_area(
    areas: &[Area],
    caret: usize,
    flow: TextFlow,
    cadrat_height: f64,
    origin: f64,
) -> Area {
    let size = cadrat_height;
    let thickness = CARET_THICKNESS;
    let next = areas.get(caret).copied();
    let last = caret.checked_sub(1).and_then(|idx| areas.get(idx).copied());
    let Some(a) = next.or(last) else {
        return if flow.vertical {
            Area {
                x: origin,
                y: origin,
                width: size,
                height: thickness,
            }
        } else {
            Area {
                x: origin,
                y: origin,
                width: thickness,
                height: size,
            }
        };
    };

    if flow.vertical {
        return Area {
            x: a.x,
            y: if next.is_some() {
                a.y - thickness
            } else {
                a.y + a.height
            },
            width: a.width.max(size / 2.0),
            height: thickness,
        };
    }

    let start_side = next.is_some();
    // In right-to-left lines, the start of an item is its right side.
    let x = if start_side != flow.right_to_left {
        a.x - thickness
    } else {
        a.x + a.width
    };
    Area {
        x,
        y: a.y,
        width: thickness,
        height: a.height.max(size / 2.0),
    }
}
