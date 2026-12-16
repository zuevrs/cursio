//! The lines that the card of a long command leaves out between its first lines and its last (`chat::filed_output`): a card that is open to all of its lines has a way to read them in the row that
//! says how many they are, a press reads them from their file and puts them into that row's place in their order, and the way is gone when they are all in. The press goes through the window as a
//! person's does: the control is brought to the middle of the Thread by the wheel and pressed. A card that holds all that was printed has no such way, and a file that has gone says so.

use super::*;
use crate::chat::filed_output::file_away;
use crate::chat::{Detail, How};
use gpui_kit::{Modifiers, PlatformInput, ScrollDelta, ScrollEvent, ScrollSource, TouchPhase};

/// A call that printed `total` lines (`line 0 TAG`, `line 1 TAG` and so on), as a Thread is told of it: how it ended, the part that fits one event, and the file that holds them all. The person's
/// words are the item 0 of the Thread, the call is the item 1. The name of the file comes with the events.
fn long_run(total: usize, tag: &str) -> (Vec<Event>, String) {
    let lines: Vec<Detail> = (0..total).map(|at| Detail::Output(format!("line {at} {tag}"))).collect();
    let (name, held) = file_away(&lines).expect("it is filed");
    let mut told: Vec<Detail> = lines[..60.min(total)].to_vec();
    if total > 240 {
        told.push(Detail::Left(total - 240));
        told.extend_from_slice(&lines[total - 180..]);
    } else {
        told = lines.clone();
    }
    let said = vec![
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "run".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "run".into(), title: "cargo test".into(), ok: true, details: told.clone(), stopped: false },
        Event::Output { id: "run".into(), lines: told },
        Event::Filed { id: "run".into(), name: name.clone(), lines: held },
        Event::Said { text: "That is the run.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ];
    (said, name)
}

/// The rows that the card of the call (the item 1) is set from.
fn whole_of_call(terminal: &Entity<Terminal>, cx: &App) -> Vec<Detail> {
    let log = terminal.read(cx).chat().expect("a conversation");
    let Some(Item::Tool(tool)) = log.items.get(1) else { panic!("the call is the item 1: {:?}", log.items) };
    tool.whole.clone()
}

/// The call opened to all of its lines, as two presses on its row open it, and the window drawn until its move is over.
fn opened_to_all(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) {
    window.resize(gpui_kit::size(px(560.0), px(700.0)));
    window.bounds_changed(cx);
    view.update(cx, |view, cx| {
        view.toggle("tool-1", 1, cx);
        view.toggle("all-1", 1, cx);
    });
    for _ in 0..6 {
        crate::widgets::advance_clock(std::time::Duration::from_millis(200));
        window.render_frame(cx);
    }
}

/// The Thread turned by the wheel until the control `name` stands at the middle of it, as the script step `ctlinto` turns it: by what is lacking, looked at again after each frame.
fn brought_to_the_middle(window: &mut Window, cx: &mut App, name: &str) {
    for _ in 0..12 {
        let boxes = frames_of(window, cx);
        let (Some(&(_, top, _, height)), Some(&(x, y, width, tall))) = (boxes.get(name), boxes.get("chat-transcript")) else {
            panic!("{name} and the Thread are drawn: {:?}", boxes.keys().collect::<Vec<_>>())
        };
        let lacking = top + height / 2.0 - (y + tall / 2.0);
        if lacking.abs() < 20.0 {
            return;
        }
        let wheel = PlatformInput::Scroll(ScrollEvent {
            position: gpui_kit::point(px(x + width / 2.0), px(y + tall / 2.0)),
            delta: ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(-lacking))),
            modifiers: Modifiers::none(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        });
        window.dispatch_event(wheel, cx);
    }
    panic!("{name} did not come to the middle of the Thread");
}

/// The way to the lines that the card leaves out is pressed, and the window runs until what it read is in.
fn pressed_way(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        brought_to_the_middle(window, cx, "chat-tool-middle-1");
        click_on(window, cx, "chat-tool-middle-1");
    })
    .unwrap();
    // The file is read on a thread of its own: the window goes on until the read has come back.
    for _ in 0..4 {
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            crate::widgets::advance_clock(std::time::Duration::from_millis(100));
            window.render_frame(cx);
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_card_open_to_all_reads_the_lines_that_it_leaves_out_on_a_press_and_has_them_in_their_order(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (said, _name) = long_run(3000, "window");
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let shut = frames_of(window, cx);
        assert!(!shut.contains_key("chat-tool-middle-1"), "a shut row has no way to lines: {:?}", shut.keys().collect::<Vec<_>>());
        opened_to_all(window, cx, &view);
        let open = frames_of(window, cx);
        assert!(open.contains_key("chat-tool-less-1"), "the card is open to all of its lines: {:?}", open.keys().collect::<Vec<_>>());
        assert!(open.contains_key("chat-tool-middle-1"), "its row of the lines left out has the way to them: {:?}", open.keys().collect::<Vec<_>>());
        // What the card holds is the first lines and the last, with the row between: line 1001 of 3,000 is not one of its rows.
        let rows = whole_of_call(&terminal, cx);
        assert_eq!(rows.len(), 2000);
        assert!(!rows.contains(&Detail::Output("line 1000 window".into())));
    })
    .unwrap();
    pressed_way(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        let rows = whole_of_call(&terminal, cx);
        let lines: Vec<Detail> = (0..3000).map(|at| Detail::Output(format!("line {at} window"))).collect();
        assert_eq!(rows, lines, "every line of the output is a row of the card, in its order");
        assert_eq!(rows[1000], Detail::Output("line 1000 window".into()), "line 1001 of 3,000, which the card left out");
        let after = frames_of(window, cx);
        assert!(!after.contains_key("chat-tool-middle-1"), "there is nothing left to read: {:?}", after.keys().collect::<Vec<_>>());
        assert!(after.contains_key("chat-tool-less-1"), "and the card is open still");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_file_that_has_gone_leaves_the_card_as_it_was_and_the_row_says_so(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (said, name) = long_run(3000, "gone");
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| opened_to_all(window, cx, &view)).unwrap();
    let before = cx.update(|cx| whole_of_call(&terminal, cx));
    std::fs::remove_file(crate::config::data_dir().join("tool-output").join(&name)).expect("the file is there");
    pressed_way(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(whole_of_call(&terminal, cx), before, "what the card had is still all that it has");
        let after = frames_of(window, cx);
        assert!(!after.contains_key("chat-tool-middle-1"), "the way is not offered for a file that is not there: {:?}", after.keys().collect::<Vec<_>>());
        assert!(terminal.read(cx).chat().is_some_and(|log| log.filed.get("run").is_some_and(|place| place.lost())), "and the row has it down as lost");
    })
    .unwrap();
}

/// A call that printed `total` lines, all of which are rows of its card: it is opened to all of them (`shows` is the control of the card that stands then: a card of a few lines has no
/// "less" to go back with), and there is no row of lines left out and no way to read any.
fn card_that_holds_all(cx: &mut TestAppContext, total: usize, tag: &str, shows: &str) {
    let _clock = crate::widgets::step_clock_in_test();
    let (said, _name) = long_run(total, tag);
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        opened_to_all(window, cx, &view);
        let open = frames_of(window, cx);
        assert!(open.contains_key(shows), "the card is open to all {total} lines: {:?}", open.keys().collect::<Vec<_>>());
        assert!(!open.contains_key("chat-tool-middle-1"), "they are all rows, and none is left out");
        assert!(terminal.read(cx).chat().is_some_and(|log| log.filed.is_empty()), "no way to a file is kept for it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_ordinary_output_of_thirty_lines_has_no_way_to_more_lines(cx: &mut TestAppContext) {
    card_that_holds_all(cx, 30, "ordinary", "chat-tool-out-1");
}

#[gpui_kit::test]
fn an_output_that_fills_the_card_exactly_has_no_way_to_more_lines(cx: &mut TestAppContext) {
    card_that_holds_all(cx, 1500, "fits", "chat-tool-less-1");
}
