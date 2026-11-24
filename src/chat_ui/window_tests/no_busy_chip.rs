//! The load of the Mac says nothing over the field (his A1085f, 2026-11-24: the chip `Mac is busy` "brings no use"). While the Mac was overloaded (`pressure::busy`) the last chip of the strip
//! over the field of EVERY Thread was an amber `Mac is busy` with a card of its own; the Mac is overloaded all day when many agents run on it, so the chip stood in every Thread and told a
//! person nothing that he could act on. It is out of the strip and its card is out of the window: the strip is what the Thread knows (its plan, its helpers, its queue, its files, what the
//! agent left running), and a Thread with nothing to say has no strip. The verdict is told by hand as it always was (`pressure::say`): no sampler runs here and no program does either.

use super::*;
use crate::chat::How;
use crate::chat_ui::ChipBack;
use crate::running::{Left, StopState};

/// A program that was left running, as the engine tells it.
fn left(pid: i32, name: &str) -> Left {
    Left { pid, name: name.into(), folder: Some("/w".into()), since: 1_700_000_000, tail: Vec::new(), stop: StopState::Running }
}

/// A turn that started two programs and ended, with the two still there.
fn a_turn_that_left_two_running() -> Vec<Event> {
    vec![
        Event::User { text: "start the servers".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Both are running.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
        Event::Running { items: vec![left(4101, "npm run dev"), left(4102, "tail -f")] },
    ]
}

/// A turn that ended and left nothing running: a Thread with nothing to say over its field.
fn a_quiet_turn() -> Vec<Event> {
    vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Hello.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// What the strip over the field draws, by name: its row, its chips, the first chip's dot and words, and the card that one of the chips has open. The line at the foot of the field
/// (`chat-foot-line`, the model and the settings) is the field's and not the strip's, and `chat-footer-N` is the foot of a row of the list.
fn strip(boxes: &Boxes) -> Vec<String> {
    names_with(boxes, "chat-foot-").into_iter().filter(|name| name != "chat-foot-line").collect()
}

#[gpui_kit::test]
fn a_thread_with_nothing_to_say_has_no_strip_while_the_mac_is_overloaded(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_quiet_turn());
    handle
        .update(cx, |_, window, cx| {
            crate::pressure::say(cx, true);
            assert!(crate::pressure::busy(cx), "the Mac is told overloaded, as the chip's own test told it");
            for width in [340.0, 410.0, 700.0, 1100.0] {
                let boxes = drawn_at(window, cx, width);
                assert!(boxes.contains_key("chat-field"), "at {width}: the field is drawn, so a strip could stand on it: {:?}", names_with(&boxes, "chat-"));
                assert!(strip(&boxes).is_empty(), "at {width}: nothing stands over the field, no row, no chip and no waiting dot: {:?}", strip(&boxes));
                assert!(!boxes.keys().any(|name| name.starts_with("chat-busy-")), "at {width}: no card of the Mac's word either: {:?}", names_with(&boxes, "chat-busy-"));
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_thread_that_has_running_2_shows_that_chip_alone_whether_the_mac_is_overloaded_or_not(cx: &mut TestAppContext) {
    // The chip of what the agent left running is drawn only where the tray (`tray.rs`) does not stand, and in a window the tray stands: the test puts the chip back, as the tests of its card do.
    let _chip = ChipBack::put();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left_two_running());
    handle
        .update(cx, |_, window, cx| {
            for width in [340.0, 700.0, 1100.0] {
                crate::pressure::say(cx, false);
                let calm = drawn_at(window, cx, width);
                crate::pressure::say(cx, true);
                let busy = drawn_at(window, cx, width);
                assert_eq!(names_with(&busy, "chat-foot-chip-"), ["chat-foot-chip-running"], "at {width}: `Running 2` is the one chip of the strip: {:?}", strip(&busy));
                assert_eq!(strip(&busy), strip(&calm), "at {width}: the strip is the same whether the Mac is overloaded or not");
                assert!(
                    busy.contains_key("chat-foot-first-words") && !busy.contains_key("chat-foot-first-mark"),
                    "at {width}: the words of that chip are the first thing of the strip and no dot stands before them: {:?}",
                    strip(&busy)
                );
                assert!(!busy.keys().any(|name| name.starts_with("chat-busy-")), "at {width}: nothing of the Mac's word is drawn: {:?}", names_with(&busy, "chat-busy-"));
            }
            // Its card is the card of what runs, a Stop for each program, and it says nothing of the Mac.
            let open = super::foot_height::drawn_with_card(window, cx, &view, "chat-foot-chip-running", 700.0);
            assert!(open.contains_key("chat-running-stop-4101") && open.contains_key("chat-running-stop-4102"), "a Stop for each program: {:?}", names_with(&open, "chat-running-"));
            assert!(!open.keys().any(|name| name.starts_with("chat-busy-")), "the card says nothing of the Mac: {:?}", names_with(&open, "chat-busy-"));
            forget_told();
            click_named(window, cx, "chat-running-stop-4102");
            let told = said_so();
            assert!(matches!(told.as_slice(), [chat::Input::StopRun { pid: 4102 }]), "the Stop tells the program that was pressed, and no signal named: {told:?}");
            forget_told();
        })
        .unwrap();
}
