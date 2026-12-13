//! The agent's own helpers in the list of what was left running (b2648, way A step 2 of the one list): under the programs that a command left, ONE quiet line, `The agent's own · N`, shut at
//! rest. A press on it opens a row for each worker, with how long it has been there and no Stop anywhere, and a second press shuts it. It is only a line of the tray: a
//! Thread whose agent left nothing has no tray and no room for the line, however many helpers it keeps. No agent and no program runs here: the window is told by hand what the
//! engine would tell it (`Event::Running`, `Event::OwnRunning`).

use super::foot_height::drawn_with_card;
use super::*;
use crate::chat::How;
use crate::running::{Left, StopState};

/// The chip that opens the list of what the agent left running: the agent's own line is the last line of that list.
const CHIP: &str = "chat-foot-chip-running";

fn left(pid: i32, since: u64, name: &str) -> Left {
    Left { pid, name: name.into(), folder: None, since, tail: Vec::new(), stop: StopState::Running }
}

/// `n` programs that a command left, oldest first: numbers 4101 and on, each its own second.
fn programs(n: i32) -> Vec<Left> {
    (1..=n).map(|at| left(4100 + at, 1_700_000_000 + at as u64, &format!("sleep {}", 600 + at))).collect()
}

/// `n` helpers of the agent's own, oldest first: numbers 5101 and on, each began long before the programs.
fn helpers(n: i32) -> Vec<Left> {
    const NAMES: [&str; 4] = ["node_repl", "context7-mcp", "hindsight", "rust-analyzer"];
    (1..=n).map(|at| left(5100 + at, 1_699_990_000 + at as u64, NAMES[(at as usize - 1) % NAMES.len()])).collect()
}

/// A turn that left `items` running, with the agent's `own` there too.
fn a_turn_that_left(items: Vec<Left>, own: Vec<Left>) -> Vec<Event> {
    vec![
        Event::User { text: "start them".into(), queued: false, files: Vec::new() },
        Event::Said { text: "They are running.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
        Event::Running { items },
        Event::OwnRunning { items: own },
    ]
}

/// Whether the box `inner` lies inside `outer`, to a point.
fn inside(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.0 >= outer.0 - 1.0 && inner.1 >= outer.1 - 1.0 && inner.0 + inner.2 <= outer.0 + outer.2 + 1.0 && inner.1 + inner.3 <= outer.1 + outer.3 + 1.0
}

/// A key, and the frame that follows it.
fn press(window: &mut Window, cx: &mut App, keys: &str) {
    window.press(keys, cx);
    window.render_frame(cx);
}

/// Where the keyboard is: the name of the stop that has it, `field` for the field to write in, or `nowhere`.
fn at(window: &Window, view: &Entity<ChatView>, cx: &App) -> String {
    if let Some(name) = crate::controls::stop_here(window) {
        return name;
    }
    if view.read(cx).focus.is_focused(window) { "field".to_string() } else { "nowhere".to_string() }
}

#[gpui_kit::test]
fn helpers_and_nothing_that_a_command_left_are_no_tray_and_no_room_for_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_turn_that_left(Vec::new(), helpers(3)));
    handle
        .update(cx, |_, window, cx| {
            for width in [300.0, 420.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                assert!(!boxes.keys().any(|name| name.starts_with("chat-tray") || name == CHIP), "at {width}: a Thread that left nothing says nothing of its agent's machinery: {:?}", names_with(&boxes, "chat-"));
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_agents_own_are_one_shut_line_under_what_a_command_left_and_the_line_has_no_stop(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left(programs(2), helpers(3)));
    handle
        .update(cx, |_, window, cx| {
            let _ = drawn_with_card(window, cx, &view, CHIP, 700.0);
            for width in [300.0, 420.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                let get = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn at {width}: {:?}", names_with(&boxes, "chat-tray")));
                let (tray, last, line, field) = (get("chat-tray"), get("chat-tray-row-1"), get("chat-tray-own-line"), get("chat-field"));
                assert!(inside(line, tray) && line.1 >= last.1 + last.3 - 0.5, "at {width}: one line, under the last program and in the tray: {line:?} {last:?} {tray:?}");
                assert!(line.1 + line.3 <= field.1 + 0.5, "at {width}: and over the field: {line:?} {field:?}");
                assert!(names_with(&boxes, "chat-tray-own-row-").is_empty(), "at {width}: shut, it draws no row of a helper: {:?}", names_with(&boxes, "chat-tray-own"));
                assert!(!boxes.keys().any(|name| name.starts_with("chat-tray-own") && name.contains("stop")), "at {width}: no Stop on the agent's own: {:?}", names_with(&boxes, "chat-tray-own"));
                assert!(boxes.contains_key("chat-tray-stop-0") && boxes.contains_key("chat-tray-stop-1"), "at {width}: the programs that a command left keep theirs");
                assert_eq!(names_with(&boxes, "chat-tray-row-").len(), 2, "at {width}: and the helpers are no rows among them");
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_press_on_the_line_opens_a_row_for_each_helper_with_how_long_and_no_stop_and_a_second_press_shuts_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left(programs(1), helpers(3)));
    handle
        .update(cx, |_, window, cx| {
            let shut = drawn_with_card(window, cx, &view, CHIP, 700.0);
            click_named(window, cx, "chat-tray-own-line");
            for width in [300.0, 420.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                let get = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn at {width}: {:?}", names_with(&boxes, "chat-tray")));
                let (tray, line) = (get("chat-tray"), get("chat-tray-own-line"));
                assert_eq!(names_with(&boxes, "chat-tray-own-row-").len(), 3, "at {width}: a row for each worker: {:?}", names_with(&boxes, "chat-tray-own"));
                let mut above = line;
                for n in 0..3 {
                    let (row, label, time) = (get(&format!("chat-tray-own-row-{n}")), get(&format!("chat-tray-own-label-{n}")), get(&format!("chat-tray-own-time-{n}")));
                    assert!(row.1 >= above.1 + above.3 - 0.5 && inside(row, tray), "at {width}: row {n} is under the one before it, in the tray: {row:?} {above:?}");
                    assert!(inside(label, row) && inside(time, row) && label.0 + label.2 <= time.0 + 0.5, "at {width}: its name, then how long: {label:?} {time:?} {row:?}");
                    assert!(row.3 >= 24.0 - 0.5, "at {width}: as tall as a pill: {row:?}");
                    above = row;
                }
                assert!(!boxes.keys().any(|name| name.starts_with("chat-tray-own") && name.contains("stop")), "at {width}: open, it still has no Stop: {:?}", names_with(&boxes, "chat-tray-own"));
                assert!(tray.3 > shut["chat-tray"].3 + 3.0 * 24.0 - 1.0, "at {width}: the tray is three rows taller: {tray:?}");
            }
            click_named(window, cx, "chat-tray-own-line");
            let again = drawn_at(window, cx, 700.0);
            assert!(names_with(&again, "chat-tray-own-row-").is_empty(), "a second press shuts it: {:?}", names_with(&again, "chat-tray-own"));
            assert!((again["chat-tray"].3 - shut["chat-tray"].3).abs() <= 0.5, "and the tray is as it was: {:?} {:?}", again["chat-tray"], shut["chat-tray"]);
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_keyboard_reaches_the_line_after_the_stops_and_enter_opens_it_and_keeps_the_keyboard_there(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left(programs(2), helpers(2)));
    handle
        .update(cx, |_, window, cx| {
            let _ = drawn_with_card(window, cx, &view, CHIP, 700.0);
            let focus = view.read(cx).focus.clone();
            window.focus(&focus, cx);
            window.render_frame(cx);
            let mut reached: Vec<String> = Vec::new();
            for _ in 0..40 {
                press(window, cx, "tab");
                let here = at(window, &view, cx);
                if here.starts_with("chat-tray-") && !reached.contains(&here) {
                    reached.push(here);
                }
                if reached.len() == 3 {
                    break;
                }
            }
            assert_eq!(reached, ["chat-tray-stop-btn-0", "chat-tray-stop-btn-1", "chat-tray-own-btn-0"], "Tab goes along the programs and ends at the line of the agent's own");
            press(window, cx, "enter");
            let boxes = drawn_at(window, cx, 700.0);
            assert_eq!(names_with(&boxes, "chat-tray-own-row-").len(), 2, "Enter on the line opens it: {:?}", names_with(&boxes, "chat-tray-own"));
            assert_eq!(at(window, &view, cx), "chat-tray-own-btn-0", "and the keyboard stays on the line, which is still there");
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_line_goes_with_the_helpers_and_comes_back_shut_and_it_is_no_part_of_a_tray_that_may_not_stand(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_turn_that_left(programs(1), helpers(2)));
    handle
        .update(cx, |_, window, cx| {
            let _ = drawn_with_card(window, cx, &view, CHIP, 700.0);
            click_named(window, cx, "chat-tray-own-line");
            assert_eq!(names_with(&drawn_at(window, cx, 700.0), "chat-tray-own-row-").len(), 2);
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::OwnRunning { items: Vec::new() }], cx);
                cx.notify();
            });
            let none = drawn_at(window, cx, 700.0);
            assert!(!none.keys().any(|name| name.starts_with("chat-tray-own")), "no helpers, no line: {:?}", names_with(&none, "chat-tray-own"));
            assert!(none.contains_key("chat-tray-row-0"), "and the program that a command left is where it was");
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::OwnRunning { items: helpers(2) }], cx);
                cx.notify();
            });
            let back = drawn_at(window, cx, 700.0);
            assert!(back.contains_key("chat-tray-own-line") && names_with(&back, "chat-tray-own-row-").is_empty(), "the helpers come back as a shut line: {:?}", names_with(&back, "chat-tray-own"));
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::Over], cx);
                cx.notify();
            });
            let over = drawn_at(window, cx, 700.0);
            assert!(!over.keys().any(|name| name.starts_with("chat-tray") || name == CHIP), "a Thread whose program ended has no list, and so no line in it: {:?}", names_with(&over, "chat-"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn two_hundred_helpers_and_a_name_of_ten_thousand_letters_stay_inside_their_rows_and_the_rest_are_one_line(cx: &mut TestAppContext) {
    let mut own = helpers(200);
    own[0].name = "x".repeat(10_000);
    own[1].name = "line one\nline two\r\n\u{202e}tab\tstop".into();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left(programs(1), own));
    handle
        .update(cx, |_, window, cx| {
            let _ = drawn_with_card(window, cx, &view, CHIP, 700.0);
            click_named(window, cx, "chat-tray-own-line");
            for width in [300.0, 420.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                let tray = boxes["chat-tray"];
                assert!(tray.0 >= -0.5 && tray.0 + tray.2 <= width + 0.5, "at {width}: the tray is inside the pane: {tray:?}");
                assert_eq!(names_with(&boxes, "chat-tray-own-row-").len(), 5, "at {width}: five rows of two hundred");
                for n in 0..5 {
                    let (row, label, time) = (boxes[&format!("chat-tray-own-row-{n}")], boxes[&format!("chat-tray-own-label-{n}")], boxes[&format!("chat-tray-own-time-{n}")]);
                    assert!(inside(row, tray) && inside(label, row) && inside(time, row), "at {width}: row {n} holds its parts: {row:?} {label:?} {time:?}");
                    assert!(label.0 + label.2 <= time.0 + 0.5, "at {width}: a long name is cut and never pushes the time out: {label:?} {time:?}");
                    assert!((row.3 - boxes["chat-tray-own-row-0"].3).abs() <= 0.5, "at {width}: a name of any length is ONE line, as tall as the first: {row:?}");
                }
                let (more, last) = (boxes["chat-tray-own-more"], boxes["chat-tray-own-row-4"]);
                assert!(more.1 >= last.1 + last.3 - 0.5 && inside(more, tray), "at {width}: `and 195 more` is the line after the last row: {more:?} {last:?}");
            }
        })
        .unwrap();
}
