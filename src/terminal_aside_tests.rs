//! What a pane in front of a window that can be seen but has not the keyboard tells that window while its program prints (`Terminal::set_aside`, `Terminal::pump_fold`). The pump of such a pane
//! looks at what the program printed at most thirty times a second, and so asks the window to draw for it no more often; what is on the pane's screen does not depend on the pump, and
//! everything that the pane hears besides what it prints is told as ever, a fold later at most. The clock is the window's motion clock and the executor's, which a test moves by hand. No program is
//! started: the bytes are what a program would print, put into the pane's sink as its reader does (`hidden_tests`, whose stand-in panes these are).

use super::*;

fn set_aside(cx: &mut TestAppContext, terminal: &Entity<Terminal>, aside: bool) {
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.set_aside(aside)));
}

/// A program that fills the line prints a piece of five lines in each hundredth of a second, for five seconds, into the pane.
fn five_seconds_of_printing(cx: &mut TestAppContext, terminal: &Entity<Terminal>) {
    for step in 0..500 {
        print(cx, terminal, &numbered(step * 5, 5));
    }
}

#[gpui_kit::test]
fn a_pane_aside_asks_to_be_drawn_again_about_thirty_times_a_second_at_most_for_what_its_program_prints(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_keys_session, keys, told_keys) = pane(401, true, cx);
    five_seconds_of_printing(cx, &keys);
    let (_aside_session, beside, told_beside) = pane(402, true, cx);
    set_aside(cx, &beside, true);
    assert!(cx.update(|cx| beside.read(cx).is_aside_in_test() && beside.read(cx).is_in_front_in_test()), "the pane stands in front, aside");
    five_seconds_of_printing(cx, &beside);
    let (with_keys, aside) = (told_keys.notified.get(), told_beside.notified.get());
    eprintln!("aside_pane: five seconds of printing asked {with_keys} drawings of a pane in a window with the keyboard, and {aside} of one aside");
    assert!(with_keys >= 450, "a pane in front asks to be drawn again for each look that its pump takes: {with_keys}");
    assert!((100..=175).contains(&aside), "a pane aside asks at most about thirty times a second, and for most of the folds: {aside}");
    assert_eq!(told_beside.events(), told_keys.events(), "printing is no event for either");
    assert_eq!(screen(cx, &beside), screen(cx, &keys), "what is on the screen is the same");
    assert_eq!(rows_held(cx, &beside), rows_held(cx, &keys), "and so is the history behind it");
}

/// What a program printed last, after a quiet, is on the screen of the pane at once, and is told to the window when the fold that it began is over: it does not wait for the next printing.
#[gpui_kit::test]
fn what_an_aside_pane_printed_last_is_on_its_screen_at_once_and_told_within_a_fold(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, beside, told) = pane(411, true, cx);
    set_aside(cx, &beside, true);
    for step in 0..20 {
        print(cx, &beside, &numbered(step * 3, 3));
    }
    pass(cx, Duration::from_millis(200));
    let before = told.notified.get();
    cx.update(|cx| beside.read(cx).prints_in_test(&numbered(1000, 3)));
    let last = "line 01002 of what the program prints";
    assert!(screen(cx, &beside).contains(last), "the last line is on the screen as the program printed it");
    pass(cx, Duration::from_millis(10));
    assert_eq!(told.notified.get(), before, "the pump takes its look a fold after the printing began");
    pass(cx, Duration::from_millis(40));
    assert_eq!(told.notified.get(), before + 1, "and the window is asked to draw for it, once");
    pass(cx, Duration::from_secs(2));
    assert_eq!(told.notified.get(), before + 1, "and not again for what was told");
}

/// The window comes back to the pane: its next look is a short one again, and it asks to be drawn for each.
#[gpui_kit::test]
fn a_pane_that_is_told_that_it_is_not_aside_goes_back_to_each_look(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal, told) = pane(431, true, cx);
    set_aside(cx, &terminal, true);
    for step in 0..100 {
        print(cx, &terminal, &numbered(step * 2, 2));
    }
    assert!(told.notified.get() <= 40, "aside, a second of printing is asked for a few times: {}", told.notified.get());
    set_aside(cx, &terminal, false);
    assert!(!cx.update(|cx| terminal.read(cx).is_aside_in_test()), "the pane is told that it is not aside");
    pass(cx, Duration::from_millis(50));
    let before = told.notified.get();
    for step in 0..50 {
        print(cx, &terminal, &numbered(step, 2));
    }
    assert!(told.notified.get() - before >= 40, "a pane that is not aside asks to be drawn again for each look: {}", told.notified.get() - before);
}

/// The sayings of a program are told to a pane aside as to a pane in a window with the keyboard, in their order, and what the pane keeps of them is the same: a notice, a bell, a question, the end
/// of a command, a title, a folder, a progress and the end of the program. Each comes a fold later at most; the pump of the pane aside takes its look at what came together.
#[gpui_kit::test]
fn what_an_aside_pane_hears_besides_what_it_prints_is_told_as_to_a_pane_with_the_keyboard(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_keys_session, keys, told_keys) = pane(441, true, cx);
    let (_aside_session, beside, told_beside) = pane(442, true, cx);
    set_aside(cx, &beside, true);
    let mut step = 0;
    for saying in [Says::Notice, Says::Bell, Says::Question, Says::CommandOver, Says::Title, Says::Folder, Says::Progress, Says::Exit] {
        // Half a second of printing between one saying and the next.
        for _ in 0..25 {
            print(cx, &keys, &numbered(step * 5, 5));
            print(cx, &beside, &numbered(step * 5, 5));
            step += 1;
        }
        say(cx, &keys, saying);
        say(cx, &beside, saying);
        // The fold of the pane aside is over, whatever the saying was said with.
        pass(cx, Duration::from_millis(60));
        assert_eq!(told_beside.events(), told_keys.events(), "{saying:?} came to the pane aside as to the pane in a window with the keyboard, in the same order");
    }
    let events = told_beside.events();
    eprintln!("aside_pane: told in the middle of a flood: {events:?}");
    for wanted in ["notice", "bell", "asked", "title", "exited"] {
        assert!(events.contains(&wanted), "the pane aside told {wanted}: {events:?}");
    }
    assert_eq!(
        cx.update(|cx| (beside.read(cx).cwd.clone(), beside.read(cx).ask.clone(), beside.read(cx).exited)),
        cx.update(|cx| (keys.read(cx).cwd.clone(), keys.read(cx).ask.clone(), keys.read(cx).exited)),
        "its folder, its question and the end of its program are the same too"
    );
    assert_eq!(screen(cx, &beside), screen(cx, &keys), "and the screen");
}
