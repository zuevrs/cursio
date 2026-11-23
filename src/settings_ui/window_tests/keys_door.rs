//! The door of the palette's `Change keybinding...` into the Keyboard page (build104, t2): `show_key_recording` opens the page with the row of the
//! command recording, over its first key where it has one and as a new key where it has none, and the next press is the new key; the page is taken
//! to the row when it is not in sight; a command that has no row, or whose keys are fixed, leaves the window as it was.

use super::keyboard_page::{given, hit, words};
use super::*;

/// What `from_another_page` gives back: the window's guard and handle, the view, the picks that were heard and what listens for them.
type Opened = (WindowGuard, AnyWindowHandle, Entity<SettingsView>, Rc<RefCell<Vec<Pick>>>, gpui_kit::Subscription);

/// The window with another page open, the keys of the app bound (a conflict is found by asking them), and what is picked heard.
fn from_another_page(cx: &mut TestAppContext, config: &Config) -> Opened {
    let (guard, handle, view) = settings_window(cx, Page::Appearance, config);
    cx.update(crate::app::bind_keys);
    let (picked, listening) = listen(cx, &view);
    (guard, handle, view, picked, listening)
}

fn door(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, id: &'static str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_key_recording(id, window, cx))).expect("the window is open");
    for _ in 0..3 {
        drawn(cx, handle);
    }
}

#[gpui_kit::test]
fn the_door_opens_the_page_with_the_commands_row_recording_over_its_first_key_and_the_next_press_is_the_new_key(cx: &mut TestAppContext) {
    let (_guard, handle, view, picked, _listening) = from_another_page(cx, &Config::default());
    // New Thread has two keys (Next tab had two, until Control-Tab became the key of the list of recent agents), so that it says which one is replaced.
    door(cx, handle, &view, "new-thread");
    assert_eq!(cx.update(|cx| view.read(cx).page), Page::Shortcuts, "the Keyboard page is open");
    assert!(said(cx, &view).contains("keys: recording new-thread (replacing 0)"), "{}", said(cx, &view));
    assert!(drawn(cx, handle).has("key-recording-new-thread"), "the row has its box that waits for the keys");
    hit(cx, handle, "cmd-shift-x");
    assert!(!said(cx, &view).contains("recording"), "the press ends the recording: {}", said(cx, &view));
    assert_eq!(
        *picked.borrow(),
        [Pick::Keys(vec![("new-thread", Some(words(&["cmd-shift-x", "cmd-n"])))])],
        "the first key of the command is the one that is replaced, the second stays"
    );
}

#[gpui_kit::test]
fn a_command_that_has_no_key_is_given_one_as_a_new_key(cx: &mut TestAppContext) {
    let (_guard, handle, view, picked, _listening) = from_another_page(cx, &given("[keys]\nnew-tab = []\n"));
    door(cx, handle, &view, "new-tab");
    assert!(said(cx, &view).contains("keys: recording new-tab (adding)"), "{}", said(cx, &view));
    hit(cx, handle, "alt-cmd-j");
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", Some(words(&["alt-cmd-j"])))])]);
}

#[gpui_kit::test]
fn escape_leaves_the_keys_as_they_were_and_the_door_can_be_used_again(cx: &mut TestAppContext) {
    let (_guard, handle, view, picked, _listening) = from_another_page(cx, &Config::default());
    door(cx, handle, &view, "next-tab");
    hit(cx, handle, "escape");
    assert!(!said(cx, &view).contains("recording"), "{}", said(cx, &view));
    assert!(picked.borrow().is_empty(), "Esc changes nothing: {:?}", picked.borrow());
    // The page is on Keyboard now; the door for another command moves the recording to that row.
    door(cx, handle, &view, "new-tab");
    assert!(said(cx, &view).contains("keys: recording new-tab (replacing 0)"), "{}", said(cx, &view));
    door(cx, handle, &view, "split-right");
    assert!(said(cx, &view).contains("keys: recording split-right (replacing 0)") && !said(cx, &view).contains("recording new-tab"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_row_far_down_the_page_is_taken_into_sight(cx: &mut TestAppContext) {
    let (_guard, handle, view, _picked, _listening) = from_another_page(cx, &Config::default());
    door(cx, handle, &view, "toggle-appearance");
    let boxes = drawn(cx, handle);
    let (row, body) = (boxes.at("key-recording-toggle-appearance"), boxes.at("settings-body"));
    assert!(row.y >= body.y - 0.5 && row.y + row.h <= body.y + body.h + 0.5, "the box that waits for the keys is in the window of the page: {row:?} in {body:?}");
}

#[gpui_kit::test]
fn a_command_with_no_row_or_with_fixed_keys_leaves_the_window_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view, picked, _listening) = from_another_page(cx, &Config::default());
    assert!(crate::keymap::table::row_of("context-menu").is_some_and(|row| !row.rebindable), "the row used here is one that is fixed");
    for id in ["context-menu", "no-such-row"] {
        door(cx, handle, &view, id);
        assert_eq!(cx.update(|cx| view.read(cx).page), Page::Appearance, "{id}: the page did not change");
        assert!(!said(cx, &view).contains("recording"), "{id}: {}", said(cx, &view));
    }
    assert!(picked.borrow().is_empty());
}
