//! The dice at the right end of the name's field of the scheme sheet: a press puts a made-up name of two words in the field, a name that no look has and that is not
//! the one the field said; the field is still one to type in, and what it says is what Save writes.

use super::window_tests::{Sheet, ask, draw, folder_of_looks, heard, nord, press, says, sheet_over};
use super::*;
use crate::theme::schemes;
use gpui_kit::TestAppContext;

const DICE: &str = "theme-editor-name-dice";

/// The name the draft has, as the sheet says it.
fn name_of(said: &str) -> String {
    said.lines().find_map(|line| line.strip_prefix("  name: ")).unwrap_or_else(|| panic!("the sheet says a name:\n{said}")).to_string()
}

/// What the sheet's view says of itself, read where the window can be asked.
fn read<T>(cx: &mut TestAppContext, sheet: &Sheet, what: impl FnOnce(&ThemeEditorView, &gpui_kit::App) -> T) -> T {
    let mut out = None;
    ask(cx, sheet, |view, _, cx| out = Some(what(view, cx)));
    out.expect("the window answered")
}

/// What the name's field itself holds.
fn field_text(cx: &mut TestAppContext, sheet: &Sheet) -> String {
    read(cx, sheet, |view, cx| view.name.read(cx).text().to_string())
}

/// The name that the dice makes at its next press, when nothing is taken.
fn next_name(cx: &mut TestAppContext, sheet: &Sheet, more: usize) -> String {
    read(cx, sheet, |view, _| names::made_up(view.dice + more, &|_| false))
}

#[gpui_kit::test]
fn the_dice_stands_inside_the_name_field_at_its_right_end(cx: &mut TestAppContext) {
    let sheet = sheet_over(cx, nord(), false);
    draw(cx, &sheet);
    let well = probe::drawn_of("theme-editor-name").expect("the name's field is drawn");
    let dice = probe::drawn_of(DICE).expect("the dice is drawn");
    assert!(dice.0 >= well.0 && dice.0 + dice.2 <= well.0 + well.2, "the dice is within the field's width: {dice:?} in {well:?}");
    assert!(dice.0 > well.0 + well.2 / 2.0, "and in the right half of it: {dice:?} in {well:?}");
}

#[gpui_kit::test]
fn a_press_of_the_dice_puts_a_made_up_name_of_two_words_in_the_field_and_the_draft_and_the_field_stays_one_to_type_in(cx: &mut TestAppContext) {
    let sheet = sheet_over(cx, nord(), false);
    let before = field_text(cx, &sheet);
    press(cx, &sheet, DICE);
    let made = name_of(&says(cx, &sheet));
    assert_ne!(made, before, "the name is another one");
    assert_eq!(field_text(cx, &sheet), made, "the field says what the draft has");
    let (adjective, noun) = made.split_once(' ').expect("two words");
    assert!(names::ADJECTIVES.contains(&adjective) && names::NOUNS.contains(&noun), "{made}");
    assert!(!says(cx, &sheet).contains("name says"), "a made-up name is a name that can be kept: {}", says(cx, &sheet));
    press(cx, &sheet, DICE);
    let again = name_of(&says(cx, &sheet));
    assert_ne!(again, made, "the next press is the next name");
    // The field is still one to type in: what is typed over the made-up name is the name.
    ask(cx, &sheet, |view, window, cx| view.type_name("Dusk", window, cx));
    assert_eq!(name_of(&says(cx, &sheet)), "Dusk");
    assert_eq!(field_text(cx, &sheet), "Dusk");
}

#[gpui_kit::test]
fn a_name_that_a_look_has_is_never_made_and_neither_is_the_one_the_field_says(cx: &mut TestAppContext) {
    let sheet = sheet_over(cx, nord(), false);
    let (next, after) = (next_name(cx, &sheet, 0), next_name(cx, &sheet, 1));
    // A look of the person's own that has the very name the dice would make next, with its capitals changed: the case is not what tells names apart.
    ask(cx, &sheet, |view, _, _| view.others.push(("mine".to_string(), next.to_uppercase())));
    press(cx, &sheet, DICE);
    assert_eq!(name_of(&says(cx, &sheet)), after, "the name that is taken is passed over: the next of the walk stands in");
    // The field says the name that the dice would make next: the press makes another.
    let following = next_name(cx, &sheet, 0);
    ask(cx, &sheet, |view, window, cx| view.type_name(&following.to_lowercase(), window, cx));
    press(cx, &sheet, DICE);
    let made = name_of(&says(cx, &sheet));
    assert_ne!(made.to_lowercase(), following.to_lowercase(), "a press always changes the name");
}

#[gpui_kit::test]
fn a_press_takes_the_words_of_a_refusal_away_and_the_name_it_made_is_the_one_that_is_saved(cx: &mut TestAppContext) {
    let (dir, own) = folder_of_looks("editor-dice");
    let sheet = sheet_over(cx, nord(), false);
    ask(cx, &sheet, |view, window, cx| view.type_name("Nord", window, cx));
    ask(cx, &sheet, |view, _, cx| view.press_save(cx));
    assert!(says(cx, &sheet).contains("save says: There is already a scheme called Nord"), "{}", says(cx, &sheet));
    press(cx, &sheet, DICE);
    assert!(!says(cx, &sheet).contains("save says"), "the refusal's words are gone with the name they were about");
    let made = name_of(&says(cx, &sheet));
    ask(cx, &sheet, |view, _, cx| view.press_save(cx));
    let last = heard(&sheet).last().cloned().unwrap_or_default();
    assert!(last.starts_with("saved "), "{:?}", heard(&sheet));
    assert!(own.reload(&dir).is_empty(), "the file is a look the reader takes");
    let kept = schemes::find(last.trim_start_matches("saved ")).expect("the look is in the list now");
    assert_eq!(kept.name, made, "the look is called what the dice made");
    drop(own);
}
