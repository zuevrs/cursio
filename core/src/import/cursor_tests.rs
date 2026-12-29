//! The cursor in what comes from another terminal: Ghostty's `cursor-style` and `cursor-style-blink`, Alacritty's `cursor.style` (TOML, and the
//! older YAML), brought as Cursio's `cursor_shape` and `cursor_blink` where the word has a twin, and said as skipped, with the reason, where it
//! has none. Before `cursor_kit` every cursor style was skipped with "Cursio draws the cursor in its own shape".

use super::*;

fn ghostty(text: &str) -> Imported {
    ghostty::parse(text, &|_| None)
}

fn alacritty(text: &str) -> Imported {
    alacritty::parse_toml(text, &|_| None)
}

/// What an import says it leaves, by the first words of each line.
fn skipped(imported: &Imported) -> Vec<String> {
    imported.skipped.iter().map(|one| one.what.clone()).collect()
}

fn why<'a>(imported: &'a Imported, what: &str) -> &'a str {
    imported.skipped.iter().find(|one| one.what.starts_with(what)).map(|one| one.why.as_str()).unwrap_or_else(|| panic!("{what} is not skipped: {:?}", imported.skipped))
}

#[test]
fn the_shapes_of_ghostty_that_cursio_has_come_as_that_shape_and_the_note_says_that_it_stays() {
    for (word, shape) in [
        ("block", CursorShapeSetting::Block),
        ("bar", CursorShapeSetting::Bar),
        ("underline", CursorShapeSetting::Underline),
        ("BAR", CursorShapeSetting::Bar),
    ] {
        let imported = ghostty(&format!("cursor-style = {word}\n"));
        assert_eq!(imported.cursor_shape, Some(shape), "{word}");
        assert_eq!(imported.cursor_style, None, "{word}: nothing is left to skip");
        assert!(skipped(&imported).is_empty(), "{word}: {:?}", imported.skipped);
        assert!(!imported.is_empty(), "{word}: a cursor is something that came");
        assert!(imported.comes().contains(&("Cursor shape", shape.word().to_string())), "{word}: {:?}", imported.comes());
        let note = imported.notes.iter().find(|note| note.contains("shape stays as it is set")).unwrap_or_else(|| panic!("{word}: {:?}", imported.notes));
        assert!(note.contains("Settings, Terminal, Cursor, Shape: Auto"), "{note}");
    }
}

#[test]
fn a_shape_of_ghostty_that_cursio_has_no_setting_for_stays_skipped_with_the_way_to_a_shape() {
    for word in ["block_hollow", "triangle"] {
        let imported = ghostty(&format!("cursor-style = {word}\n"));
        assert_eq!(imported.cursor_shape, None, "{word}");
        assert_eq!(skipped(&imported), [format!("cursor style ({word})")], "{word}");
        assert!(why(&imported, "cursor style").contains("Settings, Terminal, Cursor, Shape"), "{word}");
        assert!(imported.notes.is_empty(), "{word}: nothing came that stays: {:?}", imported.notes);
        assert!(imported.is_empty(), "{word}: nothing came");
    }
    assert_eq!(ghostty("cursor-style = \n").cursor_style, None, "an empty word says nothing");
}

#[test]
fn the_blink_of_ghostty_comes_where_a_word_of_cursio_says_the_same_and_is_skipped_where_none_does() {
    // `false`: it does not blink until a program asks it to, as `auto` with nothing asked.
    let off = ghostty("cursor-style-blink = false\n");
    assert_eq!(off.cursor_blink, Some(CursorBlink::Auto));
    assert!(skipped(&off).is_empty() && !off.is_empty(), "{:?}", off.skipped);
    assert!(off.comes().contains(&("Cursor blink", "when a program asks for it".to_string())), "{:?}", off.comes());
    // `true`: it blinks until a program asks it not to: no word of Cursio's says that.
    let on = ghostty("cursor-style-blink = true\n");
    assert_eq!(on.cursor_blink, None);
    assert_eq!(skipped(&on), ["cursor blink (true)"]);
    assert!(why(&on, "cursor blink").contains("Settings, Terminal, Cursor, Blink"), "{:?}", on.skipped);
    // Not said, or said as nothing: nothing is brought and nothing is skipped.
    for text in ["cursor-style-blink = \n", "cursor-style-blink = maybe\n", "font-size = 12\n"] {
        let imported = ghostty(text);
        assert_eq!(imported.cursor_blink, None, "{text}");
        assert!(!skipped(&imported).iter().any(|what| what.starts_with("cursor blink")), "{text}: {:?}", imported.skipped);
    }
    // It is no longer one of the settings that Cursio has no place for.
    // MENDED to the NEW fact (b3895): `window-padding-x` is no such setting either now (it comes as `terminal.padding_x`), so the one that is left for the count is `shell-integration`.
    let others = ghostty("cursor-style-blink = false\nwindow-padding-x = 8\nshell-integration = zsh\n");
    // Mended to the new fact: one setting is `1 other setting`, and no longer `1 other settings`.
    assert_eq!(skipped(&others), ["1 other setting"], "{:?}", others.skipped);
    assert!(why(&others, "1 other setting").contains("shell-integration") && !why(&others, "1 other setting").contains("cursor"), "{:?}", others.skipped);
}

#[test]
fn alacritty_says_its_shape_and_its_blinking_in_a_table_or_a_bare_word_and_each_comes_where_cursio_has_the_same() {
    // The shape of the style, the blinking of it, what comes, and what is skipped.
    type Case<'a> = (&'a str, Option<CursorShapeSetting>, Option<CursorBlink>, &'a [&'a str]);
    let table: [Case; 9] = [
        ("{ shape = \"Beam\", blinking = \"Never\" }", Some(CursorShapeSetting::Bar), Some(CursorBlink::Off), &[]),
        ("{ shape = \"Block\", blinking = \"Off\" }", Some(CursorShapeSetting::Block), Some(CursorBlink::Auto), &[]),
        ("{ shape = \"Underline\", blinking = \"Always\" }", Some(CursorShapeSetting::Underline), Some(CursorBlink::On), &[]),
        ("{ shape = \"Beam\", blinking = \"On\" }", Some(CursorShapeSetting::Bar), None, &["cursor blink (On)"]),
        ("\"Beam\"", Some(CursorShapeSetting::Bar), None, &[]),
        ("{ shape = \"beam\", blinking = \"always\" }", Some(CursorShapeSetting::Bar), Some(CursorBlink::On), &[]),
        ("{ blinking = \"Always\" }", None, Some(CursorBlink::On), &[]),
        ("{ shape = \"Hollow\" }", None, None, &["cursor style (Hollow)"]),
        ("{ shape = \"Block\", blinking = \"Sometimes\" }", Some(CursorShapeSetting::Block), None, &[]),
    ];
    for (style, shape, blink, left) in table {
        let imported = alacritty(&format!("[cursor]\nstyle = {style}\n"));
        assert_eq!((imported.cursor_shape, imported.cursor_blink), (shape, blink), "{style}");
        assert_eq!(skipped(&imported), left, "{style}");
        assert_eq!(imported.notes.iter().any(|note| note.contains("shape stays as it is set")), shape.is_some(), "{style}: {:?}", imported.notes);
    }
    // A cursor that is not in the file is nothing, as it was.
    let none = alacritty("[font]\nsize = 12\n");
    assert_eq!((none.cursor_shape, none.cursor_blink), (None, None));
    assert!(skipped(&none).is_empty());
}

#[test]
fn the_older_yaml_of_alacritty_says_the_cursor_as_a_word_or_under_style_and_is_read_alike() {
    let word = alacritty::parse_yaml("cursor:\n  style: Beam\n  unfocused_hollow: true\n");
    assert_eq!((word.cursor_shape, word.cursor_blink), (Some(CursorShapeSetting::Bar), None));
    let under = alacritty::parse_yaml("cursor:\n  style:\n    shape: Underline\n    blinking: Always\n");
    assert_eq!((under.cursor_shape, under.cursor_blink), (Some(CursorShapeSetting::Underline), Some(CursorBlink::On)));
    let on = alacritty::parse_yaml("cursor:\n  style:\n    shape: Block\n    blinking: On\n");
    assert_eq!((on.cursor_shape, on.cursor_blink), (Some(CursorShapeSetting::Block), None));
    assert_eq!(skipped(&on), ["cursor blink (On)"]);
    // An inline table is a value that this reader does not follow: it is said as it stands, and nothing is guessed from it.
    let inline = alacritty::parse_yaml("cursor:\n  style: { shape: Beam, blinking: Never }\n");
    assert_eq!((inline.cursor_shape, inline.cursor_blink), (None, None));
    assert_eq!(skipped(&inline), ["cursor style ({ shape: Beam, blinking: Never })"]);
    assert!(alacritty::parse_yaml("font:\n  size: 12\n").skipped.is_empty());
}

#[test]
fn a_cursor_that_came_is_written_with_the_picks_of_the_settings_window_and_taken_back() {
    let imported = ghostty("cursor-style = underline\ncursor-style-blink = false\n");
    let planned = plan(&imported);
    assert_eq!(
        planned.changes,
        [
            Change::Set { table: "terminal", key: "cursor_shape", value: config_edit::Setting::Text("underline".into()) },
            Change::Set { table: "terminal", key: "cursor_blink", value: config_edit::Setting::Text("auto".into()) },
        ]
    );
    let dir = tests_folder("cursor-apply");
    let config = dir.join("config.toml");
    let mine = "# my settings\ntheme = \"light\"  # I like it so\n\n[terminal]\nscrollback = 7000\n";
    std::fs::write(&config, mine).unwrap();
    let data = dir.join("data");
    apply_in(&config, &data, &imported, 1_791_900_000).unwrap();
    let after = std::fs::read_to_string(&config).unwrap();
    assert!(after.starts_with("# my settings\n") && after.contains("theme = \"light\"  # I like it so") && after.contains("scrollback = 7000"), "{after}");
    let parsed = crate::config::Config::parse(&after).unwrap();
    assert_eq!((parsed.terminal.cursor_shape, parsed.terminal.cursor_blink), (CursorShapeSetting::Underline, CursorBlink::Auto), "{after}");
    undo_in(&data, 1_791_900_100).unwrap();
    assert_eq!(std::fs::read_to_string(&config).unwrap(), mine);
}

#[test]
fn the_report_and_the_json_say_the_cursor_that_comes_and_null_for_the_one_that_does_not() {
    let imported = ghostty("cursor-style = bar\ncursor-style-blink = false\n");
    let said = report(&imported, Path::new("/tmp/x/config"));
    assert!(said.contains("Cursor shape") && said.contains("bar") && said.contains("Cursor blink") && said.contains("when a program asks for it"), "{said}");
    assert!(said.contains("note: the cursor's shape stays as it is set"), "{said}");
    let value = json_of(&imported, Path::new("/tmp/x/config"));
    assert_eq!((value["cursor"]["shape"].as_str(), value["cursor"]["blink"].as_str()), (Some("bar"), Some("auto")));
    let none = json_of(&ghostty("font-size = 12\n"), Path::new("/tmp/x/config"));
    assert!(none["cursor"]["shape"].is_null() && none["cursor"]["blink"].is_null(), "{none}");
}

#[test]
fn an_import_of_a_cursor_alone_is_something_and_one_with_no_twin_is_nothing_to_write() {
    let alone = ghostty("cursor-style = block\n");
    assert!(!alone.is_empty());
    let dir = tests_folder("cursor-alone");
    assert!(apply_in(&dir.join("config.toml"), &dir.join("data"), &alone, 1_791_900_000).is_ok());
    let nothing = ghostty("cursor-style = block_hollow\n");
    assert!(nothing.is_empty());
    let dir = tests_folder("cursor-none");
    assert!(apply_in(&dir.join("config.toml"), &dir.join("data"), &nothing, 1_791_900_000).unwrap_err().contains("nothing came along"));
}
