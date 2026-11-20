//! The files marked as viewed (`viewed.rs`) against what a hostile place can do to them: a path with spaces and letters that are not
//! ASCII, fifty thousand files, a layout that was cut, a layout from a newer build, names that are too long, and a tick that has to
//! go through the layout and come back as it was. None of it may panic, and none of it may cost a person the rest of the layout.

use super::viewed::*;
use crate::config::VIEWED_MOST_NAME as MOST_PATH;
use crate::config::{State, ViewedTick};

fn print(n: u64) -> Print {
    0x2000 + n
}

#[test]
fn a_path_with_spaces_and_letters_that_are_not_ascii_is_ticked_written_and_read_back() {
    let names = [
        "my docs/résumé final (2).md",
        "日本語/ファイル.rs",
        "emoji \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}/flag \u{1f1ef}\u{1f1f5}.txt",
        "quote\"and\\slash.rs",
        " leading and trailing ",
        "a\u{301}\u{301}\u{301}.rs",
        "ünï/cödé/ß.rs",
        "dot.\u{202e}gnp.rs",
    ];
    let folder = "/Users/me/My Projects/приложение";
    let mut viewed = Viewed::default();
    for (n, name) in names.iter().enumerate() {
        assert!(viewed.mark(folder, name, print(n as u64)), "{name:?}");
    }
    // Through the layout as a file writes it, and back.
    let state = State { viewed: viewed.saved(), sessions_folded: true, ..State::default() };
    let text = serde_json::to_string_pretty(&state).unwrap();
    let back: State = serde_json::from_str(&text).unwrap();
    assert!(back.sessions_folded);
    let again = Viewed::from_saved(&back.viewed);
    assert_eq!(again, viewed);
    for (n, name) in names.iter().enumerate() {
        assert!(again.is_viewed(folder, name, print(n as u64)), "{name:?}");
        assert!(!again.is_viewed(folder, name, print(n as u64 + 100)), "{name:?}: another change");
    }
    // The path is kept as written: a name that differs by a space, a case or a combining mark is another file.
    assert!(!again.is_viewed(folder, "my docs/résumé final (2).md ", print(0)));
    assert!(!again.is_viewed(folder, "My docs/résumé final (2).md", print(0)));
    assert!(!again.is_viewed(folder, "a\u{301}\u{301}.rs", print(5)));
}

#[test]
fn fifty_thousand_files_are_marked_and_cut_to_the_newest_two_thousand_without_a_pause() {
    let names: Vec<String> = (0..50_000).map(|n| format!("src/module_{n:05}/file with spaces {n}.rs")).collect();
    let mut viewed = Viewed::default();
    let started = std::time::Instant::now();
    let kept = viewed.mark_all("/p", names.iter().map(|name| (name.as_str(), print(1))));
    assert_eq!(kept, MOST_TICKS);
    assert_eq!(viewed.len(), MOST_TICKS);
    assert!(viewed.is_viewed("/p", &names[49_999], print(1)) && viewed.is_viewed("/p", &names[48_000], print(1)));
    assert!(!viewed.is_viewed("/p", &names[47_999], print(1)) && !viewed.is_viewed("/p", &names[0], print(1)), "the oldest go first");
    // One pass over the list, whatever its length: fifty thousand lines is not a pause that a person sees (a generous bound; the crate is
    // built without optimisation in a test, and the machine may be busy).
    assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(20)), "{:?}", started.elapsed());
    // And the walk over fifty thousand rows, which is what a list that long is.
    let count = names.iter().filter(|name| viewed.is_viewed("/p", name, print(1))).count();
    assert_eq!(count, MOST_TICKS);
    let next = |from: Option<usize>| next_where(names.len(), from, |at| !viewed.is_viewed("/p", &names[at], print(1)));
    assert_eq!(next(Some(0)), Some(1));
    assert_eq!(next(None), Some(0));
    assert_eq!(next(Some(49_999)), Some(0));
    assert_eq!(next(Some(48_000)), Some(0), "the files that were kept are viewed: the walk comes round to the first of the list, which is not");
}

#[test]
fn fifty_thousand_ticks_of_a_layout_are_read_to_the_most_and_the_oldest_go() {
    let saved: Vec<ViewedTick> =
        (0..50_000).map(|n| ViewedTick { folder: "/p".into(), path: format!("f{n}"), print: print_text(print(1)) }).collect();
    let viewed = Viewed::from_saved(&saved);
    assert_eq!(viewed.len(), MOST_TICKS);
    assert!(viewed.is_viewed("/p", "f49999", print(1)) && !viewed.is_viewed("/p", "f47999", print(1)));
    // The same file said fifty thousand times is one tick.
    let one: Vec<ViewedTick> = (0..50_000).map(|_| ViewedTick { folder: "/p".into(), path: "a.rs".into(), print: print_text(print(1)) }).collect();
    assert_eq!(Viewed::from_saved(&one).len(), 1);
    // Fifty thousand changes of one file that was read after each edit keep the last few, which is all that a file can have.
    let edits: Vec<ViewedTick> = (0..50_000).map(|n| ViewedTick { folder: "/p".into(), path: "a.rs".into(), print: print_text(print(n)) }).collect();
    let viewed = Viewed::from_saved(&edits);
    assert_eq!(viewed.len(), MOST_PER_FILE);
    assert!(viewed.is_viewed("/p", "a.rs", print(49_999)) && !viewed.is_viewed("/p", "a.rs", print(0)));
}

#[test]
fn names_that_are_too_long_or_not_names_are_left_out_of_a_layout_and_the_others_stay() {
    let long = "x".repeat(MOST_PATH + 1);
    let longest = "y".repeat(MOST_PATH);
    // The most is of bytes, as the layout that holds the names is: a name of two-byte letters that is over it in bytes is left out, with fewer letters than the most, and one that is at it stays.
    let wide_over = "\u{e9}".repeat(MOST_PATH / 2 + 1);
    let wide_at = "\u{e9}".repeat(MOST_PATH / 2);
    let tick = |folder: &str, path: &str| ViewedTick { folder: folder.into(), path: path.into(), print: print_text(print(1)) };
    let saved = vec![
        tick("/p", "a.rs"),
        tick("/p", &long),
        tick(&long, "b.rs"),
        tick("/p", ""),
        tick("", "c.rs"),
        tick("/p", "line\nbreak.rs"),
        tick("/p", "tab\there.rs"),
        tick("/p", "nul\0here.rs"),
        tick("/p", &longest),
        tick("/p", &wide_over),
        tick("/p", &wide_at),
        tick("/p", "d.rs"),
    ];
    let viewed = Viewed::from_saved(&saved);
    let paths: Vec<String> = viewed.saved().into_iter().map(|tick| tick.path).collect();
    assert_eq!(paths, ["a.rs".to_string(), longest, wide_at, "d.rs".to_string()]);
}

#[test]
fn a_tick_that_is_not_a_print_is_left_out_and_the_others_stay() {
    let tick = |path: &str, print: &str| ViewedTick { folder: "/p".into(), path: path.into(), print: print.into() };
    let viewed = Viewed::from_saved(&[
        tick("a.rs", "00000000000000a1"),
        tick("b.rs", ""),
        tick("c.rs", "short"),
        tick("d.rs", "00000000000000a1 "),
        tick("e.rs", "0000000000000000000000000000a1"),
        tick("f.rs", "gggggggggggggggg"),
        tick("g.rs", "-0000000000000a1"),
        tick("h.rs", "FFFFFFFFFFFFFFFF"),
    ]);
    let paths: Vec<String> = viewed.saved().into_iter().map(|tick| tick.path).collect();
    assert_eq!(paths, ["a.rs", "h.rs"]);
    assert!(viewed.is_viewed("/p", "h.rs", u64::MAX));
}

#[test]
fn a_layout_full_of_ticks_that_are_as_long_as_they_can_be_stays_far_from_the_size_that_a_layout_is_moved_aside_at() {
    // Two thousand ticks of names of the longest size: the bytes that the layout holds are held to `MOST_BYTES`, which is a quarter of the
    // size that a layout is put aside whole at (`config::STATE_MOST_BYTES`), with the person's tabs in it.
    let name = |n: usize| format!("{}{n:08}", "\"".repeat(MOST_PATH / 2 - 4));
    let saved: Vec<ViewedTick> =
        (0..MOST_TICKS).map(|n| ViewedTick { folder: name(n), path: name(n), print: print_text(print(n as u64)) }).collect();
    let viewed = Viewed::from_saved(&saved);
    assert!(viewed.len() < MOST_TICKS && viewed.len() >= 1, "{} of them fit", viewed.len());
    let state = State { viewed: viewed.saved(), ..State::default() };
    let written = serde_json::to_string_pretty(&state).unwrap().len();
    assert!(written <= MOST_BYTES + 1_000, "{written} bytes");
    assert!((written as u64) < crate::config::STATE_MOST_BYTES / 3);
    // The newest are what stays.
    assert!(viewed.is_viewed(&name(MOST_TICKS - 1), &name(MOST_TICKS - 1), print(MOST_TICKS as u64 - 1)));
    assert!(!viewed.is_viewed(&name(0), &name(0), print(0)));
}

#[test]
fn what_a_run_marked_stays_after_the_layout_of_an_older_run_is_given_to_a_new_window_and_nothing_of_it_is_lost_twice() {
    // The store is the thread of the window's: a second window of the same run is given the layout again, and what was marked meanwhile is
    // neither doubled nor put back before the layout's own.
    let tick = |path: &str| ViewedTick { folder: "/p".into(), path: path.into(), print: print_text(print(1)) };
    seed(&[tick("a.rs"), tick("b.rs")]);
    with(|viewed| viewed.mark("/p", "c.rs", print(1)));
    seed(&[tick("a.rs"), tick("b.rs")]);
    let paths: Vec<String> = saved().into_iter().map(|tick| tick.path).collect();
    assert_eq!(paths, ["a.rs", "b.rs", "c.rs"], "the layout's ticks are not doubled, and what was marked after them stays last");
}
