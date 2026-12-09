use jsesh_rust::palette::{
    MemoryPaletteStorage, PaletteController, PaletteControllerOptions, PaletteStorage,
    PseudoFamily, LAST_USED_KEY, USER_PALETTE_KEY,
};
use jsesh_rust::signs::{create_sign_database, SignDatabase};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

fn controller(initial_family: &str, storage: Arc<MemoryPaletteStorage>) -> PaletteController {
    let database: Arc<dyn SignDatabase> = Arc::from(create_sign_database().expect("sign database"));
    PaletteController::new(
        database,
        PaletteControllerOptions {
            storage: Some(storage),
            initial_family: initial_family.to_string(),
            ..PaletteControllerOptions::default()
        },
    )
    .expect("palette controller")
}

#[test]
fn starts_with_family_tags_and_selection() {
    let mut palette = controller("A", Arc::default());
    let state = palette.state();
    assert_eq!(state.family, "A");
    assert!(state.displayed.contains(&"A1".to_string()));
    assert_eq!(state.tags.first().map(String::as_str), Some("All"));
    assert_eq!(state.tag, "All");
    assert_eq!(state.selected.as_ref(), state.displayed.first());
}

#[test]
fn search_navigation_and_back_match_palette_behavior() {
    let mut palette = controller("A", Arc::default());
    palette.search("nfr");
    assert_eq!(palette.state().family, "");
    assert_eq!(palette.state().selected.as_deref(), Some("F35"));

    palette.search("A1");
    assert_eq!(
        palette.state().displayed.first().map(String::as_str),
        Some("A1")
    );
    assert!(palette.state().displayed.iter().any(|code| code == "A10"));
    palette.select("A2");
    assert!(palette.state().can_go_back);
    palette.back();
    assert_eq!(palette.state().selected.as_deref(), Some("A1"));
}

#[test]
fn filters_tags_and_expands_variant_and_containment_closures() {
    let mut palette = controller("A", Arc::default());
    palette.set_tag("seated").unwrap();
    assert!(palette.state().displayed.contains(&"A1".to_string()));
    palette.select("A1");
    assert!(palette
        .state()
        .info
        .as_ref()
        .unwrap()
        .tags
        .contains(&"seated".to_string()));
    palette.show_variants();
    assert!(palette.state().displayed.contains(&"A1B".to_string()));

    palette.select("O38");
    palette.show_containing();
    assert!(palette.state().displayed.contains(&"A5".to_string()));
}

#[test]
fn persists_user_and_recent_palettes_and_notifies_chosen_listeners() {
    let storage = Arc::new(MemoryPaletteStorage::default());
    let mut palette = controller("A", storage.clone());
    let chosen = Arc::new(Mutex::new(Vec::new()));
    let observed = chosen.clone();
    palette.on_sign_chosen(move |code| observed.lock().unwrap().push(code.to_string()));

    palette.select("A1");
    palette.set_in_user_palette(true, None).unwrap();
    palette.choose(None).unwrap();
    palette.choose(Some("A2")).unwrap();

    assert_eq!(storage.load(USER_PALETTE_KEY).unwrap(), vec!["A1"]);
    assert_eq!(storage.load(LAST_USED_KEY).unwrap(), vec!["A1", "A2"]);
    assert_eq!(*chosen.lock().unwrap(), vec!["A1", "A2"]);
    assert!(palette.state().info.as_ref().unwrap().in_user_palette);

    let mut recent = controller(PseudoFamily::LAST_USED, storage);
    assert_eq!(recent.state().displayed, vec!["A1", "A2"]);

    let mut seeded = controller(
        PseudoFamily::USER_PALETTE,
        Arc::new(MemoryPaletteStorage::with_initial(HashMap::from([(
            USER_PALETTE_KEY.to_string(),
            vec!["A1".to_string()],
        )]))),
    );
    assert_eq!(seeded.state().displayed, vec!["A1"]);
}
