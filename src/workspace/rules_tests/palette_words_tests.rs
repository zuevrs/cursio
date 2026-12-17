//! The words that were said in the Threads, as the window of the one search draws them (find anything): a group of Threads under the rest,
//! each row a sentence with whose it is, the keys of such a row in the foot, and a prefix that the help lists and the chips under the
//! field do not show before anything is typed.

use crate::palette::{Entry, Go, Palette, Sources};
use crate::session_index::{Index, Record, Said, Who};
use crate::sessions::Product;
use crate::theme::{Appearance, Theme};
use crate::workspace::popover_kit::{drawn, window};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::path::PathBuf;
use std::sync::Arc;

fn thread(id: &str, at: u64, title: &str, said: &[(Who, &str)]) -> Arc<Record> {
    Arc::new(Record {
        product: Product::Codex,
        id: id.to_string(),
        cwd: "/work/api".to_string(),
        title: title.to_string(),
        at,
        // A hit is only shown while the file of its Thread is there.
        file: std::env::current_exe().unwrap_or_else(|_| PathBuf::from("/bin/sh")),
        len: 1,
        stamp: 1,
        messages: said.iter().map(|(who, text)| Said { who: *who, at: None, text: (*text).into() }).collect(),
    })
}

/// The one search with a tab and two Threads that say `lockfile`, with `query` typed.
fn open(cx: &mut TestAppContext, query: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Palette>) {
    window(cx, |window, cx| {
        let records = vec![
            thread("t1", 1_800_000_000, "Release chores", &[(Who::You, "please regenerate the lockfile"), (Who::Agent, "done")]),
            thread("t2", 1_799_999_000, "Cache work", &[(Who::Agent, "the lockfile changed because of the cache")]),
        ];
        let sources = Sources { words: Some(Arc::new(Index::build(records))), ..Sources::default() };
        let entries = vec![Entry::tab(0, "lockfile notes", Some("api"))];
        Palette::new(Go { entries, sources, recent: Vec::new(), query: query.to_string(), mono: "Menlo".into() }, Theme::new(Appearance::Dark), window, cx)
    })
}

#[gpui_kit::test]
fn a_word_that_was_said_has_its_group_of_threads_under_the_tab_that_is_named_by_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "lockfile");
    let names = drawn(cx, handle, "palette-");
    for wanted in ["palette-tab-0", "palette-words-0", "palette-words-1"] {
        assert!(names.iter().any(|name| name == wanted), "{wanted}: {names:?}");
    }
    let told = view.read_with(cx, |palette, cx| palette.describe(cx));
    let tabs = told.find("== Tabs").expect(&told);
    let threads = told.find("== In Threads").expect(&told);
    assert!(tabs < threads, "the Threads are the last group:\n{told}");
    assert!(told.contains("regenerate the lockfile"), "the sentence begins a few words before the word that was typed:\n{told}");
    // The quiet line is who said it (the person's own words only), how long ago, the project, and the name of the Thread, last.
    let yours = told.lines().find(|line| line.contains("\u{b7} api \u{b7} Release chores]")).unwrap_or_else(|| panic!("{told}"));
    assert!(yours.contains("[You \u{b7} "), "{told}");
    let agents = told.lines().find(|line| line.contains("\u{b7} api \u{b7} Cache work]")).unwrap_or_else(|| panic!("{told}"));
    assert!(!agents.contains("You"), "the agent's words carry no You:\n{told}");
}

#[gpui_kit::test]
fn the_foot_says_that_return_opens_the_thread_and_command_return_splits(cx: &mut TestAppContext) {
    // The row that is chosen is the first: with nothing named by it, the first Thread.
    let (_guard, handle, _view) = window(cx, |window, cx| {
        let records = vec![thread("t1", 1_800_000_000, "Release chores", &[(Who::You, "please regenerate the lockfile")])];
        let sources = Sources { words: Some(Arc::new(Index::build(records))), ..Sources::default() };
        Palette::new(Go { entries: Vec::new(), sources, recent: Vec::new(), query: "lockfile".to_string(), mono: "Menlo".into() }, Theme::new(Appearance::Dark), window, cx)
    });
    let names = drawn(cx, handle, "palette-");
    for wanted in ["palette-foot-open-the-thread", "palette-foot-split", "palette-foot-copy"] {
        assert!(names.iter().any(|name| name == wanted), "{wanted}: {names:?}");
    }
}

#[gpui_kit::test]
fn the_prefix_of_the_words_is_in_the_help_and_has_no_chip_before_anything_is_typed(cx: &mut TestAppContext) {
    {
        let (_guard, handle, _view) = open(cx, "");
        let names = drawn(cx, handle, "palette-");
        assert!(names.iter().any(|name| name == "palette-prefix-files"), "the other chips stay: {names:?}");
        assert!(!names.iter().any(|name| name == "palette-prefix-words"), "nothing of the words is shown before a person types: {names:?}");
        assert!(!names.iter().any(|name| name.starts_with("palette-words-")), "{names:?}");
    }
    let (_guard, handle, view) = open(cx, "?");
    let names = drawn(cx, handle, "palette-");
    assert!(names.iter().any(|name| name == "palette-prefix-words"), "the help lists it: {names:?}");
    let told = view.read_with(cx, |palette, cx| palette.describe(cx));
    assert!(told.contains("Words in Threads"), "{told}");
}

#[gpui_kit::test]
fn the_prefix_alone_names_the_search_and_a_word_after_it_lists_only_threads(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "\"lockfile");
    let names = drawn(cx, handle, "palette-");
    assert!(names.iter().any(|name| name == "palette-words-0"), "{names:?}");
    assert!(!names.iter().any(|name| name == "palette-tab-0"), "the tabs are not looked in: {names:?}");
    let told = view.read_with(cx, |palette, cx| palette.describe(cx));
    assert!(told.contains("narrowed: Words in Threads"), "{told}");
    assert!(!told.contains("== "), "a narrowed list is flat:\n{told}");
}
