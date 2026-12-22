//! The page of the updates looks again by itself when it is opened and has no answer to show (`About::wants_a_look`, `SettingsView::look_again_on_open`): the look that was made got none (the row says
//! `Offline`), or none was ever made that had one (`Last checked: Not yet`). A failed first look is not what the page keeps saying. The windows are GPUI's test platform: nothing is read from the
//! data folder and nothing is asked of a network.

use super::*;
use crate::update_check::now::{self, NO_NETWORK};

/// The events `LookAgain` that the page has made, counted.
fn counted(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Rc<RefCell<usize>> {
    let asked = Rc::new(RefCell::new(0));
    let heard = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::LookAgain) {
                *heard.borrow_mut() += 1;
            }
        })
        .detach();
    });
    asked
}

/// What the page knows of the last look: when it had an answer (seconds since 1970, 0 for never), the sentence that a press or a look of the window's own was told, and whether a press is out.
fn knows(cx: &mut TestAppContext, view: &Entity<SettingsView>, answered: u64, checked: Option<&str>, checking: bool) {
    cx.update(|cx| {
        view.update(cx, |view, _| {
            view.about.answered = answered;
            view.about.checked = checked.map(str::to_string);
            view.about.checking = checking;
        })
    });
}

fn opened(cx: &mut TestAppContext, view: &Entity<SettingsView>, repo_told: bool) {
    cx.update(|cx| view.update(cx, |view, cx| view.look_again_on_open(repo_told, cx)));
}

#[gpui_kit::test]
fn the_page_asks_the_window_to_look_again_when_it_has_no_answer_to_show_and_otherwise_does_not(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let asked = counted(cx, &view);
    let ago = crate::update_check::now() - 300;

    knows(cx, &view, 0, None, false);
    opened(cx, &view, true);
    assert_eq!(*asked.borrow(), 1, "no look ever had an answer: `Last checked` says `Not yet`");
    opened(cx, &view, false);
    assert_eq!(*asked.borrow(), 1, "a build that is told no repository has nothing to look for");

    knows(cx, &view, ago, Some(NO_NETWORK), false);
    opened(cx, &view, true);
    assert_eq!(*asked.borrow(), 2, "the last look could not reach GitHub, whatever answer came before it");

    let reached_nothing = format!("{}: {}", now::NOT_REACHED, "the connection was lost");
    knows(cx, &view, ago, Some(reached_nothing.as_str()), false);
    opened(cx, &view, true);
    assert_eq!(*asked.borrow(), 3, "every sentence of a look that reached nothing is one");

    knows(cx, &view, ago, Some("Cursio is up to date (0.1.0-alpha.3)"), false);
    opened(cx, &view, true);
    knows(cx, &view, ago, None, false);
    opened(cx, &view, true);
    assert_eq!(*asked.borrow(), 3, "a look that had its answer is left alone");

    knows(cx, &view, 0, Some(NO_NETWORK), true);
    opened(cx, &view, true);
    assert_eq!(*asked.borrow(), 3, "a press that is still out is the look that is being made");
}

#[gpui_kit::test]
fn the_page_asks_nothing_when_the_switch_is_off(cx: &mut TestAppContext) {
    let off = Config { check_updates: Some(false), ..Config::default() };
    let (_guard, _handle, view) = settings_window(cx, Page::Updates, &off);
    let asked = counted(cx, &view);
    knows(cx, &view, 0, None, false);
    opened(cx, &view, true);
    assert_eq!(*asked.borrow(), 0, "updates are off: there is nothing to look for");
}

#[gpui_kit::test]
fn a_look_that_is_out_keeps_the_page_looking_through_a_press_until_its_answer_comes(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let tell = |cx: &mut TestAppContext, sentence: &str| cx.update(|cx| view.update(cx, |view, cx| view.update_checked(sentence.to_string(), cx)));
    let now = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).about.checking);
    // The window began a look of its own as the page opened: the page says that it looks, though nothing was pressed.
    knows(cx, &view, 0, None, false);
    cx.update(|cx| view.update(cx, |view, cx| view.update_looking(cx)));
    assert!(now(cx), "a look is out");
    // A press meanwhile is the same look: the window says again that it is out, and the page does not fall back to what it said before the look.
    cx.update(|cx| view.update(cx, |view, cx| view.check_now(cx)));
    tell(cx, now::CHECKING);
    assert!(now(cx), "the press did not end the wait");
    assert!(cx.update(|cx| view.read(cx).about.checked.is_none()), "and it kept no sentence of a look that has not answered");
    // The answer ends the wait and is what the page says.
    tell(cx, NO_NETWORK);
    assert!(!now(cx));
    assert_eq!(cx.update(|cx| view.read(cx).about.checked.clone()).as_deref(), Some(NO_NETWORK));
}

/// How many times the window is asked to read the versions again when the settings come back to the front on `page`.
fn reads_on_return(cx: &mut TestAppContext, page: Page, config: &Config) -> usize {
    let (_guard, _handle, view) = settings_window(cx, page, config);
    let asked = Rc::new(RefCell::new(0));
    let heard = asked.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::ReadVersionsAgain) {
                *heard.borrow_mut() += 1;
            }
        })
        .detach();
    });
    cx.update(|cx| view.update(cx, |view, cx| view.look_again_if_here(cx)));
    let count = *asked.borrow();
    count
}

#[gpui_kit::test]
fn coming_back_to_the_settings_reads_the_versions_again_on_a_page_that_is_not_updates_too(cx: &mut TestAppContext) {
    // The number on `Updates` in the list of pages is drawn on every page, so a return that reads the versions only on that page left it as it was.
    assert_eq!(reads_on_return(cx, Page::General, &Config::default()), 1, "the window is asked to read the versions of the files again");
}

#[gpui_kit::test]
fn coming_back_to_the_settings_reads_nothing_while_the_look_is_off(cx: &mut TestAppContext) {
    let off = Config { check_updates: Some(false), ..Config::default() };
    assert_eq!(reads_on_return(cx, Page::General, &off), 0, "updates are off: there is nothing to read");
}
