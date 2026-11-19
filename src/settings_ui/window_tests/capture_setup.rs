//! The setup of the capture of the window in front, on the page `macOS permissions` (b2604, a): a switch that is off, step 1 (the leave to record the screen, said again where it is
//! wanted) and step 2 (the key). macOS is never asked and no pane is opened: `Fake` says what it has allowed and keeps what was asked of it and what was opened.

use super::permissions::{NONE, SCREEN_ONLY, page};
use super::cursor_rows::into_view;
use super::*;
use crate::screen::{Access, Need};
use crate::settings_ui::permissions_page::Fake;
use crate::speech;

/// The page taken down to the control `name`, which must then stand inside the body that scrolls: a press at a place that is outside it lands on nothing.
fn reach(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    let boxes = into_view(cx, handle, view, name);
    let (body, at) = (boxes.at("settings-body"), boxes.at(name));
    assert!(at.y >= body.y && at.bottom() <= body.bottom(), "{name} {at:?} is not inside the body {body:?}");
}

/// A key as a person presses it, through the window's own dispatch.
fn press_key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(crate::testkit::keys::parse(keys).expect("a keystroke"), cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn the_capture_is_a_switch_that_is_off_and_two_steps_in_the_order_they_are_done(cx: &mut TestAppContext) {
    let fake = Fake::saying(SCREEN_ONLY, speech::Access::Ready, Some(2));
    let (_guard, handle, view) = page(cx, &fake);
    let boxes = drawn(cx, handle);
    let (switch, standing, button, key) = (boxes.at("capture-window"), boxes.at("capture-screen-standing"), boxes.at("capture-screen-open"), boxes.at("shortcut-6"));
    assert!(switch.y < standing.y && standing.y < key.y, "the switch, step 1 and step 2 follow one another: {switch:?} {standing:?} {key:?}");
    assert!(same(standing.middle(), button.middle()) && standing.right() <= button.x + 0.5, "the word of step 1 stands left of its button on one line: {standing:?} {button:?}");
    assert!(boxes.at("permission-notifications-open").y < switch.y, "the four rows come first and the capture is under them");
    let told = said(cx, &view);
    assert!(told.contains("  capture: off, key \u{2303}\u{2325}W, text off\n"), "the page says how the capture stands to a script, and that it is off until a person switches it on: {told}");
    assert!(fake.borrow().asked.is_empty() && fake.borrow().opened.is_empty(), "drawing the setup asks macOS nothing");
}

#[gpui_kit::test]
fn the_switch_picks_the_capture_and_touches_no_key_and_no_leave(cx: &mut TestAppContext) {
    let fake = Fake::saying(NONE, speech::Access::Ready, Some(2));
    let (_guard, handle, view) = page(cx, &fake);
    let (picked, _listening) = listen(cx, &view);
    click(cx, handle, "capture-window");
    assert_eq!(*picked.borrow(), [Pick::CaptureWindow(true)], "a press on the switch is the one pick");
    assert!(fake.borrow().asked.is_empty(), "switching it on asks macOS for nothing: the first press of the key says where to go");
}

#[gpui_kit::test]
fn step_one_asks_for_the_screen_alone_and_what_is_allowed_is_only_looked_at(cx: &mut TestAppContext) {
    let fake = Fake::saying(NONE, speech::Access::Ready, Some(2));
    let (guard, handle, view) = page(cx, &fake);
    // The setup is under the four rows, under the fold of the window: the page is taken down to it, as a hand would scroll.
    reach(cx, handle, &view, "capture-screen-open");
    assert!(said(cx, &view).contains("screen-recording not-allowed"), "{}", said(cx, &view));
    click(cx, handle, "capture-screen-open");
    assert_eq!(fake.borrow().asked, [Need::Recording], "step 1 asks for the one thing, and not for the mouse");
    assert_eq!(fake.borrow().opened, [Need::Recording.pane_address()], "and opens its pane");

    // The lock of the windows is one for the process and is not taken twice by one test: the first window lets go of it before the second opens.
    drop(guard);
    let allowed = Fake::saying(Access::ALL, speech::Access::Ready, Some(2));
    let (_guard2, handle2, view2) = page(cx, &allowed);
    reach(cx, handle2, &view2, "capture-screen-open");
    click(cx, handle2, "capture-screen-open");
    assert!(allowed.borrow().asked.is_empty(), "what macOS has allowed is not asked again: {:?}", allowed.borrow().asked);
    assert_eq!(allowed.borrow().opened, [Need::Recording.pane_address()], "the button opens the pane, to look");
}

#[gpui_kit::test]
fn step_two_records_a_key_and_refuses_one_that_another_shortcut_has(cx: &mut TestAppContext) {
    let fake = Fake::saying(SCREEN_ONLY, speech::Access::Ready, Some(2));
    let (_guard, handle, view) = page(cx, &fake);
    let (picked, _listening) = listen(cx, &view);
    reach(cx, handle, &view, "shortcut-6");
    click(cx, handle, "shortcut-6");
    assert!(said(cx, &view).contains("recording Capture"), "the key well listens: {}", said(cx, &view));
    // The key that pointing at the screen has is refused, by the name of its row.
    press_key(cx, handle, "ctrl-alt-p");
    assert!(picked.borrow().is_empty(), "no pick for a key that is taken: {:?}", picked.borrow());
    assert!(said(cx, &view).contains("recording Capture"), "and it goes on listening");
    press_key(cx, handle, "ctrl-alt-j");
    assert_eq!(*picked.borrow(), [Pick::Shortcut(Shortcut::Capture, Some("ctrl-alt-j".to_string()))], "a key that is free is the pick, and it does not switch the capture on");
    // The dump has a word of its own that holds `recording` (`screen-recording allowed`): what it says of a key that is being recorded is `; recording Capture`.
    assert!(!said(cx, &view).contains("; recording"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn the_key_of_the_capture_is_one_that_another_shortcut_may_not_take_while_it_is_on(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.capture.enabled = true;
    let (_guard, handle, view) = settings_window(cx, Page::General, &config);
    drawn(cx, handle);
    cx.update(|cx| {
        let view = view.read(cx);
        let spec = config.capture.key.clone();
        assert_eq!(view.used_by(Shortcut::Region, &spec), Some(shortcut_name(Shortcut::Capture)), "pointing at the screen is told whose keys they are");
        assert_eq!(view.used_by(Shortcut::Capture, &spec), None, "a shortcut is not refused its own keys");
        assert_eq!(shortcut_name(Shortcut::Capture), "Capture the window in front");
    });
    // Off, the key is not asked of the system, so it is nobody's: another shortcut may have it.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.config.capture.enabled = false;
            cx.notify();
        })
    })
    .expect("the window is open");
    cx.update(|cx| assert_eq!(view.read(cx).used_by(Shortcut::Region, &config.capture.key), None));
}

#[gpui_kit::test]
fn the_search_finds_the_capture_by_what_a_person_would_type(cx: &mut TestAppContext) {
    let fake = Fake::saying(Access::ALL, speech::Access::Ready, Some(2));
    let (_guard, handle, view) = page(cx, &fake);
    for (query, title) in [
        ("capture window", "Capture the window in front"),
        ("screenshot", "Capture the window in front"),
        ("shortcut", "2. Choose the key"),
        ("record the screen", "1. Let Cursio record the screen"),
        ("window text", "Take the words of the window too"),
        ("read other apps", "Let Cursio read other apps"),
    ] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, found, ..)| *page == Page::Permissions && *found == title), "{query:?} finds {title:?} on the page: {found:?}");
    }
}

#[gpui_kit::test]
fn in_the_narrowest_window_the_steps_are_whole_and_their_controls_a_hand_wide(cx: &mut TestAppContext) {
    let fake = Fake::saying(NONE, speech::Access::Undecided, None);
    let (_guard, handle, _view) = page(cx, &fake);
    let boxes = super::welcome_settings::narrow(cx, handle, 560.0, 900.0);
    let body = boxes.at("settings-body");
    for name in ["capture-window", "capture-screen-standing", "capture-screen-open", "shortcut-6", "capture-text", "capture-text-access-standing", "capture-text-access-open"] {
        let spot = boxes.at(name);
        assert!(spot.x >= body.x - 0.5 && spot.right() <= body.right() + 0.5, "{name} {spot:?} is not whole in {body:?}");
    }
    assert!(boxes.at("capture-screen-open").h >= 24.0 && boxes.at("capture-window").h >= 24.0, "the button and the switch are a hand tall");
}

#[gpui_kit::test]
fn the_words_of_the_window_are_a_switch_and_a_step_of_their_own_and_the_step_asks_for_accessibility_alone(cx: &mut TestAppContext) {
    let fake = Fake::saying(NONE, speech::Access::Ready, Some(2));
    let (_guard, handle, view) = page(cx, &fake);
    let boxes = drawn(cx, handle);
    let (key, text, access) = (boxes.at("shortcut-6"), boxes.at("capture-text"), boxes.at("capture-text-access-open"));
    assert!(key.y < text.y && text.y < access.y, "the switch of the words and its step come after the two steps of the capture: {key:?} {text:?} {access:?}");
    assert!(said(cx, &view).contains(", text off\n"), "the page says that the words are off until a person switches them on: {}", said(cx, &view));
    let (picked, _listening) = listen(cx, &view);
    reach(cx, handle, &view, "capture-text");
    click(cx, handle, "capture-text");
    assert_eq!(*picked.borrow(), [Pick::CaptureText(true)], "the switch of the words is the one pick: it does not switch the capture itself");
    assert!(fake.borrow().asked.is_empty(), "switching the words on asks macOS for nothing: the step beside it says where to go");
    reach(cx, handle, &view, "capture-text-access-open");
    click(cx, handle, "capture-text-access-open");
    assert_eq!(fake.borrow().asked, [Need::Accessibility], "the step asks for Accessibility alone, and not for the screen");
    assert_eq!(fake.borrow().opened, [Need::Accessibility.pane_address()], "and opens its pane");
}
