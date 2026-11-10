//! A search of the web is a row of its own: `Searched the web`, the query, how many places it found, and a line for each place when it is opened (the
//! name, the address after it, a press opens it). It was the row of a page fetched, `Fetched "query" 214 B`, and opened to the list as raw JSON in a box of
//! code. What a search printed that holds no place that can be read (words, a failure) is shown as words and claims no count. No agent runs.

use super::*;
use crate::chat::{Detail, How};

/// Claude Code's list of places, in the one line it prints them in.
fn links(items: &[(String, String)]) -> String {
    let items: Vec<serde_json::Value> = items.iter().map(|(title, url)| serde_json::json!({"title": title, "url": url})).collect();
    format!("Links: {}", serde_json::Value::Array(items))
}

/// A turn with a search of the web (item 1) and a page fetched (item 2), which is more than one call, so a fold.
fn turn(printed: Vec<String>) -> Vec<Event> {
    let query = "\"rust gpui table layout\"";
    vec![
        Event::User { text: "look it up".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::ToolBegan { id: "w1".into(), title: query.into(), kind: "web_search".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "w1".into(), title: query.into(), ok: true, details: printed.into_iter().map(Detail::Output).collect(), stopped: false },
        Event::ToolBegan { id: "f1".into(), title: "Fetch https://example.com/docs".into(), kind: "fetch".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "f1".into(), title: "Fetch https://example.com/docs".into(), ok: true, details: vec![Detail::Output("<title>Docs</title>".into())], stopped: false },
        Event::Said { text: "Found it.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]
}

fn places(count: usize) -> Vec<(String, String)> {
    (0..count).map(|at| (format!("Page {at}"), format!("https://example.com/docs/p{at}"))).collect()
}

#[gpui_kit::test]
fn a_search_of_the_web_is_one_line_with_its_count_and_opens_to_a_line_for_each_place(cx: &mut TestAppContext) {
    let printed = vec![
        "Web search results for query: \"rust gpui table layout\"".to_string(),
        String::new(),
        links(&places(3)),
        String::new(),
        "GPUI lays tables out with flex.".to_string(),
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turn(printed));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.folds.insert(1, true);
            cx.notify();
        });
        for width in [860.0f32, 420.0] {
            let boxes = drawn_at(window, cx, width);
            let when = format!("at {width}px");
            for name in ["chat-tool-1", "chat-verb-1", "chat-line-object-1", "chat-line-chip-1-0"] {
                assert!(boxes.contains_key(name), "{name} is drawn {when}: {:?}", names_with(&boxes, "chat-"));
            }
            assert!(boxes["chat-tool-1"].3 <= 30.0, "the row is one line {when}: {:?}", boxes["chat-tool-1"]);
            let (row, chip) = (boxes["chat-tool-1"], boxes["chat-line-chip-1-0"]);
            assert!(chip.0 >= row.0 && chip.0 + chip.2 <= row.0 + row.2, "the count is inside the row {when}: row {row:?}, chip {chip:?}");
            assert!(names_with(&boxes, "chat-web-place-1-").is_empty(), "the places are in what the row opens to {when}: {:?}", names_with(&boxes, "chat-tool-"));
            // A frame is drawn before the clock is moved: the card's motion begins at the first frame after the press, and a clock that is moved before
            // it only moves where the motion begins.
            view.update(cx, |view, cx| view.toggle("tool-1", 1, cx));
            window.render_frame(cx);
            crate::widgets::advance_clock(std::time::Duration::from_millis(600));
            let open = drawn_again(window, cx);
            let (body, found) = (open.get("chat-tool-body-1").copied(), names_with(&open, "chat-web-place-1-"));
            assert_eq!(found.len(), 3, "a line for each place {when}: {:?}", names_with(&open, "chat-"));
            let body = body.expect("the row has its card");
            for name in &found {
                let place = open[name];
                assert!(place.3 <= 30.0, "{name} is one line {when}: {place:?}");
                assert!(place.0 >= body.0 - 0.5 && place.0 + place.2 <= body.0 + body.2 + 0.5, "{name} is inside the card {when}: {place:?} in {body:?}");
            }
            assert!(!open.contains_key("chat-tool-all-1"), "three places have no way to more {when}");
            // Shut again, and let it settle, so that the next width begins from a row at rest.
            view.update(cx, |view, cx| view.toggle("tool-1", 1, cx));
            window.render_frame(cx);
            crate::widgets::advance_clock(std::time::Duration::from_millis(600));
            let shut = drawn_again(window, cx);
            assert!(names_with(&shut, "chat-web-place-1-").is_empty(), "it shuts {when}: {:?}", names_with(&shut, "chat-tool-"));
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_search_that_found_a_hundred_and_fifty_places_shows_a_dozen_and_all_of_them_on_a_press_and_nothing_leaves_its_row(cx: &mut TestAppContext) {
    // The first place has a name of 300 letters and no space, the second an address of two thousand letters; an address that is a script is no place,
    // and the address told twice is one place; then three thousand lines of words that a search of the web may print after its list.
    let mut found = places(150);
    found[0].0 = "x".repeat(300);
    found[1].1 = format!("https://example.com/{}", "a".repeat(1_900));
    found.push(("script".into(), "javascript:alert(1)".into()));
    found.push(("again".into(), found[2].1.clone()));
    let mut printed = vec![links(&found)];
    printed.extend((0..3_000).map(|at| format!("line {at} of what the search says of what it found")));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turn(printed));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.folds.insert(1, true);
            view.toggle("tool-1", 1, cx);
            cx.notify();
        });
        for width in [860.0f32, 420.0] {
            let boxes = drawn_at(window, cx, width);
            let when = format!("at {width}px");
            assert!(boxes["chat-tool-1"].3 <= 30.0, "the row is one line {when}: {:?}", boxes["chat-tool-1"]);
            let body = boxes.get("chat-tool-body-1").copied().expect("the card is open");
            let first = names_with(&boxes, "chat-web-place-1-");
            assert_eq!(first.len(), 12, "a dozen at rest {when}: {first:?}");
            assert!(boxes.contains_key("chat-tool-all-1"), "and the way to all of them {when}");
            for name in &first {
                let place = boxes[name];
                assert!(place.0 >= body.0 - 0.5 && place.0 + place.2 <= body.0 + body.2 + 0.5 && place.3 <= 30.0, "{name} stays in its row {when}: {place:?} in {body:?}");
            }
            view.update(cx, |view, cx| view.toggle("all-1", 1, cx));
            crate::widgets::advance_clock(std::time::Duration::from_millis(600));
            let all = drawn_again(window, cx);
            assert_eq!(names_with(&all, "chat-web-place-1-").len(), 150, "a script is no place and an address told twice is one {when}");
            assert!(all.contains_key("chat-tool-less-1"), "and the way back {when}");
            view.update(cx, |view, cx| view.toggle("all-1", 1, cx));
            crate::widgets::advance_clock(std::time::Duration::from_millis(600));
            drawn_again(window, cx);
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_search_that_printed_only_words_shows_them_in_its_card_and_claims_no_count(cx: &mut TestAppContext) {
    let printed = vec!["No results found for that query.".to_string(), "Try other words.".to_string()];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turn(printed));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.folds.insert(1, true);
            view.toggle("tool-1", 1, cx);
            cx.notify();
        });
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("chat-tool-1") && boxes.contains_key("chat-tool-body-1"), "the words are in the card: {:?}", names_with(&boxes, "chat-"));
        assert!(!boxes.contains_key("chat-line-chip-1-0"), "no count is claimed: {:?}", names_with(&boxes, "chat-line-"));
        assert!(names_with(&boxes, "chat-web-place-").is_empty(), "no place is made of words");
    })
    .unwrap();
}
