//! Text that was changed in a file and not saved, and the restart of an update (`update_window.rs`): the window holds such text and nothing else does, the quit that comes of the restart asks nothing, so
//! the press that begins it asks, once, and the press after the time to read the question lets the text go. A start that nobody pressed for never takes a look for that second press: it waits for the
//! text to be saved or let go, and where the last look stopped it for text that came since, it looks again by itself. The kit, the windows and the stand-ins are those of the tests above (`mac_tests.rs`);
//! every place is the test's own, and nothing here starts a program of the system.

use super::*;

/// The window holds a text of the file `name` that was changed and not saved, as a window that was closed over it would hold it. Nothing is read: the file is not what the test is about.
fn unsaved_text(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, name: &str) {
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.unsaved_text_for_test(Path::new(name), window, cx))).expect("the window is open");
}

/// How many files have text that was changed and is not saved.
fn texts(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).unsaved_texts())
}

/// A press on `Restart` is the person's own word, but the quit that comes of it asks nothing, so the text would go unasked: the first press says how many files and moves nothing, a double press answers
/// nothing, and the press after the time to read the question begins the restart and lets the text go, as the question said.
#[gpui_kit::test]
fn a_press_asks_about_text_that_is_not_saved_before_anything_is_moved_and_the_press_after_the_reading_goes_on(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let kit = kit("mac-window-held-text-press", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    unsaved_text(cx, handle, &view, "notes.txt");
    assert_eq!(texts(cx, &view), 1);
    press_at_once(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the first press asks and begins nothing");
    assert_eq!(texts(cx, &view), 1, "asking lets nothing go");
    assert!(nothing_moved(&kit) && quits.get() == 0);
    press_at_once(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "a double press is no answer");
    assert!(nothing_moved(&kit) && quits.get() == 0);
    cx.update(|cx| view.update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the press after the time to read it begins the restart");
    assert_eq!(texts(cx, &view), 0, "and the text is let go, as the question said");
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
}

/// The start that goes by itself waits for text that is not saved, and a look that comes after the time to read the question is no press: nothing is answered, the text is kept, and the start goes on
/// at the look that finds the text saved or let go.
#[gpui_kit::test]
fn the_start_that_goes_by_itself_waits_for_text_that_is_not_saved_and_no_look_answers_its_question(cx: &mut TestAppContext) {
    let kit = kit("mac-window-held-text-auto", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    unsaved_text(cx, handle, &view, "notes.txt");
    seen(cx, &view, false);
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the window cannot be seen, and still the start waits for the text");
    assert!(nothing_moved(&kit) && quits.get() == 0);
    // The time to read a question passes and the window looks again: nobody pressed anything, so nothing is answered.
    cx.update(|cx| view.update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto(cx)));
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "a look is no press");
    assert_eq!(texts(cx, &view), 1, "the text is kept");
    assert!(nothing_moved(&kit) && quits.get() == 0);
    // The person lets the text go: the next look finds nothing to wait for, and the start goes on.
    cx.update(|cx| view.update(cx, |ws, cx| ws.texts_given_up(cx)));
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto(cx)));
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "nothing is left that only a person can answer, and the start goes");
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
}

/// The card's `Update when idle` is looked at every few seconds, and the second look comes within the time that a question waits for its answer: it must not be taken for the press that answers the question
/// of the text. The text stays, and nothing is moved, however often the wait looks.
#[gpui_kit::test]
fn a_wait_for_a_quiet_moment_never_lets_text_that_is_not_saved_go(cx: &mut TestAppContext) {
    let kit = kit("mac-window-held-text-idle", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    unsaved_text(cx, handle, &view, "notes.txt");
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_restart_when_idle(cx)));
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the wait does not take the text with it");
    for _ in 0..3 {
        cx.update(|cx| view.update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
        cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto(cx)));
        settle(cx, handle);
    }
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "however often it looks again");
    assert_eq!(texts(cx, &view), 1, "the text is kept");
    assert!(nothing_moved(&kit) && quits.get() == 0);
}

/// A wait that the person asked for (`Update when idle`) is not forgotten when the last look stops its start for text that was changed since: the old app is put back, the wait goes on and the card says what
/// it waits for. `Cancel` ends it and holds the start back for this launch, and the press that comes after it asks about the text as any press does and goes on from the same copy.
#[gpui_kit::test]
fn a_wait_that_the_last_look_stops_goes_on_and_says_why_and_cancel_and_a_press_after_it_end_it_as_the_person_says(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let kit = kit("mac-window-held-text-wait-on", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    // Nothing is in the way when the wait is asked for, so the copy begins to be put in place in the background.
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_restart_when_idle(cx)));
    // Before that step is heard the person changes a file and does not save it.
    unsaved_text(cx, handle, &view, "notes.txt");
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the last look stopped the restart, and the card is at its button again");
    assert_eq!(texts(cx, &view), 1, "the text is where it was");
    assert!(nothing_moved(&kit) && quits.get() == 0, "nothing was ended or started");
    assert!(cx.update(|cx| view.read(cx).update.when_idle.is_some()), "the wait that the person asked for goes on");
    let said = cx.update(|cx| {
        let ws = view.read(cx);
        ws.update_wait_words(ws.update_agents_busy(cx), cx)
    });
    assert_eq!(said, tr!(WAIT_TEXTS), "and the card says what it waits for");
    // `Cancel` ends it, and the switch does not carry it on behind the person's back.
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_idle_cancel(cx)));
    assert!(cx.update(|cx| view.read(cx).update.when_idle.is_none()), "Cancel ends the wait");
    assert!(!cx.update(|cx| view.read(cx).update_goes_by_itself()), "and holds the start back for this launch");
    for _ in 0..3 {
        cx.update(|cx| view.update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
        cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto(cx)));
        settle(cx, handle);
    }
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "no look moves anything after Cancel");
    assert_eq!(texts(cx, &view), 1, "the text is kept");
    assert!(nothing_moved(&kit) && quits.get() == 0);
    // The person presses `Restart` again: the text is asked about as at any press, and the press after the time to read the question goes on from the same copy.
    press_at_once(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the first press asks and begins nothing");
    assert_eq!(texts(cx, &view), 1, "asking lets nothing go");
    assert!(nothing_moved(&kit) && quits.get() == 0);
    cx.update(|cx| view.update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the press after the time to read it begins the restart");
    assert_eq!(texts(cx, &view), 0, "and the text is let go, as the question said");
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
}

/// A start that the switch began while the window could not be seen is stopped at its last look for text that was changed since: the old app is put back, and nobody is there to press anything. Nothing else looks
/// again for such a start, so it looks by itself, as it does while an agent is at work: it waits for as long as the text stands, and goes on at the look that finds the text saved or let go, with no press.
#[gpui_kit::test]
fn a_start_that_went_by_itself_and_was_stopped_at_its_last_look_for_text_looks_again_and_goes_when_the_text_is_gone(cx: &mut TestAppContext) {
    let kit = kit("mac-window-held-text-by-itself-again", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    // The window cannot be seen and nothing is in the way, so the copy begins to be put in place in the background.
    seen(cx, &view, false);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the start that goes by itself began");
    // Before that step is heard the person changes a file and does not save it.
    unsaved_text(cx, handle, &view, "notes.txt");
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the last look stopped the restart, and the card is at its button again");
    assert_eq!(texts(cx, &view), 1, "the text is where it was");
    assert!(nothing_moved(&kit) && quits.get() == 0, "nothing was ended or started");
    assert_eq!(kit.version_of(&kit.app), INSTALLED, "the person has the app that ran");
    // The window looks again by itself, and while the text stands the start waits and moves nothing.
    for _ in 0..3 {
        cx.executor().advance_clock(Duration::from_secs(3));
        settle(cx, handle);
    }
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the start waits for the text");
    assert_eq!(texts(cx, &view), 1, "the text is kept");
    assert!(nothing_moved(&kit) && quits.get() == 0);
    // The text is let go: the look that comes next finds nothing to wait for, and the start goes on with no press.
    cx.update(|cx| view.update(cx, |ws, cx| ws.texts_given_up(cx)));
    cx.executor().advance_clock(Duration::from_secs(3));
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "nothing is left that only a person can answer, and the start goes");
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
}
