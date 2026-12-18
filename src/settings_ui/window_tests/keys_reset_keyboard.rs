//! The Reset of a command's keys on the Keyboard page, pressed with a key: the button goes with the press, so the keyboard must go on to the command and not be left on what is not drawn
//! (a window with no keyboard reaches none of its keys), and the row must stay in sight when the lines over the rows that told of a clash go with the clash that the Reset ends.

use super::keyboard_page::given;
use super::rows_keyboard::{keyboard_is, tap};
use super::*;
use crate::config_edit::apply;

/// The window's owner as far as this page asks it: what is picked is written into the text of the file, and the page is told what the file says now, before the next frame is drawn.
fn owner(cx: &mut TestAppContext, view: &Entity<SettingsView>, file: &str) -> gpui_kit::Subscription {
    let text = Rc::new(RefCell::new(file.to_string()));
    cx.update(|cx| {
        cx.subscribe(view, move |page, event: &SettingsEvent, cx| {
            let SettingsEvent::Pick(pick) = event else { return };
            let now = apply(&text.borrow(), &pick.changes()).expect("the file is a config");
            let config = Config::parse(&now).expect("a config");
            *text.borrow_mut() = now;
            page.update(cx, |page, cx| page.show(&config, ThemeChoice::Auto, cx));
        })
    })
}

/// The keyboard is put on the stop called `name`, as a Tab that came to it would, and the window draws.
fn on_stop(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let stop = view.stop(name, cx);
            window.focus(&stop, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// The page is taken so that the control called `name` stands a little under the top of what it scrolls, which is where a search leaves the row that it found.
fn under_the_head(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    let boxes = drawn(cx, handle);
    let (spot, body) = (boxes.at(name), boxes.at("settings-body"));
    let delta = spot.y - (body.y + 24.0);
    cx.update(|cx| {
        let scroll = view.read(cx).scroll.clone();
        let at = scroll.offset();
        scroll.set_offset(gpui_kit::point(at.x, at.y - px(delta)));
    });
    let boxes = drawn(cx, handle);
    assert!(same(boxes.at(name).y, body.y + 24.0), "the row stands under the head, where a search would leave it: {:?} in {body:?}", boxes.at(name));
}

/// Whether the box `Filter` has the keyboard.
fn filter_has_it(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).keys_filter.read(cx).focus.is_focused(window)).expect("the window is open")
}

#[gpui_kit::test]
fn a_reset_pressed_with_a_key_keeps_the_keyboard_on_the_command_and_the_command_in_sight(cx: &mut TestAppContext) {
    // Split right was given the key that Clear screen has, so the page opens with the lines that tell of the clash over its rows, and they go with the clash that the Reset ends.
    let file = "[keys]\nsplit-right = [\"cmd-k\"]\n";
    let (_guard, handle, view) = super::keyboard_page::open(cx, &given(file));
    let _owner = owner(cx, &view, file);
    let before = drawn(cx, handle);
    assert!(before.has("settings-banner-keys") && before.has("key-reset-split-right"), "the clash is told over the rows and the command has a Reset");

    // Tab comes from the `+` of the command to its Reset, which is a button of the kit and no stop of the page's own; Enter presses it.
    on_stop(cx, handle, &view, "key-record-split-right");
    tap(cx, handle, "tab");
    assert_eq!(keyboard_is(cx, &view).0, "other", "the keyboard is on the Reset");
    // The command stands where a search leaves it, a little under the head, so that the lines over it that go take it out of sight.
    under_the_head(cx, handle, &view, "key-row-split-right");
    tap(cx, handle, "enter");

    let after = drawn(cx, handle);
    assert!(!after.has("key-reset-split-right") && !after.has("settings-banner-keys"), "the keys are back, and the Reset and the clash's lines are gone with them");
    assert_eq!(keyboard_is(cx, &view).0, "key-record-split-right", "the keyboard stays with the command: {}", said(cx, &view));
    let (row, body) = (after.at("key-row-split-right"), after.at("settings-body"));
    assert!(row.y >= body.y && row.bottom() <= body.bottom(), "the command is in sight where the lines over it went: {row:?} in {body:?}");

    // The keys go on from there: Tab to the next command, and back.
    tap(cx, handle, "tab");
    assert_ne!(keyboard_is(cx, &view).0, "key-record-split-right", "Tab goes on");
    tap(cx, handle, "shift-tab");
    assert_eq!(keyboard_is(cx, &view).0, "key-record-split-right", "and Shift-Tab comes back to the command that was put back");
}

#[gpui_kit::test]
fn a_reset_that_takes_the_command_out_of_the_list_that_the_box_filter_made_gives_the_keyboard_to_the_box(cx: &mut TestAppContext) {
    // The key that was found is the one Reset takes away: the list that is left has no row for the keyboard to stay on, and the box that made the list is where the person was working.
    let file = "[keys]\nsplit-right = [\"cmd-k\"]\n";
    let (_guard, handle, view) = super::keyboard_page::open(cx, &given(file));
    let _owner = owner(cx, &view, file);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.keys_filter.update(cx, |field, cx| field.preset("cmd+k", window, cx)))).expect("the window is open");
    assert!(drawn(cx, handle).has("key-reset-split-right"), "the box lists the commands that have Command-K, and Split right is one");

    on_stop(cx, handle, &view, "key-record-split-right");
    tap(cx, handle, "tab");
    assert_eq!(keyboard_is(cx, &view).0, "other", "the keyboard is on the Reset");
    tap(cx, handle, "enter");

    assert!(!drawn(cx, handle).has("key-row-split-right"), "the box no longer lists the command");
    assert!(filter_has_it(cx, handle, &view), "the keyboard is in the box: {}", said(cx, &view));
}

#[gpui_kit::test]
fn a_control_that_goes_while_it_has_the_keyboard_gives_it_back_to_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, view) = super::keyboard_page::open(cx, &Config::default());
    on_stop(cx, handle, &view, "key-record-new-tab");
    assert_eq!(keyboard_is(cx, &view).0, "key-record-new-tab");
    // The box is given words that leave the command out: its row, with the stop that has the keyboard, is not drawn any more.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.keys_filter.update(cx, |field, cx| field.preset("zzzz", window, cx)))).expect("the window is open");
    assert!(!drawn(cx, handle).has("key-row-new-tab"));
    assert_eq!(keyboard_is(cx, &view).0, "settings", "the window has the keyboard, and not nothing: {}", said(cx, &view));
    // Its keys reach it again: Tab goes to a stop of the page.
    tap(cx, handle, "tab");
    assert_ne!(keyboard_is(cx, &view).0, "settings", "Tab comes to a stop");
}
