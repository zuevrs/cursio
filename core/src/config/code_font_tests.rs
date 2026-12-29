//! `font.code_family` and `font.code_size`, the family and the size of the code of a Thread, its diffs and the files that are previewed: the panes' own family and the usual size for a file that says nothing,
//! a size held to its range and never a refused file, one key each under `[font]` when the setting writes it, and the template and the reference that carry the keys.

use super::*;
use crate::config_edit::{Pick, apply};

fn font_of(lines: &str) -> FontConfig {
    Config::parse(&format!("[font]\n{lines}\n")).unwrap().font
}

#[test]
fn a_file_that_says_nothing_sets_code_in_the_family_of_the_panes_at_the_size_it_always_had() {
    for text in ["", "[font]\nsize = 13\n", TEMPLATE] {
        let font = Config::parse(text).unwrap().font;
        assert_eq!(font.code_family.trim(), "", "{text:?}");
        assert_eq!(font.code_size, 100.0, "{text:?}");
        assert_eq!(font.code_mono(), font.family, "code is set in the family of the panes: {text:?}");
        assert_eq!(font.code_share(), 1.0, "{text:?}");
    }
    assert_eq!(FontConfig::default().code_share(), 1.0);
}

#[test]
fn a_family_that_is_named_is_the_one_code_is_set_in_and_one_that_is_empty_or_spaces_is_the_panes_own() {
    let font = font_of("family = \"Fira Code\"\ncode_family = \" JetBrains Mono \"");
    assert_eq!(font.code_mono(), "JetBrains Mono", "named, without the spaces at its ends");
    assert_eq!(font.family, "Fira Code", "the family of the panes is not moved by it");
    for line in ["code_family = \"\"", "code_family = \"   \""] {
        let font = font_of(&format!("family = \"Fira Code\"\n{line}"));
        assert_eq!(font.code_mono(), "Fira Code", "{line}: the panes' own");
    }
}

#[test]
fn the_size_is_a_share_held_to_its_range_and_a_value_that_is_no_number_is_the_usual_size() {
    for value in ["100", "130", "90.0", "70", "200"] {
        let want: f32 = value.parse().unwrap();
        assert_eq!(font_of(&format!("code_size = {value}")).code_size, want, "code_size = {value}");
    }
    let (least, most) = CODE_SIZES;
    for (value, want) in [("10", least), ("0", least), ("-5", least), ("500", most), ("1e9", most), ("-inf", 100.0), ("+inf", 100.0), ("nan", 100.0)] {
        let font = font_of(&format!("code_size = {value}\nsize = 15"));
        assert_eq!(font.code_size, want, "code_size = {value} is held to the range, and is the usual size where it is no number");
        assert_eq!(font.size, 15.0, "the keys beside it are read: code_size = {value}");
    }
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str, key: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with(&format!("{key} ")) || line.trim_start().starts_with(&format!("{key}="))).count()
}

#[test]
fn the_settings_write_one_key_each_under_font_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\n\n[font]\nsize = 15\nthin = \"light\"\n"] {
        let before = Config::parse(start).unwrap().font;
        let sized = apply(start, &Pick::FontCodeSize(130.0).changes()).unwrap();
        let font = Config::parse(&sized).unwrap().font;
        assert_eq!(font.code_size, 130.0, "{sized}");
        assert_eq!((font.size, font.thin, font.family.clone(), font.code_mono().to_string()), (before.size, before.thin, before.family.clone(), before.code_mono().to_string()), "the font is as it was");
        assert_eq!(keys(&sized, "code_size"), 1, "one key is written, never two:\n{sized}");
        let named = apply(&sized, &Pick::FontCodeFamily("JetBrains Mono".into()).changes()).unwrap();
        let font = Config::parse(&named).unwrap().font;
        assert_eq!((font.code_mono(), font.code_size), ("JetBrains Mono", 130.0), "{named}");
        assert_eq!(keys(&named, "code_family"), 1, "one key is written, never two:\n{named}");
        let again = apply(&named, &Pick::FontCodeSize(80.0).changes()).unwrap();
        assert_eq!(Config::parse(&again).unwrap().font.code_size, 80.0);
        assert_eq!(keys(&again, "code_size"), 1, "the same key is changed in place");
        // The panes' own family again: the one the file names is gone from what a pane of code is set in.
        let back = apply(&again, &Pick::FontCodeFamily(String::new()).changes()).unwrap();
        let font = Config::parse(&back).unwrap().font;
        assert_eq!(font.code_mono(), font.family, "{back}");
        assert!(keys(&back, "code_family") <= 1, "never two keys:\n{back}");
    }
}

#[test]
fn the_template_and_the_reference_name_the_keys_and_their_lines_are_valid_when_they_are_turned_on() {
    let line = |key: &str| TEMPLATE.lines().find(|line| line.starts_with(&format!("# {key} = "))).unwrap_or_else(|| panic!("{key} is in the template")).to_string();
    // The lines as a person turns them on: the `# ` taken off.
    let font = font_of(&format!("{}\n{}", &line("code_family")[2..], &line("code_size")[2..]));
    assert_eq!((font.code_family.as_str(), font.code_size), ("", 100.0));
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    assert!(reference.contains("`code_family`") && reference.contains("`code_size`"), "docs/REFERENCE.md names both keys");
}
