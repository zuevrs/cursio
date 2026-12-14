//! What `Opt-Cmd-Q` (`QuitAndEndSessions`) asks about, and the window that has no session server (`build288_restart_tells_the_truth`, the study of what survives a restart).
//! Ending the sessions stops every program that the window's server holds: an agent that works, a Thread that is up and idle, a command that runs. Only the first was asked
//! about, so a window with a long command and two idle Threads quit at once and ended them all. A window that could not reach its server says, once, at its foot, that nothing
//! is kept. No agent runs: the Threads are told what their agents would tell, and the program in front of a pane is said by hand.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::tab_ops::{NO_SERVER_WORDS, no_server_words, quit_and_end_and_panel_asks, quit_and_end_asks};
use super::*;
use crate::chat::Event;
use gpui_kit::TestAppContext;
use std::time::Duration;

/// What an agent that is up says, with no message of the person's yet: an idle Thread.
fn up(who: &str, session: &str) -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: who.into(), cwd: "/tmp".into(), ready: true, session: Some(session.into()) }]
}

/// The program of the pane says this: a Thread hears its events.
fn hears(ws: &Workspace, pane: PaneId, events: &[Event], cx: &mut Context<Workspace>) {
    ws.panes[&pane].terminal.clone().update(cx, |terminal, cx| terminal.hears(events, cx));
}

/// A program runs in front of the shell of the pane (a command, an agent's own screen).
fn runs_in_front(ws: &Workspace, pane: PaneId, program: &str, cx: &mut Context<Workspace>) {
    ws.panes[&pane].terminal.clone().update(cx, |terminal, cx| terminal.process_is(program, cx));
}

/// The first press of `Opt-Cmd-Q`: whether it quit, and the words that it said in the corner of pane `at`; and the press after the reading pause: whether that quit.
fn presses(ws: &mut Workspace, at: PaneId, cx: &mut Context<Workspace>) -> (bool, Option<String>, bool) {
    // What an earlier press said stays in the corner for its reading time: only what this press says is read.
    if let Some(pane) = ws.panes.get_mut(&at) {
        pane.note = None;
    }
    let first = ws.confirm_quit_and_end(cx);
    let words = ws.panes[&at].note.as_ref().map(|note| note.text.clone());
    ws.age_quit_confirm_for_test(Duration::from_secs(1));
    let second = ws.confirm_quit_and_end(cx);
    (first, words, second)
}

#[test]
fn the_question_counts_in_the_old_words_and_a_count_of_none_is_no_question() {
    assert_eq!(quit_and_end_asks(0), None);
    assert_eq!(quit_and_end_asks(1).as_deref(), Some("End 1 session and quit? Do it again to confirm"));
    assert_eq!(quit_and_end_asks(3).as_deref(), Some("End 3 sessions and quit? Do it again to confirm"));
}

#[gpui_kit::test]
fn a_window_with_only_a_shell_at_its_prompt_quits_at_once(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = window(cx, quiet_workspace);
    let (first, words, _) = cx
        .update_window(handle, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                tab_of(ws, &[1, 2], "shells", window, cx);
                presses(ws, 1, cx)
            })
        })
        .expect("the window is open");
    assert!(first, "nothing is alive in the window: it quits on the first press");
    assert_eq!(words, None, "and asks nothing");
}

#[gpui_kit::test]
fn idle_threads_and_a_running_command_are_asked_about_and_counted_with_the_agent_that_works(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = window(cx, quiet_workspace);
    let (first, words, second) = cx
        .update_window(handle, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                // 1: a shell at its prompt. 2: a Thread that is up and idle. 3: a Thread at work. 4: a command that runs in front of its shell. 5: a Thread whose program ended.
                // Each is a tab of its own: five panes in one row are a few points wide, and a Thread cannot be drawn in that (it is only the count of every pane that is asked).
                for (pane, name) in [(1, "shell"), (2, "idle"), (3, "working"), (4, "command"), (5, "ended")] {
                    tab_of(ws, &[pane], name, window, cx);
                }
                hears(ws, 2, &up("Claude Code", "quit-idle"), cx);
                let mut working = up("Codex", "quit-working");
                working.push(Event::Started);
                hears(ws, 3, &working, cx);
                runs_in_front(ws, 4, "sleep", cx);
                let mut over = up("Cursor Agent", "quit-over");
                over.push(Event::Over);
                hears(ws, 5, &over, cx);
                presses(ws, 1, cx)
            })
        })
        .expect("the window is open");
    assert!(!first, "a press that asks does not quit");
    assert_eq!(
        words.as_deref(),
        Some("End 3 sessions and quit? Do it again to confirm"),
        "the idle Thread, the Thread at work and the command are three sessions that would end; the shell and the Thread whose program ended hold nothing"
    );
    assert!(second, "the press after the reading pause quits");
}

#[gpui_kit::test]
fn an_idle_thread_alone_is_one_session_and_a_thread_that_ended_alone_is_none(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = window(cx, quiet_workspace);
    let (idle, over) = cx
        .update_window(handle, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                tab_of(ws, &[1], "idle", window, cx);
                hears(ws, 1, &up("Claude Code", "quit-one"), cx);
                let idle = presses(ws, 1, cx);
                // The same Thread, its program gone: nothing is left to end.
                hears(ws, 1, &[Event::Over], cx);
                let over = presses(ws, 1, cx);
                (idle, over)
            })
        })
        .expect("the window is open");
    assert_eq!(idle, (false, Some("End 1 session and quit? Do it again to confirm".to_string()), true), "an idle Thread is a session that ends with the server");
    assert_eq!(over, (true, None, true), "a Thread whose program ended holds nothing: no question");
}

#[gpui_kit::test]
fn a_window_that_could_not_reach_its_server_says_so_at_its_foot(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = window(cx, quiet_workspace);
    let said = cx
        .update_window(handle, |_, _, cx| {
            ws.update(cx, |ws, cx| {
                assert_eq!(ws.notice_text_for_test(), None, "a window says nothing of a server that it reached");
                ws.tell_no_server("", cx);
                ws.notice_text_for_test()
            })
        })
        .expect("the window is open");
    assert_eq!(said.as_deref(), Some(NO_SERVER_WORDS));
    assert!(NO_SERVER_WORDS.contains("not brought back") && !NO_SERVER_WORDS.contains("workspace"), "plain words of the window: {NO_SERVER_WORDS}");
}

#[gpui_kit::test]
fn a_window_that_started_with_a_broken_settings_file_says_so_and_what_it_runs_on(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = window(cx, quiet_workspace);
    let said = cx
        .update_window(handle, |_, _, cx| {
            ws.update(cx, |ws, cx| {
                ws.tell_config_problem("/h/config.toml: line 8, column 12: unclosed array table", cx);
                ws.notice_text_for_test()
            })
        })
        .expect("the window is open");
    let said = said.expect("the window says it");
    assert!(said.contains("line 8, column 12") && said.ends_with("left the file as it is"), "{said}");
}

#[test]
fn the_line_about_a_server_that_could_not_be_reached_names_the_cause_when_it_is_a_few_plain_words() {
    assert_eq!(
        no_server_words("the disk is full"),
        "The session server is not available (the disk is full): panes end with this window and are not brought back"
    );
    // A cause that is a sentence with a path and a count in it is for the command line; the window keeps its plain line.
    let long = "the socket path /Users/someone/Library/Application Support/Cursio/cursio.sock is too long: 116 bytes, and this system takes at most 103";
    assert_eq!(no_server_words(long), NO_SERVER_WORDS);
    assert_eq!(no_server_words(""), NO_SERVER_WORDS);
    assert_eq!(no_server_words("  "), NO_SERVER_WORDS);
}

/// A terminal that stands for the shell of the quick terminal's panel, told to the window as the shell tells it, with `program` in front of it: a plain terminal of a session that is closed, so no
/// shell runs and what is in front is said by hand.
fn a_shell_of_the_panel(ws: &mut Workspace, program: &str, cx: &mut Context<Workspace>) -> Entity<Terminal> {
    let session = ws.session.clone();
    let id = session.new_pane_id();
    let palette = crate::theme::Theme::new(crate::theme::Appearance::Dark).term;
    let terminal = cx.new(|cx| Terminal::spawn(&session, id, None, None, 100, palette, cx));
    session.unregister(id);
    ws.set_panel_shell(terminal.downgrade());
    terminal.update(cx, |terminal, cx| terminal.process_is(program, cx));
    terminal
}

#[test]
fn the_question_that_names_the_panels_program_counts_sessions_as_the_other_does() {
    assert_eq!(quit_and_end_and_panel_asks(0), None, "nothing to end in the window is no question of the window");
    let with_panel = quit_and_end_and_panel_asks(3).expect("sessions end");
    let named = crate::i18n::text("A program in the quick terminal ends too.");
    assert!(with_panel.contains('3') && with_panel.contains(named), "it counts the sessions and says the sentence of the row of Settings: {with_panel}");
    assert_ne!(Some(with_panel), quit_and_end_asks(3), "it is the other words, for the other question");
    assert!(quit_and_end_and_panel_asks(1).is_some_and(|words| words.contains('1') && !words.contains('3')), "and it counts one session as one");
}

#[gpui_kit::test]
fn sessions_and_a_program_of_the_quick_terminal_are_one_question_and_one_press_answers_it(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = window(cx, quiet_workspace);
    let (alone, together, first, words, second, standing) = cx
        .update_window(handle, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                tab_of(ws, &[1], "idle", window, cx);
                hears(ws, 1, &up("Claude Code", "quit-panel"), cx);
                let alone = ws.quit_and_end_asks_with_the_panel(cx);
                let _shell = a_shell_of_the_panel(ws, "sleep", cx);
                let together = ws.quit_and_end_asks_with_the_panel(cx);
                let (first, words, second) = presses(ws, 1, cx);
                (alone, together, first, words, second, ws.notes_for_test())
            })
        })
        .expect("the window is open");
    assert!(!alone, "a Thread is up and nothing runs in the panel: the question is the window's own");
    assert!(together, "the program of the panel ends with the app as the Thread does: one question is for both");
    assert!(!first && second, "the first press asks and the press after the reading pause answers: nothing is asked a second time");
    assert_eq!(words, quit_and_end_and_panel_asks(1), "the one question that was said names the session and the program");
    assert!(standing.is_empty(), "no question stands once it was answered: {standing:?}");
}

#[gpui_kit::test]
fn a_program_of_the_quick_terminal_with_no_session_to_end_is_not_the_windows_question(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = window(cx, quiet_workspace);
    let (together, first, words) = cx
        .update_window(handle, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                tab_of(ws, &[1], "shell", window, cx);
                let _shell = a_shell_of_the_panel(ws, "sleep", cx);
                let together = ws.quit_and_end_asks_with_the_panel(cx);
                let (first, words, _) = presses(ws, 1, cx);
                (together, first, words)
            })
        })
        .expect("the window is open");
    assert!(!together, "no session would end: the window has no question to join");
    assert!(first && words.is_none(), "so it asks nothing, and the program of the panel is asked about on its own, as Quit asks it: {words:?}");
}
