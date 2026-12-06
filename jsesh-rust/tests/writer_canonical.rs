//! Faz 2 canonical `MdCModelWriter` + round-trip.

use jsesh_rust::{parse_mdc, to_mdc, to_mdc_document, TopItem};

fn hieroglyphs(doc: &jsesh_rust::HieroglyphicText) -> Vec<String> {
    doc.top_items
        .iter()
        .filter_map(|i| match i {
            TopItem::Hieroglyph(h) => Some(h.sign_code.code.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn canonical_breaks_tabs_and_text() {
    let doc = parse_mdc("A1 ! A2 !! N35 ?12 {l0,100} +l hello +s").expect("parse");
    let out = to_mdc(&doc);
    assert!(out.contains('!'), "{out}");
    assert!(out.contains("!!"), "{out}");
    assert!(out.contains("?12"), "{out}");
    assert!(out.contains("{l0,100}"), "{out}");
    assert!(out.contains("+l hello +s"), "{out}");
}

#[test]
fn round_trip_preserves_signs_and_breaks() {
    let src = "A1 A2 G17 ! N35 !! A1";
    let doc = parse_mdc(src).expect("parse");
    let out = to_mdc(&doc);
    let re = parse_mdc(&out).expect("re-parse");
    assert_eq!(hieroglyphs(&re), vec!["A1", "A2", "G17", "N35", "A1"]);
    assert!(re.top_items.iter().any(|i| matches!(i, TopItem::LineBreak(_))));
    assert!(re.top_items.iter().any(|i| matches!(i, TopItem::PageBreak(_))));
}

#[test]
fn round_trip_preserves_sign_modifiers() {
    let doc = parse_mdc(r"A1\R270 A1\shading").expect("parse");
    let out = to_mdc(&doc);
    assert!(out.contains(r"A1\R270"), "{out}");
    assert!(out.contains(r"A1\shading"), "{out}");
    let re = parse_mdc(&out).expect("re-parse");
    let mods = re
        .top_items
        .iter()
        .filter_map(|i| match i {
            TopItem::Hieroglyph(h) => Some(h.modifiers.len()),
            _ => None,
        })
        .sum::<usize>();
    assert_eq!(mods, 2);
}

#[test]
fn round_trip_preserves_cadrat_shading_digits() {
    let ast = jsesh_rust::parse_document("A1#1234").expect("parse");
    let doc = jsesh_rust::AstModelBuilder::new().build(&ast);
    let out = to_mdc(&doc);
    assert!(out.contains("#1234"), "{out}");
    let re_ast = jsesh_rust::parse_document(&out).expect("re-parse");
    let re = jsesh_rust::AstModelBuilder::new().build(&re_ast);
    assert_eq!(to_mdc(&re), out);
}

#[test]
fn round_trip_preserves_absolute_group_positions_and_scale() {
    let source = r"[&{{0,575,69}}**n{{139,0,120}}**a{{156,641,94}}**&]";
    let doc = parse_mdc(source).expect("parse");
    let out = to_mdc(&doc);
    assert_eq!(out, source);
    let re = parse_mdc(&out).expect("re-parse");
    assert_eq!(to_mdc(&re), out);
}

#[test]
fn round_trip_preserves_word_and_sentence_endings() {
    let doc = parse_mdc(r"A1\R90_-A2__-A3").expect("parse");
    let out = to_mdc(&doc);
    assert_eq!(out, r"A1\R90_-A2__-A3");

    let reparsed = parse_mdc(&out).expect("re-parse");
    let endings: Vec<_> = reparsed
        .top_items
        .iter()
        .filter_map(|item| match item {
            TopItem::Hieroglyph(h) => Some(h.ending_code),
            _ => None,
        })
        .collect();
    assert_eq!(
        endings,
        vec![
            jsesh_rust::ModelWordEnding::WordEnd,
            jsesh_rust::ModelWordEnding::SentenceEnd,
            jsesh_rust::ModelWordEnding::None,
        ]
    );
}

#[test]
fn running_annotations_preserve_size_and_fill_options() {
    let doc = parse_mdc("%haplography[size=250]-%lacuna[size=fill]-%haplography").expect("parse");
    let annotations: Vec<_> = doc
        .top_items
        .iter()
        .filter_map(|item| match item {
            TopItem::RunningAnnotation(annotation) => Some(annotation),
            _ => None,
        })
        .collect();
    assert_eq!(annotations.len(), 3);
    assert_eq!(annotations[0].percent, 250);
    assert!(!annotations[0].fill);
    assert!(annotations[1].fill);
    assert_eq!(annotations[2].percent, 100);
    assert!(!annotations[2].fill);
    assert_eq!(
        to_mdc(&doc),
        "%haplography[size=250]-%lacuna[size=fill]-%haplography[size=100]"
    );
}

#[test]
fn cartouche_types_write_their_manuel_de_codage_codes() {
    let cases = [
        ("<-A1->", "<-A1->"),
        ("<S-A1->", "<S-A1->"),
        ("<H-A1->", "<H-A1->"),
        ("<F-A1->", "<F-A1->"),
        ("<G-A1->", "<G-A1->"),
        ("<s1-A1-s2>", "<S-A1->"),
        ("<h1-A1-h2>", "<H-A1->"),
        ("<f1-A1-f2>", "<F-A1->"),
        ("<g1-A1-g2>", "<G-A1->"),
        ("<s0-A1-s2>", "<s0-A1-s2>"),
    ];

    for (source, expected) in cases {
        let ast = jsesh_rust::parse_document(source).expect("parse cartouche");
        let doc = jsesh_rust::AstModelBuilder::new().build(&ast);
        let output = to_mdc(&doc);
        assert_eq!(output.replace(' ', ""), expected);
        jsesh_rust::parse_document(&output).expect("re-parse cartouche");
    }
}

#[test]
fn dynamic_tabs_preserve_index_and_cell_alignment() {
    let doc = parse_mdc("%tab[n=3,align=end]-%tab[align=center]-%tab").expect("parse");
    let tabs: Vec<_> = doc
        .top_items
        .iter()
        .filter_map(|item| match item {
            TopItem::Tab(tab) => Some(tab),
            _ => None,
        })
        .collect();
    assert_eq!(tabs.len(), 3);
    assert_eq!(tabs[0].index, 3);
    assert_eq!(tabs[0].alignment, jsesh_rust::LineAlignment::End);
    assert_eq!(tabs[1].alignment, jsesh_rust::LineAlignment::Center);
    assert_eq!(tabs[2], &jsesh_rust::DynamicTab::default());
    assert_eq!(to_mdc(&doc), "%tab[n=3,align=end]-%tab[align=center]-%tab");
}

#[test]
fn structural_writer_preserves_complex_ligature_groups() {
    let ast = jsesh_rust::parse_document("A1^^^A2&&&A3").expect("parse AST");
    let doc = jsesh_rust::AstModelBuilder::new().build(&ast);
    let out = to_mdc(&doc);
    assert!(out.contains("A1^^^A2&&&A3"), "{out}");

    let reparsed = jsesh_rust::parse_document(&out).expect("re-parse MdC");
    let item = &reparsed.top_items.items[0];
    let jsesh_rust::AstTopItem::Cadrat(cadrat) = item else {
        panic!("expected Cadrat, got {item:?}");
    };
    assert!(matches!(
        cadrat.h_boxes[0].elements[0],
        jsesh_rust::AstInnerGroup::ComplexLigature(_)
    ));
}

#[test]
fn structural_writer_preserves_zone_parameters() {
    let ast = jsesh_rust::parse_document(
        "%zone[name=note,layout=columns,dir=rl,linegap=12,linegap=37,scale=50,width=120,height=80,tabgap=5,separator=2,frame,fill=no,fill=yes](A1)",
    )
    .expect("parse AST");
    let doc = jsesh_rust::AstModelBuilder::new().build(&ast);
    let out = to_mdc(&doc);
    assert_eq!(
        out,
        "%zone[name=note,layout=columns,dir=rl,linegap=37,scale=50,width=120,height=80,tabgap=5,separator=2,frame,fill=yes](A1)"
    );

    let reparsed = parse_mdc(&out).expect("re-parse MdC");
    let TopItem::Zone(zone) = &reparsed.top_items[0] else {
        panic!("expected Zone");
    };
    assert_eq!(zone.properties.scale, Some(50));
    assert_eq!(zone.properties.layout_settings.len(), 3);
    assert!(zone.properties.frame);
    assert!(zone.properties.fill);
}

#[test]
fn to_mdc_document_emits_header_and_body() {
    let doc = parse_mdc("A1 A2").expect("parse");
    let out = to_mdc_document(&doc);
    assert!(out.starts_with("++JSesh_Info 2.0 +s"), "{out}");
    assert!(out.ends_with("A1_-A2"), "{out}");
    assert!(!out.contains("\n+s "), "{out}");
    let re = parse_mdc(&out).expect("re-parse document");
    assert_eq!(hieroglyphs(&re), vec!["A1", "A2"]);
}

#[test]
fn state_toggles_round_trip_across_breaks_and_zones() {
    let ast = jsesh_rust::parse_document(
        "$r-A1-#b-A2-$b-A3-#e-A4 ! $r-A5-%zone(A6)",
    )
    .expect("parse AST");
    let doc = jsesh_rust::AstModelBuilder::new().build(&ast);
    let out = to_mdc(&doc);
    assert_eq!(
        out,
        "$r-A1-#b-A2-#e-$b-#b-A3-#e-A4-!\n$r-A5-$b-%zone($r-A6$b-)"
    );

    let reparsed = jsesh_rust::AstModelBuilder::new()
        .build(&jsesh_rust::parse_document(&out).expect("re-parse"));
    let states: Vec<_> = reparsed
        .top_items
        .iter()
        .filter_map(|item| match item {
            TopItem::Hieroglyph(h) => Some(h.state),
            _ => None,
        })
        .collect();
    assert_eq!(
        states,
        vec![
            jsesh_rust::TopItemState {
                is_red: true,
                is_shaded: false
            },
            jsesh_rust::TopItemState {
                is_red: true,
                is_shaded: true
            },
            jsesh_rust::TopItemState {
                is_red: false,
                is_shaded: true
            },
            jsesh_rust::TopItemState {
                is_red: false,
                is_shaded: false
            },
            jsesh_rust::TopItemState {
                is_red: true,
                is_shaded: false
            },
        ]
    );
    let TopItem::Zone(zone) = reparsed.top_items.last().expect("zone") else {
        panic!("expected Zone");
    };
    assert!(zone.content.items[0].state().is_red);
}

#[test]
fn hrules_breaks_cartouche_fill_superscript_and_legacy_codes_round_trip() {
    let ast = jsesh_rust::parse_document(
        "{L15,85}-!=150%[align=center] !![align=end] <-A1->[fill]-|a\\-b\\\\-J1-Ff2-`",
    )
    .expect("parse AST");
    let doc = jsesh_rust::AstModelBuilder::new().build(&ast);
    let out = to_mdc(&doc);
    assert_eq!(
        out,
        "{L15,85}-!=150%[align=center]\n!![align=end]\n<-A1->[fill]-|a\\-b\\\\-Aa1-V49A-Ff1"
    );

    let reparsed = jsesh_rust::AstModelBuilder::new()
        .build(&jsesh_rust::parse_document(&out).expect("re-parse"));
    assert_eq!(to_mdc(&reparsed), out);
}
