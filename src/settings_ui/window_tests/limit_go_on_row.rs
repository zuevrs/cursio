//! The switch `Continue when a limit resets` of Notifications (`limit_go_on`, build137 t3): off until the file says on, a row of the page whether
//! the banners are on or off (it needs none: the Thread says by its own line that it went on), found by the search by the words a person would
//! use, and a press picks the other end of its own key and no other. What the window does at a limit's reset is in
//! `workspace/limit_go_on_window_tests.rs`.

use super::*;

fn config(banners: bool, go_on: bool) -> Config {
    Config::parse(&format!("limit_go_on = {go_on}\n[notifications]\nenabled = {banners}\n")).expect("a config")
}

/// The page taken down to a control that may be under the fold, as a script would scroll, and drawn again (the body is the window the page is
/// seen through and it does not move).
fn reach(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
    let first = drawn_to(cx, handle, view, name);
    let (body, at) = (first.at("settings-body"), first.at(name));
    let gone = cx.update(|cx| -f32::from(view.read(cx).scroll.offset().y));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(at.y - body.y + gone - 150.0).max(0.0))));
            cx.notify();
        });
    })
    .expect("the window is open");
    drawn(cx, handle)
}

/// What the search lists for what is typed in it: the page and the title of each row it found.
fn search_titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, typed: &str) -> Vec<(Page, &'static str)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search(typed, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    cx.update(|cx| view.read(cx).results_shown.iter().map(|(page, title, _)| (*page, *title)).collect())
}

#[gpui_kit::test]
fn the_row_is_on_the_page_with_the_banners_on_or_off_with_its_words_and_named_for_the_scripts(cx: &mut TestAppContext) {
    for banners in [true, false] {
        let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config(banners, false));
        let boxes = reach(cx, handle, &view, "settings-limit-go-on");
        for name in ["settings-limit-go-on", "settings-row-continue-after-reset"] {
            assert!(boxes.has(name), "banners {banners}: {name} is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
        }
        let row = boxes.at("settings-row-continue-after-reset");
        let body = boxes.at("settings-body");
        assert!(row.y >= body.y && row.bottom() <= body.bottom() + 1.0, "banners {banners}: the row is in the page's window once the page is taken down to it: {body:?} {row:?}");
        if banners {
            // After the rows of the banners, whose last is the limit's own banner.
            assert!(boxes.at("settings-row-limit-resets").y < row.y, "it comes after the banner of the same reset");
        }
    }
}

#[gpui_kit::test]
fn it_is_off_until_the_file_says_on_and_a_press_picks_the_other_end_of_its_own_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config(true, false));
    let (picked, _listening) = listen(cx, &view);
    reach(cx, handle, &view, "settings-limit-go-on");
    click(cx, handle, "settings-limit-go-on");
    assert_eq!(*picked.borrow(), [Pick::LimitGoOn(true)], "from off, a press says on");

    // The file says on: the press says off, and the window shows what the file says.
    let on = config(true, true);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    reach(cx, handle, &view, "settings-limit-go-on");
    click(cx, handle, "settings-limit-go-on");
    assert_eq!(picked.borrow()[1..], [Pick::LimitGoOn(false)]);
}

#[gpui_kit::test]
fn a_press_changes_its_own_key_at_the_top_of_the_file_and_nothing_else(cx: &mut TestAppContext) {
    // What each pick writes is `config_edit`'s (`Pick::changes`); the window only has to hand over the pick that its switch is for.
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config(true, false));
    let (picked, _listening) = listen(cx, &view);
    reach(cx, handle, &view, "settings-limit-go-on");
    click(cx, handle, "settings-limit-go-on");
    let picks = picked.borrow().clone();
    assert_eq!(picks.len(), 1, "one press, one pick: {picks:?}");
    let changes: Vec<String> = picks[0].changes().iter().map(|change| format!("{change:?}")).collect();
    assert_eq!(changes.len(), 1, "one key: {changes:?}");
    assert!(changes[0].contains("limit_go_on") && !changes[0].contains("limit_reset") && !changes[0].contains("notifications"), "{changes:?}");
}

#[gpui_kit::test]
fn the_search_finds_it_by_the_words_a_person_would_use_banners_on_or_off(cx: &mut TestAppContext) {
    for banners in [true, false] {
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config(banners, false));
        let entries = cx.update(|cx| view.read(cx).searchable_of(Page::Notifications));
        let row = entries.iter().find(|entry| entry.0 == "Continue after reset").unwrap_or_else(|| panic!("banners {banners}: the row is in the table: {entries:?}"));
        // The row has a line of its own under its title. Its words are not held here any more (they were: "by itself" and "if the agent said when"): the line was cut to what the window sends and what holds it back.
        assert!(!row.1.is_empty(), "the row says what it does: {}", row.1);
        for typed in ["overnight", "unattended", "quota", "go on by itself", "limit reset"] {
            let found = search_titles(cx, handle, &view, typed);
            assert!(found.iter().any(|(page, title)| *page == Page::Notifications && *title == "Continue after reset"), "banners {banners}, {typed}: {found:?}");
        }
    }
}
