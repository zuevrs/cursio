//! The number beside each colour of the scheme sheet (b2773): the contrast, to 1, of the pair the colour is read in, with a tick when it reaches the floor of
//! that pair and a cross when it does not. The figures themselves are tried against the contrast table's own recipes in `edit/readings.rs`; here is what the
//! window does with them: a cell is drawn beside every colour but the background, its number follows what is typed, and a colour that cannot be read is
//! told in it.

use super::window_tests::{ask, draw, nord, says, sheet_over};
use super::*;
use gpui_kit::TestAppContext;

/// The line that the sheet says of what the colour of this well reads at, or none.
fn reads_of(said: &str, word: &str) -> Option<String> {
    let mut lines = said.lines().skip_while(|line| !line.starts_with(&format!("  {word}: ")));
    lines.next()?;
    lines.take_while(|line| line.starts_with("    ")).find_map(|line| line.trim().strip_prefix("reads: ").map(str::to_string))
}

#[gpui_kit::test]
fn a_number_is_drawn_beside_every_colour_but_the_background_and_what_it_says_is_dumped_for_a_script(cx: &mut TestAppContext) {
    let sheet = sheet_over(cx, nord(), false);
    draw(cx, &sheet);
    for well in [Well::Text, Well::Accent, Well::Cursor, Well::Selection] {
        let name = format!("theme-editor-{}-contrast", well.word());
        assert!(probe::drawn_of(&name).is_some(), "{name} is drawn beside its field");
    }
    assert!(probe::drawn_of("theme-editor-background-contrast").is_none(), "the background is what the others are read on: it has the word of its family");
    assert!(probe::drawn_of("theme-editor-family").is_some());
    let said = says(cx, &sheet);
    for word in ["text", "accent", "cursor", "selection"] {
        let reads = reads_of(&said, word).unwrap_or_else(|| panic!("{word} has a line of what it reads at in\n{said}"));
        assert!(reads.contains(" : 1 pass (needs "), "{word}: {reads}");
    }
    assert_eq!(reads_of(&said, "background"), None, "{said}");
}

#[gpui_kit::test]
fn the_number_follows_what_is_typed_and_a_colour_that_cannot_be_read_is_told_in_it(cx: &mut TestAppContext) {
    let sheet = sheet_over(cx, nord(), false);
    let began = reads_of(&says(cx, &sheet), "text").expect("a line for the text");
    assert!(began.contains(" pass "), "{began}");
    // The text in the colour of the pane: the number is the lowest there is, and the pair is told as failed.
    let pane = edit::hex(nord().term.bg);
    ask(cx, &sheet, |view, window, cx| view.type_in(Well::Text, &pane, window, cx));
    let typed = reads_of(&says(cx, &sheet), "text").expect("a line for the text");
    assert!(typed.starts_with("1.0 : 1 fail (needs 4.5 : 1)"), "{typed}");
    draw(cx, &sheet);
    assert!(probe::drawn_of("theme-editor-text-contrast").is_some(), "the cell stays drawn when it fails");
    // Half a colour is no colour yet: the number is the one that the whole colour before it made.
    ask(cx, &sheet, |view, window, cx| view.type_in(Well::Text, "#d8de", window, cx));
    assert_eq!(reads_of(&says(cx, &sheet), "text"), Some(typed.clone()));
    // A colour that reads well again says so, and Revert puts the first number back with the first colour.
    ask(cx, &sheet, |view, window, cx| view.type_in(Well::Text, "#eceff4", window, cx));
    assert!(reads_of(&says(cx, &sheet), "text").expect("a line for the text").contains(" pass "));
    ask(cx, &sheet, |view, window, cx| view.type_in(Well::Text, &pane, window, cx));
    ask(cx, &sheet, |view, window, cx| view.press_revert(window, cx));
    assert_eq!(reads_of(&says(cx, &sheet), "text"), Some(began));
}
