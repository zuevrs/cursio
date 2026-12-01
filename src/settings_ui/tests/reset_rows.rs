//! The Reset of a row (b3476) without a window: what a pick weighs, which choices are at their default by their own picks, which keys the button takes out and what the file comes to.

use super::*;
use crate::config_edit::{apply, Change};
use crate::settings_ui::row_reset;

#[test]
fn a_pick_weighs_by_what_it_makes_of_a_file_that_says_nothing() {
    let shipped = Config::default().font.size;
    let at_default = row_reset::weigh(&Pick::FontSize(shipped)).expect("a size is one key");
    assert!(at_default.is_default);
    assert_eq!(at_default.keys, [("font", "size")]);
    let moved = row_reset::weigh(&Pick::FontSize(shipped + 3.0)).expect("a size is one key");
    assert!(!moved.is_default);
    assert_eq!(moved.keys, [("font", "size")]);
}

#[test]
fn a_pick_that_does_more_than_set_keys_has_no_weight_and_so_no_button() {
    assert_eq!(row_reset::weigh(&Pick::ResetRow(vec![("font", "size")])), None, "a pick that takes a key out is not a row's value");
    assert_eq!(row_reset::weigh(&Pick::ResetRow(Vec::new())), None, "nor is one that does nothing");
}

#[test]
fn a_row_of_choices_has_a_reset_while_the_word_that_is_chosen_is_not_the_default_one() {
    // MENDED (his A1163d): the row of this test was `Thicker text`, which is a word of `Stroke weight` now; the blink of the cursor is three words that set one key.
    use crate::config::CursorBlink;
    let words = [CursorBlink::Off, CursorBlink::On, CursorBlink::Auto];
    let shipped = Config::default().terminal.cursor_blink;
    assert!(words.contains(&shipped), "the row of this test starts from a shipped word");
    assert_eq!(row_reset::of_choice(&words, &shipped, Pick::CursorBlink), None);
    for moved in words.into_iter().filter(|word| *word != shipped) {
        assert_eq!(row_reset::of_choice(&words, &moved, Pick::CursorBlink), Some(Pick::ResetRow(vec![("terminal", "cursor_blink")])), "{moved:?}");
    }
}

#[test]
fn a_pick_that_takes_the_older_keys_out_is_not_weighed_so_the_merged_rows_keep_a_reset_of_their_own() {
    // The weight of the strokes and the faces of bold and italic each stand for rows that said it more than once; a press writes the one word and takes the older keys out, which a weighing does not
    // know as a row's value, so the page gives these two rows the Reset by hand (`terminal_page`).
    use crate::config::{BoldItalic, StrokeWeight};
    for how in StrokeWeight::ALL {
        assert_eq!(row_reset::weigh(&Pick::StrokeWeight(how)), None, "{how:?}");
    }
    for how in [BoldItalic::Both, BoldItalic::Drawn, BoldItalic::Neither] {
        assert_eq!(row_reset::weigh(&Pick::FontBoldItalic(how)), None, "{how:?}");
    }
}

#[test]
fn the_place_of_the_tabs_is_put_back_by_every_key_that_any_place_writes() {
    use crate::config::TabsPlace;
    let places = [TabsPlace::Top, TabsPlace::Bottom, TabsPlace::Left, TabsPlace::Right];
    let shipped = TabsPlace::of(&Config::default());
    let moved = places.iter().find(|place| **place != shipped).expect("four places, one of them the shipped one");
    let Some(Pick::ResetRow(keys)) = row_reset::of_choice(&places, moved, Pick::TabsPlace) else { panic!("{moved:?} is not the shipped place") };
    for key in [("", "tabs"), ("", "strip_at"), ("", "tabs_side")] {
        assert!(keys.contains(&key), "{key:?} is a key of the place of the tabs: {keys:?}");
    }
    assert_eq!(row_reset::of_choice(&places, &shipped, Pick::TabsPlace), None);
}

#[test]
fn a_number_has_a_reset_while_what_it_shows_is_not_the_default() {
    let shipped = Config::default().font.line_height;
    assert_eq!(row_reset::of_number(&Pick::FontLineHeight(shipped)), None);
    assert_eq!(row_reset::of_number(&Pick::FontLineHeight(shipped + 0.4)), Some(Pick::ResetRow(vec![("font", "line_height")])));
}

#[test]
fn the_reset_pick_takes_each_key_out_and_the_file_keeps_everything_else() {
    let file = "# mine\ntheme = \"dark\"\n[font]\nsize = 17\nline_height = 1.4\n[terminal]\nscrollback = 5000\n";
    let pick = Pick::ResetRow(vec![("font", "size"), ("font", "line_height")]);
    assert_eq!(pick.changes(), vec![Change::Unset { table: "font", key: "size" }, Change::Unset { table: "font", key: "line_height" }]);
    let after = apply(file, &pick.changes()).expect("the file is a config");
    assert!(after.contains("# mine") && after.contains("theme = \"dark\"") && after.contains("scrollback = 5000"), "what is said around stays: {after}");
    assert!(!after.contains("size") && !after.contains("line_height") && !after.contains("[font]"), "the two keys and the table they leave empty are gone: {after}");
}
