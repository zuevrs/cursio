//! What the window says a session can do from a message (`chat_branch`), in a window that has a Thread in a pane: for an agent that says it forks and rewinds (full), one that says nothing of
//! either (partial) and one whose session is not up (unavailable); over a switch of the agent while the one it goes on with is available; and over a program that begins again.
//!
//! Nothing here starts an agent: the catalogue is the test's own (`sh` is a program that is here) and each Thread is told what a session would tell it. The tests print a line for each state they look
//! at (`cargo test ... -- --nocapture`), which is the trace of what each session offers.

use super::super::across_window_tests::{PANE, after_a_turn, comes_up, go_on_with, hear};
use super::super::limit_continue_window_tests::{Scene, no_accounts};
use super::*;
use crate::chat::{Event, How, Item};
use crate::chat_branch::{Refusal, Way, Ways};
use crate::chat_msgs::{Action, Now, actions};
use gpui_kit::TestAppContext;

fn word(way: Result<Way, Refusal>) -> &'static str {
    match way {
        Ok(Way::Itself) => "itself",
        Ok(Way::AtAMessage) => "at a message",
        Ok(Way::Summary) => "summary",
        Err(Refusal::NotUp) => "not up",
        Err(Refusal::AtWork) => "at work",
        Err(Refusal::NoProgram) => "no program",
    }
}

/// What the Thread in a pane offers from a message: whether `Fork from here` is under its first answer and `Go back to here` is under its first message, as the strip draws them (the
/// buttons that the conversation alone offers, less what the window says the session cannot do), and the ways that the window says, one line for the trace.
struct Offer {
    fork: bool,
    back: bool,
    ways: Option<Ways>,
    line: String,
}

fn trace(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, state: &str) -> Offer {
    cx.update(|cx| {
        let ws = scene.ws.read(cx);
        let terminal = ws.panes[&pane].terminal.read(cx);
        let log = terminal.chat().expect("a Thread");
        let user = log.items.iter().position(|item| matches!(item, Item::User { .. }));
        let answer = log.items.iter().position(|item| matches!(item, Item::Said(_)));
        let view = ws.panes[&pane].chat.clone().expect("the view of the Thread");
        let ways = |ix: Option<usize>| view.read(cx).ways_at(ix.unwrap_or(0), cx);
        let (back_ways, fork_ways) = (ways(user), ways(answer));
        // The strip offers what the conversation alone offers, and takes away what the window says the session cannot do (`chat_ui::cards::strip_facts`).
        let now = Now::of(log);
        let offers = |ix: Option<usize>, ways: Option<Ways>, action: Action| {
            let Some(item) = ix.and_then(|ix| log.items.get(ix)) else { return false };
            let said_so = actions(item, false, now).contains(&action);
            said_so && ways.is_none_or(|ways| if action == Action::Fork { ways.fork.is_ok() } else { ways.back.is_ok() })
        };
        let (fork, back) = (offers(answer, fork_ways, Action::Fork), offers(user, back_ways, Action::Revert));
        let menu: Vec<String> = ws.carry_lines(pane, cx).into_iter().map(|(label, ..)| label).collect();
        let line = format!(
            "{state}: ready={} over={} said it forks={} said it rewinds={} | from his message: {} ({}) | from the answer: {} ({}) | menu {:?}{}",
            log.ready,
            log.over,
            log.can_fork,
            log.can_rewind,
            if back { "Go back offered" } else { "Go back not offered" },
            back_ways.map_or("no word of the window", |ways| word(ways.back)),
            if fork { "Fork offered" } else { "Fork not offered" },
            fork_ways.map_or("no word of the window", |ways| word(ways.fork)),
            menu,
            if ws.carry_forks_by_summary(pane, cx) { " (the menu's fork is from a summary)" } else { "" },
        );
        println!("TRACE {line}");
        Offer { fork, back, ways: fork_ways.zip(back_ways).map(|(fork, back)| Ways { fork: fork.fork, back: back.back }), line }
    })
}

#[gpui_kit::test]
fn a_full_a_partial_and_an_unavailable_session_are_each_offered_what_it_can_do(cx: &mut TestAppContext) {
    // Full: the agent says it forks its session and takes it back. Both moves are its own.
    let _store = no_accounts("branch-full");
    let scene = after_a_turn(cx, "branch-full", How::Fine, "full");
    hear(cx, &scene, PANE, &[Event::Forkable { can: true }, Event::Rewindable { can: true }]);
    let full = trace(cx, &scene, PANE, "full");
    assert_eq!((full.fork, full.back), (true, true), "{}", full.line);
    assert_eq!(full.ways.map(|ways| (ways.fork, ways.back)), Some((Ok(Way::Itself), Ok(Way::Itself))), "the fork from the last answer and the way back are the agent's own: {}", full.line);
    assert!(cx.update(|cx| !scene.ws.read(cx).carry_forks_by_summary(PANE, cx)), "the menu's Fork this session is the agent's own");

    // Partial: it says nothing of forking or rewinding. The strip offers no fork under its answers, as it never did; what the window can still do is a summary, and says so.
    hear(cx, &scene, PANE, &[Event::Forkable { can: false }, Event::Rewindable { can: false }]);
    let partial = trace(cx, &scene, PANE, "partial");
    assert_eq!((partial.fork, partial.back), (false, true), "{}", partial.line);
    assert_eq!(partial.ways.map(|ways| (ways.fork, ways.back)), Some((Ok(Way::Summary), Ok(Way::Summary))), "{}", partial.line);
    assert!(cx.update(|cx| scene.ws.read(cx).carry_forks_by_summary(PANE, cx)), "the menu's Fork this session begins from a summary");

    // Unavailable: its program began again and is not up. Whatever it said before is no word of the one that comes.
    hear(cx, &scene, PANE, &[Event::Forkable { can: true }, Event::Rewindable { can: true }]);
    let again = trace(cx, &scene, PANE, "said it forks and rewinds");
    assert_eq!((again.fork, again.back), (true, true), "{}", again.line);
    let cwd = scene._home.project().to_string_lossy().into_owned();
    hear(cx, &scene, PANE, &[Event::Hello { who: "Claude Code".into(), cwd, ready: false, session: Some("branch-full-claude".into()) }]);
    let down = trace(cx, &scene, PANE, "unavailable (the program is starting)");
    assert_eq!((down.fork, down.back), (false, false), "{}", down.line);
    assert!(down.ways.is_none_or(|ways| ways.fork == Err(Refusal::NotUp) && ways.back == Err(Refusal::NotUp)), "{}", down.line);
    assert!(cx.update(|cx| scene.ws.read(cx).carry_forks_by_summary(PANE, cx)), "and the agent's own fork is not what the menu would use");
}

#[gpui_kit::test]
fn a_thread_that_goes_on_with_another_agent_is_offered_what_the_new_agent_says_and_nothing_it_was_left_with(cx: &mut TestAppContext) {
    // The Thread is with an agent that forks and rewinds, and ended a turn well: both moves are its own.
    let _store = no_accounts("branch-switch");
    let scene = after_a_turn(cx, "branch-switch", How::Fine, "switch");
    hear(cx, &scene, PANE, &[Event::Forkable { can: true }, Event::Rewindable { can: true }]);
    let before = trace(cx, &scene, PANE, "before the switch, Claude Code");
    assert_eq!((before.fork, before.back), (true, true), "{}", before.line);

    // The Thread goes on with another agent that is here, in its pane: a new program, and a log that has said nothing of what it can do.
    let pane = go_on_with(cx, &scene, "codex");
    let new = trace(cx, &scene, pane, "after the switch, Codex, not up yet");
    assert_eq!((new.fork, new.back), (false, false), "nothing is inherited from the agent it left: {}", new.line);

    // It comes up and says nothing of forking: the way back is a summary, and there is no fork of the agent's own to offer under an answer.
    comes_up(cx, &scene, pane, "Codex", "codex-session");
    let up = trace(cx, &scene, pane, "after the switch, Codex, up and said nothing of forking");
    assert_eq!((up.fork, up.back), (false, true), "{}", up.line);
    assert_eq!(up.ways.map(|ways| ways.back), Some(Ok(Way::Summary)), "{}", up.line);

    // It says it forks: the fork is offered under the answer, but that answer is the one it was left with. Codex's session was told the Thread in a brief and does not hold it, so the fork is from a summary and
    // says so, in the strip and in the menu (it was the agent's own before: the last answer of a Thread was taken to be the session's whatever agent said it). Going back is a summary as well (it said nothing of rewinding).
    hear(cx, &scene, pane, &[Event::Forkable { can: true }]);
    let forks = trace(cx, &scene, pane, "after the switch, Codex, says it forks");
    assert_eq!((forks.fork, forks.back), (true, true), "{}", forks.line);
    assert_eq!(forks.ways.map(|ways| (ways.fork, ways.back)), Some((Ok(Way::Summary), Ok(Way::Summary))), "{}", forks.line);
    assert!(cx.update(|cx| scene.ws.read(cx).carry_forks_by_summary(pane, cx)), "the menu's Fork this session begins from a summary as well: {}", forks.line);

    // Codex answers a turn of its own: the last answer is its own now, and the fork of the whole session is its own again.
    let turn = [
        Event::User { text: "and 5 times 5".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "25".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    hear(cx, &scene, pane, &turn);
    let last = cx.update(|cx| {
        let ws = scene.ws.read(cx);
        let log = ws.panes[&pane].terminal.read(cx).chat().expect("a Thread");
        let at = log.items.iter().rposition(|item| matches!(item, Item::Said(_))).expect("an answer");
        ws.panes[&pane].chat.clone().expect("the view of the Thread").read(cx).ways_at(at, cx).map(|ways| ways.fork)
    });
    assert_eq!(last, Some(Ok(Way::Itself)), "Codex said the last answer: its session holds it");
    assert!(cx.update(|cx| !scene.ws.read(cx).carry_forks_by_summary(pane, cx)), "and the menu's fork is the agent's own");
}

#[gpui_kit::test]
fn an_account_that_moved_under_the_thread_leaves_the_summary_in_the_strip_and_the_menu_until_the_account_comes_back(cx: &mut TestAppContext) {
    // Two accounts of Claude Code that are made up, in a store of the test's own: the Thread was begun on the first, which is in use.
    let store = crate::testkit::scratch::fresh("branch-account");
    let _in_use = crate::testkit::accounts::accounts_dir_for_test(&store);
    let now = crate::limits::now();
    for name in ["first", "second"] {
        crate::accounts::add_in(&store, Product::Claude, name, now).unwrap();
    }
    crate::accounts::use_profile_in(&store, Product::Claude, "first", now).unwrap();
    let scene = after_a_turn(cx, "branch-account", How::Fine, "account");
    hear(cx, &scene, PANE, &[super::super::limit_near_window_tests::declared_on("first"), Event::Forkable { can: true }, Event::Rewindable { can: false }]);
    let began = trace(cx, &scene, PANE, "the account the Thread began on is in use");
    assert_eq!(began.ways.map(|ways| ways.fork), Some(Ok(Way::Itself)), "{}", began.line);
    assert!(cx.update(|cx| !scene.ws.read(cx).carry_forks_by_summary(PANE, cx)), "the menu's Fork this session is the agent's own");

    // The person turns to the second account: the next message begins the agent again, in a new session, and the fork of the session it has now would be asked under the other account.
    crate::accounts::use_profile_in(&store, Product::Claude, "second", now).unwrap();
    forget_accounts_seen();
    let moved = trace(cx, &scene, PANE, "another account is in use");
    assert_eq!((moved.fork, moved.back), (true, true), "the moves are still offered: {}", moved.line);
    assert_eq!(moved.ways.map(|ways| (ways.fork, ways.back)), Some((Ok(Way::Summary), Ok(Way::Summary))), "{}", moved.line);
    assert!(cx.update(|cx| scene.ws.read(cx).carry_forks_by_summary(PANE, cx)), "the menu's fork is from a summary as well: {}", moved.line);

    // The first account is in use again: the session is the one in use, and the fork is its own.
    crate::accounts::use_profile_in(&store, Product::Claude, "first", now).unwrap();
    forget_accounts_seen();
    let back = trace(cx, &scene, PANE, "the first account is in use again");
    assert_eq!(back.ways.map(|ways| ways.fork), Some(Ok(Way::Itself)), "{}", back.line);
    assert!(cx.update(|cx| !scene.ws.read(cx).carry_forks_by_summary(PANE, cx)), "the menu's fork is the agent's own again");
}

#[gpui_kit::test]
fn the_rewind_in_place_is_not_taken_for_a_program_that_is_not_up(cx: &mut TestAppContext) {
    // `Go back to here` asks the window for `rewind_in_place_inputs` before it starts the agent again: a program that said it rewinds and began again over the same rows has said nothing yet.
    let _store = no_accounts("branch-rewind");
    let scene = after_a_turn(cx, "branch-rewind", How::Fine, "rewind");
    hear(cx, &scene, PANE, &[Event::Rewindable { can: true }]);
    let cwd = scene._home.project().to_string_lossy().into_owned();
    hear(cx, &scene, PANE, &[Event::Hello { who: "Claude Code".into(), cwd, ready: false, session: Some("branch-rewind-claude".into()) }]);
    let in_place = cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&PANE].terminal.read(cx);
        let log = terminal.chat().expect("a Thread");
        println!("TRACE the log of a program that is not up: said it rewinds={} ready={}", log.can_rewind, log.ready);
        rewind_in_place_inputs(log, 0, &None)
    });
    assert_eq!(in_place, None, "a program that is not up is started again, not told to take a session back that it has not opened");
}
