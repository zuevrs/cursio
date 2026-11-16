//! The row `Tab list side` on the Appearance page (`tabs_side`, build187, b673): two choices (Left, Right) that write the word of the file and nothing else, the
//! sentence under the title (and what it says while the tabs are along the top), the line `describe` gives a script, the place of the row (after `Sidebar swipe`
//! and before `Auto-hide the tab list`, moving no row that a script clicks) and a search that finds it by the words a person has. The two rows about the list that
//! name an edge say the edge the list stands at.

use super::cursor_rows::into_view;
use super::*;
use crate::config::TabsSide;

#[gpui_kit::test]
fn the_appearance_page_has_a_row_for_the_side_and_a_press_on_a_choice_writes_that_word(cx: &mut TestAppContext) {
    let config = Config::parse("tabs = \"vertical\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("tabs side: left\n"), "the list is at the left until the file says otherwise: {line}");
    let boxes = drawn(cx, handle);
    for name in ["tabs-side-left", "tabs-side-right", "settings-row-tab-list-side"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("side")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "tabs-side-right");
    click(cx, handle, "tabs-side-right");
    assert_eq!(*picked.borrow(), [Pick::TabsSide(TabsSide::Right)], "a press on a choice writes the word of that choice, and nothing else");
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let right = Config::parse("tabs = \"vertical\"\ntabs_side = \"right\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &right);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("tabs side: right\n"));
    into_view(cx, handle, &view, "tabs-side-left");
    click(cx, handle, "tabs-side-left");
    assert_eq!(*picked.borrow(), [Pick::TabsSide(TabsSide::Left)]);
}

#[gpui_kit::test]
fn the_line_for_a_script_says_that_there_is_no_list_to_put_on_a_side_with_the_tabs_along_the_top(cx: &mut TestAppContext) {
    let top = Config::parse("tabs = \"horizontal\"\ntabs_side = \"right\"\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &top);
    let line = said(cx, &view);
    assert!(line.contains("tabs side: right (the tabs are along the top: no list to put on a side)"), "{line}");
}

/// The row stands in the group of the list, after the gesture and before the hiding, and not straight under the `Tabs` pictures: a row there pushes Density
/// past the 543 points that the scripts of the suite click without scrolling (`tabs_hide_row.rs` pins the same for its row).
#[gpui_kit::test]
fn the_row_stands_between_the_swipe_and_the_hiding_and_moves_no_row_that_a_script_clicks(cx: &mut TestAppContext) {
    let config = Config::parse("tabs = \"vertical\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let first = drawn(cx, handle);
    let (body, density) = (first.at("settings-body"), first.at("density-compact"));
    assert!(density.bottom() - body.y <= 543.0, "Density is where `scale_gui.sh` clicks it, in a page of 543: {density:?} in {body:?}");
    let boxes = into_view(cx, handle, &view, "tabs-side-right");
    // Mended to the new fact (fix434): the row that was `Hide the tab list` is `Auto-hide the tab list`, so its title box is `settings-row-auto-hide-the-tab-list`.
    let (swipe, side, hide) = (boxes.at("settings-row-sidebar-swipe"), boxes.at("settings-row-tab-list-side"), boxes.at("settings-row-auto-hide-the-tab-list"));
    assert!(side.y > swipe.bottom() - 1.0, "the row is under Sidebar swipe: {swipe:?} {side:?}");
    assert!(side.y < hide.y && hide.y > side.bottom() - 1.0, "and before Auto-hide the tab list: {side:?} {hide:?}");
}

#[gpui_kit::test]
fn the_sentences_are_short_lines_in_the_words_of_the_page_and_name_the_edge_the_list_stands_at(cx: &mut TestAppContext) {
    use super::super::terminal_page::{sidebar_swipe_words, sidebar_swipe_words_for, tabs_hide_words, tabs_hide_words_on, tabs_side_words};
    let _ = cx;
    let (with_list, without) = (tabs_side_words(true), tabs_side_words(false));
    for sentence in [with_list, without] {
        assert!(sentence.chars().count() <= 72, "a sentence that does not wrap in the page: {sentence:?}");
        assert!(!sentence.ends_with('.'), "the page's sentences have no full stop: {sentence:?}");
    }
    assert!(without.contains("Horizontal") && without.contains("no list"), "the row says why it does nothing: {without:?}");
    assert_ne!(with_list, without);
    // The two rows that name an edge: at the left they are the sentences they are, at the right they say the right edge.
    // Mended to the new fact (fix434): the swipe's sentence names the FINGERS' way (swipe right at the left edge, so swipe LEFT at the right one), so the right edge's sentence
    // does say `left` and the old pin that it does not is turned into the pin that it says `swipe left` and not `left edge`; and both sentences are two now (what the row does and
    // how, then what does not), so they wrap in the page and the 72 characters of one line are no longer asked of them. No full stop at the end is.
    let always = crate::config::SidebarSwipe::Always;
    assert_eq!(sidebar_swipe_words_for(true, TabsSide::Left, always), sidebar_swipe_words(true));
    assert_eq!(tabs_hide_words_on(true, TabsSide::Left), tabs_hide_words(true));
    let (left, right) = (sidebar_swipe_words_for(true, TabsSide::Left, always), sidebar_swipe_words_for(true, TabsSide::Right, always));
    assert!(left.contains("left edge") && left.contains("swipe right") && !left.contains("right edge"), "{left:?}");
    assert!(right.contains("right edge") && right.contains("swipe left") && !right.contains("left edge"), "{right:?}");
    assert!(tabs_hide_words_on(true, TabsSide::Right).contains("right edge") && !tabs_hide_words_on(true, TabsSide::Right).contains("left"));
    for side in [TabsSide::Left, TabsSide::Right] {
        assert_eq!(sidebar_swipe_words_for(false, side, always), sidebar_swipe_words(false), "with the tabs along the top the sentence is the same at either side");
        assert_eq!(tabs_hide_words_on(false, side), tabs_hide_words(false));
        for sentence in [sidebar_swipe_words_for(true, side, always).as_str(), tabs_hide_words_on(true, side)] {
            assert!(!sentence.ends_with('.'), "{sentence:?}");
        }
    }
}

#[gpui_kit::test]
fn a_search_for_the_side_finds_the_row_on_the_appearance_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["tab list side", "sidebar right", "mirror", "flip", "traffic lights"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(
            hits.iter().any(|(page, found, _)| *page == Page::Appearance && *found == "Tab list side"),
            "searching for {query:?} finds the row on Appearance: {hits:?}"
        );
    }
}
