//! What a Manager's agent is told of a helper whose line ended before the agent in it said a word (`night_manager_helpers_hostile`): a program that is not installed,
//! an adapter that failed, a Thread that came back to its shell. `agent start` with a prompt returns at once since b1634 (the prompt goes with the start in a file,
//! `prompt_goes_with_the_start`), so the start call no longer hears a start that failed, and the helper is a pane whose shell is in front again with no status: no
//! `Working` for the watch of the quiet (`server_quiet`), no word for the ending of one that was at work (`server_ends`), and a Manager that waits to be woken was
//! never woken. The words are the ending's own: one line, with what is left to do.
//!
//! What the rest of the window says of such a helper is the same fact and is pinned here too: the row of the bar and of the feed of its Manager says `Ended` (not
//! `Started` for as long as the pane stands), and a `cursio wait` on it returns (a prompt that a theme draws is none to the reading of the screen, and the wake of
//! the Manager is held back while it waits, so a wait that never returned left it deaf and waiting for ever), and so is the count of helpers at work that the rail of
//! the Manager shows (`1 subagent`: it stayed for as long as the Manager stood, over helpers that were long gone).
//!
//! The panes are the server's test panes (no program, no terminal); the stamps that `watch_panes` and the input thread leave are put by hand, as
//! `server_ended_unheard_tests` puts them.

use super::*;
use crate::testkit::scratch;
use crate::wire::SubagentWake;

/// Pane numbers key stores that every test of the binary shares, so these are unusual, and each test has its own.
const TOLD: u32 = 8830;
const NOT_TOLD: u32 = 8840;
const CLOSED: u32 = 8850;
const WAITED: u32 = 8860;
const FEED: u32 = 8870;
const COUNT: u32 = 8880;

/// A Manager (pane `manager`, a Thread's or a Terminal's), and its helper (the pane after it) whose line named an agent, was typed, and was over the grace later with
/// the shell at its prompt: an agent that never spoke and is gone. What the Manager is typed from now on is the keyboard.
fn seat(server: &Server, thread: bool, manager: u32) -> (u32, mpsc::Receiver<Vec<u8>>) {
    let keyboard = server.add_test_pane(manager, None, if thread { "cursio" } else { "claude" }, thread.then_some("claude"));
    server.say_test_pane(manager, AgentState::Done, Some("claude"), None);
    let helper = manager + 1;
    let _typed = server.add_test_pane(helper, Some(manager), "zsh", None);
    let pane = server.pane(helper).expect("the helper");
    {
        let mut inner = lock(&pane.inner);
        inner.name = Some("builder".into());
        let typed = Instant::now();
        inner.start_typed_at = Some(typed);
        inner.shell_in_front_at = Some(typed + START_GRACE);
        inner.shell_idle_at = Some(typed + START_GRACE);
        inner.unstarted = ends::Unstarted::Owed;
    }
    while keyboard.try_recv().is_ok() {}
    (helper, keyboard)
}

/// What a Manager's agent was given since the last look, one string for each thing: for a Thread the report that its model reads, for a Terminal what
/// was typed to it.
fn heard(keyboard: &mpsc::Receiver<Vec<u8>>, thread: bool) -> Vec<String> {
    if thread {
        let mut decoder = crate::ttyio::Decoder::default();
        let mut told: Vec<SubagentWake> = Vec::new();
        while let Ok(chunk) = keyboard.try_recv() {
            for key in decoder.feed(&chunk) {
                if let crate::ttyio::Key::Chat(json) = key
                    && let Ok(crate::chat::Input::SubagentWake(wake)) = serde_json::from_str(&json)
                    && (wake.state != AgentState::Working || wake.report.is_some())
                {
                    told.push(wake);
                }
            }
        }
        return told.into_iter().map(|wake| wake.report.unwrap_or_default()).collect();
    }
    let text: String = keyboard.try_iter().map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).collect();
    let text = text.trim_end().to_string();
    if text.is_empty() { Vec::new() } else { vec![text] }
}

#[test]
fn a_helper_whose_line_ended_before_its_agent_said_a_word_is_told_to_each_kind_of_manager_in_one_line_and_once() {
    // Twice for each kind of Manager: the shell of the helper is back at its prompt (the program of the line ended), and the pane's own program ended.
    for (thread, exits) in [(true, false), (false, false), (true, true), (false, true)] {
        let server = Server::new_test_server();
        server.remember_in(&scratch::fresh("helper-unstarted"));
        let (helper, keyboard) = seat(&server, thread, TOLD + u32::from(exits) * 2);
        let pane = server.pane(helper).expect("the helper");
        if exits {
            let mut inner = lock(&pane.inner);
            inner.exited = Some(127);
            inner.shell_in_front_at = None;
            inner.shell_idle_at = None;
        }
        // The look of the watch decides once, and the part that comes after the grace tells.
        assert!(lock(&pane.inner).unstarted_to_tell(), "thread {thread}, exits {exits}: a line that is over and an agent that never spoke is owed to the Manager");
        assert!(!lock(&pane.inner).unstarted_to_tell(), "thread {thread}, exits {exits}: and only once, whatever the next looks find");
        server.tell_unstarted_now(&pane);
        assert_eq!(
            heard(&keyboard, thread),
            vec![format!("[cursio] pane {helper} (builder) ended without a word: the program it was started with is over and it never said anything (read what it printed: cursio read {helper})")],
            "thread {thread}, exits {exits}"
        );
        server.tell_unstarted_now(&pane);
        assert!(heard(&keyboard, thread).is_empty(), "thread {thread}, exits {exits}: said again by a second telling");
    }
}

#[test]
fn a_command_that_ends_an_agent_that_spoke_and_a_line_that_is_not_over_are_not_told_as_helpers_that_never_began() {
    let server = Server::new_test_server();
    server.remember_in(&scratch::fresh("helper-unstarted-not"));
    let (helper, keyboard) = seat(&server, false, NOT_TOLD);
    let pane = server.pane(helper).expect("the helper");
    // A line that named no agent (`cargo test` in a pane the Manager opened): its end is the command's, and the pane is no helper that failed to start.
    lock(&pane.inner).unstarted = ends::Unstarted::Not;
    assert!(!lock(&pane.inner).unstarted_to_tell());
    // The shell was found at its prompt a hair before the grace: the moment between the line arriving and the program starting proves nothing.
    {
        let mut inner = lock(&pane.inner);
        let typed = inner.start_typed_at.expect("a line was typed");
        inner.unstarted = ends::Unstarted::Owed;
        inner.shell_in_front_at = Some(typed + START_GRACE - Duration::from_millis(1));
        inner.shell_idle_at = Some(typed + START_GRACE - Duration::from_millis(1));
    }
    assert!(!lock(&pane.inner).unstarted_to_tell(), "a look a hair sooner proves nothing");
    // The grace is over, and the agent is owed: it is told, unless it spoke in the time between the look and the telling.
    {
        let mut inner = lock(&pane.inner);
        let typed = inner.start_typed_at.expect("a line was typed");
        inner.shell_in_front_at = Some(typed + START_GRACE);
        inner.shell_idle_at = Some(typed + START_GRACE);
    }
    assert!(lock(&pane.inner).unstarted_to_tell());
    server.say_test_pane(helper, AgentState::Working, Some("claude"), None);
    while keyboard.try_recv().is_ok() {}
    server.tell_unstarted_now(&pane);
    assert!(heard(&keyboard, false).is_empty(), "it spoke in the grace");
    // An agent that spoke before is not owed anything: what ends it is told by its own words (`server_ends`).
    lock(&pane.inner).unstarted = ends::Unstarted::Owed;
    assert!(!lock(&pane.inner).unstarted_to_tell(), "it has spoken");
}

#[test]
fn a_helper_that_was_closed_in_the_grace_is_told_by_nobody_twice() {
    for thread in [true, false] {
        let server = Server::new_test_server();
        server.remember_in(&scratch::fresh("helper-unstarted-closed"));
        let (helper, keyboard) = seat(&server, thread, CLOSED);
        let pane = server.pane(helper).expect("the helper");
        assert!(lock(&pane.inner).unstarted_to_tell());
        // The start call of the Manager (`wait_until_up_from`) heard of it and closed the pane itself: what is told after the grace says nothing.
        lock(&pane.inner).exited = Some(0);
        assert!(server.close_one(helper));
        while keyboard.try_recv().is_ok() {}
        server.tell_unstarted_now(&pane);
        assert!(heard(&keyboard, thread).is_empty(), "thread {thread}: the pane is gone");
    }
}

#[test]
fn a_wait_on_a_helper_that_is_gone_returns_whatever_prompt_its_shell_draws() {
    use crate::control::{WaitState, evaluate_wait_panes};
    let wanted = [WaitState::Idle, WaitState::Blocked, WaitState::Exited, WaitState::Stalled];
    let server = Server::new_test_server();
    server.remember_in(&scratch::fresh("helper-unstarted-wait"));
    // The program of its line is over and nothing on the screen says it is at a prompt (the test pane has no screen at all, as a theme's prompt reads).
    let (gone, _keyboard) = seat(&server, false, WAITED);
    let explained = server.explain(Some(gone)).expect("explained");
    assert_eq!(explained[0].screen_prompt_match, None, "nothing on the screen tells the prompt");
    assert_eq!(explained[0].state, Some(AgentState::Done), "its program is over, as the cap reads it");
    assert_eq!(explained[0].message.as_deref(), Some("its program ended and its shell is back"), "and the wait says why");
    let hit = evaluate_wait_panes(&[gone], &explained, &wanted, true, 120.0);
    assert!(matches!(hit, Some((pane, WaitState::Idle, _)) if pane == gone), "the wait returns: {hit:?}");
    // A helper whose program still runs (the shell was never found at its prompt after the line) is no end: the wait goes on.
    let running = gone + 1;
    let _typed = server.add_test_pane(running, Some(WAITED), "zsh", None);
    {
        let pane = server.pane(running).expect("the running helper");
        let mut inner = lock(&pane.inner);
        inner.start_typed_at = Some(Instant::now());
        inner.unstarted = ends::Unstarted::Owed;
    }
    let explained = server.explain(Some(running)).expect("explained");
    assert_eq!((explained[0].state, explained[0].message.clone()), (None, None), "a program that runs says nothing yet");
    assert!(evaluate_wait_panes(&[running], &explained, &wanted, true, 120.0).is_none(), "the wait on it goes on");
}

#[test]
fn the_row_of_a_helper_whose_program_ended_with_its_shell_back_says_ended_to_its_manager() {
    for (at, ending) in [(FEED, ends::Ending::Unstarted), (FEED + 2, ends::Ending::Back)] {
        let server = Server::new_test_server();
        server.remember_in(&scratch::fresh("helper-unstarted-feed"));
        let (helper, _keyboard) = seat(&server, true, at);
        let pane = server.pane(helper).expect("the helper");
        // What the Manager's feed says of it while it runs is what it began with: `Started`.
        server.note_feed(at, helper, "builder", FeedKind::Started, None, None);
        assert_eq!(server.feed_of(at).first().map(|line| (line.pane, line.kind)), Some((helper, FeedKind::Started)));
        server.tell_ending(&pane, ends::Was { who: "builder".into(), last: None }, ending, Instant::now());
        assert_eq!(
            server.feed_of(at).first().map(|line| (line.pane, line.kind)),
            Some((helper, FeedKind::Ended)),
            "{ending:?}: the row of a helper that is over says so, and not `Started`"
        );
    }
}

#[test]
fn a_manager_no_longer_counts_a_helper_at_work_whose_program_ended_whichever_way() {
    for (at, ending) in [(COUNT, ends::Ending::Back), (COUNT + 2, ends::Ending::Unstarted), (COUNT + 4, ends::Ending::Exited(1))] {
        let server = Server::new_test_server();
        server.remember_in(&scratch::fresh("helper-unstarted-count"));
        let (helper, _keyboard) = seat(&server, true, at);
        let (manager, pane) = (server.pane(at).expect("the Manager"), server.pane(helper).expect("the helper"));
        let at_work = |manager: &Pane| lock(&manager.inner).status.as_ref().map_or(0, |status| status.subagents.iter().filter(|sub| !sub.done).count());
        // The helper said that it was at work, as its hooks do: the Manager counts it.
        let working = SubagentNote { id: format!("pane-{helper}"), name: Some("builder".into()), task: None, activity: Some("Writing the page".into()), done: false };
        {
            let mut inner = lock(&manager.inner);
            server.apply_helper(&manager, &mut inner, &working);
        }
        assert_eq!(at_work(&manager), 1, "{ending:?}: the helper said that it was at work");
        server.tell_ending(&pane, ends::Was { who: "builder".into(), last: None }, ending, Instant::now());
        assert_eq!(at_work(&manager), 0, "{ending:?}: its program is over, and the Manager that counted it at work counts it no more");
    }
}
