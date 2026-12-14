//! The two resets behind `More` on the Diagnostics page (`diagnostics_page.rs`, his b6168): `Reset window sizes` and `Forget saved answers`. Each is a row with one line under its name, and its button asks
//! once: the first press only asks, the second tells the window to do it (`SettingsEvent::ResetWindowSizes`, `SettingsEvent::ForgetSavedAnswers`; what the window does is walked in `workspace/resets_tests.rs`).
//! A press on the other row moves the question to it, and a look at the computer (the page opened, `Check again`) drops one that is open.

use super::*;
use crate::settings_ui::diagnostics_page::{MORE_ID, Reset, done_word};

const SIZES: &str = "diagnostics-reset-sizes";
const ANSWERS: &str = "diagnostics-forget-answers";

/// What the page asks of its window, as the names of the two resets in the order they were asked: the stand-in for `Shell::on_settings`.
fn listen(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Rc<RefCell<Vec<&'static str>>> {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let tell = heard.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| match event {
            SettingsEvent::ResetWindowSizes => tell.borrow_mut().push("sizes"),
            SettingsEvent::ForgetSavedAnswers => tell.borrow_mut().push("answers"),
            _ => {}
        })
        .detach();
    });
    heard
}

/// The question that is open, as the page keeps it.
fn asked(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<Reset> {
    cx.update(|cx| view.read(cx).diagnostics.asked)
}

/// A press on the button of a reset, which stands far down the page: the page is taken down to it first, as a script would scroll.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    super::cursor_rows::into_view(cx, handle, view, name);
    click(cx, handle, name);
}

#[gpui_kit::test]
fn the_two_resets_are_rows_behind_more_and_the_one_search_finds_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(!boxes.has(SIZES) && !boxes.has(ANSWERS), "they are behind More, closed");
    let boxes = super::diagnostics::open_more(cx, handle, &view);
    assert!(boxes.has(SIZES) && boxes.has(ANSWERS), "{:?}", boxes.0.keys().filter(|key| key.starts_with("diagnostics-")).collect::<Vec<_>>());
    // The search is given both, with the fold that holds them, and each has its one line (which is not cut: it fits).
    let found: Vec<(&'static str, String, Option<&'static str>)> =
        cx.update(|cx| view.read(cx).diagnostics_searchable().into_iter().map(|(title, detail, _, fold)| (title, detail, fold)).collect());
    for title in ["Reset window sizes", "Forget saved answers"] {
        let (_, detail, fold) = found.iter().find(|(own, ..)| *own == title).unwrap_or_else(|| panic!("no row {title:?} in {found:?}"));
        assert_eq!(*fold, Some(MORE_ID), "{title}");
        assert!(!detail.is_empty() && !detail.contains('\u{2026}'), "{title}: {detail:?}");
    }
}

#[gpui_kit::test]
fn the_first_press_asks_and_only_the_second_tells_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    super::diagnostics::open_more(cx, handle, &view);
    let heard = listen(cx, &view);
    for (name, which, said) in [(SIZES, Reset::Sizes, "sizes"), (ANSWERS, Reset::Answers, "answers")] {
        press(cx, handle, &view, name);
        assert_eq!(asked(cx, &view), Some(which), "{name}: the first press asks");
        assert!(!heard.borrow().contains(&said), "{name}: and does nothing yet: {:?}", heard.borrow());
        press(cx, handle, &view, name);
        assert_eq!(asked(cx, &view), None, "{name}: the second answers the question");
        assert_eq!(heard.borrow().iter().filter(|own| **own == said).count(), 1, "{name}: and tells the window once: {:?}", heard.borrow());
        // A third press asks again: what was done is done, and a second time is a new question.
        press(cx, handle, &view, name);
        assert_eq!(asked(cx, &view), Some(which), "{name}: a third press asks again");
        press(cx, handle, &view, name);
    }
    assert_eq!(*heard.borrow(), ["sizes", "sizes", "answers", "answers"]);
}

#[gpui_kit::test]
fn a_press_on_the_other_reset_moves_the_question_to_it_and_tells_the_window_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    super::diagnostics::open_more(cx, handle, &view);
    let heard = listen(cx, &view);
    press(cx, handle, &view, SIZES);
    press(cx, handle, &view, ANSWERS);
    assert_eq!(asked(cx, &view), Some(Reset::Answers), "the question is the other row's now");
    assert!(heard.borrow().is_empty(), "nothing was answered: {:?}", heard.borrow());
    press(cx, handle, &view, SIZES);
    assert_eq!(asked(cx, &view), Some(Reset::Sizes), "and it moves back the same way");
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
}

#[gpui_kit::test]
fn a_look_at_the_computer_drops_the_question_that_is_open(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    super::diagnostics::open_more(cx, handle, &view);
    let heard = listen(cx, &view);
    press(cx, handle, &view, ANSWERS);
    assert_eq!(asked(cx, &view), Some(Reset::Answers));
    // The page is opened again, or `Check again` is pressed: a question that was left open is not answered by a press that comes later for another reason.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.diagnostics_look(cx))).expect("the window is open");
    assert_eq!(asked(cx, &view), None);
    press(cx, handle, &view, ANSWERS);
    assert!(heard.borrow().is_empty(), "the press asks again and does nothing: {:?}", heard.borrow());
}

/// What the window answers once a reset is done, as the shell gives it (`Shell::reset_window_sizes`, `Shell::forget_saved_answers`): whether it had anything to take back.
fn answer(cx: &mut TestAppContext, view: &Entity<SettingsView>, which: Reset, found: bool) {
    cx.update(|cx| {
        view.update(cx, |view, cx| match which {
            Reset::Sizes => view.sizes_were_reset(found, cx),
            Reset::Answers => view.answers_were_forgotten(found, cx),
        })
    });
}

fn said_nothing(cx: &mut TestAppContext, view: &Entity<SettingsView>, which: Reset) -> bool {
    cx.update(|cx| view.read(cx).diagnostics.nothing.contains(&which))
}

#[gpui_kit::test]
fn the_button_of_a_reset_says_what_the_window_found_to_take_back_and_it_is_the_answer_of_the_last_time_only(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    super::diagnostics::open_more(cx, handle, &view);
    for (name, which) in [(SIZES, Reset::Sizes), (ANSWERS, Reset::Answers)] {
        press(cx, handle, &view, name);
        press(cx, handle, &view, name);
        assert!(!said_nothing(cx, &view, which), "{name}: until the window answers, the button says what it said");
        // The window had nothing to take back: the button says another word than `Done`.
        answer(cx, &view, which, false);
        assert!(said_nothing(cx, &view, which), "{name}");
        assert_ne!(done_word(which, &[which]), done_word(which, &[]), "{name}: the word is not `Done`'s");
        // It had something the next time: what the earlier answer said is gone.
        answer(cx, &view, which, true);
        assert!(!said_nothing(cx, &view, which), "{name}");
        // An answer of nothing is dropped by the next press, whatever answer comes after it.
        answer(cx, &view, which, false);
        press(cx, handle, &view, name);
        press(cx, handle, &view, name);
        assert!(!said_nothing(cx, &view, which), "{name}: a press that is not answered yet says `Done`");
        answer(cx, &view, which, false);
    }
    assert!(said_nothing(cx, &view, Reset::Sizes) && said_nothing(cx, &view, Reset::Answers), "each button has its own answer");
    // A look at the computer begins the page again.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.diagnostics_look(cx))).expect("the window is open");
    assert!(!said_nothing(cx, &view, Reset::Sizes) && !said_nothing(cx, &view, Reset::Answers));
}
