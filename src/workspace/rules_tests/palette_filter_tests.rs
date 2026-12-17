//! The chips under the field while the one search looks through the words of the Threads (project, agent, author, period, archive), as the window draws and hears them: each is a control that a script
//! finds by its name and a press turns, the keys turn them too (Option or Alt and the number of the chip, with Shift the other way round, and 0 for all of them off), `Reset` brings back what they left
//! out, and under the list stand the messages that are next to the one that is lit. Which Threads each chip leaves is `palette::words_filter_tests`; these are the doors into it.

use crate::palette::{Go, Palette, Sources};
use crate::session_index::{Index, Record, Said, Scope, Who};
use crate::sessions::Product;
use crate::theme::{Appearance, Theme};
use crate::workspace::popover_kit::{click, drawn, window};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext, px, size};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;

const NOW: u64 = 1_800_000_000;

/// A message said `ago` seconds before `NOW`, or one whose line has no time.
fn said(who: Who, ago: Option<u64>, text: &str) -> Said {
    Said { who, at: ago.and_then(|ago| NonZeroU32::new((NOW - ago) as u32)), text: text.into() }
}

fn thread(product: Product, id: &str, cwd: &str, title: &str, ago: u64, messages: Vec<Said>) -> Arc<Record> {
    Arc::new(Record {
        product,
        id: id.to_string(),
        cwd: cwd.to_string(),
        title: title.to_string(),
        at: NOW - ago,
        // A hit is only shown while the file of its Thread is there.
        file: std::env::current_exe().unwrap_or_else(|_| PathBuf::from("/bin/sh")),
        len: 1,
        stamp: 1,
        messages,
    })
}

/// The titles of the Threads, in the order that the tests look for them in what the palette says of itself.
const TITLES: [&str; 3] = ["Cache chores", "Slow site", "Warm up"];

/// Three Threads that say `cache`: `Cache chores` of Claude in `/work/api` (four messages, an hour old), `Slow site` of Codex in `/work/web` (ten days old), and `Warm up` of Codex in `/work/api` (five
/// days old) whose one message has no time of its own.
fn records() -> Vec<Arc<Record>> {
    vec![
        thread(
            Product::Claude,
            "a1",
            "/work/api",
            TITLES[0],
            3_500,
            vec![
                said(Who::You, Some(3_700), "hello there"),
                said(Who::Agent, Some(3_650), "hi"),
                said(Who::You, Some(3_600), "please clear the cache"),
                said(Who::Agent, Some(3_500), "the cache is cleared"),
            ],
        ),
        thread(
            Product::Codex,
            "c1",
            "/work/web",
            TITLES[1],
            864_000,
            vec![said(Who::You, Some(864_100), "the cache keeps growing"), said(Who::Agent, Some(864_000), "I will look at the cache")],
        ),
        thread(Product::Codex, "c2", "/work/api", TITLES[2], 432_000, vec![said(Who::Agent, None, "cache warmed")]),
    ]
}

fn scope() -> Arc<Scope> {
    Arc::new(Scope {
        projects: vec![(PathBuf::from("/work/api"), vec![PathBuf::from("/work/api")]), (PathBuf::from("/work/web"), vec![PathBuf::from("/work/web")])],
        now: NOW,
        ..Scope::default()
    })
}

/// The one search with `query` typed, over the three Threads, in a window that has room for the strip.
fn open(cx: &mut TestAppContext, query: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Palette>) {
    let query = query.to_string();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let sources = Sources { words: Some(Arc::new(Index::build(records()))), scope: Some(scope()), ..Sources::default() };
        Palette::new(Go { entries: Vec::new(), sources, recent: Vec::new(), query, mono: "Menlo".into() }, Theme::new(Appearance::Dark), window, cx)
    });
    cx.simulate_window_resize(handle, size(px(1000.0), px(900.0)));
    cx.run_until_parked();
    (guard, handle, view)
}

fn told(cx: &mut TestAppContext, view: &Entity<Palette>) -> String {
    view.read_with(cx, |palette, cx| palette.describe(cx))
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    let keystroke = crate::testkit::keys::parse(keys).expect("a key");
    handle.update(cx, move |_, window, cx| window.dispatch_keystroke(keystroke, cx)).expect("the window is open");
    cx.run_until_parked();
}

/// Which of the three Threads the list has a row of.
fn listed(told: &str) -> Vec<&'static str> {
    TITLES.into_iter().filter(|title| told.contains(&format!("\u{b7} {title}]"))).collect()
}

/// The chips that are on, as the palette tells a script (`filters: ...`).
fn filters(told: &str) -> &str {
    told.lines().find_map(|line| line.trim().strip_prefix("filters: ")).unwrap_or_else(|| panic!("the list says no filters:\n{told}"))
}

#[gpui_kit::test]
fn the_chips_stand_under_the_field_for_the_words_of_the_threads_and_for_nothing_else(cx: &mut TestAppContext) {
    {
        let (_guard, handle, view) = open(cx, "\"cache");
        let names = drawn(cx, handle, "palette-");
        for chip in ["project", "agent", "author", "period", "archive"] {
            assert!(names.iter().any(|name| name == &format!("palette-filter-{chip}")), "{chip}: {names:?}");
        }
        assert!(!names.iter().any(|name| name == "palette-filter-reset"), "nothing is on, so there is nothing to reset: {names:?}");
        assert_eq!(filters(&told(cx, &view)), "none");
        assert_eq!(listed(&told(cx, &view)), TITLES, "every Thread that says the word");
    }
    // Where the words are only a part of a longer list the chips are not shown: the search is the search of everything.
    let (_guard, handle, view) = open(cx, "cache");
    let names = drawn(cx, handle, "palette-");
    assert!(!names.iter().any(|name| name.starts_with("palette-filter-")), "{names:?}");
    assert!(!told(cx, &view).contains("filters:"));
}

#[gpui_kit::test]
fn a_press_on_a_chip_narrows_the_list_and_reset_brings_back_what_it_left_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "\"cache");
    // The agent with the most Threads that say the words comes first: Codex has two.
    click(cx, handle, "palette-", "palette-filter-agent");
    let one = told(cx, &view);
    assert_eq!(filters(&one), "agent=codex");
    assert_eq!(listed(&one), [TITLES[1], TITLES[2]]);
    assert!(drawn(cx, handle, "palette-").iter().any(|name| name == "palette-filter-reset"), "a chip is on: `Reset` is there");
    // The next press is the other agent, and the next is off.
    click(cx, handle, "palette-", "palette-filter-agent");
    let other = told(cx, &view);
    assert_eq!((filters(&other), listed(&other)), ("agent=claude", vec![TITLES[0]]));
    // With the agent on, only the projects of its Threads are offered: Claude has none in `/work/web`.
    click(cx, handle, "palette-", "palette-filter-project");
    assert_eq!(filters(&told(cx, &view)), "project=/work/api agent=claude");
    click(cx, handle, "palette-", "palette-filter-project");
    assert_eq!(filters(&told(cx, &view)), "agent=claude", "the next value is off, not a project that would leave nothing");
    // Reset brings back every Thread, whatever was on.
    click(cx, handle, "palette-", "palette-filter-author");
    click(cx, handle, "palette-", "palette-filter-reset");
    let all = told(cx, &view);
    assert_eq!((filters(&all), listed(&all)), ("none", TITLES.to_vec()));
    assert!(!drawn(cx, handle, "palette-").iter().any(|name| name == "palette-filter-reset"));
    // The words that were typed are still typed.
    assert!(all.contains("query \"\\\"cache\""), "{all}");
}

#[gpui_kit::test]
fn the_keys_turn_the_chips_and_shift_turns_them_back_and_zero_turns_them_all_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "\"cache");
    // Option or Alt and the number of the chip: 3 is the author.
    press(cx, handle, "alt-3");
    let you = told(cx, &view);
    assert_eq!((filters(&you), listed(&you)), ("author=you", vec![TITLES[0], TITLES[1]]), "the Thread that only the agent spoke in is not one of the person's");
    press(cx, handle, "alt-3");
    assert_eq!(filters(&told(cx, &view)), "author=agent");
    press(cx, handle, "alt-3");
    assert_eq!(filters(&told(cx, &view)), "none");
    // With Shift it goes the other way round: from off to the last value.
    press(cx, handle, "alt-shift-3");
    assert_eq!(filters(&told(cx, &view)), "author=agent");
    // 4 is the period: a day, then a week. A message that has no time of its own is judged by the time of its Thread.
    press(cx, handle, "alt-4");
    let day = told(cx, &view);
    assert_eq!((filters(&day), listed(&day)), ("author=agent period=day", vec![TITLES[0]]));
    press(cx, handle, "alt-4");
    let week = told(cx, &view);
    assert_eq!((filters(&week), listed(&week)), ("author=agent period=week", vec![TITLES[0], TITLES[2]]));
    // 0 turns all of them off.
    press(cx, handle, "alt-0");
    let none = told(cx, &view);
    assert_eq!((filters(&none), listed(&none)), ("none", TITLES.to_vec()));
    // A number that no chip has is no key of the chips.
    press(cx, handle, "alt-9");
    assert_eq!(filters(&told(cx, &view)), "none");
}

#[gpui_kit::test]
fn when_the_chips_leave_no_row_the_list_says_that_they_are_why_to_a_script_as_it_does_to_a_person(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "\"growing");
    assert!(!told(cx, &view).contains("nothing:"), "a row is there: nothing is said of the lack of one");
    // Only the person said it: the agent's chip leaves no Thread.
    press(cx, handle, "alt-3");
    press(cx, handle, "alt-3");
    let none = told(cx, &view);
    assert_eq!(filters(&none), "author=agent");
    assert_eq!((none.matches("nothing: ").count(), none.matches("hint: ").count()), (1, 1), "said once, with what to do about it: {none}");
    press(cx, handle, "alt-0");
    assert!(!told(cx, &view).contains("nothing:"), "the chips are off and the Thread is back");
}

#[gpui_kit::test]
fn the_keys_of_the_chips_are_the_fields_where_the_list_is_not_of_the_words_of_the_threads(cx: &mut TestAppContext) {
    // Not narrowed to the words: there is no chip, and the key is not one.
    let (_guard, handle, view) = open(cx, "cache");
    press(cx, handle, "alt-3");
    assert!(!told(cx, &view).contains("filters:"), "no chip was turned where there is none");
}

#[gpui_kit::test]
fn what_stands_next_to_the_lit_message_is_under_the_list_and_follows_the_filters(cx: &mut TestAppContext) {
    // The Thread of four messages: two before the message that was found, the message, and one after it.
    let (_guard, handle, view) = open(cx, "\"cache");
    press(cx, handle, "alt-2");
    press(cx, handle, "alt-2");
    let long = told(cx, &view);
    assert_eq!(filters(&long), "agent=claude");
    assert!(long.contains("preview: 2 before, 1 after"), "{long}");
    let names = drawn(cx, handle, "palette-near");
    assert_eq!(names, ["palette-near-0", "palette-near-1", "palette-near-2", "palette-near-3"], "four lines: two before, the message, one after");
    // The Thread of two messages, with the first of them found: no line before it.
    press(cx, handle, "alt-0");
    press(cx, handle, "alt-1");
    press(cx, handle, "alt-1");
    assert_eq!(filters(&told(cx, &view)), "project=/work/web");
    let short = told(cx, &view);
    assert!(short.contains("preview: 0 before, 1 after"), "{short}");
    assert_eq!(drawn(cx, handle, "palette-near"), ["palette-near-0", "palette-near-1"]);
    // The Thread of one message has nothing next to it, and no strip is drawn.
    press(cx, handle, "alt-0");
    press(cx, handle, "alt-2");
    press(cx, handle, "alt-1");
    let one = told(cx, &view);
    assert_eq!(filters(&one), "project=/work/api agent=codex");
    assert!(one.contains("preview: none"), "{one}");
    assert!(drawn(cx, handle, "palette-near").is_empty());
}
