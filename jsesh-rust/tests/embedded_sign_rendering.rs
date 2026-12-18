//! Embedded-sign rendering data, compared with the output of Java JSesh's
//! `EmbeddedSignShapes.renderingData` for the same SVG files (Java 26 on
//! x86_64, with and without `-XX:-UseLibmIntrinsic`: both give the same
//! strings for these files).
//!
//! These strings are written, base64-encoded, in `.gly` headers: they must
//! be the same byte for byte.

use jsesh_rust::embedded_signs::rendering_json_from_svg;

fn check(svg: &str, java: &str) {
    assert_eq!(rendering_json_from_svg(svg.as_bytes()).unwrap(), java);
}

#[test]
fn ring_stroke() {
    check(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape"><path d="M0,0 A 5 5 0 1 1 10 0 A 5 5 0 1 1 0 0Z" fill="none" stroke="black" stroke-width="1.5"/></svg>"##,
        r##"{"w":11.5,"h":11.5,"d":"M 5.75 1.5001  C 6.2385 1.5258 8.3915 2.4176 8.7551 2.7449  L 8.7551 2.7449  C 9.0824 3.1085 9.9742 5.2615 9.9999 5.75  L 9.9999 5.75  C 9.9742 6.2385 9.0824 8.3915 8.7551 8.7551  L 8.7551 8.7551  C 8.3915 9.0824 6.2385 9.9742 5.75 9.9999  L 5.75 9.9999  C 5.2615 9.9742 3.1085 9.0824 2.7449 8.7551  L 2.7449 8.7551  C 2.4176 8.3915 1.5258 6.2385 1.5001 5.75  L 1.5001 5.75  C 1.5258 5.2615 2.4176 3.1085 2.7449 2.7449  L 2.7449 2.7449  C 3.1085 2.4176 5.2615 1.5258 5.75 1.5001  Z  M 5.75 9.9999  C 5.75 9.9999 5.75 9.9999 5.75 9.9999  L 5.75 9.9999  C 5.75 9.9999 5.75 9.9999 5.75 9.9999  Z  M 5.75 0  C 5.7291 0 5.7087 0.0005 5.689 0.0014  L 5.689 0.0014  C 4.8546 0.0376 2.3439 1.0776 1.7282 1.642  L 1.7282 1.642  C 1.7137 1.6553 1.6989 1.6693 1.6841 1.6841  C 1.6693 1.6989 1.6553 1.7137 1.642 1.7282  L 1.642 1.7282  C 1.0776 2.3439 0.0376 4.8546 0.0014 5.689  L 0.0014 5.689  C 0.0005 5.7087 0 5.7291 0 5.75  L 0 5.75  C 0 5.7709 0.0005 5.7913 0.0014 5.811  L 0.0014 5.811  C 0.0376 6.6454 1.0776 9.1561 1.642 9.7718  L 1.642 9.7718  C 1.6553 9.7863 1.6693 9.8011 1.6841 9.8159  C 1.6989 9.8307 1.7137 9.8447 1.7282 9.858  L 1.7282 9.858  C 2.3439 10.4224 4.8546 11.4624 5.689 11.4986  L 5.689 11.4986  C 5.7087 11.4995 5.7291 11.5 5.75 11.5  C 5.7709 11.5 5.7913 11.4995 5.811 11.4986  L 5.811 11.4986  C 6.6454 11.4624 9.1561 10.4224 9.7718 9.858  L 9.7718 9.858  C 9.7863 9.8447 9.8011 9.8307 9.8159 9.8159  L 9.8159 9.8159  C 9.8307 9.8011 9.8447 9.7863 9.858 9.7718  L 9.858 9.7718  C 10.4224 9.1561 11.4624 6.6454 11.4986 5.811  L 11.4986 5.811  C 11.4995 5.7913 11.5 5.7709 11.5 5.75  C 11.5 5.7291 11.4995 5.7087 11.4986 5.689  L 11.4986 5.689  C 11.4624 4.8546 10.4224 2.3439 9.858 1.7282  L 9.858 1.7282  C 9.8447 1.7137 9.8307 1.6989 9.8159 1.6841  L 9.8159 1.6841  C 9.8011 1.6693 9.7863 1.6553 9.7718 1.642  L 9.7718 1.642  C 9.1561 1.0776 6.6454 0.0376 5.811 0.0014  L 5.811 0.0014  C 5.7913 0.0005 5.7709 0 5.75 0  Z","zones":[[-3.9082,5.75,2.875,2.875,"ec"],null,null]}"##,
    );
}

#[test]
fn white_curves() {
    check(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape"><path d="M 0 0 L 10 0 L 10 12 L 0 12 Z"/><path d="m 2 2 c 1 3 3 3 4 0 s 2 -3 3 0 q 1 4 -4 6 t -2 1 z" fill="#ffffff"/></svg>"##,
        r##"{"w":10,"h":12,"d":"M 2.9747 8.823  L 2.9747 8.823  L 3 9  Q 2 9.3333 1.8889 9.3333  Q 1.7514 9.3333 2.9747 8.823  Q 2.9747 8.823 2.9747 8.823  Z  M 0 0  L 0 12  L 10 12  L 10 0  L 8 0  C 8.3333 0.3333 8.6667 1 9 2  Q 10 6 5 8  Q 3.7288 8.5085 2.9747 8.823  L 2.9747 8.823  L 2 2  L 2 2  C 2.5 3.5 3.25 4.25 4 4.25  C 4.75 4.25 5.5 3.5 6 2  C 6.3333 1 6.6667 0.3333 7 0  Z","zones":[[-3.5156,6,2.5,3,"ec"],null,null]}"##,
    );
}

#[test]
fn zones() {
    check(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape"><polygon points="0,0 9,0 9,7 0,7"/><rect id="zone1" x="1" y="2" width="3" height="4" inkscape:label="gravity:tb"/><a xlink:title="zone2"><rect x="5" y="1" width="2" height="2" label="foo:bar; gravity:se"/></a></svg>"##,
        r##"{"w":9,"h":7,"d":"M 0 0  L 0 7  L 9 7  L 9 0  Z","zones":[[1,2,3,4,"cb"],[5,1,2,2,"ec"],null]}"##,
    );
}

#[test]
fn big_stroked() {
    check(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape"><g style="fill:#000000;stroke:#000;stroke-width:12px"><path d="M 0 0 H 700 V 900 h -300 v -400 L 0 900 Z"/></g></svg>"##,
        r##"{"w":7.12,"h":9.2049,"d":"M 0.06 0  L 0 0  L 0 0.06  L 0 9.06  L 0 9.2049  L 0.1024 9.1024  L 0.1024 9.1024  L 4 5.2049  L 4 5.2049  L 4 9.06  L 4 9.12  L 7.06 9.12  L 7.12 9.12  L 7.12 9.06  L 7.12 0.06  L 7.12 0  Z","zones":[[-2.7813,4.6024,1.78,2.3012,"ec"],null,null]}"##,
    );
}

#[test]
fn error() {
    check(
        r##"<svg xmlns="http://www.w3.org/2000/svg"><path d="M 0 0 L 4 0 L 2 3 Z"/><path d="M 1 1 L 2"/></svg>"##,
        r##"{"w":14,"h":14,"d":"M 0 0  L 14 0  L 14 14  L 0 14  L 0 0  Z","zones":[[-4.5391,7,3.5,3.5,"ec"],null,null]}"##,
    );
}

#[test]
fn numbers() {
    check(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape"><path d="M 1.5.5 l 3e0,0 l -1 2.25 z M 10 10 1e1 12 9 13" stroke="black" stroke-width="0.3"/></svg>"##,
        r##"{"w":8.984,"h":12.8621,"d":"M 0 0  L 0.2219 0.2497  L 2.2219 2.4997  L 2.3766 2.6736  L 2.4711 2.4609  L 3.4711 0.2109  L 3.5648 0  Z  M 8.684 9.5  L 8.684 9.65  L 8.684 10.1  L 7.9401 12.3318  L 7.728 12.5439  L 7.6219 12.65  L 7.834 12.8621  L 7.9401 12.7561  L 8.9401 11.7561  L 8.984 11.7121  L 8.984 11.65  L 8.984 9.65  L 8.984 9.5  Z","zones":[[-0.0351,6.4311,4.492,4.2874,"ec"],[4.5973,0,4.492,5.1449,"st"],[0,6.833,6.5976,12.167,"cb"]]}"##,
    );
}
