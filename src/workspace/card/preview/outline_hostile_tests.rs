//! The headings of a Markdown file are read again with every frame of its page, and what a heading says is outside text: a heading of nothing but `[` looked to the end of itself, from each of them, for what
//! shuts a link, so the square of its length (three seconds for a hundred thousand of them), and links one inside another were each copied into the next, the square of its memory.

use super::outline::*;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;

/// More than this of one thread's CPU time for a heading of a few hundred kilobytes is a fault; read in linear time it takes a fraction of a millisecond.
const MOST: Duration = Duration::from_millis(300);

fn read_in_time(what: &str, text: &str) -> Vec<Heading> {
    let begun = thread_cpu_time();
    let found = headings(text);
    let cpu = thread_cpu_time().saturating_sub(begun);
    assert!(cpu < MOST, "{what}: {cpu:?} for {} bytes", text.len());
    found
}

#[test]
fn a_heading_of_openers_is_read_in_linear_time() {
    let nested = format!("# {}deep{}\n", "[".repeat(25_000), "](x)".repeat(25_000));
    let shapes = [
        ("a run of openers", format!("# {}\n", "[".repeat(100_000))),
        ("openers with no end of their own", format!("# {}\n", "[a](".repeat(100_000))),
        ("links inside links", nested),
        ("a line that a row of equals stands under", format!("{}\n=====\n", "[".repeat(100_000))),
        ("openers of images", format!("## {}\n", "![".repeat(50_000))),
    ];
    for (what, text) in &shapes {
        let found = read_in_time(what, text);
        assert_eq!(found.len(), 1, "{what}: one heading");
        assert!(!found[0].title.is_empty(), "{what}: it says something");
    }
}

#[test]
fn links_inside_links_are_cleaned_as_far_as_a_title_is_read_and_the_words_are_never_lost() {
    let said = |text: &str| headings(text).pop().map(|heading| heading.title).unwrap_or_default();
    assert_eq!(said("## [[a **b**](x)](y)"), "a b", "a link in a link is its words");
    assert_eq!(said("## [Install `now`](#install) and [more][ref] _here_"), "Install now and more here");
    assert_eq!(said("## [broken(x) and [one](y)"), "[broken(x) and one", "an opener that nothing shuts stays, and the link after it is its words");
    // A hundred links deep is no more than a title that has its marks: the words of the innermost are in it and nothing was lost.
    let deep = said(&format!("## {}deep{}", "[".repeat(100), "](x)".repeat(100)));
    assert!(deep.contains("deep"), "{deep:?}");
    // What a row says is the beginning of the words: a title is read as far as `MOST_TITLE` chars of it.
    let long = said(&format!("## {}", "word ".repeat(2_000)));
    assert!(long.starts_with("word word") && long.chars().count() <= 1_000, "{}", long.chars().count());
}
