//! Drawing of philological bracket symbols read as signs (`[[`, `]]`, `[&`, ...):
//! faithful Rust port of `jsesh.render.elements.SpecialSymbolDrawer` and
//! `jsesh-js/packages/core/src/render/symbols.ts`.

use crate::render::glyphs::{EDITOR_MARKUP_HEIGHT, PARENTHESIS_STROKE_WIDTH, SPECIAL_SYMBOL_WIDTH};
use crate::render::path::{path_bounds, rotation, transform_path, translation, PathSegment};
use crate::render::svg_writer::num;

struct CombinedPath {
    actual: Vec<PathSegment>,
    bounding: Option<Vec<PathSegment>>,
}

fn own(actual: Vec<PathSegment>) -> CombinedPath {
    CombinedPath {
        actual,
        bounding: None,
    }
}

fn rect_path(w: f64, h: f64) -> Vec<PathSegment> {
    vec![
        PathSegment::MoveTo(0.0, 0.0),
        PathSegment::LineTo(w, 0.0),
        PathSegment::LineTo(w, h),
        PathSegment::LineTo(0.0, h),
        PathSegment::LineTo(0.0, 0.0),
    ]
}

fn superfluous(w: f64, h: f64, s: f64, open: bool) -> Vec<PathSegment> {
    let hs = s * 0.5;
    let cy = h * 0.5;
    let pw = w - hs;
    if open {
        vec![
            PathSegment::MoveTo(pw, hs),
            PathSegment::CubicTo(hs, hs, pw, cy, hs, cy),
            PathSegment::MoveTo(hs, cy),
            PathSegment::CubicTo(pw, cy, hs, h - hs, pw, h - hs),
        ]
    } else {
        vec![
            PathSegment::MoveTo(hs, hs),
            PathSegment::CubicTo(w - hs, hs, hs, cy, w - hs, cy),
            PathSegment::MoveTo(w - hs, cy),
            PathSegment::CubicTo(hs, cy, w - hs, h - hs, hs, h - hs),
        ]
    }
}

fn build_parts(code: &str, w: f64, h: f64) -> Vec<(CombinedPath, f64)> {
    let s = PARENTHESIS_STROKE_WIDTH;
    match code {
        "[[" => vec![(
            own(vec![
                PathSegment::MoveTo(w - s * 0.5, s * 0.5),
                PathSegment::LineTo(s * 0.5, s * 0.5),
                PathSegment::LineTo(s * 0.5, h - s * 0.5),
                PathSegment::LineTo(w - s * 0.5, h - s * 0.5),
            ]),
            1.0,
        )],
        "]]" => vec![(
            own(vec![
                PathSegment::MoveTo(s * 0.5, s * 0.5),
                PathSegment::LineTo(w - s * 0.5, s * 0.5),
                PathSegment::LineTo(w - s * 0.5, h - s * 0.5),
                PathSegment::LineTo(s * 0.5, h - s * 0.5),
            ]),
            1.0,
        )],
        "[?" => vec![(
            own(vec![
                PathSegment::MoveTo(w, s * 0.5),
                PathSegment::LineTo(s * 0.5, s * 0.5),
                PathSegment::LineTo(s * 0.5, h * 0.5),
            ]),
            1.0,
        )],
        "?]" => vec![(
            own(vec![
                PathSegment::MoveTo(s * 0.5, s * 0.5),
                PathSegment::LineTo(w - s * 0.5, s * 0.5),
                PathSegment::LineTo(w - s * 0.5, h * 0.5),
            ]),
            1.0,
        )],
        "[&" => vec![(
            own(vec![
                PathSegment::MoveTo(w - s * 0.5, s * 0.5),
                PathSegment::LineTo(s * 0.5, h * 0.5),
                PathSegment::LineTo(w - s * 0.5, h - s * 0.5),
            ]),
            1.0,
        )],
        "&]" => vec![(
            own(vec![
                PathSegment::MoveTo(s * 0.5, s * 0.5),
                PathSegment::LineTo(w - s * 0.5, h * 0.5),
                PathSegment::LineTo(s * 0.5, h - s * 0.5),
            ]),
            1.0,
        )],
        "[{" => {
            let full = superfluous(w, h, s, true);
            vec![
                (
                    CombinedPath {
                        actual: full[0..2].to_vec(),
                        bounding: Some(full.clone()),
                    },
                    1.0,
                ),
                (
                    CombinedPath {
                        actual: full[2..4].to_vec(),
                        bounding: Some(full),
                    },
                    1.0,
                ),
            ]
        }
        "}]" => {
            let full = superfluous(w, h, s, false);
            vec![
                (
                    CombinedPath {
                        actual: full[0..2].to_vec(),
                        bounding: Some(full.clone()),
                    },
                    1.0,
                ),
                (
                    CombinedPath {
                        actual: full[2..4].to_vec(),
                        bounding: Some(full),
                    },
                    1.0,
                ),
            ]
        }
        "[\"" => {
            let x = w * 0.5 + s;
            let v_start = 3.0 * s;
            vec![
                (
                    own(vec![
                        PathSegment::MoveTo(w - s * 0.5, s * 0.5),
                        PathSegment::LineTo(s * 0.5, s * 0.5),
                        PathSegment::LineTo(s * 0.5, h - s * 0.5),
                        PathSegment::LineTo(w - s * 0.5, h - s * 0.5),
                    ]),
                    1.0,
                ),
                (
                    CombinedPath {
                        actual: vec![
                            PathSegment::MoveTo(x, v_start),
                            PathSegment::LineTo(x, h - v_start),
                        ],
                        bounding: Some(rect_path(w, h)),
                    },
                    0.75,
                ),
            ]
        }
        "\"]" => {
            let x = w - (w * 0.5 + s);
            let v_start = 3.0 * s;
            vec![
                (
                    own(vec![
                        PathSegment::MoveTo(s * 0.5, s * 0.5),
                        PathSegment::LineTo(w - s * 0.5, s * 0.5),
                        PathSegment::LineTo(w - s * 0.5, h - s * 0.5),
                        PathSegment::LineTo(s * 0.5, h - s * 0.5),
                    ]),
                    1.0,
                ),
                (
                    CombinedPath {
                        actual: vec![
                            PathSegment::MoveTo(x, v_start),
                            PathSegment::LineTo(x, h - v_start),
                        ],
                        bounding: Some(rect_path(w, h)),
                    },
                    0.75,
                ),
            ]
        }
        "['" | "']" => vec![(
            CombinedPath {
                actual: vec![
                    PathSegment::MoveTo(w * 0.5, s * 0.5),
                    PathSegment::LineTo(w * 0.5, h / 3.0),
                ],
                bounding: Some(rect_path(w, h)),
            },
            1.0,
        )],
        "[(" => vec![(
            own(vec![
                PathSegment::MoveTo(w - s * 0.5, s * 0.5),
                PathSegment::CubicTo(0.0, 0.0, 0.0, h - s * 0.5, w - s * 0.5, h - s * 0.5),
            ]),
            1.0,
        )],
        ")]" => vec![(
            own(vec![
                PathSegment::MoveTo(s * 0.5, s * 0.5),
                PathSegment::CubicTo(w, s * 0.5, w, h - s * 0.5, s * 0.5, h - s * 0.5),
            ]),
            1.0,
        )],
        _ => Vec::new(),
    }
}

pub fn draw_special_symbol(
    code: &str,
    angle: f64,
    width: f64,
    height: f64,
    x_scale: f64,
    y_scale: f64,
    color: &str,
) -> String {
    let (bw, bh) = if angle == 0.0 {
        (width, height)
    } else {
        (SPECIAL_SYMBOL_WIDTH * x_scale, EDITOR_MARKUP_HEIGHT * y_scale)
    };
    let mut out = String::new();
    for (combined, factor) in build_parts(code, bw, bh) {
        let stroke = PARENTHESIS_STROKE_WIDTH * factor;
        let path = if angle == 0.0 {
            combined.actual
        } else {
            let m = rotation(angle);
            let actual = transform_path(&combined.actual, m);
            let bounds = match combined.bounding {
                Some(b) => path_bounds(&transform_path(&b, m)),
                None => path_bounds(&actual),
            };
            transform_path(
                &actual,
                translation(-bounds.min_x() + stroke * 0.5, -bounds.min_y() + stroke * 0.5),
            )
        };
        let d = segments_to_d(&path);
        out.push_str(&format!(
            r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="{}" stroke-linecap="square" stroke-miterlimit="10"/>"#,
            num(stroke)
        ));
    }
    out
}

fn segments_to_d(segs: &[PathSegment]) -> String {
    let mut out = String::new();
    for seg in segs {
        match *seg {
            PathSegment::MoveTo(x, y) => {
                out.push('M');
                out.push_str(&num(x));
                out.push(' ');
                out.push_str(&num(y));
            }
            PathSegment::LineTo(x, y) => {
                out.push('L');
                out.push_str(&num(x));
                out.push(' ');
                out.push_str(&num(y));
            }
            PathSegment::QuadTo(x1, y1, x2, y2) => {
                out.push('Q');
                out.push_str(&num(x1));
                out.push(' ');
                out.push_str(&num(y1));
                out.push(' ');
                out.push_str(&num(x2));
                out.push(' ');
                out.push_str(&num(y2));
            }
            PathSegment::CubicTo(x1, y1, x2, y2, x3, y3) => {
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
            PathSegment::Close => out.push('Z'),
        }
    }
    out
}
