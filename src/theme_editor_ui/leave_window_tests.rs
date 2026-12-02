//! Leaving the scheme sheet (b4268): with a change that was not saved the sheet asks `Discard unsaved theme changes?` first, with two buttons, Discard and Keep editing, and
//! with nothing changed it goes at once. Every way out is the same way out: the key Escape, the cross at the corner, the button Close and the key that closes a pane. Keep
//! editing puts the question away and leaves the change where it was; Discard is what puts the window back in the look it wore (the sheet says `close`, and the shell does that).

use super::picker_window_tests::{PLANE, place, roomy, tap};
use super::window_tests::{ask, draw, heard, nord, press, says, sheet_over};
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const QUESTION: &str = "Discard unsaved theme changes?";

/// A key pressed in the window, as the sheet hears it.
fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &'static str) {
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse(name).expect("a key"), cx)).expect("the window is open");
    cx.run_until_parked();
}

/// The key that closes a pane, as the window delivers it: the action alone.
fn close_pane(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.dispatch_action(Box::new(crate::actions::ClosePane), cx)).expect("the window is open");
    cx.run_until_parked();
}

/// Whether the question is asked: in the words the sheet says of itself and in the two buttons that are drawn for it.
fn asking(cx: &mut TestAppContext, sheet: &super::window_tests::Sheet) -> bool {
    draw(cx, sheet);
    let said = says(cx, sheet).contains(&format!("asking: {QUESTION}"));
    let (discard, keep) = (probe::drawn_of("theme-editor-discard").is_some(), probe::drawn_of("theme-editor-keep").is_some());
    assert_eq!(said, discard, "the words and the Discard button come together");
    assert_eq!(said, keep, "the words and the Keep editing button come together");
    said
}

#[gpui_kit::test]
fn a_sheet_with_nothing_changed_goes_at_once_by_every_way_out(cx: &mut TestAppContext) {
    for way in ["theme-editor-close", "theme-editor-x", "escape", "close pane"] {
        let sheet = sheet_over(cx, nord(), false);
        match way {
            "escape" => key(cx, sheet.handle, "escape"),
            "close pane" => close_pane(cx, sheet.handle),
            door => press(cx, &sheet, door),
        }
        assert_eq!(heard(&sheet), ["close"], "{way}: nothing was changed, so nothing is asked");
        assert!(!asking(cx, &sheet), "{way}");
    }
}

#[gpui_kit::test]
fn a_sheet_whose_change_was_taken_back_goes_at_once_too(cx: &mut TestAppContext) {
    let sheet = sheet_over(cx, nord(), false);
    ask(cx, &sheet, |view, window, cx| view.type_in(Well::Accent, "#ff8040", window, cx));
    assert!(says(cx, &sheet).contains("changed: yes"));
    ask(cx, &sheet, |view, window, cx| view.press_revert(window, cx));
    assert!(says(cx, &sheet).contains("changed: no"));
    press(cx, &sheet, "theme-editor-close");
    assert_eq!(heard(&sheet).last().map(String::as_str), Some("close"), "{:?}", heard(&sheet));
    assert!(!asking(cx, &sheet));
}

#[gpui_kit::test]
fn a_sheet_with_a_change_asks_by_every_way_out_and_nothing_goes_until_it_is_answered(cx: &mut TestAppContext) {
    for way in ["theme-editor-close", "theme-editor-x", "escape", "close pane"] {
        let sheet = sheet_over(cx, nord(), false);
        ask(cx, &sheet, |view, window, cx| view.type_in(Well::Accent, "#ff8040", window, cx));
        let before = heard(&sheet);
        match way {
            "escape" => key(cx, sheet.handle, "escape"),
            "close pane" => close_pane(cx, sheet.handle),
            door => press(cx, &sheet, door),
        }
        assert!(asking(cx, &sheet), "{way}: a change that was not saved asks");
        assert_eq!(heard(&sheet), before, "{way}: the window is told nothing while the question is open");
        // The words are the sheet's own, and the sheet is still the one that was open.
        assert!(says(cx, &sheet).contains("accent: #ff8040"), "{way}: {}", says(cx, &sheet));
    }
}

#[gpui_kit::test]
fn keep_editing_puts_the_question_away_and_leaves_the_change_where_it_was(cx: &mut TestAppContext) {
    let sheet = sheet_over(cx, nord(), false);
    ask(cx, &sheet, |view, window, cx| {
        view.type_name("Night Shift", window, cx);
        view.type_in(Well::Accent, "#ff8040", window, cx);
    });
    let began = heard(&sheet);
    press(cx, &sheet, "theme-editor-close");
    assert!(asking(cx, &sheet));
    press(cx, &sheet, "theme-editor-keep");
    assert!(!asking(cx, &sheet), "the question is away");
    let said = says(cx, &sheet);
    for line in ["name: Night Shift", "accent: #ff8040", "changed: yes"] {
        assert!(said.contains(line), "{line} is still there in\n{said}");
    }
    assert_eq!(heard(&sheet), began, "nothing was told to the window: the colours it wears are the ones that were typed, and the sheet is open");
    // Asked again, it asks again; and Escape while it asks is Keep editing.
    key(cx, sheet.handle, "escape");
    assert!(asking(cx, &sheet));
    key(cx, sheet.handle, "escape");
    assert!(!asking(cx, &sheet), "Escape on the question keeps editing");
    assert!(says(cx, &sheet).contains("accent: #ff8040"));
    // The key that closes a pane does not answer the question for the person.
    press(cx, &sheet, "theme-editor-x");
    close_pane(cx, sheet.handle);
    assert!(asking(cx, &sheet), "a key that is pressed twice by a hand that meant one is not an answer");
    assert_eq!(heard(&sheet), began);
}

#[gpui_kit::test]
fn discard_is_the_answer_that_lets_the_sheet_go_and_typing_takes_the_question_away(cx: &mut TestAppContext) {
    let sheet = sheet_over(cx, nord(), false);
    ask(cx, &sheet, |view, window, cx| view.type_in(Well::Accent, "#ff8040", window, cx));
    press(cx, &sheet, "theme-editor-close");
    assert!(asking(cx, &sheet));
    // A person who types again has answered it: Keep editing.
    ask(cx, &sheet, |view, window, cx| view.type_in(Well::Cursor, "#00ff00", window, cx));
    assert!(!asking(cx, &sheet), "typing is editing");
    assert!(says(cx, &sheet).contains("cursor: #00ff00"));
    press(cx, &sheet, "theme-editor-x");
    assert!(asking(cx, &sheet));
    let before = heard(&sheet);
    press(cx, &sheet, "theme-editor-discard");
    assert_eq!(heard(&sheet).len(), before.len() + 1, "{:?}", heard(&sheet));
    assert_eq!(heard(&sheet).last().map(String::as_str), Some("close"), "{:?}", heard(&sheet));
    assert!(heard(&sheet).iter().all(|each| !each.starts_with("saved")), "nothing was written: {:?}", heard(&sheet));
}

/// A tall sheet over Nord with a colour changed and the question asked by the cross: what a person looks at when the buttons say Discard and Keep editing.
fn asked(cx: &mut TestAppContext) -> super::window_tests::Sheet {
    let sheet = sheet_over(cx, nord(), false);
    roomy(cx, &sheet);
    ask(cx, &sheet, |view, window, cx| view.type_in(Well::Accent, "#ff8040", window, cx));
    press(cx, &sheet, "theme-editor-x");
    assert!(asking(cx, &sheet), "the premise: the question is asked");
    sheet
}

/// What changes the draft is editing, whether it is typed or not: the question stays only for a sheet whose person has not touched it since, so Save and Revert are the buttons
/// again after the dice, a point of the picker or a swatch let go on another, as they are after typing.
#[gpui_kit::test]
fn the_dice_is_editing_and_takes_the_question_away_as_typing_does(cx: &mut TestAppContext) {
    let sheet = asked(cx);
    let before = says(cx, &sheet);
    press(cx, &sheet, "theme-editor-name-dice");
    assert_ne!(says(cx, &sheet).lines().find(|line| line.starts_with("  name: ")), before.lines().find(|line| line.starts_with("  name: ")), "the premise: the name is another one");
    assert!(!asking(cx, &sheet), "the dice is editing");
}

#[gpui_kit::test]
fn a_point_of_the_picker_is_editing_and_takes_the_question_away_as_typing_does(cx: &mut TestAppContext) {
    let sheet = asked(cx);
    press(cx, &sheet, "theme-editor-accent-swatch");
    draw(cx, &sheet);
    assert!(asking(cx, &sheet), "opening the picker changes nothing, so the question stays");
    let before = says(cx, &sheet);
    tap(cx, &sheet, place(PLANE, 0.82, 0.35));
    assert_ne!(says(cx, &sheet), before, "the premise: the colour of the point is another colour");
    assert!(!asking(cx, &sheet), "a point of the picker is editing");
}

#[gpui_kit::test]
fn a_swatch_let_go_on_another_is_editing_and_takes_the_question_away_as_typing_does(cx: &mut TestAppContext) {
    let sheet = asked(cx);
    let before = says(cx, &sheet);
    ask(cx, &sheet, |view, window, cx| view.swap_swatches(1, 12, window, cx));
    assert_ne!(says(cx, &sheet), before, "the premise: two colours of the terminal changed places");
    assert!(!asking(cx, &sheet), "carrying a swatch onto another is editing");
}
