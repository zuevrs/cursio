//! How the server stands, said in one word (his A1119: Rex Beta shows the state of its server). It was a line over the list of pages, on every page; it is a row of About now, and Diagnostics has the row
//! of how the server fares. The word is read from the same place as the row of the server on the Updates page, so the two never disagree; it is drawn only for what the window was told (it never
//! guesses), and a server that is not of this build has `Open`, which goes to the Updates page. The windows are GPUI's test platform: nothing is started or ended.

use super::*;
use crate::remote::Build;
use crate::session::Holder;
use crate::settings_ui::about_page::server_status;

/// The window tells the page what holds its panes.
fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, holder: Holder) {
    cx.update(|cx| view.update(cx, |view, cx| view.set_server(holder, cx)));
}

/// The titles of the rows that a search of About looks through.
fn searched_titles(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<&'static str> {
    cx.update(|cx| view.read(cx).searchable_of(Page::About)).into_iter().map(|row| row.0).collect()
}

#[gpui_kit::test]
fn the_word_is_what_the_window_knows_of_the_server_and_none_where_it_was_told_nothing(cx: &mut TestAppContext) {
    let _ = cx;
    assert_eq!(server_status(None), None, "a row says what is known: nothing was told");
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
    assert!(!other.0.contains("0123abcd"), "the row names no id of a build: a person who has just updated reads a version, not a hash");
}

/// MENDED to the new fact: the state of the server was a line over the list of pages, drawn on every page once the window had told, and none in the strip of a narrow window. It is a row of About, which
/// stands once the window has told and is found by a search then, and no page has the line over its list any more. What stays is that nothing is drawn, or found, before the window has told.
#[gpui_kit::test]
fn the_server_is_a_row_of_about_once_the_window_has_told_and_no_line_stands_over_the_list_of_pages(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-row-version"), "the page is drawn: {:?}", boxes.0.keys().filter(|name| name.starts_with("settings-row-")).collect::<Vec<_>>());
    assert!(!boxes.has("settings-row-server") && !boxes.has("about-server"), "nothing was told: no row");
    assert!(!searched_titles(cx, &view).contains(&"Server"), "nothing was told: nothing to find");
    for holder in [Holder::Server(Build::Same), Holder::ThisWindow] {
        told(cx, &view, holder.clone());
        let boxes = drawn(cx, handle);
        assert!(boxes.has("settings-row-server") && boxes.has("about-server"), "{holder:?}: told, so the row is drawn");
        assert!(searched_titles(cx, &view).contains(&"Server"), "{holder:?}: a row that is drawn is found by a search");
    }
    // The list of pages has no line of its own, on this page or on another.
    assert!(!drawn(cx, handle).has("settings-server-status"), "the list of About has no line");
    click(cx, handle, "page-general");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("page-general-label"), "the list is the wide one: {:?}", boxes.0.keys().filter(|name| name.starts_with("page-")).take(4).collect::<Vec<_>>());
    assert!(!boxes.has("settings-server-status"), "General has no line over its list of pages either");
}

/// The page that Settings stands on once `Open` on the row of the server was pressed, in a window that was told `holder`: none where the row has no `Open`.
fn page_after_open(cx: &mut TestAppContext, holder: Holder) -> Option<Page> {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    told(cx, &view, holder);
    if !drawn(cx, handle).has("about-server-open") {
        return None;
    }
    click(cx, handle, "about-server-open");
    Some(cx.update(|cx| view.read(cx).page))
}

/// MENDED to the new fact: the line that wanted a look was itself the press that opened the Updates page; the row has `Open` for it, and a row at rest has no press.
#[gpui_kit::test]
fn a_server_that_is_not_of_this_build_has_open_which_goes_to_the_updates_page_and_one_at_rest_has_none(cx: &mut TestAppContext) {
    // At rest the row is a word: the panes are where they should be and there is nowhere to go from it.
    assert_eq!(page_after_open(cx, Holder::Server(Build::Same)), None, "a row at rest has no `Open`");
    assert_eq!(page_after_open(cx, Holder::ThisWindow), None, "nor has the row of a window that holds its panes itself");
    // A server of another build, and one that named no build: `Open` goes to the Updates page, where the row `Session server` says it in full and has the button.
    assert_eq!(page_after_open(cx, Holder::Server(Build::Other("0123abcd".to_string()))), Some(Page::Updates), "another version opens the Updates page");
    assert_eq!(page_after_open(cx, Holder::Server(Build::Older)), Some(Page::Updates), "an older version opens the Updates page");
}
