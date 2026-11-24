//! The key `[terminal] grid_anchor` (b3505, experimental): `top` until the file says another (the spare height of a pane is under its last row, as it always was), the two words are read in any
//! case and are what the settings write, a word that is neither is `top` and the rest of the file is kept, and the template names the key at its default in the table it belongs to. The
//! reference's line for it is held in `reference_tests.rs`.

use super::*;
use crate::config_edit::{Pick, apply};

#[test]
fn a_file_that_says_nothing_leaves_the_spare_height_under_the_last_row() {
    assert_eq!(Config::default().terminal.grid_anchor, GridAnchor::Top);
    assert_eq!(Config::parse("").unwrap().terminal.grid_anchor, GridAnchor::Top);
    let other = Config::parse("[terminal]\nscrollback = 500\n").unwrap();
    assert_eq!(other.terminal.grid_anchor, GridAnchor::Top, "the other keys of the table do not move it");
}

#[test]
fn the_two_anchors_have_their_words_and_the_words_read_back_in_any_case() {
    for (word, anchor) in [("top", GridAnchor::Top), ("bottom", GridAnchor::Bottom)] {
        assert_eq!(anchor.word(), word);
        let config = Config::parse(&format!("[terminal]\ngrid_anchor = \"{word}\"\n")).unwrap();
        assert_eq!(config.terminal.grid_anchor, anchor, "{word}");
        assert_eq!(GridAnchor::from_word(&word.to_ascii_uppercase()), Some(anchor), "{word}: in capitals");
        assert_eq!(GridAnchor::from_word(&format!(" {word}  ")), Some(anchor), "{word}: spaces round the word are not part of it");
    }
    assert_eq!(GridAnchor::from_word("middle"), None);
}

#[test]
fn a_word_that_is_no_anchor_is_top_and_the_rest_of_the_file_is_kept() {
    for said in ["\"middle\"", "\"\"", "2", "true", "[\"bottom\"]"] {
        let text = format!("[terminal]\nscrollback = 777\ngrid_anchor = {said}\ncopy_on_select = true\n");
        let config = Config::parse(&text).unwrap_or_else(|why| panic!("grid_anchor = {said}: the file is read: {why:?}"));
        let kept = (config.terminal.scrollback, config.terminal.copy_on_select, config.terminal.grid_anchor);
        assert_eq!(kept, (777, true, GridAnchor::Top), "grid_anchor = {said}");
    }
}

#[test]
fn the_settings_write_the_word_and_it_reads_back_as_the_anchor() {
    for anchor in [GridAnchor::Top, GridAnchor::Bottom] {
        let written = apply("", &Pick::GridAnchor(anchor).changes()).unwrap();
        assert!(written.contains(&format!("grid_anchor = \"{}\"", anchor.word())), "{written}");
        assert_eq!(Config::parse(&written).unwrap().terminal.grid_anchor, anchor, "{written}");
    }
}

#[test]
fn the_template_names_the_key_at_its_default_in_the_terminal_table_and_it_reads_back() {
    let line = "# grid_anchor = \"top\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    let config = Config::parse(&format!("[terminal]\n{}\n", &line[2..])).unwrap();
    assert_eq!(config.terminal.grid_anchor, GridAnchor::Top);
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# [terminal]") < at("# grid_anchor") && at("# smooth_resize") < at("# grid_anchor"));
    assert!(at("# grid_anchor") < at("# [window]"));
}
