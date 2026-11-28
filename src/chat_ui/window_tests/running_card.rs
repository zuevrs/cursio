//! `Running 2`: what the agent left running is the last chip of the row over the field, only while something runs, and its card lists the programs with a Stop
//! (`build151`, t1, b869). The chip follows the processes and not the turn; what a Stop has come to is the program's word, not the window's guess. No agent
//! and no program runs here: the window is told by hand what the engine would tell it (`Event::Running`), and what it says back is read from `said_so`.
//!
//! Since b1422 the tray (`tray.rs`) says the same programs in the open over the field and the chip is not drawn, so each test here puts it back
//! (`ChipBack`) and pins what the card does while it is in the code; `tray.rs` window tests pin the new fact (no chip while the tray stands).

use super::*;
use crate::chat::How;
use crate::running::{Left, StopState};
use crate::chat_ui::ChipBack;

/// A program that was left running, as the engine tells it.
fn left(pid: i32, name: &str, folder: Option<&str>, tail: &[&str], stop: StopState) -> Left {
    Left { pid, name: name.into(), folder: folder.map(str::to_string), since: 1_700_000_000, tail: tail.iter().map(|line| line.to_string()).collect(), stop }
}

/// A dev server that prints and a watcher that does not.
fn two_left() -> Vec<Left> {
    vec![
        left(4101, "npm run dev", Some("/w/web"), &["ready on http://localhost:3000", "compiled in 412ms"], StopState::Running),
        left(4102, "tail -f", Some("/w"), &[], StopState::Running),
    ]
}

/// A turn that started a dev server and a watcher and ended, with the two still there.
fn a_turn_that_left_two_running() -> Vec<Event> {
    vec![
        Event::User { text: "start the dev server".into(), queued: false, files: Vec::new() },
        Event::Said { text: "It is running on port 3000.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
        Event::Running { items: two_left() },
    ]
}

/// Whether the box `inner` lies inside `outer`, to a point.
fn within(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.0 >= outer.0 - 1.0 && inner.1 >= outer.1 - 1.0 && inner.0 + inner.2 <= outer.0 + outer.2 + 1.0 && inner.1 + inner.3 <= outer.1 + outer.3 + 1.0
}

#[gpui_kit::test]
fn what_the_agent_left_running_is_a_chip_of_the_row_over_the_field_after_the_turn_has_ended(cx: &mut TestAppContext) {
    let _chip = ChipBack::put();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left_two_running());
    handle
        .update(cx, |_, window, cx| {
            assert_eq!(view.read(cx).running_count(cx), 2, "the count is what the program told");
            for width in [410.0, 700.0, 1100.0] {
                let boxes = drawn_at(window, cx, width);
                let (row, chip, field) = (boxes["chat-foot-row"], boxes["chat-foot-chip-running"], boxes["chat-field"]);
                assert!(within(chip, row), "at {width}: the chip is in the row: {chip:?} {row:?}");
                // Pinned to the new fact (fix206, which landed with this test in r190): the row is ONE line on the field's top edge, half over it, not a row of its own over the field.
                // Mended to the newest fact (build326, his A948e of 2026-11-17): the line is ONE strip that stands ON the field's top edge, so its bottom is the field's top.
                assert!(row.1 + row.3 <= field.1 + 0.5, "at {width}: the row stands over the field: {row:?} {field:?}");
                assert!((chip.3 - crate::chat_ui::foot_chips::POD).abs() <= 0.5, "at {width}: as high as the other pills of the row: {chip:?}");
                assert!(chip.0 + chip.2 <= width + 0.5, "at {width}: inside the pane: {chip:?}");
                assert_eq!(names_with(&boxes, "chat-foot-chip-running").len(), 1, "at {width}: it is said once");
                assert!(!boxes.keys().any(|name| name.starts_with("chat-running-")), "at {width}: the card is shut and draws nothing: {:?}", names_with(&boxes, "chat-running-"));
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_chip_follows_the_programs_and_not_the_turn_so_a_later_turn_keeps_it_and_the_last_program_ending_takes_it_away(cx: &mut TestAppContext) {
    let _chip = ChipBack::put();
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_turn_that_left_two_running());
    handle
        .update(cx, |_, window, cx| {
            // Another turn begins and ends: the programs are still there, so is the chip.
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
            let boxes = drawn_at(window, cx, 700.0);
            assert!(boxes.contains_key("chat-foot-chip-running"), "a new turn does not end what runs: {:?}", names_with(&boxes, "chat-foot"));
            // One of them ends: the count follows.
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::Running { items: two_left()[..1].to_vec() }], cx);
                cx.notify();
            });
            let boxes = drawn_at(window, cx, 700.0);
            assert_eq!(view.read(cx).running_count(cx), 1);
            assert!(boxes.contains_key("chat-foot-chip-running"), "one is still there: {:?}", names_with(&boxes, "chat-foot"));
            // The last one ends: the chip goes, and the row, which has nothing else to say, has no height.
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::Running { items: Vec::new() }], cx);
                cx.notify();
            });
            let boxes = drawn_at(window, cx, 700.0);
            assert_eq!(view.read(cx).running_count(cx), 0);
            assert!(!boxes.contains_key("chat-foot-chip-running"), "{:?}", names_with(&boxes, "chat-foot"));
            assert!(!boxes.contains_key("chat-foot-row"), "a row with no chip is not drawn: {:?}", names_with(&boxes, "chat-foot"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_thread_with_nothing_left_running_has_no_such_chip(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Hello.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let _chip = ChipBack::put();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            assert_eq!(view.read(cx).running_count(cx), 0);
            let boxes = drawn_at(window, cx, 700.0);
            assert!(!boxes.contains_key("chat-foot-chip-running"), "{:?}", names_with(&boxes, "chat-foot"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_press_on_the_chip_opens_a_card_with_a_row_for_each_program_its_lines_where_it_has_them_and_a_stop(cx: &mut TestAppContext) {
    let _chip = ChipBack::put();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left_two_running());
    handle
        .update(cx, |_, window, cx| {
            for width in [340.0, 700.0] {
                let open = super::foot_height::drawn_with_card(window, cx, &view, "chat-foot-chip-running", width);
                assert_eq!(view.read(cx).foot_open(), Some("chat-foot-chip-running"), "at {width}");
                let (card, row) = (open["chat-foot-card"], open["chat-foot-row"]);
                assert!(card.1 + card.3 <= row.1 + 0.5, "at {width}: the card stands over the row: {card:?} {row:?}");
                assert!(card.0 >= -0.5 && card.0 + card.2 <= width + 0.5, "at {width}: the card is inside the pane: {card:?}");
                let (server, watcher) = (open["chat-running-row-4101"], open["chat-running-row-4102"]);
                assert!(server.1 < watcher.1, "at {width}: the oldest first, as the program told them: {server:?} {watcher:?}");
                for part in ["chat-running-name-4101", "chat-running-facts-4101", "chat-running-tail-4101", "chat-running-stop-4101"] {
                    let part = *open.get(part).unwrap_or_else(|| panic!("{part} is drawn at {width}: {:?}", names_with(&open, "chat-running-")));
                    assert!(within(part, server) && within(part, card), "at {width}: {part:?} is in its row {server:?} and in the card {card:?}");
                }
                for part in ["chat-running-name-4102", "chat-running-facts-4102", "chat-running-stop-4102"] {
                    let part = *open.get(part).unwrap_or_else(|| panic!("{part} is drawn at {width}: {:?}", names_with(&open, "chat-running-")));
                    assert!(within(part, watcher) && within(part, card), "at {width}: {part:?} is in its row {watcher:?} and in the card {card:?}");
                }
                assert!(!open.contains_key("chat-running-tail-4102"), "at {width}: a program that prints nothing has no lines: {:?}", names_with(&open, "chat-running-"));
                for pid in [4101, 4102] {
                    assert!(!open.contains_key(&format!("chat-running-state-{pid}")), "at {width}: nothing was pressed, so there is nothing to say of a Stop");
                    let (name, stop) = (open[&format!("chat-running-name-{pid}")], open[&format!("chat-running-stop-{pid}")]);
                    assert!(name.0 + name.2 <= stop.0 + 0.5, "at {width}: the name is at the left of the button, never under it: {name:?} {stop:?}");
                }
            }
            // A second press on the chip shuts it, and the card takes its names with it.
            click_named(window, cx, "chat-foot-chip-running");
            let again = drawn_at(window, cx, 700.0);
            assert!(!again.contains_key("chat-foot-card") && !again.keys().any(|name| name.starts_with("chat-running-")), "{:?}", names_with(&again, "chat-running-"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_press_on_stop_tells_the_program_which_one_and_nothing_else(cx: &mut TestAppContext) {
    let _chip = ChipBack::put();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left_two_running());
    handle
        .update(cx, |_, window, cx| {
            let _ = super::foot_height::drawn_with_card(window, cx, &view, "chat-foot-chip-running", 700.0);
            forget_told();
            click_named(window, cx, "chat-running-stop-4102");
            let told = said_so();
            assert!(matches!(told.as_slice(), [chat::Input::StopRun { pid: 4102 }]), "the one that was pressed, and no signal named: {told:?}");
            forget_told();
            click_named(window, cx, "chat-running-stop-4101");
            let told = said_so();
            assert!(matches!(told.as_slice(), [chat::Input::StopRun { pid: 4101 }]), "{told:?}");
            forget_told();
        })
        .unwrap();
}

#[gpui_kit::test]
fn what_a_stop_has_come_to_is_the_programs_word_and_the_button_left_is_the_next_press(cx: &mut TestAppContext) {
    let items = vec![
        left(4201, "npm run dev", None, &[], StopState::Running),
        left(4202, "vite", None, &[], StopState::Asked),
        left(4203, "webpack --watch", None, &[], StopState::Stuck),
        left(4204, "python3 -m http.server", None, &[], StopState::Failed { why: "not allowed".into() }),
    ];
    let said = vec![Event::Done { how: How::Fine, words: "done".into(), secs: 1 }, Event::Running { items }];
    let _chip = ChipBack::put();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            let open = super::foot_height::drawn_with_card(window, cx, &view, "chat-foot-chip-running", 700.0);
            let has = |name: &str| open.contains_key(name);
            assert!(has("chat-running-stop-4201") && !has("chat-running-state-4201"), "a program nobody asked to stop has a Stop and nothing said");
            assert!(!has("chat-running-stop-4202") && has("chat-running-state-4202"), "one that was asked has no button to press again, and says it was asked");
            assert!(has("chat-running-stop-4203") && has("chat-running-state-4203"), "one that is still there says so, and its button is the one that ends it");
            assert!(has("chat-running-stop-4204") && has("chat-running-state-4204"), "one that could not be stopped says why, and may be tried again");
            // Four programs with their words are more than the list shows at once, and the list scrolls inside the card: every row is as wide as the card's
            // list, the first stands in the card, and they come one under the other.
            let card = open["chat-foot-card"];
            let rows: Vec<(f32, f32, f32, f32)> = [4201, 4202, 4203, 4204].iter().map(|pid| open[&format!("chat-running-row-{pid}")]).collect();
            assert!(within(rows[0], card), "the first is in the card: {:?} {card:?}", rows[0]);
            for (n, row) in rows.iter().enumerate() {
                assert!(row.0 >= card.0 - 1.0 && row.0 + row.2 <= card.0 + card.2 + 1.0, "row {n} is across the card, not past its side: {row:?} {card:?}");
                assert!(n == 0 || row.1 > rows[n - 1].1, "row {n} is under the one before it");
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_card_is_shut_with_the_last_program_that_it_listed(cx: &mut TestAppContext) {
    let _chip = ChipBack::put();
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_turn_that_left_two_running());
    handle
        .update(cx, |_, window, cx| {
            let open = super::foot_height::drawn_with_card(window, cx, &view, "chat-foot-chip-running", 700.0);
            assert!(open.contains_key("chat-running-row-4101"), "{:?}", names_with(&open, "chat-running-"));
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::Running { items: Vec::new() }], cx);
                cx.notify();
            });
            let after = drawn_at(window, cx, 700.0);
            assert_eq!(view.read(cx).foot_open(), None, "the chip is gone, and the card with it");
            assert!(!after.contains_key("chat-foot-card") && !after.keys().any(|name| name.starts_with("chat-running-")), "{:?}", names_with(&after, "chat-"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn where_the_row_is_narrow_the_chip_is_the_first_to_go_behind_the_count_and_the_card_of_the_count_has_it(cx: &mut TestAppContext) {
    let mut said = super::foot_height::busiest_at_work();
    said.push(Event::Running { items: two_left() });
    let _chip = ChipBack::put();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            let wide = drawn_at(window, cx, 1100.0);
            let (running, others): (Vec<_>, Vec<_>) = wide.iter().filter(|(name, _)| name.starts_with("chat-foot-chip-")).partition(|(name, _)| *name == "chat-foot-chip-running");
            let running = *running[0].1;
            assert!(!others.is_empty(), "the plan, the helpers and the queue have their chips: {:?}", names_with(&wide, "chat-foot"));
            for (name, at) in &others {
                assert!(running.0 >= at.0 + at.2 - 0.5, "what runs comes after {name}: {at:?} {running:?}");
            }
            let narrow = drawn_at(window, cx, 340.0);
            assert!(narrow.contains_key("chat-foot-chip-more"), "{:?}", names_with(&narrow, "chat-foot"));
            assert!(!narrow.contains_key("chat-foot-chip-running"), "what is folded is not drawn in the row: {:?}", names_with(&narrow, "chat-foot"));
            let listed = super::foot_height::drawn_with_card(window, cx, &view, "chat-foot-chip-more", 340.0);
            assert!(listed.contains_key("chat-foot-chip-running"), "the card of the count lists it, as it would stand in the row: {:?}", names_with(&listed, "chat-foot"));
        })
        .unwrap();
}
