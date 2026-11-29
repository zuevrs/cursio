//! Settings, Appearance: the row `Thread background` (b2636, A1145; it was called `Empty Thread background` until the scenes stayed behind the whole Thread). It is the picture of the background in use, its name and `Choose...`: the chip and the list of the five words that it had are the card
//! that `Choose...` asks the window for (`chat_ui::scene_card`, whose tests are `scene_card.rs`), so there is ONE chooser. A press on `Choose...` is a request for the card and picks nothing, the page says the
//! setting in its account, and the search finds the row by the name of each background and by the words that a person looks for one by.

use super::cursor_rows::into_view;
use super::*;
use crate::chat_ui::backdrops::{self, LIST};
use crate::config::ThreadBackground;
use crate::plugin_scenes::SceneData;
use std::sync::Arc;

/// The name that the row gives the words of a background: `thread-background-name-WORD`, made of the word's name as the chips make their slugs.
fn row_of(name: &str) -> String {
    format!("thread-background-name-{}", crate::probe::slug(name, || name.to_string()))
}

#[gpui_kit::test]
fn the_row_is_the_picture_and_the_name_of_the_background_in_use_and_choose_and_the_old_list_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    into_view(cx, handle, &view, "thread-background-choose");
    let boxes = drawn(cx, handle);
    assert!(
        boxes.has("thread-background-thumb") && boxes.has(&row_of(&LIST[0].label())) && boxes.has("thread-background-choose"),
        "the picture, the name of what stands (the field of letters is what a file that says nothing has) and the button: {:?}",
        boxes.0.keys().filter(|name| name.contains("thread-background")).collect::<Vec<_>>()
    );
    assert!(!boxes.has("select-thread-background"), "the chip and its list are gone: the card is the one chooser");
    for entry in LIST.iter().skip(1) {
        assert!(!boxes.has(&row_of(&entry.label())), "{}: only the name of the one that stands is in the row", entry.label());
    }
    let (thumb, name, choose) = (boxes.at("thread-background-thumb"), boxes.at(&row_of(&LIST[0].label())), boxes.at("thread-background-choose"));
    assert!(thumb.x < name.x && name.x < choose.x, "the picture, then the name, then the button: {thumb:?} {name:?} {choose:?}");
    assert!(thumb.w > 0.0 && thumb.h > 0.0, "the picture has a box: {thumb:?}");
}

#[gpui_kit::test]
fn a_press_on_choose_asks_the_window_for_the_card_and_picks_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let asked = Rc::new(RefCell::new(0u32));
    let counting = asked.clone();
    let _hearing = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::ChooseScene) {
                *counting.borrow_mut() += 1;
            }
        })
    });
    into_view(cx, handle, &view, "thread-background-choose");
    click(cx, handle, "thread-background-choose");
    assert_eq!(*asked.borrow(), 1, "one press, one ask for the card");
    assert!(picked.borrow().is_empty(), "the row writes nothing: the card does, where a background is chosen: {:?}", picked.borrow());
    click(cx, handle, "thread-background-choose");
    assert_eq!(*asked.borrow(), 2, "and again");
}

#[gpui_kit::test]
fn the_account_of_the_page_and_the_name_in_the_row_are_the_background_that_the_file_has(cx: &mut TestAppContext) {
    for entry in &LIST {
        let config = Config { thread_background: entry.setting(), ..Config::default() };
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
        let account = said(cx, &view);
        assert!(account.contains(&format!("thread background: {}", entry.key)), "{}: {account}", entry.label());
        into_view(cx, handle, &view, "thread-background-choose");
        let boxes = drawn(cx, handle);
        assert!(boxes.has(&row_of(&entry.label())), "{}: the row names it", entry.label());
    }
    assert_eq!(LIST.iter().map(|entry| entry.setting()).collect::<Vec<_>>(), [ThreadBackground::Glyphs, ThreadBackground::Off, ThreadBackground::Aurora, ThreadBackground::Dots, ThreadBackground::Dusk]);
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_the_name_of_each_background_and_by_the_words_of_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["thread background", "empty thread background", "scene", "conversation", "aurora", "dot grid", "dusk", "plain", "gradient", "wallpaper"] {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Thread background"), "{query:?}: {found:?}");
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
fn a_plugins_scene_is_named_in_the_row_as_the_plugin_wrote_it_while_its_plugin_is_on_and_the_first_entry_is_named_while_it_is_off(cx: &mut TestAppContext) {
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
        into_view(cx, handle, &view, "thread-background-choose");
        let boxes = drawn(cx, handle);
        assert!(boxes.has(&row_of("Forest dawn")) && boxes.has("thread-background-thumb"), "the row names the scene as its plugin wrote it, and shows it");
        assert!(!boxes.has(&row_of(&LIST[0].label())), "and not the first entry as well");
    }
    // The plugin is off: the file still says the key, the page says that the list has no such entry, and the row is where the Thread's drawing is, the first entry.
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let account = said(cx, &view);
    assert!(account.contains("thread background: forest/dawn (not in the list)"), "{account}");
    assert!(!account.contains("thread scene:"), "no plugin gives a scene now, so the account tells of none: {account}");
    into_view(cx, handle, &view, "thread-background-choose");
    let boxes = drawn(cx, handle);
    assert!(boxes.has(&row_of(&LIST[0].label())), "the row names the first entry, which is what the Thread draws");
    assert!(!boxes.has(&row_of("Forest dawn")), "and no scene that no plugin gives");
}
