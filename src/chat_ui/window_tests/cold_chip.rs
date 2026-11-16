//! The amber chip that says the agent's cache of the history has run out (b2069) as a window draws it: after an hour with nothing said, one chip at the end of the row over the
//! field, `Cache cold · 887k`, that opens `Compact first` and `Keep full history`. It tells and holds nothing back: a message goes as it always did. Only Claude Code holds a cache
//! for an hour, so no other agent has the chip. The rules of what is cold are in `chat_states/cold.rs`; no agent runs here, the Thread is told what an agent would tell.

use super::*;
use crate::chat::{Command, Event, Input};
use std::collections::BTreeMap;
use std::time::Duration;

type Seen = BTreeMap<String, (f32, f32, f32, f32)>;

/// What a Claude Thread tells while it is up: a `/compact` that it can be asked for, and how much of its context is used.
fn up(compact: bool, used: Option<u64>) -> Vec<Event> {
    let mut told = Vec::new();
    if compact {
        told.push(Event::Commands { items: vec![Command { name: "compact".into(), about: "Summarize the history".into(), hint: None }] });
    }
    told.extend(used.map(|used| Event::Usage { used, size: 1_000_000, cost: None }));
    told
}

/// A turn, as the window sees it come: the message, the answer and the end.
fn a_turn(words: &str) -> Vec<Event> {
    vec![
        Event::User { text: words.into(), queued: false, files: Vec::new() },
        Event::Said { text: "I read the three files.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
}

/// A window of a Claude Thread that has had its turn at the pinned noon, with the facts of `up`.
fn after_a_turn(cx: &mut TestAppContext, compact: bool, used: Option<u64>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, up(compact, used));
    hear(cx, &terminal, &view, a_turn("foot offers"));
    (guard, handle, terminal, view)
}

fn hours(n: u64) -> Duration {
    Duration::from_secs(n * 3600)
}

fn redrawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Seen {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        drawn_boxes(window, cx)
    })
    .expect("the window is open")
}

fn words(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    cx.update(|cx| view.read(cx).cold_words(cx))
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| super::edit_and_revert::click_named(window, cx, name)).expect("the window is open");
}

/// A Claude Thread is warm for the hour and cold from it: the chip comes at 60 minutes and not at 59, says the size that the next message reads again, and stands at the end of the
/// row, a rectangle as tall as the other chips.
#[gpui_kit::test]
fn an_hour_of_quiet_turns_the_cache_cold_and_one_amber_chip_says_so_with_the_size_it_reads_again(cx: &mut TestAppContext) {
    let _wall = crate::sessions::pin_wall_in_test(crate::sessions::test_noon());
    let (_guard, handle, _terminal, view) = after_a_turn(cx, true, Some(887_000));
    assert!(!redrawn(cx, handle, &view).contains_key("chat-foot-chip-cold"), "just after the turn the cache is warm");

    crate::widgets::advance_clock(Duration::from_secs(59 * 60 + 59));
    assert_eq!(words(cx, &view), None, "59 minutes and 59 seconds: the hour is not over");
    assert!(!redrawn(cx, handle, &view).contains_key("chat-foot-chip-cold"));

    crate::widgets::advance_clock(Duration::from_secs(1));
    assert_eq!(words(cx, &view).as_deref(), Some("Cache cold \u{b7} 887k"), "the hour is over, and the edge is cold");
    let boxes = redrawn(cx, handle, &view);
    let chip = boxes["chat-foot-chip-cold"];
    assert!((chip.3 - 24.0).abs() <= 1.0, "as tall as the other chips of the row: {chip:?}");
    let others: Vec<(f32, f32, f32, f32)> = boxes.iter().filter(|(name, _)| name.starts_with("chat-foot-chip-") && name.as_str() != "chat-foot-chip-cold").map(|(_, at)| *at).collect();
    assert!(others.iter().all(|other| other.0 + other.2 <= chip.0 + 0.5), "after every other chip, at the end of the row: {others:?} {chip:?}");
}

/// A press on the chip opens its card, and `Compact first` writes `/compact` as the person would have and shuts the card; nothing else is sent.
#[gpui_kit::test]
fn the_card_has_two_choices_and_compact_first_says_compact_and_nothing_else(cx: &mut TestAppContext) {
    let _wall = crate::sessions::pin_wall_in_test(crate::sessions::test_noon());
    let (_guard, handle, _terminal, view) = after_a_turn(cx, true, Some(887_000));
    crate::widgets::advance_clock(hours(6));
    redrawn(cx, handle, &view);
    press(cx, handle, "chat-foot-chip-cold");
    let boxes = redrawn(cx, handle, &view);
    for name in ["chat-cold-title", "chat-cold-why", "chat-cold-compact", "chat-cold-keep"] {
        assert!(boxes.contains_key(name), "{name} is drawn: {:?}", boxes.keys().collect::<Vec<_>>());
    }
    assert_eq!(cx.update(|cx| view.read(cx).foot_open()), Some("chat-foot-chip-cold"));

    forget_told();
    press(cx, handle, "chat-cold-compact");
    let said: Vec<String> = said_so().into_iter().filter_map(|input| if let Input::Say { text, .. } = input { Some(text) } else { None }).collect();
    assert_eq!(said, ["/compact"], "the agent is asked for `/compact`, and nothing else goes");
    assert_eq!(cx.update(|cx| view.read(cx).foot_open()), None, "the card is shut");
}

/// `Keep full history` puts the chip away for this quiet, sends nothing, and the chip is back when the Thread has been talked in again and another hour has passed.
#[gpui_kit::test]
fn keep_full_history_puts_the_chip_away_for_this_quiet_and_sends_nothing_and_it_comes_back_after_the_next_turn_and_hour(cx: &mut TestAppContext) {
    let _wall = crate::sessions::pin_wall_in_test(crate::sessions::test_noon());
    let (_guard, handle, terminal, view) = after_a_turn(cx, true, Some(887_000));
    crate::widgets::advance_clock(hours(2));
    redrawn(cx, handle, &view);
    press(cx, handle, "chat-foot-chip-cold");
    redrawn(cx, handle, &view);
    forget_told();
    press(cx, handle, "chat-cold-keep");
    assert!(said_so().is_empty(), "nothing is sent: {:?}", said_so());
    assert_eq!(words(cx, &view), None, "the chip is put away");
    let boxes = redrawn(cx, handle, &view);
    assert!(!boxes.contains_key("chat-foot-chip-cold") && !boxes.contains_key("chat-cold-keep"), "and so is its card");
    crate::widgets::advance_clock(hours(3));
    assert_eq!(words(cx, &view), None, "for as long as that quiet lasts");

    hear(cx, &terminal, &view, a_turn("and the lexer"));
    assert_eq!(words(cx, &view), None, "a turn has just been had: the cache is warm again");
    crate::widgets::advance_clock(hours(1));
    assert_eq!(words(cx, &view).as_deref(), Some("Cache cold \u{b7} 887k"), "another hour of quiet");
}

/// The chip holds nothing back: a message written while it stands goes as it always went, and the chip goes with the quiet that the message ends.
#[gpui_kit::test]
fn a_message_goes_as_it_always_did_while_the_chip_stands(cx: &mut TestAppContext) {
    let _wall = crate::sessions::pin_wall_in_test(crate::sessions::test_noon());
    let (_guard, handle, terminal, view) = after_a_turn(cx, true, Some(887_000));
    crate::widgets::advance_clock(hours(2));
    assert!(redrawn(cx, handle, &view).contains_key("chat-foot-chip-cold"));
    forget_told();
    cx.update(|cx| view.update(cx, |view, cx| view.tell(&Input::Say { text: "go on with the lexer".into(), files: Vec::new() }, cx)));
    let said: Vec<String> = said_so().into_iter().filter_map(|input| if let Input::Say { text, .. } = input { Some(text) } else { None }).collect();
    assert_eq!(said, ["go on with the lexer"], "no `/compact`, no question, no waiting: the message and nothing else");
    hear(cx, &terminal, &view, vec![Event::User { text: "go on with the lexer".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }]);
    assert_eq!(words(cx, &view), None, "the agent works: the cache is warm");
}

/// What the window does not know it does not say: another agent, a Thread that has no `/compact` to offer, one that told no size, one that told none that is not zero, and a Thread
/// whose agent works each have no chip, however long it has been quiet.
#[gpui_kit::test]
fn another_agent_and_a_thread_with_nothing_to_offer_or_to_size_have_no_chip(cx: &mut TestAppContext) {
    let _wall = crate::sessions::pin_wall_in_test(crate::sessions::test_noon());
    let (_guard, _handle, _terminal, view) = after_a_turn(cx, false, Some(887_000));
    crate::widgets::advance_clock(hours(5));
    assert_eq!(words(cx, &view), None, "no `/compact` to offer");
}

#[gpui_kit::test]
fn a_thread_that_told_no_size_or_a_size_of_nothing_has_no_chip(cx: &mut TestAppContext) {
    let _wall = crate::sessions::pin_wall_in_test(crate::sessions::test_noon());
    let (_guard, _handle, _terminal, view) = after_a_turn(cx, true, Some(0));
    crate::widgets::advance_clock(hours(5));
    assert_eq!(words(cx, &view), None, "a size of nothing is no cost to name");
}

#[gpui_kit::test]
fn an_agent_that_holds_no_cache_for_an_hour_has_no_chip(cx: &mut TestAppContext) {
    let _wall = crate::sessions::pin_wall_in_test(crate::sessions::test_noon());
    let mut told = vec![Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    told.extend(up(true, Some(887_000)));
    let (_guard, _handle, terminal, view) = chat_window(cx, true, told);
    hear(cx, &terminal, &view, a_turn("foot offers"));
    crate::widgets::advance_clock(hours(5));
    assert_eq!(words(cx, &view), None, "only Claude Code's cache is held for an hour");
}

/// The task that counts the seconds asks once, at the moment the hour ends, and again only for another quiet.
#[gpui_kit::test]
fn the_thread_is_drawn_again_once_when_the_hour_ends(cx: &mut TestAppContext) {
    let _wall = crate::sessions::pin_wall_in_test(crate::sessions::test_noon());
    let (_guard, _handle, terminal, view) = after_a_turn(cx, true, Some(887_000));
    let comes = |cx: &mut TestAppContext| cx.update(|cx| view.update(cx, |view, cx| view.cold_comes(cx)));
    assert!(!comes(cx), "nothing to draw for while the cache is warm");
    crate::widgets::advance_clock(Duration::from_secs(59 * 60));
    assert!(!comes(cx));
    crate::widgets::advance_clock(Duration::from_secs(60));
    assert!(comes(cx), "the hour ended");
    assert!(!comes(cx), "once");
    hear(cx, &terminal, &view, a_turn("again"));
    crate::widgets::advance_clock(hours(1));
    assert!(comes(cx), "and again for the next quiet");
}
