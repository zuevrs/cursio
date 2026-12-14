//! The page of the updates asks the window to read the versions of the agents again each time it is opened, whatever it says of the last look at the feed (`SettingsView::look_again_on_open`): a version
//! that was kept is the word of the page for a program that may be another file by now. The windows are GPUI's test platform: nothing is read from the data folder and nothing is asked of a network.

use super::*;

/// The events `ReadVersionsAgain` that the page has made, counted.
fn counted(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Rc<RefCell<usize>> {
    let asked = Rc::new(RefCell::new(0));
    let heard = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::ReadVersionsAgain) {
                *heard.borrow_mut() += 1;
            }
        })
        .detach();
    });
    asked
}

fn opened(cx: &mut TestAppContext, view: &Entity<SettingsView>) {
    cx.update(|cx| view.update(cx, |view, cx| view.look_again_on_open(true, cx)));
}

#[gpui_kit::test]
fn the_page_asks_the_window_to_read_the_versions_again_each_time_it_is_opened_and_the_switch_off_asks_nothing(cx: &mut TestAppContext) {
    let (first, _handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let asked = counted(cx, &view);
    cx.update(|cx| view.update(cx, |view, _| view.about.answered = crate::update_check::now() - 300));
    opened(cx, &view);
    assert_eq!(*asked.borrow(), 1, "a page that has its answer reads the versions all the same");
    opened(cx, &view);
    assert_eq!(*asked.borrow(), 2, "and each time it is opened");

    // A window opened under a window waits for itself: the first one lets go of the window lock before the second opens.
    drop(first);
    let off = Config { check_updates: Some(false), ..Config::default() };
    let (_guard, _handle, view) = settings_window(cx, Page::Updates, &off);
    let asked = counted(cx, &view);
    opened(cx, &view);
    assert_eq!(*asked.borrow(), 0, "updates are off: there is nothing to read");
}
