//! The switch `Search the words of Threads` on the Agents page, behind More (find anything): one row after the checkpoints', with the words
//! that say that only the person can read the index, that it never leaves this Mac and what off does (not where it lies: his A1013d), and a switch that is on
//! until the file says `search_threads_mb = 0` and writes that key (`Pick::SearchThreads`). That the search finds the row is the lock-step
//! test of `searchable_of`; what off does to the index is in `workspace/goto_words_tests.rs`.

use super::*;
use catalogue_page::more;

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again (see `new_page_switch.rs`).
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
fn the_more_of_the_agents_page_has_one_row_for_the_search_of_threads_after_the_checkpoints_with_its_privacy_in_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let Some(Item::Advanced(fold)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == ADVANCED_AGENTS)) else {
                panic!("the page has More");
            };
            let rows: Vec<&Row> = fold.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            let at: Vec<usize> = titles.iter().enumerate().filter(|(_, title)| **title == "Search the words of Threads").map(|(at, _)| at).collect();
            assert_eq!(at.len(), 1, "one row, titled as the owner's task says: {titles:?}");
            let limits = titles.iter().position(|title| *title == "Checkpoint limits").expect("the checkpoints' rows are there");
            assert_eq!(at[0], limits + 1, "it comes right after the checkpoints, the other store that is kept on the disk: {titles:?}");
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

/// His A1013d (`pack_cards_text_walls_1119`): the words under the row were FOUR lines in this platform's column of 492 points (every character is 0.6 of its size wide here, 7.2 points at 12, about 1.4 times
/// the app's face: about three in the app), and the first sentence said again what the title says (the search of what agents said, by its words). They are two lines at most here and keep what a person
/// chooses by: who can read the index, that it stays on this Mac and what off does to it.
#[gpui_kit::test]
fn the_words_under_the_row_are_two_lines_at_most(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    super::agents_calm::open_more(cx, handle, &view);
    let boxes = page_down_to(cx, handle, &view, "search-threads");
    let words = boxes.at("settings-words-search-threads");
    assert!(words.h <= 2.0 * DETAIL_LINE + 1.0, "the words are {} lines of {DETAIL_LINE} points, not two at most: {words:?}", (words.h / DETAIL_LINE).round());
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
    super::agents_calm::open_more(cx, handle, &view);
    let body = drawn(cx, handle).at("settings-body");
    let boxes = page_down_to(cx, handle, &view, "search-threads");
    let switch = boxes.at("search-threads");
    assert!(switch.y >= body.y && switch.bottom() <= body.bottom(), "the switch is in the page's window once the page is taken down to it: {body:?} {switch:?}");
    assert!(boxes.has("settings-row-search-the-words-of-threads"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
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

#[test]
fn more_is_open_with_the_page_only_when_the_search_is_off() {
    assert!(!more::more_is_set(&Config::default()));
    assert!(!more::more_is_set(&Config { search_threads_mb: Some(200), ..Config::default() }), "a size of its own leaves the switch as it was");
    assert!(more::more_is_set(&Config { search_threads_mb: Some(0), ..Config::default() }), "a switch that was turned off is not behind a line that has to be found");
}
