//! The number before the `=` of a `palette` entry of a Ghostty config is read as Ghostty reads it: in decimal, or after `0x`, `0o` or `0b`, and with a plus sign ahead of it. Words that
//! are no such number leave the palette as it was, and so does an index past the 256.

use super::*;

fn imported(text: &str) -> Imported {
    ghostty::parse(text, &|_| None)
}

#[test]
fn a_palette_index_in_hex_octal_binary_or_with_a_plus_sign_is_that_colour_of_the_sixteen() {
    for (index, at) in [("0x1", 1usize), ("0X0A", 10), ("0x0f", 15), ("0o7", 7), ("0b11", 3), ("+2", 2), (" 4 ", 4), ("10", 10), ("08", 8)] {
        let came = imported(&format!("palette = {index}=#102030\n"));
        let palette = came.colours.as_ref().unwrap_or_else(|| panic!("{index:?} came as a colour"));
        assert_eq!(palette.ansi[at], [0x10, 0x20, 0x30], "{index:?} is colour {at}");
    }
}

#[test]
fn words_that_are_no_palette_index_change_nothing() {
    for index in ["0x", "0xg", "0b2", "0o8", "1.5", "-1", "+-2", "++2", "0x+5", "", "one", "\u{e9}"] {
        let came = imported(&format!("palette = {index}=#102030\n"));
        assert!(came.colours.is_none(), "{index:?} is no index, and nothing of the palette came");
    }
}

#[test]
fn an_index_past_the_sixteen_is_counted_as_left_out_whatever_way_it_is_written() {
    for index in ["200", "0xC8", "0o310", "0b11001000"] {
        let came = imported(&format!("palette = {index}=#102030\n"));
        // Mended to the new fact: one colour is `1 colour`, and no longer `1 colours`.
        assert!(came.skipped.iter().any(|skipped| skipped.what == "1 colour"), "{index:?} is past the 16: {:?}", came.skipped.iter().map(|each| each.what.as_str()).collect::<Vec<_>>());
    }
}
