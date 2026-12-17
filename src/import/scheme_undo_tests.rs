//! The look that an import made is the import's own file, and the undo takes it away only while it is as the import wrote it: a person may have changed it since (the sweep of b4550).

use super::*;

fn palette(bg: [u8; 3]) -> Imported {
    let mut imported = Imported::new(Source::Terminal);
    imported.palette_name = Some("Night".into());
    imported.set_colours(Colours { fg: Some([0xd8, 0xde, 0xe9]), bg: Some(bg), ..Colours::default() });
    imported.finish()
}

/// The look that an import made is the import's own file, and the undo takes it away. A person may have changed it since (a background a little darker), and what was kept of the import has the hash of
/// the config and none of the look (the sweep of b4550): the config is compared before it is written over, the look was not, so the undo took the person's own colours with it. What goes is what the
/// import wrote.
#[test]
fn a_look_that_the_person_changed_after_the_import_is_left_by_the_undo_and_one_that_is_as_it_was_written_goes() {
    let root = crate::testkit::scratch::Scratch::new("undo-look-edited");
    root.create();
    let (config, data) = (root.join("config.toml"), root.join("data"));
    let applied = apply_in(&config, &data, &palette([0x10, 0x12, 0x18]), 1_791_900_000).unwrap();
    let look = applied.scheme_file.clone().expect("the look is a file");
    let mine = format!("{}# the background a little darker, by me\n", std::fs::read_to_string(&look).unwrap());
    std::fs::write(&look, &mine).unwrap();
    let said = undo_in(&data, 1_791_900_100).unwrap();
    assert!(look.is_file(), "the look that the person changed went with the undo: {said}");
    assert_eq!(std::fs::read_to_string(&look).unwrap(), mine, "what the person wrote into the look is theirs: {said}");
    // The same look imported again is brought up to date, and when nobody has touched it the undo takes it away, as it always did.
    apply_in(&config, &data, &palette([0x10, 0x12, 0x18]), 1_791_900_200).unwrap();
    assert_ne!(std::fs::read_to_string(&look).unwrap(), mine, "the import writes its own look again");
    let said = undo_in(&data, 1_791_900_300).unwrap();
    assert!(!look.exists(), "{said}");
    // A record from before the hash was kept has none to compare: its look goes as it did then.
    apply_in(&config, &data, &palette([0x10, 0x12, 0x18]), 1_791_900_400).unwrap();
    let mut record: serde_json::Value = serde_json::from_slice(&std::fs::read(data.join("import-undo.json")).unwrap()).unwrap();
    record.as_object_mut().unwrap().remove("scheme_after");
    std::fs::write(data.join("import-undo.json"), record.to_string()).unwrap();
    std::fs::write(&look, &mine).unwrap();
    undo_in(&data, 1_791_900_500).unwrap();
    assert!(!look.exists(), "an old record has no word about the look's content");
}

/// The same file imported twice is one look (its id is made of its name). The undo of the second import puts the config back as it was before it, which names that look because the first import chose it: the
/// look stays, as the config that is back says. A look that is gone is one that the window does not find, and it wears the system's look instead of the one that was chosen. A look that the config that is
/// back does not name goes with the undo, as it always did.
#[test]
fn the_look_that_the_config_put_back_still_chooses_stays_and_one_that_it_does_not_choose_goes() {
    let root = crate::testkit::scratch::Scratch::new("undo-look-chosen");
    root.create();
    let (config, data) = (root.join("config.toml"), root.join("data"));
    std::fs::write(&config, "# mine\ntheme = \"light\"\n").unwrap();
    let first = apply_in(&config, &data, &palette([0x10, 0x12, 0x18]), 1_791_900_000).unwrap();
    let look = first.scheme_file.clone().expect("the look is a file");
    let chosen = std::fs::read_to_string(&config).unwrap();
    assert!(chosen.contains(first.scheme_id.as_deref().unwrap()), "{chosen}");
    let second = apply_in(&config, &data, &palette([0x10, 0x12, 0x18]), 1_791_900_100).unwrap();
    assert_eq!(second.scheme_file, first.scheme_file, "the same look");
    let said = undo_in(&data, 1_791_900_200).unwrap();
    assert_eq!(std::fs::read_to_string(&config).unwrap(), chosen, "{said}");
    assert!(look.is_file(), "the config that is back chooses the look, and the undo took it away: {said}");
    assert!(said.contains("left as it is"), "the undo says that it left the look: {said}");

    // The same for the look that a light or a dark system wears, in any case and with blanks around it.
    for key in ["theme_light", "theme_dark"] {
        let text = format!("# mine\ntheme = \"dark\"\n{key} = \" Imported-Terminal-Night \"\n");
        std::fs::write(&config, &text).unwrap();
        apply_in(&config, &data, &palette([0x10, 0x12, 0x18]), 1_791_900_300).unwrap();
        undo_in(&data, 1_791_900_400).unwrap();
        assert_eq!(std::fs::read_to_string(&config).unwrap(), text);
        assert!(look.is_file(), "{key} chooses the look, and the undo took it away");
    }

    // A config that chooses no look of this import does not keep it: the look goes with the undo, as it did.
    for text in ["theme = \"dark\"\n", "theme = \"imported-terminal-other\"\n", "# no look is chosen\n[font]\nsize = 13\n"] {
        std::fs::write(&config, text).unwrap();
        apply_in(&config, &data, &palette([0x10, 0x12, 0x18]), 1_791_900_500).unwrap();
        undo_in(&data, 1_791_900_600).unwrap();
        assert!(!look.exists(), "{text}: the look that the config does not choose stayed after the undo");
    }
    // What a choice is: the word of one of the three keys, and nothing in the text of a file that is no TOML.
    assert!(chooses_look("\u{feff}theme = \"imported-terminal-night\"\n", "imported-terminal-night"), "a mark in front of the text is not part of it");
    assert!(!chooses_look("theme = = \"imported-terminal-night\"\n", "imported-terminal-night"));
    assert!(!chooses_look("[font]\ntheme = \"imported-terminal-night\"\n", "imported-terminal-night"), "a key of another table is no choice of a look");
}
