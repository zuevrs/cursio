//! `Stop and send again` in a window: a stream that has told nothing for three minutes, with no call open and nothing changed, has the press beside its Stop; the press says Stop to the agent once and, when
//! the stop is over, says the same message once more, and only once. Where a call is open or the turn changed files the button is not there. The line as data is `tests/stall_offer.rs`. No agent runs: the Thread is
//! told by hand, and the time is the window's motion clock.

use super::*;
use crate::chat::{Event, How};
use std::collections::BTreeMap;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

const SAID: &str = "fix the build";

/// A message that has just been sent to an agent that has said nothing.
fn at_send() -> Vec<Event> {
    vec![Event::User { text: SAID.into(), queued: false, files: vec!["/w/notes.md".into()] }, Event::Started, Event::Working { doing: None, secs: 0 }]
}

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        }
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// What the window is told, and one frame drawn after it.
fn hear(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        // MENDED to the way the Thread is told: the session's reader notifies the Thread after each batch of lines and `hears` does not, and the view lets go of the press and says its
        // words again when it is notified (`send_again_follows`), so the helper notifies as the reader does.
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&told, cx);
            cx.notify();
        });
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// The agent says nothing for `secs` seconds, with its heartbeat, and the window draws the last of them.
fn silent_for(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, secs: u64) -> Boxes {
    crate::widgets::advance_clock(Duration::from_secs(secs));
    hear(cx, handle, terminal, view, vec![Event::Beat, Event::Working { doing: None, secs }])
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> Vec<chat::Input> {
    cx.update_window(handle, |_, window, cx| {
        click_on(window, cx, name);
        window.render_frame(cx);
        said_so()
    })
    .expect("the window is open")
}

fn say_again() -> chat::Input {
    chat::Input::Say { text: SAID.into(), files: vec!["/w/notes.md".into()] }
}

#[gpui_kit::test]
fn the_press_on_a_stalled_stream_stops_the_turn_and_says_the_same_message_once_and_only_once(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // MENDED to the new fact: the words are kept to be said again only where the stop was sent (`stop_and_send_again`), and a Thread that no session server reaches sends none.
    let _link = crate::terminal::pretend_link_up();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view);
    crate::widgets::advance_clock(Duration::from_millis(300));
    drawn(cx, handle, &view);
    let early = silent_for(cx, handle, &terminal, &view, 170);
    assert!(!early.contains_key("chat-live-send-again"), "no offer before the three minutes");
    let stalled = silent_for(cx, handle, &terminal, &view, 11);
    assert!(stalled.contains_key("chat-live-send-again"), "three minutes of silence from the agent's own stream: the press stands beside the Stop");
    assert!(stalled.contains_key("chat-live-stop") && !stalled.contains_key("chat-live-why"), "the Stop is there, and nothing says why not");
    // Nothing was stopped and nothing was said by itself while the offer stood: only the press does.
    assert!(!said_so().iter().any(|told| matches!(told, chat::Input::Cancel | chat::Input::Say { .. })), "{:?}", said_so());
    forget_told();
    let said = press(cx, handle, "chat-live-send-again");
    assert_eq!(said, vec![chat::Input::Cancel], "the press stops the turn, as the Stop does, and says nothing more until the stop is over");
    // A second press, while the stop is on its way, is the first one again.
    cx.update(|cx| view.update(cx, |view, cx| view.stop_and_send_again(cx)));
    assert_eq!(said_so(), vec![chat::Input::Cancel], "one stop, one press");
    // The stop is heard: the turn ends as a stopped turn ends, and the message is said once more, the same words and the same files.
    hear(cx, handle, &terminal, &view, vec![Event::Done { how: How::Stopped, words: "cancelled".into(), secs: 190 }]);
    assert_eq!(said_so(), vec![chat::Input::Cancel, say_again()], "the same message, once");
    // Nothing more goes by itself, whatever the Thread tells next.
    hear(cx, handle, &terminal, &view, vec![Event::Beat]);
    hear(cx, handle, &terminal, &view, vec![Event::Started, Event::Working { doing: None, secs: 0 }, Event::Done { how: How::Fine, words: String::new(), secs: 4 }]);
    assert_eq!(said_so(), vec![chat::Input::Cancel, say_again()], "once and only once");
}

#[gpui_kit::test]
fn a_turn_that_ends_well_on_its_own_after_the_press_is_not_said_again(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // Reached, as the press that keeps its words needs (the one test above): else nothing would be kept and nothing could be said again.
    let _link = crate::terminal::pretend_link_up();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view);
    crate::widgets::advance_clock(Duration::from_millis(300));
    drawn(cx, handle, &view);
    silent_for(cx, handle, &terminal, &view, 181);
    forget_told();
    assert_eq!(press(cx, handle, "chat-live-send-again"), vec![chat::Input::Cancel]);
    // The agent answered before it heard the stop: the turn is over and it is not the one that was stopped.
    hear(cx, handle, &terminal, &view, vec![Event::Said { text: "done".into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 185 }]);
    assert_eq!(said_so(), vec![chat::Input::Cancel], "a turn that ended well is not said again");
}

#[gpui_kit::test]
fn where_the_turn_changed_files_or_a_call_is_open_there_is_no_button_and_the_line_says_why(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let edited = vec![
        Event::ToolBegan { id: "e".into(), title: "src/main.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "e".into(), title: "src/main.rs".into(), ok: true, details: Vec::new(), stopped: false },
    ];
    let open = vec![Event::ToolBegan { id: "b".into(), title: "cargo build --release".into(), kind: "execute".into(), parent: None, agent: None, args: None }];
    // The name of the box that says why is made of the words of the reason (`chat-live-why-says-...`), so it follows them: mended to the new fact, a tool that is still running is not said as a call.
    for (what, told, why) in [("an edit", edited, "chat-live-why-says-this-turn-has-changed-files"), ("a tool that is still running", open, "chat-live-why-says-a-tool-is-still-running")] {
        let (_guard, handle, terminal, view) = chat_window(cx, true, [at_send(), told].concat());
        drawn(cx, handle, &view);
        crate::widgets::advance_clock(Duration::from_millis(300));
        drawn(cx, handle, &view);
        let boxes = silent_for(cx, handle, &terminal, &view, 600);
        assert!(!boxes.contains_key("chat-live-send-again"), "{what}: no button");
        assert!(boxes.contains_key("chat-live-stop"), "{what}: the Stop is there");
        assert!(boxes.contains_key(why), "{what}: the line says why: {:?}", boxes.keys().filter(|name| name.starts_with("chat-live")).collect::<Vec<_>>());
    }
}
