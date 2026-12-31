//! The limit line's way on with another agent, the cases that a person meets by accident (`build109`, t3): the limit that lifts while the line is shown,
//! what an agent told long ago, an agent whose own plan is full, the agent that the Thread is with under another name, one that is signed out, the agent
//! used last, a Thread that has said nothing, a Thread of a Computer, a second window that went on first, and a family of emoji in the old messages
//! (a name with one is no agent, the catalogue refuses it). The scene and what it needs are the first file's (`limit_continue_window_tests.rs`: the
//! offer, the press, `Switch account` and `Try again`).
//!
//! Nothing here starts an agent: the catalogue is the test's own (`sh` is a program that is here, the other name is one that is not) and the Thread is
//! told what a session would tell it.

use super::limit_continue_window_tests::*;
use super::*;
use crate::catalogue;
use crate::chat::{Event, Item};
use crate::limits::{self, Limits, Said, Window as Used};
use gpui_kit::TestAppContext;

/// The plan of an agent as it says it, with `percent` of its five hours used, told just now.
fn plan_at(percent: f32) -> Said {
    let now = limits::now();
    let told = Limits { pools: Vec::new(), five_hour: Some(Used { used: percent, resets_at: now + 3600 }), week: None, month: None, seen_at: now, plan: None };
    limits::said(&told, now, 0).expect("a window that has not reset is said")
}

#[gpui_kit::test]
fn a_limit_that_lifts_while_the_line_is_shown_takes_the_offer_away_and_the_retry_comes_back(cx: &mut TestAppContext) {
    let _store = no_accounts("limit-continue-lifts");
    let scene = at_its_limit(cx, "limit-continue-lifts", "Claude Code", &THREE, false, true);
    // The agent says its five hours are used up: the offer is there.
    let _full = crate::testkit::limits::told_in_test("Claude Code", plan_at(100.0));
    let held = controls(cx, &scene);
    assert!(held.contains("chat-limit-continue:") && !held.contains("chat-retry:"), "the limit holds, the way on is offered:\n{held}");
    // The window of its plan resets and the agent says it has room: the line goes back to the retry, which works now.
    let _room = crate::testkit::limits::told_in_test("Claude Code", plan_at(12.0));
    let lifted = controls(cx, &scene);
    assert!(!lifted.contains("chat-limit-continue:"), "the limit lifted: the offer goes:\n{lifted}");
    assert!(lifted.contains("chat-retry:"), "and the retry is the way on:\n{lifted}");
    assert!(errors(cx, &scene).iter().any(|line| line.contains("| Try again")), "{:?}", errors(cx, &scene));
}

#[gpui_kit::test]
fn what_the_agent_told_long_ago_does_not_lift_a_limit(cx: &mut TestAppContext) {
    let _store = no_accounts("limit-continue-stale");
    let scene = at_its_limit(cx, "limit-continue-stale", "Claude Code", &THREE, false, true);
    // A plan that was told twenty minutes ago and had room then says nothing of now: the limit is taken to hold.
    let now = limits::now();
    let told = Limits { pools: Vec::new(), five_hour: Some(Used { used: 12.0, resets_at: now + 3600 }), week: None, month: None, seen_at: now - 1200, plan: None };
    let _old = crate::testkit::limits::told_in_test("Claude Code", limits::said(&told, now, 0).expect("said"));
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-limit-continue:"), "an old word of room is not a lifted limit:\n{seen}");
}

#[gpui_kit::test]
fn an_agent_that_is_full_itself_is_not_offered(cx: &mut TestAppContext) {
    let _store = no_accounts("limit-continue-full");
    // Codex is the one that told its plan is full, and the one that is here besides Claude Code: nothing is ready.
    let scene = at_its_limit(cx, "limit-continue-full", "Claude Code", &[("Claude Code", crate::testkit::PROGRAM_HERE), ("Codex", crate::testkit::PROGRAM_HERE), ("Gemini CLI", NOT_HERE)], false, true);
    let _full = crate::testkit::limits::told_in_test("Codex", plan_at(100.0));
    let seen = controls(cx, &scene);
    assert!(!seen.contains("chat-limit-continue:"), "an agent whose plan is used up is no way on:\n{seen}");
    assert!(seen.contains("chat-retry:"), "{seen}");
}

#[gpui_kit::test]
fn the_agent_that_the_thread_is_with_is_never_offered_under_another_name(cx: &mut TestAppContext) {
    let _store = no_accounts("limit-continue-same");
    // `Claude Agent` is the same program as `Claude Code` (an agent says one where the catalogue says the other): it is not a way on.
    let scene = at_its_limit(cx, "limit-continue-same", "Claude Code", &[("Claude Code", crate::testkit::PROGRAM_HERE), ("Claude Agent", crate::testkit::PROGRAM_HERE)], false, true);
    let seen = controls(cx, &scene);
    assert!(!seen.contains("chat-limit-continue:"), "the agent that stopped is not offered:\n{seen}");
    assert!(seen.contains("chat-retry:"), "{seen}");
    assert!(errors(cx, &scene).iter().all(|line| !line.contains("Continue with")), "{:?}", errors(cx, &scene));
}

#[gpui_kit::test]
fn an_agent_that_is_signed_out_is_not_offered_and_the_next_one_is(cx: &mut TestAppContext) {
    let _store = no_accounts("limit-continue-signed-out");
    let scene = at_its_limit(cx, "limit-continue-signed-out", "Claude Code", &[("Claude Code", crate::testkit::PROGRAM_HERE), ("Codex Signed Out", crate::testkit::PROGRAM_HERE)], false, true);
    // What a check of that agent learned: it wants signing in. Its name is its own, so no other test shares what is remembered of it.
    cx.update(|cx| {
        let merged = catalogue::merged(&scene.ws.read(cx).config);
        let entry = merged.entries.iter().find(|entry| entry.name == "Codex Signed Out").expect("the entry");
        catalogue::remember(entry, &catalogue::Checked { state: catalogue::State::NeedsSignIn, reply: None, who: None, ways: Vec::new() });
    });
    let seen = controls(cx, &scene);
    assert!(!seen.contains("chat-limit-continue:"), "an agent that is signed out is not offered:\n{seen}");
    assert!(seen.contains("chat-retry:"), "{seen}");
    // Another agent that is here and is not said to be signed out is.
    cx.update(|cx| scene.ws.update(cx, |ws, _| ws.config.own_acp.push(own("Gemini CLI", crate::testkit::PROGRAM_HERE))));
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-limit-continue:"), "the next agent that is ready is offered:\n{seen}");
    let said = errors(cx, &scene);
    assert!(said.iter().any(|line| line.contains(&format!("| {}", continue_with("Gemini CLI")))), "{said:?}");
}

#[gpui_kit::test]
fn the_agent_used_last_is_offered_before_the_one_that_is_first_in_the_cards(cx: &mut TestAppContext) {
    let _store = no_accounts("limit-continue-order");
    let scene = at_its_limit(cx, "limit-continue-order", "Claude Code", &[("Claude Code", crate::testkit::PROGRAM_HERE), ("Codex", crate::testkit::PROGRAM_HERE), ("Gemini CLI", crate::testkit::PROGRAM_HERE)], false, true);
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-limit-continue:"), "{seen}");
    let said = errors(cx, &scene);
    assert!(said.iter().any(|line| line.contains(&format!("| {}", continue_with("Codex")))), "with no memory the cards' order is the order: {said:?}");
    // The window noted that Gemini was the agent used last in some project.
    cx.update(|cx| scene.ws.update(cx, |ws, _| assert!(ws.projects.agents.note(Path::new("/projects/alpha"), "gemini-cli"))));
    controls(cx, &scene);
    let said = errors(cx, &scene);
    assert!(said.iter().any(|line| line.contains(&format!("| {}", continue_with("Gemini CLI")))), "the one used last is offered first: {said:?}");
}

#[gpui_kit::test]
fn a_thread_that_has_said_nothing_has_no_button_on_its_line(cx: &mut TestAppContext) {
    let _store = no_accounts("limit-continue-empty");
    let scene = at_its_limit(cx, "limit-continue-empty", "Claude Code", &THREE, false, false);
    let seen = controls(cx, &scene);
    // There is no question to ask again and nothing to carry: the Thread has no retry, and the line offers no way on of its own. The head's list
    // of agents is the way for a Thread like this one (it goes on with the new agent at once).
    assert!(!seen.contains("chat-limit-continue:"), "no message was said: nothing to continue:\n{seen}");
    assert!(!seen.contains("chat-retry:"), "{seen}");
}

#[gpui_kit::test]
fn a_thread_of_a_computer_keeps_the_retry(cx: &mut TestAppContext) {
    let _store = no_accounts("limit-continue-computer");
    let scene = at_its_limit(cx, "limit-continue-computer", "Claude Code", &THREE, true, true);
    let seen = controls(cx, &scene);
    assert!(!seen.contains("chat-limit-continue:"), "the agents of this computer's list are not looked into from another computer's Thread:\n{seen}");
    assert!(seen.contains("chat-retry:"), "{seen}");
    assert!(cx.update(|cx| scene.ws.read(cx).continue_choice_for(PANE, cx)).is_none(), "the window gives no agent to a Thread of a Computer");
}

#[gpui_kit::test]
fn a_second_window_that_went_on_first_leaves_the_late_press_with_nothing_to_do(cx: &mut TestAppContext) {
    let _store = no_accounts("limit-continue-late");
    let scene = at_its_limit(cx, "limit-continue-late", "Claude Code", &THREE, false, true);
    assert!(controls(cx, &scene).contains("chat-limit-continue:"));
    // What the server tells this window once another window took the Thread to Codex: the session of the new agent, from its beginning.
    let pointer = crate::handoff::first_prompt("Claude Code", "/work", crate::handoff::Where::File(Path::new("/data/handoffs/claude-code-to-codex.md")));
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::Reset,
                    Event::Hello { who: "Codex".into(), cwd: String::new(), ready: true, session: None },
                    Event::User { text: pointer.clone(), queued: false, files: Vec::new() },
                    Event::Said { text: "Carrying on.".into(), fresh: true },
                ],
                cx,
            );
        });
    });
    let seen = controls(cx, &scene);
    assert!(!seen.contains("chat-limit-continue:") && !seen.contains("chat-retry:"), "the Thread is with Codex now: no card is left of the limit:\n{seen}");
    // A press that was already on its way finds the Thread with the agent it was to go on with.
    let before = thread_now(cx, &scene);
    cx.update_window(scene.handle, |_, window, cx| scene.ws.update(cx, |ws, cx| ws.pick_agent(PANE, "codex", false, window, cx))).unwrap();
    settle(cx, scene.handle);
    let after = thread_now(cx, &scene);
    assert_eq!((before.0, before.1.len()), (after.0, after.1.len()), "the Thread is not taken twice");
    assert!(cx.update(|cx| scene.ws.read(cx).panes[&PANE].note.is_none()), "and nothing is said of it");
}

#[gpui_kit::test]
fn a_family_of_emoji_in_the_old_messages_comes_through_the_switch_whole_and_no_agent_can_be_named_with_one(cx: &mut TestAppContext) {
    use unicode_segmentation::UnicodeSegmentation as _;
    const FAMILY: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    // The note of a switch names the agent, and the catalogue takes letters, digits, spaces and - _ . ( ) + in a name and nothing else: an entry
    // with a family in its name is no agent, so the note can never hold one and there is no cut of it to tear.
    assert!(catalogue::check_name(&format!("Codex {FAMILY}")).is_err(), "a name with a family of emoji is refused");
    let _store = no_accounts("limit-continue-family");
    // What the person wrote before the limit ends on a family.
    let written = format!("{} {FAMILY}", "word ".repeat(80));
    let scene = at_its_limit_after(cx, "limit-continue-family", "Claude Code", &THREE, false, Some(&written));
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-limit-continue:"), "the newest limit line offers the way on:\n{seen}");
    cx.update_window(scene.handle, |_, window, cx| scene.ws.update(cx, |ws, cx| ws.pick_agent(PANE, "codex", false, window, cx))).unwrap();
    settle(cx, scene.handle);
    settle(cx, scene.handle);
    let (_, rows) = thread_now(cx, &scene);
    let kept = rows
        .iter()
        .find_map(|item| match item {
            Item::User { text, .. } if text.starts_with("word ") => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the old message is still in the Thread: {rows:?}"));
    assert_eq!(kept, written, "the message is whole after the switch");
    assert_eq!(kept.graphemes(true).next_back(), Some(FAMILY), "the family is the last cluster of it, one and not four faces");
    let note = rows
        .iter()
        .find_map(|item| match item {
            Item::Note { text, bad: false } if text.starts_with("Continued with ") => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the note of the switch is there: {rows:?}"));
    assert!(note.starts_with("Continued with Codex \u{b7} "), "the note names the agent the Thread went on with: {note}");
}
