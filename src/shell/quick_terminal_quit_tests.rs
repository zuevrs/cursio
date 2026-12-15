//! Quit and the shell of the Quick Terminal. The panel's shell is a session of this process, not one of the server that keeps the panes of the window, so Quit hangs it up and what runs in it
//! ends. A shell at its prompt loses nothing and Quit goes at once; a program that runs in it asks first, once, as the panes ask at `Quit and End All Panes`: the first press says what ends
//! and says no, and the same press again, after the time to read the words, quits. The shell is GPUI's test platform's over a session that is closed; the program is said by hand.

use super::*;
use crate::config::{Config, State};
use crate::quick_terminal::Kept;
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

pub(super) struct Opened {
    _guard: crate::probe::WindowGuard,
    pub(super) handle: AnyWindowHandle,
    pub(super) shell: Entity<Shell>,
}

impl Drop for Opened {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
        crate::panel::pretend_pointer(None);
        let _ = std::fs::remove_file(Kept::place());
    }
}

pub(super) fn opened(cx: &mut TestAppContext) -> Opened {
    let guard = crate::probe::lock_window();
    let _ = std::fs::remove_file(Kept::place());
    crate::welcome_ui::stand_in_agents(Vec::new());
    let mut config = Config::default();
    config.quick_terminal.enabled = true;
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// The key of the whole system: the panel comes up with its shell.
pub(super) fn press(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.command(Command::ToggleQuickTerminal, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// What the shell of the panel is told is in front of it: a program, or its own prompt.
pub(super) fn runs(cx: &mut TestAppContext, o: &Opened, program: &str) {
    let terminal = o.shell.read_with(cx, |shell, _| shell.quick_terminal_shell()).expect("the panel has a shell");
    terminal.update(cx, |terminal, cx| terminal.process_is(program, cx));
}

/// What Quit would say at this moment: the question, or nothing when it goes on.
fn says(cx: &mut TestAppContext, o: &Opened, at: Instant) -> Option<&'static str> {
    o.shell.update(cx, |shell, cx| shell.quick_terminal_quit_says(at, cx))
}

#[gpui_kit::test]
fn a_window_with_no_panel_and_a_shell_at_its_prompt_quit_without_a_question(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert_eq!(says(cx, &o, Instant::now()), None, "no panel was ever up: no shell to hang up");
    press(cx, &o);
    assert_eq!(says(cx, &o, Instant::now()), None, "the shell of the panel is at its prompt: nothing is lost");
}

#[gpui_kit::test]
fn a_program_that_runs_in_the_panel_is_asked_about_once_and_the_press_after_the_reading_time_quits(cx: &mut TestAppContext) {
    let o = opened(cx);
    press(cx, &o);
    runs(cx, &o, "sleep");
    let first = Instant::now();
    let words = says(cx, &o, first).expect("a program runs: Quit asks");
    assert!(words.contains("quick terminal") && words.contains("Quit again"), "{words}");
    assert!(says(cx, &o, first + Duration::from_millis(100)).is_some(), "a double press is no answer");
    assert_eq!(says(cx, &o, first + Duration::from_secs(1)), None, "the press after the time to read it is the answer");
    assert!(says(cx, &o, first + Duration::from_secs(2)).is_some(), "and the next one asks again: the answer was for that question only");
}

#[gpui_kit::test]
fn a_program_that_ended_before_the_second_press_asks_nothing_and_a_question_forgets_when_nothing_runs(cx: &mut TestAppContext) {
    let o = opened(cx);
    press(cx, &o);
    runs(cx, &o, "sleep");
    let first = Instant::now();
    assert!(says(cx, &o, first).is_some());
    // The program ended: the shell is at its prompt again, and the question that stood is not the answer of a press after it.
    runs(cx, &o, "zsh");
    assert_eq!(says(cx, &o, first + Duration::from_secs(1)), None, "nothing runs now: Quit goes");
    runs(cx, &o, "sleep");
    assert!(says(cx, &o, first + Duration::from_secs(2)).is_some(), "a new program is a new question, however long ago the last was asked");
}

#[gpui_kit::test]
fn quit_and_quit_and_end_both_wait_for_the_second_press_while_a_program_runs_in_the_panel(cx: &mut TestAppContext) {
    let o = opened(cx);
    press(cx, &o);
    runs(cx, &o, "sleep");
    // Quit presses once, and does not quit: the question stands, so that the press a moment after the reading time answers it.
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.quit(window, cx))).expect("the window is open");
    assert_eq!(says(cx, &o, Instant::now() + Duration::from_secs(1)), None, "Quit asked, so a press after the reading time is the answer");
    // The same for the one that ends the panes' sessions as well: no pane is alive here, so only the panel's question is asked.
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.quit_and_end(EndAsked::ByCommand, window, cx))).expect("the window is open");
    assert_eq!(says(cx, &o, Instant::now() + Duration::from_secs(1)), None, "Quit and End All Panes asked as well");
}

/// A Thread that works, in a pane of the window's own: what the question of `Quit and End All Panes` counts.
fn a_session_works(cx: &mut TestAppContext, o: &Opened) {
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                let hello = crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: true, session: None };
                let events = [crate::chat::Event::Reset, hello, crate::chat::Event::Started];
                shell.local().update(cx, |ws, cx| ws.thread_for_test(91, &events, window, cx));
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// Every note that a pane of the first window says: what stands asked.
fn notes(cx: &mut TestAppContext, o: &Opened) -> Vec<String> {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).notes_for_test())
}

fn asks_before_ending(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.update(cx, |shell, cx| shell.asks_before_ending(EndAsked::ByCommand, cx))
}

#[gpui_kit::test]
fn quit_and_end_with_a_session_and_a_program_in_the_panel_asks_one_question_and_one_press_answers_it(cx: &mut TestAppContext) {
    let o = opened(cx);
    press(cx, &o);
    runs(cx, &o, "sleep");
    a_session_works(cx, &o);
    assert!(asks_before_ending(cx, &o), "the first press asks");
    assert_eq!(notes(cx, &o).len(), 1, "ONE question stands, and it is the window's: {:?}", notes(cx, &o));
    assert!(asks_before_ending(cx, &o), "a double press is no answer");
    o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
    assert!(!asks_before_ending(cx, &o), "the press after the time to read it answers for the session and for the program together: the end goes on");
    assert!(notes(cx, &o).is_empty(), "and no second question was put or is left standing: {:?}", notes(cx, &o));
    assert!(says(cx, &o, Instant::now()).is_some(), "the panel's own question was never started, so the next Quit would ask it afresh");
}

#[gpui_kit::test]
fn quit_and_end_with_only_a_program_in_the_panel_asks_the_panels_question_alone(cx: &mut TestAppContext) {
    let o = opened(cx);
    press(cx, &o);
    runs(cx, &o, "sleep");
    assert!(asks_before_ending(cx, &o), "the first press asks");
    assert_eq!(notes(cx, &o).len(), 1, "one question stands: {:?}", notes(cx, &o));
    assert!(says(cx, &o, Instant::now() + Duration::from_secs(1)).is_none(), "and it is the question of the panel: the press after the reading time answers it");
}
