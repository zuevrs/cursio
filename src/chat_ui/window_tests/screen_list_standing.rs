//! What the list of the screen button says of what stands behind a no of macOS (`screen_offer::Why`, `screen_choose::refreshed`), and how it comes to say it: macOS says no to the program that is
//! running, which is also what it says to a copy that was running when the person switched the screen on in System Settings, to a trial window, to a build that is signed for itself only, and to a
//! program that is asked and does not answer. The list tells these apart by what a new program, started for the purpose, says (`screen::no_told`), so a person is not sent to Settings for a switch
//! that is on already, and is not told that macOS refused where nothing was asked. The press does not wait for that program: the list is open at once with a line that says it is looking, and is made
//! again in the same place when the program has answered. The new program is the test's own (`screen::pretend_second`), the copy is one that a test names (`screen::pretend_build`), and the
//! controller and the screen are not there, so no window is looked at, nothing is asked of macOS and no agent runs.

use super::composer_axis::drawn_in;
use super::menus_and_slash::{drawn_again, names_with};
use super::mentions_and_drafts::click_on;
use super::screen_list_notes::{Drawn, Reset, has, macos_says, monitor, open_the_list, put_the_list_away};
use super::screen_share::{Connected, hello};
use super::*;
use crate::chat_ui::attach_window::eyes_in_test;
use crate::chat_ui::screen_offer::{Counting, outside_in_test};
use crate::screen::Access;
use crate::screen::leave::{Build, Signature};
use crate::testkit::screen::{pretend_access, pretend_build, pretend_second};
use crate::window_capture::StandIn;
use std::sync::Arc;

/// Every line that a list may say of what stands behind a no, in the order that the list draws them.
const LINES: [&str; 5] = ["chat-screen-checking", "chat-screen-restart", "chat-screen-unchecked", "chat-screen-blind", "chat-screen-copy"];

fn said(open: &Drawn) -> Vec<&'static str> {
    LINES.iter().copied().filter(|name| has(open, name)).collect()
}

fn a_build(trial: bool, bundled: bool, signature: Signature) -> Build {
    Build { trial, bundled, signature }
}

#[gpui_kit::test]
fn where_cursio_was_allowed_while_it_ran_the_list_says_to_open_it_again_and_does_not_send_the_person_to_a_switch_that_is_on(cx: &mut TestAppContext) {
    let _reset = Reset;
    let _held = Connected::with_displays(vec![monitor(1, "Built-in Display")]);
    // The program that runs is told no by macOS, and the program that is started now is let: the switch was turned on after this one began.
    macos_says(false);
    pretend_second(Some(true));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    let open = open_the_list(cx, handle);
    assert_eq!(said(&open), vec!["chat-screen-restart"], "only the line that says to open Cursio again: {:?}", names_with(&open, "chat-screen"));
    assert!(!has(&open, "chat-screen-permissions"), "the way to the page of permissions is not offered for a switch that is on: {:?}", names_with(&open, "chat-screen"));
    assert!(has(&open, "chat-screen-window") && has(&open, "chat-screen-display-1"), "what can be chosen is still offered: {:?}", names_with(&open, "chat-screen"));
    assert!(open["chat-screen-restart"].1 < open["chat-screen-window"].1, "and the line comes first: {:?}", names_with(&open, "chat-screen"));
    put_the_list_away(cx, handle);
}

#[gpui_kit::test]
fn a_copy_that_macos_may_know_by_another_entry_is_named_and_a_plain_refusal_is_not_blamed_on_the_copy(cx: &mut TestAppContext) {
    let _reset = Reset;
    let _held = Connected::held();
    macos_says(false);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    // An installed app that is signed by an identity: the refusal is the plain one, with no line about the copy.
    pretend_build(Some(a_build(false, true, Signature::Identified)));
    let plain = open_the_list(cx, handle);
    assert_eq!(said(&plain), vec!["chat-screen-blind"], "{:?}", names_with(&plain, "chat-screen"));
    assert!(has(&plain, "chat-screen-permissions"), "a refusal has the way to the page of permissions: {:?}", names_with(&plain, "chat-screen"));
    put_the_list_away(cx, handle);
    // A trial window, an app signed for its own build only (each build is a new program to macOS) and a program that runs from no app (which the list can say where it runs from): each is a copy
    // that the list names after the line that says macOS has not let it, and the way to Settings is still there.
    for (kind, build, place) in [
        ("a trial window", a_build(true, true, Signature::AdHoc), None),
        ("the installed app, signed for its own build", a_build(false, true, Signature::AdHoc), None),
        ("an app signed for its own build, opened from a disk image", a_build(false, true, Signature::AdHoc), Some("/Volumes/Cursio/Cursio.app")),
        ("a program that runs from no app", a_build(false, false, Signature::Unknown), Some("~/work/target/release/cursio")),
    ] {
        pretend_build(Some(build));
        outside_in_test(place);
        let named = open_the_list(cx, handle);
        assert_eq!(said(&named), vec!["chat-screen-blind", "chat-screen-copy"], "{kind}: {:?}", names_with(&named, "chat-screen"));
        assert!(has(&named, "chat-screen-permissions"), "{kind}: Settings is still where it is mended: {:?}", names_with(&named, "chat-screen"));
        assert!(
            named["chat-screen-blind"].1 < named["chat-screen-copy"].1 && named["chat-screen-copy"].1 < named["chat-screen-permissions"].1,
            "{kind}: the copy is named between what macOS said and the way to mend it: {:?}",
            names_with(&named, "chat-screen")
        );
        put_the_list_away(cx, handle);
    }
}

#[gpui_kit::test]
fn a_look_that_could_not_be_made_is_not_said_as_a_refusal_and_the_way_to_settings_is_still_there(cx: &mut TestAppContext) {
    let _reset = Reset;
    let _held = Connected::with_displays(vec![monitor(1, "Built-in Display")]);
    macos_says(false);
    // The new program could not be started, or did not answer in time: neither a yes nor a no.
    pretend_second(None);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    let open = open_the_list(cx, handle);
    assert_eq!(said(&open), vec!["chat-screen-unchecked"], "{:?}", names_with(&open, "chat-screen"));
    assert!(has(&open, "chat-screen-permissions"), "{:?}", names_with(&open, "chat-screen"));
    assert!(has(&open, "chat-screen-window") && has(&open, "chat-screen-display-1"), "and what can be chosen is offered: {:?}", names_with(&open, "chat-screen"));
    put_the_list_away(cx, handle);
}

#[gpui_kit::test]
fn the_list_opens_at_once_with_a_line_that_says_it_looks_and_is_made_again_in_the_same_place_when_the_look_is_done(cx: &mut TestAppContext) {
    let _reset = Reset;
    let _held = Connected::with_displays(vec![monitor(1, "Built-in Display")]);
    macos_says(false);
    pretend_second(Some(true));
    let eyes = Arc::new(Counting::of(StandIn::sample()));
    eyes_in_test(Some(eyes.clone()));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap();
    let before = eyes.asked();
    // The press: the list is drawn before the program that looks has answered, so the window did not wait for it.
    let first = cx
        .update_window(handle, |_, window, cx| {
            click_on(window, cx, "chat-screen");
            drawn_again(window, cx)
        })
        .unwrap();
    assert_eq!(said(&first), vec!["chat-screen-checking"], "nothing is said as a fact before the look is done: {:?}", names_with(&first, "chat-screen"));
    assert!(has(&first, "chat-screen-window") && has(&first, "chat-screen-display-1"), "what can be chosen is there at once: {:?}", names_with(&first, "chat-screen"));
    // The program has answered: the same list is made again, with the standing in the place of the line that said it looked.
    cx.run_until_parked();
    let then = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert_eq!(said(&then), vec!["chat-screen-restart"], "{:?}", names_with(&then, "chat-screen"));
    assert!(has(&then, "chat-screen-window") && has(&then, "chat-screen-display-1"), "the choices are the same ones: {:?}", names_with(&then, "chat-screen"));
    assert_eq!(eyes.asked().windows, before.windows + 1, "the windows are listed once; making the list again does not list them again");
    put_the_list_away(cx, handle);
}

#[gpui_kit::test]
fn a_list_put_away_before_the_look_is_done_is_let_go_and_the_next_press_has_what_the_look_found(cx: &mut TestAppContext) {
    let _reset = Reset;
    let _held = Connected::held();
    macos_says(false);
    pretend_second(Some(true));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        click_on(window, cx, "chat-screen");
        drawn_again(window, cx);
        window.press("escape", cx);
    })
    .unwrap();
    // The look ends with no list to make again, and that is no harm.
    cx.run_until_parked();
    let again = cx
        .update_window(handle, |_, window, cx| {
            click_on(window, cx, "chat-screen");
            drawn_again(window, cx)
        })
        .unwrap();
    assert_eq!(said(&again), vec!["chat-screen-restart"], "told at once, as what the look found was kept: {:?}", names_with(&again, "chat-screen"));
    put_the_list_away(cx, handle);
}

#[gpui_kit::test]
fn where_macos_says_yes_to_the_program_nothing_is_asked_of_a_new_one_and_the_list_has_no_line(cx: &mut TestAppContext) {
    let _reset = Reset;
    let _held = Connected::held();
    pretend_access(Some(Access { recording: true, accessibility: true }));
    // A new program that would say no is not asked about: the program that runs is let, and no line is said before, during or after.
    pretend_second(Some(false));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    let first = cx
        .update_window(handle, |_, window, cx| {
            drawn_in(window, cx, 860.0);
            click_on(window, cx, "chat-screen");
            drawn_again(window, cx)
        })
        .unwrap();
    assert!(said(&first).is_empty(), "nothing is said at once: {:?}", names_with(&first, "chat-screen"));
    cx.run_until_parked();
    let then = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(said(&then).is_empty() && !has(&then, "chat-screen-permissions"), "and nothing is said after: {:?}", names_with(&then, "chat-screen"));
    put_the_list_away(cx, handle);
}
