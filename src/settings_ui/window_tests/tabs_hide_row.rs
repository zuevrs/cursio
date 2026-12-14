//! The row `Tab list` on the Appearance page (`tabs_hide`, build124 t2; named `Hide the tab list` until fix434, `Auto-hide the tab list` until his A980b): three choices, `Always`, `On hover` and `Hidden` (MENDED, his A1046b,
//! rule 8: it was two, and the third word is pinned in `rex_shape_choices_rows.rs`), that are
//! drawn as a track and write the word of the key (`never`, `auto`, `hidden`) and nothing else, the sentence under the title, the line `describe` gives a script, the place of the row (in the group of the tabs, after
//! `Tab details`; it was after `Tab position`, which is the second row of the page since his A1163d) and a search that finds it by the words a person has. MENDED to the new fact (his A980b, the form answer `tab_rows` = C): this was the switch of the row `Auto-hide the tab list` (probe
//! `hide-tab-list`, a press turned it on and off); the one row `Tab list` took its place and the place of `Sidebar swipe` (`tab_list_row.rs` pins that the page has no row for the swipe), and each test below says
//! what it was before. MENDED again to the new fact (his A1039f): the same two choices hide the strip along the top or the bottom as they hide the list, so they are `Always` and `On hover` for both, and the line
//! for a script no longer says that there is no list to hide.

use super::cursor_rows::into_view;
use super::*;
use crate::config::TabsHide;

#[gpui_kit::test]
fn the_appearance_page_has_a_row_for_the_list_and_a_press_on_a_choice_writes_that_word(cx: &mut TestAppContext) {
    let config = Config::parse("tabs = \"vertical\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("tabs hide: never"), "the list is always shown until a choice or the file says otherwise: {line}");
    let boxes = drawn(cx, handle);
    // MENDED (his A980b): the choices are `tabs-hide-always-shown` and `tabs-hide-hidden-at-the-edge` (the scripts press these), the title box is `settings-row-tab-list`, and the switch `hide-tab-list` and the
    // title box `settings-row-auto-hide-the-tab-list` of the row that was are gone. MENDED again (his A1039f): the words are `Always` and `On hover`, so the choices are `tabs-hide-always` and `tabs-hide-on-hover`.
    // MENDED again to the new fact (his A1046b): a third choice, `tabs-hide-hidden`, stands beside them.
    for name in ["tabs-hide-always", "tabs-hide-on-hover", "tabs-hide-hidden", "settings-row-tab-list"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("hide") || name.contains("tab-list")).collect::<Vec<_>>());
    }
    for gone in ["hide-tab-list", "settings-row-auto-hide-the-tab-list", "settings-row-hide-the-tab-list"] {
        assert!(!boxes.has(gone), "{gone} belonged to the row that the one row `Tab list` replaced");
    }
    into_view(cx, handle, &view, "tabs-hide-on-hover");
    click(cx, handle, "tabs-hide-on-hover");
    assert_eq!(*picked.borrow(), [Pick::TabsHide(TabsHide::Auto)], "a press on `On hover` writes `auto`, and nothing else");
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let on = Config::parse("tabs = \"vertical\"\ntabs_hide = \"auto\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &on);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("tabs hide: auto\n"));
    into_view(cx, handle, &view, "tabs-hide-always");
    click(cx, handle, "tabs-hide-always");
    assert_eq!(*picked.borrow(), [Pick::TabsHide(TabsHide::Never)]);
}

/// MENDED to the new fact (his A1039f, rule 8): the line said `(the tabs are along the top: no list to hide)` for a strip; the strip hides now, by the same key, so the line is the word of the key alone.
#[gpui_kit::test]
fn the_line_for_a_script_is_the_word_of_the_key_with_the_tabs_along_the_top_too_because_the_strip_hides(cx: &mut TestAppContext) {
    let top = Config::parse("tabs = \"horizontal\"\ntabs_hide = \"auto\"\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &top);
    let line = said(cx, &view);
    assert!(line.contains("tabs hide: auto\n"), "{line}");
    assert!(!line.contains("no list to hide"), "the strip is something to hide: {line}");
}

/// The row stands last in the first card of the page, after `Tab status`, with the look, the place of the tabs and the size of the window, and moves no row that a script clicks: a row there pushed Density 36
/// points down, past the 543 that the scripts of the suite click without scrolling (`pages.rs` pins that), and Density is still where they click it.
/// MENDED to the new fact (the first card of the page holds seven rows, `FIRST_CARD_ROWS`): the row stood in the group of the tabs, after `Tab details`, which is behind `More` now.
#[gpui_kit::test]
fn the_row_stands_last_in_the_first_card_after_the_tab_status_and_moves_no_row_that_a_script_clicks(cx: &mut TestAppContext) {
    let config = Config::parse("tabs = \"vertical\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let first = drawn(cx, handle);
    let (body, density) = (first.at("settings-body"), first.at("compact-layout"));
    assert!(density.bottom() - body.y <= 543.0, "Compact layout is where `scale_gui.sh` clicks it, in a page of 543: {density:?} in {body:?}");
    let boxes = into_view(cx, handle, &view, "tabs-hide-on-hover");
    // MENDED (his A980b): `Sidebar swipe` is not a row of this page any more, so the row that stood after it, `Auto-hide the tab list`, is the one row `Tab list`.
    assert!(!boxes.has("settings-row-sidebar-swipe"), "the swipe is not a row of this page");
    // `Tab status` is a row whose choice has its line drawn under it, and the box that a script knows it by is the choice's.
    let (status, list) = (boxes.at("select-tab-status"), boxes.at("settings-row-tab-list"));
    assert!(list.y > status.bottom() - 1.0, "the row is under Tab status: {status:?} {list:?}");
    // MENDED to the new fact (his A1119): a row can be taller than a line, so "next to it" is no distance: it is that no row stands between the two.
    let between: Vec<&String> = boxes.0.keys().filter(|name| name.starts_with("settings-row-") && boxes.at(name).y > status.y + 1.0 && boxes.at(name).y < list.y - 1.0).collect();
    assert!(between.is_empty(), "and the next row of the first card, with nothing between: {status:?} {list:?} {between:?}");
    // The import is last on the page, behind the folds that are opened for it.
    let all = drawn_to(cx, handle, &view, "import-terminal");
    let (list, import) = (all.at("settings-row-tab-list"), all.at("import-terminal"));
    assert!(list.bottom() < import.y, "and before the import, which is last on the page: {list:?} {import:?}");
}

#[gpui_kit::test]
fn the_sentence_says_what_the_choice_does_and_changes_with_the_place(cx: &mut TestAppContext) {
    use super::super::terminal_page::on_hover_words;
    use crate::config::TabsPlace::{Bottom, Left, Right, Top};
    let _ = cx;
    let (left, right, top, bottom) = (on_hover_words(Left), on_hover_words(Right), on_hover_words(Top), on_hover_words(Bottom));
    // MENDED (his A980b): the row said `Hidden until the pointer touches the left edge, like the Dock. The bar then names only the tab in front` under a switch; it is one sentence now, under the two choices, that says
    // what `Hidden at the edge` does by the pointer and by the fingers (the swipe is on by itself there), at the edge the list stands at. A Mac and a PC read the same: there is no Dock in it.
    // MENDED again to the new fact (his A1013d, `pack_cards_text_walls_1119`): the sentence began with the words of the choice that stands beside it ("Hidden at the edge: the list stays out of the way") and was four lines;
    // it says only what the choice does, by the pointer and by the fingers, in two (`the_sentence_under_the_row_is_two_lines_at_most` measures that).
    // MENDED again to the new fact (his A1039f, rule 8): the two choices have the words `Always` and `On hover` now, short enough to sit beside the sentence in a window 480 points wide, where the old words put
    // them under it; the column left to the sentence is 202 points there, and `Slides out when the pointer touches the left edge or two fingers swipe right` was three lines in it (the kit's row of the walls of text,
    // his A1013d, read CHECK). It says the two ways in fewer words: the edge, and the swipe that comes from it (`tabs_side_row.rs` pins that the edge and the direction of the swipe agree).
    // DELETED (his A1179a, rule 8): the two lines that pinned the whole words of the list's two sentences (`Slides out at the left edge or on a swipe right` and its mirror): the sentence ends with what the pin
    // in the drawer does now, and the words are the page's, not a fact to pin. What stays pinned is the fact in them: the edge and the swipe agree (`tabs_side_row.rs`), the sentences are not alike and have no full stop.
    // MENDED to the new fact (his A1039f, rule 8): with the tabs along the top the sentence was `Does nothing while Tabs is Horizontal: there is no list`, the same at either side. The strip hides by this row too,
    // so each of its two places says what the pointer does there, and the strip has no swipe to say. DELETED (his A1144d, rule 8): the two lines that pinned the words `Comes back when the pointer touches the top edge`
    // and `Comes up when the pointer touches the bottom edge`: with the tabs along the top the whole bar hides and comes back, and the sentence says WHAT comes back; the words are the page's, not a fact to pin.
    for sentence in [left, right, top, bottom] {
        assert!(!sentence.ends_with('.'), "the page's sentences have no full stop: {sentence:?}");
    }
    for sentence in [top, bottom] {
        assert!(sentence.chars().count() <= 72, "a sentence that does not wrap in the page: {sentence:?}");
        assert!(!sentence.contains("Horizontal") && !sentence.contains("no list"), "the row has something to do for the strip: {sentence:?}");
    }
    assert_ne!(left, top);
    assert_ne!(left, right);
    assert_ne!(top, bottom);
}

/// His A1013d (`pack_cards_text_walls_1119`, reopening his A949e): the sentence under `Tab list` was four lines in the narrow column that its two choices leave it (the picture `91_tab_list_one_row`), and
/// began with the words of the choice that stands beside it. It is two lines at most there, and says what the choice does by the pointer and by the fingers. The test platform sets every character 0.6 of
/// its size wide (7.2 points at 12), about 1.4 times the app's face, so this column of 227 points holds about 31 characters where the app's holds about 43: the old sentence was SIX lines here (it was four in the
/// app), and two lines of the app are three here.
#[gpui_kit::test]
fn the_sentence_under_the_row_is_two_lines_at_most(cx: &mut TestAppContext) {
    let config = Config::parse("tabs = \"vertical\"\n").unwrap();
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &config);
    let words = drawn(cx, handle).at("settings-words-tab-list");
    assert!(words.h <= 3.0 * DETAIL_LINE + 1.0, "the sentence is {} lines of {DETAIL_LINE} points, three at most here (two in the app): {words:?}", (words.h / DETAIL_LINE).round());
}

#[gpui_kit::test]
fn a_search_for_the_hiding_finds_the_row_on_the_appearance_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    // The old names' words stay in the row's search words (fix434, his A980b), so `hide the tab list`, `auto-hide` and `hide` still find the row that is `Tab list` now, and so does the Dock that the old sentence said.
    for query in ["hide the tab list", "auto-hide the tab list", "autohide sidebar", "auto hide tabs", "left edge", "drawer", "hot edge", "hide", "dock", "tab list", "hidden at the edge", "always shown"] {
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
            hits.iter().any(|(page, found, _)| *page == Page::Appearance && *found == "Tab list"),
            "searching for {query:?} finds the row on Appearance: {hits:?}"
        );
        assert!(!hits.iter().any(|(_, found, _)| *found == "Auto-hide the tab list"), "no row is called Auto-hide the tab list any more: {hits:?}");
    }
}
