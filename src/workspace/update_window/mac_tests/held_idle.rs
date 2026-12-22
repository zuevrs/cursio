//! The restart that nobody pressed for after the card asked about a program of the quick terminal (`update_window.rs`, `update_auto`): the question was asked of the person, so a wait for a quiet moment
//! that they began with another button (`Update when idle`) is not their yes, and a look that comes later must not take the clock of the question for one. A start that the switch began and the last look
//! stopped for such a program looks again by itself, and goes on when the program has ended. The kit, the windows and the stand-ins are those of the tests above (`mac_tests.rs`); every place is the test's
//! own, and nothing here starts a program of the system.

use super::*;

/// The card asked about a program of the quick terminal and its line could be read. The person then took `Update when idle` and not the button that is their yes (`Restart anyway`): no agent is at work, so
/// the look that comes with the wait finds a quiet moment at once, and the restart must not go on over the program that it would end. Nothing is moved, the wait is over, the card asks again with the
/// program on its own line, and the press after the time to read it is the answer.
#[gpui_kit::test]
fn a_wait_for_a_quiet_moment_is_not_the_yes_to_a_program_that_the_card_asked_about(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let kit = kit("mac-window-held-idle-asks", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    let _shell = a_shell_of_the_panel(cx, &view, "sleep");
    press_at_once(cx, handle, &view);
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS), "the card asked");
    assert!(nothing_moved(&kit) && quits.get() == 0);
    // The line could be read, and the person chooses the wait.
    crate::widgets::advance_clock(READ_FOR);
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_restart_when_idle(cx)));
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the program still runs, and the wait was no yes to it");
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS), "the card asks again");
    assert!(nothing_moved(&kit) && quits.get() == 0, "nothing was replaced, started or ended");
    assert!(cx.update(|cx| view.read(cx).update.when_idle.is_none()), "the wait is over: the person's press is what goes on from here");
    assert!(!cx.update(|cx| view.read(cx).update_is_leaving()));
    // The press after the line could be read is the answer: the new app is put in place, the helper is started and the window quits, once.
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
}

/// The same wait where the program has ended since the card asked: nothing would end, so no yes is needed and the restart goes on at once, as it always did.
#[gpui_kit::test]
fn a_wait_for_a_quiet_moment_goes_on_at_once_where_the_program_that_was_asked_about_has_ended(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let kit = kit("mac-window-held-idle-ended", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    let shell = a_shell_of_the_panel(cx, &view, "sleep");
    press_at_once(cx, handle, &view);
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS), "the card asked");
    // The shell is at its prompt again, and the person takes the wait before the card is drawn again.
    runs(cx, &shell, "zsh");
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_restart_when_idle(cx)));
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "nothing is asked: no program is left to end");
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
}

/// The wait that the person asked for goes on where the last look stops its start for words that only the windows hold (`held_text.rs`), and is over where the stop is for a program that began since: the
/// card asks about it, as it does where it asks at the press, and the person's own press is what goes on from there.
#[gpui_kit::test]
fn a_wait_that_the_last_look_stops_for_a_program_that_began_since_is_over_and_the_card_asks_about_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let kit = kit("mac-window-held-idle-refused-late", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    // Nothing is in the way when the wait is asked for, so the copy begins to be put in place in the background.
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_restart_when_idle(cx)));
    // Before that step is heard a program starts in the quick terminal, which the restart would end.
    let _shell = a_shell_of_the_panel(cx, &view, "sleep");
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the last look put the old app back");
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS), "and the card asks about the program");
    assert!(nothing_moved(&kit) && quits.get() == 0, "nothing was replaced, started or ended");
    assert!(cx.update(|cx| view.read(cx).update.when_idle.is_none()), "the wait is over: the person's press is what goes on from here");
}

/// The same stop for a start that the switch began while the window could not be seen: nobody is there to press anything, so the start looks again by itself. The card asks about the program, and no look is
/// a yes to it: the start waits for as long as the program runs, moves nothing, and begins the restart at the look that finds that it has ended.
#[gpui_kit::test]
fn a_start_that_went_by_itself_and_was_stopped_for_a_program_that_began_since_goes_on_when_the_program_has_ended(cx: &mut TestAppContext) {
    let kit = kit("mac-window-held-idle-by-itself-late", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    // The window cannot be seen and nothing is in the way, so the copy begins to be put in place in the background.
    seen(cx, &view, false);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the start that goes by itself began");
    // Before that step is heard a program starts in the quick terminal, which the restart would end.
    let shell = a_shell_of_the_panel(cx, &view, "sleep");
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the last look put the old app back");
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS), "and the card asks about the program");
    assert!(nothing_moved(&kit) && quits.get() == 0, "nothing was replaced, started or ended");
    // Nobody is there to answer: the start looks again by itself, and while the program runs it waits and moves nothing.
    for _ in 0..3 {
        cx.executor().advance_clock(Duration::from_secs(3));
        settle(cx, handle);
    }
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the program still runs, and no look was a yes to it");
    assert!(nothing_moved(&kit) && quits.get() == 0, "nothing was replaced, started or ended");
    // The program ends: the look that comes next finds nothing to end, and the start goes on with no press.
    runs(cx, &shell, "zsh");
    cx.executor().advance_clock(Duration::from_secs(3));
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "nothing is left that the restart would end, and the start goes");
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
}
