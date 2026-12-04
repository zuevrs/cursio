//! A hop of a Thread that goes on with another agent has ONE card and ONE pointer row (`fix202_carry_shown_twice`, t2).
//!
//! The first whole e2e run after r173 found `Carried over from Claude Code` twice in the Thread of `thread_across_agents_gui.sh` (and the heads of the
//! three agents with a head too many). The switch is quiet since fix176 (t7): it sends nothing, puts the card now and keeps the pointer for the person's
//! first message. When that message is heard the log used to add the card AGAIN unless the card was the LAST row, and an agent that says a note once it
//! is up (Codex's `does not take tools at an address`, a tool server that was left out, a fork that went back to a copy) had put that note after the
//! card. So the first message made a second pointer row, and the second pointer row went on into the next hop with the rows that are kept.
//!
//! These tests make the hops as the window makes them (`Workspace::replace_chat_in_pane`: the kept rows with their authors, the `Continued with` note,
//! the quiet pointer) and count what the Thread holds, as a person sees it: the cards (`chat_ui::carried::cards_of`, the same reading the window
//! draws) and the rows that read as a pointer. The order of what an agent tells is the one the engine keeps: a loaded session replays its rows BEFORE
//! the ready `Hello`, and the notes of the engine come AFTER it.

use super::*;
use crate::chat_ui::carried::cards_of;
use crate::handoff::{carried_from, first_prompt, quiet_prelude, Where};
use std::path::Path;

/// The note that Codex's engine puts after it is up (`acp/engine/door.rs`, `say_no_address`), word for word what the stand-in of the e2e script says.
pub(super) const NO_ADDRESS: &str = "Codex does not take tools at an address, so Cursio cannot give it its tool that asks you with a card: where it needs an answer, it asks in words.";

/// A tool server that was left out (`skipped_mcp_notes`): a second note of another agent, after the first.
const LEFT_OUT: &str = "MCP server docs could not start and was left out";

fn items_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<Item> {
    cx.update(|cx| terminal.read(cx).chat().expect("a Thread").items.clone())
}

/// What the Thread holds, row by row, in a few words: the person's messages and the agent's answers, the notes of the switches, and a pointer as
/// `pointer from X`. The notes that an engine says once its agent is up are left out: they are the business of the agent that is up and go when the next
/// one comes up (`Hello`), so where one of them stands is not what these tests are about.
fn outline(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    items_of(cx, terminal)
        .iter()
        .filter_map(|item| match item {
            Item::User { text, queued: false, .. } => Some(match carried_from(text) {
                Some(carried) => format!("pointer from {}", carried.from),
                None => format!("user: {text}"),
            }),
            Item::Said(text) => Some(format!("said: {text}")),
            Item::Note { text, .. } if text.starts_with(CONTINUED) => Some(format!("note: {text}")),
            _ => None,
        })
        .collect()
}

fn pointer_rows(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> usize {
    outline(cx, terminal).iter().filter(|row| row.starts_with("pointer from ")).count()
}

fn cards(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cards_of(&items_of(cx, terminal))
}

/// The Thread of `from` goes on with `to` in a pane of its own, as `Workspace::replace_chat_in_pane` makes it for a quiet switch: the rows that stay (each
/// with the agent that said it), the note, and the card with the pointer that waits for the person's first words. Gives the words that go in front of them.
pub(super) fn go_on_with(cx: &mut TestAppContext, id: u32, from: &Entity<Terminal>, from_name: &str, to: &str, brief: &str) -> (Session, Entity<Terminal>, String) {
    let (session, terminal) = pane(id, cx);
    let (kept, title) = cx.update(|cx| {
        let old = from.read(cx);
        let log = old.chat().expect("a Thread");
        (crate::chat_restart::seed_for_switch(&log.items).by_authors(log), old.title.clone())
    });
    let prelude = quiet_prelude(&first_prompt(from_name, "/work/app", Where::File(Path::new(brief))));
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.carries_title(title);
            terminal.seed_chat_meta(to.to_string(), "/work/app".to_string(), cx);
            for (item, by) in kept {
                terminal.chat_put_by(item, &by, cx);
            }
            terminal.chat_put(Item::Note { text: format!("{CONTINUED}{to} \u{b7} Everything"), bad: false }, cx);
            terminal.waits_with_pointer(&prelude, cx);
        });
    });
    (session, terminal, prelude)
}

pub(super) fn notes(between: &[&str]) -> Vec<Event> {
    between.iter().map(|text| Event::Note { text: text.to_string(), bad: false }).collect()
}

/// The first message of the person to the new agent: it goes to the agent with the pointer in front, and the agent answers it.
fn first_words(cx: &mut TestAppContext, terminal: &Entity<Terminal>, prelude: &str, words: &str, answer: &str) {
    hear(cx, terminal, &[user(&format!("{prelude}\n\n{words}")), Event::Started, said(answer), done()]);
}

/// The Thread of Claude Code, with one turn in it.
pub(super) fn claude_code_thread(cx: &mut TestAppContext, id: u32, session: &str) -> (Session, Entity<Terminal>) {
    let (connection, terminal) = pane(id, cx);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.seed_chat_meta("Claude Code".to_string(), "/work/app".to_string(), cx)));
    hear(cx, &terminal, &up("Claude Code", session));
    hear(cx, &terminal, &[user("what is two plus two"), Event::Started, said("Claude says 1."), done()]);
    (connection, terminal)
}

/// What the Thread says after two hops (Claude Code, then Codex, then OpenCode).
fn after_two_hops() -> Vec<String> {
    let mut expected = vec![
        "user: what is two plus two".to_string(),
        "said: Claude says 1.".to_string(),
        format!("note: {CONTINUED}Codex \u{b7} Everything"),
        "pointer from Claude Code".to_string(),
    ];
    expected.extend(["user: and times three".to_string(), "said: Codex says 2.".to_string()]);
    expected.extend([format!("note: {CONTINUED}OpenCode \u{b7} Everything"), "pointer from Codex".to_string()]);
    expected.extend(["user: and one more thing".to_string(), "said: OpenCode says 3.".to_string()]);
    expected
}

const WHAT_AGENTS_SAY: [&[&str]; 3] = [&[], &[NO_ADDRESS], &[NO_ADDRESS, LEFT_OUT]];

#[gpui_kit::test]
fn a_hop_has_one_card_and_one_pointer_row_whatever_the_agent_says_once_it_is_up(cx: &mut TestAppContext) {
    let _titles = crate::testkit::thread_usage::use_test_dir("carry-once-live");
    for (round, between) in WHAT_AGENTS_SAY.into_iter().enumerate() {
        let id = 7700 + 10 * round as u32;
        let (_one, claude) = claude_code_thread(cx, id, &format!("c202-live-claude-{round}"));

        let (_two, codex, prelude_one) = go_on_with(cx, id + 1, &claude, "Claude Code", "Codex", "/tmp/handoff-one.md");
        assert_eq!((cards(cx, &codex).len(), pointer_rows(cx, &codex)), (1, 1), "the switch puts the card now ({between:?})");
        hear(cx, &codex, &up("Codex", &format!("c202-live-codex-{round}")));
        hear(cx, &codex, &notes(between));
        first_words(cx, &codex, &prelude_one, "and times three", "Codex says 2.");
        assert_eq!(cards(cx, &codex), ["Carried over from Claude Code: 1 turn \u{b7} Everything"], "one card for the first hop ({between:?})");
        assert_eq!(pointer_rows(cx, &codex), 1, "one pointer row for the first hop ({between:?})");

        let (_three, opencode, prelude_two) = go_on_with(cx, id + 2, &codex, "Codex", "OpenCode", "/tmp/handoff-two.md");
        assert_eq!((cards(cx, &opencode).len(), pointer_rows(cx, &opencode)), (2, 2), "the second switch has the first hop's card once and its own ({between:?})");
        hear(cx, &opencode, &up("OpenCode", &format!("c202-live-opencode-{round}")));
        hear(cx, &opencode, &notes(between));
        first_words(cx, &opencode, &prelude_two, "and one more thing", "OpenCode says 3.");
        assert_eq!(
            cards(cx, &opencode),
            ["Carried over from Claude Code: 1 turn \u{b7} Everything", "Carried over from Codex: 2 turns \u{b7} Everything"],
            "two cards for two hops ({between:?})"
        );
        assert_eq!(pointer_rows(cx, &opencode), 2, "two pointer rows for two hops ({between:?})");
        assert_eq!(outline(cx, &opencode), after_two_hops(), "the Thread says what was said, once, in the order it was ({between:?})");
    }
}

/// A pane that is made again for the session of the agent that the Thread went on with (a trip to the agent's own screen and back, the window opened
/// again): a program that loads a session tells its rows before it is ready, and says its notes after.
fn made_again(cx: &mut TestAppContext, id: u32, session: &str, who: &str, replay: Vec<Event>, between: &[&str]) -> Entity<Terminal> {
    let (_connection, again) = pane(id, cx);
    cx.update(|cx| again.update(cx, |terminal, cx| terminal.seed_chat_meta(who.to_string(), "/work/app".to_string(), cx)));
    cx.update(|cx| again.update(cx, |terminal, _| terminal.resumes(session.to_string())));
    let [starting, ready] = up(who, session);
    hear(cx, &again, &[Event::Reset, starting]);
    hear(cx, &again, &replay);
    hear(cx, &again, &[ready]);
    hear(cx, &again, &notes(between));
    again
}

#[gpui_kit::test]
fn each_hop_is_still_one_card_after_a_trip_to_the_agents_screen_and_back(cx: &mut TestAppContext) {
    let _titles = crate::testkit::thread_usage::use_test_dir("carry-once-trip");
    for (round, between) in WHAT_AGENTS_SAY.into_iter().enumerate() {
        let id = 7800 + 10 * round as u32;
        let session = format!("c202-trip-opencode-{round}");
        let (_one, claude) = claude_code_thread(cx, id, &format!("c202-trip-claude-{round}"));
        let (_two, codex, prelude_one) = go_on_with(cx, id + 1, &claude, "Claude Code", "Codex", "/tmp/handoff-one.md");
        hear(cx, &codex, &up("Codex", &format!("c202-trip-codex-{round}")));
        hear(cx, &codex, &notes(between));
        first_words(cx, &codex, &prelude_one, "and times three", "Codex says 2.");
        let (_three, opencode, prelude_two) = go_on_with(cx, id + 2, &codex, "Codex", "OpenCode", "/tmp/handoff-two.md");
        hear(cx, &opencode, &up("OpenCode", &session));
        hear(cx, &opencode, &notes(between));
        first_words(cx, &opencode, &prelude_two, "and one more thing", "OpenCode says 3.");
        let before = outline(cx, &opencode);

        // The agent's own screen and back: a new pane loads the session, which holds the person's one message with the pointer in front of it.
        let replay = vec![user(&format!("{prelude_two}\n\nand one more thing")), said("OpenCode says 3."), done()];
        let again = made_again(cx, id + 3, &session, "OpenCode", replay, between);
        assert_eq!(cards(cx, &again).len(), 2, "two cards for two hops after the trip ({between:?})");
        assert_eq!(pointer_rows(cx, &again), 2, "two pointer rows for two hops after the trip ({between:?})");
        // The notes that the agent said while it was up are the new pane's own, as they always were (they are not in `outline`); the rows of the Thread are the ones it had.
        assert_eq!(outline(cx, &again), after_two_hops(), "the Thread after the trip is the Thread before it ({between:?}; before: {before:?})");
    }
}

#[gpui_kit::test]
fn a_hop_that_was_not_spoken_to_yet_is_one_card_when_its_pane_is_made_again(cx: &mut TestAppContext) {
    let _titles = crate::testkit::thread_usage::use_test_dir("carry-once-quiet");
    for (round, between) in WHAT_AGENTS_SAY.into_iter().enumerate() {
        let id = 7900 + 10 * round as u32;
        let session = format!("c202-quiet-codex-{round}");
        let (_one, claude) = claude_code_thread(cx, id, &format!("c202-quiet-claude-{round}"));
        let (_two, codex, prelude) = go_on_with(cx, id + 1, &claude, "Claude Code", "Codex", "/tmp/handoff-one.md");
        hear(cx, &codex, &up("Codex", &session));
        hear(cx, &codex, &notes(between));
        assert_eq!((cards(cx, &codex).len(), pointer_rows(cx, &codex)), (1, 1), "the card stands once while the pointer waits ({between:?})");

        // The trip: nothing was said to the agent, so its session holds nothing and the person's first words are still to come.
        let again = made_again(cx, id + 2, &session, "Codex", Vec::new(), between);
        assert_eq!(cards(cx, &again).len(), 1, "the card stands once in the pane that was made again ({between:?})");
        assert_eq!(cx.update(|cx| again.read(cx).pending_pointer().map(str::to_string)), Some(prelude.clone()), "the pointer still waits ({between:?})");
        first_words(cx, &again, &prelude, "and times three", "Codex says 2.");
        assert_eq!(cards(cx, &again), ["Carried over from Claude Code: 1 turn \u{b7} Everything"], "one card once the first words are said ({between:?})");
        assert_eq!(pointer_rows(cx, &again), 1, "one pointer row once the first words are said ({between:?})");
    }
}
