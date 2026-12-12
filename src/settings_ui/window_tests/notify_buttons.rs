//! The two switches of Notifications that are for the buttons of a banner: `Buttons on banners` (Open, and Allow or Deny for a short
//! permission) and `Tell me when a limit resets` (one banner, with Continue). Each is on until the file says it is not and writes its own
//! key and no other; they are among the rows only while the banners are on, and the search's table has them as the page does (the
//! lock-step test of `searchable_of` in `perf.rs` keeps the two equal). What each does to a banner is in `notify/buttons_tests.rs`,
//! `notify/limit_buttons_tests.rs` and `shell/limit_reset_tests.rs`.

use super::*;

fn banners_on() -> Config {
    Config::parse("[notifications]\nenabled = true\n").expect("a config")
}

/// The page taken down to a control that may be under the fold, as a script would scroll, and drawn again (the body is the window the page is
/// seen through and it does not move).
pub(super) fn reach(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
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

#[gpui_kit::test]
fn both_switches_are_rows_of_the_page_with_their_words_and_named_for_the_scripts(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &banners_on());
    let boxes = reach(cx, handle, &view, "told-limit-reset");
    for name in ["told-buttons", "told-limit-reset", "settings-row-buttons-on-banners", "settings-row-limit-resets"] {
        assert!(boxes.has(name), "{name} is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    let (buttons, limit) = (boxes.at("settings-row-buttons-on-banners"), boxes.at("settings-row-limit-resets"));
    assert!(buttons.y < limit.y, "the buttons first, then the limit, after the rows that were there");
    assert!(boxes.at("settings-row-agent-goes-quiet").y < buttons.y);
    let body = boxes.at("settings-body");
    assert!(limit.y >= body.y && limit.bottom() <= body.bottom() + 1.0, "the last row is in the page's window once the page is taken down to it: {body:?} {limit:?}");
}

#[gpui_kit::test]
fn both_are_on_until_the_file_says_they_are_not_and_a_press_picks_the_other_end_of_its_own_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &banners_on());
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("buttons true, limit reset true"), "{}", said(cx, &view));
    reach(cx, handle, &view, "told-limit-reset");
    click(cx, handle, "told-buttons");
    assert_eq!(*picked.borrow(), [Pick::NotifyButtons(false)]);
    click(cx, handle, "told-limit-reset");
    assert_eq!(*picked.borrow(), [Pick::NotifyButtons(false), Pick::NotifyLimitReset(false)]);

    // The file says both are off: a press turns each on, and the window says what it shows.
    let off = Config::parse("[notifications]\nenabled = true\nbanner_buttons = false\nlimit_reset = false\n").expect("a config");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    assert!(said(cx, &view).contains("buttons false, limit reset false"), "{}", said(cx, &view));
    reach(cx, handle, &view, "told-limit-reset");
    click(cx, handle, "told-buttons");
    click(cx, handle, "told-limit-reset");
    assert_eq!(picked.borrow()[2..], [Pick::NotifyButtons(true), Pick::NotifyLimitReset(true)]);
}

#[gpui_kit::test]
fn a_press_changes_its_own_key_in_its_own_table_and_nothing_else(cx: &mut TestAppContext) {
    // What each pick writes is `config_edit`'s (`Pick::changes`); the window only has to hand over the pick that its switch is for.
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &banners_on());
    let (picked, _listening) = listen(cx, &view);
    reach(cx, handle, &view, "told-limit-reset");
    click(cx, handle, "told-limit-reset");
    let picks = picked.borrow().clone();
    assert_eq!(picks, [Pick::NotifyLimitReset(false)], "one press, one pick, and not the other switch's");
    let keys: Vec<String> = picks[0].changes().iter().map(|change| format!("{change:?}")).collect();
    assert_eq!(keys.len(), 1, "one key: {keys:?}");
    assert!(keys[0].contains("notifications") && keys[0].contains("limit_reset") && !keys[0].contains("banner_buttons"), "{keys:?}");
}

#[gpui_kit::test]
fn with_the_banners_off_neither_row_is_on_the_page_and_neither_is_in_the_search_table(cx: &mut TestAppContext) {
    let off = Config::parse("[notifications]\nenabled = false\n").expect("a config");
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &off);
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("told-buttons") && !boxes.has("told-limit-reset"));
    assert!(boxes.has("notifications"), "the master switch is there: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let table = cx.update(|cx| view.read(cx).searchable_of(Page::Notifications));
    assert!(table.iter().all(|(title, ..)| *title != "Buttons on banners" && *title != "Limit reset banner"));
}

#[gpui_kit::test]
fn the_search_table_has_both_rows_with_the_words_that_find_them(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Notifications, &banners_on());
    let table = cx.update(|cx| view.read(cx).searchable_of(Page::Notifications));
    let row = |title: &str| table.iter().find(|(known, ..)| *known == title).unwrap_or_else(|| panic!("{title} is in the table: {table:?}"));
    let (_, detail, words, group) = row("Buttons on banners");
    assert_eq!(detail, "Open, and Allow or Deny for a short permission");
    assert!(["allow", "deny", "open", "button"].iter().all(|word| words.contains(word)), "{words}");
    // Mended to the new fact (the page in the calm shape): the row stands in the fold `Agents`, which a door to it opens.
    assert_eq!(*group, Some("notifications-agents"));
    let (_, detail, words, group) = row("Limit reset banner");
    assert!(detail.contains("Continue") && detail.contains("limit"), "{detail}");
    assert!(["limit", "reset", "continue", "usage", "quota"].iter().all(|word| words.contains(word)), "{words}");
    assert_eq!(*group, Some("notifications-agents"));
}
