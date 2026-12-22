//! A program, a login or a Thread that takes the place of the one that the person said yes to, at the same count (`impact::live_items`, `update_boundary_holds`): a pane keeps its number when what runs in
//! it ends and another begins in the same shell, so what is shown is compared by the moment that each came in front of its shell as well (`Item::began`), and the last look stops the restart for the one
//! that the person never saw. Real windows of GPUI's test platform; nothing is installed, nothing quits and no program runs: what is in front of a shell is said by hand, and the moment that it came there
//! is set by hand too, so that no test waits for a clock. Where a window must hold its panes itself for a restart that keeps them to end what runs in them, the test says it is a person's own (`OwnRun`).

use super::impact::OwnRun;
use super::*;
use crate::layout::PaneId;
use crate::restart_impact::Kind;
use crate::workspace::agent_window_move_tests::{give_a_thread, move_it, seat_of};
use crate::workspace::agent_window_tests::{a_conversation, a_first_window};
use crate::workspace::door_tests::tab_of;
use crate::workspace::update_auto_window_tests::{open, phase, settle};
use gpui_kit::{Entity, TestAppContext};

const READY: Phase = Phase::Ready(Language::Same);

/// The person was shown what the restart ends and said yes to it, with no words that only the windows hold to be asked about: the last look compares what ends then with it. `end_panes` is the restart that
/// ends the panes, whose card says what it ends, and otherwise the one that keeps them, which ends what runs in the panes only where the window holds them itself. The press that said yes has put the card at
/// `Leaving`, which is where every last look is made: a card that stands at its button of a restart that ends the panes reads what it shows again at each draw (`update_question_refresh`), and GPUI's test
/// platform draws a window after every update, so a window left at its button would take the Thread that came since for the one that the person was shown.
fn said_yes(cx: &mut TestAppContext, view: &Entity<Workspace>, end_panes: bool) {
    view.update(cx, |ws, cx| {
        let mut inside = Inside::new("0.2.0", Phase::Leaving);
        inside.shown = Some(ws.restart_impact(end_panes, cx));
        ws.update.inside = Some(inside);
        ws.update_drafts_confirmed(cx);
    });
}

/// Whether the last look lets the restart go on: no, where more would end than the person was shown.
fn goes_on(cx: &mut TestAppContext, view: &Entity<Workspace>, end_panes: bool) -> bool {
    view.update(cx, |ws, cx| ws.update_boundary_holds(end_panes, cx))
}

/// How many Terminals, logins on another computer and Threads the restart ends now, in this window and in the windows of the agents that were taken out of it.
fn counts(cx: &mut TestAppContext, view: &Entity<Workspace>, end_panes: bool) -> (usize, usize, usize) {
    view.update(cx, |ws, cx| {
        let impact = ws.restart_impact(end_panes, cx);
        (impact.count(Kind::Terminal), impact.count(Kind::Remote), impact.count(Kind::Thread))
    })
}

/// The program in front of the shell of the pane `pane` came there `ago` seconds ago: a test gives each program that comes after another a smaller number, so that no two are the same moment, and keeps
/// every number under the ten seconds after which a program that ends is announced as finished (`notifications.finished_after`), so that no test announces anything.
fn began_ago(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, ago: u64) {
    view.update(cx, |ws, cx| ws.panes[&pane].terminal.clone().update(cx, |terminal, _| terminal.began_running_ago(Duration::from_secs(ago))));
}

/// The program `program` is in front of the shell of the pane `pane`, and came there `ago` seconds ago.
fn runs(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, program: &str, ago: u64) {
    view.update(cx, |ws, cx| ws.panes[&pane].terminal.clone().update(cx, |terminal, cx| terminal.process_is(program, cx)));
    began_ago(cx, view, pane, ago);
}

/// Nothing runs under the made-up shell of the pane `pane`: the window is not to look in the real process table at a number that may be a program of the machine's (`door_tests::tab_of` pins the same).
fn nothing_runs_under(pane: PaneId) {
    crate::workspace::panes::set_pane_procs_for_test(pane, pane + 100, Vec::new());
}

/// The shell is back in front of the pane `pane`: what ran there is over.
fn over(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) {
    view.update(cx, |ws, cx| ws.panes[&pane].terminal.clone().update(cx, |terminal, cx| terminal.process_is("zsh", cx)));
}

/// A program that ended and another that began in front of the same shell leave the pane's number and the count as they were, and so does a login that was hung up and made again: the yes was for the ones
/// that ran when it was said. The last look stops the restart for either, however the program is named and whichever computer the login is to, and not for the ones that run as they did, nor for one
/// that ended since.
#[gpui_kit::test]
fn a_program_or_a_login_that_took_the_place_of_the_confirmed_one_in_its_pane_stops_the_last_look_and_those_that_went_on_do_not(cx: &mut TestAppContext) {
    let _own = OwnRun::begins();
    let (_guard, handle, first) = a_first_window(cx);
    handle
        .update(cx, |_, window, cx| {
            first.update(cx, |ws, cx| {
                tab_of(ws, &[4], "build", window, cx);
                tab_of(ws, &[5], "login", window, cx);
            })
        })
        .expect("the window is open");
    runs(cx, &first, 4, "sleep", 5);
    runs(cx, &first, 5, "ssh", 5);
    assert_eq!(counts(cx, &first, false), (1, 1, 0), "a window that holds its panes itself ends a program and a login with a restart that keeps them");
    said_yes(cx, &first, false);
    assert!(goes_on(cx, &first, false), "both run as they did");
    // The program ended and another began in the same shell: one program before and one now, and the yes was not for this one.
    over(cx, &first, 4);
    runs(cx, &first, 4, "vim", 3);
    assert_eq!(counts(cx, &first, false), (1, 1, 0), "the count is as it was");
    assert!(!goes_on(cx, &first, false), "the program in the pane is not the one that was confirmed");
    assert!(goes_on(cx, &first, false), "what is shown is what ends now, so a look at what has not changed since goes on");
    // The same program run again is another program.
    over(cx, &first, 4);
    runs(cx, &first, 4, "vim", 2);
    assert!(!goes_on(cx, &first, false), "a program that was begun again is not the one that was confirmed either");
    assert!(goes_on(cx, &first, false));
    // The login was hung up and another one made, to whatever computer.
    over(cx, &first, 5);
    runs(cx, &first, 5, "ssh", 1);
    assert_eq!(counts(cx, &first, false), (1, 1, 0), "the count is as it was");
    assert!(!goes_on(cx, &first, false), "the login in the pane is not the one that was confirmed");
    assert!(goes_on(cx, &first, false));
    // Less to end than was shown is no reason to stop.
    over(cx, &first, 4);
    assert_eq!(counts(cx, &first, false), (0, 1, 0));
    assert!(goes_on(cx, &first, false), "a program that ended since the yes is no new risk");
}

/// An agent that ended and another that began in the same shell of a pane leave the pane's number and the count as they were: the Thread that runs now is not the one that was confirmed, and the last look
/// stops the restart that ends the panes for it. The same Thread, going on, is no reason to stop.
#[gpui_kit::test]
fn a_thread_that_took_the_place_of_the_confirmed_one_in_its_pane_stops_the_last_look_and_the_one_that_went_on_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    give_a_thread(cx, handle, &first, 7, a_conversation());
    began_ago(cx, &first, 7, 5);
    assert_eq!(counts(cx, &first, true), (0, 0, 1), "the restart ends the Thread");
    said_yes(cx, &first, true);
    assert!(goes_on(cx, &first, true), "the Thread goes on as it did");
    // Its agent ended, and the shell is in front of the pane: nothing ends there.
    over(cx, &first, 7);
    assert_eq!(counts(cx, &first, true), (0, 0, 0), "a Thread that ended is nothing that ends");
    assert!(goes_on(cx, &first, true), "less to end than was shown is no reason to stop");
    // Another agent is begun in the same shell, and tells a conversation of its own: one Thread, as before.
    runs(cx, &first, 7, "cursio", 1);
    first.update(cx, |ws, cx| ws.panes[&7].terminal.clone().update(cx, |terminal, cx| terminal.hears(&a_conversation(), cx)));
    assert_eq!(counts(cx, &first, true), (0, 0, 1), "the count is as it was");
    assert!(!goes_on(cx, &first, true), "the Thread in the pane is not the one that was confirmed");
    assert!(goes_on(cx, &first, true), "what is shown is what ends now, so a look at what has not changed since goes on");
}

/// A Thread that was taken out into a window of its own and ended there, while another began in the first window, leaves the count as it was: the Thread that runs now was never shown, and it is in
/// another pane of another window, so the last look stops the restart for it as well.
#[gpui_kit::test]
fn a_thread_that_ended_in_the_window_of_an_agent_while_another_began_in_the_first_window_stops_the_last_look(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| tab_of(ws, &[1], "shell", window, cx))).expect("the window is open");
    give_a_thread(cx, handle, &first, 7, a_conversation());
    assert!(move_it(cx, handle, &first, 7), "the agent is taken out into a window of its own");
    let (_agent_handle, agent) = seat_of(cx, &first, 7);
    assert_eq!(counts(cx, &first, true), (0, 0, 1), "the Thread of the window of the agent ends with the restart");
    said_yes(cx, &first, true);
    assert!(goes_on(cx, &first, true), "the Thread goes on as it did, in the window that it was taken to");
    // That Thread ended, and another one began in the first window.
    agent.update(cx, |ws, cx| ws.panes[&7].terminal.clone().update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Over], cx)));
    give_a_thread(cx, handle, &first, 8, a_conversation());
    assert_eq!(counts(cx, &first, true), (0, 0, 1), "the count is as it was");
    assert!(!goes_on(cx, &first, true), "the yes was for the Thread of the other window");
    assert!(goes_on(cx, &first, true), "what is shown is what ends now");
}

/// A wait for a quiet moment that the person took (`Update when idle`) is no yes to Threads that the card showed before: where a Thread took the place of the one that was shown, at the same count, the
/// wait ends in the question, and nothing is begun. Where the window holds its panes itself the restart ends them, and no agent is at work, so the wait does not hold it back.
#[gpui_kit::test]
fn a_wait_for_a_quiet_moment_asks_and_begins_nothing_over_a_thread_that_took_the_place_of_the_one_that_was_shown(cx: &mut TestAppContext) {
    let _own = OwnRun::begins();
    let (_guard, handle, view) = open(cx, "replaced-wait", "install_updates = false\n", Some(READY), true);
    give_a_thread(cx, handle, &view, 7, a_conversation());
    nothing_runs_under(7);
    // The card showed the Thread of pane 7, and the person took the wait without answering.
    view.update(cx, |ws, cx| {
        let shown = ws.restart_impact(false, cx);
        ws.update.inside.as_mut().expect("the update is ready").shown = Some(shown);
    });
    assert_eq!(counts(cx, &view, false), (0, 0, 1));
    // That Thread ended and another began, in another pane.
    view.update(cx, |ws, cx| ws.panes[&7].terminal.clone().update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Over], cx)));
    give_a_thread(cx, handle, &view, 8, a_conversation());
    nothing_runs_under(8);
    assert_eq!(counts(cx, &view, false), (0, 0, 1), "the count is as it was");
    view.update(cx, |ws, cx| ws.update_restart_when_idle(cx));
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(READY), "the restart was not begun: the Thread that ends now was never asked about");
    assert!(view.update(cx, |ws, _| ws.update.inside.as_ref().is_some_and(|inside| inside.asked.is_some())), "the card asks about it");
    assert!(view.update(cx, |ws, _| ws.update.when_idle.is_none()), "the wait is over: the person's press is what goes on from here");
}

/// The server says that the program `program` is in front of the shell of the pane `pane`, and says nothing of when it came there: what a program that follows another in the same line is told by.
fn in_front(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, program: &str) {
    view.update(cx, |ws, cx| ws.panes[&pane].terminal.clone().update(cx, |terminal, cx| terminal.process_is(program, cx)));
}

/// A program that comes in front of another with no prompt between them (`sleep 100; vim`, `make && cargo run`) never gives the pane back to its shell, so the pane's number, the count and the moment that
/// the shell began the first program are all as the person was shown them, and the server says only that the name in front is another. That is a program that the yes was not for: the last look stops
/// the restart for it, and not for the same program that says its name again.
#[gpui_kit::test]
fn a_program_that_followed_the_confirmed_one_in_the_same_line_stops_the_last_look_and_the_same_one_going_on_does_not(cx: &mut TestAppContext) {
    let _own = OwnRun::begins();
    let (_guard, handle, first) = a_first_window(cx);
    handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| tab_of(ws, &[4], "build", window, cx))).expect("the window is open");
    runs(cx, &first, 4, "sleep", 5);
    assert_eq!(counts(cx, &first, false), (1, 0, 0), "a window that holds its panes itself ends a program with a restart that keeps them");
    said_yes(cx, &first, false);
    assert!(goes_on(cx, &first, false), "it runs as it did");
    // The server says the name again, as it does at each look: the same program.
    in_front(cx, &first, 4, "sleep");
    assert!(goes_on(cx, &first, false), "the same program, said again, is the one that was confirmed");
    // The first program ended and another began in the same line: the shell was never in front, and the pane is told by its number and the count only.
    in_front(cx, &first, 4, "vim");
    assert_eq!(counts(cx, &first, false), (1, 0, 0), "the count is as it was");
    assert!(!goes_on(cx, &first, false), "the program that follows in the line is not the one that was confirmed");
    assert!(goes_on(cx, &first, false), "what is shown is what ends now, so a look at what has not changed since goes on");
    // And a third in the same line is a start again.
    in_front(cx, &first, 4, "less");
    assert!(!goes_on(cx, &first, false), "each program that follows is one that nobody was shown");
    assert!(goes_on(cx, &first, false));
}

/// The shell of the pane `pane` says that the line it ran is over (the mark that closes a line that began): what that line ran is gone, whatever a look of the server has found since.
fn line_over(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) {
    view.update(cx, |ws, cx| ws.panes[&pane].terminal.clone().update(cx, |terminal, cx| terminal.command_over(Some(0), cx)));
}

/// A program or a login that the next command line began under the same name, in the same pane, before any look of the server found the shell in front: the pane's number, the count, the name and the moment
/// are all as the person was shown them, and no session was ever said, so only the shell's own word that the first line was over tells the two runs apart (`Item::lines_over`). The last look stops the restart
/// for the second run, and not for what only goes on: the same names said again at each look, and a shell that runs lines at its prompt in another pane.
#[gpui_kit::test]
fn a_program_or_a_login_of_the_same_name_that_the_next_line_began_stops_the_last_look_and_what_only_goes_on_does_not(cx: &mut TestAppContext) {
    let _own = OwnRun::begins();
    let (_guard, handle, first) = a_first_window(cx);
    handle
        .update(cx, |_, window, cx| {
            first.update(cx, |ws, cx| {
                tab_of(ws, &[4], "build", window, cx);
                tab_of(ws, &[5], "login", window, cx);
                tab_of(ws, &[6], "shell", window, cx);
            })
        })
        .expect("the window is open");
    runs(cx, &first, 4, "sleep", 5);
    runs(cx, &first, 5, "ssh", 5);
    assert_eq!(counts(cx, &first, false), (1, 1, 0), "a window that holds its panes itself ends a program and a login with a restart that keeps them");
    said_yes(cx, &first, false);
    assert!(goes_on(cx, &first, false), "both run as they did");
    // What goes on is the same run: the server says the names again at each look, and the shell of pane 6 runs lines at its prompt, which holds nothing.
    in_front(cx, &first, 4, "sleep");
    in_front(cx, &first, 5, "ssh");
    line_over(cx, &first, 6);
    line_over(cx, &first, 6);
    assert!(goes_on(cx, &first, false), "the same programs said again and lines that ended at another prompt are no new risk");
    // The line of pane 4 was over and the next one ran the same program, and no look found the shell in front between the two.
    line_over(cx, &first, 4);
    in_front(cx, &first, 4, "sleep");
    assert_eq!(counts(cx, &first, false), (1, 1, 0), "the count is as it was");
    assert!(!goes_on(cx, &first, false), "the program that the next line began is not the one that was confirmed, whatever it is called");
    assert!(goes_on(cx, &first, false), "what is shown is what ends now, so a look at what has not changed since goes on");
    // The login was hung up and the next line made one again, to whatever computer.
    line_over(cx, &first, 5);
    in_front(cx, &first, 5, "ssh");
    assert_eq!(counts(cx, &first, false), (1, 1, 0), "the count is as it was");
    assert!(!goes_on(cx, &first, false), "the login that the next line made is not the one that was confirmed");
    assert!(goes_on(cx, &first, false));
    // Less to end than was shown is no reason to stop, and a program that ended is no new one.
    line_over(cx, &first, 4);
    over(cx, &first, 4);
    assert_eq!(counts(cx, &first, false), (0, 1, 0));
    assert!(goes_on(cx, &first, false), "a program that ended since the yes is no new risk");
}

/// The shell of the pane `pane` says that a line is over that began `ago` seconds ago: a line that was typed to something that the program in front runs inside itself began after the program came in front, and the
/// line that began the program began before it.
fn line_over_that_began_ago(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, ago: u64) {
    view.update(cx, |ws, cx| ws.panes[&pane].terminal.clone().update(cx, |terminal, cx| terminal.command_over_that_began_ago(Duration::from_secs(ago), cx)));
}

/// A program or a login that runs a shell of its own for the person (`sudo -s`, `script`, a login to a computer whose shell says the same marks as the pane's) says the end of each line that is typed to it, and so does a
/// program that has marks of its own. Each of those lines began after the program came in front, so none is the end of the program that the person said yes to, and the last look goes on for them. The end of the line that
/// began the program is the end of the program, and the run that the next line makes under the same name is stopped for.
#[gpui_kit::test]
fn lines_that_were_typed_inside_the_confirmed_program_or_login_are_no_new_risk_and_the_line_that_began_it_is(cx: &mut TestAppContext) {
    let _own = OwnRun::begins();
    let (_guard, handle, first) = a_first_window(cx);
    handle
        .update(cx, |_, window, cx| {
            first.update(cx, |ws, cx| {
                tab_of(ws, &[4], "build", window, cx);
                tab_of(ws, &[5], "login", window, cx);
            })
        })
        .expect("the window is open");
    runs(cx, &first, 4, "sudo", 20);
    runs(cx, &first, 5, "ssh", 20);
    assert_eq!(counts(cx, &first, false), (1, 1, 0), "a window that holds its panes itself ends a program and a login with a restart that keeps them");
    said_yes(cx, &first, false);
    assert!(goes_on(cx, &first, false), "both run as they did");
    // Lines that were typed inside the program and inside the login, long after both came in front.
    for ago in [12, 7, 2] {
        line_over_that_began_ago(cx, &first, 4, ago);
        line_over_that_began_ago(cx, &first, 5, ago);
    }
    assert_eq!(counts(cx, &first, false), (1, 1, 0), "the count is as it was");
    assert!(goes_on(cx, &first, false), "what is typed inside the program and the login is no new risk");
    // The line that began the program began before it came in front, and the next line ran the same program before any look of the server found the shell in front.
    line_over_that_began_ago(cx, &first, 4, 30);
    in_front(cx, &first, 4, "sudo");
    assert!(!goes_on(cx, &first, false), "the program that the next line began is not the one that was confirmed");
    assert!(goes_on(cx, &first, false), "what is shown is what ends now, so a look at what has not changed since goes on");
    // The same for the login.
    line_over_that_began_ago(cx, &first, 5, 30);
    in_front(cx, &first, 5, "ssh");
    assert!(!goes_on(cx, &first, false), "the login that the next line made is not the one that was confirmed");
    assert!(goes_on(cx, &first, false));
}

/// The server says that the program in front of the shell of the pane `pane` is the one of number `run` (`Reply::Info::front`): it gives each program that takes the front a number of its own, by the group the
/// program leads and when it began, so another number is another program whatever it is called and whatever it was started with.
fn front_is(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, run: u32) {
    view.update(cx, |ws, cx| ws.panes[&pane].terminal.clone().update(cx, |terminal, _| terminal.front_is(run)));
}

/// A program or a login that was begun again under the same name and with the same command, where the shell says nothing of its lines (it marks none, or the command was over before the mark was heard) and no
/// look of the server found the shell in front between the two: the pane's number, the count, the name, the moment and the lines that were over are all as the person was shown them. Only the number that the
/// server gives each program that takes the front tells the two runs apart (`Item::front_swaps`). The last look stops the restart for the second run, and not for what only goes on: the same names and numbers said
/// again at each look, and a pane that the server has said no number of, where the first number that it says after the yes is only what the next is compared with.
#[gpui_kit::test]
fn a_program_or_a_login_of_the_same_name_that_the_server_saw_another_take_the_front_stops_the_last_look_and_what_only_goes_on_does_not(cx: &mut TestAppContext) {
    let _own = OwnRun::begins();
    let (_guard, handle, first) = a_first_window(cx);
    handle
        .update(cx, |_, window, cx| {
            first.update(cx, |ws, cx| {
                tab_of(ws, &[4], "build", window, cx);
                tab_of(ws, &[5], "login", window, cx);
                tab_of(ws, &[6], "older", window, cx);
            })
        })
        .expect("the window is open");
    runs(cx, &first, 4, "sleep", 5);
    runs(cx, &first, 5, "ssh", 5);
    runs(cx, &first, 6, "make", 5);
    // The server has said which program is in front of panes 4 and 5, and none of pane 6 (a server of the build before does not).
    front_is(cx, &first, 4, 1);
    front_is(cx, &first, 5, 1);
    assert_eq!(counts(cx, &first, false), (2, 1, 0), "a window that holds its panes itself ends two programs and a login with a restart that keeps them");
    said_yes(cx, &first, false);
    assert!(goes_on(cx, &first, false), "all of them run as they did");
    // What goes on is the same run: the server says the same names and numbers again at each look.
    in_front(cx, &first, 4, "sleep");
    in_front(cx, &first, 5, "ssh");
    in_front(cx, &first, 6, "make");
    front_is(cx, &first, 4, 1);
    front_is(cx, &first, 5, 1);
    assert!(goes_on(cx, &first, false), "the same programs, said again, are no new risk");
    // The command of pane 4 ended and the same command was begun again between two looks of the server: the same name, no mark of the shell's line, and no look found the shell in front.
    in_front(cx, &first, 4, "sleep");
    front_is(cx, &first, 4, 2);
    assert_eq!(counts(cx, &first, false), (2, 1, 0), "the count is as it was");
    assert!(!goes_on(cx, &first, false), "the program that was begun again is not the one that was confirmed, whatever it is called");
    assert!(goes_on(cx, &first, false), "what is shown is what ends now, so a look at what has not changed since goes on");
    // The login was hung up and made again, to whatever computer, in the same way.
    front_is(cx, &first, 5, 2);
    assert_eq!(counts(cx, &first, false), (2, 1, 0), "the count is as it was");
    assert!(!goes_on(cx, &first, false), "the login that was made again is not the one that was confirmed");
    assert!(goes_on(cx, &first, false));
    // Pane 6 is told by its name and its lines alone, as it was: the first number that the server says of it is what the next is compared with, and no change.
    front_is(cx, &first, 6, 9);
    assert!(goes_on(cx, &first, false), "the first number of a pane is no new risk");
    front_is(cx, &first, 6, 10);
    assert!(!goes_on(cx, &first, false), "a number that is another after it is");
    assert!(goes_on(cx, &first, false));
    // Less to end than was shown is no reason to stop.
    over(cx, &first, 4);
    assert_eq!(counts(cx, &first, false), (1, 1, 0));
    assert!(goes_on(cx, &first, false), "a program that ended since the yes is no new risk");
}

/// The agent of a Thread that was quit and begun again under the same name, between two looks of the server, in the same pane: the count, the moment and the session that it said are as they were, and the
/// number that the server gives the program that took the front is what tells it from the one that the person said yes to. The Thread that goes on is no reason to stop.
#[gpui_kit::test]
fn a_thread_whose_agent_the_server_saw_another_take_the_front_of_stops_the_last_look_and_the_one_that_went_on_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    give_a_thread(cx, handle, &first, 7, a_conversation());
    began_ago(cx, &first, 7, 5);
    front_is(cx, &first, 7, 1);
    assert_eq!(counts(cx, &first, true), (0, 0, 1), "the restart ends the Thread");
    said_yes(cx, &first, true);
    front_is(cx, &first, 7, 1);
    assert!(goes_on(cx, &first, true), "the Thread goes on as it did, and the server says its number again");
    front_is(cx, &first, 7, 2);
    assert_eq!(counts(cx, &first, true), (0, 0, 1), "the count is as it was");
    assert!(!goes_on(cx, &first, true), "the program in front of the pane is not the one that was confirmed");
    assert!(goes_on(cx, &first, true), "what is shown is what ends now, so a look at what has not changed since goes on");
}

#[gpui_kit::test]
fn the_same_agent_opening_another_conversation_in_place_needs_a_new_restart_confirmation(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    give_a_thread(cx, handle, &first, 7, a_conversation());
    began_ago(cx, &first, 7, 5);
    let tells = |cx: &mut TestAppContext, session: &str| {
        first.update(cx, |ws, cx| ws.panes[&7].terminal.clone().update(cx, |terminal, _| terminal.agent_says_session(session)));
    };
    tells(cx, "first");
    said_yes(cx, &first, true);
    tells(cx, "first");
    assert!(goes_on(cx, &first, true));
    tells(cx, "second");
    assert_eq!(counts(cx, &first, true), (0, 0, 1));
    assert!(!goes_on(cx, &first, true), "the previous conversation was the one at risk when the person agreed");
    assert!(goes_on(cx, &first, true));
}
