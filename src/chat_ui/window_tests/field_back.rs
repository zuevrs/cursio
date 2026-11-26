//! The key back from the field of a Thread (`ChatFieldBack`, Option-Shift-Tab, the row `chat-field-back` of the table): the keyboard goes to the stop before the field, as Shift-Tab took it for every agent before it
//! became the key of the agent's mode. The action is sent as the keymap sends it (`page_keys.rs` says why a window test sends the action and not the keys), and the row is pinned here as the page keys' rows are:
//! its chord, its place, and the two chords that it must not take.

use super::*;
use crate::actions::ChatFieldBack;
use crate::keymap::table::ROWS;

/// `count` turns of two answers each, as the window hears them: a message of the person, the answers and the end of the turn (the strip of his messages stands over a Thread that is longer than a screen).
fn turns(count: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..count {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        for a in 0..2 {
            let answer: Vec<String> = (0..4).map(|line| format!("Answer {n}.{a}, paragraph {line}: what was found in the files, in a few words.")).collect();
            said.push(Event::Said { text: answer.join("\n\n"), fresh: true });
        }
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// The window drawn until what the strip measures has settled (it asks for another frame when it has measured).
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

/// The name of the stop of the Tab key that has the keyboard, or none where the field to write in has it.
fn stop_of(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<String> {
    cx.update_window(handle, |_, window, _| crate::controls::stop_here(window)).unwrap()
}

#[gpui_kit::test]
fn the_key_back_from_the_field_goes_to_the_stop_that_shift_tab_reached_before_it_stepped_the_mode(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(12));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(1280.0), px(700.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(cx, handle);
    let to_the_field = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            let field = view.read(cx).focus.clone();
            window.focus(&field, cx);
        })
        .unwrap();
        settle(cx, handle);
    };
    to_the_field(cx);
    assert_eq!(stop_of(cx, handle), None, "the keyboard is in the field before the key");
    // Shift-Tab of this window has no mode to step (the keymap of the app is not loaded in it): it is the window's own key, which goes back to the stop before the field, the strip of the person's messages.
    cx.update_window(handle, |_, window, cx| {
        window.press("shift-tab", cx);
        window.render_frame(cx);
    })
    .unwrap();
    let by_shift_tab = stop_of(cx, handle);
    assert_eq!(by_shift_tab.as_deref(), Some("history-rail"), "Shift-Tab goes back from the field to the strip of the person's messages");
    to_the_field(cx);
    dispatch_action(cx, handle, Box::new(ChatFieldBack));
    settle(cx, handle);
    assert_eq!(stop_of(cx, handle), by_shift_tab, "the key back from the field goes to the same stop, whichever the agent is and whatever it lists");
}

#[test]
fn the_key_back_from_the_field_is_option_shift_tab_in_the_thread_and_takes_neither_chord_that_was_taken() {
    let row = ROWS.iter().find(|row| row.id == "chat-field-back").expect("the row of the key back from the field");
    let places: Vec<(&str, Vec<&str>)> = row.binds.iter().map(|bind| (bind.context, bind.chords.to_vec())).collect();
    assert_eq!(places, vec![("Chat", vec!["alt-shift-tab"])], "Option-Shift-Tab, where the keyboard is in the Thread");
    for other in ROWS.iter().filter(|other| other.id != "chat-field-back") {
        assert!(other.binds.iter().all(|bind| !bind.chords.contains(&"alt-shift-tab")), "{} has Option-Shift-Tab too", other.id);
    }
    let recent = ROWS.iter().find(|row| row.id == "least-recent-agents").expect("the list of the least recent agents");
    assert!(
        recent.binds.iter().any(|bind| bind.chords.contains(&"ctrl-shift-tab")),
        "Control-Shift-Tab is the list of the least recent agents and stays: the key back from the field is not it"
    );
}
