//! `[quick_terminal]`: ONE terminal in a panel over every app. The table is off until a person turns it on and has no key until one is set; the file says its display, the edge it
//! is pinned to and how much of the display it takes; a word that is not one of ours is a mistake of the file with its line and the rest is kept; Settings writes each key in place;
//! the template names the table at its defaults, the reference says what each key does, and the keys that existed before it (`[hotkey]`, `[quick_entry]`) read as they did.

use super::*;
use crate::config_edit::{Pick, apply};

#[test]
fn it_is_off_with_no_key_and_the_middle_of_the_display_until_the_file_says_otherwise() {
    let from_nothing = QuickTerminalConfig::default();
    assert!(!from_nothing.enabled, "a terminal that comes over every app is not a thing to surprise anyone with");
    assert_eq!(from_nothing.key, "", "no key until one is set: the palette's line works without one");
    assert_eq!((from_nothing.display, from_nothing.edge), (QuickDisplay::Mouse, QuickEdge::Off));
    assert_eq!((from_nothing.width, from_nothing.height), (None, None), "each share is what the edge starts with until the file says one");
    assert!(from_nothing.hide_on_blur, "put away when another window is clicked, as every popup is");
    assert!(!from_nothing.hide_during_sharing, "a person who records the screen is not surprised by a panel that is not there");
    for text in ["", "theme = \"dark\"\n", "[quick_terminal]\n", "[quick_entry]\nkey = \"ctrl-alt-q\"\n"] {
        assert_eq!(Config::parse(text).unwrap().quick_terminal, from_nothing, "{text:?}");
    }
    assert_eq!(Config::default().quick_terminal, from_nothing);
}

#[test]
fn the_table_reads_every_key_and_a_word_is_the_one_the_settings_write() {
    let text = "[quick_terminal]\nenabled = true\nkey = \"ctrl-alt-t\"\ndisplay = \"window\"\nedge = \"top\"\nwidth = 80\nheight = 30\nhide_on_blur = false\nhide_during_sharing = true\n";
    let table = Config::parse(text).unwrap().quick_terminal;
    assert_eq!(
        table,
        QuickTerminalConfig {
            enabled: true,
            key: "ctrl-alt-t".into(),
            display: QuickDisplay::Window,
            edge: QuickEdge::Top,
            width: Some(80),
            height: Some(30),
            hide_on_blur: false,
            hide_during_sharing: true,
        }
    );
    for display in QuickDisplay::ALL {
        let read = Config::parse(&format!("[quick_terminal]\ndisplay = \"{}\"\n", display.word())).unwrap().quick_terminal.display;
        assert_eq!(read, display, "{display:?} reads back from its own word");
    }
    for edge in QuickEdge::ALL {
        let read = Config::parse(&format!("[quick_terminal]\nedge = \"{}\"\n", edge.word())).unwrap().quick_terminal.edge;
        assert_eq!(read, edge, "{edge:?} reads back from its own word");
    }
}

// Mended to the new fact (the palette's `Change quick terminal display` is a list of the three now, not a press that cycles them): the cycle's test is gone with `QuickDisplay::next`; what stays
// is the order of the two lists, which the page of choices and the row of Settings both read.
#[test]
fn the_lists_of_displays_and_edges_start_with_the_one_the_file_has_when_it_says_nothing() {
    assert_eq!(QuickDisplay::ALL[0], QuickDisplay::default(), "the list of displays starts with the one the file has when it says nothing");
    assert_eq!(QuickEdge::ALL[0], QuickEdge::default(), "the list of edges starts with the one the file has when it says nothing");
}

#[test]
fn a_word_that_is_not_ours_is_a_mistake_of_the_file_with_its_line_and_the_rest_is_kept() {
    for text in [
        "[quick_terminal]\nedge = \"middle\"\n",
        "[quick_terminal]\nedge = 3\n",
        "[quick_terminal]\ndisplay = \"primary\"\n",
        "[quick_terminal]\nenabled = \"yes\"\n",
        "[quick_terminal]\nwidth = \"half\"\n",
        "[quick_terminal]\nheight = -4\n",
    ] {
        assert!(Config::parse(text).is_err(), "{text:?}");
    }
    let (config, left_out) =
        Config::parse_keeping_the_good_keys("density = \"compact\"\n\n[quick_terminal]\nenabled = true\nedge = \"diagonal\"\nkey = \"ctrl-alt-t\"\n").unwrap();
    assert_eq!(config.density, Density::Compact, "the rest of the file is kept");
    assert!(config.quick_terminal.enabled || left_out.iter().any(|left| left.key.contains("quick_terminal")), "{left_out:?}");
    assert_eq!(config.quick_terminal.edge, QuickEdge::Off, "a word that is not read is the default");
    assert!(left_out.iter().any(|left| left.key.contains("quick_terminal")), "the table that was wrong is told: {left_out:?}");
}

#[test]
fn the_shares_are_held_between_twenty_and_a_hundred_wherever_a_number_comes_from() {
    assert_eq!((QUICK_SHARE_LEAST, QUICK_SHARE_MOST), (20, 100));
    for (written, kept) in [(0, 20), (1, 20), (19, 20), (20, 20), (57, 57), (100, 100), (101, 100), (5000, 100), (u32::MAX, 100)] {
        let changes = Pick::QuickWidth(written).changes();
        let text = apply("", &changes).unwrap();
        assert_eq!(Config::parse(&text).unwrap().quick_terminal.width, Some(kept), "width {written} is written as {kept}: {text}");
        let text = apply("", &Pick::QuickHeight(written).changes()).unwrap();
        assert_eq!(Config::parse(&text).unwrap().quick_terminal.height, Some(kept), "height {written}");
    }
}

#[test]
fn settings_writes_each_key_in_its_table_and_changes_it_in_place() {
    for start in [TEMPLATE, "theme = \"dark\"\n\n[quick_terminal]\nenabled = false\nedge = \"left\"\n", ""] {
        let before = Config::parse(start).unwrap();
        let mut text = start.to_string();
        let picks = [
            Pick::QuickTerminal(true),
            Pick::QuickDisplay(QuickDisplay::MenuBar),
            Pick::QuickEdge(QuickEdge::Bottom),
            Pick::QuickWidth(70),
            Pick::QuickHeight(35),
            Pick::QuickHideOnBlur(false),
            Pick::QuickHideDuringSharing(true),
        ];
        for pick in &picks {
            text = apply(&text, &pick.changes()).unwrap();
        }
        let after = Config::parse(&text).unwrap();
        assert_eq!(
            after.quick_terminal,
            QuickTerminalConfig {
                enabled: true,
                key: before.quick_terminal.key.clone(),
                display: QuickDisplay::MenuBar,
                edge: QuickEdge::Bottom,
                width: Some(70),
                height: Some(35),
                hide_on_blur: false,
                hide_during_sharing: true,
            },
            "from {start:?}: {text}"
        );
        assert_eq!(after.theme, before.theme, "nothing else of the file moved");
        // The template has the table too, commented out: the table that is written is the line that is the header and nothing else.
        let table = text.lines().skip_while(|line| line.trim() != "[quick_terminal]").skip(1).take_while(|line| !line.starts_with('[')).collect::<Vec<_>>();
        for key in ["enabled", "display", "edge", "width", "height", "hide_on_blur", "hide_during_sharing"] {
            let own = table.iter().filter(|line| line.trim_start().starts_with(&format!("{key} ="))).count();
            assert_eq!(own, 1, "{key} is written once in [quick_terminal]: {text}");
        }
        // Turned off again it says so, and the other words stay as they were chosen.
        let off = apply(&text, &Pick::QuickTerminal(false).changes()).unwrap();
        let off = Config::parse(&off).unwrap().quick_terminal;
        assert!(!off.enabled);
        assert_eq!((off.edge, off.width, off.height), (QuickEdge::Bottom, Some(70), Some(35)));
    }
}

#[test]
fn the_template_names_the_table_at_its_defaults_and_the_reference_says_what_each_key_does() {
    assert!(TEMPLATE.contains("# [quick_terminal]"), "the template has the table, commented out");
    assert_eq!(Config::parse(TEMPLATE).unwrap().quick_terminal, QuickTerminalConfig::default(), "what the template names is what there is");
    for key in ["enabled", "key", "display", "edge", "width", "height", "hide_on_blur", "hide_during_sharing"] {
        assert!(TEMPLATE.contains(&format!("# {key} =")), "the template names `{key}`");
        assert!(crate::testkit::tree::read("docs/REFERENCE.md").contains(key), "the reference says `{key}`");
    }
    let row = crate::testkit::tree::read("docs/REFERENCE.md").lines().find(|line| line.contains("`[quick_terminal]`")).expect("the reference has a row for the table");
    for word in ["off", "key", "edge", "display"] {
        assert!(row.contains(word), "the row says `{word}`: {row}");
    }
}

#[test]
fn the_keys_that_were_there_before_it_read_as_they_did() {
    let text = "[hotkey]\nenabled = true\nkey = \"ctrl-alt-c\"\nstyle = \"dropdown\"\nheight = 0.4\nhide_on_blur = true\nover_fullscreen = true\n\n[quick_entry]\nkey = \"ctrl-alt-q\"\n";
    let config = Config::parse(text).unwrap();
    assert!(config.hotkey.enabled);
    assert_eq!(config.hotkey.key, "ctrl-alt-c");
    assert_eq!(config.hotkey.style, SummonStyle::Dropdown);
    assert_eq!(config.hotkey.height, 0.4);
    assert_eq!(config.hotkey.hide_on_blur, Some(true));
    assert!(config.hotkey.over_fullscreen);
    assert_eq!(config.quick_entry.key, "ctrl-alt-q");
    assert_eq!(config.quick_terminal, QuickTerminalConfig::default(), "and the quick terminal is off, with no key, as it is in a file that never heard of it");
    // The key of the window and the key of the panel are two keys: one in a table does not move the other.
    let both = Config::parse(&format!("{text}\n[quick_terminal]\nenabled = true\nkey = \"ctrl-alt-t\"\n")).unwrap();
    assert_eq!((both.hotkey.key.as_str(), both.quick_terminal.key.as_str()), ("ctrl-alt-c", "ctrl-alt-t"));
    assert_eq!(both.hotkey.style, SummonStyle::Dropdown, "the dropdown style of the window is as it was");
    let after = apply(text, &Pick::QuickTerminal(true).changes()).unwrap();
    assert!(after.contains("style = \"dropdown\"") && after.contains("key = \"ctrl-alt-c\""), "the window's own keys are not touched: {after}");
}
