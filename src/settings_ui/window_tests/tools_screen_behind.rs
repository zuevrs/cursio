//! The row under `Also the screen` of the Tools page where macOS says no to the copy that runs (`screen_behind`): the same new program of the same code that the list of the screen button of a
//! Thread asks (`screen::pretend_second` is the test's own) tells a leave that waits for Cursio to be opened again from a refusal and from a check that could not be made, and the row says it in
//! the same words. A row that is drawn before the new program has answered is the row it always was, and nothing is told as allowed but the system's own yes to the copy that runs. macOS is
//! never asked, no pane is opened and no agent runs.

use super::permissions::comes_back;
use super::tools_calm::tools_window;
use super::*;
use crate::screen::leave::{Build, Signature};
use crate::screen::{Access, Need};
use crate::testkit::screen::{asked, pretend_access, pretend_build, pretend_second};

const NONE: Access = Access { recording: false, accessibility: false };
const SCREEN_ONLY: Access = Access { recording: true, accessibility: false };
const MOUSE_ONLY: Access = Access { recording: false, accessibility: true };

const REOPEN: &str = "Reopen Cursio to use Screen Recording";
const UNCHECKED: &str = "What macOS allows could not be checked";

/// What a test says of macOS (what it has allowed, what a new program of the same code answers, which copy this is) is of the thread of the test, and is let go when the test is over, however it ends.
struct Reset;

impl Drop for Reset {
    fn drop(&mut self) {
        pretend_access(None);
        pretend_second(None);
        pretend_build(None);
    }
}

/// The Tools page with the level `set`, macOS saying `access` to the copy that runs, and what the new program of the same code said before kept as it was.
fn window(cx: &mut TestAppContext, set: config::ToolsSet, access: Access) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    pretend_access(Some(access));
    let opened = tools_window(cx, &Config { tools: config::ToolsConfig { set }, ..Config::default() });
    drawn(cx, opened.1);
    opened
}

/// The same with the level `Also the screen` and the new program saying `new_program` (some: it is let or not; none: it could not be asked), which forgets what was kept of an answer before.
fn page(cx: &mut TestAppContext, access: Access, new_program: Option<bool>) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    pretend_second(new_program);
    window(cx, config::ToolsSet::Screen, access)
}

/// What the page says of the screen to a script: the sentence under the row, or nothing.
fn row_says(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<String> {
    let told = said(cx, view);
    told.lines().find_map(|line| line.strip_prefix("  tools screen access: ")).map(str::to_string)
}

#[gpui_kit::test]
fn a_screen_that_is_on_and_waits_for_cursio_to_be_opened_again_says_the_words_of_the_list_and_has_no_button_to_press(cx: &mut TestAppContext) {
    let _reset = Reset;
    let (_guard, handle, view) = page(cx, MOUSE_ONLY, Some(true));
    // Drawn before the new program has answered: the row is the row it always was, and nothing more is claimed.
    assert_eq!(row_says(cx, &view).as_deref(), MOUSE_ONLY.sentence());
    assert!(drawn(cx, handle).has("tools-screen-access-allow"), "the way to the pane is there until something is known");
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    assert_eq!(row_says(cx, &view).as_deref(), Some(REOPEN));
    assert!(boxes.has("tools-screen-access-note"), "the row says it");
    assert!(!boxes.has("tools-screen-access-allow"), "nothing is left to switch in System Settings: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(asked().is_empty(), "macOS was not asked for anything");
}

#[gpui_kit::test]
fn the_mouse_and_the_keyboard_are_their_own_sentence_and_their_own_button_beside_a_screen_that_waits_for_a_reopen(cx: &mut TestAppContext) {
    let _reset = Reset;
    let (_guard, handle, view) = page(cx, NONE, Some(true));
    cx.run_until_parked();
    let told = row_says(cx, &view).expect("something is missing");
    assert_eq!(told, format!("{REOPEN}. {}", SCREEN_ONLY.sentence().unwrap()), "the screen's words first, then what is missing of the mouse and the keyboard");
    assert!(drawn(cx, handle).has("tools-screen-access-allow"), "the mouse and the keyboard are still to be allowed");
    click(cx, handle, "tools-screen-access-allow");
    assert_eq!(asked(), [Need::Accessibility], "the press asks for the mouse and the keyboard only: the screen is on and is not asked again");
}

#[gpui_kit::test]
fn a_refusal_of_the_new_program_too_is_the_sentence_it_always_was_with_its_button(cx: &mut TestAppContext) {
    let _reset = Reset;
    // The copy is a plain app, then a trial window and an app signed for its own build: a refusal in each, which the sentence says as it always did.
    let builds = [None, Some(Build { trial: true, bundled: true, signature: Signature::AdHoc }), Some(Build { trial: false, bundled: true, signature: Signature::Identified })];
    for build in builds {
        pretend_build(build);
        let (_guard, handle, view) = page(cx, MOUSE_ONLY, Some(false));
        cx.run_until_parked();
        assert_eq!(row_says(cx, &view).as_deref(), MOUSE_ONLY.sentence(), "{build:?}");
        let before = asked().len();
        click(cx, handle, "tools-screen-access-allow");
        assert_eq!(asked()[before..], [Need::Recording], "{build:?}: the press asks for the screen, as it did");
    }
}

#[gpui_kit::test]
fn a_check_that_could_not_be_made_is_neither_a_yes_nor_a_no_and_the_button_is_still_there(cx: &mut TestAppContext) {
    let _reset = Reset;
    let (_guard, handle, view) = page(cx, MOUSE_ONLY, None);
    cx.run_until_parked();
    assert_eq!(row_says(cx, &view).as_deref(), Some(UNCHECKED));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("tools-screen-access-note") && boxes.has("tools-screen-access-allow"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let before = asked().len();
    click(cx, handle, "tools-screen-access-allow");
    assert_eq!(asked()[before..], [Need::Recording], "nothing is known, so the press asks as it always did");
}

#[gpui_kit::test]
fn where_the_system_says_yes_to_the_screen_the_new_program_is_not_asked_and_the_row_says_only_the_mouse(cx: &mut TestAppContext) {
    let _reset = Reset;
    // A new program that is let is not read where the program that runs is let too: no line about a reopen is said before, during or after.
    let (_guard, handle, view) = page(cx, SCREEN_ONLY, Some(true));
    assert_eq!(row_says(cx, &view).as_deref(), SCREEN_ONLY.sentence());
    cx.run_until_parked();
    assert_eq!(row_says(cx, &view).as_deref(), SCREEN_ONLY.sentence());
    assert!(drawn(cx, handle).has("tools-screen-access-allow"), "the mouse and the keyboard are still to be allowed");
    assert!(crate::screen::no_kept().is_none(), "nothing was kept of a new program, for none was asked");
}

#[gpui_kit::test]
fn the_window_coming_back_asks_the_new_program_again_and_what_it_found_before_is_not_believed(cx: &mut TestAppContext) {
    let _reset = Reset;
    let (_guard, handle, view) = page(cx, MOUSE_ONLY, Some(true));
    cx.run_until_parked();
    assert_eq!(row_says(cx, &view).as_deref(), Some(REOPEN));
    // The person goes to System Settings, switches the screen off, and comes back: the new program is not let any more.
    pretend_second(Some(false));
    comes_back(cx, handle);
    assert_eq!(row_says(cx, &view).as_deref(), MOUSE_ONLY.sentence(), "the reopen of before is not said to a screen that is off");
    assert!(drawn(cx, handle).has("tools-screen-access-allow"));
    // A check that could not be made comes back once more, and then the new program answers.
    pretend_second(None);
    comes_back(cx, handle);
    assert_eq!(row_says(cx, &view).as_deref(), Some(UNCHECKED));
    pretend_second(Some(true));
    comes_back(cx, handle);
    assert_eq!(row_says(cx, &view).as_deref(), Some(REOPEN), "retried, and told");
}

#[gpui_kit::test]
fn the_row_is_gone_when_the_copy_that_is_opened_again_is_let_and_nothing_was_ever_told_as_allowed_before(cx: &mut TestAppContext) {
    let _reset = Reset;
    let (_guard, handle, view) = page(cx, MOUSE_ONLY, Some(true));
    cx.run_until_parked();
    comes_back(cx, handle);
    assert_eq!(row_says(cx, &view).as_deref(), Some(REOPEN), "a return with no yes of the system is no yes");
    // Cursio is opened again: the system says yes to the program that runs.
    pretend_access(Some(Access::ALL));
    comes_back(cx, handle);
    let boxes = drawn(cx, handle);
    assert_eq!(row_says(cx, &view), None);
    assert!(!boxes.has("tools-screen-access-note") && !boxes.has("tools-screen-access-allow"), "the row is gone: {:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_look_that_is_told_after_the_window_is_put_away_harms_nothing_and_the_next_window_has_what_it_found(cx: &mut TestAppContext) {
    let _reset = Reset;
    let (guard, handle, view) = page(cx, MOUSE_ONLY, Some(true));
    // Put away before the new program has answered.
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    drop(view);
    cx.run_until_parked();
    assert!(asked().is_empty(), "nothing was asked of macOS for a window that is gone");
    drop(guard);
    // The next window reads what the look found at once: it is kept, and the new program is not asked again.
    let (_guard, handle, view) = window(cx, config::ToolsSet::Screen, MOUSE_ONLY);
    assert_eq!(row_says(cx, &view).as_deref(), Some(REOPEN), "told at once, as what the look found was kept");
    assert!(!drawn(cx, handle).has("tools-screen-access-allow"));
}

#[gpui_kit::test]
fn another_level_asks_nothing_of_a_new_program_and_says_nothing_of_the_screen(cx: &mut TestAppContext) {
    let _reset = Reset;
    pretend_second(Some(true));
    let (_guard, handle, view) = window(cx, config::ToolsSet::Panes, NONE);
    cx.run_until_parked();
    comes_back(cx, handle);
    assert_eq!(row_says(cx, &view), None);
    assert!(!drawn(cx, handle).has("tools-screen-access-note"));
    assert!(crate::screen::no_kept().is_none(), "nothing was kept of a new program, for none was asked");
}
