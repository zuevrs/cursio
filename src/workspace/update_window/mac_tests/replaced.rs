//! A program of the quick terminal that takes the place of the one that the card asked about, at the same count (`update_window/impact.rs`): the shell of the quick terminal keeps its identity when a program
//! ends and another begins in it, so what was asked about and answered is told from what runs now by the moment that the program came in front of the shell (`Item::began`), at the press that would answer,
//! at the last look after the answer, and at the last look of a wait for a quiet moment that began after the program that was asked about had ended. The kit, the windows and the stand-ins are those of
//! the tests above (`mac_tests.rs`); every place is the test's own, nothing here starts a program of the system, and the moment that a program came in front of the shell is set by hand, so that no test waits.

use super::*;

/// The program that is in front of the shell of the panel came there `ago` seconds ago: a test gives each program that comes after another a smaller number, so that no two are the same moment, and keeps
/// every number under the ten seconds after which a program that ends is announced as finished (`notifications.finished_after`), so that no test announces anything.
fn began(cx: &mut TestAppContext, terminal: &Entity<Terminal>, ago: u64) {
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.began_running_ago(Duration::from_secs(ago))));
}

/// A press of the button of the card with nothing heard after it: the card is as it is drawn, and what the press began in the background waits to be heard (`settle`).
fn press_taken(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.update_press(0, window, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn a_login_replacing_a_local_program_in_the_quick_terminal_is_named_before_restart(cx: &mut TestAppContext) {
    use crate::restart_impact::{Impact, Item, Kind, QUICK_TERMINAL};

    let _clock = crate::widgets::step_clock_in_test();
    let kit = kit("mac-window-quick-login", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    let shell = a_shell_of_the_panel(cx, &view, "sleep");
    press_at_once(cx, handle, &view);
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS));
    for (program, kind) in [("ssh", Kind::Remote), ("ssh-agent", Kind::Terminal)] {
        runs(cx, &shell, "zsh");
        runs(cx, &shell, program);
        crate::widgets::advance_clock(READ_FOR);
        press_at_once(cx, handle, &view);
        let fresh = cx.update(|cx| view.read(cx).restart_impact(false, cx));
        assert_eq!(fresh.count(kind), 1, "{program}");
        let expected = Impact::known([Item::new(kind, QUICK_TERMINAL)]);
        assert_eq!(detail(cx, &view), impact::held_words(Some(&expected)), "{program}");
        assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)));
        assert!(nothing_moved(&kit) && quits.get() == 0);
    }
}

/// The card asked about the program of the quick terminal and its line could be read, but the program ended and another began in the shell before the person answered: one program before and one after.
/// The press that would have answered is not the answer to the one that runs now. Nothing is moved, the card asks again with the program on its own line, and the press after the time to read that is the
/// answer.
#[gpui_kit::test]
fn a_program_that_took_the_place_of_the_one_the_card_asked_about_is_asked_about_anew_at_the_press(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let kit = kit("mac-window-replaced-press", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    let shell = a_shell_of_the_panel(cx, &view, "sleep");
    began(cx, &shell, 5);
    press_at_once(cx, handle, &view);
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS), "the card asked about the program");
    // The program is over and another one runs in the shell, before the card was drawn again; the line could be read.
    runs(cx, &shell, "zsh");
    runs(cx, &shell, "vim");
    began(cx, &shell, 3);
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the yes was for the other program: the card stays at its button");
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS), "and asks about the program that runs now");
    assert!(nothing_moved(&kit) && quits.get() == 0, "nothing was replaced, started or ended");
    assert!(!cx.update(|cx| view.read(cx).update_is_leaving()));
    // The press after the line could be read is the answer: the new app is put in place, the helper is started and the window quits, once.
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
}

/// The person said yes to the program that the card asked about and the copy was begun to be put in place; before that is heard the program ends and another takes its place in the shell, at the same
/// count. The last look stops the restart as it does for a program that began since: the old app is put back, the copy is in its stage again, nothing is started, and the card asks about the program that
/// runs now. The press after the time to read it goes on from the same copy.
#[gpui_kit::test]
fn a_program_that_took_the_place_of_the_one_the_person_said_yes_to_stops_the_restart_at_its_last_look(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let kit = kit("mac-window-replaced-late", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    let shell = a_shell_of_the_panel(cx, &view, "sleep");
    began(cx, &shell, 5);
    press_at_once(cx, handle, &view);
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS), "the card asked about the program");
    // The line could be read, and the person says yes: the copy begins to be put in place in the background.
    crate::widgets::advance_clock(READ_FOR);
    press_taken(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the yes was taken");
    // Before that step is heard the program ends and another one begins in the same shell.
    runs(cx, &shell, "zsh");
    runs(cx, &shell, "vim");
    began(cx, &shell, 3);
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the last look put the old app back");
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS), "and the card asks about the program that runs now");
    assert!(nothing_moved(&kit) && quits.get() == 0, "nothing was replaced, started or ended");
    assert_eq!(kit.version_of(&kit.app), INSTALLED, "the person has the app that ran");
    assert_eq!(kit.version_of(&kit.stage()), NEWEST, "and the copy waits in its stage, so that the press that comes next can go on from it");
    assert!(!cx.update(|cx| view.read(cx).update_is_leaving()));
    // The press after the line could be read is the answer, and the copy goes in once.
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
}

/// The card asked about a program of the quick terminal, the program ended, and the person took the wait for a quiet moment (`Update when idle`): nothing would end, so the restart goes on at once, in the
/// background. Before that is heard another program begins in the shell, which is one program as it was before and one that the card never asked about. The last look stops the restart, the wait is over,
/// and the card asks about the program that runs now.
#[gpui_kit::test]
fn a_wait_for_a_quiet_moment_stops_at_the_last_look_for_a_program_that_took_the_place_of_the_one_that_ended(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let kit = kit("mac-window-replaced-idle", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    let shell = a_shell_of_the_panel(cx, &view, "sleep");
    began(cx, &shell, 5);
    press_at_once(cx, handle, &view);
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS), "the card asked");
    // The program is over before the card is drawn again, and the person takes the wait: nothing ends, so the restart begins in the background.
    runs(cx, &shell, "zsh");
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_restart_when_idle(cx)));
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "nothing is asked: no program is left to end");
    // Before that step is heard another program begins in the same shell.
    runs(cx, &shell, "vim");
    began(cx, &shell, 3);
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the last look put the old app back");
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS), "and the card asks about the program that runs now");
    assert!(nothing_moved(&kit) && quits.get() == 0, "nothing was replaced, started or ended");
    assert!(cx.update(|cx| view.read(cx).update.when_idle.is_none()), "the wait is over: the person's press is what goes on from here");
    assert_eq!(kit.version_of(&kit.app), INSTALLED, "the person has the app that ran");
    assert_eq!(kit.version_of(&kit.stage()), NEWEST, "and the copy waits in its stage");
    // The press after the line could be read is the answer.
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
}

/// The shell of the panel says that the line it ran is over (the mark that closes a line that began).
fn line_over(cx: &mut TestAppContext, terminal: &Entity<Terminal>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.command_over(Some(0), cx)));
}

/// The card asked about the program of the quick terminal and its line could be read. Then the shell said that the line of that program was over and the next line ran a program of the same name, with no look of
/// the server finding the shell in front between the two: the name, the moment and the count are as they were, and only the lines that the shell said were over tell the two runs apart (`Item::lines_over`). The
/// press that would have answered is no answer to the program that runs now: nothing is moved, the card asks again, and the press after the time to read it goes on.
#[gpui_kit::test]
fn a_program_of_the_same_name_that_the_next_line_began_is_asked_about_anew_at_the_press(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let kit = kit("mac-window-replaced-same-name", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    let shell = a_shell_of_the_panel(cx, &view, "sleep");
    began(cx, &shell, 5);
    press_at_once(cx, handle, &view);
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS), "the card asked about the program");
    // The line of that program is over and the next line runs the same program, before the card was drawn again; the line could be read.
    line_over(cx, &shell);
    runs(cx, &shell, "sleep");
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the yes was for the other run: the card stays at its button");
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS), "and asks about the program that runs now");
    assert!(nothing_moved(&kit) && quits.get() == 0, "nothing was replaced, started or ended");
    assert!(!cx.update(|cx| view.read(cx).update_is_leaving()));
    // The press after the line could be read is the answer: the new app is put in place, the helper is started and the window quits, once.
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
}

/// The server says which program is in front of the shell of the panel, by its number (`Reply::Info::front`): another number is another program, whatever it is called.
fn front_is(cx: &mut TestAppContext, terminal: &Entity<Terminal>, run: u32) {
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.front_is(run)));
}

/// The card asked about the program of the quick terminal and its line could be read. Then the same command was begun again under the same name, with no mark of the shell's line that was over and no look of the
/// server finding the shell in front between the two: the name, the moment, the lines and the count are as they were, and only the number that the server gives each program that takes the front tells the two
/// runs apart (`Item::front_swaps`). The press that would have answered is no answer to the program that runs now: nothing is moved, the card asks again, and the press after the time to read it goes on.
#[gpui_kit::test]
fn a_program_of_the_same_name_and_command_that_the_server_saw_another_take_the_front_for_is_asked_about_anew_at_the_press(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let kit = kit("mac-window-replaced-front", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    let shell = a_shell_of_the_panel(cx, &view, "sleep");
    began(cx, &shell, 5);
    front_is(cx, &shell, 1);
    press_at_once(cx, handle, &view);
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS), "the card asked about the program");
    // The same command is begun again before the card was drawn again, under the same name: the server says the name again, and gives the program that took the front another number.
    runs(cx, &shell, "sleep");
    front_is(cx, &shell, 2);
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the yes was for the other run: the card stays at its button");
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS), "and asks about the program that runs now");
    assert!(nothing_moved(&kit) && quits.get() == 0, "nothing was replaced, started or ended");
    assert!(!cx.update(|cx| view.read(cx).update_is_leaving()));
    // The press after the line could be read is the answer: the new app is put in place, the helper is started and the window quits, once.
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
}
