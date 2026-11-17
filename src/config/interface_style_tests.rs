//! `interface_style` (`build119`, t1): `classic` unless the file says `glass`, and the older key `glass` keeps working in both directions. A file
//! with only `glass` is read as the style it names; a file with both keys that disagree is read as the style key says, with ONE line that says
//! so; a style word that is none of the two is left out as every bad value is (`fix150`) and `glass` then decides; and what the window writes is
//! always both keys, equal, so that the two never disagree after a pick.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str, key: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with(key) && line.contains('=')).count()
}

// MENDED to the new fact (A979c, his «стиль интерфейса по умолчанию глас»): this pin said that a fresh install is Classic, for every window. What a file that says nothing gives is Glass in a
// person's own window and Classic in a window that a script drives and in a unit test, as `tabs` and `chrome_when_list_away` have it (`persons_own_window`). The Classic half is held as it
// was, for the window of a script; the Glass half is new, and the keys are equal in both.
#[test]
fn a_fresh_install_is_glass_in_a_persons_own_window_and_classic_where_a_script_drives_and_both_keys_say_so() {
    let configs = || [Config::default(), Config::parse("").unwrap(), Config::parse("theme = \"dark\"\n").unwrap()];
    {
        let _script = OwnWindow::scripted();
        for config in configs() {
            assert_eq!(config.interface_style, InterfaceStyle::Classic);
            assert!(!config.glass);
        }
    }
    let _own = OwnWindow::now();
    for config in configs() {
        assert_eq!(config.interface_style, InterfaceStyle::Glass);
        assert!(config.glass);
    }
    assert_eq!(InterfaceStyle::default(), InterfaceStyle::Classic, "what the enum is by itself is the look it always had");
}

#[test]
fn a_file_with_only_the_older_key_is_read_as_the_style_it_names() {
    let on = Config::parse("glass = true\n").unwrap();
    assert_eq!((on.interface_style, on.glass), (InterfaceStyle::Glass, true));
    let off = Config::parse("glass = false\n").unwrap();
    assert_eq!((off.interface_style, off.glass), (InterfaceStyle::Classic, false));
}

#[test]
fn the_style_word_is_read_and_the_older_key_follows_it() {
    let glass = Config::parse("interface_style = \"glass\"\n").unwrap();
    assert_eq!((glass.interface_style, glass.glass), (InterfaceStyle::Glass, true), "the older key is kept equal when the file does not have it");
    let classic = Config::parse("interface_style = \"classic\"\n").unwrap();
    assert_eq!((classic.interface_style, classic.glass), (InterfaceStyle::Classic, false));
    for style in InterfaceStyle::ALL {
        assert_eq!(InterfaceStyle::from_word(style.word()), Some(style), "{}", style.word());
        assert_eq!(Config::parse(&format!("interface_style = \"{}\"", style.word())).unwrap().interface_style, style);
    }
}

#[test]
fn two_keys_that_disagree_are_read_as_the_style_key_says_and_one_line_says_it() {
    for (text, style) in [
        ("interface_style = \"classic\"\nglass = true\n", InterfaceStyle::Classic),
        ("glass = false\ninterface_style = \"glass\"\n", InterfaceStyle::Glass),
    ] {
        let config = Config::parse(text).unwrap();
        assert_eq!((config.interface_style, config.glass), (style, style.is_glass()), "{text:?}: the style key wins, and `glass` is read as it");
    }
    let (style, said) = choose_style(Some(InterfaceStyle::Classic), Some(true));
    assert_eq!(style, InterfaceStyle::Classic);
    let said = said.expect("a disagreement is told");
    assert!(said.contains("interface_style") && said.contains("glass = true") && said.contains("Classic"), "{said}");
    assert_eq!(said.lines().count(), 1, "in ONE line: {said}");
    // Two keys that say the same thing are no disagreement, and neither is one key alone.
    for (style, glass) in [(Some(InterfaceStyle::Glass), Some(true)), (Some(InterfaceStyle::Classic), Some(false)), (Some(InterfaceStyle::Glass), None), (None, Some(true)), (None, None)] {
        assert_eq!(choose_style(style, glass).1, None, "{style:?} {glass:?}");
    }
    assert_eq!(choose_style(None, None).0, InterfaceStyle::Classic);
}

#[test]
fn a_style_word_that_is_none_of_the_two_is_left_out_and_the_older_key_decides() {
    for word in ["frosted", "Glass", "CLASSIC", "", " glass", "solid", "1"] {
        assert!(Config::parse(&format!("interface_style = \"{word}\"")).is_err(), "{word:?} is a mistake of the strict reader");
        let text = format!("interface_style = \"{word}\"\nglass = true\ntabs = \"vertical\"\n");
        let (config, left_out) = Config::parse_keeping_the_good_keys(&text).unwrap();
        assert_eq!(left_out.len(), 1, "{word:?}: one key is left out and says where");
        assert_eq!(left_out[0].key, "interface_style");
        assert_eq!((config.interface_style, config.glass), (InterfaceStyle::Glass, true), "{word:?}: `glass` decides, as if the word were not there");
        assert_eq!(config.tabs, TabsLayout::Vertical, "{word:?}: the rest of the file is read");
        let alone = Config::parse_keeping_the_good_keys(&format!("interface_style = \"{word}\"\n")).unwrap().0;
        assert_eq!(alone.interface_style, InterfaceStyle::Classic, "{word:?}: with no other key it is Classic");
    }
    for value in ["3", "true", "[\"glass\"]"] {
        let (config, left_out) = Config::parse_keeping_the_good_keys(&format!("interface_style = {value}\nglass = true\n")).unwrap();
        assert_eq!((left_out.len(), config.interface_style), (1, InterfaceStyle::Glass), "{value}");
    }
}

#[test]
fn what_the_window_writes_is_both_keys_equal_and_nothing_else_moves() {
    let mine = "# my own settings\ntheme = \"dark\"  # I like it so\n\n[terminal]\nscrollback = 5000\n";
    for start in [TEMPLATE, mine, "glass = false\n", "interface_style = \"classic\"\nglass = true\n"] {
        for style in [InterfaceStyle::Glass, InterfaceStyle::Classic] {
            let text = apply(start, &Pick::InterfaceStyle(style).changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            assert_eq!((config.interface_style, config.glass), (style, style.is_glass()), "{style:?} over {start:?}:\n{text}");
            assert_eq!(keys(&text, "interface_style"), 1, "one key, never two:\n{text}");
            assert_eq!(keys(&text, "glass"), 1, "one key, never two:\n{text}");
            assert_eq!(style_in(&text).1, None, "the two keys the window wrote never disagree:\n{text}");
            assert!(text.contains(&format!("interface_style = \"{}\"", style.word())), "{text}");
            assert!(text.contains(&format!("glass = {}", style.is_glass())), "{text}");
        }
    }
    let text = apply(mine, &Pick::InterfaceStyle(InterfaceStyle::Glass).changes()).unwrap();
    assert!(text.starts_with("# my own settings\n") && text.contains("theme = \"dark\"  # I like it so"), "the comments stay:\n{text}");
    assert!(text.find("interface_style").unwrap() < text.find("[terminal]").unwrap(), "the keys are above the tables:\n{text}");
    assert_eq!(Config::parse(&text).unwrap().terminal.scrollback, 5000, "the rest of the file is as it was");
}

#[test]
fn a_file_the_older_build_wrote_is_still_read_and_the_next_pick_makes_it_agree() {
    // The first translucent window wrote only `glass`, and a build that knows no style word still reads only that key: a pick of the style
    // over a file that has a stale style word (or none) leaves both keys equal, never a disagreement.
    for start in ["glass = true\n", "interface_style = \"classic\"\nglass = true\n", "interface_style = \"glass\"\nglass = false\n"] {
        let text = apply(start, &Pick::InterfaceStyle(InterfaceStyle::Classic).changes()).unwrap();
        assert_eq!(Config::parse(&text).unwrap().interface_style, InterfaceStyle::Classic, "{start:?} -> {text}");
        assert_eq!(style_in(&text).1, None, "the pick does not leave the keys in disagreement:\n{text}");
        let back = apply(&text, &Pick::InterfaceStyle(InterfaceStyle::Glass).changes()).unwrap();
        assert_eq!((Config::parse(&back).unwrap().interface_style, style_in(&back).1), (InterfaceStyle::Glass, None), "{back}");
    }
    assert!(Pick::InterfaceStyle(InterfaceStyle::Glass).changes_for("/x").is_empty(), "the style is the window's and no project's");
}

#[test]
fn the_reference_and_the_template_say_the_key() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `interface_style` |")).expect("REFERENCE.md has a row for interface_style");
    for word in ["`classic`", "`glass`", "Reduce transparency", "Increase contrast", "equal"] {
        assert!(row.contains(word), "the row of interface_style does not say {word}: {row}");
    }
    // MENDED to the new fact (A979c): the template names the word a person's own window wears until the file says, which is `glass` now (it named `classic`, "today's word").
    assert!(TEMPLATE.contains(&format!("# interface_style = \"{}\"", InterfaceStyle::UNTIL_SAID.word())), "the template has the key, commented out, with the word a window has");
}
