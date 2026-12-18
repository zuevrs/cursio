//! The wave: the button beside the microphone that begins a spoken conversation with the agent of the Thread (`ChatView::wave_button`). It is drawn only where a conversation can be held with the
//! Thread's agent and dictation is on, a press of it asks the window for the conversation (push to talk; nothing here opens a microphone), the keyboard reaches it and presses it, and a bar
//! that has no room for it lists it, so that the way in is never gone and never a button that does nothing. No agent runs: the Thread is told by hand, and what the window is asked is read
//! from the Thread's events.

use super::composer_and_bar::setting;
use super::composer_axis::drawn_in;
use super::menus_and_slash::{drawn_again, names_with};
use super::mentions_and_drafts::click_on;
use super::*;
use std::cell::RefCell;
use std::rc::Rc;

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(format!("wave-{who}")) }
}

/// The wave is drawn in the windows of this thread for as long as this is held, whether the test ends well or not (the flag is the thread's own, and a thread may run another test after this one).
struct WaveOn;

impl WaveOn {
    fn held() -> Self {
        crate::chat_ui::voice_call::wave_in_test(true);
        WaveOn
    }
}

impl Drop for WaveOn {
    fn drop(&mut self) {
        crate::chat_ui::voice_call::wave_in_test(false);
    }
}

/// Dictation is off in the settings for as long as this is held (the flag is the thread's own).
struct DictationOff;

impl DictationOff {
    fn held() -> Self {
        render::dictation_off_in_test(true);
        DictationOff
    }
}

impl Drop for DictationOff {
    fn drop(&mut self) {
        render::dictation_off_in_test(false);
    }
}

/// What the window is asked for by the Thread: each conversation that was begun, by its way (`false` is push to talk, `true` is hands-free).
fn asked_for(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<RefCell<Vec<bool>>> {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let listening = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::Converse { hands_free } = event {
                listening.borrow_mut().push(*hands_free);
            }
        })
        .detach()
    });
    asked
}

#[gpui_kit::test]
fn the_wave_stands_beside_the_microphone_and_begins_a_conversation_with_each_agent_that_has_one(cx: &mut TestAppContext) {
    let _wave = WaveOn::held();
    for who in ["Claude Code", "Codex", "omp"] {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello(who)]);
        let asked = asked_for(cx, &view);
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_in(window, cx, 860.0);
            let (Some(wave), Some(mic)) = (boxes.get("chat-voice-call"), boxes.get("chat-voice")) else {
                panic!("{who}: the wave and the microphone are drawn: {:?}", names_with(&boxes, "chat-"));
            };
            assert!(wave.0 + wave.2 <= mic.0 + 0.5, "{who}: the wave stands before the microphone: {wave:?} {mic:?}");
            assert!((wave.1 + wave.3 / 2.0 - (mic.1 + mic.3 / 2.0)).abs() <= 1.0, "{who}: they are in one row: {wave:?} {mic:?}");
            click_on(window, cx, "chat-voice-call");
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(*asked.borrow(), [false], "{who}: a press asks for the conversation that is held with the key, and for nothing more");
    }
}

#[gpui_kit::test]
fn the_keyboard_reaches_the_wave_and_enter_begins_the_conversation(cx: &mut TestAppContext) {
    let _wave = WaveOn::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    let asked = asked_for(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        window.render_frame(cx);
        let mut reached = false;
        for _ in 0..60 {
            window.press("tab", cx);
            window.render_frame(cx);
            if crate::controls::stop_here(window).as_deref() == Some("chat-voice-call") {
                reached = true;
                break;
            }
        }
        assert!(reached, "Tab reaches the wave");
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(*asked.borrow(), [false], "Enter presses it as a click does: one conversation, push to talk");
}

#[gpui_kit::test]
fn there_is_no_wave_where_there_is_no_conversation_to_begin_and_none_where_nothing_listens(cx: &mut TestAppContext) {
    let _wave = WaveOn::held();
    for who in ["Gemini CLI", "OpenCode"] {
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello(who)]);
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_in(window, cx, 860.0);
            assert!(!boxes.contains_key("chat-voice-call"), "{who}: an agent whose replies are not told apart has no conversation to begin: {:?}", names_with(&boxes, "chat-"));
            assert!(boxes.contains_key("chat-voice"), "{who}: and its microphone is as it was");
        })
        .unwrap();
    }
    // Where dictation is off in the settings there is no microphone, and a wave would be a way to speak where nothing is listening.
    let _off = DictationOff::held();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_in(window, cx, 860.0);
        assert!(!boxes.contains_key("chat-voice-call"), "no wave with dictation off: {:?}", names_with(&boxes, "chat-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_bar_with_no_room_for_the_wave_lists_it_and_the_row_begins_the_conversation(cx: &mut TestAppContext) {
    let _wave = WaveOn::held();
    // The Thread of an agent has the chip of its model, and one setting that is not the usual (the sandbox). They take the room that the wave would have, and the setting is a control that is no
    // part of the row of the model and the buttons, so the bar has an overflow (`slots::plan_with_bare`) where the room is short. A bar that holds the `+`, the model, the wave and the send and nothing
    // else keeps all of them in one row (`slots::stacked_forms`) and has no overflow to list the wave in.
    let items = vec![setting("model", "Model", "model", "sonnet", "Claude Sonnet 4.5"), setting("sandbox", "Sandbox", "other", "ws", "workspace-write")];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Settings { items }]);
    let asked = asked_for(cx, &view);
    let mut listed_at = None;
    cx.update_window(handle, |_, window, cx| {
        // From a wide pane to the narrowest Thread that works (174 points, in a pane of 200) and below it, to the narrowest that the layout makes (116 points).
        for width in [860.0, 420.0, 360.0, 300.0, 240.0, 200.0, 180.0, 174.0, 173.0, 116.0] {
            let boxes = drawn_in(window, cx, width);
            if boxes.contains_key("chat-voice-call") {
                continue;
            }
            // A Thread in a pane with no room to work in draws no bar at all (`give_up`, `narrow::SMALL_FROM`): it says so and offers `Zoom pane`, which gives the pane the whole tab, and the bar
            // its room. It is no bar that has left the wave out, and it has no overflow; the rule is pinned by its own test (`narrow`).
            if boxes.contains_key("chat-give-up") {
                continue;
            }
            // Not in the bar: the way in is a row of the overflow's list, at every width that has a bar and no room in it for the button.
            assert!(boxes.contains_key("chat-more"), "{width}: the wave is left out of the bar, so the overflow is there: {:?}", names_with(&boxes, "chat-"));
            click_on(window, cx, "chat-more");
            let open = drawn_again(window, cx);
            assert!(open.contains_key("chat-more-wave"), "{width}: the list of the overflow has the wave: {:?}", names_with(&open, "chat-"));
            window.press("escape", cx);
            window.render_frame(cx);
            listed_at.get_or_insert(width);
        }
    })
    .unwrap();
    let width = listed_at.expect("a bar that is narrow enough has the wave behind its overflow");
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, width);
        click_on(window, cx, "chat-more");
        drawn_again(window, cx);
        click_on(window, cx, "chat-more-wave");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(*asked.borrow(), [false], "the row of the list does what the button does: one conversation, push to talk");
}
