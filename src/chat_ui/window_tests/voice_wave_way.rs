//! The way that the wave begins a conversation in: the way that the person chose last, hands-free until they chose to hold (`CallMode`, `render::call_is_hands_free`). The Thread reads it from the settings,
//! and a way that is chosen at its menu is known at once. What a press asks for follows it, in the bar and in the row of the overflow, and its tip says it. No agent runs and nothing opens a
//! microphone: the Thread is told by hand, and what it asks of the window is read from its events.

use super::composer_axis::drawn_in;
use super::mentions_and_drafts::click_on;
use super::voice_wave::{WaveOn, asked_for, hello};
use super::*;
use crate::config::{CallMode, Config};

/// The settings as a file that says hold to talk would give them.
fn holding() -> Config {
    let mut config = Config::default();
    config.voice.call_mode = CallMode::Hold;
    config
}

/// What the thread kept of the way is let go of as this is held and when it is dropped, whether the test ends well or not (the thread may run another test, and it reads the settings again).
struct WayKept;

impl WayKept {
    fn held() -> Self {
        render::call_way_forgotten();
        WayKept
    }
}

impl Drop for WayKept {
    fn drop(&mut self) {
        render::call_way_forgotten();
    }
}

#[gpui_kit::test]
fn the_wave_begins_in_the_way_that_the_person_chose_last_whichever_row_of_the_menu_it_was(cx: &mut TestAppContext) {
    let _kept = WayKept::held();
    let _wave = WaveOn::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    let asked = asked_for(cx, &view);
    let press_the_wave = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            drawn_in(window, cx, 860.0);
            click_on(window, cx, "chat-voice-call");
        })
        .unwrap();
        cx.run_until_parked();
    };
    let choose_a_row = |cx: &mut TestAppContext, hands_free: bool| {
        // What a row of the menu does when it is pressed (`voice_call::rows_in`): the window is asked for the conversation of its way.
        cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.converse(hands_free, cx))).unwrap();
        cx.run_until_parked();
    };
    press_the_wave(cx);
    choose_a_row(cx, false);
    press_the_wave(cx);
    press_the_wave(cx);
    choose_a_row(cx, true);
    press_the_wave(cx);
    assert_eq!(*asked.borrow(), [true, false, false, false, true, true], "the wave begins as the person chose last, and begins hands-free where nothing was chosen");
}

#[gpui_kit::test]
fn a_file_that_says_hold_to_talk_makes_the_wave_hold_to_talk(cx: &mut TestAppContext) {
    let _kept = WayKept::held();
    let _wave = WaveOn::held();
    // The settings are read when the wave is drawn and when it is pressed, so the file is what the Thread's window reads for as long as the test goes on.
    with_test_config(holding(), || {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
        let asked = asked_for(cx, &view);
        cx.update_window(handle, |_, window, cx| {
            drawn_in(window, cx, 860.0);
            click_on(window, cx, "chat-voice-call");
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(*asked.borrow(), [false], "the way of the file is the way of the press: held with the key, and nothing more");
    });
}

#[test]
fn a_thread_reads_the_way_from_the_settings_and_a_way_chosen_in_the_window_is_known_at_once() {
    let _kept = WayKept::held();
    // This thread has read nothing yet, and a file that says nothing (or no file) is hands-free.
    assert!(render::call_is_hands_free());
    render::call_way_chosen(false);
    assert!(!render::call_is_hands_free(), "a choice is known before the file has been written and read again");
    render::call_way_chosen(true);
    assert!(render::call_is_hands_free());
}

#[test]
fn settings_that_say_hold_to_talk_are_what_a_thread_reads_when_it_has_read_nothing_yet() {
    let _kept = WayKept::held();
    assert!(!with_test_config(holding(), render::call_is_hands_free));
}

#[test]
fn the_words_of_the_wave_say_which_way_a_press_begins_in_and_ending_a_call_is_the_same_whichever_it_is() {
    let _kept = WayKept::held();
    let free = crate::chat_ui::voice_call::talk_words(false, "Codex");
    render::call_way_chosen(false);
    let held = crate::chat_ui::voice_call::talk_words(false, "Codex");
    assert_ne!(free, held, "the tip says which way a press begins in");
    assert!(free.contains("Codex") && held.contains("Codex"), "and with whom: {free:?} {held:?}");
    let ends = crate::chat_ui::voice_call::talk_words(true, "Codex");
    render::call_way_chosen(true);
    assert_eq!(ends, crate::chat_ui::voice_call::talk_words(true, "omp"), "ending a call is said alike for every agent and every way");
    assert_ne!(ends, free);
}
