//! Ghostty's `palette-generate` and `palette-harmonious` in what comes from another terminal (build118 t3): the first is the switch that Cursio calls
//! `extended_palette` (colours 16 to 255 made from the look), so it comes as that key, said when it is on or off in the file; the second has no switch
//! of its own here, because Cursio makes one palette for both the light and the dark looks, and it is told in a note beside the first and never as a
//! setting that is left out. A file that says neither says nothing: Ghostty's own default is on, and an import never guesses a setting that the file did
//! not write.

use super::*;

fn ghostty(text: &str) -> Imported {
    ghostty::parse(text, &|_| None)
}

fn written(imported: &Imported) -> Vec<(&'static str, &'static str, config_edit::Setting)> {
    plan(imported)
        .changes
        .into_iter()
        .filter_map(|change| match change {
            Change::Set { table, key, value } => Some((table, key, value)),
            _ => None,
        })
        .collect()
}

#[test]
fn palette_generate_on_comes_as_the_switch_that_makes_colours_16_to_255_from_the_look() {
    let imported = ghostty("palette-generate = true\n");
    assert_eq!(imported.extended_palette, Some(true));
    assert!(!imported.is_empty(), "a palette is something that came");
    assert!(imported.comes().iter().any(|(label, value)| *label == "Extended palette" && value.contains("colours 16 to 255 made from the look")), "{:?}", imported.comes());
    assert_eq!(written(&imported), [("terminal", "extended_palette", config_edit::Setting::Bool(true))]);
    assert!(imported.skipped.is_empty(), "nothing is left out: {:?}", imported.skipped);
}

#[test]
fn palette_generate_off_comes_as_off_and_a_file_that_does_not_say_comes_as_nothing() {
    let off = ghostty("palette-generate = false\n");
    assert_eq!(off.extended_palette, Some(false));
    assert_eq!(written(&off), [("terminal", "extended_palette", config_edit::Setting::Bool(false))]);
    assert!(off.comes().iter().any(|(label, value)| *label == "Extended palette" && value.contains("xterm")), "{:?}", off.comes());
    let silent = ghostty("font-size = 13\n");
    assert_eq!(silent.extended_palette, None, "Ghostty's default is on, and a file that is silent is not a word");
    assert!(written(&silent).iter().all(|(_, key, _)| *key != "extended_palette"));
    // Any case, as the other words of the file are read; and a word that is neither is no setting and is not skipped as an unknown key.
    assert_eq!(ghostty("palette-generate = TRUE\n").extended_palette, Some(true));
    let odd = ghostty("palette-generate = maybe\n");
    assert_eq!(odd.extended_palette, None);
    assert!(!odd.skipped.iter().any(|one| one.what.contains("other settings")), "the key is known: {:?}", odd.skipped);
}

#[test]
fn palette_harmonious_is_told_in_a_note_beside_the_switch_and_is_never_a_skipped_unknown_key() {
    let both = ghostty("palette-generate = true\npalette-harmonious = true\n");
    assert_eq!(both.extended_palette, Some(true));
    let note = both.notes.iter().find(|note| note.contains("palette-harmonious")).unwrap_or_else(|| panic!("{:?}", both.notes));
    assert!(note.contains("one palette for the light and the dark looks"), "{note}");
    assert!(both.skipped.is_empty(), "{:?}", both.skipped);
    // By itself it does nothing in Ghostty either (there is no generated palette for it to shape), so there is nothing to carry and nothing to say.
    let alone = ghostty("palette-harmonious = true\n");
    assert_eq!(alone.extended_palette, None);
    assert!(alone.notes.iter().all(|note| !note.contains("palette-harmonious")), "{:?}", alone.notes);
    assert!(alone.skipped.is_empty(), "{:?}", alone.skipped);
    assert!(alone.is_empty());
    // With the generation off the word that shapes it is of no use either, so it is not told.
    let off = ghostty("palette-generate = false\npalette-harmonious = true\n");
    assert!(off.notes.iter().all(|note| !note.contains("palette-harmonious")), "{:?}", off.notes);
}

#[test]
fn the_json_of_an_import_says_the_switch_and_leaves_the_other_words_where_they_were() {
    let json = json_of(&ghostty("palette-generate = true\nfont-size = 14\n"), Path::new("/x/config"));
    assert_eq!(json["extended_palette"], serde_json::json!(true), "{json}");
    assert_eq!(json["font"]["size"], serde_json::json!(14.0));
    let json = json_of(&ghostty("font-size = 14\n"), Path::new("/x/config"));
    assert!(json["extended_palette"].is_null(), "{json}");
}
