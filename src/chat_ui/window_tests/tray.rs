//! The list of what the agent left running (`chat_ui/tray.rs` and `tray_view.rs`): ONE chip `Running N` in the row over the field, there only while something is left, and the tray
//! that a press on it opens, with a row for each COMMAND: its name, how long it has been there and a `Stop` that keeps its room at rest. Nothing opens by itself, and a press on a
//! Stop tells the program which one and nothing else. No agent and no program runs here: the window is told by hand what the engine would tell it (`Event::Running`), and what it
//! says back is read from `said_so`.

use super::foot_height::drawn_with_card;
use super::*;
use crate::chat::How;
use crate::running::{Left, StopState};

/// The chip of the list in the row over the field.
const CHIP: &str = "chat-foot-chip-running";

pub(super) fn left(pid: i32, since: u64, name: &str, stop: StopState) -> Left {
    Left { pid, name: name.into(), folder: None, since, tail: Vec::new(), stop }
}

/// `n` programs that were left running, oldest first: numbers 4101 and on, each its own second.
pub(super) fn programs(n: i32) -> Vec<Left> {
    (1..=n).map(|at| left(4100 + at, 1_700_000_000 + at as u64, &format!("sleep {}", 600 + at), StopState::Running)).collect()
}

/// A turn that started programs and ended, with them still there.
pub(super) fn a_turn_that_left(items: Vec<Left>) -> Vec<Event> {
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

/// The names of the stops of the list that Tab reaches, from the field, in the order it reaches them (each once, not past eighty presses).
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
fn a_thread_with_nothing_left_running_has_no_chip_no_list_and_no_room_for_either(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Hello.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            for width in [300.0, 420.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                assert!(!boxes.keys().any(|name| name.starts_with("chat-tray") || name == CHIP), "at {width}: nothing runs, so there is nothing to press and nothing to open: {:?}", names_with(&boxes, "chat-"));
            }
            assert_eq!(view.read(cx).running_count(cx), 0);
        })
        .unwrap();
}

#[gpui_kit::test]
fn what_was_left_running_is_one_chip_that_counts_it_and_the_list_stays_shut_until_the_chip_is_pressed(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left(programs(3)));
    handle
        .update(cx, |_, window, cx| {
            for width in [340.0, 700.0, 1100.0] {
                let boxes = drawn_at(window, cx, width);
                assert!(boxes.contains_key(CHIP), "at {width}: the chip is the way in: {:?}", names_with(&boxes, "chat-foot"));
                assert!(!boxes.contains_key("chat-tray"), "at {width}: and the list never opens by itself: {:?}", names_with(&boxes, "chat-tray"));
                assert_eq!(view.read(cx).foot_open(), None, "at {width}");
                assert_eq!(names_with(&boxes, "chat-foot-chip-"), [CHIP], "at {width}: the programs are no helpers, so no other chip says them: {:?}", names_with(&boxes, "chat-foot"));
            }
            assert_eq!(view.read(cx).running_count(cx), 3, "the chip counts the commands");
            let open = drawn_with_card(window, cx, &view, CHIP, 700.0);
            assert_eq!(view.read(cx).foot_open(), Some(CHIP), "a press on the chip opens the list");
            assert!(open.contains_key("chat-tray") && open.contains_key("chat-tray-head"), "with its head: {:?}", names_with(&open, "chat-tray"));
            assert_eq!(names_with(&open, "chat-tray-row-").len(), 3, "a row for each: {:?}", names_with(&open, "chat-tray-row-"));
            // Escape shuts it, and the chip is where it was.
            let focus = view.read(cx).focus.clone();
            window.focus(&focus, cx);
            window.render_frame(cx);
            window.press("escape", cx);
            let shut = drawn_at(window, cx, 700.0);
            assert_eq!(view.read(cx).foot_open(), None, "Escape shuts the list");
            assert!(!shut.contains_key("chat-tray") && shut.contains_key(CHIP), "no list is drawn and the chip is in the row: {:?}", names_with(&shut, "chat-"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_list_has_a_row_and_a_stop_for_every_command_however_many_there_are(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left(programs(8)));
    handle
        .update(cx, |_, window, cx| {
            assert_eq!(view.read(cx).running_count(cx), 8);
            for width in [300.0, 420.0, 700.0] {
                let open = drawn_with_card(window, cx, &view, CHIP, width);
                assert_eq!(names_with(&open, "chat-tray-row-").len(), 8, "at {width}: eight commands are eight rows, none is folded into a count: {:?}", names_with(&open, "chat-tray-row-"));
                assert!(open.contains_key("chat-tray-stop-7") && !open.contains_key("chat-tray-more"), "at {width}: and the last has its own Stop");
                let rows: Vec<_> = (0..8).map(|n| open[&format!("chat-tray-row-{n}")]).collect();
                assert!(rows.windows(2).all(|pair| pair[1].1 >= pair[0].1 + pair[0].3 - 0.5), "at {width}: one under the other, the oldest first: {rows:?}");
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_press_on_stop_tells_the_program_which_one_and_nothing_else_and_a_press_for_a_program_that_is_gone_tells_nobody(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_turn_that_left(programs(3)));
    handle
        .update(cx, |_, window, cx| {
            let _ = drawn_with_card(window, cx, &view, CHIP, 700.0);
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
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left(items));
    handle
        .update(cx, |_, window, cx| {
            let _ = drawn_with_card(window, cx, &view, CHIP, 700.0);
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
fn the_last_line_that_a_command_printed_is_said_under_its_name_and_a_command_that_printed_none_says_nothing(cx: &mut TestAppContext) {
    let mut printing = left(4301, 1_700_000_001, "npm run dev", StopState::Running);
    printing.tail = vec!["compiled".into(), "ready in 300 ms".into()];
    let silent = left(4302, 1_700_000_002, "sleep 600", StopState::Running);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left(vec![printing, silent]));
    handle
        .update(cx, |_, window, cx| {
            let open = drawn_with_card(window, cx, &view, CHIP, 700.0);
            let (name, tail, row) = (open["chat-tray-label-0"], open["chat-tray-tail-0"], open["chat-tray-row-0"]);
            assert!(tail.1 >= name.1 + name.3 - 0.5 && inside(tail, row), "the line is under the name, in its row: {tail:?} {name:?} {row:?}");
            assert!(!open.contains_key("chat-tray-tail-1"), "a command that printed nothing readable has no line: {:?}", names_with(&open, "chat-tray-tail"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_chip_and_the_list_follow_the_programs_and_not_the_turn_and_the_last_program_ending_takes_both_away(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_turn_that_left(programs(2)));
    handle
        .update(cx, |_, window, cx| {
            let with_two = drawn_with_card(window, cx, &view, CHIP, 700.0);
            // Another turn begins and ends: the programs are still there, so is the list, and it stays open.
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
            assert_eq!(view.read(cx).running_count(cx), 1);
            // The last one ends: no chip and no list, and nothing that stood in the Thread moved (the field is at the bottom).
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::Running { items: Vec::new() }], cx);
                cx.notify();
            });
            let none = drawn_at(window, cx, 700.0);
            assert!(!none.keys().any(|name| name.starts_with("chat-tray") || name == CHIP), "{:?}", names_with(&none, "chat-"));
            assert_eq!(view.read(cx).foot_open(), None, "the list went with its chip");
            assert!((none["chat-field"].1 - with_two["chat-field"].1).abs() <= 0.5, "the field never moved: {:?} {:?}", none["chat-field"], with_two["chat-field"]);
        })
        .unwrap();
}

/// b2694: how long a program has been there goes on with the clock. The Thread's ticker is a second long and draws the Thread again at every third second while
/// the list of what was left running is open (`tray::is_read_second`), and each drawing says what the clock says then; shut, the list says no time and nothing is drawn for it. The clock
/// is moved by hand (`widgets::advance_clock`), as the `tick` of a script moves it. The window names boxes and not words, so the words are read by their width: a program that has been
/// there for twenty seconds is told in three letters and one that has been there for a second in two; when nine seconds have gone by on the clock the second says ten, and is wider than
/// it was. The wall goes on while the window opens, so the numbers are far from the turn of a minute and of ten seconds.
#[gpui_kit::test]
fn the_seconds_a_program_has_been_there_go_on_with_the_clock_and_the_ticker_draws_the_open_list_again_at_the_third_second(cx: &mut TestAppContext) {
    let now = crate::chat_ui::running_card::now_secs();
    if now == 0 {
        // A picture run holds this clock at nothing on purpose (`widgets::deterministic_clock`): there is no clock to move.
        return;
    }
    let programs = vec![left(4101, now - 20, "sleep 601", StopState::Running), left(4102, now - 1, "sleep 602", StopState::Running)];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left(programs));
    handle
        .update(cx, |_, window, cx| {
            let _ = drawn_with_card(window, cx, &view, CHIP, 700.0);
        })
        .unwrap();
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
    // Nine seconds go by on the clock. The ticker is at its second second: nothing asks for the list yet.
    crate::widgets::advance_clock(Duration::from_secs(9));
    for _ in 0..2 {
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
    }
    assert_eq!(redraws.get(), 0, "the first two seconds of the ticker draw nothing: a Thread that is not at work has nothing to count but the open list");
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert!(redraws.get() >= 1, "the third second of the ticker draws the Thread again, for the list");
    let (_, younger_now) = widths(cx);
    assert!(younger_now > younger + 0.5, "`1s` has become `10s`, which is wider: {younger} then {younger_now}");
    // Shut, the list says no time, and the Thread is not drawn again for it.
    cx.update(|cx| view.update(cx, |view, cx| view.foot_close(cx)));
    cx.run_until_parked();
    let shut = redraws.get();
    for _ in 0..3 {
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
    }
    assert_eq!(redraws.get(), shut, "a shut list draws nothing for the seconds of its commands");
}

#[gpui_kit::test]
fn a_thread_whose_program_ended_has_no_chip_and_no_list_because_nobody_is_left_to_take_a_stop(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_turn_that_left(programs(2)));
    handle
        .update(cx, |_, window, cx| {
            assert!(drawn_with_card(window, cx, &view, CHIP, 700.0).contains_key("chat-tray"));
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::Over], cx);
                cx.notify();
            });
            let boxes = drawn_at(window, cx, 700.0);
            assert!(!boxes.keys().any(|name| name.starts_with("chat-tray") || name == CHIP), "what it listed is no longer read: {:?}", names_with(&boxes, "chat-"));
            assert_eq!(view.read(cx).foot_open(), None);
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_keyboard_reaches_the_stops_of_the_rows_in_their_order_and_enter_presses_one_and_gives_the_keyboard_back_to_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left(programs(3)));
    handle
        .update(cx, |_, window, cx| {
            let _ = drawn_with_card(window, cx, &view, CHIP, 700.0);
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
fn a_name_of_ten_thousand_letters_and_two_hundred_programs_stay_inside_their_rows_and_the_list_stays_inside_the_pane(cx: &mut TestAppContext) {
    let mut items = programs(200);
    items[0].name = "x".repeat(10_000);
    items[1].name = "line one\nline two\r\n\u{202e}tab\tstop".into();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left(items));
    handle
        .update(cx, |_, window, cx| {
            for width in [300.0, 420.0, 700.0] {
                let boxes = drawn_with_card(window, cx, &view, CHIP, width);
                assert_eq!(names_with(&boxes, "chat-tray-row-").len(), 200, "at {width}: a row for each of the two hundred, which the tray scrolls");
                let (shell, tray) = (boxes["chat-foot-card"], boxes["chat-tray"]);
                assert!(shell.0 >= -0.5 && shell.0 + shell.2 <= width + 0.5 && shell.1 >= -0.5, "at {width}: the tray is inside the pane: {shell:?}");
                assert!(tray.0 >= -0.5 && tray.0 + tray.2 <= width + 0.5, "at {width}: and so is the card in it: {tray:?}");
                for n in 0..5 {
                    let (row, label, time, stop) = (boxes[&format!("chat-tray-row-{n}")], boxes[&format!("chat-tray-label-{n}")], boxes[&format!("chat-tray-time-{n}")], boxes[&format!("chat-tray-stop-{n}")]);
                    assert!(inside(row, tray) && inside(label, row) && inside(time, row) && inside(stop, row), "at {width}: row {n} holds its parts: {row:?} {label:?} {time:?} {stop:?}");
                    assert!(label.0 + label.2 <= time.0 + 0.5, "at {width}: a long name is cut and never pushes the time or the Stop out: {label:?} {time:?}");
                    assert!((row.3 - boxes["chat-tray-row-0"].3).abs() <= 0.5, "at {width}: a name of any length is ONE line, as tall as the first: {row:?}");
                }
            }
        })
        .unwrap();
}

// Mended to the new fact: the chip was the last of the row and the first to be folded behind the count; it stands by the helpers' chip now and is folded after the chips that come later, so
// which of the row or the card of the count holds it at a width is not what is pinned: where the row is narrow it is reached from one of the two.
#[gpui_kit::test]
fn where_the_row_is_narrow_the_chip_is_reached_in_the_row_or_from_the_card_of_the_count(cx: &mut TestAppContext) {
    let mut said = super::foot_height::busiest_at_work();
    said.push(Event::Running { items: programs(2) });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            let wide = drawn_at(window, cx, 1100.0);
            let (running, others): (Vec<_>, Vec<_>) = wide.iter().filter(|(name, _)| name.starts_with("chat-foot-chip-")).partition(|(name, _)| *name == CHIP);
            let running = *running[0].1;
            assert!(!others.is_empty(), "the plan, the helpers and the queue have their chips: {:?}", names_with(&wide, "chat-foot"));
            for (name, at) in &others {
                if matches!(name.as_str(), "chat-foot-chip-plan" | "chat-foot-chip-agents") {
                    assert!(running.0 >= at.0 + at.2 - 0.5, "what runs comes after {name}: {at:?} {running:?}");
                } else {
                    assert!(at.0 >= running.0 + running.2 - 0.5, "and before {name}: {at:?} {running:?}");
                }
            }
            let narrow = drawn_at(window, cx, 340.0);
            assert!(narrow.contains_key("chat-foot-chip-more"), "{:?}", names_with(&narrow, "chat-foot"));
            if !narrow.contains_key(CHIP) {
                let listed = drawn_with_card(window, cx, &view, "chat-foot-chip-more", 340.0);
                assert!(listed.contains_key(CHIP), "the card of the count lists it, as it would stand in the row: {:?}", names_with(&listed, "chat-foot"));
            }
            // From either place a press on it opens the list.
            click_named(window, cx, CHIP);
            let open = frames_of(window, cx);
            assert_eq!(view.read(cx).foot_open(), Some(CHIP), "the chip is the way in, in the row or in the card of the count");
            assert!(open.contains_key("chat-tray-row-0"), "and the list is up: {:?}", names_with(&open, "chat-tray"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_call_that_the_menu_the_tab_and_the_palette_make_opens_the_list_and_leaves_it_open(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left(programs(2)));
    handle
        .update(cx, |_, window, cx| {
            let _ = drawn_at(window, cx, 700.0);
            assert_eq!(view.read(cx).foot_open(), None, "nothing opens by itself");
            for call in 0..2 {
                assert!(view.update(cx, |view, cx| view.show_running(cx)), "call {call}: commands run, so there is a list to show");
                let open = frames_of(window, cx);
                assert_eq!(view.read(cx).foot_open(), Some(CHIP), "call {call}: the list is open, and a second call does not shut it as a press on the chip does");
                assert_eq!(names_with(&open, "chat-tray-row-").len(), 2, "call {call}: {:?}", names_with(&open, "chat-tray"));
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_same_call_opens_nothing_where_nothing_runs_and_says_so(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Hello.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            let _ = drawn_at(window, cx, 700.0);
            assert!(!view.update(cx, |view, cx| view.show_running(cx)), "no chip and no list: the call says that there is none to show");
            let after = frames_of(window, cx);
            assert_eq!(view.read(cx).foot_open(), None);
            assert!(!after.keys().any(|name| name.starts_with("chat-tray")), "{:?}", names_with(&after, "chat-"));
        })
        .unwrap();
}
