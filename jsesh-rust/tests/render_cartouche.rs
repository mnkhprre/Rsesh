use jsesh_rust::{
    render_to_svg, Cartouche, CartoucheKind, CartouchePart, CartoucheType, Hieroglyph,
    HieroglyphPosition, HieroglyphSubType, HieroglyphicText, ManuelDeCodage, ModelMetadata,
    TextOrientation, TopItem, TopItemState,
};

#[test]
fn renders_cartouche_frame() {
    let inner_h = Hieroglyph {
        id: uuid::Uuid::new_v4(),
        sign_code: ManuelDeCodage::parse("N5").unwrap(),
        sub_type: HieroglyphSubType::Regular,
        is_mdc_code: true,
        orientation: TextOrientation::Horizontal,
        size: 1.0,
        in_ligature: false,
        is_grammar: false,
        position: HieroglyphPosition::Absolute { x: 0.0, y: 0.0 },
        modifiers: vec![],
        ending_code: jsesh_rust::ModelWordEnding::None,
        state: TopItemState::default(),
    };
    let inner = HieroglyphicText {
        top_items: vec![TopItem::Hieroglyph(inner_h)],
        metadata: ModelMetadata::default(),
    };
    let doc = HieroglyphicText {
        top_items: vec![TopItem::Cartouche(Cartouche {
            id: uuid::Uuid::new_v4(),
            text: inner,
            orientation: TextOrientation::Horizontal,
            decoration: None,
            kind: CartoucheKind::Normal,
            cartouche_type: CartoucheType::Cartouche,
            start_part: CartouchePart::First,
            end_part: CartouchePart::Second,
            fill: false,
            state: TopItemState::default(),
        })],
        metadata: ModelMetadata::default(),
    };
    let svg = render_to_svg(&doc);
    assert!(svg.contains("N5"));
    assert!(svg.contains("<path"));
}
