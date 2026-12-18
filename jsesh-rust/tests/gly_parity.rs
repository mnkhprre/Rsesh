use jsesh_rust::document_preferences::{document_preferences_from_map, DocumentPreferences};
use jsesh_rust::editor::{
    explode_target_group, number_sign_ids, strip_sign_ids, EditorSession,
};
use jsesh_rust::embedded_signs::{embedded_signs_from_map, EmbeddedSigns};
use jsesh_rust::mdcreader::MdcDialect;
use jsesh_rust::writer::to_mdc_with_options;
use jsesh_rust::{
    parse_mdc_structural_with_options, prepare_gly_save, read_gly_bytes_with_name, SignIdManager,
    SignIdPolicy,
};

fn numbered_session(mdc: &str, policy: SignIdPolicy) -> EditorSession {
    let mut s = EditorSession::new();
    let mut text = parse_mdc_structural_with_options(mdc, MdcDialect::Jsesh, true).expect("parse");
    let mut manager = SignIdManager::new(policy);
    if policy == SignIdPolicy::Numbered {
        manager.set_from_header(0);
        manager.adopt(&mut text);
    }
    *s.sign_ids_mut() = manager;
    s.set_text(text, false);
    s
}

fn extract_sids(mdc: &str) -> Vec<i32> {
    let mut ids = Vec::new();
    let mut rest = mdc;
    while let Some(pos) = rest.find("\\sid") {
        let after = &rest[pos + 4..];
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(n) = digits.parse::<i32>() {
            ids.push(n);
        }
        rest = after;
    }
    ids
}

fn compact(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

#[test]
fn sign_id_explode_keeps_ids() {
    let mut s = numbered_session("p\\sid2*t\\sid3:pt\\sid4", SignIdPolicy::Numbered);
    s.move_caret(0, false);
    s.move_caret(1, true);
    let out = explode_target_group(&mut s);
    assert!(out.applied);
    assert_eq!(s.state().mdc, "p\\sid2*t\\sid3-pt\\sid4");
    assert_eq!(s.sign_ids().max_id(), 4);
}

#[test]
fn sign_id_insertion_gets_fresh_ids() {
    let mut s = numbered_session("p\\sid2-t\\sid3", SignIdPolicy::Numbered);
    s.move_caret(2, false);
    s.insert_mdc("p\\sid2");
    s.insert_mdc("p\\sid2");
    assert_eq!(s.state().mdc, "p\\sid2-t\\sid3-p\\sid4-p\\sid5");
}

#[test]
fn sign_id_insertion_never_reuses_an_id_after_undo() {
    let mut s = numbered_session("p\\sid2", SignIdPolicy::Numbered);
    s.move_caret(1, false);
    s.insert_mdc("t");
    assert_eq!(s.state().mdc, "p\\sid2-t\\sid3");
    s.undo();
    s.insert_mdc("t");
    assert_eq!(s.state().mdc, "p\\sid2-t\\sid4");
    s.undo();
    s.redo();
    assert_eq!(s.state().mdc, "p\\sid2-t\\sid4");
    assert_eq!(s.sign_ids().max_id(), 4);
}

#[test]
fn sign_id_edited_line_keeps_valid_ids_and_renumbers_the_others() {
    let mut s = numbered_session("p\\sid2-t\\sid3-i\\sid4", SignIdPolicy::Numbered);
    assert!(s.set_mdc("n\\sid2-t\\sid3-t\\sid3-w-i\\sid4", true));
    assert_eq!(s.state().mdc, "n\\sid2-t\\sid3-t\\sid5-w\\sid6-i\\sid4");
}

#[test]
fn sign_id_of_another_place_is_not_accepted_in_replacement() {
    let mut s = numbered_session("p\\sid2-t\\sid3-i\\sid4", SignIdPolicy::Numbered);
    // Replace only the first item (`p\sid2`) by text quoting `i`'s id (`w\sid4`).
    s.move_caret(0, false);
    s.move_caret(1, true);
    s.insert_mdc("w\\sid4");
    assert_eq!(s.state().mdc, "w\\sid5-t\\sid3-i\\sid4");
}

#[test]
fn sign_id_strip_policy_removes_ids() {
    let mut s = numbered_session("p-t", SignIdPolicy::Strip);
    assert!(s.set_mdc("p\\sid2-t\\sid3\\red", true));
    assert_eq!(s.state().mdc, "p-t\\red");
}

#[test]
fn sign_id_unmanaged_leaves_text_alone() {
    let mut s = numbered_session("p-t", SignIdPolicy::Unmanaged);
    assert!(s.set_mdc("p\\sid2-t\\sid2", true));
    assert_eq!(s.state().mdc, "p\\sid2-t\\sid2");
}

#[test]
fn sign_id_only_real_signs_are_numbered() {
    let mut s = numbered_session("", SignIdPolicy::Numbered);
    s.insert_mdc("p-o-\"abc\"-<-t-i->-!-t:(i*w)-..");
    let result = s.state().mdc.clone();
    let mut ids = extract_sids(&result);
    assert_eq!(ids.len(), 6, "result={result}");
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 6, "result={result}");
}

#[test]
fn sign_id_number_signs_then_remove_them_is_undoable() {
    let mut s = numbered_session("p-t:i-p", SignIdPolicy::Unmanaged);
    assert!(number_sign_ids(&mut s).applied);
    let mut ids = extract_sids(&s.state().mdc);
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 4);
    assert!(s.sign_ids().is_numbered());

    assert!(strip_sign_ids(&mut s).applied);
    assert_eq!(s.state().mdc, "p-t:i-p");
    assert!(!s.sign_ids().is_numbered());

    s.undo();
    let mut restored_ids = extract_sids(&s.state().mdc);
    restored_ids.sort_unstable();
    restored_ids.dedup();
    assert_eq!(restored_ids.len(), 4);
}

#[test]
fn sign_id_header_round_trip() {
    let mut s = EditorSession::new();
    assert!(s.set_mdc("p-t", false));
    assert!(number_sign_ids(&mut s).applied);
    let saved = prepare_gly_save(
        s.text(),
        &DocumentPreferences::default(),
        &EmbeddedSigns::default(),
        s.sign_ids(),
        true,
        &[],
    );
    assert!(
        saved.raw_text.contains("++JSesh_max_sign_id 2 +s"),
        "{}",
        saved.raw_text
    );

    let read = read_gly_bytes_with_name(&saved.bytes, Some("x.gly"));
    assert!(read.sign_ids.is_numbered());
    assert_eq!(read.sign_ids.max_id(), 2);
}

#[test]
fn sign_id_numbered_without_any_id_is_kept_by_header() {
    let mut s = numbered_session("", SignIdPolicy::Numbered);
    let saved = prepare_gly_save(
        s.text(),
        &DocumentPreferences::default(),
        &EmbeddedSigns::default(),
        s.sign_ids(),
        false,
        &[],
    );
    assert_eq!(saved.dialect, MdcDialect::Jsesh1);
    assert_eq!(saved.extension, "gly");
    assert!(
        saved.raw_text.contains("++JSesh_max_sign_id 0 +s"),
        "{}",
        saved.raw_text
    );

    let read = read_gly_bytes_with_name(&saved.bytes, Some("x.gly"));
    assert!(read.sign_ids.is_numbered());
    assert_eq!(read.sign_ids.max_id(), 0);
    s.set_mdc("", false);
}

#[test]
fn sign_id_loading_fixes_duplicates_and_raises_max() {
    let file = "++JSesh_Info 2.0 +s\n++JSesh_max_sign_id 3 +s\np\\sid2-t\\sid7-i\\sid7";
    let read = read_gly_bytes_with_name(file.as_bytes(), Some("x.gly"));
    let body = to_mdc_with_options(&read.text, read.philology_is_sign);
    assert_eq!(body, "p\\sid2-t\\sid7-i\\sid8");
    assert_eq!(read.sign_ids.max_id(), 8);
}

#[test]
fn sign_id_document_without_ids_strips_them() {
    let read = read_gly_bytes_with_name(b"p-t\n", Some("x.gly"));
    assert_eq!(read.sign_ids.policy(), SignIdPolicy::Strip);

    let mut s = EditorSession::new();
    let outcome = s.set_document_mdc(&read.body, read.dialect, read.philology_is_sign, None, true, false);
    assert!(outcome.applied);
    assert_eq!(s.sign_ids().policy(), SignIdPolicy::Strip);
    assert!(s.set_mdc("p\\sid3", true));
    assert_eq!(s.state().mdc, "p");
}

#[test]
fn hie_iso8859_1_round_trip_and_philology_brackets() {
    let mut hie_bytes = b"[[-A1-]]-+l".to_vec();
    hie_bytes.push(0xE9); // 'é' in ISO-8859-1
    hie_bytes.extend_from_slice(b"+s");

    let loaded = read_gly_bytes_with_name(&hie_bytes, Some("sample.hie"));
    assert_eq!(loaded.dialect, MdcDialect::Tksesh);
    assert!(!loaded.philology_is_sign);
    assert_eq!(loaded.encoding, "ISO-8859-1");
    assert!(loaded.raw_text.contains('\u{00E9}'));

    let written_hie = to_mdc_with_options(&loaded.text, false);
    assert!(written_hie.contains("[[-A1-]]"), "got {written_hie}");
    assert!(!written_hie.contains("([[-A1-]])"), "got {written_hie}");

    let written_gly = to_mdc_with_options(&loaded.text, true);
    assert!(written_gly.contains("([[-A1-]])"), "got {written_gly}");

    let saved = prepare_gly_save(
        &loaded.text,
        &DocumentPreferences::default(),
        &EmbeddedSigns::default(),
        &loaded.sign_ids,
        loaded.philology_is_sign,
        &loaded.properties,
    );
    assert_eq!(saved.extension, "hie");
    assert_eq!(saved.dialect, MdcDialect::Tksesh);
    assert_eq!(saved.encoding, "ISO-8859-1");
    assert!(saved.header.is_empty());
    assert!(saved.bytes.contains(&0xE9));
}

#[test]
fn hie_promotes_to_gly_on_page_prefs_embedded_signs_or_numbered_ids() {
    let loaded = read_gly_bytes_with_name(b"[[-A1-]]", Some("old.hie"));
    assert!(!loaded.philology_is_sign);

    let mut page_prefs = DocumentPreferences::default();
    page_prefs.page_width = 500.0;
    page_prefs.page_title = "Karnak".to_string();
    assert!(page_prefs.has_page());
    let saved_page = prepare_gly_save(
        &loaded.text,
        &page_prefs,
        &EmbeddedSigns::default(),
        &loaded.sign_ids,
        loaded.philology_is_sign,
        &[],
    );
    assert_eq!(saved_page.extension, "gly");
    assert_eq!(saved_page.dialect, MdcDialect::Jsesh1);
    assert_eq!(saved_page.encoding, "UTF-8");
    assert!(saved_page.philology_is_sign);
    assert!(saved_page.body.contains("([[-A1-]])"));

    let mut embedded = EmbeddedSigns::default();
    embedded.max_id = 1;
    let saved_emb = prepare_gly_save(
        &loaded.text,
        &DocumentPreferences::default(),
        &embedded,
        &loaded.sign_ids,
        loaded.philology_is_sign,
        &[],
    );
    assert_eq!(saved_emb.extension, "gly");
    assert!(saved_emb.raw_text.contains("JSesh_max_embedded_sign_id 1"));

    let numbered = SignIdManager::new(SignIdPolicy::Numbered);
    let saved_sid = prepare_gly_save(
        &loaded.text,
        &DocumentPreferences::default(),
        &EmbeddedSigns::default(),
        &numbered,
        loaded.philology_is_sign,
        &[],
    );
    assert_eq!(saved_sid.extension, "gly");
    assert!(saved_sid.raw_text.contains("JSesh_max_sign_id 0"));
}

#[test]
fn winglyph_cp1252_and_macscribe_macroman_detection_and_header_stripping() {
    // WinGlyph: '@' line 1 + Windows-1252 byte 0x80 (€) + 0xE9 (é)
    let mut wg = b"@WinGlyph\r\nA1-+l".to_vec();
    wg.push(0x80);
    wg.push(0xE9);
    wg.extend_from_slice(b"+s");
    let loaded_wg = read_gly_bytes_with_name(&wg, Some("wg.gly"));
    assert_eq!(loaded_wg.dialect, MdcDialect::Winglyph);
    assert_eq!(loaded_wg.encoding, "Windows-1252");
    assert_eq!(loaded_wg.header, "@WinGlyph\r\n");
    assert!(!loaded_wg.had_parse_errors);
    assert!(loaded_wg.body.contains("\u{20AC}\u{00E9}"));

    // MacScribe: ++Created by: MacScribe + ++ and +O header lines + MacRoman 0x8E (é) + CR line ending
    let mut ms = b"++Created by: MacScribe\r+O 1 2\r++Comment\rA1-+l".to_vec();
    ms.push(0x8E); // 'é' in MacRoman
    ms.extend_from_slice(b"+s");
    let loaded_ms = read_gly_bytes_with_name(&ms, Some("ms.gly"));
    assert_eq!(loaded_ms.dialect, MdcDialect::Macscribe);
    assert_eq!(loaded_ms.encoding, "MacRoman");
    assert_eq!(loaded_ms.header, "++Created by: MacScribe\r+O 1 2\r++Comment\r");
    assert!(!loaded_ms.had_parse_errors);
    assert!(loaded_ms.body.contains('\u{00E9}'));
}

#[test]
fn utf8_bom_stripped_across_all_dialects() {
    let bom = b"\xEF\xBB\xBF";

    let mut gly = bom.to_vec();
    gly.extend_from_slice(b"++JSesh_Info 2.0 +s\nA1-G17");
    let l_gly = read_gly_bytes_with_name(&gly, Some("bom.gly"));
    assert_eq!(l_gly.dialect, MdcDialect::Jsesh1);
    assert_eq!(l_gly.encoding, "UTF-8");
    assert!(!l_gly.raw_text.starts_with('\u{feff}'));
    assert_eq!(l_gly.body, "A1-G17");

    let mut hie = bom.to_vec();
    hie.extend_from_slice("A1-+lcafé+s".as_bytes());
    let l_hie = read_gly_bytes_with_name(&hie, Some("bom.hie"));
    assert_eq!(l_hie.dialect, MdcDialect::Tksesh);
    assert_eq!(l_hie.encoding, "UTF-8");
    assert!(l_hie.body.contains("café"));

    let mut wg = bom.to_vec();
    wg.extend_from_slice(b"@WinGlyph\nA1");
    let l_wg = read_gly_bytes_with_name(&wg, Some("bom.gly"));
    assert_eq!(l_wg.dialect, MdcDialect::Winglyph);
    assert_eq!(l_wg.body, "A1");

    let mut ms = bom.to_vec();
    ms.extend_from_slice(b"++Created by: MacScribe\nA1");
    let l_ms = read_gly_bytes_with_name(&ms, Some("bom.gly"));
    assert_eq!(l_ms.dialect, MdcDialect::Macscribe);
    assert_eq!(l_ms.body, "A1");
}

#[test]
fn line_by_line_syntax_error_recovery_preserves_valid_lines() {
    let broken = "++JSesh_Info 2.0 +s\nA1-G17-!\n<-unclosed\nB1-C1-!";
    let loaded = read_gly_bytes_with_name(broken.as_bytes(), Some("broken.gly"));
    assert!(loaded.had_parse_errors);
    assert_eq!(loaded.parse_errors.len(), 1);
    let mdc = to_mdc_with_options(&loaded.text, true);
    assert!(mdc.contains("A1-G17"), "{mdc}");
    assert!(mdc.contains("+bError in file:"), "{mdc}");
    assert!(mdc.contains("+l<-unclosed+s"), "{mdc}");
    assert!(mdc.contains("B1-C1"), "{mdc}");
}

#[test]
fn document_preferences_partial_json_and_unmanaged_header_keys_dropped_like_java() {
    let partial: DocumentPreferences = serde_json::from_str(
        r#"{
            "page_title": "Stela",
            "page_title_position": "TOP_CENTER",
            "page_width": 500.0,
            "settings": { "dir": "RightToLeft", "quadratheight": 115.0 }
        }"#,
    )
    .expect("partial json");
    assert_eq!(partial.page_title, "Stela");
    assert!(partial.has_page());
    assert_eq!(partial.unit, 18.0);
    assert_eq!(partial.settings.quadratheight, 115.0);
    assert_eq!(
        partial.settings.layout,
        jsesh_rust::layout_settings::LayoutOrientation::Horizontal
    );

    let existing = vec![
        ("JSesh_custom_note".to_string(), "keep me".to_string()),
        ("JSesh_embedded_sign_1".to_string(), "ignored_by_embedded".to_string()),
    ];
    let doc = parse_mdc_structural_with_options("A1-B1", MdcDialect::Jsesh1, true).unwrap();
    let saved = prepare_gly_save(
        &doc,
        &partial,
        &embedded_signs_from_map(&existing),
        &SignIdManager::new(SignIdPolicy::Strip),
        true,
        &existing,
    );
    assert!(saved.raw_text.starts_with("++JSesh_Info 2.0 +s\n"));
    // Java writes only the codecs' properties: unknown ones are dropped.
    assert!(!saved.raw_text.contains("JSesh_custom_note"), "{}", saved.raw_text);
    assert!(saved.raw_text.contains("++JSesh_page_title Stela +s\n"));

    let reloaded = read_gly_bytes_with_name(&saved.bytes, Some("test.gly"));
    let reloaded_prefs = document_preferences_from_map(&reloaded.properties);
    assert_eq!(reloaded_prefs.page_title, "Stela");
    assert_eq!(
        compact(&to_mdc_with_options(&reloaded.text, true)),
        "A1-B1"
    );
}

// Expected values below come from Java's `MDCDocumentReader` +
// `MDCDocumentWriter.write(document, out)` on the same bytes.

#[test]
fn only_a_file_starting_with_jsesh_info_has_a_header() {
    let read = read_gly_bytes_with_name(b"++JSesh_unit 20 +s\nA1", Some("x.gly"));
    assert_eq!(read.dialect, MdcDialect::Jsesh);
    assert!(read.properties.is_empty(), "{:?}", read.properties);
    assert_eq!(read.header, "");
    let saved = prepare_gly_save(
        &read.text,
        &document_preferences_from_map(&read.properties),
        &embedded_signs_from_map(&read.properties),
        &read.sign_ids,
        read.philology_is_sign,
        &read.properties,
    );
    assert!(saved.raw_text.contains("++JSesh_unit 18 +s\n"), "{}", saved.raw_text);
    assert!(saved.raw_text.ends_with("\n++JSesh_unit 20 +s-A1"), "{}", saved.raw_text);
}

#[test]
fn hie_save_writes_editorial_marks_as_signs_like_java() {
    let mut bytes = b"[[-A1-]]-+lcaf".to_vec();
    bytes.push(0xE9);
    bytes.extend_from_slice(b"+s-G17");
    let read = read_gly_bytes_with_name(&bytes, Some("latin.hie"));
    let saved = prepare_gly_save(
        &read.text,
        &DocumentPreferences::default(),
        &EmbeddedSigns::default(),
        &read.sign_ids,
        read.philology_is_sign,
        &read.properties,
    );
    assert_eq!(saved.extension, "hie");
    let mut expected = b"([[-A1-]])-+lcaf".to_vec();
    expected.push(0xE9);
    expected.extend_from_slice(b"+s-G17");
    assert_eq!(saved.bytes, expected);
}

#[test]
fn hie_extension_is_case_sensitive_like_java() {
    let read = read_gly_bytes_with_name(b"[[-A1-]]", Some("UPPER.HIE"));
    assert_eq!(read.dialect, MdcDialect::Jsesh);
    assert!(read.philology_is_sign);
    let read = read_gly_bytes_with_name(b"[[-A1-]]", Some("lower.hie"));
    assert_eq!(read.dialect, MdcDialect::Tksesh);
}

#[test]
fn repeated_header_key_keeps_its_last_value_like_java() {
    let file = "++JSesh_Info 2.0 +s\n++JSesh_unit 20 +s\n++JSesh_unit 25 +s\nA1";
    let read = read_gly_bytes_with_name(file.as_bytes(), Some("x.gly"));
    let prefs = document_preferences_from_map(&read.properties);
    assert_eq!(prefs.unit, 25.0);
    let saved = prepare_gly_save(
        &read.text,
        &prefs,
        &EmbeddedSigns::default(),
        &read.sign_ids,
        read.philology_is_sign,
        &read.properties,
    );
    assert_eq!(saved.raw_text.matches("++JSesh_unit ").count(), 1);
    assert!(saved.raw_text.contains("++JSesh_unit 25 +s\n"), "{}", saved.raw_text);
}

#[test]
fn malformed_utf8_is_replaced_like_java_string_decoding() {
    // Java gives one U+FFFD for an encoded surrogate (ED A0 80), two for an
    // overlong C0 AF, and stops at a truncated sequence at the end.
    let file = b"++JSesh_Info 2.0 +s\nA1-+l\xed\xa0\x80 \xc0\xaf ok+s";
    let read = read_gly_bytes_with_name(file, Some("x.gly"));
    assert_eq!(read.body, "A1-+l\u{FFFD} \u{FFFD}\u{FFFD} ok+s");
    assert_eq!(jsesh_rust::io::decode_utf8_like_java(b"ab\xe2\x82"), "ab\u{FFFD}");
    assert_eq!(jsesh_rust::io::decode_utf8_like_java(b"\xf0\x9f\x98\x80"), "\u{1F600}");
}

#[test]
fn headerless_non_utf8_file_is_read_as_utf8_like_java() {
    // Java reads it with the JVM default encoding, UTF-8: Latin-1 accents are lost.
    let read = read_gly_bytes_with_name(b"A1-+l\xe9t\xe9+s", Some("x.gly"));
    assert_eq!(read.encoding, "UTF-8");
    assert_eq!(read.body, "A1-+l\u{FFFD}t\u{FFFD}+s");
}
