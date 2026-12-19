//! What the list of the screen button says where it has less than it should, and what it still offers (`screen_choose`, `screen_offer`): where macOS answers no for the copy that asks, the list
//! says so in lines of its own and still has its windows and its screens, so that a person can choose and see what comes of it; a system that gives no list of windows is said apart from that;
//! the copy that runs is named only where it is not the installed one; the way to the page of macOS permissions is a row of the list; and the list is made again at every press, so that what was
//! allowed in between is seen. It reads the answer of macOS that costs no wait (what a test says by hand, `screen::pretend_access`), lists the windows once, and asks the eyes for no leave and no
//! picture, so that a press never waits for the probe of the Mac. The controller is the test's own and the screen is one that is not there (`window_capture::StandIn`), so no window is looked at and
//! no agent runs. What stands behind a no is told by a program that is started off the window's thread: the helpers here let it finish before they read the list, and say that the new program is
//! not let either (`macos_says`), which is the plain refusal; the other standings are `screen_list_standing`.

use super::composer_axis::drawn_in;
use super::menus_and_slash::{drawn_again, names_with};
use super::mentions_and_drafts::click_on;
use super::screen_share::{Connected, hello, redraw, step};
use super::*;
use crate::chat_ui::attach_window::eyes_in_test;
use crate::chat_ui::screen_offer::{Asked, Counting, NoList, outside_in_test};
use crate::screen::attended_ui as share;
use crate::screen::Access;
use crate::testkit::screen::{pretend_access, pretend_build, pretend_second};
use crate::window_capture::StandIn;
use std::collections::BTreeMap;
use std::sync::Arc;

pub(super) type Drawn = BTreeMap<String, (f32, f32, f32, f32)>;

/// What a test says of the screen, of macOS, of the new program and of the copy that asks is taken back when the test ends, whatever the thread goes on to do.
pub(super) struct Reset;

impl Drop for Reset {
    fn drop(&mut self) {
        eyes_in_test(None);
        outside_in_test(None);
        pretend_access(None);
        pretend_second(None);
        pretend_build(None);
    }
}

pub(super) fn monitor(id: u32, name: &str) -> share::Scope {
    share::Scope::Display { id, name: name.into() }
}

/// What macOS answers when it is asked, without a wait, whether Cursio may record the screen: the answer that the list reads (`screen::access`). The screen that lists the windows is the test's own.
/// Where it says no, the new program that tells what stands behind the no is not let either, which is the plain refusal that the lines of this file are about.
pub(super) fn macos_says(recording: bool) {
    pretend_access(Some(Access { recording, accessibility: true }));
    pretend_second(Some(false));
}

/// The list of the screen button, open, and what the window draws once the program that tells what stands behind a no of macOS has finished (a yes of macOS asks for none).
pub(super) fn open_the_list(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Drawn {
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        click_on(window, cx, "chat-screen");
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap()
}

/// The list put away in a turn of its own, as the person does when they go elsewhere and come back: what a press raises reaches the list when the turn ends.
pub(super) fn put_the_list_away(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
    cx.run_until_parked();
}

/// A press on one control, in a turn of its own (a row of the open list, a button of the card), and what the window draws once the share has asked.
fn press_row(cx: &mut TestAppContext, handle: AnyWindowHandle, row: &str) -> Drawn {
    cx.update_window(handle, |_, window, cx| click_on(window, cx, row)).unwrap();
    cx.run_until_parked();
    redraw(cx);
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap()
}

pub(super) fn has(open: &Drawn, name: &str) -> bool {
    open.contains_key(name)
}

#[gpui_kit::test]
fn where_macos_said_no_the_list_has_lines_that_say_so_first_and_still_offers_its_windows_and_screens(cx: &mut TestAppContext) {
    let _reset = Reset;
    let _held = Connected::with_displays(vec![monitor(1, "Built-in Display")]);
    macos_says(false);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    let open = open_the_list(cx, handle);
    for name in ["chat-screen-blind", "chat-screen-permissions", "chat-screen-window", "chat-screen-display-1"] {
        assert!(has(&open, name), "{name} is in the list: {:?}", names_with(&open, "chat-screen"));
    }
    assert!(!has(&open, "chat-screen-copy") && !has(&open, "chat-screen-unlisted"), "the copy is the installed one and the system gave its list: {:?}", names_with(&open, "chat-screen"));
    assert!(open["chat-screen-blind"].1 < open["chat-screen-permissions"].1, "what macOS said is read before the way to mend it: {:?}", names_with(&open, "chat-screen"));
    assert!(open["chat-screen-permissions"].1 < open["chat-screen-window"].1, "and both before what can be chosen: {:?}", names_with(&open, "chat-screen"));
    assert!(open["chat-screen-window"].1 < open["chat-screen-display-1"].1, "the windows still come first among what can be chosen: {:?}", names_with(&open, "chat-screen"));
    put_the_list_away(cx, handle);
}

#[gpui_kit::test]
fn a_copy_that_is_not_the_installed_one_is_named_in_a_line_of_its_own_and_only_where_macos_said_no(cx: &mut TestAppContext) {
    let _reset = Reset;
    let _held = Connected::held();
    outside_in_test(Some("/Volumes/Cursio/Cursio.app"));
    macos_says(false);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    let open = open_the_list(cx, handle);
    assert!(has(&open, "chat-screen-copy"), "the copy that runs is named: {:?}", names_with(&open, "chat-screen"));
    assert!(
        open["chat-screen-blind"].1 < open["chat-screen-copy"].1 && open["chat-screen-copy"].1 < open["chat-screen-permissions"].1,
        "after what macOS said, before the way to mend it: {:?}",
        names_with(&open, "chat-screen")
    );
    put_the_list_away(cx, handle);
    // Where macOS says yes the place the copy runs from is no matter and is not said.
    macos_says(true);
    let allowed = open_the_list(cx, handle);
    assert!(!has(&allowed, "chat-screen-copy"), "nothing is said of a copy that was let record: {:?}", names_with(&allowed, "chat-screen"));
    put_the_list_away(cx, handle);
}

#[gpui_kit::test]
fn a_choice_made_where_macos_said_no_only_asks_and_the_controller_is_not_told(cx: &mut TestAppContext) {
    let _reset = Reset;
    let held = Connected::with_displays(vec![monitor(1, "Built-in Display")]);
    macos_says(false);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    open_the_list(cx, handle);
    press_row(cx, handle, "chat-screen-window");
    let asked_about = step();
    let share::Step::Preview(preview) = &asked_about else { panic!("a window was chosen, so the share is asked about: {asked_about:?}") };
    assert!(matches!(preview.scope, share::Scope::Window { id: 102, .. }), "the window behind Cursio: {:?}", preview.scope);
    assert!(held.asked().is_empty(), "choosing gives nothing, here as anywhere: {:?}", held.asked());
    // The question is taken back and a whole screen is chosen from the same list in the same way.
    press_row(cx, handle, "chat-screen-cancel");
    assert_eq!(step(), share::Step::Idle, "the question is taken back");
    open_the_list(cx, handle);
    press_row(cx, handle, "chat-screen-display-1");
    let asked_about = step();
    assert!(matches!(&asked_about, share::Step::Preview(preview) if matches!(preview.scope, share::Scope::Display { id: 1, .. })), "a whole screen is asked about: {asked_about:?}");
    assert!(held.asked().is_empty(), "and nothing reached the controller: {:?}", held.asked());
}

#[gpui_kit::test]
fn the_list_is_made_again_at_every_press_so_what_was_allowed_in_between_is_seen(cx: &mut TestAppContext) {
    let _reset = Reset;
    let _held = Connected::held();
    macos_says(false);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    let asked = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let counted = asked.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if matches!(event, ChatEvent::OpenPermissions) {
                counted.set(counted.get() + 1);
            }
        })
    });
    let before = open_the_list(cx, handle);
    assert!(has(&before, "chat-screen-blind") && has(&before, "chat-screen-permissions"), "macOS said no: {:?}", names_with(&before, "chat-screen"));
    // The person goes to the page of permissions by the row of the list, which puts the list away, and allows it there: the screen says yes when they come back.
    press_row(cx, handle, "chat-screen-permissions");
    assert_eq!(asked.get(), 1, "one press, one ask of the window for its page of permissions");
    assert_eq!(step(), share::Step::Idle, "and nothing was chosen by it");
    macos_says(true);
    let after = open_the_list(cx, handle);
    assert!(!has(&after, "chat-screen-blind") && !has(&after, "chat-screen-permissions"), "nothing of the no is kept: {:?}", names_with(&after, "chat-screen"));
    assert!(has(&after, "chat-screen-window"), "the window behind Cursio is the first row, as where nothing was in the way: {:?}", names_with(&after, "chat-screen"));
    put_the_list_away(cx, handle);
    // And the other way: what was allowed can be taken back, and the list has it at the next press.
    macos_says(false);
    let again = open_the_list(cx, handle);
    assert!(has(&again, "chat-screen-blind"), "the no is seen again: {:?}", names_with(&again, "chat-screen"));
    put_the_list_away(cx, handle);
}

#[gpui_kit::test]
fn the_row_to_the_page_of_permissions_opens_no_address_by_itself(cx: &mut TestAppContext) {
    let _reset = Reset;
    let held = Connected::held();
    macos_says(false);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    open_the_list(cx, handle);
    press_row(cx, handle, "chat-screen-permissions");
    assert_eq!(cx.opened_url(), None, "the list asks the window for its page and opens no address of its own");
    assert!(held.asked().is_empty(), "and the controller heard nothing: {:?}", held.asked());
}

#[gpui_kit::test]
fn a_system_that_gives_no_list_of_windows_is_said_apart_from_macos_saying_no_and_still_offers_the_screens(cx: &mut TestAppContext) {
    let _reset = Reset;
    let _held = Connected::with_displays(vec![monitor(1, "Built-in Display")]);
    macos_says(true);
    eyes_in_test(Some(Arc::new(NoList)));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    let open = open_the_list(cx, handle);
    assert!(has(&open, "chat-screen-unlisted"), "the system gave no list and the list says so: {:?}", names_with(&open, "chat-screen"));
    assert!(!has(&open, "chat-screen-blind") && !has(&open, "chat-screen-permissions"), "macOS did not say no: {:?}", names_with(&open, "chat-screen"));
    assert!(has(&open, "chat-screen-display-1") && !has(&open, "chat-screen-window"), "the screens that the controller names are still offered, and no window is: {:?}", names_with(&open, "chat-screen"));
    put_the_list_away(cx, handle);
}

#[gpui_kit::test]
fn where_the_system_gave_no_list_and_there_is_no_screen_either_the_line_that_says_why_is_all_there_is(cx: &mut TestAppContext) {
    let _reset = Reset;
    let _held = Connected::held();
    macos_says(true);
    eyes_in_test(Some(Arc::new(NoList)));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    let open = open_the_list(cx, handle);
    assert!(has(&open, "chat-screen-unlisted") && !has(&open, "chat-screen-none"), "no `No window to show` is added to what says why: {:?}", names_with(&open, "chat-screen"));
    put_the_list_away(cx, handle);
}

#[gpui_kit::test]
fn where_macos_said_no_and_the_system_gave_no_list_both_are_said_and_an_empty_screen_is_no_fault_of_the_system(cx: &mut TestAppContext) {
    let _reset = Reset;
    let _held = Connected::held();
    macos_says(false);
    eyes_in_test(Some(Arc::new(NoList)));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    let both = open_the_list(cx, handle);
    for name in ["chat-screen-blind", "chat-screen-permissions", "chat-screen-unlisted"] {
        assert!(has(&both, name), "{name} is said: {:?}", names_with(&both, "chat-screen"));
    }
    assert!(both["chat-screen-blind"].1 < both["chat-screen-unlisted"].1, "the answer of macOS first: {:?}", names_with(&both, "chat-screen"));
    put_the_list_away(cx, handle);
    // macOS said no, and there is no window and no screen: the dimmed line says so after the lines that say why, and the system is not blamed for it.
    eyes_in_test(Some(Arc::new(StandIn { windows: Vec::new(), ..StandIn::sample() })));
    let empty = open_the_list(cx, handle);
    assert!(has(&empty, "chat-screen-blind") && has(&empty, "chat-screen-none") && !has(&empty, "chat-screen-unlisted"), "{:?}", names_with(&empty, "chat-screen"));
    assert!(empty["chat-screen-permissions"].1 < empty["chat-screen-none"].1, "{:?}", names_with(&empty, "chat-screen"));
    put_the_list_away(cx, handle);
}

#[gpui_kit::test]
fn after_a_refusal_at_the_start_the_list_opens_again_and_a_choice_is_asked_about_afresh(cx: &mut TestAppContext) {
    let _reset = Reset;
    let held = Connected::with_displays(vec![monitor(1, "Built-in Display")]);
    macos_says(false);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    open_the_list(cx, handle);
    press_row(cx, handle, "chat-screen-window");
    press_row(cx, handle, "chat-screen-go");
    assert!(matches!(held.asked().as_slice(), [share::Request::Grant { .. }]), "the controller heard of the choice at the person's yes and not before: {:?}", held.asked());
    // The refusal is the controller's, where it was asked to begin: the list did not make it up, and it does not keep it.
    share::with(|ui| ui.apply(share::Event::Ended(share::EndWhy::Refused("macOS has not let Cursio record the screen".to_string()))));
    redraw(cx);
    cx.run_until_parked();
    assert!(matches!(step(), share::Step::Ended(share::Ended { why: share::EndWhy::Refused(_), .. })), "the share did not begin: {:?}", step());
    // Back at the list once the person has allowed the recording: nothing of the refusal stands in the way, and what is chosen is asked about again.
    macos_says(true);
    let again = open_the_list(cx, handle);
    assert!(has(&again, "chat-screen-window") && !has(&again, "chat-screen-blind"), "the list is open again, as it is read now: {:?}", names_with(&again, "chat-screen"));
    press_row(cx, handle, "chat-screen-window");
    let asked_about = step();
    assert!(matches!(asked_about, share::Step::Preview(_)), "a choice is asked about again from the card that said it could not begin: {asked_about:?}");
}

#[gpui_kit::test]
fn the_press_lists_the_windows_once_and_waits_for_no_probe_and_a_choice_asks_the_eyes_for_nothing(cx: &mut TestAppContext) {
    let _reset = Reset;
    let held = Connected::with_displays(vec![monitor(1, "Built-in Display")]);
    macos_says(false);
    // The eyes of the test count what they are asked. Where they would refuse, the probe of the Mac is what a press must not wait for, and the list reads macOS without it.
    let eyes = Arc::new(Counting::of(StandIn { recording: false, ..StandIn::sample() }));
    eyes_in_test(Some(eyes.clone()));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap();
    let before = eyes.asked();
    let open = open_the_list(cx, handle);
    assert!(has(&open, "chat-screen-blind") && has(&open, "chat-screen-window"), "macOS said no and the windows are offered: {:?}", names_with(&open, "chat-screen"));
    let opened = eyes.asked();
    assert_eq!(opened, Asked { windows: before.windows + 1, ..before }, "one listing of the windows, no leave, no probe and no picture for the list");
    // A choice asks the eyes for nothing either: no picture is made by choosing, and nothing reaches the controller before the person's yes.
    press_row(cx, handle, "chat-screen-window");
    assert!(matches!(step(), share::Step::Preview(_)), "the share is asked about: {:?}", step());
    assert_eq!(eyes.asked(), opened, "choosing asks the eyes for nothing, a picture least of all");
    assert!(held.asked().is_empty(), "and the controller heard nothing: {:?}", held.asked());
    // The question is taken back, and the next press lists the windows once more and no more than once.
    press_row(cx, handle, "chat-screen-cancel");
    open_the_list(cx, handle);
    let again = eyes.asked();
    assert_eq!((again.windows, again.probes, again.pictures), (opened.windows + 1, opened.probes, opened.pictures), "each press lists once: {again:?} after {opened:?}");
    put_the_list_away(cx, handle);
}
