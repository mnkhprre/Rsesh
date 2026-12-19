//! The editor lays the text out again after each edit, reusing the views of
//! the top items the edit left unchanged (`lay_out_model_reusing`), and draws
//! only what can be seen (`RenderOptions::visible_region`). These tests check
//! that both give the same picture as a fresh layout of the whole text.

use jsesh_rust::editor::EditorSession;
use jsesh_rust::render::layout::TopItemViewReuse;
use jsesh_rust::render::style::JSeshStyle;
use jsesh_rust::render::text::InstalledTextMeasurer;
use jsesh_rust::render::view::{MDCView, Rect};
use jsesh_rust::{draw_laid_out_text, lay_out_model, lay_out_model_reusing, RenderOptions};

fn corpus_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/jsesh-texts")
}

/// Every `step`-th text of the corpus, in name order.
fn sample_texts(step: usize) -> Vec<std::path::PathBuf> {
    let mut files: Vec<_> = std::fs::read_dir(corpus_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "gly"))
        .collect();
    files.sort();
    files.into_iter().step_by(step).collect()
}

fn options(region: Option<Rect>) -> RenderOptions<'static> {
    RenderOptions {
        cadrat_height: Some(45.0),
        id_prefix: Some("e".into()),
        visible_region: region,
        ..RenderOptions::default()
    }
}

fn fresh_svg(session: &EditorSession, style: &JSeshStyle) -> String {
    let glyphs = jsesh_rust::render::default_glyph_provider();
    let laid = lay_out_model(session.text(), style.clone(), glyphs, &InstalledTextMeasurer).unwrap();
    draw_laid_out_text(&laid, &options(None))
}

/// Lays the text out reusing `previous`, checks that the picture is the one a
/// fresh layout gives, and returns what the next layout can reuse.
fn check_reused(
    session: &EditorSession,
    style: &JSeshStyle,
    previous: Option<(MDCView, TopItemViewReuse)>,
    what: &str,
) -> (MDCView, TopItemViewReuse) {
    let glyphs = jsesh_rust::render::default_glyph_provider();
    let (laid, reuse) = lay_out_model_reusing(
        session.text(),
        style.clone(),
        glyphs,
        &InstalledTextMeasurer,
        previous,
    )
    .unwrap();
    let reused = draw_laid_out_text(&laid, &options(None));
    assert!(reused == fresh_svg(session, style), "reused layout differs after {what}");
    (laid.view, reuse)
}

type Edit = (&'static str, fn(&mut EditorSession));

fn edits() -> Vec<Edit> {
    vec![
        ("a sign at the end", |s| {
            s.move_key("End", false);
            s.insert_sign("A1");
        }),
        ("a line break", |s| {
            s.insert_new_line();
        }),
        ("a sign at the start", |s| {
            s.move_key("Home", false);
            s.insert_sign("G17");
        }),
        ("a group", |s| {
            s.insert_sign("N35");
            s.group(":");
        }),
        ("a backspace", |s| {
            s.backspace();
        }),
        ("a sign further down", |s| {
            for _ in 0..3 {
                s.move_key("ArrowDown", false);
            }
            s.insert_sign("D21");
        }),
        ("red", |s| {
            s.move_key("ArrowLeft", true);
            s.toggle_red();
        }),
        ("a cartouche", |s| {
            s.insert_mdc("<-ra-mn-xpr->");
        }),
        ("a delete", |s| {
            s.move_key("ArrowLeft", false);
            s.delete();
        }),
        ("an undo", |s| {
            s.undo();
        }),
        ("an undo of everything", |s| {
            while s.undo().is_some() {}
        }),
    ]
}

#[test]
fn reusing_views_gives_the_picture_of_a_fresh_layout() {
    let style = JSeshStyle::default();
    for path in sample_texts(16) {
        let doc = jsesh_rust::read_gly_bytes_with_name(
            &std::fs::read(&path).unwrap(),
            path.to_str(),
        );
        let mut session = EditorSession::new();
        session.set_text(doc.text, false);
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let mut previous = Some(check_reused(&session, &style, None, &name));
        for (what, edit) in edits() {
            edit(&mut session);
            previous = Some(check_reused(&session, &style, previous, &format!("{what} in {name}")));
        }
    }
}

#[test]
fn a_change_of_style_is_not_reused() {
    let mut session = EditorSession::new();
    session.set_mdc("A1-G17-!-N35:N35-<-ra->", false);
    let style = JSeshStyle::default();
    let previous = check_reused(&session, &style, None, "the first layout");
    let mut other = style.clone();
    other.geometry.small_skip *= 3.0;
    check_reused(&session, &other, Some(previous), "a change of style");
}

#[test]
fn drawing_the_visible_region_keeps_the_size_and_the_items_seen() {
    let path = corpus_dir().join("P. Harris I_02_Thebes.gly");
    let doc = jsesh_rust::read_gly_bytes_with_name(&std::fs::read(&path).unwrap(), path.to_str());
    let glyphs = jsesh_rust::render::default_glyph_provider();
    let laid = lay_out_model(&doc.text, JSeshStyle::default(), glyphs, &InstalledTextMeasurer).unwrap();
    let whole = draw_laid_out_text(&laid, &options(None));

    let everything = Rect::new(-10.0, -10.0, laid.view.width + 20.0, laid.view.height + 20.0);
    assert_eq!(draw_laid_out_text(&laid, &options(Some(everything))), whole);

    let top = Rect::new(0.0, 0.0, laid.view.width, 200.0);
    let part = draw_laid_out_text(&laid, &options(Some(top)));
    let header = |svg: &str| svg[..svg.find('>').unwrap()].to_string();
    assert_eq!(header(&part), header(&whole), "the picture keeps the size of the text");
    assert!(part.len() * 10 < whole.len(), "only the top of the text is drawn");
}
