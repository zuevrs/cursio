//! Settings, Notifications: the row `Sound volume` (`notifications.sound_volume`; b2025), the fourth row of the first card, above the grid, so that the eight rows under the
//! grid stay eight (`LATER_CARDS`). Three steps, Quiet, Normal and Loud; a press picks that step and writes nothing else; the row stands whether the banners are on or not (a
//! tone is played with them off as well); the readout says the step; and the search finds the row by what a person would call it.

use super::keyboard_page::touch;
use super::*;

fn titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<&'static str> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.items(Page::Notifications, window, cx).iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect()
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_row_ends_the_first_card_above_the_grid_and_a_press_picks_that_step_and_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &Config::default());
    let rows = titles(cx, handle, &view);
    let at = |title: &str| rows.iter().position(|row| *row == title).unwrap_or_else(|| panic!("the page has {title}: {rows:?}"));
    assert_eq!(rows.iter().filter(|row| **row == "Sound volume").count(), 1, "{rows:?}");
    // Mended to the NEW fact (pack_settings_same_thing_twice_1129): the row `Dock badge counts` is gone, the Badge cells of the grid are the one place that says what the number counts.
    assert_eq!(rows[..3], ["Banners", "Dock badge", "Sound volume"], "the first card is the two masters of the grid and the volume of its Sound column: {rows:?}");
    assert!(at("Sound volume") < at("Bell"), "and the rows that hang under the banners come after it: {rows:?}");
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "sound-volume-loud");
    touch(cx, handle, &view, "sound-volume-quiet");
    touch(cx, handle, &view, "sound-volume-normal");
    assert_eq!(
        *picked.borrow(),
        [Pick::SoundVolume(config::SoundVolume::Loud), Pick::SoundVolume(config::SoundVolume::Quiet), Pick::SoundVolume(config::SoundVolume::Normal)]
    );
}

#[gpui_kit::test]
fn the_row_stands_with_the_banners_off_too_and_the_readout_says_the_step(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.notifications.enabled = false;
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config);
    let rows = titles(cx, handle, &view);
    assert!(rows.contains(&"Sound volume"), "a tone does not need the banners: {rows:?}");
    assert!(!rows.contains(&"Bell"), "and the rows that hang under the banners are still gone: {rows:?}");
    let said_now = said(cx, &view);
    assert!(said_now.contains("sound volume: normal"), "{said_now}");
    config.notifications.sound_volume = config::SoundVolume::Loud;
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&config, ThemeChoice::Auto, cx))).expect("the window is open");
    drawn(cx, handle);
    let said_now = said(cx, &view);
    assert!(said_now.contains("sound volume: loud"), "{said_now}");
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_would_call_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["sound volume", "volume", "louder", "quieter", "chime"] {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Notifications && *title == "Sound volume"), "{query:?}: {found:?}");
    }
}
