//! What the screen button asks before anything is given (`ChatView::screen_strip`, `screen_choose`): a whole screen is chosen from rows of its own, apart from the windows; a window or a screen that
//! is chosen only asks, in a card that is the one place of the person's yes, and the controller hears of the share when the person says `Start showing` and not before; `Cancel` gives nothing; and where
//! macOS has not let Cursio record the screen the list says so and still offers what it lists (the lines and the rest of the cases are `screen_list_notes`). The controller is the test's own and the
//! windows are those of a screen that is not there (`window_capture::StandIn`), so no window is looked at and no agent runs.

use super::composer_axis::drawn_in;
use super::menus_and_slash::{drawn_again, names_with};
use super::mentions_and_drafts::click_on;
use super::screen_share::{Connected, hello, redraw, step};
use super::*;
use crate::screen::attended_ui as share;
use crate::screen::Access;
use crate::testkit::screen::{pretend_access, pretend_second};
use std::collections::BTreeMap;

type Drawn = BTreeMap<String, (f32, f32, f32, f32)>;

/// What a test says of macOS and of the new program that tells what stands behind a no is taken back when the test ends, whatever the thread goes on to do.
struct Reset;

impl Drop for Reset {
    fn drop(&mut self) {
        pretend_access(None);
        pretend_second(None);
    }
}

fn monitor(id: u32, name: &str) -> share::Scope {
    share::Scope::Display { id, name: name.into() }
}

/// The list of the screen button, open, and what the window draws once the program that tells what stands behind a no of macOS has finished (a yes of macOS asks for none).
fn open_the_list(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Drawn {
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        click_on(window, cx, "chat-screen");
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap()
}

/// A row of the list pressed, and what the window draws once the share has asked.
fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, row: &str) -> Drawn {
    cx.update_window(handle, |_, window, cx| click_on(window, cx, row)).unwrap();
    cx.run_until_parked();
    redraw(cx);
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap()
}

#[gpui_kit::test]
fn a_whole_screen_has_rows_of_its_own_below_the_windows_and_is_chosen_with_what_it_means(cx: &mut TestAppContext) {
    let _held = Connected::with_displays(vec![monitor(1, "Built-in Display"), monitor(2, "Studio Display")]);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    let open = open_the_list(cx, handle);
    for name in ["chat-screen-window", "chat-screen-display-1", "chat-screen-display-2"] {
        assert!(open.contains_key(name), "{name} is in the list: {:?}", names_with(&open, "chat-screen"));
    }
    assert!(open["chat-screen-window"].1 < open["chat-screen-display-1"].1, "the windows come first: {:?}", names_with(&open, "chat-screen"));
    choose(cx, handle, "chat-screen-display-2");
    let step = step();
    let share::Step::Preview(preview) = &step else { panic!("a screen was chosen, so the share is asked about: {step:?}") };
    assert!(matches!(&preview.scope, share::Scope::Display { id: 2, .. }), "the screen that was chosen: {:?}", preview.scope);
    assert_eq!(preview.reach, share::Reach::Look, "a screen is looked at and nothing more");
    assert!(preview.notes.contains(&share::Note::WholeDisplay), "and it is told to be the whole screen, not one window: {:?}", preview.notes);
    assert!(preview.notes.contains(&share::Note::PicturesLeave), "with where the pictures go: {:?}", preview.notes);
}

#[gpui_kit::test]
fn a_controller_that_lists_no_monitor_offers_none(cx: &mut TestAppContext) {
    let _held = Connected::held();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    let open = open_the_list(cx, handle);
    assert!(open.contains_key("chat-screen-window"), "the windows are offered: {:?}", names_with(&open, "chat-screen"));
    assert!(!open.keys().any(|name| name.starts_with("chat-screen-display")), "and no screen: {:?}", names_with(&open, "chat-screen"));
}

#[gpui_kit::test]
fn a_chosen_window_is_asked_about_in_a_card_and_the_controller_hears_nothing_until_the_person_says_yes(cx: &mut TestAppContext) {
    let held = Connected::held();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    open_the_list(cx, handle);
    let asking = choose(cx, handle, "chat-screen-window");
    for name in ["chat-screen-card-strip", "chat-screen-card-title", "chat-screen-cancel", "chat-screen-go"] {
        assert!(asking.contains_key(name), "{name} is in the card: {:?}", names_with(&asking, "chat-screen"));
    }
    assert!(held.asked().is_empty(), "nothing is given while the card asks: {:?}", held.asked());
    // The person says yes: the controller is asked once, and the card holds its place and waits.
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-screen-go")).unwrap();
    cx.run_until_parked();
    redraw(cx);
    let asked = held.asked();
    assert!(
        matches!(asked.as_slice(), [share::Request::Grant { scope: share::Scope::Window { id: 102, .. }, recipient, .. }] if !recipient.agent.is_empty()),
        "the controller was asked once, for that window, naming who is shown it: {asked:?}"
    );
    assert!(matches!(step(), share::Step::Starting(_)), "the share is starting until the controller answers: {:?}", step());
    let starting = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap();
    assert!(starting.contains_key("chat-screen-cancel") && !starting.contains_key("chat-screen-go"), "it can only be given up now: {:?}", names_with(&starting, "chat-screen"));
    // The controller answers, and the card is gone: the share is on.
    share::with(|ui| ui.apply(share::Event::Granted { frame: None }));
    redraw(cx);
    let going = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap();
    assert!(!going.keys().any(|name| name.starts_with("chat-screen-card")), "the question is over: {:?}", names_with(&going, "chat-screen"));
}

#[gpui_kit::test]
fn cancel_on_the_card_gives_nothing_and_takes_the_question_back(cx: &mut TestAppContext) {
    let held = Connected::held();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    open_the_list(cx, handle);
    choose(cx, handle, "chat-screen-window");
    assert!(matches!(step(), share::Step::Preview(_)), "asked about: {:?}", step());
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-screen-cancel")).unwrap();
    cx.run_until_parked();
    redraw(cx);
    assert_eq!(step(), share::Step::Idle, "the question is taken back");
    assert!(held.asked().is_empty(), "and nothing reached the controller: {:?}", held.asked());
    let after = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap();
    assert!(!after.keys().any(|name| name.starts_with("chat-screen-card")), "no card is left: {:?}", names_with(&after, "chat-screen"));
}

#[gpui_kit::test]
fn the_card_of_another_threads_share_is_not_drawn_here(cx: &mut TestAppContext) {
    let _held = Connected::held();
    let elsewhere = share::Scope::Window { id: 103, app: "Safari".into(), title: "Cursio docs".into() };
    share::with(|ui| ui.choose("thread-elsewhere", share::Recipient { agent: "Claude Code".into(), computer: None }, elsewhere, share::Asked::Person)).expect("the other Thread asks");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    let boxes = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap();
    assert!(!boxes.keys().any(|name| name.starts_with("chat-screen-card")), "the question is that Thread's: {:?}", names_with(&boxes, "chat-screen"));
}

// Mended to the new fact (the list of the screen button no longer stops at the first no of macOS): where macOS has not let Cursio record the screen the list says so and OFFERS the window and the
// screen all the same. The line that was pinned here, that it "offers no window and no screen", is gone with the early return that made it true: that answer is what the copy that asks gets from
// macOS, which can be no while System Settings shows Cursio switched on for another copy, and a list that stopped there left the person with nothing to choose, nothing to read and no way on.
// The no is the passive answer of macOS (`screen::access`, said by hand here) that the list reads without waiting, and not what the eyes of the capture say of a leave. Mended again to the new fact: what stands
// behind a no is told by a program that is started off the window's thread, so the line that says it comes when that program has answered, and the test says that it is not let either (the plain refusal).
#[gpui_kit::test]
fn where_macos_has_not_let_cursio_record_the_list_says_so_and_still_offers_the_windows_and_screens(cx: &mut TestAppContext) {
    let _reset = Reset;
    let _held = Connected::with_displays(vec![monitor(1, "Built-in Display")]);
    pretend_access(Some(Access { recording: false, accessibility: true }));
    pretend_second(Some(false));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    let open = open_the_list(cx, handle);
    assert!(open.contains_key("chat-screen-blind"), "the list says why: {:?}", names_with(&open, "chat-screen"));
    for name in ["chat-screen-window", "chat-screen-display-1"] {
        assert!(open.contains_key(name), "{name} is offered all the same: {:?}", names_with(&open, "chat-screen"));
    }
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
}
