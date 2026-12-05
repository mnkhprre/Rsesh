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
