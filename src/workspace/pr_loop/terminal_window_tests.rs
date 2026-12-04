//! How the loop reads an agent in a Terminal pane, in a window (build143 t3): the states it stands in, the box with words and without, a key pressed a
//! moment ago and long ago, and what the agent may do moving between the switch and the send. Every fact is made up: a stand-in screen is put in the
//! pane (the screens in `vendors/fixtures` are what Claude Code and Codex draw, written by hand), a status says what the agent's hooks said, and
//! `terminal_agent::set_test_words` says what the agent under the pane's shell was started with, because the process table is never read in a test.
//! No program is started, and what the loop would type is the pane's `written_bytes`, which each test reads.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::wire::{AgentState, PaneStatus};
#[cfg(unix)]
use crate::workspace::pr_loop::terminal_agent;

#[cfg(unix)]
pub(super) const CLAUDE_EMPTY: &str = include_str!("../../vendors/fixtures/draft_claude_empty.txt");
#[cfg(unix)]
const CLAUDE_PLACEHOLDER: &str = include_str!("../../vendors/fixtures/draft_claude_placeholder.txt");
#[cfg(unix)]
pub(super) const CLAUDE_WORDS: &str = include_str!("../../vendors/fixtures/draft_claude_words.txt");
#[cfg(unix)]
const CLAUDE_PASTED: &str = include_str!("../../vendors/fixtures/draft_claude_pasted.txt");
#[cfg(unix)]
pub(super) const CLAUDE_PERMISSION: &str = include_str!("../../vendors/fixtures/draft_claude_permission.txt");
#[cfg(unix)]
const CODEX_PLACEHOLDER: &str = include_str!("../../vendors/fixtures/draft_codex_placeholder.txt");
#[cfg(unix)]
const CODEX_WORDS: &str = include_str!("../../vendors/fixtures/draft_codex_words.txt");

/// A window with `program` in its one pane, started as `words` say (a made-up start line), and `screen` on it.
#[cfg(unix)]
pub(super) fn agent_in_its_screen(cx: &mut TestAppContext, repo: &Path, program: &'static str, words: &[&str], screen: &str) -> Scene {
    let scene = seated(cx, repo, Seat::Terminal(Some(program)));
    terminal_agent::set_test_words(PANE, Some(words));
    show(cx, &scene, screen);
    scene
}

/// Claude Code in its own screen, started with nothing else, at its empty box.
#[cfg(unix)]
fn claude_at_its_box(cx: &mut TestAppContext, repo: &Path) -> Scene {
    agent_in_its_screen(cx, repo, "claude", &["claude"], CLAUDE_EMPTY)
}

/// What the pane's screen shows: a picture of it as the server sends one. The picture does not clear what was there, so it is put after a clear.
#[cfg(unix)]
pub(super) fn show(cx: &mut TestAppContext, scene: &Scene, screen: &str) {
    let picture = format!("\x1b[2J\x1b[H{}", screen.trim_end().replace('\n', "\r\n"));
    cx.update(|cx| {
        let terminal = scene.workspace.read(cx).panes[&PANE].terminal.clone();
        let (cols, rows, _, _) = terminal.read(cx).dimensions();
        assert!(cols >= 76 && rows >= 12, "the stand-in screens are 76 columns wide and a dozen rows high, the pane is {cols} by {rows}");
        terminal.read(cx).first_screen_for_test(picture.as_bytes());
    });
}

/// What the agent's hooks last said of how it is, as the rail reads it (none: they said nothing).
#[cfg(unix)]
pub(super) fn hooks_say(cx: &mut TestAppContext, scene: &Scene, state: Option<AgentState>) {
    let said = state.map(|state| PaneStatus { state, message: None, serial: 1, task: None, activity: None, agent: None, subagents: Vec::new(), session: None, doing: None });
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.status = said)));
}

/// A key that a person pressed in the pane `ago` ago.
#[cfg(unix)]
pub(super) fn key_pressed(cx: &mut TestAppContext, scene: &Scene, ago: Duration) {
    cx.update(|cx| scene.workspace.read(cx).panes[&PANE].terminal.read(cx).typed_for_test(ago));
}

/// What the loop would keep as the agent's power at the switch.
#[cfg(unix)]
fn power_now(cx: &mut TestAppContext, scene: &Scene) -> Option<Power> {
    cx.update(|cx| scene.workspace.read(cx).loop_power_of(PANE, cx))
}

/// What the loop reads of the pane now, with the power it kept and when it last sent (none: never).
#[cfg(unix)]
fn stands(cx: &mut TestAppContext, scene: &Scene, kept: Option<&Power>, own: Option<Duration>) -> (Agent, Typing) {
    let sent = own.and_then(|ago| Instant::now().checked_sub(ago));
    cx.update(|cx| scene.workspace.read(cx).loop_agent_of(Some(PANE), kept, sent, cx))
}

#[cfg(unix)]
pub(super) fn typed(cx: &mut TestAppContext, scene: &Scene) -> Vec<Vec<u8>> {
    cx.update(|cx| scene.workspace.read(cx).panes[&PANE].terminal.read(cx).written_bytes())
}

/// The loop looks at the folder once more, as the timer or a poll would have it do.
#[cfg(unix)]
pub(super) fn looks_again(cx: &mut TestAppContext, scene: &Scene, root: &Path) {
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.loop_look(root, cx)));
    cx.run_until_parked();
}

// ---- how the agent stands -------------------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_in_its_own_screen_is_read_by_how_it_stands_at_rest_at_work_and_asking(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("term_stands"), project("term_stands"));
    let scene = claude_at_its_box(cx, &repo);
    let kept = power_now(cx, &scene);
    assert!(kept.is_some(), "a start line of the program alone says what it may do: it asks for everything");

    // At its box, having said nothing: at rest, and nobody is writing.
    assert_eq!(stands(cx, &scene, kept.as_ref(), None), (Agent::Idle, Typing::No));
    // Its hooks say that it is done: at rest as well.
    hooks_say(cx, &scene, Some(AgentState::Done));
    assert_eq!(stands(cx, &scene, kept.as_ref(), None), (Agent::Idle, Typing::No));
    // At work, or asking for the person's answer: busy, and the loop never interrupts.
    hooks_say(cx, &scene, Some(AgentState::Working));
    assert_eq!(stands(cx, &scene, kept.as_ref(), None).0, Agent::Busy, "at work");
    hooks_say(cx, &scene, Some(AgentState::Waiting));
    assert_eq!(stands(cx, &scene, kept.as_ref(), None).0, Agent::Busy, "asking");
    // A turn that ended on an error is at its prompt, as the server's guard has it.
    hooks_say(cx, &scene, Some(AgentState::Error));
    assert_eq!(stands(cx, &scene, kept.as_ref(), None).0, Agent::Idle, "a turn that failed is over");
    terminal_agent::set_test_words(PANE, None);
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_menu_or_a_permission_card_on_the_screen_is_a_question_and_the_agent_is_busy_whatever_its_hooks_say(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("term_menu"), project("term_menu"));
    let scene = claude_at_its_box(cx, &repo);
    let kept = power_now(cx, &scene);
    hooks_say(cx, &scene, Some(AgentState::Done));
    assert_eq!(stands(cx, &scene, kept.as_ref(), None), (Agent::Idle, Typing::No), "at its box first");

    // Its hooks have said done and the card is on its screen: the loop does not type an answer to it, nor over it.
    show(cx, &scene, CLAUDE_PERMISSION);
    let (agent, typing) = stands(cx, &scene, kept.as_ref(), None);
    assert_eq!(agent, Agent::Busy, "a question is never answered over");
    assert_eq!(typing, Typing::BoxUnread, "and the box is not on that screen to be read");
    terminal_agent::set_test_words(PANE, None);
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_pane_that_is_not_up_yet_is_waited_for_and_is_not_an_agent_that_is_gone(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("term_not_up"), project("term_not_up"));
    let scene = claude_at_its_box(cx, &repo);
    let kept = power_now(cx, &scene);
    // The pane is held for its place in a line of agents that start one after another.
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.panes[&PANE].terminal.update(cx, |terminal, cx| terminal.mark_resuming("Claude", None, true, cx))));
    let (agent, _) = stands(cx, &scene, kept.as_ref(), None);
    assert_eq!(agent, Agent::Busy);
    terminal_agent::set_test_words(PANE, None);
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_shell_in_front_is_an_agent_that_left_and_a_pane_that_ended_is_not_asked(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("term_left"), project("term_left"));
    let scene = claude_at_its_box(cx, &repo);
    let kept = power_now(cx, &scene);
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.process = Some("zsh".to_string()))));
    // The pane that the loop was given is asked as it is: what is typed into a shell would run, so the state says so.
    assert_eq!(stands(cx, &scene, kept.as_ref(), None), (Agent::Left, Typing::No));
    terminal_agent::set_test_words(PANE, None);
    let _ = fs::remove_dir_all(&repo);
}

// ---- the person ---------------------------------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[gpui_kit::test]
fn a_key_pressed_a_moment_ago_is_a_person_typing_and_one_pressed_a_minute_ago_is_not(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("term_keys"), project("term_keys"));
    let scene = claude_at_its_box(cx, &repo);
    let kept = power_now(cx, &scene);
    assert_eq!(stands(cx, &scene, kept.as_ref(), None), (Agent::Idle, Typing::No), "no key was pressed");

    key_pressed(cx, &scene, Duration::from_secs(3));
    assert_eq!(stands(cx, &scene, kept.as_ref(), None), (Agent::Idle, Typing::Pane), "3 seconds ago is inside the quiet time of the server (5)");
    key_pressed(cx, &scene, Duration::from_secs(60));
    assert_eq!(stands(cx, &scene, kept.as_ref(), None), (Agent::Idle, Typing::No), "a minute ago is over");

    // What the loop wrote itself, a paste and the Return after it, is not a person's: it sent 2 s ago and a key was written 1.9 s ago.
    key_pressed(cx, &scene, Duration::from_millis(1_900));
    assert_eq!(stands(cx, &scene, kept.as_ref(), Some(Duration::from_secs(2))), (Agent::Idle, Typing::No));
    // A key that came after that is.
    key_pressed(cx, &scene, Duration::from_millis(500));
    assert_eq!(stands(cx, &scene, kept.as_ref(), Some(Duration::from_secs(2))), (Agent::Idle, Typing::Pane));
    terminal_agent::set_test_words(PANE, None);
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_box_of_claude_code_is_read_with_words_without_words_and_where_it_cannot_be_read(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("term_box"), project("term_box"));
    let scene = claude_at_its_box(cx, &repo);
    let kept = power_now(cx, &scene);
    for (screen, wanted, what) in [
        (CLAUDE_EMPTY, Typing::No, "an empty box"),
        (CLAUDE_PLACEHOLDER, Typing::No, "the grey hint of an empty box is no words of the person's"),
        (CLAUDE_WORDS, Typing::Pane, "words the person has not sent"),
        (CLAUDE_PASTED, Typing::Pane, "a paste that the screen does not show whole"),
        ("$ ls\nsrc  Cargo.toml\n$", Typing::BoxUnread, "a screen with no box on it"),
    ] {
        show(cx, &scene, screen);
        assert_eq!(stands(cx, &scene, kept.as_ref(), None), (Agent::Idle, wanted), "{what}");
    }
    terminal_agent::set_test_words(PANE, None);
    let _ = fs::remove_dir_all(&repo);
}

/// Codex draws its box another way (no rules, a mark and hint lines under it) and has a reader of its own. One window for each test: a scene holds the
/// lock of the windows until it is dropped.
#[cfg(unix)]
#[gpui_kit::test]
fn the_box_of_codex_is_read_with_words_and_without(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("term_box_codex"), project("term_box_codex"));
    let scene = agent_in_its_screen(cx, &repo, "codex", &["codex"], CODEX_PLACEHOLDER);
    let kept = power_now(cx, &scene);
    assert!(kept.is_some(), "Codex's card says what it may do");
    assert_eq!(stands(cx, &scene, kept.as_ref(), None), (Agent::Idle, Typing::No), "an empty box");
    show(cx, &scene, CODEX_WORDS);
    assert_eq!(stands(cx, &scene, kept.as_ref(), None), (Agent::Idle, Typing::Pane), "words the person has not sent");
    terminal_agent::set_test_words(PANE, None);
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_whose_card_has_no_reader_of_its_box_is_one_whose_box_cannot_be_read(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("term_no_reader"), project("term_no_reader"));
    // Cursor Agent has a card with a power and no reader of its box (Gemini CLI was the one here until its real screens of 2026-12-04 were read, and it has one now): whatever its
    // screen shows, the loop cannot tell whether the person has words in it.
    let scene = agent_in_its_screen(cx, &repo, "cursor-agent", &["cursor-agent"], CLAUDE_WORDS);
    let kept = power_now(cx, &scene);
    assert!(kept.is_some(), "its power is known");
    assert_eq!(stands(cx, &scene, kept.as_ref(), None), (Agent::Idle, Typing::BoxUnread));
    // An empty box is no better: there is no reader to tell it from words.
    show(cx, &scene, CLAUDE_EMPTY);
    assert_eq!(stands(cx, &scene, kept.as_ref(), None), (Agent::Idle, Typing::BoxUnread));
    terminal_agent::set_test_words(PANE, None);
    let _ = fs::remove_dir_all(&repo);
}

// ---- what the agent may do ------------------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[gpui_kit::test]
fn what_the_agent_may_do_is_read_from_its_start_line_and_a_change_stops_it_whichever_way_it_goes(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("term_power"), project("term_power"));
    let scene = claude_at_its_box(cx, &repo);
    let kept = power_now(cx, &scene);
    assert_eq!(stands(cx, &scene, kept.as_ref(), None).0, Agent::Idle, "the same start line is the same power");

    terminal_agent::set_test_words(PANE, Some(&["claude", "--dangerously-skip-permissions"]));
    assert_eq!(stands(cx, &scene, kept.as_ref(), None).0, Agent::Changed, "from asking for everything to asking for nothing");
    // Mended to the NEW fact (build224): the start line of this scene, a plain `claude`, begins in `auto` since the adapter 0.101.0 and is `Edits`, the very level of
    // `--permission-mode acceptEdits`, so the step up that stood here is no step. A step up to `Edits` is read from a start in plan; one from the plain start is only to `Full`.
    terminal_agent::set_test_words(PANE, Some(&["claude", "--permission-mode", "acceptEdits"]));
    assert_eq!(stands(cx, &scene, kept.as_ref(), None).0, Agent::Idle, "a plain start and one in accept-edits are the same power");
    terminal_agent::set_test_words(PANE, Some(&["claude", "--permission-mode", "plan"]));
    let planning = power_now(cx, &scene);
    assert_eq!(stands(cx, &scene, kept.as_ref(), None).0, Agent::Changed, "a step down to plan is a change");
    terminal_agent::set_test_words(PANE, Some(&["claude", "--permission-mode", "acceptEdits"]));
    assert_eq!(stands(cx, &scene, planning.as_ref(), None).0, Agent::Changed, "a step up is a change too");
    // Less is a change as well: what was fixed at the switch was Full.
    terminal_agent::set_test_words(PANE, Some(&["claude", "--dangerously-skip-permissions"]));
    let full = power_now(cx, &scene);
    terminal_agent::set_test_words(PANE, Some(&["claude"]));
    assert_eq!(stands(cx, &scene, full.as_ref(), None).0, Agent::Changed);
    // A start line that cannot be read, or that names no agent of a card, or a card that says nothing of its agent: the loop does not know.
    terminal_agent::set_test_words(PANE, None);
    assert_eq!(stands(cx, &scene, kept.as_ref(), None).0, Agent::PowerUnread, "no start line is found under the pane's shell");
    terminal_agent::set_test_words(PANE, Some(&["dsh"]));
    assert_eq!(power_now(cx, &scene), None, "dsh's card says nothing of what it may do");
    assert_eq!(stands(cx, &scene, kept.as_ref(), None).0, Agent::PowerUnread);
    terminal_agent::set_test_words(PANE, None);
    let _ = fs::remove_dir_all(&repo);
}

// ---- the loop, from the switch to the line --------------------------------------------------------------------------------------------

/// A scene in which the loop is to wait: the Task's agent is Claude Code in its own screen, with `screen` on it and the hooks saying `state`. Fixing is
/// turned on for a red pull request, and the line under the switches is what the loop says. Nothing may be typed into the pane.
#[cfg(unix)]
fn waits_at(cx: &mut TestAppContext, name: &str, test: u64, screen: &str, state: Option<AgentState>, ago: Option<Duration>) -> String {
    let (gh, repo) = (StandIn::new(name), project(name));
    let scene = agent_in_its_screen(cx, &repo, "claude", &["claude"], screen);
    hooks_say(cx, &scene, state);
    if let Some(ago) = ago {
        key_pressed(cx, &scene, ago);
    }
    let (root, line) = fix_turned_on(cx, &scene, number_of(test));
    let record = record_of(cx, &scene, &root);
    assert_eq!((record.fix_stop.clone(), record.tries.sent), (None, 0), "nothing was stopped and nothing was tried: {line}");
    let said = typed(cx, &scene);
    assert!(said.is_empty(), "the loop waited and typed nothing: {said:?}");
    assert!(gh.merges().is_empty(), "fixing is not merging");
    terminal_agent::set_test_words(PANE, None);
    let _ = fs::remove_dir_all(&repo);
    line
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_loop_waits_for_an_agent_at_work_and_says_so(cx: &mut TestAppContext) {
    let line = waits_at(cx, "term_wait_work", 30, CLAUDE_EMPTY, Some(AgentState::Working), None);
    assert_eq!(line, "Looking after it: waiting for the agent to finish");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_loop_waits_for_a_card_on_the_screen_whatever_the_hooks_said_and_says_so(cx: &mut TestAppContext) {
    let line = waits_at(cx, "term_wait_ask", 31, CLAUDE_PERMISSION, Some(AgentState::Done), None);
    assert_eq!(line, "Looking after it: waiting for the agent to finish", "a card on the screen is a question");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_loop_waits_for_a_person_who_pressed_a_key_and_says_where_they_are(cx: &mut TestAppContext) {
    let line = waits_at(cx, "term_wait_key", 32, CLAUDE_EMPTY, Some(AgentState::Done), Some(Duration::from_secs(3)));
    assert_eq!(line, "Looking after it: waiting, you are typing in the agent's Pane");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_loop_waits_for_words_left_in_the_box_of_the_agent_and_says_so(cx: &mut TestAppContext) {
    let line = waits_at(cx, "term_wait_words", 33, CLAUDE_WORDS, Some(AgentState::Done), None);
    assert_eq!(line, "Looking after it: waiting, you are typing in the agent's Pane", "words in its box are the person's");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_loop_waits_for_a_box_it_cannot_read_and_says_that_it_cannot_tell(cx: &mut TestAppContext) {
    let line = waits_at(cx, "term_wait_unread", 34, "$ ls\nsrc  Cargo.toml\n$", Some(AgentState::Done), None);
    assert_eq!(line, "Looking after it: waiting, it cannot tell if you have words in this agent's box");
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_whose_power_moved_between_the_switch_and_a_look_stops_the_loop_and_nothing_is_typed(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("term_moved"), project("term_moved"));
    let scene = agent_in_its_screen(cx, &repo, "claude", &["claude"], CLAUDE_EMPTY);
    // At work at the switch, so that the loop waits and the power is the one of the start line as it was.
    hooks_say(cx, &scene, Some(AgentState::Working));
    let (root, line) = fix_turned_on(cx, &scene, number_of(35));
    assert_eq!(line, "Looking after it: waiting for the agent to finish");

    // The program under the pane's shell is now one that asks for nothing, and the agent is at rest: the look stops it.
    terminal_agent::set_test_words(PANE, Some(&["claude", "--dangerously-skip-permissions"]));
    hooks_say(cx, &scene, Some(AgentState::Done));
    looks_again(cx, &scene, &root);

    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Stopped: the agent can do more or less than when you turned this on");
    let record = record_of(cx, &scene, &root);
    assert_eq!((record.fix_stop.clone(), record.tries.sent), (Some(Reason::Power), 0));
    assert!(typed(cx, &scene).is_empty(), "nothing is typed to an agent that may do something else");
    assert!(gh.merges().is_empty(), "fixing is not merging");
    terminal_agent::set_test_words(PANE, None);
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_that_left_the_pane_after_the_switch_is_told_as_what_it_was_and_not_as_a_thread_that_is_gone(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("term_left_line"), project("term_left_line"));
    let scene = agent_in_its_screen(cx, &repo, "claude", &["claude"], CLAUDE_EMPTY);
    hooks_say(cx, &scene, Some(AgentState::Working));
    let (root, line) = fix_turned_on(cx, &scene, number_of(36));
    assert_eq!(line, "Looking after it: waiting for the agent to finish");

    // The agent ends and the shell is in front: the loop asks no one, and says that the agent left, not that a Thread is gone.
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.process = Some("zsh".to_string()))));
    hooks_say(cx, &scene, None);
    looks_again(cx, &scene, &root);

    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Stopped: the agent is not in its Pane any more");
    assert_eq!(record_of(cx, &scene, &root).fix_stop, Some(Reason::AgentLeft));
    assert!(typed(cx, &scene).is_empty(), "what is typed into a shell would run: nothing is");
    assert!(gh.merges().is_empty(), "fixing is not merging");
    terminal_agent::set_test_words(PANE, None);
    let _ = fs::remove_dir_all(&repo);
}

/// b969: a person who ends Claude in the Task's Terminal pane and starts Codex there was told, with Codex standing in the pane, that the agent was not in
/// its Pane any more, until the switch was turned off and on. The stop stays (what the loop fixed at the switch was Claude's power, and nothing is typed to
/// an agent it was not turned on for), but the line says which of the two things is true of the pane, and what gives the new agent the loop.
#[cfg(unix)]
#[gpui_kit::test]
fn a_stop_for_an_agent_that_left_says_that_another_stands_in_its_pane_once_one_does_and_the_switch_gives_it_the_loop(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("term_left_another"), project("term_left_another"));
    let scene = agent_in_its_screen(cx, &repo, "claude", &["claude"], CLAUDE_EMPTY);
    hooks_say(cx, &scene, Some(AgentState::Working));
    let (root, line) = fix_turned_on(cx, &scene, number_of(37));
    assert_eq!(line, "Looking after it: waiting for the agent to finish");

    // Claude ends and the shell is in front: the agent left, and the line says so.
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.process = Some("zsh".to_string()))));
    hooks_say(cx, &scene, None);
    looks_again(cx, &scene, &root);
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Stopped: the agent is not in its Pane any more");
    assert_eq!(record_of(cx, &scene, &root).fix_stop, Some(Reason::AgentLeft));

    // Codex is started in the same pane, and is at work: an agent stands where the other was. The sentence that it is not in its Pane is no longer true.
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.process = Some("codex".to_string()))));
    terminal_agent::set_test_words(PANE, Some(&["codex"]));
    show(cx, &scene, CODEX_PLACEHOLDER);
    hooks_say(cx, &scene, Some(AgentState::Working));
    looks_again(cx, &scene, &root);
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Stopped: another agent stands in its Pane now (turn the switch off and on to give it the loop)");
    assert_eq!(record_of(cx, &scene, &root).fix_stop, Some(Reason::AgentLeft), "the stop stays: the loop was turned on for the other agent");
    assert!(typed(cx, &scene).is_empty(), "nothing is typed to an agent that the switch was not turned on for");

    // The shell is in front again: the agent left once more, and the line is the first one again.
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.process = Some("zsh".to_string()))));
    hooks_say(cx, &scene, None);
    looks_again(cx, &scene, &root);
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Stopped: the agent is not in its Pane any more");

    // And what the line says to do does it: with Codex back and at work, the switch turned off and on gives it the loop, with no stop.
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.process = Some("codex".to_string()))));
    hooks_say(cx, &scene, Some(AgentState::Working));
    turn(cx, &scene, &root, Which::Fix, false);
    turn(cx, &scene, &root, Which::Fix, true);
    assert_eq!(record_of(cx, &scene, &root).fix_stop, None, "turned on again for the agent that stands there");
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Looking after it: waiting for the agent to finish");
    assert!(typed(cx, &scene).is_empty(), "it waited for the agent at work and typed nothing");
    assert!(gh.merges().is_empty(), "fixing is not merging");
    terminal_agent::set_test_words(PANE, None);
    let _ = fs::remove_dir_all(&repo);
}
