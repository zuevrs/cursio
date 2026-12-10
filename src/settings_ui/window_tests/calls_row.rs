//! The choice `What a Thread shows` of the Agents page, in the fold `More` (his A1163d: it stands for the three rows `Show thinking`, `Calls in a Thread` and `Hide calls`, which said one thing three
//! times; the choice of how the calls are set is `build120_thread_calm`, t5, and b3269, the choice of which are left out b2782): seven words that are a select, from `Answers only` to `Detailed`,
//! a press on a word of the list that picks it (`Pick::ThreadCalls`, which writes `thread_calls` and takes `show_thoughts` and `hide_calls` out of the file), its own Reset, the fold that opens when the
//! file is not as it starts, and the words under the title. That the search finds it is the lock-step test of `searchable_of`; what the choice does to a Thread is in
//! `chat_ui/window_tests/calls_grouped.rs`, `calls_hidden.rs` and `thoughts_off.rs`. Nothing is started and nothing is written.

use super::cursor_rows::into_view;
use super::keyboard_page::touch;
use super::*;
use crate::config::ThreadCalls;
use crate::config_edit::apply;

#[gpui_kit::test]
fn the_choice_is_one_row_of_more_where_the_three_stood_and_says_what_its_words_do(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == ADVANCED_AGENTS)) else {
                panic!("the page has More");
            };
            let rows: Vec<&Row> = more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            assert_eq!(titles.iter().filter(|title| **title == "What a Thread shows").count(), 1, "one row: {titles:?}");
            for gone in ["Show thinking", "Calls in a Thread", "Hide calls"] {
                assert!(!titles.contains(&gone), "{gone} is a word of the one choice, no row of its own: {titles:?}");
            }
            let words = rows.iter().find(|row| row.title == "What a Thread shows").and_then(|row| row.detail.as_ref()).map(|(words, _)| words.to_string()).unwrap_or_default();
            // Mended to the new fact (his A1163d, rule 8): the line under the title says what the word that stands does and not a line about all seven; a file that says nothing stands at the word that
            // `Config::thread_shows` gives it (`Every` in a window of a test, as in one that a script drives; `Grouped` in a person's own).
            assert_eq!(words, crate::settings_ui::catalogue_page::more::thread_shows_says(Config::default().thread_shows()), "under the title, what the word that stands does");
            // The search is given the row in the same place, behind the fold, and the titles of the three rows that are gone are not its own.
            let planned = view.searchable_of(Page::Agents);
            let at = planned.iter().position(|(title, ..)| *title == "What a Thread shows").expect("the search has the row");
            assert_eq!(planned[at].3, Some(ADVANCED_AGENTS), "behind More");
            for gone in ["Show thinking", "Calls in a Thread", "Hide calls"] {
                assert!(planned.iter().all(|(title, ..)| *title != gone), "the search has no row {gone}");
            }
        })
    })
    .unwrap();
}

// Mended to the new fact (his A1163d): the four ways and the three ways of what has a row are one list of seven words, from the least shown to the most; a word is taken from its list.
#[gpui_kit::test]
fn a_word_taken_from_the_list_of_the_seven_is_picked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "select-settings-thread-calls");
    assert!(boxes.has("settings-row-what-a-thread-shows"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("settings-thread-calls-grouped"), "the words are in a list that is shut, and not a track: {:?}", boxes.0.keys().filter(|name| name.contains("thread-calls")).collect::<Vec<_>>());
    let words = [
        ("settings-thread-calls-answers-only", ThreadCalls::Answers),
        ("settings-thread-calls-quiet", ThreadCalls::Quiet),
        ("settings-thread-calls-no-thinking", ThreadCalls::NoThinking),
        ("settings-thread-calls-grouped", ThreadCalls::Grouped),
        ("settings-thread-calls-every-call", ThreadCalls::Every),
        ("settings-thread-calls-diff-focus", ThreadCalls::DiffFocus),
        ("settings-thread-calls-detailed", ThreadCalls::Detailed),
    ];
    for (row, pick) in words {
        touch(cx, handle, &view, "select-settings-thread-calls");
        assert!(drawn(cx, handle).has(row), "{row} is a row of the list that is open");
        click(cx, handle, row);
        assert_eq!(picked.borrow().last(), Some(&Pick::ThreadCalls(pick)), "{row}");
    }
    assert_eq!(picked.borrow().len(), words.len(), "one pick for each word taken");
}

#[gpui_kit::test]
fn the_reset_of_the_row_takes_the_three_keys_out(cx: &mut TestAppContext) {
    // The three keys at once, as a file that was written by the three older rows has them: the choice is not as it starts, and its Reset is there.
    let file = "thread_calls = \"answers\"\nshow_thoughts = false\nhide_calls = \"all\"\nretry_failed_turns = false\n";
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::parse(file).unwrap());
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "settings-thread-calls-reset");
    click(cx, handle, "settings-thread-calls-reset");
    assert_eq!(*picked.borrow(), [Pick::ResetRow(vec![("", "thread_calls"), ("", "show_thoughts"), ("", "hide_calls")])], "the row's three keys and nothing else");
    let after = apply(file, &picked.borrow()[0].changes()).expect("the file is a config");
    assert!(!after.contains("thread_calls") && !after.contains("show_thoughts") && !after.contains("hide_calls") && after.contains("retry_failed_turns = false"), "{after}");
}

#[gpui_kit::test]
fn a_file_that_says_nothing_or_what_is_so_has_no_reset_on_the_row(cx: &mut TestAppContext) {
    for file in ["", "show_thoughts = true\nhide_calls = \"none\"\n"] {
        // (One window at a time: the guard of this one is let go before the next is opened.)
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::parse(file).unwrap());
        super::agents_calm::open_more(cx, handle, &view);
        assert!(!drawn(cx, handle).has("settings-thread-calls-reset"), "{file:?}: the choice is as it starts");
    }
}

#[test]
fn the_more_of_the_agents_page_opens_for_a_file_that_moves_the_choice_and_stays_shut_for_one_that_says_what_is_so() {
    let opens = |file: &str| advanced_set(Page::Agents, &Config::parse(file).expect("a file"), false) == [ADVANCED_AGENTS];
    // The older keys are still read, so a file that has only one of them moves the choice as it did.
    for word in ["worked", "all", "answers"] {
        assert!(opens(&format!("hide_calls = \"{word}\"")), "hide_calls {word} is not as it starts");
    }
    assert!(opens("show_thoughts = false"), "the thoughts that are off are not as it starts");
    // The three words of the one key that say what has a row.
    for word in ["quiet", "no-thinking", "answers"] {
        assert!(opens(&format!("thread_calls = \"{word}\"")), "thread_calls {word} is not as it starts");
    }
    assert!(!opens("hide_calls = \"none\""), "a file that says what is so moves nothing");
    assert!(!opens("show_thoughts = true"), "a file that says what is so moves nothing");
}

#[gpui_kit::test]
fn a_search_for_the_words_of_the_older_rows_finds_the_one_choice_first(cx: &mut TestAppContext) {
    // A script and a person press the first hit of what they typed: the words of the three older titles must bring the one choice up first, as they brought up the row they named.
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let mut wrong = Vec::new();
    for typed in ["show thinking", "calls in a thread", "hide calls", "grouped"] {
        let rows = super::agent_list::found(cx, handle, &view, typed);
        if rows.first().map(String::as_str) != Some("agents/What a Thread shows") {
            wrong.push(format!("{typed:?}: {rows:?}"));
        }
    }
    assert!(wrong.is_empty(), "each of these finds the one choice first:\n{}", wrong.join("\n"));
}
