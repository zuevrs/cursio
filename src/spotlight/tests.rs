//! What Spotlight is given (`spotlight`, b2583) without the system: which Threads, in what order and how many, what is written on each, that a list that has not changed is not given again, and that only a Thread of ours is
//! opened by a press on a result. The half that talks to the system is `system/tests.rs`.

use super::*;
use crate::sessions::{Past, Product};
use std::path::PathBuf;

const LONG_AGO: u64 = 1_700_000_000;

fn at(secs_after: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(LONG_AGO + secs_after)
}

fn past(id: &str, title: &str, cwd: &str, secs_after: u64) -> Past {
    Past { product: Product::Claude, id: id.to_string(), title: title.to_string(), cwd: PathBuf::from(cwd), at: at(secs_after), file: None, archived: false, named: false }
}

fn link_of(id: &str) -> String {
    format!("cursio://thread?agent=claude&session={id}")
}

#[test]
fn the_threads_are_given_newest_first_each_by_the_link_that_opens_it() {
    let listed = entries(&[past("old", "an old one", "/w/api", 1), past("new", "a new one", "/w/web", 30), past("mid", "one between", "/w/api", 20)]);
    assert_eq!(listed.iter().map(|entry| entry.link.as_str()).collect::<Vec<_>>(), [link_of("new"), link_of("mid"), link_of("old")]);
    assert_eq!(listed.iter().map(|entry| entry.name.as_str()).collect::<Vec<_>>(), ["a new one", "one between", "an old one"]);
    assert_eq!(listed[0].at, at(30));
    // A link that is given is a link that the window reads back as that Thread (the press on a result hands it over as it is).
    for entry in &listed {
        assert!(matches!(thread_of(&entry.link), Some(Ok(Link::Thread { .. }))), "{}", entry.link);
    }
}

#[test]
fn a_result_says_the_agent_and_the_projects_name_and_is_found_by_them_and_by_the_programs_name() {
    let listed = entries(&[past("a", "fix the build", "/Users/me/work/api", 1)]);
    let entry = &listed[0];
    assert_eq!(entry.detail, "Claude Code \u{b7} api");
    assert_eq!(entry.keywords, ["api", "Claude Code", "cursio", "Thread"]);
    // A Thread that has no folder is told by its agent alone.
    let alone = entries(&[past("b", "a question", "", 1)]);
    assert_eq!(alone[0].detail, "Claude Code");
    assert_eq!(alone[0].keywords, ["Claude Code", "cursio", "Thread"]);
}

#[test]
fn a_thread_that_is_put_away_or_has_no_name_or_no_link_that_names_it_or_is_listed_twice_is_not_given() {
    let mut away = past("away", "put away", "/w/api", 5);
    away.archived = true;
    let mut odd = past("has a space", "no link names it", "/w/api", 6);
    odd.id = "has a space".to_string();
    let listed = entries(&[
        away,
        past("blank", "   ", "/w/api", 8),
        odd,
        past("twice", "the first line", "/w/api", 9),
        past("twice", "the same session again", "/w/api", 3),
        past("kept", "stays", "/w/api", 2),
    ]);
    let names: Vec<&str> = listed.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["the first line", "stays"]);
}

#[test]
fn at_most_three_hundred_are_given_and_they_are_the_newest() {
    let all: Vec<Past> = (0..MOST_THREADS as u64 + 40).map(|number| past(&format!("t{number}"), &format!("Thread {number}"), "/w/api", number)).collect();
    let listed = entries(&all);
    assert_eq!(listed.len(), MOST_THREADS);
    assert_eq!(listed[0].name, format!("Thread {}", MOST_THREADS as u64 + 39));
    assert_eq!(listed[MOST_THREADS - 1].name, "Thread 40");
}

#[test]
fn a_long_name_is_cut_on_whole_letters_and_a_name_that_runs_over_lines_is_one_line() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let title = format!("{}{family}{}", "a".repeat(MOST_NAME - 2), "z".repeat(30));
    let listed = entries(&[past("long", &title, "/w/api", 1)]);
    let name = &listed[0].name;
    assert!(name.chars().count() <= MOST_NAME, "{} chars", name.chars().count());
    // The cut is before the family or after it, never through it.
    assert!(name == &"a".repeat(MOST_NAME - 2) || name.ends_with(family), "{name:?}");
    let broken = entries(&[past("lines", "fix  the\n\tbuild \r\n", "/w/api", 1)]);
    assert_eq!(broken[0].name, "fix the build");
}

#[test]
fn a_list_that_has_not_changed_is_not_given_again_and_one_that_failed_is_given_whatever_it_is() {
    let mut kept = Kept::default();
    let first = entries(&[past("a", "one", "/w/api", 1)]);
    assert!(kept.changed(&first), "the first list is news");
    assert!(!kept.changed(&first));
    let more = entries(&[past("a", "one", "/w/api", 1), past("b", "two", "/w/api", 2)]);
    assert!(kept.changed(&more));
    assert!(!kept.changed(&more));
    // A Thread that was written to since is a change: its time is what the index sorts by.
    let touched = entries(&[past("a", "one", "/w/api", 1), past("b", "two", "/w/api", 3)]);
    assert!(kept.changed(&touched));
    kept.forget();
    assert!(kept.changed(&touched), "what was given is not known to have arrived");
}

#[test]
fn only_a_thread_of_ours_is_opened_by_a_press_on_a_result() {
    let this = thread_of(&link_of("abc-123")).expect("a Thread");
    assert_eq!(this, Ok(Link::Thread { agent: "claude".to_string(), session: "abc-123".to_string(), message: None }));
    for stranger in [
        "",
        "abc-123",
        "https://example.com/thread?agent=claude&session=abc-123",
        "cursio://prompt?text=rm%20-rf",
        "cursio://open?folder=%2Ftmp",
        "cursio://settings/terminal/line-height",
        "cursio://thread?agent=nobody&session=abc",
        "cursio://thread?agent=claude&session=a%20b",
        "cursio://thread?agent=claude",
        "file:///etc/passwd",
    ] {
        assert_eq!(thread_of(stranger), None, "{stranger:?}");
    }
}
