//! A press on a row of the Sessions list belongs to the session it began on, through the real input path: when a list that was read again puts another session where the pressed one stood,
//! the release is no click on that one, whatever its title says. The partial list, the older sessions and the late batches of a long list all change the rows under a hand that rests.

use super::session_archive_tests::{key, mark_of, panel, past, point_at, read_again, settle};
use super::*;
use crate::workspace::popover_kit::drawn;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, InputEvent as _, TestAppContext};

/// The left button goes down on a point and nothing follows: the press waits for its release.
fn press_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input(),
            cx,
        );
    })
    .expect("the window is open");
}

/// The left button comes up on a point, and the frame after that.
fn release_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1 }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// Whether a click on a row is waiting out the second click that would make it a double one: the session of the row is gone back to after that.
fn click_waits(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    view.read_with(cx, |ws, _| ws.files.card.pending.is_some())
}

/// The ids of the sessions of one test: the marks that a press leaves are kept for the whole run, so no test shares a session with another.
fn ids() -> impl Fn(&str) -> String {
    let run = session_marks::now_ms();
    move |name| format!("pressed-{run}-{name}")
}

/// Whether the row of that number is drawn.
fn row_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize) -> bool {
    drawn(cx, handle, "session-earlier-").contains(&format!("session-earlier-{ix}"))
}

#[test]
fn a_row_belongs_to_its_session_and_two_sessions_of_one_title_are_two_rows() {
    let id = ids();
    let (one, twin) = (past(&id("one"), "Fix the loader", 60), past(&id("twin"), "Fix the loader", 90));
    assert_eq!(element_of(&key(&one)), element_of(&key(&one)), "the same session is the same element in every frame");
    assert_ne!(element_of(&key(&one)), element_of(&key(&twin)), "a title says nothing of which session it is");
}

#[gpui_kit::test]
fn a_press_that_began_on_a_session_is_not_taken_by_the_row_that_comes_to_stand_under_it(cx: &mut TestAppContext) {
    let id = ids();
    let (first, pressed, last) = (past(&id("first"), "Fix the loader", 60), past(&id("pressed"), "Write the changelog", 120), past(&id("last"), "Tune the build", 180));
    // A newer session that has the very title of the pressed one (another project's, or the same words asked twice): the list that is read next has it where the pressed one stood.
    let twin = past(&id("twin"), "Write the changelog", 90);
    let (_guard, handle, view) = panel(cx, 244.0, vec![first.clone(), pressed.clone(), last.clone()]);
    settle(cx, handle);
    point_at(cx, handle, "session-earlier-1");
    let at = crate::probe::centre("session-earlier-1").expect("the pointed row is drawn");

    press_at(cx, handle, at);
    read_again(cx, &view, vec![first, twin, pressed, last]);
    settle(cx, handle);
    assert!(row_drawn(cx, handle, 3), "the list that was read again is the one that is drawn: it has four rows");
    release_at(cx, handle, at);
    assert!(!click_waits(cx, &view), "the release came on a row that is another session, with the same words: it is no click on it");
}

#[gpui_kit::test]
fn a_press_on_archive_is_not_taken_by_the_archive_of_the_row_that_comes_to_stand_under_it(cx: &mut TestAppContext) {
    let id = ids();
    let (first, pressed, last) = (past(&id("first"), "Fix the loader", 60), past(&id("pressed"), "Write the changelog", 120), past(&id("last"), "Tune the build", 180));
    let twin = past(&id("twin"), "Write the changelog", 90);
    let (_guard, handle, view) = panel(cx, 244.0, vec![first.clone(), pressed.clone(), last.clone()]);
    settle(cx, handle);
    point_at(cx, handle, "session-earlier-1");
    let at = crate::probe::centre("session-archive-1").expect("the button of the pointed row is drawn");

    press_at(cx, handle, at);
    read_again(cx, &view, vec![first, twin.clone(), pressed.clone(), last]);
    settle(cx, handle);
    assert!(row_drawn(cx, handle, 3), "the list that was read again is the one that is drawn: it has four rows");
    release_at(cx, handle, at);
    assert!(mark_of(cx, &view, &twin).is_none(), "the release came over the button of another session, and archived it");
    assert!(mark_of(cx, &view, &pressed).is_none(), "and it is no press of the button that it began on, which is not under the pointer now");
}

#[gpui_kit::test]
fn a_press_on_a_session_that_stayed_under_the_pointer_goes_back_to_it(cx: &mut TestAppContext) {
    let id = ids();
    let (first, pressed, last) = (past(&id("first"), "Fix the loader", 60), past(&id("pressed"), "Write the changelog", 120), past(&id("last"), "Tune the build", 180));
    // An older session is listed after the press: the rows under the pressed one are moved, the pressed one is not.
    let older = past(&id("older"), "Tidy the notes", 240);
    let (_guard, handle, view) = panel(cx, 244.0, vec![first.clone(), pressed.clone(), last.clone()]);
    settle(cx, handle);
    point_at(cx, handle, "session-earlier-1");
    let at = crate::probe::centre("session-earlier-1").expect("the pointed row is drawn");

    // A press and a release on one row are a click on it: this is how the test knows that the press path of the window works.
    press_at(cx, handle, at);
    release_at(cx, handle, at);
    assert!(click_waits(cx, &view), "a press and a release on one row are a click on it");
    cx.update(|cx| view.update(cx, |ws, _| ws.files.card.pending = None));

    press_at(cx, handle, at);
    read_again(cx, &view, vec![first, pressed, last, older]);
    settle(cx, handle);
    assert!(row_drawn(cx, handle, 3), "the list that was read again is the one that is drawn: it has four rows");
    release_at(cx, handle, at);
    assert!(click_waits(cx, &view), "the pressed row did not move: its release is its click");
}
