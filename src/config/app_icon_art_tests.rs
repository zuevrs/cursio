//! The key `app_icon_art`: which artwork the app's icon shows in the Dock. It is `auto`, the one for the Mac's look, unless the file says `light`, `dark` or one of the three colourways
//! (`ember`, `moss`, `slate`); a word that is none of the six is told and not guessed at; a choice of Settings writes the key once; the template and the reference say it; the colours of
//! a colourway are the ones its picture was drawn with. What the Dock does with it is `dock_icon.rs`.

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
        assert!(Config::parse(bad).is_err(), "{bad}: a word that is none of the six is told, not guessed at");
    }
}

#[test]
fn the_six_words_are_each_their_own_and_the_other_icon_key_is_a_key_of_its_own() {
    let words: std::collections::BTreeSet<&str> = AppIconArt::ALL.iter().map(|art| art.word()).collect();
    assert_eq!(words.len(), 6, "the three words of before and the three colourways");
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
fn the_reference_has_a_row_with_the_default_and_the_six_words() {
    let row = row_of("app_icon_art");
    for art in AppIconArt::ALL {
        assert!(row.contains(&format!("\"{}\"", art.word())), "the row does not say {:?}: {row}", art.word());
    }
}

/// A file that was written before the colourways has one of the old three words, and each of them still means what it meant; the new words come after them in the list.
#[test]
fn a_file_written_before_the_colourways_reads_as_it_did() {
    for (word, art) in [("auto", AppIconArt::Auto), ("light", AppIconArt::Light), ("dark", AppIconArt::Dark)] {
        assert_eq!(Config::parse(&format!("app_icon_art = \"{word}\"\n")).unwrap().app_icon_art, art);
    }
    assert_eq!(&AppIconArt::ALL[..3], [AppIconArt::Auto, AppIconArt::Light, AppIconArt::Dark], "the colourways are listed after the three words of before");
}

/// Only a colourway has a plate to draw it from; the three that are the Mac's own look have none, and the colourways are three different ones.
#[test]
fn a_colourway_has_a_plate_and_the_looks_of_the_mac_have_none() {
    for art in AppIconArt::ALL {
        let colourway = matches!(art, AppIconArt::Ember | AppIconArt::Moss | AppIconArt::Slate);
        assert_eq!(art.plate().is_some(), colourway, "{art:?}");
    }
    let plates: std::collections::BTreeSet<_> = AppIconArt::ALL.iter().filter_map(|art| art.plate()).collect();
    assert_eq!(plates.len(), 3);
}

/// The table of colours has two copies, here and in the script that draws the pictures: one changed in one place and not in the other would show a card that is not
/// the icon the Dock gets.
#[test]
fn the_plates_are_the_colours_the_script_draws_the_pictures_with() {
    let root = crate::testkit::tree::root().to_str().expect("the tree is at a path that is text").to_string();
    let script = std::fs::read_to_string(format!("{root}/tools/make_app_icons.py")).expect("tools/make_app_icons.py");
    for art in AppIconArt::ALL {
        let Some((top, foot)) = art.plate() else { continue };
        let key = format!("\"{}\":", art.word());
        let line = script.lines().find(|line| line.trim_start().starts_with(&key)).unwrap_or_else(|| panic!("the script has no row for {}", art.word()));
        let numbers: Vec<u8> = line.split(|c: char| !c.is_ascii_digit()).filter(|part| !part.is_empty()).map(|part| part.parse().expect("a colour part")).collect();
        assert_eq!(numbers, [top, foot].concat(), "{}: {line}", art.word());
    }
}
