//! Drawing of the philological brackets read as signs (`[[`, `[&`, ...).
//! Port of `jsesh-js/packages/core/src/render/symbols.ts`.

use crate::render::glyph_drawer::{
    EDITOR_MARKUP_HEIGHT, PARENTHESIS_STROKE_WIDTH, SPECIAL_SYMBOL_WIDTH,
};
use crate::render::path::{path_bounds, rotation, transform_path, PathSegment};
use crate::render::svg_writer::num;

struct CombinedPath {
    actual: Vec<PathSegment>,
    bounding: Option<Vec<PathSegment>>,
}

type ShapeBuilder = fn(f64, f64, f64) -> CombinedPath;

fn rectangle(width: f64, height: f64) -> Vec<PathSegment> {
    vec![
        PathSegment::M(0.0, 0.0),
        PathSegment::L(width, 0.0),
        PathSegment::L(width, height),
        PathSegment::L(0.0, height),
        PathSegment::L(0.0, 0.0),
    ]
}

fn own(actual: Vec<PathSegment>) -> CombinedPath {
    CombinedPath {
        actual,
        bounding: None,
    }
}

fn open_erased(w: f64, h: f64, s: f64) -> CombinedPath {
    own(vec![
        PathSegment::M(w - s / 2.0, s / 2.0),
        PathSegment::L(s / 2.0, s / 2.0),
        PathSegment::L(s / 2.0, h - s / 2.0),
        PathSegment::L(w - s / 2.0, h - s / 2.0),
    ])
}

fn close_erased(w: f64, h: f64, s: f64) -> CombinedPath {
    own(vec![
        PathSegment::M(s / 2.0, s / 2.0),
        PathSegment::L(w - s / 2.0, s / 2.0),
        PathSegment::L(w - s / 2.0, h - s / 2.0),
        PathSegment::L(s / 2.0, h - s / 2.0),
    ])
}

fn open_dubious(w: f64, h: f64, s: f64) -> CombinedPath {
    own(vec![
        PathSegment::M(w, s / 2.0),
        PathSegment::L(s / 2.0, s / 2.0),
        PathSegment::L(s / 2.0, h / 2.0),
    ])
}

fn close_dubious(w: f64, h: f64, s: f64) -> CombinedPath {
    own(vec![
        PathSegment::M(s / 2.0, s / 2.0),
        PathSegment::L(w - s / 2.0, s / 2.0),
        PathSegment::L(w - s / 2.0, h / 2.0),
    ])
}

fn open_editor_addition(w: f64, h: f64, s: f64) -> CombinedPath {
    own(vec![
        PathSegment::M(w - s / 2.0, s / 2.0),
        PathSegment::L(s / 2.0, h / 2.0),
        PathSegment::L(w - s / 2.0, h - s / 2.0),
    ])
}

fn close_editor_addition(w: f64, h: f64, s: f64) -> CombinedPath {
    own(vec![
        PathSegment::M(s / 2.0, s / 2.0),
        PathSegment::L(w - s / 2.0, h / 2.0),
        PathSegment::L(s / 2.0, h - s / 2.0),
    ])
}

fn open_minor_addition(w: f64, h: f64, s: f64) -> CombinedPath {
    own(vec![
        PathSegment::M(w - s / 2.0, s / 2.0),
        PathSegment::C(0.0, 0.0, 0.0, h - s / 2.0, w - s / 2.0, h - s / 2.0),
    ])
}

fn close_minor_addition(w: f64, h: f64, s: f64) -> CombinedPath {
    own(vec![
        PathSegment::M(s / 2.0, s / 2.0),
        PathSegment::C(w, s / 2.0, w, h - s / 2.0, s / 2.0, h - s / 2.0),
    ])
}

fn scribe_addition(w: f64, h: f64, s: f64) -> CombinedPath {
    CombinedPath {
        actual: vec![
            PathSegment::M(w / 2.0, s / 2.0),
            PathSegment::L(w / 2.0, h / 3.0),
        ],
        bounding: Some(rectangle(w, h)),
    }
}

fn superfluous_path(w: f64, h: f64, s: f64, open: bool) -> Vec<PathSegment> {
    let hs = s / 2.0;
    let cy = h / 2.0;
    let pw = w - hs;
    if open {
        vec![
            PathSegment::M(pw, hs),
            PathSegment::C(hs, hs, pw, cy, hs, cy),
            PathSegment::M(hs, cy),
            PathSegment::C(pw, cy, hs, h - hs, pw, h - hs),
        ]
    } else {
        vec![
            PathSegment::M(hs, hs),
            PathSegment::C(w - hs, hs, hs, cy, w - hs, cy),
            PathSegment::M(w - hs, cy),
            PathSegment::C(hs, cy, w - hs, h - hs, hs, h - hs),
        ]
    }
}

fn open_superfluous_top(w: f64, h: f64, s: f64) -> CombinedPath {
    let p = superfluous_path(w, h, s, true);
    CombinedPath {
        actual: p[0..2].to_vec(),
        bounding: Some(p),
    }
}

fn open_superfluous_bottom(w: f64, h: f64, s: f64) -> CombinedPath {
    let p = superfluous_path(w, h, s, true);
    CombinedPath {
        actual: p[2..].to_vec(),
        bounding: Some(p),
    }
}

fn close_superfluous_top(w: f64, h: f64, s: f64) -> CombinedPath {
    let p = superfluous_path(w, h, s, false);
    CombinedPath {
        actual: p[0..2].to_vec(),
        bounding: Some(p),
    }
}

fn close_superfluous_bottom(w: f64, h: f64, s: f64) -> CombinedPath {
    let p = superfluous_path(w, h, s, false);
    CombinedPath {
        actual: p[2..].to_vec(),
        bounding: Some(p),
    }
}

fn prev_readable_open_line(w: f64, h: f64, _s: f64) -> CombinedPath {
    let h_start = w / 2.0 + PARENTHESIS_STROKE_WIDTH;
    let v_start = 3.0 * PARENTHESIS_STROKE_WIDTH;
    CombinedPath {
        actual: vec![
            PathSegment::M(h_start, v_start),
            PathSegment::L(h_start, h - v_start),
        ],
        bounding: Some(rectangle(w, h)),
    }
}

fn prev_readable_close_line(w: f64, h: f64, _s: f64) -> CombinedPath {
    let h_start = w / 2.0 + PARENTHESIS_STROKE_WIDTH;
    let v_start = 3.0 * PARENTHESIS_STROKE_WIDTH;
    let x = w - h_start;
    CombinedPath {
        actual: vec![PathSegment::M(x, v_start), PathSegment::L(x, h - v_start)],
        bounding: Some(rectangle(w, h)),
    }
}

fn symbol_builders(code: &str) -> &'static [(ShapeBuilder, f64)] {
    match code {
        "[[" => &[(open_erased, 1.0)],
        "]]" => &[(close_erased, 1.0)],
        "[?" => &[(open_dubious, 1.0)],
        "?]" => &[(close_dubious, 1.0)],
        "[&" => &[(open_editor_addition, 1.0)],
        "&]" => &[(close_editor_addition, 1.0)],
        "[{" => &[(open_superfluous_top, 1.0), (open_superfluous_bottom, 1.0)],
        "}]" => &[(close_superfluous_top, 1.0), (close_superfluous_bottom, 1.0)],
        "[\"" => &[(open_erased, 1.0), (prev_readable_open_line, 0.75)],
        "\"]" => &[(close_erased, 1.0), (prev_readable_close_line, 0.75)],
        "['" => &[(scribe_addition, 1.0)],
        "']" => &[(scribe_addition, 1.0)],
        "[(" => &[(open_minor_addition, 1.0)],
        ")]" => &[(close_minor_addition, 1.0)],
        _ => &[],
    }
}

fn format_path_segments(segments: &[PathSegment]) -> String {
    let mut out = String::new();
    for seg in segments {
        match *seg {
            PathSegment::M(x, y) => {
                out.push('M');
                out.push_str(&num(x));
                out.push(' ');
                out.push_str(&num(y));
            }
            PathSegment::L(x, y) => {
                out.push('L');
                out.push_str(&num(x));
                out.push(' ');
                out.push_str(&num(y));
            }
            PathSegment::Q(x1, y1, x2, y2) => {
                out.push('Q');
                out.push_str(&num(x1));
                out.push(' ');
                out.push_str(&num(y1));
                out.push(' ');
                out.push_str(&num(x2));
                out.push(' ');
                out.push_str(&num(y2));
            }
            PathSegment::C(x1, y1, x2, y2, x3, y3) => {
                out.push('C');
                out.push_str(&num(x1));
                out.push(' ');
                out.push_str(&num(y1));
                out.push(' ');
                out.push_str(&num(x2));
                out.push(' ');
                out.push_str(&num(y2));
                out.push(' ');
                out.push_str(&num(x3));
                out.push(' ');
                out.push_str(&num(y3));
            }
            PathSegment::Z => out.push('Z'),
        }
    }
    out
}

pub fn special_symbol_strokes(
    code: &str,
    angle: i32,
    width: f64,
    height: f64,
    x_scale: f64,
    y_scale: f64,
) -> Vec<(Vec<PathSegment>, f64)> {
    let mut strokes = Vec::new();
    for &(builder, factor) in symbol_builders(code) {
        let stroke = PARENTHESIS_STROKE_WIDTH * factor;
        let path = if angle == 0 {
            builder(width, height, stroke).actual
        } else {
            let combined = builder(
                SPECIAL_SYMBOL_WIDTH * x_scale,
                EDITOR_MARKUP_HEIGHT * y_scale,
                stroke,
            );
            let m = rotation(angle as f64);
            let actual = transform_path(&combined.actual, m);
            let bounds = match &combined.bounding {
                None => path_bounds(&actual),
                Some(b) => path_bounds(&transform_path(b, m)),
            };
            transform_path(
                &actual,
                [
                    1.0,
                    0.0,
                    0.0,
                    1.0,
                    -bounds.min_x() + stroke / 2.0,
                    -bounds.min_y() + stroke / 2.0,
                ],
            )
        };
        strokes.push((path, stroke));
    }
    strokes
}

pub fn draw_special_symbol(
    code: &str,
    angle: i32,
    width: f64,
    height: f64,
    x_scale: f64,
    y_scale: f64,
    color: &str,
) -> String {
    let mut result = String::new();
    for (path, stroke) in special_symbol_strokes(code, angle, width, height, x_scale, y_scale) {
        let d = format_path_segments(&path);
        result.push_str(&format!(
            r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="{}" stroke-linecap="square" stroke-miterlimit="10"/>"#,
            num(stroke)
        ));
    }
    result
}
