//! The wave: the button beside the microphone that begins a spoken conversation with the agent of the Thread (`ChatView::wave_button`). It is drawn only where a conversation can be held with the
//! Thread's agent and dictation is on, a press of it asks the window for the conversation in the way that was chosen last (hands-free until the person chose to hold; nothing here opens a microphone), the keyboard reaches it and presses it, and a bar
//! that has no room for it lists it, so that the way in is never gone and never a button that does nothing. No agent runs: the Thread is told by hand, and what the window is asked is read
//! from the Thread's events.

use super::composer_and_bar::setting;
use super::composer_axis::drawn_in;
use super::menus_and_slash::{drawn_again, lit_row, names_with};
use super::mentions_and_drafts::click_on;
use super::*;
use std::cell::RefCell;
use std::rc::Rc;

pub(super) fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(format!("wave-{who}")) }
}

/// The wave is drawn in the windows of this thread for as long as this is held, whether the test ends well or not (the flag is the thread's own, and a thread may run another test after this one).
pub(super) struct WaveOn;

impl WaveOn {
    pub(super) fn held() -> Self {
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
pub(super) fn asked_for(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<RefCell<Vec<bool>>> {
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
        // Mended to the new fact: a person who has chosen nothing is begun hands-free (`CallMode`), not held to talk.
        assert_eq!(*asked.borrow(), [true], "{who}: a press asks for the conversation that is hands-free, until the person chose to hold, and for nothing more");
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
    // Mended to the new fact, as above: the way that nothing chose is hands-free.
    assert_eq!(*asked.borrow(), [true], "Enter presses it as a click does: one conversation, hands-free as the person has not chosen otherwise");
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
    // From a wide pane to the narrowest Thread that works (174 points, in a pane of 200) and below it, to the narrowest that the layout makes (116 points). Each width is a turn of its own, as every press of
    // a person is: what a press raises (a list that Escape puts away says so by an event) reaches its listeners when the turn ends, not between two widths of one turn, so a list that was still open at
    // the end of the last width is put away by a press on its button, and the click that opens it at this width is the first click of the turn.
    for width in [860.0, 420.0, 360.0, 300.0, 240.0, 200.0, 180.0, 174.0, 173.0, 116.0] {
        let listed = cx
            .update_window(handle, |_, window, cx| {
                let boxes = drawn_in(window, cx, width);
                if boxes.contains_key("chat-voice-call") {
                    return false;
                }
                // A Thread in a pane with no room to work in draws no bar at all (`give_up`, `narrow::SMALL_FROM`): it says so and offers `Zoom pane`, which gives the pane the whole tab, and the bar
                // its room. It is no bar that has left the wave out, and it has no overflow; the rule is pinned by its own test (`narrow`).
                if boxes.contains_key("chat-give-up") {
                    return false;
                }
                // Not in the bar: the way in is a row of the overflow's list, at every width that has a bar and no room in it for the button.
                assert!(boxes.contains_key("chat-more"), "{width}: the wave is left out of the bar, so the overflow is there: {:?}", names_with(&boxes, "chat-"));
                shut_the_list(window, cx, &boxes);
                click_on(window, cx, "chat-more");
                let open = drawn_again(window, cx);
                assert!(open.contains_key("chat-more-wave"), "{width}: the list of the overflow has the wave: {:?}", names_with(&open, "chat-"));
                window.press("escape", cx);
                window.render_frame(cx);
                true
            })
            .unwrap();
        cx.run_until_parked();
        if listed {
            listed_at.get_or_insert(width);
        }
    }
    let width = listed_at.expect("a bar that is narrow enough has the wave behind its overflow");
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_in(window, cx, width);
        shut_the_list(window, cx, &boxes);
        click_on(window, cx, "chat-more");
        drawn_again(window, cx);
        click_on(window, cx, "chat-more-wave");
    })
    .unwrap();
    cx.run_until_parked();
    // Mended to the new fact, as above: the row does what the button does, and the button begins hands-free where nothing chose another way.
    assert_eq!(*asked.borrow(), [true], "the row of the list does what the button does: one conversation, hands-free as the person has not chosen otherwise");
}

/// Puts away the list of the overflow when it is still open in what was just drawn, by a press on the button that opens it (the press toggles), the way a person who finds it open would.
fn shut_the_list(window: &mut Window, cx: &mut App, boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>) {
    if boxes.contains_key("chat-more-wave") {
        click_on(window, cx, "chat-more");
        drawn_again(window, cx);
    }
}

// ---- the menu of the microphone and of the wave has a way in that needs no pointer: the menu key ----

pub(super) const DRAFT: &str = "half of a thought that is not for the agent yet";

/// The field has these words in it, and its flag of being empty is set as its change would set it (`set_value` makes no change that the view hears).
pub(super) fn write_draft(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
            view.empty = words.trim().is_empty();
        });
    })
    .expect("the window is open");
}

/// Tab is pressed from the field until the keyboard is on the stop `name`.
pub(super) fn tab_until(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, name: &str) {
    let field = view.read(cx).focus.clone();
    window.focus(&field, cx);
    window.render_frame(cx);
    for _ in 0..60 {
        window.press("tab", cx);
        window.render_frame(cx);
        if crate::controls::stop_here(window).as_deref() == Some(name) {
            return;
        }
    }
    panic!("Tab does not reach {name}");
}

/// The menu key (`ContextMenu`: what Shift-F10 and the Menu key come to) is pressed where the keyboard is, and the window draws the frames that follow: the one that has the menu in it, and the
/// one after the key that lights its first row.
fn menu_key(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.dispatch_action(Box::new(crate::actions::ContextMenu), cx)).unwrap();
    cx.run_until_parked();
    for _ in 0..2 {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.simulate_next_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
}

fn voice_menu_is_open(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    view.read_with(cx, |view, _| view.small_menu.as_ref().is_some_and(|menu| menu.is("chat-voice-popup")))
}

#[gpui_kit::test]
fn the_menu_key_on_the_microphone_or_the_wave_opens_the_two_rows_of_the_menu_of_the_right_button(cx: &mut TestAppContext) {
    let _wave = WaveOn::held();
    // With words written the bare microphone stands beside the wave and Send's arrow; with none the microphone stands in Send's place. The stop of the microphone is `chat-voice` in both.
    for (stop, written) in [("chat-voice-call", true), ("chat-voice", true), ("chat-voice", false)] {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
        if written {
            write_draft(cx, handle, &view, DRAFT);
        }
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_in(window, cx, 860.0);
            assert_eq!(boxes.contains_key("chat-voice-circle"), !written, "{stop}: the microphone is in Send's place when nothing is written, and not otherwise: {:?}", names_with(&boxes, "chat-"));
            tab_until(window, cx, &view, stop);
        })
        .unwrap();
        menu_key(cx, handle);
        cx.update_window(handle, |_, window, cx| {
            let drawn = frames_of(window, cx);
            assert!(drawn.contains_key("chat-voice-converse") && drawn.contains_key("chat-voice-converse-free"), "{stop}: both rows of the menu are drawn: {:?}", names_with(&drawn, "chat-voice"));
            assert!(view.read(cx).small_menu.as_ref().is_some_and(|menu| menu.is("chat-voice-popup")), "{stop}: it is the one small menu of the Thread");
            assert_eq!(lit_row(window), Some(0), "{stop}: the first row is lit, so that Enter takes it and the arrow keys go on from it");
            window.press("escape", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(view.read(cx).small_menu.is_none(), "{stop}: Escape puts the menu away");
            assert_eq!(crate::controls::stop_here(window).as_deref(), Some(stop), "{stop}: and the keyboard is back on the button that it was taken from");
            assert_eq!(view.read(cx).draft(cx), if written { DRAFT } else { "" }, "{stop}: the field is as the person left it");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_row_of_the_menu_that_the_key_opened_begins_that_conversation_by_its_way_and_leaves_the_draft_alone(cx: &mut TestAppContext) {
    let _wave = WaveOn::held();
    for (downs, hands_free) in [(0, false), (1, true)] {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
        let asked = asked_for(cx, &view);
        write_draft(cx, handle, &view, DRAFT);
        cx.update_window(handle, |_, window, cx| {
            drawn_in(window, cx, 860.0);
            tab_until(window, cx, &view, "chat-voice-call");
        })
        .unwrap();
        menu_key(cx, handle);
        cx.update_window(handle, |_, window, cx| {
            for _ in 0..downs {
                window.press("down", cx);
                window.render_frame(cx);
            }
            assert_eq!(lit_row(window), Some(downs), "{hands_free}: the row that Enter takes is the one that the arrow keys went to");
            window.press("enter", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(*asked.borrow(), [hands_free], "{hands_free}: the row asks the window for its conversation, and for nothing more");
            assert!(view.read(cx).small_menu.is_none(), "{hands_free}: the pick puts the menu away");
            assert_eq!(crate::controls::stop_here(window).as_deref(), Some("chat-voice-call"), "{hands_free}: and the keyboard goes back to the wave");
            assert_eq!(view.read(cx).draft(cx), DRAFT, "{hands_free}: the draft is as the person left it");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn the_menu_key_opens_no_menu_of_the_microphone_off_its_buttons_or_for_an_agent_that_has_no_conversation(cx: &mut TestAppContext) {
    let _wave = WaveOn::held();
    // In the field the key is not the microphone's. The first window is let go of before the second is opened (a window opened under a window waits for itself).
    {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
        cx.update_window(handle, |_, window, cx| {
            drawn_in(window, cx, 860.0);
            let field = view.read(cx).focus.clone();
            window.focus(&field, cx);
            window.render_frame(cx);
        })
        .unwrap();
        menu_key(cx, handle);
        assert!(!voice_menu_is_open(cx, &view), "the keyboard is in the field, and the menu key is not the microphone's there");
    }
    // An agent that no conversation is held with has no menu on its microphone: the button is as it was.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("OpenCode")]);
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        tab_until(window, cx, &view, "chat-voice");
    })
    .unwrap();
    menu_key(cx, handle);
    assert!(!voice_menu_is_open(cx, &view), "no conversation can be held with this agent, so its microphone has no menu to open");
}
