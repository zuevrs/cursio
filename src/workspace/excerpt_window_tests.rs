//! Quoting words of a Terminal into a Thread, and going back from the chip to where they were taken from, in a window of GPUI's test platform. The panes are stand-ins (nothing is spawned): a
//! shell that is told what a shell with its marks says as its commands run, and a Thread beside it. What a selection comes to, and when rows still hold it, is `terminal/excerpt/tests.rs`; what
//! the chip is in the field is `chat_ui/window_tests/excerpt_chip.rs`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::cmdblocks::Blocks;
use crate::excerpt;
use crate::osc::{self, Taps};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The two runs that every shell here has had: where each one's output began, by the clock of the marks.
const SEQ: u64 = 9_000_000;
const ECHO: u64 = 9_000_100;
/// A command that is run after a long build, where the Terminals that let go of their older lines still hold it.
const LATE: u64 = 9_000_500;

/// What a shell with its marks says as its commands run.
struct Shell {
    parser: Processor<StdSyncHandler>,
    taps: Taps,
}

const PROMPT: &str = "\x1b]133;A\x07~/p\r\n$ \x1b]133;B\x07";

impl Shell {
    fn new() -> Shell {
        Shell { parser: Processor::new(), taps: Taps::default() }
    }

    /// `text` arrives at the pane; `now` is what the clock of the marks says as it does.
    fn say(&mut self, terminal: &Entity<Terminal>, now: Option<u64>, text: &str, cx: &mut TestAppContext) {
        cx.update(|cx| {
            terminal.update(cx, |terminal, _| {
                self.taps.now = now;
                osc::advance(&mut self.parser, &mut *terminal.term.lock(), &mut self.taps, None, text.as_bytes());
                terminal.grid_changed();
            });
        });
    }

    /// Two commands, `seq 1 3` that printed three lines and `echo hi there` that printed one, with the prompt after them.
    fn two_runs(&mut self, terminal: &Entity<Terminal>, cx: &mut TestAppContext) {
        self.say(terminal, None, &format!("{PROMPT}seq 1 3\r\n"), cx);
        self.say(terminal, Some(SEQ), "\x1b]133;C\x071\r\n2\r\n3\r\n", cx);
        self.say(terminal, Some(SEQ + 50), &format!("\x1b]133;D;0\x07{PROMPT}echo hi there\r\n"), cx);
        self.say(terminal, Some(ECHO), "\x1b]133;C\x07hi there\r\n", cx);
        self.say(terminal, Some(ECHO + 50), &format!("\x1b]133;D;0\x07{PROMPT}"), cx);
    }
}

/// A long build, and after it a short command, `date`, that printed two lines: they are among the newest lines of the pane. Typed at the prompt that `two_runs` left waiting.
fn a_long_build_and_then_date(marks: &mut Shell, terminal: &Entity<Terminal>, cx: &mut TestAppContext) {
    let filler: String = (1..=1_000).map(|n| format!("line {n}\r\n")).collect();
    marks.say(terminal, None, "make\r\n", cx);
    marks.say(terminal, Some(SEQ + 1_000), &format!("\x1b]133;C\x07{filler}"), cx);
    marks.say(terminal, Some(SEQ + 2_000), &format!("\x1b]133;D;0\x07{PROMPT}date\r\n"), cx);
    marks.say(terminal, Some(LATE), "\x1b]133;C\x07late one\r\nlate two\r\n", cx);
    marks.say(terminal, Some(LATE + 50), &format!("\x1b]133;D;0\x07{PROMPT}"), cx);
}

/// What a program that began a conversation would have told: the pane shows a Thread (what the Thread has written is kept under its session, so each pane has its own).
fn a_conversation(pane: PaneId) -> [crate::chat::Event; 2] {
    [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("excerpt-window-test-{pane}")) },
    ]
}

struct Scene {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    shell: PaneId,
    thread: PaneId,
    marks: Shell,
}

/// A tab of a shell beside a Thread, the shell having had its two runs. `base` keeps the panes of one test from another's.
fn stage(cx: &mut TestAppContext, base: PaneId) -> Scene {
    let (shell, thread) = (base + 1, base + 2);
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[shell, thread], "one", window, cx);
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&thread].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&a_conversation(thread), cx));
    });
    cx.run_until_parked();
    let mut marks = Shell::new();
    let terminal = cx.update(|cx| workspace.read(cx).panes[&shell].terminal.clone());
    marks.two_runs(&terminal, cx);
    // No folder is the pane's own, whatever the stand-in's working directory is.
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            for pane in [shell, thread] {
                ws.panes.get_mut(&pane).expect("the pane").project = None;
            }
        })
    });
    Scene { _guard: guard, handle, workspace, shell, thread, marks }
}

impl Scene {
    fn terminal(&self, pane: PaneId, cx: &mut TestAppContext) -> Entity<Terminal> {
        cx.update(|cx| self.workspace.read(cx).panes[&pane].terminal.clone())
    }

    /// The first and the last row of what the run that began at `started` printed.
    fn output(&self, started: u64, cx: &mut TestAppContext) -> (Line, Line) {
        let terminal = self.terminal(self.shell, cx);
        cx.update(|cx| {
            let terminal = terminal.read(cx);
            let term = terminal.term.lock();
            Blocks::of(&term).started_at(started).and_then(|block| block.output_range).expect("the run printed what the rows still hold")
        })
    }

    /// Selects from a column of a row to a column of another, as a drag does.
    fn select(&self, from: (Line, usize), to: (Line, usize), cx: &mut TestAppContext) {
        let terminal = self.terminal(self.shell, cx);
        cx.update(|cx| {
            terminal.update(cx, |terminal, _| {
                let mut selection = Selection::new(SelectionType::Simple, Point::new(from.0, Column(from.1)), Side::Left);
                selection.update(Point::new(to.0, Column(to.1)), Side::Right);
                terminal.term.lock().selection = Some(selection);
            });
        });
    }

    /// Selects the `nth` line of the output of the run that began at `started` (from 0), whole.
    fn select_line(&self, started: u64, nth: i32, width: usize, cx: &mut TestAppContext) {
        let (first, _) = self.output(started, cx);
        let line = Line(first.0 + nth);
        self.select((line, 0), (line, width - 1), cx);
    }

    /// The panes `from` asks the window to quote what is selected in.
    fn quote(&self, from: PaneId, cx: &mut TestAppContext) -> bool {
        cx.update_window(self.handle, |_, window, cx| self.workspace.update(cx, |ws, cx| ws.quote_terminal_in(from, window, cx))).unwrap()
    }

    /// The files that go along with the message that is being written in the Thread.
    fn chips(&self, cx: &mut TestAppContext) -> Vec<String> {
        cx.update(|cx| self.workspace.read(cx).panes[&self.thread].chat.as_ref().map(|chat| chat.read(cx).attached()).unwrap_or_default())
    }

    /// What is written on the line of the Thread.
    fn line(&self, cx: &mut TestAppContext) -> String {
        cx.update(|cx| self.workspace.read(cx).panes[&self.thread].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default())
    }

    /// What the foot line of a pane says.
    fn note(&self, pane: PaneId, cx: &mut TestAppContext) -> Option<String> {
        cx.update(|cx| self.workspace.read(cx).panes[&pane].note.as_ref().map(|note| note.text.clone()))
    }

    /// The chip at `at` is pressed, as a press on it would: the Thread says so, and the window answers.
    fn press(&self, path: &str, cx: &mut TestAppContext) {
        let chat = cx.update(|cx| self.workspace.read(cx).panes[&self.thread].chat.clone()).expect("the Thread");
        cx.update_window(self.handle, |_, _, cx| chat.update(cx, |chat, cx| chat.jump_to_excerpt(path, cx))).unwrap();
        cx.run_until_parked();
    }

    /// The pane that has the keyboard in the tab in front.
    fn focused(&self, cx: &mut TestAppContext) -> PaneId {
        cx.update(|cx| {
            let ws = self.workspace.read(cx);
            ws.tabs[ws.active].focused
        })
    }

    fn words_selected_in_the_shell(&self, cx: &mut TestAppContext) -> Option<String> {
        let terminal = self.terminal(self.shell, cx);
        cx.update(|cx| terminal.read(cx).selection_text())
    }

    /// The Thread has the keyboard, as it has when its chip is pressed.
    fn go_to_the_thread(&self, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| self.workspace.update(cx, |ws, cx| ws.reveal(self.thread, window, cx))).unwrap();
    }

    /// The server's own copy of the shell: a pane that keeps `scrollback` rows, has been told what the shell was told and never lets go of any of it. What a window is sent of a pane that it asks for again
    /// is a picture of such a copy.
    fn server_copy(&self, scrollback: usize, cx: &mut TestAppContext) -> Entity<Terminal> {
        let id = self.shell + 50;
        cx.update(|cx| {
            self.workspace.update(cx, |ws, cx| {
                let info = PaneInfo { scrollback, ..super::door_tests::pane_info(id) };
                let (session, palette) = (ws.session.clone(), ws.theme.term);
                let copy = cx.new(|cx| Terminal::attach(&session, &info, palette, cx));
                ws.session.unregister(id);
                copy
            })
        })
    }

    /// The shell keeps `scrollback` rows of history, as the pane of a person does (the stand-ins keep a hundred, and a pane is let go of only where it keeps more than a few hundred), and has its
    /// two runs again: the pane is another one with the same number, before anything is quoted.
    fn keep_history(&mut self, scrollback: usize, cx: &mut TestAppContext) {
        let shell = self.shell;
        cx.update(|cx| {
            self.workspace.update(cx, |ws, cx| {
                let info = PaneInfo { scrollback, ..super::door_tests::pane_info(shell) };
                let (session, palette) = (ws.session.clone(), ws.theme.term);
                let terminal = cx.new(|cx| Terminal::attach(&session, &info, palette, cx));
                ws.session.unregister(shell);
                ws.panes.get_mut(&shell).expect("the pane").terminal = terminal;
            })
        });
        self.marks = Shell::new();
        let terminal = self.terminal(shell, cx);
        self.marks.two_runs(&terminal, cx);
    }
}

#[gpui_kit::test]
fn two_quotes_from_two_runs_are_two_chips_in_the_order_they_were_made_and_no_word_of_them_is_on_the_line(cx: &mut TestAppContext) {
    let scene = stage(cx, 100);
    scene.select_line(SEQ, 1, 1, cx);
    assert!(scene.quote(scene.shell, cx));
    scene.select_line(ECHO, 0, 8, cx);
    assert!(scene.quote(scene.shell, cx));
    let chips = scene.chips(cx);
    assert_eq!(chips.len(), 2, "one chip for each quote");
    assert_eq!(std::fs::read_to_string(&chips[0]).unwrap(), "2\n", "the words that were selected and no others: not the command, not the prompt, not the lines around");
    assert_eq!(std::fs::read_to_string(&chips[1]).unwrap(), "hi there\n");
    assert_eq!(scene.line(cx), "", "a quote puts nothing on the line: the person adds the question");
    let first = excerpt::record_of(&chips[0]).expect("where the first came from is kept");
    let run = first.run.expect("it lay inside one run");
    assert_eq!((run.started, run.first, run.lines, run.command.as_deref()), (SEQ, 2, 1, Some("seq 1 3")));
    assert_eq!(first.pane, scene.shell);
    let second = excerpt::record_of(&chips[1]).and_then(|record| record.run).expect("the second run");
    assert_eq!((second.started, second.first, second.command.as_deref()), (ECHO, 1, Some("echo hi there")));
    // The same selection quoted again is the same chip.
    assert!(scene.quote(scene.shell, cx));
    assert_eq!(scene.chips(cx), chips);
    // Ask agent is what it was: it puts the words on the line, and no chip.
    scene.select_line(SEQ, 0, 1, cx);
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| assert!(ws.ask_agent_in(scene.shell, window, cx)))).unwrap();
    assert!(scene.line(cx).contains('1'), "{:?}", scene.line(cx));
    assert_eq!(scene.chips(cx), chips);
}

#[gpui_kit::test]
fn nothing_selected_and_a_pane_that_is_no_terminal_quote_nothing_and_say_so(cx: &mut TestAppContext) {
    let scene = stage(cx, 110);
    let terminal = scene.terminal(scene.shell, cx);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.term.lock().selection = None));
    assert!(!scene.quote(scene.shell, cx));
    assert_eq!(scene.note(scene.shell, cx).as_deref(), Some(ask::NOTHING_SELECTED));
    assert!(scene.chips(cx).is_empty());
    // A blank selection holds nothing that can be read.
    let (first, _) = scene.output(SEQ, cx);
    scene.select((Line(first.0 + 20), 0), (Line(first.0 + 20), 5), cx);
    assert!(!scene.quote(scene.shell, cx));
    assert!(scene.chips(cx).is_empty());
    // The Thread is no Terminal: its words are not quoted this way.
    assert!(!scene.quote(scene.thread, cx));
    assert!(scene.chips(cx).is_empty());
    assert!(scene.note(scene.thread, cx).is_some(), "and the foot line says why");
}

#[gpui_kit::test]
fn a_press_on_the_chip_shows_the_lines_where_the_same_command_still_has_them_and_back_comes_to_the_thread(cx: &mut TestAppContext) {
    let scene = stage(cx, 120);
    scene.select_line(SEQ, 1, 1, cx);
    assert!(scene.quote(scene.shell, cx));
    let chip = scene.chips(cx).remove(0);
    // The person is at the Thread, writing; the Terminal has the selection of something else.
    scene.select_line(ECHO, 0, 8, cx);
    scene.go_to_the_thread(cx);
    assert_eq!(scene.focused(cx), scene.thread);
    scene.press(&chip, cx);
    assert_eq!(scene.focused(cx), scene.shell, "the Terminal is brought in front");
    assert_eq!(scene.words_selected_in_the_shell(cx).map(|words| words.trim_end().to_string()).as_deref(), Some("2"), "with the quoted lines selected, and no others");
    assert!(!excerpt::is_lost(&chip));
    // Back is where the chip was pressed.
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.nav_go(false, window, cx))).unwrap();
    assert_eq!(scene.focused(cx), scene.thread);
}

#[gpui_kit::test]
fn a_press_does_not_go_where_the_screen_was_erased_with_its_history_or_the_same_command_was_run_again(cx: &mut TestAppContext) {
    let mut scene = stage(cx, 130);
    scene.select_line(SEQ, 1, 1, cx);
    assert!(scene.quote(scene.shell, cx));
    let chip = scene.chips(cx).remove(0);
    let terminal = scene.terminal(scene.shell, cx);
    // A clear that erases the history as well (the screen goes up into the history, and then the history goes), and then the same command again, which prints the same lines where they were.
    scene.marks.say(&terminal, None, "\x1b[H\x1b[2J\x1b[3J", cx);
    scene.marks.say(&terminal, None, &format!("{PROMPT}seq 1 3\r\n"), cx);
    scene.marks.say(&terminal, Some(SEQ + 5_000), "\x1b]133;C\x071\r\n2\r\n3\r\n", cx);
    scene.marks.say(&terminal, Some(SEQ + 5_050), &format!("\x1b]133;D;0\x07{PROMPT}"), cx);
    scene.go_to_the_thread(cx);
    scene.press(&chip, cx);
    assert_eq!(scene.focused(cx), scene.thread, "the lines that stand there now are another run's: nothing is shown in their place");
    assert!(excerpt::is_lost(&chip), "the chip says so from then on");
    assert!(scene.note(scene.thread, cx).is_some(), "and the Thread says why");
    assert_eq!(scene.words_selected_in_the_shell(cx), None, "nothing in the Terminal was selected for it");
    // The words are the quote's whatever the Terminal does.
    assert_eq!(std::fs::read_to_string(&chip).unwrap(), "2\n");
    assert_eq!(scene.chips(cx), [chip]);
}

#[gpui_kit::test]
fn a_press_after_a_clear_that_keeps_the_history_goes_to_the_old_lines_and_no_others_and_the_chip_keeps_its_words(cx: &mut TestAppContext) {
    let mut scene = stage(cx, 180);
    scene.select_line(SEQ, 1, 1, cx);
    assert!(scene.quote(scene.shell, cx));
    let chip = scene.chips(cx).remove(0);
    let terminal = scene.terminal(scene.shell, cx);
    // The `clear` of a Mac: the history first, then the screen, whose lines go up into the history and stay there. The same command is run again and prints the same lines at the top of the screen.
    scene.marks.say(&terminal, None, "\x1b[3J\x1b[H\x1b[2J", cx);
    scene.marks.say(&terminal, None, &format!("{PROMPT}seq 1 3\r\n"), cx);
    scene.marks.say(&terminal, Some(SEQ + 5_000), "\x1b]133;C\x071\r\n2\r\n3\r\n", cx);
    scene.marks.say(&terminal, Some(SEQ + 5_050), &format!("\x1b]133;D;0\x07{PROMPT}"), cx);
    // The person has the line of the new run that says the same selected: it is not what the chip stands for.
    scene.select_line(SEQ + 5_000, 1, 1, cx);
    scene.go_to_the_thread(cx);
    scene.press(&chip, cx);
    assert_eq!(scene.focused(cx), scene.shell, "the lines are in the history of the Terminal, and it is brought in front");
    assert_eq!(scene.words_selected_in_the_shell(cx).map(|words| words.trim_end().to_string()).as_deref(), Some("2"));
    let (start, end) = cx.update(|cx| {
        let terminal = terminal.read(cx);
        let term = terminal.term.lock();
        let range = term.selection.as_ref().and_then(|selection| selection.to_range(&term)).expect("lines are selected");
        (range.start.line.0, range.end.line.0)
    });
    assert!(start < 0 && start == end, "what is selected is the old line, in the history ({start}), and not the line of the new run on the screen");
    assert!(!excerpt::is_lost(&chip));
    // The words of the chip are what they were, in the file and in the field, and Back is the Thread with the chip in it.
    assert_eq!(std::fs::read_to_string(&chip).unwrap(), "2\n");
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.nav_go(false, window, cx))).unwrap();
    assert_eq!(scene.focused(cx), scene.thread);
    assert_eq!(scene.chips(cx), [chip]);
}

#[gpui_kit::test]
fn a_press_on_the_chip_of_a_terminal_that_let_go_of_its_older_lines_says_so_and_not_that_the_lines_are_gone(cx: &mut TestAppContext) {
    let mut scene = stage(cx, 190);
    scene.keep_history(1_400, cx);
    scene.select_line(SEQ, 1, 1, cx);
    assert!(scene.quote(scene.shell, cx));
    let chip = scene.chips(cx).remove(0);
    let terminal = scene.terminal(scene.shell, cx);
    // A long build goes by, and the tab of the Terminal waits behind the Thread's: the Terminal lets go of all but its newest lines, which the server keeps for it.
    let filler: String = (1..=1_000).map(|n| format!("line {n}\r\n")).collect();
    scene.marks.say(&terminal, None, "make\r\n", cx);
    scene.marks.say(&terminal, Some(SEQ + 1_000), &format!("\x1b]133;C\x07{filler}"), cx);
    scene.marks.say(&terminal, Some(SEQ + 2_000), &format!("\x1b]133;D;0\x07{PROMPT}"), cx);
    assert!(cx.update(|cx| terminal.update(cx, |terminal, _| terminal.lighten())), "the Terminal lets go of its older lines");
    // A change of focus gives the history back to the panes of the tab in front, and here the shell stands beside the Thread: the keyboard is left where it is until the chip is pressed.
    let focused = scene.focused(cx);
    scene.press(&chip, cx);
    assert_eq!(scene.focused(cx), focused, "nothing is brought in front: the lines are not there to show");
    assert!(!excerpt::is_lost(&chip), "and the chip does not say that they are gone: the Terminal has them back when it is shown");
    let said = scene.note(scene.thread, cx).expect("the Thread says why");
    assert!(said.contains("older lines") && !said.contains("no longer"), "{said}");
    assert_eq!(scene.words_selected_in_the_shell(cx), None, "nothing in the Terminal was selected for it");
    assert_eq!(std::fs::read_to_string(&chip).unwrap(), "2\n", "the words are the quote's whatever the Terminal does");
    assert_eq!(scene.chips(cx), [chip]);
}

#[gpui_kit::test]
fn a_press_on_the_chip_of_a_terminal_that_let_go_of_its_older_lines_shows_the_lines_it_kept_once_the_server_has_given_the_rest_back(cx: &mut TestAppContext) {
    let mut scene = stage(cx, 200);
    scene.keep_history(1_400, cx);
    let terminal = scene.terminal(scene.shell, cx);
    // What the server holds of the pane is what the pane was told, and the pane is shown a picture of it when it asks again.
    let server = scene.server_copy(1_400, cx);
    let mut server_marks = Shell::new();
    server_marks.two_runs(&server, cx);
    a_long_build_and_then_date(&mut scene.marks, &terminal, cx);
    a_long_build_and_then_date(&mut server_marks, &server, cx);
    scene.select_line(LATE, 1, 8, cx);
    assert!(scene.quote(scene.shell, cx));
    let chip = scene.chips(cx).remove(0);
    assert_eq!(std::fs::read_to_string(&chip).unwrap(), "late two\n");
    // The tab of the Terminal waits behind the Thread's: it lets go of all but its newest lines, and the two lines of `date` are among them.
    assert!(cx.update(|cx| terminal.update(cx, |terminal, _| terminal.lighten())), "the Terminal lets go of its older lines");
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.term.lock().selection = None));
    // The Thread has the keyboard, as it has when its chip is pressed. A change of focus would give the history back to the shell, which stands in the tab in front, so the keyboard is only noted there.
    cx.update(|cx| scene.workspace.update(cx, |ws, _| {
        let active = ws.active;
        ws.tabs[active].focused = scene.thread;
    }));
    assert_eq!(scene.focused(cx), scene.thread);
    scene.press(&chip, cx);
    assert_eq!(scene.focused(cx), scene.shell, "the Terminal is brought in front: its newest lines are held");
    assert!(!cx.update(|cx| terminal.read(cx).is_light()), "bringing it in front gives its history back, which is what asks the server for the picture");
    assert!(!excerpt::is_lost(&chip));
    assert_eq!(scene.words_selected_in_the_shell(cx), None, "but nothing is selected yet: the picture of the server that brings the older lines back begins with a reset, which would take it away");
    // The picture comes, and the lines are shown in the Terminal that has everything again.
    let picture = cx.update(|cx| crate::snapshot::snapshot(&mut *server.read(cx).term.lock(), None));
    cx.update(|cx| terminal.read(cx).first_screen_for_test(&picture));
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.flush_incoming(cx)));
    assert_eq!(scene.words_selected_in_the_shell(cx).map(|words| words.trim_end().to_string()).as_deref(), Some("late two"));
    assert!(cx.update(|cx| terminal.read(cx).history()) > 600, "the lines that were let go of are back");
    assert!(!excerpt::is_lost(&chip));
    // Back is the Thread, with the chip in it.
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.nav_go(false, window, cx))).unwrap();
    assert_eq!(scene.focused(cx), scene.thread);
    assert_eq!(scene.chips(cx), [chip]);
}

#[gpui_kit::test]
fn a_second_press_while_the_picture_of_the_server_is_still_on_its_way_has_the_lines_shown_again_when_it_comes(cx: &mut TestAppContext) {
    let mut scene = stage(cx, 300);
    scene.keep_history(1_400, cx);
    let terminal = scene.terminal(scene.shell, cx);
    let server = scene.server_copy(1_400, cx);
    let mut server_marks = Shell::new();
    server_marks.two_runs(&server, cx);
    a_long_build_and_then_date(&mut scene.marks, &terminal, cx);
    a_long_build_and_then_date(&mut server_marks, &server, cx);
    scene.select_line(LATE, 1, 8, cx);
    assert!(scene.quote(scene.shell, cx));
    let chip = scene.chips(cx).remove(0);
    assert!(cx.update(|cx| terminal.update(cx, |terminal, _| terminal.lighten())), "the Terminal lets go of its older lines");
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.term.lock().selection = None));
    cx.update(|cx| scene.workspace.update(cx, |ws, _| {
        let active = ws.active;
        ws.tabs[active].focused = scene.thread;
    }));
    scene.press(&chip, cx);
    assert!(!cx.update(|cx| terminal.read(cx).is_light()), "the first press asked the server for the rest");
    assert_eq!(scene.words_selected_in_the_shell(cx), None, "and waits for the picture, which begins with a reset");
    // Nothing seems to happen, and the chip is pressed again before the picture has come: the Terminal is not light now, so its lines are shown at once, and the picture that comes after takes them away.
    scene.press(&chip, cx);
    assert_eq!(scene.words_selected_in_the_shell(cx).map(|words| words.trim_end().to_string()).as_deref(), Some("late two"), "the second press shows the lines that the Terminal holds");
    let picture = cx.update(|cx| crate::snapshot::snapshot(&mut *server.read(cx).term.lock(), None));
    cx.update(|cx| terminal.read(cx).first_screen_for_test(&picture));
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.flush_incoming(cx)));
    assert_eq!(scene.words_selected_in_the_shell(cx).map(|words| words.trim_end().to_string()).as_deref(), Some("late two"), "the lines are shown in the Terminal that has everything again");
    assert!(cx.update(|cx| terminal.read(cx).history()) > 600, "the lines that were let go of are back");
    assert!(!excerpt::is_lost(&chip));
}

#[gpui_kit::test]
fn the_chips_of_two_terminals_each_show_the_lines_of_their_own_and_leave_the_other_terminal_as_it_was(cx: &mut TestAppContext) {
    let scene = stage(cx, 320);
    // A second Terminal in a tab of its own, with a command that began at another moment.
    let beside = 340;
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| tab_of(ws, &[beside], "second", window, cx))).unwrap();
    let second = scene.terminal(beside, cx);
    let mut elsewhere = Shell::new();
    elsewhere.say(&second, None, &format!("{PROMPT}ls\r\n"), cx);
    elsewhere.say(&second, Some(SEQ + 777), "\x1b]133;C\x07one\r\ntwo\r\nthree\r\n", cx);
    elsewhere.say(&second, Some(SEQ + 827), &format!("\x1b]133;D;0\x07{PROMPT}"), cx);
    let select_in_the_second = |nth: i32, cx: &mut TestAppContext| {
        cx.update(|cx| {
            second.update(cx, |terminal, _| {
                let (first, _) = {
                    let term = terminal.term.lock();
                    Blocks::of(&term).started_at(SEQ + 777).and_then(|block| block.output_range).expect("the run printed what the rows still hold")
                };
                let line = Line(first.0 + nth);
                let mut selection = Selection::new(SelectionType::Simple, Point::new(line, Column(0)), Side::Left);
                selection.update(Point::new(line, Column(4)), Side::Right);
                terminal.term.lock().selection = Some(selection);
            })
        })
    };
    // A quote from each Terminal, into the Thread beside the first.
    scene.select_line(SEQ, 1, 1, cx);
    assert!(scene.quote(scene.shell, cx));
    select_in_the_second(1, cx);
    let mut capture = cx.update(|cx| second.read(cx).excerpt_of_selection(None)).expect("a quote");
    capture.record.pane = beside;
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| assert!(ws.quote_terminal_with(scene.shell, capture, window, cx)))).unwrap();
    let chips = scene.chips(cx);
    assert_eq!(chips.len(), 2, "one chip for each Terminal");
    assert_eq!(std::fs::read_to_string(&chips[1]).unwrap(), "two\n");
    // The person has selected other lines in each of them since.
    scene.select_line(ECHO, 0, 8, cx);
    select_in_the_second(0, cx);
    let words = |terminal: &Entity<Terminal>, cx: &mut TestAppContext| cx.update(|cx| terminal.read(cx).selection_text()).map(|words| words.trim_end().to_string());
    // The chip of the second Terminal brings it in front with its lines, and the first is as the person left it.
    scene.go_to_the_thread(cx);
    scene.press(&chips[1], cx);
    assert_eq!(scene.focused(cx), beside);
    assert_eq!(words(&second, cx).as_deref(), Some("two"), "the lines of the second Terminal are shown in it");
    let shell = scene.terminal(scene.shell, cx);
    assert_eq!(words(&shell, cx).as_deref(), Some("hi there"), "and what was selected in the first is still selected");
    // The chip of the first brings that one in front with its own lines, and the second keeps its.
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.reveal(scene.thread, window, cx))).unwrap();
    scene.press(&chips[0], cx);
    assert_eq!(scene.focused(cx), scene.shell);
    assert_eq!(words(&shell, cx).as_deref(), Some("2"), "the lines of the first Terminal are shown in it");
    assert_eq!(words(&second, cx).as_deref(), Some("two"), "and the second keeps the lines that its chip showed");
    assert!(!excerpt::is_lost(&chips[0]) && !excerpt::is_lost(&chips[1]));
}

#[gpui_kit::test]
fn a_press_does_not_go_to_a_pane_that_took_over_the_number_of_the_one_the_words_came_from(cx: &mut TestAppContext) {
    let scene = stage(cx, 140);
    // Another shell in the same tab, with commands of its own: it has the number that the record will name, as a pane that came after the first one closed would.
    let other = 150;
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| {
            let attached = ws.attach_pane(&super::door_tests::pane_info(other), window, cx);
            ws.session.unregister(attached);
            // Nothing runs under the made-up number of its shell, and the window is not to look for what does.
            super::panes::set_pane_procs_for_test(other, super::door_tests::pane_info(other).pid, Vec::new());
        })
    })
    .unwrap();
    let mut elsewhere = Shell::new();
    let terminal = scene.terminal(other, cx);
    elsewhere.say(&terminal, None, &format!("{PROMPT}seq 1 3\r\n"), cx);
    elsewhere.say(&terminal, Some(SEQ + 777), "\x1b]133;C\x071\r\n2\r\n3\r\n", cx);
    elsewhere.say(&terminal, Some(SEQ + 827), &format!("\x1b]133;D;0\x07{PROMPT}"), cx);
    scene.select_line(SEQ, 1, 1, cx);
    let capture = {
        let terminal = scene.terminal(scene.shell, cx);
        let mut capture = cx.update(|cx| terminal.read(cx).excerpt_of_selection(None)).expect("a quote");
        capture.record.pane = other;
        capture
    };
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| assert!(ws.quote_terminal_with(scene.shell, capture, window, cx)))).unwrap();
    let chip = scene.chips(cx).remove(0);
    scene.go_to_the_thread(cx);
    scene.press(&chip, cx);
    assert_eq!(scene.focused(cx), scene.thread, "the pane with that number has the same command but not that run");
    assert!(excerpt::is_lost(&chip));
}

#[gpui_kit::test]
fn a_chip_pressed_while_its_terminal_was_closed_goes_to_the_lines_when_that_terminal_is_back_and_stops_saying_they_are_gone(cx: &mut TestAppContext) {
    let scene = stage(cx, 230);
    // The quote names a pane that no tab of the window holds: the tab of that Terminal was closed, and the server keeps its program for a reopen.
    let closed = 240;
    scene.select_line(SEQ, 1, 1, cx);
    let capture = {
        let terminal = scene.terminal(scene.shell, cx);
        let mut capture = cx.update(|cx| terminal.read(cx).excerpt_of_selection(None)).expect("a quote");
        capture.record.pane = closed;
        capture
    };
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| assert!(ws.quote_terminal_with(scene.shell, capture, window, cx)))).unwrap();
    let chip = scene.chips(cx).remove(0);
    scene.go_to_the_thread(cx);
    scene.press(&chip, cx);
    assert_eq!(scene.focused(cx), scene.thread, "there is no such pane to show");
    assert!(excerpt::is_lost(&chip), "the press says so, and so does the chip");
    // Reopen Closed Tab: the same Terminal is attached again under its number, with the runs it had.
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| super::door_tests::tab_of(ws, &[closed], "back", window, cx))).unwrap();
    let terminal = scene.terminal(closed, cx);
    Shell::new().two_runs(&terminal, cx);
    scene.go_to_the_thread(cx);
    scene.press(&chip, cx);
    assert_eq!(scene.focused(cx), closed, "the Terminal is brought in front");
    assert_eq!(cx.update(|cx| terminal.read(cx).selection_text()).map(|words| words.trim_end().to_string()).as_deref(), Some("2"), "with the quoted lines selected");
    assert!(!excerpt::is_lost(&chip), "and the chip does not go on saying that they are gone");
    assert_eq!(std::fs::read_to_string(&chip).unwrap(), "2\n", "its words are the same all along");
    // The same chip pressed after the Terminal had been cleared of the run says so again: the mark follows what the last press found.
    Shell::new().say(&terminal, None, "\x1b[H\x1b[2J\x1b[3J", cx);
    scene.go_to_the_thread(cx);
    scene.press(&chip, cx);
    assert!(excerpt::is_lost(&chip));
    excerpt::clear_lost(&chip);
}

#[gpui_kit::test]
fn words_from_one_project_wait_for_the_same_press_again_before_they_go_to_a_thread_of_another(cx: &mut TestAppContext) {
    let scene = stage(cx, 160);
    let in_project = |scene: &Scene, pane: PaneId, root: &str, cx: &mut TestAppContext| {
        cx.update(|cx| scene.workspace.update(cx, |ws, _| ws.panes.get_mut(&pane).expect("the pane").project = Some(crate::projects::Found::new(PathBuf::from(root), None))));
    };
    in_project(&scene, scene.shell, "/work/app", cx);
    in_project(&scene, scene.thread, "/work/other", cx);
    scene.select_line(SEQ, 1, 1, cx);
    scene.quote(scene.shell, cx);
    assert!(scene.chips(cx).is_empty(), "the first press asks and takes nothing across");
    let asked = scene.note(scene.shell, cx).expect("the question is said where the person is looking");
    assert!(asked.contains("app") && asked.contains("other"), "it says where the words are from and where they would go: {asked}");
    // A press that comes at once is part of the same gesture, and is no answer.
    scene.quote(scene.shell, cx);
    assert!(scene.chips(cx).is_empty());
    // The question was read: the same press again is the answer.
    cx.update(|cx| scene.workspace.update(cx, |ws, _| ws.asking.age_for_test(Duration::from_secs(1))));
    assert!(scene.quote(scene.shell, cx));
    assert_eq!(scene.chips(cx).len(), 1);
    assert_eq!(scene.note(scene.shell, cx), None, "and the question is taken away with its answer");
    // The same Project is asked nothing.
    in_project(&scene, scene.thread, "/work/app", cx);
    scene.select_line(ECHO, 0, 8, cx);
    assert!(scene.quote(scene.shell, cx));
    assert_eq!(scene.chips(cx).len(), 2);
    // A pane that no folder is known for is asked nothing either: there is nothing to tell the two apart by.
    in_project(&scene, scene.thread, "/work/other", cx);
    cx.update(|cx| scene.workspace.update(cx, |ws, _| ws.panes.get_mut(&scene.shell).expect("the pane").project = None));
    scene.select_line(SEQ, 0, 1, cx);
    assert!(scene.quote(scene.shell, cx));
    assert_eq!(scene.chips(cx).len(), 3);
}

#[gpui_kit::test]
fn with_several_threads_and_none_beside_the_shell_the_quote_is_offered_to_the_list_and_goes_to_the_one_that_is_picked(cx: &mut TestAppContext) {
    let (shell, first, second) = (171, 172, 173);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[shell], "shell", window, cx);
        tab_of(&mut ws, &[first], "first", window, cx);
        tab_of(&mut ws, &[second], "second", window, cx);
        ws.active = 0;
        ws
    });
    cx.update(|cx| {
        for pane in [first, second] {
            let terminal = workspace.read(cx).panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&a_conversation(pane), cx));
        }
    });
    cx.run_until_parked();
    let terminal = cx.update(|cx| workspace.read(cx).panes[&shell].terminal.clone());
    let mut marks = Shell::new();
    marks.two_runs(&terminal, cx);
    let (rows, _) = cx.update(|cx| {
        let terminal = terminal.read(cx);
        let term = terminal.term.lock();
        Blocks::of(&term).started_at(SEQ).and_then(|block| block.output_range).expect("the output")
    });
    cx.update(|cx| {
        terminal.update(cx, |terminal, _| {
            let mut selection = Selection::new(SelectionType::Simple, Point::new(Line(rows.0 + 1), Column(0)), Side::Left);
            selection.update(Point::new(Line(rows.0 + 1), Column(0)), Side::Right);
            terminal.term.lock().selection = Some(selection);
        })
    });
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| assert!(ws.quote_terminal_in(shell, window, cx), "a list is opened"))).unwrap();
    let attached = |cx: &mut TestAppContext, pane: PaneId| cx.update(|cx| workspace.read(cx).panes[&pane].chat.as_ref().map(|chat| chat.read(cx).attached()).unwrap_or_default());
    assert!(cx.update(|cx| workspace.read(cx).pick.is_some()), "there is no Thread beside the shell, and there are two: one is picked");
    assert!(attached(cx, first).is_empty() && attached(cx, second).is_empty(), "nothing is quoted until one is picked");
    // The second row of the list that was opened is the one picked. The list is read here and not after the pick: the quote brings the Thread it goes to in front, and the list that the window
    // makes from there starts with the agents of that tab, so its second row is the other Thread then.
    let listed: Vec<PaneId> = cx.update(|cx| workspace.read(cx).pick.as_ref().map(|pick| pick.choices.iter().map(|choice| choice.pane).collect()).unwrap_or_default());
    assert_eq!(listed.len(), 2, "both Threads are listed: {listed:?}");
    assert!(listed.contains(&first) && listed.contains(&second), "and no other pane: {listed:?}");
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.pick_do(1, window, cx))).unwrap();
    assert_eq!(attached(cx, first).len() + attached(cx, second).len(), 1, "the quote went to one Thread");
    assert_eq!(attached(cx, listed[1]).len(), 1, "and it is the one that was picked");
}

/// A chip pressed after the shell spent its time in a tab behind the Thread.
mod hidden;
/// A quote whose record is gone, and the same lines quoted again after a press found them gone.
mod source;
