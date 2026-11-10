//! The places that a search of the web found, read from what it printed (`chat_tools::web_hits`): Claude Code prints one line `Links: [{"title":...,
//! "url":...}]`, the others a link on each line. An address is `http` or `https` and has no white space; a script, a file, a line of words is no place; each
//! address is one place; and what is read is bounded, whatever a search printed. The call that updates a list of things to do (`activity::is_todo_update`)
//! is told apart here too, by the same care for what a title may hold.

use crate::{activity, chat_tools as tools};

fn lines(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

fn places(hits: &[tools::WebHit]) -> Vec<(&str, &str)> {
    hits.iter().map(|hit| (hit.title.as_str(), hit.url.as_str())).collect()
}

#[test]
fn claude_codes_one_line_of_links_is_a_place_for_each_with_its_name() {
    let printed = lines(&[
        "Web search results for query: \"rust gpui\"",
        "",
        r#"Links: [{"title":"GPUI  \n table layout","url":"https://gpui.rs/docs/table"},{"title":"","url":"https://example.com/a?b=c#d"},{"title":"Dup","url":"https://gpui.rs/docs/table"}]"#,
        "",
        "GPUI lays tables out with flex.",
    ]);
    let hits = tools::web_hits(&printed);
    assert_eq!(places(&hits), [("GPUI table layout", "https://gpui.rs/docs/table"), ("", "https://example.com/a?b=c#d")]);
}

#[test]
fn the_other_agents_list_a_link_on_each_line_in_the_ways_they_have() {
    let printed = lines(&[
        "- [Cursor docs](https://cursor.com/docs)",
        "* [Second](https://example.com/two)",
        "3. [Third](https://example.com/three)",
        "4) https://example.com/four",
        "   https://example.com/five  ",
        "\u{2022} [Bullet](http://example.com/six)",
    ]);
    let hits = tools::web_hits(&printed);
    assert_eq!(
        places(&hits),
        [
            ("Cursor docs", "https://cursor.com/docs"),
            ("Second", "https://example.com/two"),
            ("Third", "https://example.com/three"),
            ("", "https://example.com/four"),
            ("", "https://example.com/five"),
            ("Bullet", "http://example.com/six"),
        ]
    );
}

#[test]
fn what_is_no_address_is_no_place_and_words_are_no_list() {
    let printed = lines(&[
        r#"Links: [{"title":"script","url":"javascript:alert(1)"},{"title":"file","url":"file:///etc/passwd"},{"title":"data","url":"data:text/html,x"},{"title":"space","url":"https://a.io/a b"},{"title":1,"url":2},{"url":"ftp://x.io"},5,null]"#,
        "Links: not json",
        "Links: {\"title\":\"an object\",\"url\":\"https://a.io\"}",
        "Links: [",
        "No results found for that query.",
        "[title](javascript:void(0))",
        "[a](https://a.io",
        "https://a.io is where I looked",
    ]);
    assert!(tools::web_hits(&printed).is_empty(), "{:?}", tools::web_hits(&printed));
    assert!(tools::web_hits(&[]).is_empty());
}

#[test]
fn what_a_search_printed_is_read_to_a_bound_and_no_name_is_longer_than_a_line() {
    // Five thousand lines of addresses are two hundred places; the same address told again and again is one.
    let many: Vec<String> = (0..5_000).map(|at| format!("- [Page {at}](https://example.com/p{at})")).collect();
    let hits = tools::web_hits(&many);
    assert_eq!(hits.len(), 200);
    assert_eq!(hits[199].url, "https://example.com/p199");
    let same: Vec<String> = (0..5_000).map(|_| "https://example.com/same".to_string()).collect();
    assert_eq!(tools::web_hits(&same).len(), 1);
    // A list of a thousand places in one line is two hundred; a line over the bound (a quarter of a megabyte) is not parsed and is no place.
    let items: Vec<serde_json::Value> = (0..1_000).map(|at| serde_json::json!({"title": format!("t{at}"), "url": format!("https://example.com/{at}")})).collect();
    let line = format!("Links: {}", serde_json::Value::Array(items));
    assert_eq!(tools::web_hits(&[line]).len(), 200);
    let huge = format!("Links: [{{\"title\":\"{}\",\"url\":\"https://a.io\"}}]", "x".repeat(300_000));
    assert!(huge.len() > 262_144 && tools::web_hits(&[huge]).is_empty());
    // An address of more than 2,048 letters is not one, and a name of a megabyte is kept to a line of 300 letters.
    let long = format!("- [t](https://example.com/{})", "a".repeat(2_100));
    assert!(tools::web_hits(&[long]).is_empty());
    let named = format!("- [{}](https://example.com/n)", "w ".repeat(500_000));
    let hits = tools::web_hits(&[named]);
    assert_eq!(hits.len(), 1);
    assert!(hits[0].title.chars().count() <= 300, "{} letters", hits[0].title.chars().count());
}

#[test]
fn a_call_that_updates_the_list_of_things_to_do_is_told_by_its_words_and_its_kind_and_nothing_hangs() {
    for (title, kind) in [("Update todos", "other"), ("Update TODOs: write the parser", "other"), ("  update todo list", ""), ("UPDATE TODO", "other")] {
        assert!(activity::is_todo_update(title, kind), "{title:?} {kind:?}");
    }
    for (title, kind) in [
        ("Update todos", "execute"),
        ("Update todos", "edit"),
        ("Update", "other"),
        ("Updated todos", "other"),
        ("Update tod\u{e9}", "other"),
        ("Edit todo.md", "edit"),
        ("", "other"),
        ("Update to-do list", "other"),
    ] {
        assert!(!activity::is_todo_update(title, kind), "{title:?} {kind:?}");
    }
    assert!(!activity::is_todo_update(&"Update ".repeat(500_000), "other"));
    assert!(activity::is_todo_update(&format!("Update todos {}", "x".repeat(1_000_000)), "other"));
}
