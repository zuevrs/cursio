//! The sixteen colours of the terminal in the sheet (b3355): two rows of swatches, ANSI Standard and ANSI Bright, that are the colours the look has. The one that
//! is pressed has the field under the rows that it is typed in, and what is typed there is worn by the window, put back by Revert and written with the look.

use super::window_tests::{ask, draw, folder_of_looks, heard, nord, press, says, sheet_over};
use super::*;
use crate::theme::schemes;
use alacritty_terminal::vte::ansi::Rgb;
use gpui_kit::TestAppContext;

/// The words of the sixteen colours as the names of their swatches have them, in the order of their numbers.
const WORDS: [&str; 16] = [
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "white",
    "bright_black",
    "bright_red",
    "bright_green",
    "bright_yellow",
    "bright_blue",
    "bright_magenta",
    "bright_cyan",
    "bright_white",
];

fn swatch(word: &str) -> String {
    format!("theme-editor-ansi-{word}")
}

fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    Rgb { r, g, b }
}

/// What the sheet says of a colour of the terminal: its text and the colour that is worn, as `1a2b3c (worn 1a2b3c)`.
fn said_of(said: &str, word: &str) -> Option<String> {
    said.lines().find_map(|line| line.strip_prefix(format!("  ansi {word}: ").as_str()).map(str::to_string))
}

fn as_it_stands(colour: Rgb) -> Option<String> {
    let hex = edit::hex(colour);
    Some(format!("{hex} (worn {hex})"))
}

#[gpui_kit::test]
fn the_sixteen_colours_of_the_terminal_are_two_rows_of_swatches_in_the_colours_the_look_has(cx: &mut TestAppContext) {
    let sheet = sheet_over(cx, nord(), false);
    draw(cx, &sheet);
    let at = |word: &str| probe::drawn_of(&swatch(word)).unwrap_or_else(|| panic!("{word} is drawn"));
    // The standard colours stand in a row from the left in the order of their numbers, and the bright ones in a row under them, each under its own.
    for pair in WORDS[..8].windows(2).chain(WORDS[8..].windows(2)) {
        let (a, b) = (at(pair[0]), at(pair[1]));
        assert!(a.0 < b.0 && (a.1 - b.1).abs() < 1.0, "{pair:?} stand in a row from the left");
    }
    for (standard, bright) in WORDS[..8].iter().zip(&WORDS[8..]) {
        let (a, b) = (at(standard), at(bright));
        assert!(a.1 < b.1 && (a.0 - b.0).abs() < 1.0, "{bright} stands under {standard}");
    }
    // What the sheet says of them is what the look has, and none is picked, so the field of a colour is not there.
    let said = says(cx, &sheet);
    for (number, word) in WORDS.iter().enumerate() {
        assert_eq!(said_of(&said, word), as_it_stands(nord().term.ansi[number]), "{word}");
    }
    assert!(probe::drawn_of("theme-editor-ansi-hex").is_none(), "the field comes with the colour that is pressed");
    assert!(!said.contains("picked:"), "{said}");
}

#[gpui_kit::test]
fn a_swatch_that_is_pressed_is_the_colour_that_the_field_under_the_rows_edits_and_what_is_typed_is_worn(cx: &mut TestAppContext) {
    let sheet = sheet_over(cx, nord(), false);
    press(cx, &sheet, &swatch("red"));
    draw(cx, &sheet);
    assert!(probe::drawn_of("theme-editor-ansi-hex").is_some(), "the field of the colour that was pressed");
    assert!(says(cx, &sheet).contains("picked: red"));
    let before = heard(&sheet).len();
    ask(cx, &sheet, |view, window, cx| assert!(view.type_field("red", "#ff0000", window, cx)));
    let said = says(cx, &sheet);
    assert_eq!(said_of(&said, "red"), Some("#ff0000 (worn #ff0000)".to_string()));
    assert_eq!(said_of(&said, "bright_red"), as_it_stands(nord().term.ansi[9]), "the others are untouched");
    assert!(said.contains("changed: yes"), "{said}");
    assert!(heard(&sheet)[before..].iter().any(|each| each == "preview"), "the window is asked to wear it: {:?}", heard(&sheet));
    // Another swatch pressed takes the field, with the colour it has; the colour typed before stays.
    press(cx, &sheet, &swatch("bright_blue"));
    let said = says(cx, &sheet);
    assert!(said.contains("picked: bright_blue"), "{said}");
    assert_eq!(said_of(&said, "red"), Some("#ff0000 (worn #ff0000)".to_string()));
    // The swatch that is picked, pressed again, is put away, and the field with it.
    press(cx, &sheet, &swatch("bright_blue"));
    draw(cx, &sheet);
    assert!(probe::drawn_of("theme-editor-ansi-hex").is_none());
    assert!(!says(cx, &sheet).contains("picked:"));
}

#[gpui_kit::test]
fn the_colours_of_the_terminal_that_were_typed_are_written_with_the_look_and_a_half_written_one_stops_the_save(cx: &mut TestAppContext) {
    let (dir, own) = folder_of_looks("editor-ansi");
    let sheet = sheet_over(cx, nord(), false);
    ask(cx, &sheet, |view, window, cx| {
        view.type_name("Warm Reds", window, cx);
        assert!(view.type_field("red", "#ff0000", window, cx));
        assert!(view.type_field("bright_blue", "#0000ff", window, cx));
        assert!(view.type_field("green", "#00ff", window, cx));
    });
    let said = says(cx, &sheet);
    assert!(said.contains("ansi green: #00ff (worn ") && said.contains("\n    says: Write it as #rrggbb"), "{said}");
    ask(cx, &sheet, |view, _, cx| view.press_save(cx));
    let said = says(cx, &sheet);
    assert!(said.contains("save says: ") && !said.contains("save says: \n"), "the save refused with a reason: {said}");
    assert!(heard(&sheet).iter().all(|each| !each.starts_with("saved")), "{:?}", heard(&sheet));
    assert_eq!(std::fs::read_dir(&dir).expect("the folder").count(), 0, "a refusal writes nothing");
    // Mended, it is saved with the three that were typed and the thirteen that were not.
    ask(cx, &sheet, |view, window, cx| assert!(view.type_field("green", "#00ff00", window, cx)));
    ask(cx, &sheet, |view, _, cx| view.press_save(cx));
    assert_eq!(heard(&sheet).last().map(String::as_str), Some("saved warm-reds"), "{:?}", heard(&sheet));
    assert!(own.reload(&dir).is_empty(), "a file the reader takes");
    let kept = schemes::find("warm-reds").expect("it is in the list now");
    let mut wanted = nord().term.ansi;
    wanted[1] = rgb(255, 0, 0);
    wanted[2] = rgb(0, 255, 0);
    wanted[12] = rgb(0, 0, 255);
    assert_eq!(kept.term.ansi, wanted);
    drop(own);
}

#[gpui_kit::test]
fn revert_puts_back_the_colours_of_the_terminal_and_the_field_under_the_rows_says_the_one_it_has_again(cx: &mut TestAppContext) {
    let sheet = sheet_over(cx, nord(), false);
    ask(cx, &sheet, |view, window, cx| assert!(view.type_field("blue", "#123456", window, cx)));
    assert_eq!(said_of(&says(cx, &sheet), "blue"), Some("#123456 (worn #123456)".to_string()));
    press(cx, &sheet, "theme-editor-revert");
    let said = says(cx, &sheet);
    assert_eq!(said_of(&said, "blue"), as_it_stands(nord().term.ansi[4]), "{said}");
    assert!(said.contains("changed: no"), "{said}");
    assert!(said.contains("picked: blue"), "the colour that was picked stays so");
}
