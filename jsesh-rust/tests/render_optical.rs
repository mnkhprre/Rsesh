use jsesh_rust::mdcreader::parse_mdc_structural;
use jsesh_rust::model::TextDirection;
use jsesh_rust::render::default_glyph_provider;
use jsesh_rust::render::insert::{
    enlarged_frame, fit_insertion, has_kerning, rect_outline, FitRequest, HorizontalSide, Kerner,
    ShapeMask, VerticalSide,
};
use jsesh_rust::render::lay_out_model;
use jsesh_rust::render::path::IDENTITY;
use jsesh_rust::render::style::JSeshStyle;
use jsesh_rust::render::text::ApproximateTextMeasurer;
use jsesh_rust::render::view::Rect;
use jsesh_rust::shared_vocabulary::KerningAxis;

#[test]
fn shape_mask_and_optical_insertion_place_sign_inside_empty_pocket() {
    // L-shaped target leaving bottom-right pocket empty
    let frame = Rect::new(0.0, 0.0, 20.0, 20.0);
    let top_bar = rect_outline(Rect::new(0.0, 0.0, 20.0, 6.0), IDENTITY);
    let left_bar = rect_outline(Rect::new(0.0, 6.0, 6.0, 14.0), IDENTITY);
    let target = [top_bar, left_bar];

    let mut mask = ShapeMask::new(frame, 32);
    for outline in &target {
        mask.fill(outline, IDENTITY);
    }
    let dilated = mask.dilate(1);
    assert!(dilated.overlap(&mask) > 0);

    let inserted_box = Rect::new(0.0, 0.0, 8.0, 8.0);
    let expanded = enlarged_frame(
        frame,
        inserted_box,
        HorizontalSide::Right,
        VerticalSide::Bottom,
        20.0,
        20.0,
    );
    assert!(expanded.width > frame.width);
    assert!(expanded.height > frame.height);

    let inserted = [rect_outline(inserted_box, IDENTITY)];
    let placement = fit_insertion(
        &FitRequest {
            target: &target,
            frame,
            inserted: &inserted,
            inserted_box,
            horizontal: HorizontalSide::Right,
            vertical: VerticalSide::Bottom,
        },
        32,
        1,
    );
    assert!(placement.fits);
    assert!(placement.translate_x >= 6.0);
    assert!(placement.translate_y >= 6.0);
}

#[test]
fn optical_kerning_and_insertion_pack_real_hieroglyphs_tighter_than_bounding_boxes() {
    let mdc_plain = "G1-A1";
    let mdc_kerned = "G1%hkern A1";
    let mdc_inserted = "%insert[dir=be](G1,X1)";

    let glyphs = default_glyph_provider();
    let measurer = ApproximateTextMeasurer;
    let style = JSeshStyle::default();

    let plain_view = lay_out_model(
        &parse_mdc_structural(mdc_plain).unwrap(),
        style.clone(),
        glyphs,
        &measurer,
    )
    .unwrap();
    let kerned_view = lay_out_model(
        &parse_mdc_structural(mdc_kerned).unwrap(),
        style.clone(),
        glyphs,
        &measurer,
    )
    .unwrap();
    let inserted_view = lay_out_model(
        &parse_mdc_structural(mdc_inserted).unwrap(),
        style,
        glyphs,
        &measurer,
    )
    .unwrap();

    assert!(has_kerning(&kerned_view.view));
    assert!(kerned_view.view.width <= plain_view.view.width);
    assert!(inserted_view.view.width > 0.0 && inserted_view.view.height > 0.0);

    // Direct Kerner check on two child views
    let kerner = Kerner::new(
        &plain_view.drawer,
        plain_view
            .drawer
            .scale_from_font_to_style(&plain_view.style),
        TextDirection::LeftToRight,
    );
    let c0 = &plain_view.view.subviews[0];
    let c1 = &plain_view.view.subviews[1];
    let shift = kerner.shift(std::slice::from_ref(c0), c1, KerningAxis::Horizontal, 2.0);
    assert!(shift >= 0.0);
}
