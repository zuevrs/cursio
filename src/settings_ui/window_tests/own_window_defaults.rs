//! Settings, Appearance in a person's own window over a config that says nothing (his A960 for the bar, A979c for the look and A979e for the tabs): `On hover` is the chosen word of the row
//! `Bar when the list is away`, the tabs are the list down the left side and the look is Glass. A config that says the old words keeps them in the same window, and a window that a
//! script drives has the old words it always had. `chrome_away_row` and `appearance_calm` open the page over words that the file says; this file opens it over a file that does not.
//! Each test holds the window it means (`OwnWindow`) because the environment is the process's and a unit test is not a person's own window.

use super::*;
use crate::config::OwnWindow;

#[gpui_kit::test]
fn with_an_empty_config_in_a_persons_own_window_the_bar_is_on_hover_the_tabs_are_a_list_and_the_look_is_glass(cx: &mut TestAppContext) {
    let _own = OwnWindow::now();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::parse("").unwrap());
    let line = said(cx, &view);
    // The row draws the chosen word from `config.chrome_when_list_away()`, the same call that this line reads, so a line that says `hover` is the row with `On hover` raised.
    assert!(line.contains("chrome when list away: hover\n"), "`On hover` is the chosen one of the row `Bar when the list is away` before the file says a word: {line}");
    assert!(line.contains("tabs layout: Vertical\n"), "{line}");
    assert!(line.contains("interface style: glass;"), "{line}");
    // The row and its two choices are there to press, as with a file that says a word.
    let boxes = drawn(cx, handle);
    for name in ["chrome-when-list-away-always", "chrome-when-list-away-on-hover", "settings-row-bar-when-the-list-is-away"] {
        assert!(boxes.has(name), "{name} is on the Appearance page");
    }
}

#[gpui_kit::test]
fn the_defaults_of_the_window_are_what_an_empty_config_shows_and_a_press_still_writes_the_word_of_its_choice(cx: &mut TestAppContext) {
    let _own = OwnWindow::now();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("chrome when list away: hover\n"));
    // A press on the choice that is chosen already writes its word too: the file takes the word of the person, and a later change of the defaults does not move it.
    super::cursor_rows::into_view(cx, handle, &view, "chrome-when-list-away-on-hover");
    click(cx, handle, "chrome-when-list-away-on-hover");
    assert_eq!(*picked.borrow(), [Pick::ChromeWhenListAway(crate::config::ChromeWhenListAway::Hover)]);
}

#[gpui_kit::test]
fn a_config_that_says_the_old_words_keeps_them_in_a_persons_own_window(cx: &mut TestAppContext) {
    let _own = OwnWindow::now();
    let said_words = Config::parse("tabs = \"horizontal\"\ninterface_style = \"classic\"\nchrome_when_list_away = \"always\"\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &said_words);
    let line = said(cx, &view);
    assert!(line.contains("tabs layout: Horizontal\n"), "{line}");
    assert!(line.contains("interface style: classic;"), "{line}");
    assert!(line.contains("chrome when list away: always (the tabs are along the top: no list to put away)\n"), "{line}");
}

#[gpui_kit::test]
fn in_a_window_that_a_script_drives_an_empty_config_is_the_old_way(cx: &mut TestAppContext) {
    let _script = OwnWindow::scripted();
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::parse("").unwrap());
    let line = said(cx, &view);
    assert!(line.contains("tabs layout: Horizontal\n"), "{line}");
    assert!(line.contains("interface style: classic;"), "{line}");
    assert!(line.contains("chrome when list away: always (the tabs are along the top: no list to put away)\n"), "{line}");
}
