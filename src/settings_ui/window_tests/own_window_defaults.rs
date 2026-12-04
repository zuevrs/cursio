//! Settings, Appearance in a person's own window over a config that says nothing (his A960 for the bar, A979c for the look and A979e for the tabs): the bar's top buttons come on hover while the list is away,
//! the tabs are the list down the left side and the look is Glass. A config that says the old words keeps them in the same window, and a window that a
//! script drives has the old words it always had. `chrome_away_row` and `appearance_calm` open the page over words that the file says; this file opens it over a file that does not.
//! Each test holds the window it means (`OwnWindow`) because the environment is the process's and a unit test is not a person's own window.
//! Mended to the new fact (his A1163d, rule 8): the page has no row for the bar any more, so the word of the bar is read from the line `describe` gives a script, which says what the window does.

use super::*;
use crate::testkit::config::OwnWindow;

#[gpui_kit::test]
fn with_an_empty_config_in_a_persons_own_window_the_bar_is_on_hover_the_tabs_are_a_list_and_the_look_is_glass(cx: &mut TestAppContext) {
    let _own = OwnWindow::now();
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::parse("").unwrap());
    let line = said(cx, &view);
    // The line reads `config.chrome_when_list_away()`, the call that the window itself asks, so a line that says `hover` is what the window does before the file says a word.
    assert!(line.contains("chrome when list away: hover\n"), "`hover` is what the window does with its top buttons before the file says a word: {line}");
    assert!(line.contains("tabs layout: Vertical\n"), "{line}");
    assert!(line.contains("interface style: glass;"), "{line}");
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
