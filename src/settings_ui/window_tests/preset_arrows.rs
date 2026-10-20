//! The arrow keys go from picture card to picture card and choose, in the Theme and in the Tabs (P2-9 of the second audit, left over
//! in the third): until then the cards were three stops of the Tab key that took only Enter and Space, and the arrows, which move a row
//! of segments, did nothing on them.

use super::rows_keyboard::{keyboard_is, tab_to, tap};
use super::*;

/// What the keyboard is on after a key, and what the window was told to choose since the last look.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, key: &str) -> String {
    tap(cx, handle, key);
    keyboard_is(cx, view).0
}

#[gpui_kit::test]
fn the_arrows_go_from_card_to_card_and_choose_in_the_theme_and_in_the_tabs(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);

    // The theme: Dark, Light, Auto. Right goes on and chooses, and from the last it comes round to the first, as in a row of segments.
    assert!(tab_to(cx, handle, &view, "theme-dark", 60), "Tab comes to the first card of the theme");
    assert_eq!(press(cx, handle, &view, "right"), "theme-light", "the keyboard goes with the choice");
    assert_eq!(*picked.borrow(), [Pick::Theme(ThemeChoice::Light)]);
    assert_eq!(press(cx, handle, &view, "right"), "theme-auto");
    assert_eq!(press(cx, handle, &view, "right"), "theme-dark", "from the last it comes round to the first");
    assert_eq!(press(cx, handle, &view, "left"), "theme-auto", "and back the other way");
    assert_eq!(press(cx, handle, &view, "home"), "theme-dark");
    assert_eq!(press(cx, handle, &view, "end"), "theme-auto");
    assert_eq!(
        *picked.borrow(),
        [
            Pick::Theme(ThemeChoice::Light),
            Pick::Theme(ThemeChoice::Auto),
            Pick::Theme(ThemeChoice::Dark),
            Pick::Theme(ThemeChoice::Auto),
            Pick::Theme(ThemeChoice::Dark),
            Pick::Theme(ThemeChoice::Auto),
        ]
    );
    // Enter and Space still choose the card that has the keyboard, and the keyboard stays on it.
    picked.borrow_mut().clear();
    assert_eq!(press(cx, handle, &view, "enter"), "theme-auto");
    // (A choice is chosen again when the key comes up as well as when it goes down: the same choice twice is no harm.)
    assert!(!picked.borrow().is_empty() && picked.borrow().iter().all(|pick| *pick == Pick::Theme(ThemeChoice::Auto)), "{:?}", picked.borrow());

    // The tabs: two cards, down also goes on.
    picked.borrow_mut().clear();
    assert!(tab_to(cx, handle, &view, "tabs-layout-horizontal", 60), "Tab comes to the first card of the tabs");
    assert_eq!(press(cx, handle, &view, "down"), "tabs-layout-vertical");
    assert_eq!(*picked.borrow(), [Pick::Tabs(config::TabsLayout::Vertical)]);
    assert_eq!(press(cx, handle, &view, "up"), "tabs-layout-horizontal");
    assert_eq!(*picked.borrow(), [Pick::Tabs(config::TabsLayout::Vertical), Pick::Tabs(config::TabsLayout::Horizontal)]);
}
