//! The switch `Search the words of Threads` on the Agents page, on the tab Thread in its group Sessions (find anything): one row, with the words
//! that say that only the person can read the index, that it never leaves this Mac and what off does (not where it lies: his A1013d), and a switch that is on
//! until the file says `search_threads_mb = 0` and writes that key (`Pick::SearchThreads`). That the search finds the row is the lock-step
//! test of `searchable_of`; what off does to the index is in `workspace/goto_words_tests.rs`.

use super::*;
use catalogue_page::more;

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again (as a script would).
fn page_down_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
    let first = drawn(cx, handle);
    let (body, at) = (first.at("settings-body"), first.at(name));
    let gone = cx.update(|cx| -f32::from(view.read(cx).scroll.offset().y));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(at.y - body.y + gone - 150.0).max(0.0))));
            cx.notify();
        });
    })
    .expect("the window is open");
    drawn(cx, handle)
}

#[gpui_kit::test]
fn the_tab_thread_has_one_row_for_the_search_of_threads_with_its_privacy_in_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.agent_page_show(crate::settings_ui::agent_card::Tab::Thread, None, window, cx);
            let items = view.items(Page::Agents, window, cx);
            let rows: Vec<&Row> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            let at: Vec<usize> = titles.iter().enumerate().filter(|(_, title)| **title == "Search Threads").map(|(at, _)| at).collect();
            assert_eq!(at.len(), 1, "one row, titled as the owner's task says: {titles:?}");
            // Mended to the NEW fact (the tabs): no fold holds the row, it stands in view on the tab Thread. DELETED (rule 8, a pin of look): where the row stood among its neighbours.
            let said = rows[at[0]].detail.as_ref().map(|(words, _)| words.to_string()).unwrap_or_default();
            // MENDED to the new fact (his A1013d, `pack_cards_text_walls_1119`): the first sentence said again what the title says and the place of the file (Cursio's data folder, which is the place of every file of Cursio's)
            // is no fact to choose by; who can read the index, that it stays on this Mac and what off does are what the row is for, and they stay.
            for part in ["a file only you can read", "never leaves this Mac", "Off deletes it"] {
                assert!(said.contains(part), "the row says {part:?}: {said}");
            }
            assert_eq!(said, more::SEARCH_THREADS_ABOUT, "the row and the search say it in the same words");
            assert_eq!(rows[at[0]].detail.as_ref().map(|(_, colour)| *colour), Some(view.theme.text_dim), "in the colour of every hint");
        })
    })
    .unwrap();
}

#[test]
fn what_the_row_says_is_in_sentence_case_with_the_names_that_keep_a_capital() {
    for text in [more::SEARCH_THREADS, more::SEARCH_THREADS_ABOUT] {
        let mut begins = true;
        for word in text.split_whitespace() {
            let bare = word.trim_matches(|c: char| !c.is_alphanumeric()).trim_end_matches("'s");
            let Some(first) = bare.chars().next() else { continue };
            let capital = first.is_uppercase();
            assert!(!begins || capital, "{word:?} begins a sentence and has no capital: {text}");
            assert!(begins || !capital || ["Cursio", "Threads", "Mac"].contains(&bare), "{word:?} has a capital in the middle of a sentence: {text}");
            begins = word.ends_with('.');
        }
        assert!(!text.contains("thread") && !text.contains("chat"), "the words of the window: {text}");
    }
}

#[test]
fn the_index_never_leaves_this_mac_on_a_mac_and_never_leaves_this_computer_on_windows_and_nothing_else_is_said_another_way() {
    // (`build208_win_words_and_dead_rows`, w6)
    assert_eq!(more::search_threads_about_as(false), more::SEARCH_THREADS_ABOUT, "a Mac says it as it was written");
    let windows = more::search_threads_about_as(true);
    assert!(windows.contains("never leaves this computer") && !windows.contains("Mac"), "{windows}");
    assert_eq!(windows.replace("this computer", "this Mac"), more::SEARCH_THREADS_ABOUT);
}

#[gpui_kit::test]
fn the_switch_is_on_until_the_file_says_zero_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    let body = drawn(cx, handle).at("settings-body");
    let boxes = page_down_to(cx, handle, &view, "search-threads");
    let switch = boxes.at("search-threads");
    assert!(switch.y >= body.y && switch.bottom() <= body.bottom(), "the switch is in the page's window once the page is taken down to it: {body:?} {switch:?}");
    assert!(boxes.has("settings-row-search-threads"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // The file says nothing: it is on, so a press turns it off.
    click(cx, handle, "search-threads");
    assert_eq!(*picked.borrow(), [Pick::SearchThreads(false)]);
    // The file says 0: it is off, so a press turns it on.
    let off = Config { search_threads_mb: Some(0), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    page_down_to(cx, handle, &view, "search-threads");
    click(cx, handle, "search-threads");
    assert_eq!(*picked.borrow(), [Pick::SearchThreads(false), Pick::SearchThreads(true)]);
    // The file gives a size of its own: that is on too, and a press turns it off.
    let big = Config { search_threads_mb: Some(200), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&big, ThemeChoice::Auto, cx))).unwrap();
    page_down_to(cx, handle, &view, "search-threads");
    click(cx, handle, "search-threads");
    assert_eq!(picked.borrow().last(), Some(&Pick::SearchThreads(false)));
}

// Mended to the NEW fact (the tabs): the row is in view on the tab Thread, so a search that is off is no reason to open a fold, as it was when the row was behind More.
#[test]
fn a_search_that_is_off_opens_no_fold_because_the_row_is_in_view_on_its_tab() {
    assert!(!more::more_is_set(&Config::default()));
    assert!(!more::more_is_set(&Config { search_threads_mb: Some(200), ..Config::default() }), "a size of its own leaves the switch as it was");
    assert!(!more::more_is_set(&Config { search_threads_mb: Some(0), ..Config::default() }), "a switch that was turned off is in view on its tab, behind no line");
}
