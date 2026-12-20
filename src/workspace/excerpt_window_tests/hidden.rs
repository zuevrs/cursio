//! A quote pressed after the Terminal that it was taken from spent its time in a tab behind the Thread, in a window of GPUI's test platform. The shell is in a tab of its own and the Thread in another,
//! which comes in front with each quote. While the shell is behind it asks a question, goes to another folder and ends a command, is cleared, and runs the same command again; the line to the server is mended
//! while it is there, and the server's picture of it comes; then each chip is pressed. The window keeps of the shell what a shell in front would have told it, and each of two chips that say the same words
//! goes to the lines of its own run, or says that they are gone, and never goes to the lines of another run that says the same. The panes are stand-ins (nothing is spawned): the shell is told what a shell
//! with its marks says, as in `excerpt_window_tests.rs`, and the window is told what the server says of it.

use super::*;
use crate::session::Incoming;
use gpui_kit::test::TestWindowExt as _;
use std::time::Duration;

/// What each run of the shell prints: three lines that say the same.
const SAME: [&str; 3] = ["ok", "ok", "ok"];
/// When each run began, by the clock of the marks: the two that are quoted, the one that goes by while the tab is behind, the `clear` and the run after it.
const FIRST: u64 = 9_200_000;
const SECOND: u64 = FIRST + 1_000;
const THIRD: u64 = FIRST + 2_000;
const CLEAR: u64 = FIRST + 3_000;
const FOURTH: u64 = FIRST + 4_000;

/// `lines` as a program prints them, one to a row.
fn text_of(lines: &[&str]) -> String {
    lines.iter().map(|line| format!("{line}\r\n")).collect()
}

/// The shell types `command`, what it prints (`output`) begins at `started` by the clock of the marks, and the command ends well: the prompt that waits for the next one is drawn.
fn run(marks: &mut Shell, terminal: &Entity<Terminal>, started: u64, command: &str, output: &str, cx: &mut TestAppContext) {
    marks.say(terminal, None, &format!("{command}\r\n"), cx);
    marks.say(terminal, Some(started), &format!("\x1b]133;C\x07{output}"), cx);
    marks.say(terminal, Some(started + 50), &format!("\x1b]133;D;0\x07{PROMPT}"), cx);
}

/// What the server tells the pane, as a batch of its pump has it.
fn hears(terminal: &Entity<Terminal>, events: Vec<Incoming>, cx: &mut TestAppContext) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears_batch_in_test(events, cx)));
    cx.run_until_parked();
}

/// What a pane is told of a program that waits for an answer, as the server tells it.
fn question() -> Incoming {
    let ask = crate::tsp::Ask { id: Some("a1".to_string()), kind: Some(crate::tsp::AskKind::Confirm), question: "Deploy now?".to_string(), ..crate::tsp::Ask::default() };
    Incoming::Ask(Some(ask))
}

/// What the server tells of the folder that the shell of the pane is in.
fn folder(path: &str) -> Incoming {
    Incoming::Info { process: "zsh".to_string(), cwd: Some(path.to_string()), status: None, ports: Vec::new(), password: false }
}

/// What the shell says while its tab is behind: a command that asks a question, goes to another folder and ends; a `clear`, which says `how`; and the same command again. `told` is whether the pane hears
/// what its server tells of it (the question, the folder and the end of the command): the server's own copy of the shell hears the shell and nothing else.
fn while_behind(terminal: &Entity<Terminal>, marks: &mut Shell, told: bool, how: &str, cx: &mut TestAppContext) {
    marks.say(terminal, None, "make\r\n", cx);
    marks.say(terminal, Some(THIRD), &format!("\x1b]133;C\x07{}", text_of(&SAME[..2])), cx);
    if told {
        hears(terminal, vec![question()], cx);
        assert!(cx.update(|cx| terminal.read(cx).ask.is_some()), "the question that was asked is the pane's");
    }
    marks.say(terminal, None, &text_of(&SAME[2..]), cx);
    if told {
        hears(terminal, vec![folder("/work/the-new-folder")], cx);
    }
    marks.say(terminal, Some(THIRD + 50), &format!("\x1b]133;D;0\x07{PROMPT}"), cx);
    if told {
        hears(terminal, vec![Incoming::CommandDone(crate::osc::Finished { exit: Some(0), started: Some(THIRD), ended: THIRD + 50 })], cx);
    }
    run(marks, terminal, CLEAR, "clear", how, cx);
    run(marks, terminal, FOURTH, "make", &text_of(&SAME), cx);
}

/// The row that the `nth` line of the output of the run that began at `started` is on, where the rows of the pane hold the run.
fn row_of_line(terminal: &Entity<Terminal>, started: u64, nth: i32, cx: &mut TestAppContext) -> Option<i32> {
    cx.update(|cx| {
        let terminal = terminal.read(cx);
        let term = terminal.term.lock();
        let range = Blocks::of(&term).started_at(started).and_then(|block| block.output_range);
        range.map(|(first, _)| first.0 + nth)
    })
}

/// The first row of what is selected in the pane.
fn selection_top(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> Option<i32> {
    cx.update(|cx| {
        let terminal = terminal.read(cx);
        let term = terminal.term.lock();
        let range = term.selection.as_ref().and_then(|selection| selection.to_range(&term));
        range.map(|range| range.start.line.0)
    })
}

impl Scene {
    /// The window comes to the tab at `ix` as a click on it does, and a frame is drawn.
    fn go_to_tab(&self, ix: usize, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            self.workspace.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx));
            window.render_frame(cx);
        })
        .expect("the window is open");
        cx.run_until_parked();
    }

    /// Whether the window has told the Terminal of `pane` that it stands in front.
    fn in_front(&self, pane: PaneId, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.workspace.read(cx).panes[&pane].terminal.read(cx).is_in_front_in_test())
    }

    /// Whether the tab of the shell says that something in it wants a look.
    fn marked(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.workspace.read(cx).panes[&self.shell].attention)
    }

    /// How many notices the window keeps.
    fn notices(&self, cx: &mut TestAppContext) -> usize {
        cx.update(|cx| self.workspace.read(cx).notices_list.list.newest_first().count())
    }
}

/// A window with the shell in a tab of its own and a Thread in another; the shell is in front, and has had no command yet. `base` keeps the panes of one test from another's.
fn apart(cx: &mut TestAppContext, base: PaneId) -> Scene {
    let (shell, thread) = (base + 1, base + 2);
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[shell], "shell", window, cx);
        tab_of(&mut ws, &[thread], "thread", window, cx);
        ws.active = 0;
        ws.focus_current(window, cx);
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&thread].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&a_conversation(thread), cx));
    });
    cx.run_until_parked();
    // No folder is the pane's own, whatever the stand-in's working directory is.
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            for pane in [shell, thread] {
                ws.panes.get_mut(&pane).expect("the pane").project = None;
            }
        })
    });
    let scene = Scene { _guard: guard, handle, workspace, shell, thread, marks: Shell::new() };
    // Each tab comes to the front in turn, the shell's at the end, so that each pane has been told where it stands.
    scene.go_to_tab(1, cx);
    scene.go_to_tab(0, cx);
    scene
}

/// The shell of a tab that is left behind asks a question, goes to another folder, ends a command, is cleared and runs the same command again; the picture that the server holds of it comes; and the two chips
/// that quote the same words from two runs are pressed. Where the clear kept the history each goes to the lines of its own run and Back is the Thread; where it erased the history they are gone, and nothing is
/// shown in their place, not the lines of a run that says the same. What the shell was told while it was behind is the window's all the same, and a quote of the run after the clear is one of its own.
#[gpui_kit::test]
fn a_chip_pressed_after_its_shell_was_in_a_tab_behind_goes_to_the_lines_of_its_own_run_and_what_the_shell_was_told_there_is_kept(cx: &mut TestAppContext) {
    for (index, (name, how, kept)) in [("a clear that keeps the history", "\x1b[H\x1b[2J", true), ("a clear that erases it", "\x1b[H\x1b[2J\x1b[3J", false)].into_iter().enumerate() {
        let scene = apart(cx, 500 + 20 * index as PaneId);
        let shell = scene.terminal(scene.shell, cx);
        // The server's own copy of the shell: told what the shell says and nothing else. The shell is sent a picture of it when its line is mended.
        let server = scene.server_copy(100, cx);
        let (mut marks, mut server_marks) = (Shell::new(), Shell::new());
        for (terminal, played) in [(&shell, &mut marks), (&server, &mut server_marks)] {
            played.say(terminal, None, PROMPT, cx);
            run(played, terminal, FIRST, "make", &text_of(&SAME), cx);
            run(played, terminal, SECOND, "make", &text_of(&SAME), cx);
        }
        cx.update(|cx| {
            shell.update(cx, |terminal, _| {
                // The end of a command is news at once, whatever its length.
                terminal.notify_commands = true;
                terminal.told_after = Some(Duration::ZERO);
            })
        });

        // The third line of each of the two runs, which says "ok", is quoted while the shell is in front: the same words from two sources. Each quote brings the Thread in front.
        scene.go_to_tab(0, cx);
        scene.select_line(FIRST, 2, 2, cx);
        assert!(scene.quote(scene.shell, cx), "{name}");
        scene.go_to_tab(0, cx);
        scene.select_line(SECOND, 2, 2, cx);
        assert!(scene.quote(scene.shell, cx), "{name}");
        let chips = scene.chips(cx);
        assert_eq!(chips.len(), 2, "{name}: one chip for each quote");
        assert!(chips.iter().all(|chip| std::fs::read_to_string(chip).unwrap() == "ok\n"), "{name}: the same words");
        assert_ne!(chips[0], chips[1], "{name}: said by two runs they are two chips");
        assert_eq!(scene.focused(cx), scene.thread, "{name}: the quote brings the Thread in front");
        assert!(!scene.in_front(scene.shell, cx), "{name}: and the tab of the shell is behind");

        // The shell goes on behind the Thread for hours.
        let notices_before = scene.notices(cx);
        while_behind(&shell, &mut marks, true, how, cx);
        while_behind(&server, &mut server_marks, false, how, cx);
        assert_eq!(cx.update(|cx| shell.read(cx).cwd.clone()), Some("/work/the-new-folder".into()), "{name}: the folder");
        assert!(scene.marked(cx), "{name}: the tab says that what ended behind it wants a look");
        assert!(scene.notices(cx) > notices_before, "{name}: and the end of the command is kept in the list of notices");

        // The line to the server is mended while the tab is behind: the shell is sent the picture of what the server holds.
        let picture = cx.update(|cx| crate::snapshot::snapshot(&mut *server.read(cx).term.lock(), None));
        cx.update(|cx| shell.read(cx).first_screen_for_test(&picture));
        cx.update(|cx| shell.update(cx, |terminal, cx| terminal.flush_incoming(cx)));
        assert_eq!(cx.update(|cx| shell.read(cx).cwd.clone()), Some("/work/the-new-folder".into()), "{name}: a picture of the screen takes no folder away");
        assert!(!scene.in_front(scene.shell, cx), "{name}: the tab is behind still");

        // Each chip is pressed from the Thread, as the person comes back to it.
        let rows = [FIRST, SECOND].map(|started| row_of_line(&shell, started, 2, cx));
        for (n, chip) in chips.iter().enumerate() {
            let what = format!("{name}, the chip of the run that began at {}", [FIRST, SECOND][n]);
            scene.press(chip, cx);
            if kept {
                let want = rows[n].expect("the rows hold the run");
                assert_eq!(scene.focused(cx), scene.shell, "{what}: the shell is brought in front");
                assert!(scene.in_front(scene.shell, cx), "{what}: and told that it stands there");
                assert_eq!(scene.words_selected_in_the_shell(cx).map(|words| words.trim_end().to_string()).as_deref(), Some("ok"), "{what}");
                assert_eq!(selection_top(&shell, cx), Some(want), "{what}: the lines of its own run are shown");
                for other in [THIRD, FOURTH] {
                    assert_ne!(Some(want), row_of_line(&shell, other, 2, cx), "{what}: the run that began at {other} says the same words on rows of its own");
                }
                assert!(!excerpt::is_lost(chip), "{what}");
                assert!(!scene.marked(cx), "{what}: the tab was looked at");
                // Back is the Thread, and the shell is behind again.
                cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.nav_go(false, window, cx))).unwrap();
                assert_eq!(scene.focused(cx), scene.thread, "{what}");
                assert!(!scene.in_front(scene.shell, cx), "{what}");
            } else {
                assert_eq!(rows[n], None, "{what}: the rows of the run are gone");
                assert_eq!(scene.focused(cx), scene.thread, "{what}: nothing is brought in front, and nothing is shown in place of the lines");
                assert!(excerpt::is_lost(chip), "{what}: the chip says so");
                assert!(scene.note(scene.thread, cx).is_some(), "{what}: and the Thread says why");
                assert_eq!(scene.words_selected_in_the_shell(cx), None, "{what}");
                assert!(scene.marked(cx) && !scene.in_front(scene.shell, cx), "{what}: the tab was not looked at");
                assert_eq!(std::fs::read_to_string(chip).unwrap(), "ok\n", "{what}: the words are the quote's");
            }
        }
        assert_eq!(scene.chips(cx), chips, "{name}: the chips are as they were");

        // The run after the clear says the same words too: a quote of it is one of its own, and its chip goes to its own lines.
        scene.go_to_tab(0, cx);
        scene.select_line(FOURTH, 2, 2, cx);
        assert!(scene.quote(scene.shell, cx), "{name}");
        let all = scene.chips(cx);
        assert_eq!(all.len(), 3, "{name}");
        assert!(!chips.contains(&all[2]), "{name}: another chip");
        let want = row_of_line(&shell, FOURTH, 2, cx).expect("the rows hold the run");
        scene.press(&all[2], cx);
        assert_eq!(scene.focused(cx), scene.shell, "{name}: the run after the clear is found");
        assert_eq!(selection_top(&shell, cx), Some(want), "{name}: at its own lines");
        assert!(!excerpt::is_lost(&all[2]), "{name}");
    }
}
