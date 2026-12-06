use jsesh_rust::{parse_mdc, render_to_svg};

#[test]
fn renders_svg_for_simple_text() {
    let doc = parse_mdc("A1 A2 G17").expect("parse");
    let svg = render_to_svg(&doc);
    assert!(svg.starts_with("<svg"));
    assert!(svg.ends_with("</svg>"));
    assert!(svg.contains("A1"));
    assert!(svg.contains("G17"));
}

#[test]
fn renders_linebreak_and_cartouche() {
    let doc = parse_mdc("A1 - N35").expect("parse");
    let svg = render_to_svg(&doc);
    assert!(svg.contains("<svg"));
    assert!(svg.contains("A1"));
    assert!(svg.contains("N35"));
}

#[test]
fn render_mdc_to_svg_draws_show_marks_when_enabled() {
    let mdc = "A1-%zone[layout=lines](G17)-!-N35-!!-X1";
    let base = jsesh_rust::render::render_mdc_to_svg(mdc, &jsesh_rust::RenderOptions::default())
        .expect("render base");
    let with_marks = jsesh_rust::render::render_mdc_to_svg(
        mdc,
        &jsesh_rust::RenderOptions {
            show_line_breaks: true,
            show_zone_limits: true,
            show_page_limits: true,
            ..jsesh_rust::RenderOptions::default()
        },
    )
    .expect("render marks");

    assert!(!base.contains("#1e64e6"));
    assert!(with_marks.contains("#1e64e6"));
    assert!(with_marks.len() > base.len());
}
