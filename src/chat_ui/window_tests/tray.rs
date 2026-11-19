//! The tray of what the agent left running (`b1422`, `chat_ui/tray.rs` and `tray_view.rs`): ONE quiet block above the field with a row for each program, a
//! hairline on its top, how long each has been there and a `Stop` that keeps its room at rest. It has no box and no room while nothing runs, it stands in
//! the place of the chip `Running N` of the row over the field, and a press on a Stop tells the program which one and nothing else. No agent and no program
//! runs here: the window is told by hand what the engine would tell it (`Event::Running`), and what it says back is read from `said_so`.

use super::*;
use crate::chat::How;
use crate::running::{Left, StopState};

fn left(pid: i32, since: u64, name: &str, stop: StopState) -> Left {
    Left { pid, name: name.into(), folder: None, since, tail: Vec::new(), stop }
}

/// `n` programs that were left running, oldest first: numbers 4101 and on, each its own second.
fn programs(n: i32) -> Vec<Left> {
    (1..=n).map(|at| left(4100 + at, 1_700_000_000 + at as u64, &format!("sleep {}", 600 + at), StopState::Running)).collect()
}

/// A turn that started programs and ended, with them still there.
fn a_turn_that_left(items: Vec<Left>) -> Vec<Event> {
    vec![
        Event::User { text: "start them".into(), queued: false, files: Vec::new() },
        Event::Said { text: "They are running.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
        Event::Running { items },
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

/// The names of the stops of the tray that Tab reaches, from the field, in the order it reaches them (each once, not past eighty presses).
fn stops_reached(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, most: usize) -> Vec<String> {
    let focus = view.read(cx).focus.clone();
    window.focus(&focus, cx);
    window.render_frame(cx);
    let mut reached: Vec<String> = Vec::new();
    for _ in 0..80 {
        press(window, cx, "tab");
        let here = at(window, view, cx);
        if here.starts_with("chat-tray-stop-btn-") && !reached.contains(&here) {
            reached.push(here);
        }
        if reached.len() == most {
            break;
        }
    }
    reached
}

#[gpui_kit::test]
fn a_thread_with_nothing_left_running_has_no_tray_and_no_room_for_one(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Hello.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            for width in [300.0, 420.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                assert!(!boxes.keys().any(|name| name.starts_with("chat-tray")), "at {width}: nothing runs, so there is no box: {:?}", names_with(&boxes, "chat-tray"));
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn one_program_is_one_row_over_the_field_with_its_name_its_time_and_a_stop_that_keeps_its_room(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_turn_that_left(programs(1)));
    handle
        .update(cx, |_, window, cx| {
            for width in [300.0, 420.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                let get = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn at {width}: {:?}", names_with(&boxes, "chat-tray")));
                let (tray, rule, row, label, time, stop, field) = (get("chat-tray"), get("chat-tray-rule"), get("chat-tray-row-0"), get("chat-tray-label-0"), get("chat-tray-time-0"), get("chat-tray-stop-0"), get("chat-field"));
                assert!(tray.1 + tray.3 <= field.1 + 0.5, "at {width}: the tray stands over the field: {tray:?} {field:?}");
                assert!(tray.0 >= -0.5 && tray.0 + tray.2 <= width + 0.5, "at {width}: inside the pane: {tray:?}");
                assert!((rule.1 - tray.1).abs() <= 0.5 && (rule.3 - 1.0).abs() <= 0.5 && (rule.2 - tray.2).abs() <= 0.5, "at {width}: a hairline of one point is its top edge, across it: {rule:?} {tray:?}");
                assert!(row.1 >= rule.1 + rule.3 - 0.5 && inside(row, tray), "at {width}: the row is under the hairline and in the tray: {row:?}");
                assert!(row.3 >= 24.0 - 0.5, "at {width}: a row is as tall as a pill, to be pressed without aim: {row:?}");
                for (what, part) in [("label", label), ("time", time), ("stop", stop)] {
                    assert!(inside(part, row), "at {width}: the {what} is in its row: {part:?} {row:?}");
                }
                assert!(label.0 + label.2 <= time.0 + 0.5 && time.0 + time.2 <= stop.0 + 0.5, "at {width}: the name, then how long, then the Stop, left to right: {label:?} {time:?} {stop:?}");
                // The named box of a button is its content; the button itself is the wrapper that keeps its room at rest, with the button's own eight points of padding
                // on both sides of the word, and it ends where the row's padding begins.
                let ways = get("chat-tray-ways-0");
                assert!(inside(stop, ways), "at {width}: the word is in its button: {stop:?} {ways:?}");
                assert!((ways.0 + ways.2 - (row.0 + row.2 - 12.0)).abs() <= 0.5, "at {width}: the Stop's button is at the far right, where the row's padding begins: {ways:?} {row:?}");
                assert_eq!(names_with(&boxes, "chat-tray-row-").len(), 1, "at {width}: one program, one row");
                assert!(!boxes.contains_key("chat-tray-more"), "at {width}: and nothing is left to count");
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn five_programs_are_five_rows_and_eight_are_five_and_a_line_that_counts_the_rest(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, a_turn_that_left(programs(5)));
    handle
        .update(cx, |_, window, cx| {
            for width in [300.0, 420.0, 700.0] {
                let five = drawn_at(window, cx, width);
                assert_eq!(names_with(&five, "chat-tray-row-").len(), 5, "at {width}: five fill the tray: {:?}", names_with(&five, "chat-tray-row-"));
                assert!(!five.contains_key("chat-tray-more"), "at {width}: and say nothing more");
                let rows: Vec<_> = (0..5).map(|n| five[&format!("chat-tray-row-{n}")]).collect();
                assert!(rows.windows(2).all(|pair| pair[1].1 >= pair[0].1 + pair[0].3 - 0.5), "at {width}: one under the other, the oldest first: {rows:?}");
            }
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::Running { items: programs(8) }], cx);
                cx.notify();
            });
            for width in [300.0, 420.0, 700.0] {
                let eight = drawn_at(window, cx, width);
                assert_eq!(names_with(&eight, "chat-tray-row-").len(), 5, "at {width}: eight are still five rows: {:?}", names_with(&eight, "chat-tray-row-"));
                assert!(!eight.contains_key("chat-tray-row-5"), "at {width}");
                let (more, last, tray) = (eight["chat-tray-more"], eight["chat-tray-row-4"], eight["chat-tray"]);
                assert!(more.1 >= last.1 + last.3 - 0.5 && inside(more, tray), "at {width}: `and 3 more` is the line after the last row, in the tray: {more:?} {last:?}");
                assert!(!eight.contains_key("chat-tray-stop-5") && !eight.contains_key("chat-tray-stop-more"), "at {width}: what is behind the rest has no Stop of its own");
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_tray_stands_in_the_place_of_the_chip_and_a_row_of_nothing_else_has_no_height(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_turn_that_left(programs(2)));
    handle
        .update(cx, |_, window, cx| {
            for width in [340.0, 700.0, 1100.0] {
                let boxes = drawn_at(window, cx, width);
                assert!(boxes.contains_key("chat-tray"), "at {width}: the tray stands: {:?}", names_with(&boxes, "chat-"));
                assert!(!boxes.contains_key("chat-foot-chip-running"), "at {width}: and the programs are not said a second time by the chip: {:?}", names_with(&boxes, "chat-foot"));
                assert!(!boxes.contains_key("chat-foot-row"), "at {width}: the row over the field has nothing else to say, so it is not drawn: {:?}", names_with(&boxes, "chat-foot"));
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_press_on_stop_tells_the_program_which_one_and_nothing_else_and_a_press_for_a_program_that_is_gone_tells_nobody(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_turn_that_left(programs(3)));
    handle
        .update(cx, |_, window, cx| {
            let _ = drawn_at(window, cx, 700.0);
            forget_told();
            click_named(window, cx, "chat-tray-stop-1");
            let told = said_so();
            assert!(matches!(told.as_slice(), [chat::Input::StopRun { pid: 4102 }]), "the second row's program, and no signal named: {told:?}");
            forget_told();
            click_named(window, cx, "chat-tray-stop-0");
            let told = said_so();
            assert!(matches!(told.as_slice(), [chat::Input::StopRun { pid: 4101 }]), "{told:?}");
            forget_told();
            // The program of the second row ended after the row was drawn and before the press: the press that was drawn for it is for nobody.
            let drawn_for = (4102, 1_700_000_002);
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Running { items: vec![programs(3).remove(0), programs(3).remove(2)] }], cx));
            view.update(cx, |view, cx| view.tray_stop(drawn_for, window, cx));
            assert!(said_so().is_empty(), "it ended: nothing is told, and nobody else is stopped: {:?}", said_so());
            // Its number is another program's now: the start that was drawn is not that program's.
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Running { items: vec![left(4102, 1_700_000_900, "vim notes.md", StopState::Running)] }], cx));
            view.update(cx, |view, cx| view.tray_stop(drawn_for, window, cx));
            assert!(said_so().is_empty(), "a number given to another program is not the one that was drawn: {:?}", said_so());
            // The program that is there is pressed by its own start.
            view.update(cx, |view, cx| view.tray_stop((4102, 1_700_000_900), window, cx));
            assert!(matches!(said_so().as_slice(), [chat::Input::StopRun { pid: 4102 }]), "{:?}", said_so());
            forget_told();
        })
        .unwrap();
}

#[gpui_kit::test]
fn what_a_stop_has_come_to_is_under_the_name_and_a_program_that_was_asked_has_no_button_to_press_again(cx: &mut TestAppContext) {
    let items = vec![
        left(4201, 1_700_000_001, "npm run dev", StopState::Running),
        left(4202, 1_700_000_002, "vite", StopState::Asked),
        left(4203, 1_700_000_003, "webpack --watch", StopState::Stuck),
        left(4204, 1_700_000_004, "python3 -m http.server", StopState::Failed { why: "not allowed".into() }),
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_turn_that_left(items));
    handle
        .update(cx, |_, window, cx| {
            for width in [300.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                let has = |name: &str| boxes.contains_key(name);
                assert!(has("chat-tray-stop-0") && !has("chat-tray-state-0"), "at {width}: a program nobody asked has a Stop and nothing said");
                assert!(!has("chat-tray-stop-1") && has("chat-tray-state-1"), "at {width}: one that was asked has no button to press again, and says it was asked");
                assert!(has("chat-tray-stop-2") && has("chat-tray-state-2"), "at {width}: one that is still there after the wait says so, and its button is the one that ends it");
                assert!(has("chat-tray-stop-3") && has("chat-tray-state-3"), "at {width}: one that could not be stopped says why, and may be tried again");
                for n in [1, 2, 3] {
                    let (name, state, row) = (boxes[&format!("chat-tray-label-{n}")], boxes[&format!("chat-tray-state-{n}")], boxes[&format!("chat-tray-row-{n}")]);
                    assert!(state.1 >= name.1 + name.3 - 0.5 && inside(state, row), "at {width}: the words are under the name, in the row: {state:?} {name:?} {row:?}");
                }
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_tray_follows_the_programs_and_not_the_turn_and_the_last_program_ending_gives_its_room_back(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, a_turn_that_left(programs(2)));
    handle
        .update(cx, |_, window, cx| {
            let with_two = drawn_at(window, cx, 700.0);
            // Another turn begins and ends: the programs are still there, so is the tray.
            terminal.update(cx, |terminal, cx| {
                terminal.hears(
                    &[
                        Event::User { text: "and the tests?".into(), queued: false, files: Vec::new() },
                        Event::Started,
                        Event::Working { doing: None, secs: 1 },
                        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
                    ],
                    cx,
                );
                cx.notify();
            });
            let again = drawn_at(window, cx, 700.0);
            assert_eq!(names_with(&again, "chat-tray-row-").len(), 2, "a new turn does not end what runs: {:?}", names_with(&again, "chat-tray"));
            // One of them ends: its row goes, the other moves up.
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::Running { items: programs(2)[1..].to_vec() }], cx);
                cx.notify();
            });
            let one = drawn_at(window, cx, 700.0);
            assert_eq!(names_with(&one, "chat-tray-row-").len(), 1, "{:?}", names_with(&one, "chat-tray"));
            assert!(one["chat-tray"].3 < again["chat-tray"].3, "the tray is shorter by a row: {:?} {:?}", one["chat-tray"], again["chat-tray"]);
            // The last one ends: no box at all, and the list has the height it had before the tray came (the field is at the bottom and does not move).
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::Running { items: Vec::new() }], cx);
                cx.notify();
            });
            let none = drawn_at(window, cx, 700.0);
            assert!(!none.keys().any(|name| name.starts_with("chat-tray")), "{:?}", names_with(&none, "chat-tray"));
            assert!(none["chat-transcript"].3 > with_two["chat-transcript"].3 + 40.0, "the list has the room back: {:?} {:?}", none["chat-transcript"], with_two["chat-transcript"]);
            assert!((none["chat-field"].1 - with_two["chat-field"].1).abs() <= 0.5, "and the field never moved: {:?} {:?}", none["chat-field"], with_two["chat-field"]);
        })
        .unwrap();
}

/// b2694: how long a program has been there goes on with the clock. The Thread's ticker is a second long and draws the Thread again at every third second while
/// something is left running (`tray::is_read_second`), and each drawing says what the clock says then. The clock is moved by hand (`widgets::advance_clock`), as
/// the `tick` of a script moves it. The window names boxes and not words, so the words are read by their width: a program that has been there for twenty seconds
/// is told in three letters and one that has been there for a second in two; when nine seconds have gone by on the clock the second says ten, and is wider than it was.
/// The wall goes on while the window opens, so the numbers are far from the turn of a minute and of ten seconds.
#[gpui_kit::test]
fn the_seconds_a_program_has_been_there_go_on_with_the_clock_and_the_ticker_draws_the_tray_again_at_the_third_second(cx: &mut TestAppContext) {
    let now = crate::chat_ui::running_card::now_secs();
    if now == 0 {
        // A picture run holds this clock at nothing on purpose (`widgets::deterministic_clock`): there is no clock to move.
        return;
    }
    let programs = vec![left(4101, now - 20, "sleep 601", StopState::Running), left(4102, now - 1, "sleep 602", StopState::Running)];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left(programs));
    let widths = |cx: &mut TestAppContext| {
        handle
            .update(cx, |_, window, cx| {
                let boxes = drawn_at(window, cx, 700.0);
                (boxes["chat-tray-time-0"].2, boxes["chat-tray-time-1"].2)
            })
            .unwrap()
    };
    let (older, younger) = widths(cx);
    assert!(older > younger, "twenty seconds are told in more letters than one, so the older is wider: {older} {younger}");
    let redraws = std::rc::Rc::new(std::cell::Cell::new(0u32));
    let _watch = cx.update(|cx| {
        let redraws = redraws.clone();
        cx.observe(&view, move |_, _| redraws.set(redraws.get() + 1))
    });
    // Nine seconds go by on the clock. The ticker is at its second second: nothing asks for the tray yet.
    crate::widgets::advance_clock(Duration::from_secs(9));
    for _ in 0..2 {
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
    }
    assert_eq!(redraws.get(), 0, "the first two seconds of the ticker draw nothing: a Thread that is not at work has nothing to count but the tray");
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert!(redraws.get() >= 1, "the third second of the ticker draws the Thread again, for the tray");
    let (_, younger_now) = widths(cx);
    assert!(younger_now > younger + 0.5, "`1s` has become `10s`, which is wider: {younger} then {younger_now}");
}

#[gpui_kit::test]
fn a_thread_whose_program_ended_has_no_tray_because_nobody_is_left_to_take_a_stop(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, a_turn_that_left(programs(2)));
    handle
        .update(cx, |_, window, cx| {
            assert!(drawn_at(window, cx, 700.0).contains_key("chat-tray"));
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::Over], cx);
                cx.notify();
            });
            let boxes = drawn_at(window, cx, 700.0);
            assert!(!boxes.keys().any(|name| name.starts_with("chat-tray")), "what it listed is no longer read: {:?}", names_with(&boxes, "chat-tray"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_keyboard_reaches_the_stops_of_the_rows_in_their_order_and_enter_presses_one_and_gives_the_keyboard_back_to_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left(programs(3)));
    handle
        .update(cx, |_, window, cx| {
            let _ = drawn_at(window, cx, 700.0);
            forget_told();
            let reached = stops_reached(window, cx, &view, 3);
            assert_eq!(reached, ["chat-tray-stop-btn-0", "chat-tray-stop-btn-1", "chat-tray-stop-btn-2"], "Tab goes along the rows, the oldest first");
            // The keyboard is on the third now: Enter presses it, and a Stop that was pressed does not leave the keyboard on a button that is gone.
            assert_eq!(at(window, &view, cx), "chat-tray-stop-btn-2");
            press(window, cx, "enter");
            assert!(matches!(said_so().as_slice(), [chat::Input::StopRun { pid: 4103 }]), "Enter on a Stop is a press on it: {:?}", said_so());
            assert_eq!(at(window, &view, cx), "field", "the keyboard went back to the field it came from");
            forget_told();
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_name_of_ten_thousand_letters_and_two_hundred_programs_stay_inside_their_rows_and_the_tray_stays_inside_the_pane(cx: &mut TestAppContext) {
    let mut items = programs(200);
    items[0].name = "x".repeat(10_000);
    items[1].name = "line one\nline two\r\n\u{202e}tab\tstop".into();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_turn_that_left(items));
    handle
        .update(cx, |_, window, cx| {
            for width in [300.0, 420.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                assert_eq!(names_with(&boxes, "chat-tray-row-").len(), 5, "at {width}: five rows of two hundred");
                let tray = boxes["chat-tray"];
                assert!(tray.0 >= -0.5 && tray.0 + tray.2 <= width + 0.5, "at {width}: the tray is inside the pane: {tray:?}");
                for n in 0..5 {
                    let (row, label, time, stop) = (boxes[&format!("chat-tray-row-{n}")], boxes[&format!("chat-tray-label-{n}")], boxes[&format!("chat-tray-time-{n}")], boxes[&format!("chat-tray-stop-{n}")]);
                    assert!(inside(row, tray) && inside(label, row) && inside(time, row) && inside(stop, row), "at {width}: row {n} holds its parts: {row:?} {label:?} {time:?} {stop:?}");
                    assert!(label.0 + label.2 <= time.0 + 0.5, "at {width}: a long name is cut and never pushes the time or the Stop out: {label:?} {time:?}");
                    assert!((row.3 - 24.0).abs() <= 0.5, "at {width}: a name of any length is ONE line: {row:?}");
                }
                assert!(boxes.contains_key("chat-tray-more"), "at {width}: and the 195 others are one line");
            }
        })
        .unwrap();
}
