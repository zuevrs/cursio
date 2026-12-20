//! What the page `macOS permissions` says of Screen Recording where macOS says no to the copy that runs: a leave that was given after this copy began waits for Cursio to be opened again and is no
//! refusal, a refusal stays one, a check that could not be made is told as neither, and nothing is told as allowed but the system's own yes to this copy. The new program of the same code that
//! tells which is `Fake`'s (`behind`), asked off the window's thread and let finish with the executor (`run_until_parked`), so a page that is drawn before it answers is drawn as it always was.
//! macOS is never asked and nothing is opened.

use super::permissions::{NONE, SCREEN_ONLY, comes_back, go, page};
use super::*;
use crate::screen::{Access, Need};
use crate::settings_ui::permissions_page::Fake;
use crate::settings_ui::screen_behind::Behind;
use crate::speech;

const MOUSE_ONLY: Access = Access { recording: false, accessibility: true };

/// A Mac that says no to the screen and what `access` says of the mouse and the keyboard, whose new program of the same code says `behind`.
fn says(access: Access, behind: Behind) -> Rc<RefCell<Fake>> {
    let fake = Fake::saying(access, speech::Access::Ready, Some(2));
    fake.borrow_mut().behind = behind;
    fake
}

/// How the dump says that macOS stands towards the leave that `word` names.
fn standing(told: &str, word: &str) -> String {
    let line = told.lines().find(|line| line.trim_start().starts_with("permissions:")).unwrap_or_default();
    line.trim_start()
        .trim_start_matches("permissions:")
        .split(';')
        .find_map(|each| each.trim().strip_prefix(word).map(|rest| rest.trim().to_string()))
        .unwrap_or_default()
}

/// The page reads the Mac again, as every way into it does.
fn reads_again(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.read_permissions(cx))).expect("the window is open");
}

#[gpui_kit::test]
fn a_screen_that_is_on_and_waits_for_cursio_to_be_opened_again_says_so_and_has_no_pane_to_open(cx: &mut TestAppContext) {
    let fake = says(MOUSE_ONLY, Behind::Reopen);
    let (_guard, handle, view) = page(cx, &fake);
    // Drawn before the new program has answered: what the system said, and nothing more is claimed.
    let first = drawn(cx, handle);
    assert!(first.has("permission-screen-recording-open"), "the way to the pane is there until something is known: {:?}", first.0.keys().collect::<Vec<_>>());
    assert_eq!(standing(&said(cx, &view), "screen-recording"), "not-allowed");
    // The new program has answered: the one step is to open Cursio again, and no switch is left to turn.
    cx.run_until_parked();
    let then = drawn(cx, handle);
    let told = said(cx, &view);
    assert_eq!(standing(&told, "screen-recording"), "reopen", "{told}");
    assert!(then.has("permission-screen-recording-standing"), "the row still says how it stands: {:?}", then.0.keys().collect::<Vec<_>>());
    assert!(!then.has("permission-screen-recording-open"), "there is nothing to open in System Settings: {:?}", then.0.keys().collect::<Vec<_>>());
    assert_eq!(standing(&told, "accessibility"), "allowed", "the mouse and the keyboard are their own answer: {told}");
    let fake = fake.borrow();
    assert_eq!(fake.looks, 1, "the new program was asked once");
    assert!(fake.asked.is_empty() && fake.opened.is_empty(), "nothing is asked of macOS and nothing is opened by it");
}

#[gpui_kit::test]
fn the_mouse_and_the_keyboard_keep_their_own_row_and_button_beside_a_screen_that_waits_for_a_reopen(cx: &mut TestAppContext) {
    let fake = says(NONE, Behind::Reopen);
    let (_guard, handle, view) = page(cx, &fake);
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    let told = said(cx, &view);
    assert_eq!((standing(&told, "screen-recording"), standing(&told, "accessibility")), ("reopen".to_string(), "not-allowed".to_string()), "{told}");
    assert!(!boxes.has("permission-screen-recording-open") && boxes.has("permission-accessibility-open"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    click(cx, handle, "permission-accessibility-open");
    assert_eq!(fake.borrow().asked, [Need::Accessibility], "the press asks for the mouse and the keyboard, and the screen is not asked again");
    assert_eq!(fake.borrow().opened, [Need::Accessibility.pane_address()], "and opens the pane of the mouse and the keyboard");
}

#[gpui_kit::test]
fn a_refusal_stays_a_refusal_with_the_way_to_its_pane(cx: &mut TestAppContext) {
    let fake = says(MOUSE_ONLY, Behind::Refused);
    let (_guard, handle, view) = page(cx, &fake);
    cx.run_until_parked();
    let told = said(cx, &view);
    assert_eq!(standing(&told, "screen-recording"), "not-allowed", "{told}");
    assert!(drawn(cx, handle).has("permission-screen-recording-open"), "a refusal is mended in the pane");
    click(cx, handle, "permission-screen-recording-open");
    assert_eq!(fake.borrow().opened, [Need::Recording.pane_address()]);
    assert_eq!(fake.borrow().asked, [Need::Recording], "the press asks once, as it did");
}

#[gpui_kit::test]
fn a_check_that_could_not_be_made_is_told_as_neither_a_yes_nor_a_no_and_the_way_to_the_pane_is_quiet(cx: &mut TestAppContext) {
    let fake = says(MOUSE_ONLY, Behind::Unchecked);
    let (_guard, handle, view) = page(cx, &fake);
    cx.run_until_parked();
    let told = said(cx, &view);
    assert_eq!(standing(&told, "screen-recording"), "not-known", "{told}");
    assert!(drawn(cx, handle).has("permission-screen-recording-open"), "the pane is still there, to look");
    assert!(fake.borrow().asked.is_empty(), "nothing was asked of macOS");
}

#[gpui_kit::test]
fn where_the_system_says_yes_to_this_copy_nothing_is_asked_of_a_new_one_and_nothing_stands_behind_it(cx: &mut TestAppContext) {
    for behind in [Behind::Reopen, Behind::Unchecked, Behind::Refused] {
        let fake = says(Access::ALL, behind);
        let (_guard, handle, view) = page(cx, &fake);
        cx.run_until_parked();
        let told = said(cx, &view);
        assert_eq!(standing(&told, "screen-recording"), "allowed", "{behind:?}: {told}");
        assert_eq!(fake.borrow().looks, 0, "{behind:?}: the new program is not asked");
        assert!(!drawn(cx, handle).has("permission-screen-recording-open"));
    }
}

#[gpui_kit::test]
fn the_new_program_is_asked_once_however_often_the_page_reads_while_it_is_still_looking(cx: &mut TestAppContext) {
    let fake = says(MOUSE_ONLY, Behind::Reopen);
    let (_guard, handle, view) = page(cx, &fake);
    reads_again(cx, handle, &view);
    reads_again(cx, handle, &view);
    reads_again(cx, handle, &view);
    assert_eq!(fake.borrow().looks, 1, "one look at a time");
    cx.run_until_parked();
    reads_again(cx, handle, &view);
    assert_eq!(fake.borrow().looks, 1, "and what it found is kept: a read after it asks nothing more");
    assert_eq!(standing(&said(cx, &view), "screen-recording"), "reopen");
}

#[gpui_kit::test]
fn a_leave_that_was_switched_off_and_on_while_cursio_ran_waits_for_a_reopen_and_is_not_said_to_be_switched_off(cx: &mut TestAppContext) {
    let fake = says(Access::ALL, Behind::Reopen);
    let (_guard, handle, view) = page(cx, &fake);
    cx.run_until_parked();
    assert_eq!(standing(&said(cx, &view), "screen-recording"), "allowed");
    // The person switches the screen off in System Settings and on again, and comes back: the program that runs is told no, and a new one is let.
    fake.borrow_mut().screen = MOUSE_ONLY;
    comes_back(cx, handle);
    let told = said(cx, &view);
    assert_eq!(standing(&told, "screen-recording"), "reopen", "{told}");
    assert_eq!(fake.borrow().looks, 1);
}

#[gpui_kit::test]
fn a_look_that_began_before_the_window_came_back_is_let_go_when_it_is_done_and_the_one_after_it_is_told(cx: &mut TestAppContext) {
    let fake = says(MOUSE_ONLY, Behind::Reopen);
    let (_guard, handle, view) = page(cx, &fake);
    let began = cx.update(|cx| view.read(cx).screen_look);
    assert!(began.under_way, "the page opened and the new program is being asked");
    // The person goes to System Settings, switches the screen off, and comes back: a new program is not let any more.
    fake.borrow_mut().behind = Behind::Refused;
    comes_back(cx, handle);
    let told = said(cx, &view);
    assert_eq!(standing(&told, "screen-recording"), "not-allowed", "what the first look found is of the time before: {told}");
    assert_eq!(fake.borrow().looks, 2, "the window asked again when it came back");
    assert!(fake.borrow().kept.lock().unwrap().forgotten >= 1, "and what was kept of the answer of the new program was forgotten");
    // The first look is told late, as if it had been slow: it is let go.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.told_behind_the_no(began.generation, Behind::Reopen, cx))).expect("the window is open");
    let still = said(cx, &view);
    assert_eq!(standing(&still, "screen-recording"), "not-allowed", "a late answer of an earlier look is not read: {still}");
    assert!(drawn(cx, handle).has("permission-screen-recording-open"), "and the row is the refusal's, with its way to the pane");
}

#[gpui_kit::test]
fn a_look_that_is_told_after_the_window_is_put_away_harms_nothing_and_the_next_window_has_what_it_found(cx: &mut TestAppContext) {
    let fake = says(MOUSE_ONLY, Behind::Reopen);
    let (guard, handle, view) = page(cx, &fake);
    // Put away before the new program has answered.
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    drop(view);
    cx.run_until_parked();
    assert_eq!(fake.borrow().looks, 1);
    assert!(fake.borrow().asked.is_empty() && fake.borrow().opened.is_empty(), "nothing was asked or opened for a window that is gone");
    drop(guard);
    // The next window reads what the look found at once, and does not ask again.
    let (_guard, handle, view) = page(cx, &fake);
    assert_eq!(standing(&said(cx, &view), "screen-recording"), "reopen", "told at once, as what the look found was kept");
    assert!(!drawn(cx, handle).has("permission-screen-recording-open"));
    cx.run_until_parked();
    assert_eq!(fake.borrow().looks, 1, "and nothing was asked again");
}

#[gpui_kit::test]
fn a_check_that_could_not_be_made_is_made_again_when_what_was_kept_of_it_has_run_out_and_not_before(cx: &mut TestAppContext) {
    let fake = says(MOUSE_ONLY, Behind::Unchecked);
    let (_guard, handle, view) = page(cx, &fake);
    cx.run_until_parked();
    assert_eq!(standing(&said(cx, &view), "screen-recording"), "not-known");
    // Opening the page again at once reads what is kept.
    fake.borrow_mut().behind = Behind::Reopen;
    go(cx, handle, &view, Page::General);
    go(cx, handle, &view, Page::Permissions);
    cx.run_until_parked();
    assert_eq!((fake.borrow().looks, standing(&said(cx, &view), "screen-recording")), (1, "not-known".to_string()), "the kept answer stands");
    // What was kept has run out, and the new program answers now: the page asks once more and tells it.
    fake.borrow().kept.lock().unwrap().told = None;
    go(cx, handle, &view, Page::General);
    go(cx, handle, &view, Page::Permissions);
    cx.run_until_parked();
    assert_eq!((fake.borrow().looks, standing(&said(cx, &view), "screen-recording")), (2, "reopen".to_string()), "asked again, and told");
}

#[gpui_kit::test]
fn the_screen_that_is_on_is_never_told_as_allowed_by_a_press_or_a_return_without_the_systems_own_yes(cx: &mut TestAppContext) {
    let fake = says(NONE, Behind::Reopen);
    let (_guard, handle, view) = page(cx, &fake);
    cx.run_until_parked();
    comes_back(cx, handle);
    reads_again(cx, handle, &view);
    cx.run_until_parked();
    let told = said(cx, &view);
    assert_eq!(standing(&told, "screen-recording"), "reopen", "{told}");
    // Only the system's yes to the program that runs is a yes: the person opens Cursio again, and the new copy is told so.
    fake.borrow_mut().screen = SCREEN_ONLY;
    comes_back(cx, handle);
    let told = said(cx, &view);
    assert_eq!(standing(&told, "screen-recording"), "allowed", "{told}");
}
