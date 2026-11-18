//! `Mac is busy` (b2026, F47 of the study of the Thread's feel): while the Mac is overloaded (`pressure::busy`) the last chip of the row over the field says so, and its card says why a
//! Thread may feel slower and lists what the agent left running, each with a Stop. The verdict is told by hand (`pressure::say`): no sampler runs here, and no program does either, the window
//! is told what the engine would tell it (`Event::Running`) and what it says back is read from `said_so`. The programs that the agent left running are the tray's, in the open over the
//! field, with a Stop each; the card lists them itself only where the tray does not stand (`ChipBack`, as the tests of the card of `Running 2` have it), so that no program is said twice
//! and a Stop in the card is not pressed through to the tray's.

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

/// A turn that left nothing running.
fn a_quiet_turn() -> Vec<Event> {
    vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Hello.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// Whether the box `inner` lies inside `outer`, to a point.
fn within(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.0 >= outer.0 - 1.0 && inner.1 >= outer.1 - 1.0 && inner.0 + inner.2 <= outer.0 + outer.2 + 1.0 && inner.1 + inner.3 <= outer.1 + outer.3 + 1.0
}

#[gpui_kit::test]
fn while_the_mac_is_busy_a_chip_of_the_row_says_so_and_it_goes_when_the_mac_calms_down(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_quiet_turn());
    handle
        .update(cx, |_, window, cx| {
            let calm = drawn_at(window, cx, 700.0);
            assert!(!calm.contains_key("chat-foot-chip-busy") && !calm.contains_key("chat-foot-row"), "a Mac that is not busy says nothing: {:?}", names_with(&calm, "chat-foot"));
            crate::pressure::say(cx, true);
            for width in [340.0, 410.0, 700.0, 1100.0] {
                let boxes = drawn_at(window, cx, width);
                let (row, chip, field) = (boxes["chat-foot-row"], boxes["chat-foot-chip-busy"], boxes["chat-field"]);
                assert!(within(chip, row), "at {width}: the chip is in the row: {chip:?} {row:?}");
                assert!((row.1 + row.3 - field.1).abs() <= 0.5, "at {width}: the strip stands on the field's top edge, as it does for every chip: {row:?} {field:?}");
                assert!((chip.3 - 24.0).abs() <= 0.5, "at {width}: as high as the other chips of the row: {chip:?}");
                assert!(chip.0 + chip.2 <= width + 0.5, "at {width}: inside the pane: {chip:?}");
                assert_eq!(names_with(&boxes, "chat-foot-chip-busy").len(), 1, "at {width}: it is said once");
                assert!(!boxes.keys().any(|name| name.starts_with("chat-busy-")), "at {width}: the card is shut and draws nothing: {:?}", names_with(&boxes, "chat-busy-"));
            }
            crate::pressure::say(cx, false);
            let after = drawn_at(window, cx, 700.0);
            assert!(!after.contains_key("chat-foot-chip-busy") && !after.contains_key("chat-foot-row"), "the chip goes with the verdict, and the row, which has nothing else to say, has no height: {:?}", names_with(&after, "chat-foot"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_press_on_the_chip_opens_a_card_with_the_sentence_and_where_the_tray_is_off_the_programs_the_agent_left_running_each_with_its_stop(cx: &mut TestAppContext) {
    let _chip = ChipBack::put();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left_two_running());
    handle
        .update(cx, |_, window, cx| {
            crate::pressure::say(cx, true);
            for width in [340.0, 700.0] {
                let open = super::foot_height::drawn_with_card(window, cx, &view, "chat-foot-chip-busy", width);
                assert_eq!(view.read(cx).foot_open(), Some("chat-foot-chip-busy"), "at {width}");
                let (card, row) = (open["chat-foot-card"], open["chat-foot-row"]);
                assert!(card.1 + card.3 <= row.1 + 0.5, "at {width}: the card stands over the row: {card:?} {row:?}");
                assert!(card.0 >= -0.5 && card.0 + card.2 <= width + 0.5, "at {width}: the card is inside the pane: {card:?}");
                let (busy, words) = (open["chat-busy-card"], open["chat-busy-words"]);
                assert!(within(busy, card) && within(words, busy), "at {width}: the sentence is in the card of the Mac's word: {words:?} {busy:?} {card:?}");
                let (server, watcher) = (open["chat-running-row-4101"], open["chat-running-row-4102"]);
                assert!(words.1 + words.3 <= server.1 + 0.5, "at {width}: the sentence comes first, the programs under it: {words:?} {server:?}");
                assert!(server.1 < watcher.1, "at {width}: the oldest first, as the program told them: {server:?} {watcher:?}");
                for part in ["chat-running-name-4101", "chat-running-stop-4101", "chat-running-name-4102", "chat-running-stop-4102"] {
                    let part = *open.get(part).unwrap_or_else(|| panic!("{part} is drawn at {width}: {:?}", names_with(&open, "chat-running-")));
                    assert!(within(part, card), "at {width}: {part:?} is in the card {card:?}");
                }
            }
            // The Stop is the Running card's own: it tells the program which one, and no signal.
            forget_told();
            click_named(window, cx, "chat-running-stop-4102");
            let told = said_so();
            assert!(matches!(told.as_slice(), [chat::Input::StopRun { pid: 4102 }]), "the one that was pressed, and no signal named: {told:?}");
            forget_told();
            // A second press on the chip shuts the card, and it takes its names with it.
            click_named(window, cx, "chat-foot-chip-busy");
            let again = drawn_at(window, cx, 700.0);
            assert!(!again.contains_key("chat-foot-card") && !again.keys().any(|name| name.starts_with("chat-busy-") || name.starts_with("chat-running-")), "{:?}", names_with(&again, "chat-"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_thread_whose_agent_left_nothing_running_has_the_sentence_alone(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_quiet_turn());
    handle
        .update(cx, |_, window, cx| {
            crate::pressure::say(cx, true);
            let open = super::foot_height::drawn_with_card(window, cx, &view, "chat-foot-chip-busy", 700.0);
            assert!(open.contains_key("chat-busy-card") && open.contains_key("chat-busy-words"), "{:?}", names_with(&open, "chat-busy-"));
            assert!(!open.keys().any(|name| name.starts_with("chat-running-")), "nothing was left running, so there is no row: {:?}", names_with(&open, "chat-running-"));
        })
        .unwrap();
}

/// While the tray stands, as it does in the window, the programs are listed once, in the open over the field, and the card of the Mac's word has the sentence alone: a card over the
/// tray that had Stops of its own told the program twice with one press.
#[gpui_kit::test]
fn with_the_tray_standing_the_card_is_the_sentence_alone_and_the_programs_are_the_trays_only(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left_two_running());
    handle
        .update(cx, |_, window, cx| {
            crate::pressure::say(cx, true);
            let open = super::foot_height::drawn_with_card(window, cx, &view, "chat-foot-chip-busy", 700.0);
            assert!(open.contains_key("chat-busy-card") && open.contains_key("chat-busy-words"), "{:?}", names_with(&open, "chat-busy-"));
            assert!(!open.keys().any(|name| name.starts_with("chat-running-")), "the card lists no program of its own: {:?}", names_with(&open, "chat-running-"));
            assert!(open.contains_key("chat-tray"), "the tray has them, with their Stop: {:?}", names_with(&open, "chat-tray"));
            let stops = open.keys().filter(|name| name.starts_with("chat-tray-stop-") && !name.contains("btn")).count();
            assert_eq!(stops, 2, "one Stop for each program, and no second one in the card: {:?}", names_with(&open, "chat-tray-stop"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_card_is_shut_when_the_mac_is_no_longer_busy(cx: &mut TestAppContext) {
    let _chip = ChipBack::put();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_left_two_running());
    handle
        .update(cx, |_, window, cx| {
            crate::pressure::say(cx, true);
            let open = super::foot_height::drawn_with_card(window, cx, &view, "chat-foot-chip-busy", 700.0);
            assert!(open.contains_key("chat-running-row-4101"), "{:?}", names_with(&open, "chat-"));
            crate::pressure::say(cx, false);
            let after = drawn_at(window, cx, 700.0);
            assert_eq!(view.read(cx).foot_open(), None, "the chip is gone, and the card with it");
            assert!(!after.contains_key("chat-foot-card") && !after.keys().any(|name| name.starts_with("chat-busy-") || name.starts_with("chat-running-")), "{:?}", names_with(&after, "chat-"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn where_the_row_is_narrow_the_chip_is_the_first_to_go_behind_the_count_and_the_card_of_the_count_has_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, super::foot_height::busiest_at_work());
    handle
        .update(cx, |_, window, cx| {
            crate::pressure::say(cx, true);
            let wide = drawn_at(window, cx, 1100.0);
            let busy = wide["chat-foot-chip-busy"];
            let others: Vec<_> = wide.iter().filter(|(name, _)| name.starts_with("chat-foot-chip-") && *name != "chat-foot-chip-busy").collect();
            assert!(!others.is_empty(), "the plan, the helpers and the queue have their chips: {:?}", names_with(&wide, "chat-foot"));
            for (name, at) in &others {
                assert!(busy.0 >= at.0 + at.2 - 0.5, "the Mac's word comes after {name}: {at:?} {busy:?}");
            }
            let narrow = drawn_at(window, cx, 340.0);
            assert!(narrow.contains_key("chat-foot-chip-more"), "{:?}", names_with(&narrow, "chat-foot"));
            assert!(!narrow.contains_key("chat-foot-chip-busy"), "what is folded is not drawn in the row: {:?}", names_with(&narrow, "chat-foot"));
            let listed = super::foot_height::drawn_with_card(window, cx, &view, "chat-foot-chip-more", 340.0);
            assert!(listed.contains_key("chat-foot-chip-busy"), "the card of the count lists it, as it would stand in the row: {:?}", names_with(&listed, "chat-foot"));
        })
        .unwrap();
}
