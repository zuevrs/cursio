//! A command that has run in the foreground for a while has a quiet `Stop command` on its own row (`b2047`, R33 of the study `research105a_thread_work_rows_vs_all`, sketch 13): how
//! long it has run and the press that ends THAT command while the turn goes on. The press is the same key as the stop of the card of a left program (`Input::StopRun`: the engine
//! ends the command and the processes under it, the agent is not cancelled and is told by its own tool's result), it is there only where the engine named a process of the
//! window's own that this call is (`Event::Foreground`), only after five seconds at work, and a command it cannot name has none.

use super::*;
use crate::running::{Foreground, StopState};
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

/// A turn whose agent is running `cargo build --release`, and the engine's word of which process of the window's that is where `named` has it.
fn a_build(named: Option<(&str, StopState)>) -> Vec<Event> {
    let mut said = vec![
        Event::User { text: "build it".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "b1".into(), title: "cargo build --release".into(), kind: "execute".into(), parent: None, agent: None, args: None },
    ];
    said.extend(named.map(|(call, stop)| Event::Foreground { items: vec![Foreground { call: call.into(), pid: 300, stop }] }));
    said
}

/// Where a call sits among the items of the Thread.
fn place_of(terminal: &Entity<Terminal>, cx: &App, id: &str) -> usize {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items.iter().position(|item| matches!(item, Item::Tool(tool) if tool.id == id)).unwrap_or_else(|| panic!("{id} is an item of the Thread"))
}

/// Whether the box `inner` lies inside `outer`, to a point.
fn inside(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.0 >= outer.0 - 1.0 && inner.1 >= outer.1 - 1.0 && inner.0 + inner.2 <= outer.0 + outer.2 + 1.0 && inner.1 + inner.3 <= outer.1 + outer.3 + 1.0
}

/// The call `id` at `ix` has been at work for `secs`, as the window saw it.
fn been_at_work(view: &Entity<ChatView>, cx: &mut App, ix: usize, id: &str, secs: u64) {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    id.to_string().hash(&mut hasher);
    view.update(cx, |view, cx| {
        view.took.insert(ix, rows::Took::begun(hasher.finish(), Instant::now() - Duration::from_secs(secs), false));
        cx.notify();
    });
}

#[gpui_kit::test]
fn a_command_that_has_run_for_six_seconds_has_how_long_and_a_quiet_stop_command_at_the_end_of_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_build(Some(("b1", StopState::Running))));
    handle
        .update(cx, |_, window, cx| {
            let ix = place_of(&terminal, cx, "b1");
            been_at_work(&view, cx, ix, "b1", 6);
            for width in [300.0, 420.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                let get = |name: String| *boxes.get(&name).unwrap_or_else(|| panic!("{name} is drawn at {width}: {:?}", names_with(&boxes, "chat-")));
                let (row, object, time, stop) = (get(format!("chat-tool-{ix}")), get(format!("chat-line-object-{ix}")), get(format!("chat-command-time-{ix}")), get(format!("chat-stop-command-{ix}")));
                assert!(row.3 <= 30.0, "at {width}: still ONE line, no new row: {row:?}");
                assert!(inside(time, row) && inside(stop, row), "at {width}: both are in the row of the command: {time:?} {stop:?} {row:?}");
                assert!(object.0 + object.2 <= time.0 + 0.5, "at {width}: the command's words end where its time begins, they are cut and never pushed: {object:?} {time:?}");
                assert!(time.0 + time.2 <= stop.0 + 0.5, "at {width}: how long, then the press: {time:?} {stop:?}");
                assert!(stop.0 + stop.2 >= row.0 + row.2 - 40.0, "at {width}: the press is the last thing of the row, at its far end: {stop:?} {row:?}");
            }
        })
        .unwrap();
}

// One window to a test: a window test holds the lock of the process for as long as its guard lives, and a second `chat_window` under the first one's guard waits for it for good.
#[gpui_kit::test]
fn under_five_seconds_a_command_has_no_button_and_no_time_though_the_engine_names_it(cx: &mut TestAppContext) {
    // The engine names it, the row is too young for a press.
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_build(Some(("b1", StopState::Running))));
    handle
        .update(cx, |_, window, cx| {
            let ix = place_of(&terminal, cx, "b1");
            been_at_work(&view, cx, ix, "b1", 3);
            let boxes = drawn_at(window, cx, 700.0);
            assert!(boxes.contains_key(&format!("chat-tool-{ix}")), "the row is drawn");
            assert!(names_with(&boxes, "chat-stop-command").is_empty() && names_with(&boxes, "chat-command-time").is_empty(), "three seconds: {:?}", names_with(&boxes, "chat-"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_command_that_nobody_can_name_has_no_button_however_long_it_runs(cx: &mut TestAppContext) {
    // No word of a process (an agent whose call has no process the window can see): twelve seconds are not enough.
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_build(None));
    handle
        .update(cx, |_, window, cx| {
            let ix = place_of(&terminal, cx, "b1");
            been_at_work(&view, cx, ix, "b1", 12);
            let boxes = drawn_at(window, cx, 700.0);
            assert!(names_with(&boxes, "chat-stop-command").is_empty() && names_with(&boxes, "chat-command-time").is_empty(), "nothing names a process: {:?}", names_with(&boxes, "chat-"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_process_that_the_engine_named_for_another_call_gives_this_one_no_button(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_build(Some(("somebody-else", StopState::Running))));
    handle
        .update(cx, |_, window, cx| {
            let ix = place_of(&terminal, cx, "b1");
            been_at_work(&view, cx, ix, "b1", 12);
            let boxes = drawn_at(window, cx, 700.0);
            assert!(names_with(&boxes, "chat-stop-command").is_empty(), "a process that is another call's is not this one's: {:?}", names_with(&boxes, "chat-"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_command_that_ended_has_no_button_and_of_two_commands_only_the_one_that_was_named_has_it(cx: &mut TestAppContext) {
    let mut events = a_build(None);
    events.push(Event::ToolBegan { id: "b2".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None });
    events.push(Event::Foreground { items: vec![Foreground { call: "b2".into(), pid: 400, stop: StopState::Running }] });
    let (_guard, handle, terminal, view) = chat_window(cx, true, events);
    handle
        .update(cx, |_, window, cx| {
            let (first, second) = (place_of(&terminal, cx, "b1"), place_of(&terminal, cx, "b2"));
            been_at_work(&view, cx, first, "b1", 9);
            been_at_work(&view, cx, second, "b2", 9);
            let boxes = drawn_at(window, cx, 700.0);
            assert!(boxes.contains_key(&format!("chat-stop-command-{second}")), "the named one has it: {:?}", names_with(&boxes, "chat-stop"));
            assert!(!boxes.contains_key(&format!("chat-stop-command-{first}")), "and the other has none");
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::ToolEnded { id: "b2".into(), title: "cargo test".into(), ok: true, details: Vec::new(), stopped: false }], cx);
                cx.notify();
            });
            let boxes = drawn_at(window, cx, 700.0);
            assert!(names_with(&boxes, "chat-stop-command").is_empty(), "a command that is over has nothing to stop, though the engine's last word still named it: {:?}", names_with(&boxes, "chat-stop"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_press_ends_that_command_with_the_key_of_the_stop_of_the_card_and_nothing_else_is_told(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_build(Some(("b1", StopState::Running))));
    handle
        .update(cx, |_, window, cx| {
            let ix = place_of(&terminal, cx, "b1");
            been_at_work(&view, cx, ix, "b1", 6);
            let _ = drawn_at(window, cx, 700.0);
            forget_told();
            click_named(window, cx, &format!("chat-stop-command-{ix}"));
            let told = said_so();
            assert!(matches!(told.as_slice(), [chat::Input::StopRun { pid: 300 }]), "the process the engine named, with no signal named and no cancel of the turn: {told:?}");
            forget_told();
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_press_that_was_drawn_for_a_command_that_is_gone_or_for_a_process_that_is_another_tells_nobody(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_build(Some(("b1", StopState::Running))));
    handle
        .update(cx, |_, _window, cx| {
            forget_told();
            view.update(cx, |view, cx| view.stop_command("b1", 300, cx));
            assert!(matches!(said_so().as_slice(), [chat::Input::StopRun { pid: 300 }]), "while the engine names it the press goes: {:?}", said_so());
            forget_told();
            // The process of that call is another one now.
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Foreground { items: vec![Foreground { call: "b1".into(), pid: 301, stop: StopState::Running }] }], cx));
            view.update(cx, |view, cx| view.stop_command("b1", 300, cx));
            assert!(said_so().is_empty(), "a number given to another process is not the one that was drawn: {:?}", said_so());
            // The call is another command's.
            view.update(cx, |view, cx| view.stop_command("b2", 301, cx));
            assert!(said_so().is_empty(), "a press for a call the engine does not name ends nothing: {:?}", said_so());
            // The engine says nothing runs in the foreground now.
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Foreground { items: Vec::new() }], cx));
            view.update(cx, |view, cx| view.stop_command("b1", 301, cx));
            assert!(said_so().is_empty(), "the command is over: nothing is told, and nobody else is stopped: {:?}", said_so());
            forget_told();
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_stop_that_was_asked_has_words_in_place_of_the_button_and_one_that_did_not_end_has_the_next_press(cx: &mut TestAppContext) {
    for (stop, has_button, has_note) in [(StopState::Asked, false, true), (StopState::Stuck, true, false), (StopState::Failed { why: "not allowed".into() }, true, false), (StopState::Running, true, false)] {
        let (_guard, handle, terminal, view) = chat_window(cx, true, a_build(Some(("b1", stop.clone()))));
        handle
            .update(cx, |_, window, cx| {
                let ix = place_of(&terminal, cx, "b1");
                been_at_work(&view, cx, ix, "b1", 8);
                for width in [300.0, 700.0] {
                    let boxes = drawn_at(window, cx, width);
                    assert_eq!(boxes.contains_key(&format!("chat-stop-command-{ix}")), has_button, "at {width}: {stop:?}: {:?}", names_with(&boxes, "chat-"));
                    assert_eq!(boxes.contains_key(&format!("chat-command-stop-note-{ix}")), has_note, "at {width}: {stop:?}: {:?}", names_with(&boxes, "chat-"));
                    assert!(boxes[&format!("chat-tool-{ix}")].3 <= 30.0, "at {width}: {stop:?}: still one line");
                }
            })
            .unwrap();
    }
}
