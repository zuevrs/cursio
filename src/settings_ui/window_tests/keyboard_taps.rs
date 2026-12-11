//! A double tap on the Keyboard page (k6 of `build83_keys_layer`): recorded by tapping a modifier twice over the plus or over a key, within 300 ms and
//! with no other key between; a late tap, or a key between, begins again; a double tap that another command has is asked about; the page that records
//! is not run over by the command that has the double tap it hears; and the caps fit a window of 410 points.
//!
//! The clock is stepped by hand (`step_clock_in_test`): 300 ms is `advance_clock`, never a sleep. As in the other tests of the page, a pick is only
//! heard, so a test that wants the page to show a double tap gives it that config in the first place.

use super::keyboard_page::{given, hit, open, plus, tap, touch, words};
use super::welcome_settings::narrow;
use super::*;
use std::cell::Cell;
use std::time::Duration;

fn ms(millis: u64) {
    crate::widgets::advance_clock(Duration::from_millis(millis));
}

fn new_tab_with(extra: &[&str]) -> Pick {
    let mut list = vec!["cmd-t"];
    list.extend_from_slice(extra);
    Pick::Keys(vec![("new-tab", Some(words(&list)))])
}

#[gpui_kit::test]
fn a_modifier_tapped_twice_over_the_plus_is_added_as_a_double_tap(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    plus(cx, handle, &view, "new-tab");
    assert!(said(cx, &view).contains("keys: recording new-tab (adding)"), "{}", said(cx, &view));
    tap(cx, handle, "platform");
    assert!(picked.borrow().is_empty() && said(cx, &view).contains("recording new-tab"), "one tap is half: {}", said(cx, &view));
    ms(120);
    tap(cx, handle, "platform");
    assert_eq!(*picked.borrow(), [new_tab_with(&["double-cmd"])]);
    assert!(!said(cx, &view).contains("recording"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn each_of_the_four_modifiers_can_be_the_double_tap(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    for (key, word) in [("platform", "double-cmd"), ("alt", "double-alt"), ("control", "double-ctrl"), ("shift", "double-shift")] {
        picked.borrow_mut().clear();
        plus(cx, handle, &view, "new-tab");
        tap(cx, handle, key);
        ms(50);
        tap(cx, handle, key);
        assert_eq!(*picked.borrow(), [new_tab_with(&[word])], "{key}");
    }
}

#[gpui_kit::test]
fn a_second_tap_after_300_ms_is_the_first_of_a_new_pair_and_the_recording_goes_on(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    plus(cx, handle, &view, "new-tab");
    tap(cx, handle, "shift");
    ms(301);
    tap(cx, handle, "shift");
    assert!(picked.borrow().is_empty() && said(cx, &view).contains("recording new-tab"), "a late tap writes nothing: {}", said(cx, &view));
    ms(300);
    tap(cx, handle, "shift");
    assert_eq!(*picked.borrow(), [new_tab_with(&["double-shift"])], "300 ms after the late one it is its second");
}

#[gpui_kit::test]
fn a_key_between_the_taps_or_another_modifier_begins_again(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    plus(cx, handle, &view, "new-tab");
    tap(cx, handle, "alt");
    tap(cx, handle, "shift");
    assert!(picked.borrow().is_empty(), "two different modifiers are no double tap");
    // A plain key is refused (it belongs to the program in a pane), and it ends the count all the same.
    hit(cx, handle, "a");
    assert!(said(cx, &view).contains("refused"), "{}", said(cx, &view));
    tap(cx, handle, "shift");
    assert!(picked.borrow().is_empty(), "the Shift before the key is gone: this is a first tap");
    tap(cx, handle, "shift");
    assert_eq!(*picked.borrow(), [new_tab_with(&["double-shift"])]);
}

#[gpui_kit::test]
fn a_double_tap_is_a_cap_that_is_recorded_over_taken_away_or_left(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &given("[keys]\nnew-tab = [\"cmd-t\", \"double-cmd\"]\n"));
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-chord-new-tab-0") && boxes.has("key-chord-new-tab-1") && boxes.has("key-reset-new-tab"), "the double tap is a cap of its own");
    assert!(said(cx, &view).contains("keys: new-tab = cmd-t, double-cmd"), "{}", said(cx, &view));
    // Recorded over by a double tap of another modifier.
    touch(cx, handle, &view, "key-chord-new-tab-1");
    assert!(said(cx, &view).contains("keys: recording new-tab (replacing 1)"), "{}", said(cx, &view));
    tap(cx, handle, "control");
    tap(cx, handle, "control");
    assert_eq!(*picked.borrow(), [new_tab_with(&["double-ctrl"])]);
    picked.borrow_mut().clear();
    ms(1000);
    // The same double tap again changes nothing.
    touch(cx, handle, &view, "key-chord-new-tab-1");
    tap(cx, handle, "platform");
    tap(cx, handle, "platform");
    assert!(picked.borrow().is_empty() && !said(cx, &view).contains("recording"), "{}", said(cx, &view));
    ms(1000);
    // Backspace takes it away: what is left is the table's own, which leaves the file.
    touch(cx, handle, &view, "key-chord-new-tab-1");
    hit(cx, handle, "backspace");
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", None)])]);
    picked.borrow_mut().clear();
    // Esc leaves it.
    touch(cx, handle, &view, "key-chord-new-tab-1");
    hit(cx, handle, "escape");
    assert!(picked.borrow().is_empty() && !said(cx, &view).contains("recording"));
}

#[gpui_kit::test]
fn a_double_tap_that_another_command_has_is_asked_about_and_replaced_on_a_yes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &given("[keys]\nzoom-pane = [\"cmd-shift-enter\", \"double-shift\"]\n"));
    let (picked, _listening) = listen(cx, &view);
    plus(cx, handle, &view, "new-tab");
    tap(cx, handle, "shift");
    tap(cx, handle, "shift");
    assert!(said(cx, &view).contains("keys: asking whether new-tab takes \u{21e7}\u{21e7} from zoom-pane"), "{}", said(cx, &view));
    assert!(picked.borrow().is_empty(), "nothing is written before the answer");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-replace-new-tab") && boxes.has("key-cancel-new-tab"));
    touch(cx, handle, &view, "key-replace-new-tab");
    assert_eq!(
        *picked.borrow(),
        [Pick::Keys(vec![("zoom-pane", None), ("new-tab", Some(words(&["cmd-t", "double-shift"])))])],
        "zoom pane gives it up and goes back to its own key, which leaves the file"
    );
}

#[gpui_kit::test]
fn the_page_that_records_hears_the_double_tap_that_another_command_has_and_runs_nothing(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let config = given("[keys]\nzoom-pane = [\"cmd-shift-enter\", \"double-shift\"]\n");
    let (_guard, handle, view) = open(cx, &config);
    // `open` binds the keys Cursio gives: the window now listens for the file's double tap as the app does after it reads the file.
    cx.update(|_| crate::keymap::live::remember(&config.keys));
    let ran = Rc::new(Cell::new(0usize));
    cx.update(|cx| {
        let ran = ran.clone();
        cx.on_action(move |_: &crate::actions::ZoomPane, _| ran.set(ran.get() + 1));
    });
    tap(cx, handle, "shift");
    ms(100);
    tap(cx, handle, "shift");
    assert_eq!(ran.get(), 1, "at rest the double tap runs its command in this window as in every window");
    ms(1000);
    plus(cx, handle, &view, "new-tab");
    tap(cx, handle, "shift");
    ms(100);
    tap(cx, handle, "shift");
    assert_eq!(ran.get(), 1, "while a key is recorded the page hears the double tap and the command does not run");
    assert!(said(cx, &view).contains("asking whether new-tab takes"), "{}", said(cx, &view));
    // Once the recording is over the window listens again.
    ms(1000);
    tap(cx, handle, "shift");
    ms(100);
    tap(cx, handle, "shift");
    assert_eq!(ran.get(), 2, "the double tap is the command's again");
}

#[gpui_kit::test]
fn a_double_tap_is_not_a_choice_for_the_prefix_and_the_key_after_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &given("keymap_prefix = \"ctrl-b\"\n"));
    let (picked, _listening) = listen(cx, &view);
    // The prefix is set, so its cap is there to be recorded over.
    touch(cx, handle, &view, "key-chord-prefix-0");
    tap(cx, handle, "shift");
    tap(cx, handle, "shift");
    assert!(picked.borrow().is_empty() && said(cx, &view).contains("recording prefix"), "the prefix is a key: {}", said(cx, &view));
    hit(cx, handle, "escape");
    plus(cx, handle, &view, "new-tab");
    hit(cx, handle, "ctrl-b");
    tap(cx, handle, "shift");
    tap(cx, handle, "shift");
    assert!(picked.borrow().is_empty() && said(cx, &view).contains("after the prefix"), "the key after a prefix is a key: {}", said(cx, &view));
}

#[gpui_kit::test]
fn the_words_under_a_recording_say_what_ends_it_and_the_tip_of_its_box_says_that_a_modifier_can_be_tapped_twice(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    plus(cx, handle, &view, "new-tab");
    let words = view.read_with(cx, |view, _| view.key_detail(crate::keymap::table::row_of("new-tab").unwrap()).map(|(text, _)| text.to_string()));
    let words = words.expect("a recording says what to press");
    // MENDED to the new fact: the line under the row says what ends the recording, in one line, and the keys that can be tapped twice are the tip of the box (`taps_tip_as`).
    // The pin of `Esc leaves it as it is` is DELETED (a word of the window, rule 8): what stays is that the box says which keys can be tapped twice.
    assert!(words.contains("Esc"), "{words}");
    let tip = crate::settings_ui::keyboard_page::taps_tip_as(false);
    assert!(tip.contains("tap \u{2318}, \u{2325}, \u{2303} or \u{21e7} twice"), "{tip}");
}

#[gpui_kit::test]
fn in_a_window_of_410_points_the_caps_of_double_taps_stay_inside_the_body(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = open(cx, &given("[keys]\nnew-tab = [\"cmd-shift-x\", \"double-cmd\", \"double-shift\", \"double-alt\"]\n"));
    let boxes = narrow(cx, handle, 410.0, 900.0);
    let body = boxes.at("settings-body");
    for name in ["key-row-new-tab", "key-chord-new-tab-1", "key-chord-new-tab-2", "key-chord-new-tab-3", "key-reset-new-tab"] {
        let spot = boxes.at(name);
        assert!(spot.x >= body.x - 0.5 && spot.right() <= body.right() + 0.5, "{name} {spot:?} sticks out of {body:?}");
    }
    assert!(boxes.at("key-chord-new-tab-1").w >= 24.0, "two caps have room for a finger");
}
