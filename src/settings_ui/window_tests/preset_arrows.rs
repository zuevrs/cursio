//! The arrow keys go from word to word and choose, in the Theme and in the Tab position (P2-9 of the second audit, left over in the third): the words of each are one track and one stop of the Tab
//! key, as every row of choices is, and an arrow picks the word it goes to while the keyboard stays on the row. (They were pictures that were each a stop of the Tab key and took only Enter and
//! Space; the pictures are the words of a track under the miniature of the window now.)

use super::rows_keyboard::{keyboard_is, tab_to, tap};
use super::*;
use crate::config::{StripAt, TabsLayout, TabsPlace, TabsSide};

/// What the keyboard is on after a key.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, key: &str) -> String {
    tap(cx, handle, key);
    keyboard_is(cx, view).0
}

/// What the window's owner does with a pick (it writes it and tells the window), done by hand: the pick is only heard here, and the next key goes on from where the owner put the choice.
fn owner_sets(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, set: impl Fn(&mut SettingsView)) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            set(view);
            cx.notify();
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// A config that puts the tabs at a place, as the file says it.
fn put_at(config: &mut Config, place: TabsPlace) {
    match place {
        TabsPlace::Top => (config.tabs, config.strip_at) = (TabsLayout::Horizontal, StripAt::Top),
        TabsPlace::Bottom => (config.tabs, config.strip_at) = (TabsLayout::Horizontal, StripAt::Bottom),
        TabsPlace::Left => (config.tabs, config.tabs_side) = (TabsLayout::Vertical, TabsSide::Left),
        TabsPlace::Right => (config.tabs, config.tabs_side) = (TabsLayout::Vertical, TabsSide::Right),
    }
}

#[gpui_kit::test]
fn the_arrows_go_from_word_to_word_and_choose_in_the_theme_and_in_the_tab_position(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    owner_sets(cx, handle, &view, |view| view.chosen = ThemeChoice::Dark);

    // The theme: Dark, Light, Auto. Right goes on and chooses, and from the last it comes round to the first, as in a row of segments.
    assert!(tab_to(cx, handle, &view, "theme", 60), "Tab comes to the row of the theme, once");
    for (key, now) in [
        ("right", ThemeChoice::Light),
        ("right", ThemeChoice::Auto),
        ("right", ThemeChoice::Dark),
        ("left", ThemeChoice::Auto),
        ("home", ThemeChoice::Dark),
        ("end", ThemeChoice::Auto),
    ] {
        assert_eq!(press(cx, handle, &view, key), "theme", "{key}: the keyboard stays on the row, the choice goes");
        assert_eq!(picked.borrow().last(), Some(&Pick::Theme(now)), "{key} picks {now:?}");
        owner_sets(cx, handle, &view, |view| view.chosen = now);
    }
    assert_eq!(picked.borrow().len(), 6, "one pick for each key: {:?}", picked.borrow());

    // The tabs, MENDED to the new fact (his A1163d: the cards `tabs-layout-horizontal` and `tabs-layout-vertical` are gone, and where the tabs stand is the one row `Tab position`): four words, Top, Bottom,
    // Left and Right, each a place and not a layout; down also goes on and up goes back, and the last one is where `end` goes.
    picked.borrow_mut().clear();
    assert!(tab_to(cx, handle, &view, "tabs-side", 60), "Tab comes to the row of the places, once");
    for (key, place) in [("down", TabsPlace::Bottom), ("end", TabsPlace::Right), ("up", TabsPlace::Left), ("home", TabsPlace::Top)] {
        assert_eq!(press(cx, handle, &view, key), "tabs-side", "{key}: the keyboard stays on the row");
        assert_eq!(picked.borrow().last(), Some(&Pick::TabsPlace(place)), "{key} picks {place:?}");
        owner_sets(cx, handle, &view, |view| put_at(&mut view.config, place));
    }
    assert_eq!(picked.borrow().len(), 4, "one pick for each key: {:?}", picked.borrow());
}
