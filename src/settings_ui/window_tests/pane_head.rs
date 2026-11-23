//! The row `Pane head` of the Appearance page: three choices of when the head of a pane draws its parts (`pane_head`: always, on hover, hidden), a press that picks each, and a search that
//! finds the row.

use super::cursor_rows::into_view;
use super::*;
use crate::config::PaneHeadShows;

#[gpui_kit::test]
fn the_appearance_page_has_three_choices_for_the_pane_head_and_a_press_on_each_picks_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in ["pane-head-always", "pane-head-on-hover", "pane-head-hidden", "settings-row-pane-head"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("pane-head")).collect::<Vec<_>>());
    }
    for (name, pick) in [("pane-head-always", PaneHeadShows::Always), ("pane-head-hidden", PaneHeadShows::Hidden), ("pane-head-on-hover", PaneHeadShows::Hover)] {
        into_view(cx, handle, &view, name);
        let before = picked.borrow().len();
        click(cx, handle, name);
        assert_eq!(picked.borrow().get(before), Some(&Pick::PaneHead(pick)), "a press on {name}");
    }
}

#[gpui_kit::test]
fn a_search_for_the_head_finds_the_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["pane head", "pane header", "title bar", "reveal"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, ..)| *page == Page::Appearance && *found == "Pane head"), "searching for {query:?} finds Pane head on Appearance: {hits:?}");
    }
}
