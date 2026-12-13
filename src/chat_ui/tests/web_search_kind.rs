//! A search of the web is a row of its own kind, `web_search`: the verb is `Searched the web` (`Searching the web` while it goes, `Search the web` when
//! it was stopped, `Search the web attempted` when it failed), the object is the query in quotes once however the agent words the call, and the fold, the live line and the count take it for a
//! search and say what it is for. It was a fetch: `Fetched "rust gpui table layout" 214 B`, and counted as a page.

use crate::chat::{Tool, ToolState};
use crate::{activity, chat_tools as tools};

fn web(title: &str) -> Tool {
    Tool { id: "w".into(), title: title.into(), kind: "web_search".into(), state: ToolState::Done, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None }
}

fn said(title: &str, state: ToolState) -> (String, String) {
    tools::words(&web(title), state)
}

#[test]
fn the_row_of_a_search_of_the_web_says_the_search_and_the_query_in_quotes_once_whoever_words_it() {
    let (searched, query) = ("Searched the web".to_string(), "\"rust gpui\"".to_string());
    for title in [
        "\"rust gpui\"",
        "Web search: rust gpui",
        "web search: \"rust gpui\"",
        "Searching the web for: \"rust gpui\"",
        "Search the web for rust gpui",
        "  Web search \u{2014} rust gpui  ",
    ] {
        assert_eq!(said(title, ToolState::Done), (searched.clone(), query.clone()), "{title:?}");
    }
    // Where the agent says only that the web is searched there are no words of what for, and the verb says it all.
    for title in ["websearch", "WebSearch", "Searching the web", "Web search", "Web search:", "\"\"", ""] {
        assert_eq!(said(title, ToolState::Done), (searched.clone(), String::new()), "{title:?}");
    }
    // A query that begins as a head does is a query: it is not cut.
    assert_eq!(said("\"web search engines\"", ToolState::Done).1, "\"web search engines\"");
    assert_eq!(said("web searching tips", ToolState::Done).1, "\"web searching tips\"");
    // How it goes.
    assert_eq!(said("\"x\"", ToolState::Running).0, "Searching the web");
    assert_eq!(said("\"x\"", ToolState::Stopped).0, "Search the web");
    // Mended to the new fact: a search of the web that failed says it was attempted, as every call that failed does, and not `Searched the web`.
    assert_eq!(said("\"x\"", ToolState::Failed).0, "Search the web attempted");
}

#[test]
fn the_fold_the_live_line_and_the_count_take_it_for_a_search_and_say_what_it_is_for() {
    let mut tally = activity::Tally::default();
    activity::count_tool(&mut tally, &web("Web search: rust gpui"));
    assert_eq!((tally.searched, tally.fetched, tally.other), (1, 0, 0), "{tally:?}");
    assert!(matches!(activity::Verb::of_kind("web_search"), activity::Verb::Search));
    assert_eq!(activity::object_of("web_search", "Web search: rust gpui"), "the web for \"rust gpui\"");
    assert_eq!(activity::object_of("web_search", "\"rust gpui\""), "the web for \"rust gpui\"");
    assert_eq!(activity::object_of("web_search", "websearch"), "the web");
    // A page that is fetched is still a page, and a search of files is still a search of files.
    assert_eq!(activity::object_of("fetch", "Fetch https://example.com/docs"), "https://example.com/docs");
    let mut tally = activity::Tally::default();
    activity::count_tool(&mut tally, &Tool { kind: "fetch".into(), title: "Fetch https://example.com".into(), ..web("") });
    assert_eq!((tally.searched, tally.fetched), (0, 1), "{tally:?}");
}

#[test]
fn a_title_of_a_megabyte_and_a_title_of_nothing_make_one_short_line_and_no_panic() {
    let started = std::time::Instant::now();
    for title in ["x".repeat(1_000_000), "web search ".repeat(100_000), "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}".repeat(10_000), "\"".repeat(1_000_000), "   ".into(), String::new()] {
        let (verb, query) = said(&title, ToolState::Done);
        assert_eq!(verb, "Searched the web");
        assert!(query.chars().count() <= 302, "{} letters", query.chars().count());
        let line = activity::object_of("web_search", &title);
        assert!(line.chars().count() <= 320, "{} letters", line.chars().count());
    }
    assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "{:?}", started.elapsed());
}
