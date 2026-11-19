//! Settings, Appearance: the row `Empty Thread background` (b2636). It had two words in a track; it has the five of the list that an empty Thread draws its backgrounds from
//! (`chat_ui::backdrops::LIST`) in one chip and a list under it, in the order of the list, with the chosen one ticked; a press on a word picks that setting and nothing else; the page
//! says the setting in its account; and the search finds the row by the name of each background and by the words that a person looks for one by.

use super::cursor_rows::into_view;
use super::*;
use crate::chat_ui::backdrops::{self, LIST};
use crate::config::ThreadBackground;
use crate::plugin_scenes::SceneData;
use std::sync::Arc;

/// The name that the list gives the row of a word: `ID-WORD`, made of the word's name as the chips make their slugs.
fn row_of(name: &str) -> String {
    format!("thread-background-{}", crate::probe::slug(name, || name.to_string()))
}

#[gpui_kit::test]
fn the_row_is_one_chip_and_a_list_with_a_word_for_each_background_in_the_order_of_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    into_view(cx, handle, &view, "select-thread-background");
    let shut = drawn(cx, handle);
    assert!(shut.has("select-thread-background"), "five words are a chip, not a track");
    assert!(!shut.has("thread-background-glyphs"), "and the track's words are not drawn while the list is shut");
    for entry in &LIST {
        assert!(!shut.has(&row_of(&entry.label())), "{}: the list is shut", entry.label());
    }
    click(cx, handle, "select-thread-background");
    let boxes = drawn(cx, handle);
    let rows: Vec<Spot> = LIST.iter().map(|entry| boxes.at(&row_of(&entry.label()))).collect();
    assert_eq!(rows.len(), 5, "a row for each of the five");
    for pair in rows.windows(2) {
        assert!(same(pair[1].y - pair[0].y, controls::MENU_PITCH), "the rows are in the order of the list, a menu's pitch apart: {pair:?}");
    }
    // The field of glyphs is what a file that says nothing has, and it is the one that is ticked, and no other.
    let tick = boxes.at("select-thread-background-tick");
    assert!(tick.y >= rows[0].y - 0.5 && tick.bottom() <= rows[0].bottom() + 0.5, "the tick is in the row of {}: {tick:?} {:?}", LIST[0].label(), rows[0]);
    assert_eq!(boxes.0.keys().filter(|name| name.ends_with("-tick")).count(), 1, "one tick");
}

#[gpui_kit::test]
fn a_press_on_a_word_picks_that_background_and_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "select-thread-background");
    for entry in &LIST {
        click(cx, handle, "select-thread-background");
        click(cx, handle, &row_of(&entry.label()));
        assert!(!drawn(cx, handle).has(&row_of(&entry.label())), "{}: the list is put away when a word is taken", entry.label());
    }
    let want: Vec<Pick> = LIST.iter().map(|entry| Pick::ThreadBackground(entry.setting())).collect();
    assert_eq!(*picked.borrow(), want, "each press picked its own setting, in the order of the presses");
    assert_eq!(LIST.iter().map(|entry| entry.setting()).collect::<Vec<_>>(), [ThreadBackground::Glyphs, ThreadBackground::Off, ThreadBackground::Aurora, ThreadBackground::Dots, ThreadBackground::Dusk]);
}

#[gpui_kit::test]
fn the_tick_and_the_account_of_the_page_are_the_background_that_the_file_has(cx: &mut TestAppContext) {
    for entry in &LIST {
        let config = Config { thread_background: entry.setting(), ..Config::default() };
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
        let account = said(cx, &view);
        assert!(account.contains(&format!("thread background: {}", entry.key)), "{}: {account}", entry.label());
        into_view(cx, handle, &view, "select-thread-background");
        click(cx, handle, "select-thread-background");
        let boxes = drawn(cx, handle);
        let (row, tick) = (boxes.at(&row_of(&entry.label())), boxes.at("select-thread-background-tick"));
        assert!(tick.y >= row.y - 0.5 && tick.bottom() <= row.bottom() + 0.5, "{}: the tick is in its row: {tick:?} {row:?}", entry.label());
    }
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_the_name_of_each_background_and_by_the_words_of_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["empty thread background", "aurora", "dot grid", "dusk", "plain", "gradient", "wallpaper"] {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Empty Thread background"), "{query:?}: {found:?}");
    }
}

/// The scenes given to the list for the length of a test (`chat_ui::backdrops::set_scenes`), and none when the guard goes: a thread that a test leaves a registry on is the next test's.
struct Given;

impl Given {
    fn scenes(list: &[(&str, &str, &str)]) -> Given {
        backdrops::set_scenes(list.iter().map(|(plugin, id, name)| Arc::new(SceneData::sample(plugin, id, name))).collect());
        Given
    }
}

impl Drop for Given {
    fn drop(&mut self) {
        backdrops::set_scenes(Vec::new());
    }
}

#[gpui_kit::test]
fn a_plugins_scene_is_one_row_more_after_the_five_named_as_the_plugin_wrote_it_and_a_press_picks_its_key(cx: &mut TestAppContext) {
    let _given = Given::scenes(&[("forest", "dawn", "Forest dawn")]);
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "select-thread-background");
    click(cx, handle, "select-thread-background");
    let boxes = drawn(cx, handle);
    let rows: Vec<Spot> = backdrops::all().iter().map(|entry| boxes.at(&row_of(&entry.label()))).collect();
    assert_eq!(rows.len(), 6, "a row for each of the five and one for the scene, last");
    for pair in rows.windows(2) {
        assert!(same(pair[1].y - pair[0].y, controls::MENU_PITCH), "the rows are a menu's pitch apart: {pair:?}");
    }
    assert!(boxes.has(&row_of("Forest dawn")), "the row has the plugin's words, as they were written");
    click(cx, handle, &row_of("Forest dawn"));
    assert_eq!(*picked.borrow(), [Pick::ThreadBackground(ThreadBackground::Scene("forest/dawn".to_string()))], "a press picks the scene's key and nothing else");
}

#[gpui_kit::test]
fn the_tick_is_in_the_scenes_row_while_its_plugin_is_on_and_in_the_first_row_while_it_is_off(cx: &mut TestAppContext) {
    let key = ThreadBackground::Scene("forest/dawn".to_string());
    let config = Config { thread_background: key.clone(), ..Config::default() };
    {
        let _given = Given::scenes(&[("forest", "dawn", "Forest dawn")]);
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
        let account = said(cx, &view);
        assert!(account.contains("thread background: forest/dawn\n"), "{account}");
        assert!(
            account.contains("  thread scene: forest/dawn \"Forest dawn\" layers [back.png depth 0 png 1 bytes] parallax 14 9 reduced motion still\n"),
            "the account tells what was read of the scene, for the scripts: {account}"
        );
        into_view(cx, handle, &view, "select-thread-background");
        click(cx, handle, "select-thread-background");
        let boxes = drawn(cx, handle);
        let (row, tick) = (boxes.at(&row_of("Forest dawn")), boxes.at("select-thread-background-tick"));
        assert!(tick.y >= row.y - 0.5 && tick.bottom() <= row.bottom() + 0.5, "the tick is in the scene's row: {tick:?} {row:?}");
    }
    // The plugin is off: the file still says the key, the page says that the list has no such entry, and the tick is where the Thread's drawing is, the first row.
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let account = said(cx, &view);
    assert!(account.contains("thread background: forest/dawn (not in the list)"), "{account}");
    assert!(!account.contains("thread scene:"), "no plugin gives a scene now, so the account tells of none: {account}");
    into_view(cx, handle, &view, "select-thread-background");
    click(cx, handle, "select-thread-background");
    let boxes = drawn(cx, handle);
    let (row, tick) = (boxes.at(&row_of(&LIST[0].label())), boxes.at("select-thread-background-tick"));
    assert!(tick.y >= row.y - 0.5 && tick.bottom() <= row.bottom() + 0.5, "the tick is in the first row: {tick:?} {row:?}");
    assert_eq!(boxes.0.keys().filter(|name| name.ends_with("-tick")).count(), 1, "one tick");
}
