//! When the program in front came in front (`Terminal::program_started`): a program that came after the prompt of the shell, and one that came in front of another program with no prompt between them
//! (`a; b`, `a && b`), which the server tells only by its name. And how many command lines the shell said were over (`Terminal::commands_ended`), which is what tells a program from the same program that the
//! next line began when no look found the shell in front between the two. The pane alone: nothing is started, and the test says what is in front.

use super::*;
use crate::testkit::wire::pane_info_for_test;
use crate::theme::{Appearance, Theme};
use gpui_kit::{AppContext as _, Entity, TestAppContext};

/// A terminal that is attached to nothing, with a shell in front of it.
fn pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(id), palette, cx)));
    session.unregister(id);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.process_is("zsh", cx)));
    (session, terminal)
}

/// The server says that `process` is in front, in `folder` when it says where.
fn is_in_front(cx: &mut TestAppContext, terminal: &Entity<Terminal>, process: &str, folder: Option<&str>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.apply_process(process.to_string(), folder.map(str::to_string), cx)));
}

/// The program in front came `ago` seconds ago, as one in a pane that was left alone for a while did (no test waits for a clock).
fn began_ago(cx: &mut TestAppContext, terminal: &Entity<Terminal>, ago: u64) {
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.began_running_ago(Duration::from_secs(ago))));
}

fn started(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Option<Instant> {
    cx.update(|cx| terminal.read(cx).program_started())
}

/// How many command lines of the pane's shell have been said to be over.
fn lines_over(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> u32 {
    cx.update(|cx| terminal.read(cx).commands_ended())
}

/// The shell says that the line it ran is over: the mark that closes a line that began.
fn line_over(cx: &mut TestAppContext, terminal: &Entity<Terminal>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.command_over(Some(0), cx)));
}

/// The window hears `incoming`, as the pane's pump hands it over.
fn hears(cx: &mut TestAppContext, terminal: &Entity<Terminal>, incoming: Vec<Incoming>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.handle_events(incoming, cx)));
}

/// The shell says that a line is over that began `began` seconds ago and ended `ended` seconds ago, by the clock that the marks of a prompt are stamped with.
fn line_that_began_over(cx: &mut TestAppContext, terminal: &Entity<Terminal>, began: u64, ended: u64) {
    let now = crate::marks::now();
    let ago = |seconds: u64| now.saturating_sub(seconds * 1000);
    hears(cx, terminal, vec![Incoming::CommandDone(crate::osc::Finished { exit: Some(0), started: Some(ago(began)), ended: ago(ended) })]);
}

#[gpui_kit::test]
fn a_program_that_came_in_front_of_another_with_no_prompt_between_is_a_start_of_its_own(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7963, cx);
    assert_eq!(started(cx, &terminal), None, "a shell is in front: no program came");
    is_in_front(cx, &terminal, "sleep", None);
    assert!(started(cx, &terminal).is_some(), "a program came in front of the shell");
    began_ago(cx, &terminal, 5);
    let first = started(cx, &terminal);
    // The same program, said again or in another folder, is the one that began.
    is_in_front(cx, &terminal, "sleep", None);
    is_in_front(cx, &terminal, "sleep", Some("/tmp/elsewhere"));
    assert_eq!(started(cx, &terminal), first, "the same name is the same program, wherever it works");
    // Another one comes in front of it in the same line: the shell is not between them to say that it began.
    is_in_front(cx, &terminal, "vim", None);
    assert!(started(cx, &terminal) > first, "a name that is another is a program that came in front: {:?} after {first:?}", started(cx, &terminal));
    // Each program that follows is a start of its own, and a name that was in front before is another program again.
    for (ago, name) in [(4, "less"), (3, "sleep")] {
        began_ago(cx, &terminal, ago);
        let held = started(cx, &terminal);
        is_in_front(cx, &terminal, name, None);
        assert!(started(cx, &terminal) > held, "{name} came in front of the program before it");
    }
    // The shell is back: nothing runs, and the next program is a start of its own.
    is_in_front(cx, &terminal, "zsh", None);
    assert_eq!(started(cx, &terminal), None, "the shell is back in front");
    is_in_front(cx, &terminal, "vim", None);
    assert!(started(cx, &terminal).is_some(), "a program came in front of the shell again");
}

#[gpui_kit::test]
fn the_clock_of_the_first_program_goes_on_when_another_follows_it_in_the_line(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7964, cx);
    is_in_front(cx, &terminal, "sleep", None);
    began_ago(cx, &terminal, 5);
    is_in_front(cx, &terminal, "vim", None);
    let ran = cx.update(|cx| terminal.read(cx).running_for()).expect("a program runs");
    assert!(ran >= Duration::from_secs(5), "how long the line has run is not begun again by the program that follows in it: {ran:?}");
}

#[gpui_kit::test]
fn only_a_command_line_that_the_shell_said_was_over_is_counted_and_nothing_that_a_program_does_is(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7958, cx);
    assert_eq!(lines_over(cx, &terminal), 0, "no line has run in a shell that was just begun");
    // The first prompt of a shell, and a prompt that nothing was typed at, close no line that began: no program ended there.
    hears(cx, &terminal, vec![Incoming::CommandDone(crate::osc::Finished { exit: Some(0), started: None, ended: 9 })]);
    assert_eq!(lines_over(cx, &terminal), 0, "a mark that closes no line that began is no end of a program");
    is_in_front(cx, &terminal, "sleep", None);
    began_ago(cx, &terminal, 5);
    // What a program in front of the shell does: it prints, titles its window, rings, asks to be noticed, and the server looks at it again, in another folder as well.
    hears(
        cx,
        &terminal,
        vec![
            Incoming::Pty(PtyEvent::Wakeup),
            Incoming::Pty(PtyEvent::Title("sleep 100".to_string())),
            Incoming::Pty(PtyEvent::Bell),
            Incoming::Notice(crate::osc::Notice { title: None, body: "still going".to_string() }),
            Incoming::Pty(PtyEvent::ResetTitle),
        ],
    );
    is_in_front(cx, &terminal, "sleep", None);
    is_in_front(cx, &terminal, "sleep", Some("/tmp/elsewhere"));
    assert_eq!(lines_over(cx, &terminal), 0, "nothing that a program does is the shell saying that its line is over");
    // The shell says each line over once, and that is what is counted.
    line_over(cx, &terminal);
    assert_eq!(lines_over(cx, &terminal), 1);
    line_over(cx, &terminal);
    assert_eq!(lines_over(cx, &terminal), 2);
}

#[gpui_kit::test]
fn the_same_program_that_the_next_line_began_is_told_from_the_first_by_the_lines_that_were_over_between(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7959, cx);
    is_in_front(cx, &terminal, "sleep", None);
    began_ago(cx, &terminal, 5);
    let first = (started(cx, &terminal), lines_over(cx, &terminal));
    // The same program, going on, is the same run however often the server says its name.
    is_in_front(cx, &terminal, "sleep", None);
    assert_eq!((started(cx, &terminal), lines_over(cx, &terminal)), first, "the same run is the same");
    // The shell says that its line is over, and the next line runs the same program before any look of the server found the shell in front: the name is said again, and nothing else says that it is another run.
    line_over(cx, &terminal);
    is_in_front(cx, &terminal, "sleep", None);
    let again = (started(cx, &terminal), lines_over(cx, &terminal));
    assert_ne!(again, first, "the program that the next line began is not the one that ran before it");
    assert_eq!(again.1, first.1 + 1, "the shell said one line over, and the count says so");
    // Going on, that program is one run again.
    is_in_front(cx, &terminal, "sleep", Some("/tmp/elsewhere"));
    assert_eq!((started(cx, &terminal), lines_over(cx, &terminal)), again, "and it stays the same run");
}

/// A program that runs a shell of its own for the person (`sudo -s`, `script`, a login to a computer whose shell says the same marks as the pane's) says the end of each line that is typed to it, and so does a
/// program that has marks of its own. Each of those lines began after the program came in front of the shell, so none of them is the end of the program: only the line that began it is.
#[gpui_kit::test]
fn a_line_that_was_typed_inside_the_program_in_front_is_no_end_of_it_and_the_line_that_began_it_is(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7960, cx);
    is_in_front(cx, &terminal, "ssh", None);
    began_ago(cx, &terminal, 20);
    let run = (started(cx, &terminal), lines_over(cx, &terminal));
    line_that_began_over(cx, &terminal, 15, 14);
    line_that_began_over(cx, &terminal, 9, 8);
    line_that_began_over(cx, &terminal, 3, 0);
    assert_eq!((started(cx, &terminal), lines_over(cx, &terminal)), run, "what is typed inside the program changes nothing of the run");
    // The line that began the program began before the program came in front of the shell: its end is the end of the program.
    line_that_began_over(cx, &terminal, 30, 0);
    assert_eq!(lines_over(cx, &terminal), run.1 + 1, "the end of the line that began the program is counted");
}

/// Two runs of one name that follow each other before any look of the server finds the shell in front: the window still says that the program came in front at the first, which is before the end of the line that
/// began it, so what it says is of the run that ended, and the line of the run after it began with the shell in front. A look that then finds another program in front says a run that began after those lines
/// ended, and what is typed inside that one is its own again.
#[gpui_kit::test]
fn the_runs_of_a_name_that_follow_each_other_before_a_look_are_each_told_by_the_line_that_began_them(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7961, cx);
    is_in_front(cx, &terminal, "sleep", None);
    began_ago(cx, &terminal, 35);
    line_that_began_over(cx, &terminal, 50, 25);
    assert_eq!(lines_over(cx, &terminal), 1, "the line that began the program");
    line_that_began_over(cx, &terminal, 20, 10);
    assert_eq!(lines_over(cx, &terminal), 2, "the line of the run that came after it began with the shell in front, and is the shell's own");
    is_in_front(cx, &terminal, "zsh", None);
    is_in_front(cx, &terminal, "vim", None);
    began_ago(cx, &terminal, 5);
    line_that_began_over(cx, &terminal, 3, 0);
    assert_eq!(lines_over(cx, &terminal), 2, "a line that was typed inside the program that came in front since is not counted");
    line_that_began_over(cx, &terminal, 8, 0);
    assert_eq!(lines_over(cx, &terminal), 3, "the line that began it is");
}
