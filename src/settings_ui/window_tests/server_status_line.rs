//! Settings, the list of pages: one line over the list says how the server stands, a dot, `Server` and a word (his A1119: Rex Beta's list begins with the state of its server). It is read from the
//! same place as the row of the server on the Updates page, so the two never disagree; it is drawn only for what the window was told (it never guesses) and the strip of a narrow window, which has no room for
//! a line of its own, has none. The windows are GPUI's test platform: nothing is started or ended.

use super::welcome_settings::narrow;
use super::*;
use crate::remote::Build;
use crate::session::Holder;
use crate::settings_ui::about_page::server_status;

/// The window tells the page what holds its panes.
fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, holder: Holder) {
    cx.update(|cx| view.update(cx, |view, cx| view.set_server(holder, cx)));
}

#[gpui_kit::test]
fn the_word_is_what_the_window_knows_of_the_server_and_none_where_it_was_told_nothing(cx: &mut TestAppContext) {
    let _ = cx;
    assert_eq!(server_status(None), None, "a line says what is known: nothing was told");
    assert_eq!(server_status(Some(&Holder::ThisWindow)), Some(("This window", true)));
    assert_eq!(server_status(Some(&Holder::Server(Build::Same))), Some(("Running", true)));
    // A server that is not of this build is a state that wants a look, and the word says which kind it is, as the row of the Updates page does: older where it named no build, another where it named one.
    // MENDED to the new fact: the two words (`Older build`, `Other build`) became `Older version` and `Another version`, the words of what a person sees after an update, and a word is a look,
    // so they are no longer pinned here; what stays is the logic: neither is at rest, the two kinds are told apart, neither reads as the state at rest, and no id of a build is shown.
    let older = server_status(Some(&Holder::Server(Build::Older))).expect("a server that named no build is told");
    let other = server_status(Some(&Holder::Server(Build::Other("0123abcd".to_string())))).expect("a server of another build is told");
    let at_rest = server_status(Some(&Holder::Server(Build::Same))).expect("a server of this build is told").0;
    assert!(!older.1 && !other.1, "a server that is not of this build wants a look: {older:?} {other:?}");
    assert_ne!(older.0, other.0, "older where it named no build, another where it named one");
    assert!(older.0 != at_rest && other.0 != at_rest, "a state that wants a look never reads as the one at rest");
    assert!(!other.0.contains("0123abcd"), "the line names no id of a build: a person who has just updated reads a version, not a hash");
}
#[gpui_kit::test]
fn the_line_is_drawn_once_the_window_has_told_and_the_strip_of_a_narrow_window_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("page-general-label"), "the list is the wide one, whose rows have a label of their own: {:?}", boxes.0.keys().filter(|name| name.starts_with("page-")).take(4).collect::<Vec<_>>());
    assert!(!boxes.has("settings-server-status"), "nothing was told: no line");
    told(cx, &view, Holder::Server(Build::Same));
    assert!(drawn(cx, handle).has("settings-server-status"), "told that the panes are held by a server of this build: the line is drawn");
    told(cx, &view, Holder::ThisWindow);
    assert!(drawn(cx, handle).has("settings-server-status"), "told that the window holds its panes itself: the line is still drawn");
    // The strip of a narrow window is the search and the pages as chips, with no room for a line of its own.
    let strip = narrow(cx, handle, 410.0, 800.0);
    assert!(!strip.has("settings-server-status"), "the strip has no line: {:?}", strip.0.keys().filter(|name| name.contains("server")).collect::<Vec<_>>());
}

/// The page that Settings stands on once the line over the list was pressed, a window that was told `holder` and opened on General.
fn page_after_pressing_the_line(cx: &mut TestAppContext, holder: Holder) -> Page {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    told(cx, &view, holder);
    drawn(cx, handle);
    click(cx, handle, "settings-server-status");
    cx.update(|cx| view.read(cx).page)
}

#[gpui_kit::test]
fn a_line_that_wants_a_look_opens_the_updates_page_when_it_is_pressed_and_a_line_at_rest_is_no_press(cx: &mut TestAppContext) {
    // At rest the line is a word: the panes are where they should be and there is nowhere to go from it.
    assert_eq!(page_after_pressing_the_line(cx, Holder::Server(Build::Same)), Page::General, "a line at rest is no press");
    assert_eq!(page_after_pressing_the_line(cx, Holder::ThisWindow), Page::General, "nor is the line of a window that holds its panes itself");
    // A server of another build, and one that named no build: a press goes to the Updates page, where the row `Session server` says it in full and has the button.
    assert_eq!(page_after_pressing_the_line(cx, Holder::Server(Build::Other("0123abcd".to_string()))), Page::Updates, "another version opens the Updates page");
    assert_eq!(page_after_pressing_the_line(cx, Holder::Server(Build::Older)), Page::Updates, "an older version opens the Updates page");
}
