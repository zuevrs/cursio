//! The pills of the row over the field are stops of the Tab key (b4460, a leftover of the chips pack: "the chips are not Tab stops and have no focus ring"). Each is reached by Tab under the name
//! it is drawn under, Enter opens its card as a press does, and a press of the pointer leaves the keyboard in the field, where what is typed next goes. The ring that shows where Tab stands is
//! the window's one (`controls::key_stop`); it is not drawn for a press of the pointer, and no look of it is pinned here. A screen reader hears each pill as a button named by its words. The round
//! control at the end of the field (Send, the microphone in its place, Stop) shows the keyboard by a layer of its own round its disc, which the last test of this file holds to the keys. No agent
//! runs: the Thread is told by hand.

use super::edit_and_revert::click_named;
use super::menus_and_slash::names_with;
use super::*;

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

/// The keyboard put in the field to write in, as it is when a conversation opens and after a message was sent.
fn to_the_field(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) {
    let focus = view.read(cx).focus.clone();
    window.focus(&focus, cx);
    window.render_frame(cx);
}

/// Tab, from where the keyboard is, until it is in the field again or on a stop it has been on: the stops it was on, in order. Not past sixty presses.
fn tabbed(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) -> Vec<String> {
    let mut seen = Vec::new();
    for _ in 0..60 {
        press(window, cx, "tab");
        let here = at(window, view, cx);
        if here == "field" || (here != "nowhere" && seen.contains(&here)) {
            break;
        }
        seen.push(here);
    }
    seen
}

/// A turn at work whose plan has scrolled out of sight, so that its card is a pill of the row, and two messages waiting behind the turn (the pill of the queue).
fn at_work() -> Vec<Event> {
    let steps = [("Look at the code", StepStatus::Done), ("Change it", StepStatus::Doing)].into_iter().map(|(what, status)| Step { what: what.into(), status }).collect();
    vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-chip-stops".into()) },
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Plan { steps },
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::Started,
        Event::Working { doing: Some("Editing".into()), secs: 2 },
        Event::User { text: "First queued follow-up".into(), queued: true, files: Vec::new() },
        Event::User { text: "Second queued follow-up".into(), queued: true, files: Vec::new() },
    ]
}

#[gpui_kit::test]
fn every_pill_of_the_row_is_in_the_walk_of_tab_in_the_row_and_behind_the_plus_where_the_row_folds_them(cx: &mut TestAppContext) {
    // The working line is the first thing of the row and keeps its 116 points (`PILL_LEAST`), so that at 240 the two pills do not fit beside it and are behind the plus; without it they
    // would stand in the 208 points of the row, and the plus would not be there to be walked.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, super::pill_goes::with_the_pill(at_work()));
    cx.update_window(handle, |_, window, cx| {
        let mut folded = false;
        for width in [900.0, 240.0] {
            let boxes = super::edit_and_revert::drawn_at(window, cx, width);
            let pills = names_with(&boxes, "chat-foot-chip-");
            assert!(pills.len() >= 2 || pills.iter().any(|name| name == "chat-foot-chip-more"), "the row has pills at {width}: {:?}", names_with(&boxes, "chat-foot"));
            folded |= pills.iter().any(|name| name == "chat-foot-chip-more");
            to_the_field(window, cx, &view);
            let seen = tabbed(window, cx, &view);
            for pill in &pills {
                assert!(seen.contains(pill), "Tab stops at {pill} at {width}: {seen:?}");
            }
        }
        assert!(folded, "the narrow row folds a pill behind the plus, so that the plus was walked");
    })
    .unwrap();
}

#[gpui_kit::test]
fn enter_on_a_pill_opens_its_card_as_a_press_does_and_a_press_of_the_pointer_leaves_the_keyboard_in_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work());
    cx.update_window(handle, |_, window, cx| {
        let boxes = super::edit_and_revert::drawn_at(window, cx, 900.0);
        assert!(boxes.contains_key("chat-foot-chip-queue") && boxes.contains_key("chat-foot-chip-plan"), "both pills stand in the row: {:?}", names_with(&boxes, "chat-foot"));
        // The pointer: the card of the plan opens, and what is typed next is still the message.
        to_the_field(window, cx, &view);
        click_named(window, cx, "chat-foot-chip-plan");
        assert_eq!(view.read(cx).foot_open(), Some("chat-foot-chip-plan"), "a press opened the card");
        assert_eq!(at(window, &view, cx), "field", "and the keyboard stayed in the field");
        view.update(cx, |view, cx| {
            view.foot_close(cx);
        });
        // The keyboard: Tab reaches the pill of the queue, and Enter opens its card, as the press did the plan's.
        super::edit_and_revert::drawn_at(window, cx, 900.0);
        to_the_field(window, cx, &view);
        for _ in 0..60 {
            if at(window, &view, cx) == "chat-foot-chip-queue" {
                break;
            }
            press(window, cx, "tab");
        }
        assert_eq!(at(window, &view, cx), "chat-foot-chip-queue", "Tab reached the pill of the queue");
        assert_eq!(view.read(cx).foot_open(), None, "Tab opens nothing");
        press(window, cx, "enter");
        assert_eq!(view.read(cx).foot_open(), Some("chat-foot-chip-queue"), "Enter opened the card of the pill");
    })
    .unwrap();
}

/// A stop of the Tab key that a screen reader cannot find is half a stop: GPUI reports only the elements that have an id and a role (`screen_reader`), so each pill is a button named by the words it
/// shows, as the Send and the Stop are.
#[gpui_kit::test]
fn a_reader_hears_each_pill_of_the_row_as_a_button_named_by_its_words(cx: &mut TestAppContext) {
    let _heard = crate::chat_ui::screen_reader::hear();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, at_work());
    cx.update_window(handle, |_, window, cx| {
        let boxes = super::edit_and_revert::drawn_at(window, cx, 900.0);
        let buttons: Vec<String> = gpui_kit::base::test_support::snapshots(window)
            .iter()
            .filter(|node| node.role() == Some(gpui_kit::Role::Button))
            .filter_map(|node| node.label().map(|label| label.to_string()))
            .collect();
        for (pill, word) in [("chat-foot-chip-plan", "Plan"), ("chat-foot-chip-queue", "Queue")] {
            assert!(boxes.contains_key(pill), "the pill {pill} stands in the row: {:?}", names_with(&boxes, "chat-foot"));
            assert!(buttons.iter().any(|name| name.starts_with(word)), "a reader finds {pill} as a button that says `{word}`: {buttons:?}");
        }
    })
    .unwrap();
}

/// The disc at the end of the field fills the whole of the box that holds the keyboard, so the ring of `key_stop` was painted under it and nobody saw where Tab stood (found by looking at the pictures
/// of the keyboard on it). Where a key put the keyboard on the round control, a layer of its own is drawn round the disc (`chat-disc-ring`); with the keyboard in the field, or gone on to the next
/// stop, there is none. How it looks is not pinned here.
#[gpui_kit::test]
fn a_key_that_puts_the_keyboard_on_the_round_control_draws_a_ring_round_its_disc_and_nothing_else_does(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work());
    cx.update_window(handle, |_, window, cx| {
        let boxes = super::edit_and_revert::drawn_at(window, cx, 900.0);
        assert!(boxes.contains_key("chat-stop"), "a turn is at work, so the round control is Stop: {:?}", names_with(&boxes, "chat-"));
        assert!(!boxes.contains_key("chat-disc-ring"), "no ring while the keyboard is in the field");
        to_the_field(window, cx, &view);
        for _ in 0..60 {
            if at(window, &view, cx) == "chat-stop" {
                break;
            }
            press(window, cx, "tab");
        }
        assert_eq!(at(window, &view, cx), "chat-stop", "Tab reached the round control");
        assert!(boxes_drawn().contains_key("chat-disc-ring"), "a key put the keyboard on it, so a ring is drawn round its disc");
        press(window, cx, "tab");
        assert_ne!(at(window, &view, cx), "chat-stop", "the keyboard went on");
        assert!(!boxes_drawn().contains_key("chat-disc-ring"), "and the ring is gone with it");
    })
    .unwrap();
}
