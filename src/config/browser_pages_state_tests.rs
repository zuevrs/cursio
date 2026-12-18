//! The pages that the Browser had open are named in the layout (`State::browser_pages`) so that a restart opens them again. The key is the person's memory and holds no number of a pane: a layout
//! from before has none and writes none, a key of another shape costs that key and never the tabs, what a newer build adds inside it is not read, and a save keeps the file's pages where this
//! process did not change them.

use super::*;
use serde_json::{Value, json};

fn pages(urls: &[&str], front: usize) -> Option<BrowserPages> {
    BrowserPages::kept(urls.iter().map(|url| url.to_string()).collect(), front)
}

#[test]
fn a_layout_from_before_the_key_reads_with_no_pages_and_one_with_none_writes_no_key() {
    let older = r#"{"server_id":7,"active":0,"tabs":[],"browsers":[2]}"#;
    let state: State = serde_json::from_str(older).expect("a layout of the older shape is read");
    assert_eq!(state.browser_pages, None);
    assert_eq!(state.browsers, vec![2], "and what else it says");
    assert!(!serde_json::to_string(&state).unwrap().contains("browser_pages"), "the file of a window with no pages is the file of the older shape");
}

#[test]
fn pages_are_written_as_their_addresses_and_the_place_of_the_one_in_front_and_read_back() {
    let state = State { browser_pages: pages(&["https://example.com/", "http://127.0.0.1:8939/"], 1), ..State::default() };
    let text = serde_json::to_string(&state).unwrap();
    assert!(text.contains(r#""browser_pages":{"urls":["https://example.com/","http://127.0.0.1:8939/"],"front":1}"#), "{text}");
    assert_eq!(serde_json::from_str::<State>(&text).unwrap(), state);
}

#[test]
fn the_look_of_each_page_is_written_inside_the_key_and_read_back_and_a_page_with_none_adds_nothing() {
    let looks = vec![PageLook { zoom: Some(125), width: Some(390) }, PageLook::default()];
    let state = State { browser_pages: BrowserPages::kept_with(vec!["https://a.example/".to_string(), "https://b.example/".to_string()], looks, 1), ..State::default() };
    let text = serde_json::to_string(&state).unwrap();
    assert!(text.contains(r#""browser_pages":{"urls":["https://a.example/","https://b.example/"],"front":1,"looks":[{"zoom":125,"width":390},{}]}"#), "{text}");
    assert_eq!(serde_json::from_str::<State>(&text).unwrap(), state);
    // A layout written before the looks has the same key without them, and its pages are plain pages.
    let older: State = serde_json::from_str(&text.replace(r#","looks":[{"zoom":125,"width":390},{}]"#, "")).unwrap();
    assert_eq!(older.browser_pages, pages(&["https://a.example/", "https://b.example/"], 1));
}

#[test]
fn a_key_of_another_shape_costs_that_key_and_nothing_else() {
    for key in [r#""soon""#, "7", "[1,2]", "null", r#"{"urls":"https://a.example/"}"#, r#"{"front":1}"#, r#"{"urls":[]}"#, r#"{"urls":[3,null]}"#] {
        let layout = format!(r#"{{"server_id":7,"active":0,"tabs":[],"browser_pages":{key}}}"#);
        let state: State = serde_json::from_str(&layout).unwrap_or_else(|why| panic!("{key} must not cost the layout: {why}"));
        assert_eq!(state.browser_pages, None, "{key}");
        assert_eq!(state.server_id, 7, "{key}");
    }
}

#[test]
fn an_entry_that_is_no_address_is_left_out_and_a_place_that_is_not_there_is_the_last_page() {
    let layout = r#"{"server_id":7,"active":0,"tabs":[],"browser_pages":{"urls":["https://a.example/",3,"","https://b.example/"],"front":99}}"#;
    let state: State = serde_json::from_str(layout).unwrap();
    assert_eq!(state.browser_pages, pages(&["https://a.example/", "https://b.example/"], 1));
}

#[test]
fn what_a_newer_build_adds_inside_the_key_is_not_read_and_does_not_cost_the_pages() {
    let layout = r#"{"server_id":7,"active":0,"tabs":[],"browser_pages":{"urls":["https://a.example/"],"front":0,"scroll":[10],"failed":["https://a.example/"]}}"#;
    let state: State = serde_json::from_str(layout).unwrap();
    assert_eq!(state.browser_pages, pages(&["https://a.example/"], 0));
}

#[test]
fn a_person_who_has_more_pages_open_than_a_layout_keeps_gets_those_round_the_one_in_front() {
    let many: Vec<String> = (0..60).map(|n| format!("https://site{n}.example/")).collect();
    let kept = BrowserPages::kept(many.clone(), 40).expect("pages are kept");
    assert_eq!(kept.urls.len(), browser_pages::KEPT);
    assert_eq!(kept.urls[kept.front], many[40], "the page in front is one of them, at its place");
    let first = BrowserPages::kept(many.clone(), 0).unwrap();
    assert_eq!((first.front, first.urls[0].as_str()), (0, "https://site0.example/"));
    let last = BrowserPages::kept(many.clone(), 59).unwrap();
    assert_eq!(last.urls[last.front], many[59]);
    assert_eq!(last.urls.last(), many.last());
}

#[test]
fn a_page_in_front_that_is_no_page_is_the_next_one_and_no_page_at_all_is_no_key() {
    assert_eq!(pages(&["", "https://a.example/", "https://b.example/"], 0), pages(&["https://a.example/", "https://b.example/"], 0));
    assert_eq!(pages(&["https://a.example/", "", "https://b.example/"], 1), pages(&["https://a.example/", "https://b.example/"], 1), "the tab in front that held no page leaves the next page in front");
    assert_eq!(pages(&["https://a.example/", " "], 1), pages(&["https://a.example/"], 0), "and the last when none is after it");
    assert_eq!(pages(&[], 0), None);
    assert_eq!(pages(&["", " "], 0), None);
}

#[test]
fn the_pages_are_the_persons_memory_and_not_a_layout() {
    assert!(!LAYOUT_KEYS.contains(&"browser_pages"), "no number of a pane is in it: it does not stand or fall with the tabs");
    // Another window of the same home wrote other pages while this one changed none: a save leaves the file's.
    let known: Value = json!({ "server_id": 1, "tabs": [], "browser_pages": { "urls": ["https://a.example/"], "front": 0 } });
    let ours: Value = json!({ "server_id": 1, "tabs": [{ "focused": 9 }], "browser_pages": { "urls": ["https://a.example/"], "front": 0 } });
    let file: Value = json!({ "server_id": 1, "tabs": [], "browser_pages": { "urls": ["https://a.example/", "https://b.example/"], "front": 1 } });
    let merged = merged_layout(&known, &ours, &file).expect("three layouts are merged");
    assert_eq!(merged["browser_pages"], file["browser_pages"], "pages that this process did not change are the file's");
    assert_eq!(merged["tabs"], ours["tabs"]);
    // And pages that this process changed are this process's.
    let ours: Value = json!({ "server_id": 1, "tabs": [], "browser_pages": { "urls": ["https://c.example/"], "front": 0 } });
    assert_eq!(merged_layout(&known, &ours, &file).unwrap()["browser_pages"], ours["browser_pages"]);
}
