//! The offer to compact a quiet Thread (b2837) as a window draws it, and what its two buttons do (`compact_offer.rs` is the rule, tested with no window there). A Thread whose agent finished a turn
//! that was lived here, that has been quiet for as long as a cache is kept and whose context holds half of the window comes up with ONE card over the field, `Not now` before `Compact`; `Compact` says
//! `/compact` to the agent once and `Not now` says nothing, and either answers that quiet only. While the card stands the plain line of the cache is not drawn. No agent runs: the Thread is told by
//! hand, a turn in two parts as an agent's own words come, the window's switch is a closure, and the time is the window's motion clock. An agent that has `/compress` and no `/compact` (Hermes Agent)
//! is offered the card too, and is told that name.

use super::message_time::{Boxes, at, boxes, pass, said, size_to, tell, user};
use super::*;
use crate::chat::{Event, How};
use std::rc::Rc;

const MINUTE: u64 = 60_000;

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

fn usage(used: u64) -> Event {
    Event::Usage { used, size: 200_000, cost: None }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 3 }
}

/// A Thread of `who` in a window 860 wide whose agent said its context holds `used` tokens of 200k, and in which one turn was lived (the person asked, the agent worked, the turn ended); the
/// window's switch says `on`.
fn after_a_turn(cx: &mut TestAppContext, who: &str, used: u64, on: bool) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    after_a_turn_saying(cx, who, used, on, &[])
}

/// The same for an agent that says it has the commands `commands`.
fn after_a_turn_saying(cx: &mut TestAppContext, who: &str, used: u64, on: bool, commands: &[&str]) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut told = vec![hello(who)];
    if !commands.is_empty() {
        told.push(Event::Commands { items: commands.iter().map(|name| chat::Command { name: (*name).into(), about: String::new(), hint: None }).collect() });
    }
    told.push(usage(used));
    let (guard, handle, terminal, view) = chat_window(cx, true, told);
    size_to(cx, handle, 860.0, 760.0);
    cx.update(|cx| view.update(cx, |view, _| view.set_compact_source(Rc::new(move |_: &gpui_kit::App| on))));
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("fix the build"), Event::Started]);
    pass(cx, handle, &view, 1_000);
    tell(cx, handle, &terminal, &view, vec![said("It is fixed."), done()]);
    pass(cx, handle, &view, 1_000);
    (guard, handle, terminal, view)
}

fn card_is_up(found: &Boxes) -> bool {
    found.contains_key("chat-compact-offer") && found.contains_key("chat-compact-offer-compact") && found.contains_key("chat-compact-offer-not-now")
}

fn names(found: &Boxes) -> Vec<&String> {
    found.keys().filter(|name| name.starts_with("chat-compact") || name.starts_with("chat-cache")).collect()
}

#[gpui_kit::test]
fn a_quiet_thread_that_holds_half_the_window_is_offered_one_card_over_the_field_and_the_plain_line_of_the_cache_gives_way(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = after_a_turn(cx, "Claude Code", 120_000, true);
    assert!(!card_is_up(&boxes(cx, handle)), "a moment after the answer the cache is warm and nothing is offered");
    pass(cx, handle, &view, 4 * MINUTE);
    assert!(!card_is_up(&boxes(cx, handle)), "four minutes on it is warm still");
    pass(cx, handle, &view, 2 * MINUTE);
    let found = boxes(cx, handle);
    assert!(card_is_up(&found), "six minutes on: {:?}", names(&found));
    assert!(!found.contains_key("chat-cache-notice"), "the card says what the plain line said: the line is not drawn beside it: {:?}", names(&found));
    let (card, title, leave, keep, field) = (at(&found, "chat-compact-offer"), at(&found, "chat-compact-offer-title"), at(&found, "chat-compact-offer-not-now"), at(&found, "chat-compact-offer-compact"), at(&found, "chat-field"));
    assert!(card.0 >= -0.5 && card.0 + card.2 <= 860.5, "inside the pane: {card:?}");
    for button in [leave, keep] {
        assert!(button.0 >= card.0 - 0.5 && button.0 + button.2 <= card.0 + card.2 + 0.5, "the buttons are inside the card: {card:?} {button:?}");
        assert!(button.1 >= card.1 - 0.5 && button.1 + button.3 <= card.1 + card.3 + 0.5, "and not over or under it: {card:?} {button:?}");
    }
    assert!(leave.0 + leave.2 <= keep.0 + 0.5, "`Not now` before `Compact`: {leave:?} {keep:?}");
    assert!(title.1 >= card.1 - 0.5, "the title is at the top of the card: {card:?} {title:?}");
    assert!(card.1 + card.3 <= field.1 + 0.5, "over the field and not on it: {card:?} {field:?}");
}

#[gpui_kit::test]
fn compact_says_the_agents_own_command_once_and_the_card_goes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = after_a_turn(cx, "Claude Code", 120_000, true);
    pass(cx, handle, &view, 6 * MINUTE);
    assert!(card_is_up(&boxes(cx, handle)));
    forget_told();
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-compact-offer-compact")).unwrap();
    assert_eq!(said_so(), vec![chat::Input::Say { text: "/compact".to_string(), files: Vec::new() }], "the one thing the ring's menu says too, said as the person's own words");
    pass(cx, handle, &view, 1_000);
    let found = boxes(cx, handle);
    assert!(!card_is_up(&found), "answered: {:?}", names(&found));
    pass(cx, handle, &view, 30 * MINUTE);
    assert!(!card_is_up(&boxes(cx, handle)), "and not offered again for the same quiet, however long it lasts");
    assert_eq!(said_so().len(), 1, "nothing else was sent");
}

#[gpui_kit::test]
fn not_now_says_nothing_and_the_offer_comes_again_with_the_next_quiet(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = after_a_turn(cx, "Claude Code", 120_000, true);
    pass(cx, handle, &view, 6 * MINUTE);
    assert!(card_is_up(&boxes(cx, handle)));
    forget_told();
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-compact-offer-not-now")).unwrap();
    assert_eq!(said_so(), Vec::<chat::Input>::new(), "`Not now` sends nothing");
    pass(cx, handle, &view, 1_000);
    assert!(!card_is_up(&boxes(cx, handle)), "put away");
    pass(cx, handle, &view, 30 * MINUTE);
    let found = boxes(cx, handle);
    assert!(!card_is_up(&found), "put away for this quiet, however long it lasts");
    assert!(found.contains_key("chat-cache-notice"), "and the plain line of the cache, which the card had hidden, is what is said again: {:?}", names(&found));
    // A turn is lived, and the next quiet is another.
    tell(cx, handle, &terminal, &view, vec![user("go on"), Event::Started]);
    pass(cx, handle, &view, 10 * MINUTE);
    assert!(!card_is_up(&boxes(cx, handle)), "a turn that goes on is not quiet, however long it takes");
    tell(cx, handle, &terminal, &view, vec![said("Done."), done()]);
    pass(cx, handle, &view, 1_000);
    assert!(!card_is_up(&boxes(cx, handle)), "the answer used the cache: a moment after it, nothing is offered");
    pass(cx, handle, &view, 5 * MINUTE);
    assert!(card_is_up(&boxes(cx, handle)), "five minutes after the last answer it is quiet again, and offered again");
}

#[gpui_kit::test]
fn a_small_context_is_offered_nothing(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // 40k of 200k is a fifth of the window and under the floor.
    let (_guard, handle, _terminal, view) = after_a_turn(cx, "Claude Code", 40_000, true);
    pass(cx, handle, &view, 30 * MINUTE);
    let found = boxes(cx, handle);
    assert!(!card_is_up(&found), "a small context: compacting saves too little to ask: {:?}", names(&found));
}

#[gpui_kit::test]
fn a_switch_that_is_off_offers_nothing_and_the_plain_line_of_the_cache_is_there_as_it_always_was(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = after_a_turn(cx, "Claude Code", 120_000, false);
    pass(cx, handle, &view, 30 * MINUTE);
    let found = boxes(cx, handle);
    assert!(!card_is_up(&found), "the person turned the offer off: {:?}", names(&found));
    assert!(found.contains_key("chat-cache-notice"), "{:?}", names(&found));
}

#[gpui_kit::test]
fn an_agent_that_has_no_compact_to_be_told_is_offered_nothing(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // An agent that Cursio does not know to compact, and that told no command of that name.
    let (_guard, handle, _terminal, view) = after_a_turn(cx, "Gemini CLI", 120_000, true);
    pass(cx, handle, &view, 30 * MINUTE);
    let found = boxes(cx, handle);
    assert!(!card_is_up(&found), "{:?}", names(&found));
}

#[gpui_kit::test]
fn an_agent_that_compacts_but_is_not_claude_is_offered_it_too_as_the_cache_is_not_what_it_is_about(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = after_a_turn(cx, "Codex", 120_000, true);
    pass(cx, handle, &view, 6 * MINUTE);
    let found = boxes(cx, handle);
    assert!(card_is_up(&found), "a large context that has been quiet is the same for the agent that is not Claude: {:?}", names(&found));
    assert!(!found.contains_key("chat-cache-notice"), "which says nothing of a cache for such an agent");
}

#[gpui_kit::test]
fn a_thread_never_answered_here_is_offered_nothing(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // A session that was gone back to: its past is told whole, and no turn was lived in it.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![hello("Claude Code"), usage(120_000)]);
    size_to(cx, handle, 860.0, 760.0);
    cx.update(|cx| view.update(cx, |view, _| view.set_compact_source(Rc::new(|_: &gpui_kit::App| true))));
    tell(cx, handle, &terminal, &view, vec![user("an old question"), said("An old answer."), done()]);
    pass(cx, handle, &view, 30 * MINUTE);
    let found = boxes(cx, handle);
    assert!(!card_is_up(&found), "nobody here knows when it was last used, so nothing is offered: {:?}", names(&found));
}

#[gpui_kit::test]
fn a_message_that_is_sent_takes_the_card_away_and_a_thread_that_is_over_has_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = after_a_turn(cx, "Claude Code", 120_000, true);
    pass(cx, handle, &view, 6 * MINUTE);
    assert!(card_is_up(&boxes(cx, handle)));
    // The card holds nothing back: the person writes, and what is sent goes with the card.
    tell(cx, handle, &terminal, &view, vec![user("go on"), Event::Started]);
    assert!(!card_is_up(&boxes(cx, handle)), "the agent works");
    tell(cx, handle, &terminal, &view, vec![Event::Over]);
    pass(cx, handle, &view, 30 * MINUTE);
    assert!(!card_is_up(&boxes(cx, handle)), "a Thread that is over offers nothing");
}

/// What a real Hermes Agent says it has over its protocol (`vendors/traces/hermes/hermes_read.jsonl`): `compress`, and no `compact`.
const HERMES_SAYS: [&str; 14] = ["help", "model", "tools", "context", "reset", "compress", "steer", "queue", "usage", "status", "version", "title", "undo", "retry"];

#[gpui_kit::test]
fn an_agent_that_has_only_compress_is_offered_it_and_compact_says_that_name_once(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = after_a_turn_saying(cx, "Hermes Agent", 120_000, true, &HERMES_SAYS);
    pass(cx, handle, &view, 6 * MINUTE);
    let found = boxes(cx, handle);
    assert!(card_is_up(&found), "a long Thread of Hermes Agent has the card, though it has no `/compact`: {:?}", names(&found));
    forget_told();
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-compact-offer-compact")).unwrap();
    assert_eq!(said_so(), vec![chat::Input::Say { text: "/compress".to_string(), files: Vec::new() }], "the one command that Hermes Agent has for it, said as the person's own words");
    pass(cx, handle, &view, 1_000);
    assert!(!card_is_up(&boxes(cx, handle)), "answered");
    pass(cx, handle, &view, 30 * MINUTE);
    assert!(!card_is_up(&boxes(cx, handle)), "and not offered again for the same quiet");
    assert_eq!(said_so().len(), 1, "nothing else was sent");
}

#[gpui_kit::test]
fn an_agent_that_says_it_has_compact_is_told_compact_though_it_has_compress_as_well(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = after_a_turn_saying(cx, "Hermes Agent", 120_000, true, &["compress", "compact"]);
    pass(cx, handle, &view, 6 * MINUTE);
    assert!(card_is_up(&boxes(cx, handle)));
    forget_told();
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-compact-offer-compact")).unwrap();
    assert_eq!(said_so(), vec![chat::Input::Say { text: "/compact".to_string(), files: Vec::new() }], "`compact` is the name that is used where the agent has both");
}
