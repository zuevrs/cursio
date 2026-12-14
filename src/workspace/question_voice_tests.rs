//! The questions that the same press answers (closing a pinned tab, the other tabs, a project's tabs, the quit that ends the sessions, a shell's restart, taking a pin off) are said by ONE function
//! (`Workspace::put_question`): plain words with no mark of success, kept as long as the question is kept (`confirm::KEPT_FOR`), in the pane of the window that was pressed, and taken away when the question
//! was answered or is void. The windows are GPUI's test platform over stand-in panes.

use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::tab_ops::quit_and_end_asks;
use super::*;
use crate::testkit::wire::pane_info_for_test;
use crate::wire::PaneInfo;
use gpui_kit::TestAppContext;

/// What the tests of the shell may read of the notes of a window, which only a test of the window can reach.
impl Workspace {
    /// The words of every note that a pane of the window says now.
    pub(crate) fn notes_for_test(&self) -> Vec<String> {
        self.panes.values().filter_map(|pane| pane.note.as_ref().map(|note| note.text.clone())).collect()
    }
}

/// How the note of a pane stands: its words, whether it says a fault, how long it stays, and its mark.
fn note_of(ws: &Workspace, pane: PaneId) -> Option<(String, bool, Duration, plugins::Level)> {
    ws.panes.get(&pane)?.note.as_ref().map(|note| (note.text.clone(), note.bad, note.lasts, note.level()))
}

/// A tab whose pane is a shell at its prompt (which holds nothing, so that only the pin asks).
fn shell_tab(ws: &mut Workspace, id: PaneId, pinned: bool, window: &mut Window, cx: &mut Context<Workspace>) {
    let info = PaneInfo { pid: id + 100, process: "zsh".to_string(), cwd: Some("/tmp".to_string()), ..pane_info_for_test(id) };
    let attached = ws.attach_pane(&info, window, cx);
    ws.session.unregister(attached);
    // The shell of the pane is a made-up number: the window is not to look in the real process table for what runs under it.
    super::panes::set_pane_procs_for_test(id, info.pid, Vec::new());
    let tab_id = ws.next_tab;
    ws.next_tab += 1;
    ws.tabs.push(Tab { id: tab_id, root: Node::Leaf(attached), focused: attached, name: None, kept_with: None, pinned, zoomed: None });
}

/// A window with one Thread that works, which `Opt-Cmd-Q` would stop.
fn with_a_working_thread(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>) {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let hello = crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: true, session: None };
        ws.thread_for_test(1, &[crate::chat::Event::Reset, hello, crate::chat::Event::Started], window, cx);
        ws
    })
}

#[gpui_kit::test]
fn the_question_of_the_quit_is_plain_words_kept_as_long_as_the_question_is(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = with_a_working_thread(cx);
    let _ = handle.update(cx, |_, _, cx| {
        workspace.update(cx, |ws, cx| {
            assert!(!ws.confirm_quit_and_end(cx), "the first press asks");
            let (text, bad, lasts, mark) = note_of(ws, 1).expect("the question is a note of the pane in front");
            assert_eq!(text, quit_and_end_asks(1).expect("a session holds something"), "the note is the question");
            assert!(!bad, "a question is no fault");
            assert_eq!(lasts, confirm::KEPT_FOR, "it stays as long as the press that answers it is taken");
            assert_eq!(mark, plugins::Level::Info, "words that ask have no mark of success: a tick says that something was done");
        })
    });
    // The time that a result stays (`SETTLED`) has passed, and the question is still there to read.
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    let _ = handle.update(cx, |_, _, cx| workspace.update(cx, |ws, _| assert!(note_of(ws, 1).is_some(), "the question went before the press that answers it could be given")));
    // And it goes by itself when the question is no longer kept.
    cx.executor().advance_clock(Duration::from_secs(4));
    cx.run_until_parked();
    let _ = handle.update(cx, |_, _, cx| workspace.update(cx, |ws, _| assert!(note_of(ws, 1).is_none())));
}

#[gpui_kit::test]
fn the_press_that_answers_the_quit_takes_the_words_of_the_question_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = with_a_working_thread(cx);
    let _ = handle.update(cx, |_, _, cx| {
        workspace.update(cx, |ws, cx| {
            assert!(!ws.confirm_quit_and_end(cx));
            assert!(note_of(ws, 1).is_some());
            ws.age_quit_confirm_for_test(Duration::from_secs(1));
            assert!(ws.confirm_quit_and_end(cx), "the press after the time to read it answers");
            assert!(note_of(ws, 1).is_none(), "the question was answered, and no pane keeps saying `again to confirm` for it");
        })
    });
}

#[gpui_kit::test]
fn a_note_that_came_after_the_question_is_not_taken_away_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = with_a_working_thread(cx);
    let _ = handle.update(cx, |_, _, cx| {
        workspace.update(cx, |ws, cx| {
            assert!(!ws.confirm_quit_and_end(cx));
            // Something else is said in the pane before the answer: it is that note's own, and the answer leaves it.
            ws.say_here("Copied".to_string(), false, cx);
            ws.age_quit_confirm_for_test(Duration::from_secs(1));
            assert!(ws.confirm_quit_and_end(cx));
            assert_eq!(note_of(ws, 1).map(|note| note.0).as_deref(), Some("Copied"));
        })
    });
}

#[gpui_kit::test]
fn closing_a_pinned_tab_asks_in_the_same_voice_and_the_press_that_answers_closes_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        shell_tab(&mut ws, 1, true, window, cx);
        shell_tab(&mut ws, 2, false, window, cx);
        ws.active = 0;
        ws
    });
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            ws.request_close_tab(0, window, cx);
            assert_eq!(ws.tabs.len(), 2, "the first press asks and closes nothing");
            let (text, bad, lasts, mark) = note_of(ws, 1).expect("the question is a note of the pane that was pressed");
            assert!(text.to_lowercase().contains("pinned"), "the question is about the pin: {text}");
            assert!(!bad);
            assert_eq!(lasts, confirm::KEPT_FOR);
            assert_eq!(mark, plugins::Level::Info);
            ws.closing_pinned.age_for_test(Duration::from_secs(1));
            ws.request_close_tab(0, window, cx);
            assert_eq!(ws.tabs.len(), 1, "the press after the time to read it answers");
        })
    });
}

#[test]
fn every_question_that_the_same_press_answers_is_said_by_the_one_function() {
    for (file, source) in [("tab_ops.rs", include_str!("tab_ops.rs")), ("restart.rs", include_str!("restart.rs"))] {
        let lines: Vec<&str> = source.lines().collect();
        let mut questions = 0;
        for (at, line) in lines.iter().enumerate() {
            if line.contains("closing_pinned.press(") || line.contains("closing_project.press(") {
                questions += 1;
                let after = lines[at..(at + 8).min(lines.len())].join("\n");
                assert!(after.contains("self.put_question("), "{file}:{}: a question that the same press answers is not said by `put_question`:\n{after}", at + 1);
            }
        }
        assert!(questions > 0, "{file} has no question that the same press answers: the pin looks at nothing");
    }
}
