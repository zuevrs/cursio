//! The key `app_icon_art`: which artwork the app's icon shows in the Dock. It is `auto`, the one for the Mac's look, unless the file says `light` or `dark`; a word that is none of the three is
//! told and not guessed at; a choice of Settings writes the key once; the template and the reference say it. What the Dock does with it is `dock_icon.rs`.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

fn row_of(key: &str) -> &'static str {
    let start = format!("| `{key}` |");
    REFERENCE.lines().find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("REFERENCE.md has no row for `{key}`"))
}

#[test]
fn the_artwork_is_automatic_unless_the_file_says_a_word_and_a_word_that_is_none_is_told() {
    assert_eq!(Config::default().app_icon_art, AppIconArt::Auto);
    assert_eq!(Config::parse("").unwrap().app_icon_art, AppIconArt::Auto);
    for art in AppIconArt::ALL {
        assert_eq!(Config::parse(&format!("app_icon_art = \"{}\"", art.word())).unwrap().app_icon_art, art);
    }
    for bad in ["app_icon_art = \"blue\"", "app_icon_art = true", "app_icon_art = 1", "app_icon_art = \"Dark\""] {
        assert!(Config::parse(bad).is_err(), "{bad}: a word that is none of the three is told, not guessed at");
    }
}

#[test]
fn the_three_words_are_each_their_own_and_the_other_icon_key_is_a_key_of_its_own() {
    let words: std::collections::BTreeSet<&str> = AppIconArt::ALL.iter().map(|art| art.word()).collect();
    assert_eq!(words.len(), 3);
    // Where the icon is (`[menubar] dock`) and which artwork it has are two keys: one does not write the other.
    let both = Config::parse("app_icon_art = \"dark\"\n[menubar]\ndock = false\n").unwrap();
    assert_eq!((both.app_icon_art, both.menubar.dock), (AppIconArt::Dark, false));
}

#[test]
fn the_template_says_the_key_in_a_comment_that_is_the_default() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# app_icon_art ")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line.lines().count(), 1);
    assert_eq!(Config::parse(&line).unwrap().app_icon_art, AppIconArt::Auto, "the template's line is the default");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("app_icon_art ")), "nothing is written until the person chooses");
}

#[test]
fn the_choices_write_the_key_once_and_are_read_back() {
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        for art in AppIconArt::ALL {
            let text = apply(start, &Pick::AppIconArt(art).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().app_icon_art, art, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("app_icon_art = ")).count(), 1, "{text}");
        }
    }
}

#[test]
fn the_reference_has_a_row_with_the_default_and_the_three_words() {
    let row = row_of("app_icon_art");
    for word in ["\"auto\"", "\"light\"", "\"dark\""] {
        assert!(row.contains(word), "the row does not say {word}: {row}");
    }
}
