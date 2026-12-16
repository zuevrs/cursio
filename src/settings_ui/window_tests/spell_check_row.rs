//! The row `Check spelling while typing` on the tab Thread of the Agents page (key `spell_check`): a switch that is off until the file says it is on, that picks its own pick on a press, and that has no
//! fold to open when the file turns it on (`agents_more.rs` has that case). That the search finds it is the lock-step test of `searchable_of`; what a Thread draws is
//! `chat_ui/window_tests/spell_check.rs`. Nothing is started and nothing is written.

use super::*;

#[gpui_kit::test]
fn the_tab_thread_has_the_row_of_the_spell_check_and_a_press_picks_the_other_end_of_its_switch(cx: &mut TestAppContext) {
    // Mended to the NEW fact (the tabs): the row is in view on the tab Thread and no fold holds it.
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            assert!(!items.iter().any(|item| matches!(item, Item::Advanced(_))), "the tab Thread has no fold");
            let titles: Vec<&str> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
            assert!(titles.contains(&"Check spelling"), "the row is on the tab: {titles:?}");
        })
    })
    .unwrap();
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "settings-spell-check");
    assert!(boxes.has("settings-row-check-spelling"), "the row's title is named for the scripts: {:?}", boxes.0.keys().filter(|key| key.contains("spell")).collect::<Vec<_>>());
    // The file says nothing: it is off, so a press turns it on.
    click(cx, handle, "settings-spell-check");
    assert_eq!(*picked.borrow(), [Pick::SpellCheck(true)]);
    // What that pick writes is the key `spell_check`, and a config that reads it back has the check.
    let written = crate::config_edit::apply("", &Pick::SpellCheck(true).changes()).expect("the pick makes a file");
    assert!(written.contains("spell_check = true"), "the key and its word: {written}");
    assert!(Config::parse(&written).expect("the file reads").spell_check());
    // The file says it is on: a press turns it off.
    let on = Config { spell_check: Some(true), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-spell-check");
    click(cx, handle, "settings-spell-check");
    assert_eq!(picked.borrow().last(), Some(&Pick::SpellCheck(false)));
}
