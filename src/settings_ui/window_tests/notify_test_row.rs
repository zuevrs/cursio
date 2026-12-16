//! Settings, Notifications: the row `Test notification`, after the volume that it tries: one button that asks the window for a notification of its own and
//! writes nothing. It stands whether the banners are on or not (the tone plays with them off), the line under its title says what the press will do, and the search finds it by what a
//! person would call it. What the window does with the ask is read in `shell/test_notification_tests.rs`.

use super::keyboard_page::touch;
use super::*;

/// What the open settings told the window, in order: a test (`"test"`), a pick (`"pick"`), anything else (`"other"`).
type Told = Rc<RefCell<Vec<&'static str>>>;

fn listen_for_tests(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Told, gpui_kit::Subscription) {
    let told = Told::default();
    let heard = told.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            heard.borrow_mut().push(match event {
                SettingsEvent::TestNotification => "test",
                SettingsEvent::Pick(_) => "pick",
                _ => "other",
            });
        })
    });
    (told, listening)
}

/// The title and the line under it of the row `Test notification`, the last row of the first card: it tries what the rows over it say.
// Mended to the new fact (the Notifications page in the calm shape): the row stood right under the volume; the card now has the volume, a Focus and the place of the line between them, and the
// test ends it, since it tries all of them. The row is found by its title.
fn row_under_the_volume(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> (&'static str, String) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let rows: Vec<(&'static str, String)> = view
                .items(Page::Notifications, window, cx)
                .iter()
                .filter_map(|item| match item {
                    Item::Row(row) => Some((row.title, row.detail.as_ref().map(|(detail, _)| detail.to_string()).unwrap_or_default())),
                    _ => None,
                })
                .collect();
            let volume = rows.iter().position(|(title, _)| *title == "Sound volume").expect("the volume row stands on the page");
            let test = rows.iter().position(|(title, _)| *title == "Test notification").expect("the test row stands on the page");
            assert!(volume < test, "the test comes after the volume that it tries: {rows:?}");
            rows[test].clone()
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_button_stands_after_the_volume_and_a_press_asks_the_window_for_a_test_and_picks_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &Config::default());
    let (_, line) = row_under_the_volume(cx, handle, &view);
    assert_eq!(line, super::super::notify_grid::test_notification_about(true), "the test row says what a press does, banners on");
    let (told, _listening) = listen_for_tests(cx, &view);
    touch(cx, handle, &view, "notify-test");
    // MENDED to the NEW fact (the tones of this page never sound over one another): a second press while the tone of the first still sounds is let go of, so that a hand that presses twice
    // is not told twice; once the tone is over, a press asks again. Each ask is one test, and nothing is written.
    touch(cx, handle, &view, "notify-test");
    assert_eq!(*told.borrow(), ["test"], "the second press came while the tone of the first sounded");
    cx.update(|cx| view.update(cx, |view, _| view.events.hold = Default::default()));
    touch(cx, handle, &view, "notify-test");
    assert_eq!(*told.borrow(), ["test", "test"], "each press that is let through asks for one test, and writes nothing");
}

#[gpui_kit::test]
fn with_the_banners_off_the_row_stands_and_says_that_only_the_tone_plays(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.notifications.enabled = false;
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config);
    let (_, line) = row_under_the_volume(cx, handle, &view);
    assert_eq!(line, super::super::notify_grid::test_notification_about(false));
    assert_ne!(line, super::super::notify_grid::test_notification_about(true), "it does not say what it said with the banners on");
    let (told, _listening) = listen_for_tests(cx, &view);
    touch(cx, handle, &view, "notify-test");
    assert_eq!(*told.borrow(), ["test"], "the button still works: the tone is played");
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_would_call_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (title, _) = row_under_the_volume(cx, handle, &view);
    for query in ["test notification", "preview", "hear", "try"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, found, ..)| *page == Page::Notifications && *found == title), "{query:?}: {found:?}");
    }
}
