//! Tests for the literal MdC parser layer (scanner + AST + recursive-descent
//! parser), which must not depend on the document model.

use jsesh_rust::parser::{
    parse_document, AstDocument, AstInnerGroup, AstTopItem, MdcLexer, MdcSymbolCode, SignSubType,
};

fn hieroglyph_codes(ast: &AstDocument) -> Vec<String> {
    let mut codes = Vec::new();
    for item in &ast.top_items.items {
        if let AstTopItem::Cadrat(cadrat) = item {
            for hbox in &cadrat.h_boxes {
                for element in &hbox.elements {
                    collect_codes(element, &mut codes);
                }
            }
        }
    }
    codes
}

fn collect_codes(group: &AstInnerGroup, codes: &mut Vec<String>) {
    match group {
        AstInnerGroup::Hieroglyph(h) => codes.push(h.code.clone()),
        AstInnerGroup::Cartouche(c) => collect_basic_codes(&c.content.items, codes),
        AstInnerGroup::Ligature(l) => codes.extend(l.hieroglyphs.iter().map(|h| h.code.clone())),
        AstInnerGroup::AbsoluteGroup(g) => {
            codes.extend(g.hieroglyphs.iter().map(|h| h.code.clone()))
        }
        AstInnerGroup::Overwrite(o) => {
            codes.push(o.first.code.clone());
            codes.push(o.second.code.clone());
        }
        AstInnerGroup::SubCadrat(s) => collect_basic_codes(&s.content.items, codes),
        AstInnerGroup::Philology(p) => collect_basic_codes(&p.content.items, codes),
        AstInnerGroup::Insert(i) => {
            collect_basic_codes(&i.first_items.items, codes);
            collect_basic_codes(&i.second_items.items, codes);
        }
        AstInnerGroup::Stack(s) => {
            collect_basic_codes(&s.first_items.items, codes);
            collect_basic_codes(&s.second_items.items, codes);
        }
        AstInnerGroup::Kerning(_) => {}
        AstInnerGroup::ComplexLigature(c) => {
            if let Some(before) = &c.before_group {
                collect_codes(before, codes);
            }
            codes.push(c.hieroglyph.code.clone());
            if let Some(after) = &c.after_group {
                collect_codes(after, codes);
            }
        }
    }
}

fn collect_basic_codes(items: &[jsesh_rust::parser::AstBasicItem], codes: &mut Vec<String>) {
    for item in items {
        if let jsesh_rust::parser::AstBasicItem::Cadrat(cadrat) = item {
            for hbox in &cadrat.h_boxes {
                for element in &hbox.elements {
                    collect_codes(element, codes);
                }
            }
        }
    }
}

fn first_element(item: &AstTopItem) -> &AstInnerGroup {
    match item {
        AstTopItem::Cadrat(cadrat) => &cadrat.h_boxes[0].elements[0],
        other => panic!("expected a cadrat, got {other:?}"),
    }
}

#[test]
fn scanner_emits_signs_separators_and_breaks() {
    let mut lexer = MdcLexer::new("A1 A2 - G17 !! N35");
    lexer.philology_as_signs = true;
    let symbols: Vec<_> = std::iter::from_fn(|| lexer.next_symbol()).collect();

    let codes: Vec<_> = symbols
        .iter()
        .filter(|s| s.code == MdcSymbolCode::Hieroglyph)
        .map(|s| s.text.as_str())
        .collect();
    assert_eq!(codes, ["A1", "A2", "G17", "N35"]);
    assert!(symbols.iter().any(|s| s.code == MdcSymbolCode::Separator));
    assert!(symbols.iter().any(|s| s.code == MdcSymbolCode::PageEnd));
}

#[test]
fn parser_builds_ast_with_modifiers_and_word_ends() {
    let ast = parse_document(r"A1\shading - B2\R270").expect("parse");
    let codes = hieroglyph_codes(&ast);
    assert_eq!(codes, ["A1", "B2"]);

    let first = match &ast.top_items.items[0] {
        AstTopItem::Cadrat(cadrat) => match &cadrat.h_boxes[0].elements[0] {
            AstInnerGroup::Hieroglyph(h) => h,
            other => panic!("expected hieroglyph, got {other:?}"),
        },
        other => panic!("expected cadrat, got {other:?}"),
    };
    assert_eq!(first.modifiers.modifiers.len(), 1);
    assert_eq!(first.modifiers.modifiers[0].name, "shading");

    let second = match &ast.top_items.items[1] {
        AstTopItem::Cadrat(cadrat) => match &cadrat.h_boxes[0].elements[0] {
            AstInnerGroup::Hieroglyph(h) => h,
            other => panic!("expected hieroglyph, got {other:?}"),
        },
        other => panic!("expected cadrat, got {other:?}"),
    };
    assert_eq!(second.modifiers.modifiers[0].name, "R");
    assert_eq!(second.modifiers.modifiers[0].value, Some(270));
}

#[test]
fn parser_handles_line_and_page_breaks() {
    let ast = parse_document("A1 ! A2 !! A3").expect("parse");
    assert!(ast
        .top_items
        .items
        .iter()
        .any(|i| matches!(i, AstTopItem::LineBreak(_))));
    assert!(ast
        .top_items
        .items
        .iter()
        .any(|i| matches!(i, AstTopItem::PageBreak(_))));
}

#[test]
fn parser_parses_zone_insert_stack_and_ligatures() {
    let ast =
        parse_document("%zone[name=top](%insert[dir=e](A1,B2) %stack(A1,A2) A1&A2 A1^^A2&&&A3)")
            .expect("parse");

    let zone = match &ast.top_items.items[0] {
        AstTopItem::Zone(zone) => zone,
        other => panic!("expected zone, got {other:?}"),
    };
    assert_eq!(
        zone.options.option_string("name", None).as_deref(),
        Some("top")
    );
    assert_eq!(zone.list.items.len(), 4);
    assert!(matches!(
        first_element(&zone.list.items[0]),
        AstInnerGroup::Insert(_)
    ));
    assert!(matches!(
        first_element(&zone.list.items[1]),
        AstInnerGroup::Stack(_)
    ));
    assert!(matches!(
        first_element(&zone.list.items[2]),
        AstInnerGroup::Ligature(_)
    ));
    assert!(matches!(
        first_element(&zone.list.items[3]),
        AstInnerGroup::ComplexLigature(_)
    ));
}

#[test]
fn parser_reads_cartouche_type_and_parts() {
    let ast = parse_document("<s1 A1 s2>").expect("cartouche");
    let cartouche = match first_element(&ast.top_items.items[0]) {
        AstInnerGroup::Cartouche(c) => c,
        other => panic!("expected cartouche, got {other:?}"),
    };
    assert_eq!(
        cartouche.cartouche_type as u8,
        jsesh_rust::parser::AstCartoucheType::Serekh as u8
    );
    assert_eq!(cartouche.start_part as u8, 1);
    assert_eq!(cartouche.end_part as u8, 2);
    let codes = hieroglyph_codes(&ast);
    assert_eq!(codes, ["A1"]);
}

#[test]
fn parser_reads_plain_old_cartouche() {
    let ast = parse_document("<A1>").expect("cartouche");
    let cartouche = match first_element(&ast.top_items.items[0]) {
        AstInnerGroup::Cartouche(c) => c,
        other => panic!("expected cartouche, got {other:?}"),
    };
    assert_eq!(
        cartouche.cartouche_type as u8,
        jsesh_rust::parser::AstCartoucheType::Cartouche as u8
    );
    assert_eq!(hieroglyph_codes(&ast), ["A1"]);
}

#[test]
fn parser_keeps_sign_subtype() {
    let ast = parse_document(r#""hello" A1"#).expect("parse");
    let first = match first_element(&ast.top_items.items[0]) {
        AstInnerGroup::Hieroglyph(h) => h,
        other => panic!("expected hieroglyph, got {other:?}"),
    };
    assert!(matches!(
        first.sign_type,
        SignSubType::Plain(jsesh_rust::parser::PlainSignSubType::SmallText)
    ));
}

#[test]
fn parser_reports_position_aware_errors() {
    let error = parse_document("A1 (").expect_err("unbalanced group");
    assert_eq!(error.char_pos, 4);
    assert_eq!(error.line, 0);
    assert_eq!(error.token, "");
}
