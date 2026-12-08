//! The card of a helper in the Thread (a child of omp's `task` call, drawn inside the row of that call) says what omp's own card says of it and ours did
//! not: the facts of its progress, in ONE quiet line of the Thread's small ink that is the first line of what its card opens to, and only the ones the progress record had. The helpers are
//! told to the window by hand, as `Event::Subagents` tells them; no agent runs here.

use super::*;
use serde_json::{Value, json};

/// A helper as the window is told it, with the glance that the keys say: the counts, and the facts where there are some (`Glance`, as the wire writes it).
fn helper(glance: Value, status: &str) -> crate::acp::plan::Subagent {
    serde_json::from_value(json!({"id": "Scout", "index": 0, "agent": "explore", "description": "Look at the loaders", "status": status, "parent_call": "t1", "glance": glance}))
        .expect("a helper")
}

/// A turn in which the agent called `task`, which began one helper: its own row is the call `t1:Scout`, the third item (`chat-subagent-facts-2-...`).
fn said(roster: Vec<crate::acp::plan::Subagent>) -> Vec<Event> {
    let mut said = vec![
        Event::User { text: "map the loaders".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "t1".into(), title: "Map the loaders".into(), kind: "subagent".into(), parent: None, agent: Some("explore".into()), args: None },
        Event::ToolBegan {
            id: "t1:Scout".into(),
            title: "Look at the loaders".into(),
            kind: "subagent".into(),
            parent: Some("t1".into()),
            agent: Some("explore".into()),
            args: Some("grep \u{b7} 3 tools \u{b7} 2.5s".into()),
        },
    ];
    if !roster.is_empty() {
        said.push(Event::Subagents { items: roster });
    }
    said
}

/// The window over `said`, with the row of the `task` call opened and the card of the helper inside it (its facts are the first line of what that opens to), and the names of the boxes that begin with `prefix`.
fn names_of(cx: &mut TestAppContext, said: Vec<Event>, prefix: &str) -> Vec<String> {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        view.update(cx, |view, cx| {
            view.toggle("tool-1", 1, cx);
            // The facts are the first line of what the helper's own card opens to (his A1061a: its face is the title and ONE status line, as Cursor's is).
            view.toggle("tool-2", 1, cx);
        });
        window.render_frame(cx);
        let boxes = frames_of(window, cx);
        boxes.keys().filter(|name| name.starts_with(prefix)).cloned().collect()
    })
    .unwrap()
}

/// What the line of facts says, read from the name of its box (a name carries the letters of its words, as the name of a row's object does).
fn facts_line(cx: &mut TestAppContext, glance: Value, status: &str) -> Vec<String> {
    names_of(cx, said(vec![helper(glance, status)]), "chat-subagent-facts-")
}

fn named(words: &str) -> String {
    format!("chat-subagent-facts-2-{}", crate::probe::slug(words, || "none".into()))
}

#[gpui_kit::test]
fn a_helper_that_sent_every_fact_has_them_in_one_line_under_its_row(cx: &mut TestAppContext) {
    let glance = json!({
        "tool_count": 3, "tokens": 1400, "millis": 2500, "tool": "grep", "stage": "Reading the loaders", "model": "anthropic/claude-sonnet-4-5",
        "cost_micros": 41_200, "context": 12_000, "percent": 60, "retry": 2
    });
    let line = facts_line(cx, glance, "running");
    assert_eq!(line, [named("Reading the loaders \u{b7} claude-sonnet-4-5 \u{b7} $0.04 \u{b7} 12k tokens \u{b7} 60% \u{b7} retry 2")], "one line, and in this order");
}

#[gpui_kit::test]
fn a_helper_that_sent_some_has_those_and_no_dash_for_the_rest(cx: &mut TestAppContext) {
    let line = facts_line(cx, json!({"tool_count": 3, "tokens": 1400, "millis": 2500, "stage": "Reading the loaders", "cost_micros": 41_200}), "running");
    assert_eq!(line, [named("Reading the loaders \u{b7} $0.04")]);
    let line = facts_line(cx, json!({"tool_count": 3, "tokens": 0, "millis": 0, "model": "anthropic/claude-sonnet-4-5"}), "running");
    assert_eq!(line, [named("claude-sonnet-4-5")]);
}

#[gpui_kit::test]
fn a_helper_that_sent_none_has_no_line_and_its_card_is_as_it_was(cx: &mut TestAppContext) {
    // The counts of its work are no facts of this line: they are in the line that was there before it.
    let line = facts_line(cx, json!({"tool_count": 3, "tokens": 1400, "millis": 2500, "tool": "grep"}), "running");
    assert!(line.is_empty(), "the counts are said where they were said: {line:?}");
    // A Thread that was told no roster at all draws the card as it always did.
    let none = names_of(cx, said(Vec::new()), "chat-subagent-facts-");
    assert!(none.is_empty(), "{none:?}");
    // And its card is drawn, as it was, in the row of the call.
    let drawn = names_of(cx, said(Vec::new()), "chat-tool-2");
    assert!(!drawn.is_empty(), "the card of the helper stands: {drawn:?}");
}

#[gpui_kit::test]
fn a_helper_that_is_over_has_what_was_true_of_the_whole_of_it_and_not_the_step_it_was_at(cx: &mut TestAppContext) {
    let glance = json!({
        "tool_count": 9, "tokens": 9000, "millis": 9000, "stage": "Reading the loaders", "model": "anthropic/claude-sonnet-4-5",
        "cost_micros": 120_000, "context": 31_000, "percent": 80, "retry": 1
    });
    let line = facts_line(cx, glance, "completed");
    assert_eq!(line, [named("claude-sonnet-4-5 \u{b7} $0.12 \u{b7} 31k tokens")], "a finished helper is at no step, has no way to go and sleeps in no retry");
}

// ---- the helper's own words in its card (b1542) ------------------------------------------------------------------------------------------------

/// A row of the helper's own words (or a line about it) in its card: it began and it ended, holding `lines`, as the program tells such a row.
fn words(id: &str, kind: &str, lines: &[&str], ok: bool) -> Vec<Event> {
    vec![
        Event::ToolBegan { id: id.into(), title: String::new(), kind: kind.into(), parent: Some("t1:Scout".into()), agent: None, args: None },
        Event::ToolEnded { id: id.into(), title: String::new(), ok, details: lines.iter().map(|line| crate::chat::Detail::Output((*line).to_string())).collect(), stopped: false },
    ]
}

/// A call of the helper's own: a read that began and ended.
fn call(id: &str) -> Vec<Event> {
    vec![
        Event::ToolBegan { id: id.into(), title: format!("Read {id}"), kind: "read".into(), parent: Some("t1:Scout".into()), agent: None, args: None },
        Event::ToolEnded { id: id.into(), title: format!("Read {id}"), ok: true, details: vec![crate::chat::Detail::Output("fn load() {}".into())], stopped: false },
    ]
}

/// The window over the card of a helper that is over, with `rows` in it (the items from the fourth on), the call opened and the card inside it opened;
/// the boxes that are drawn.
fn drawn(cx: &mut TestAppContext, rows: Vec<Event>) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    let mut said = said(vec![helper(json!({"tool_count": 3, "tokens": 0, "millis": 0}), "completed")]);
    said.extend(rows);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        view.update(cx, |view, cx| {
            view.toggle("tool-1", 1, cx);
            view.toggle("tool-2", 1, cx);
        });
        window.render_frame(cx);
        frames_of(window, cx)
    })
    .unwrap()
}

fn names(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>) -> Vec<&String> {
    boxes.keys().collect()
}

#[gpui_kit::test]
fn the_words_of_a_helper_stand_between_its_tool_rows_where_they_came(cx: &mut TestAppContext) {
    let mut rows = call("Scout:c1");
    rows.extend(words("Scout:w1", "helper_text", &["Found the loaders, now the tests."], true));
    rows.extend(call("Scout:c2"));
    let boxes = drawn(cx, rows);
    let at = |name: &str| boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", names(&boxes))).1;
    let (first, said, second) = (at("chat-tool-3"), at("chat-helper-words-4"), at("chat-tool-5"));
    assert!(first < said && said < second, "the words are after the call that came before them and before the one that came after: {first} {said} {second}");
}

#[gpui_kit::test]
fn a_row_that_the_bound_emptied_is_not_drawn_and_a_note_and_a_thought_are(cx: &mut TestAppContext) {
    let mut rows = words("Scout:w1", "helper_text", &[], true);
    rows.extend(words("Scout:w2", "helper_note", &["IRC from main: check src/load.rs too"], true));
    rows.extend(words("Scout:w3", "helper_thought", &["Is it the loader?"], true));
    let boxes = drawn(cx, rows);
    assert!(!boxes.contains_key("chat-helper-words-3"), "an emptied row has no place in the card: {:?}", names(&boxes));
    assert!(boxes.contains_key("chat-helper-words-4") && boxes.contains_key("chat-helper-words-5"), "{:?}", names(&boxes));
}

#[test]
fn the_words_of_a_helper_are_no_calls_of_it_and_a_card_with_only_words_counts_none() {
    let mut log = crate::chat::ChatLog::default();
    let mut told = said(Vec::new());
    told.extend(call("Scout:c1"));
    told.extend(words("Scout:w1", "helper_text", &["Looking."], true));
    told.extend(words("Scout:w2", "helper_thought", &["Hm."], true));
    told.extend(words("Scout:w3", "helper_note", &["IRC from main: hi"], true));
    for event in told {
        log.apply(event);
    }
    let tree = crate::chat_tools::Tree::of(&log.items);
    assert_eq!(tree.family(&log.items, 2).calls, 1, "one read, and three rows of words that are no calls");
    assert_eq!(tree.steps(2).len(), 4, "the words are steps of the card, as the calls are, in the order they came");
}

#[test]
fn the_words_that_are_read_after_the_next_turn_began_are_still_of_the_card_they_belong_to() {
    // The chip of a card of an earlier turn reads its words when the Thread has gone on: they come after the turns that followed the card.
    let mut log = crate::chat::ChatLog::default();
    for event in said(Vec::new()) {
        log.apply(event);
    }
    log.apply(Event::User { text: "and now the tests".into(), queued: false, files: Vec::new() });
    let earlier = crate::chat_tools::Tree::of(&log.items);
    let from = log.items.len() - 1;
    for event in words("Scout:w1", "helper_text", &["Late words."], true) {
        log.apply(event);
    }
    let last = log.items.len() - 1;
    assert_eq!(crate::chat_tools::Tree::of(&log.items).parent(last), Some(2), "a whole tree finds the card in the turn before");
    assert_eq!(crate::chat_tools::Tree::of_from(&log.items, from, &earlier).parent(last), Some(2), "and so does the tree that is made again from the last turn");
    assert!(crate::chat_tools::Tree::of_from(&log.items, from, &earlier).steps(2).contains(&last));
}

#[test]
fn a_helper_never_holds_more_than_64_kib_of_words_and_the_oldest_whole_row_is_emptied_first() {
    let mut log = crate::chat::ChatLog::default();
    for event in said(Vec::new()) {
        log.apply(event);
    }
    // Sixty rows of 2,000 bytes each (ten lines of 200): 120,000 bytes, and a helper may hold 65,536 of them.
    let line = "w".repeat(200);
    let lines: Vec<&str> = std::iter::repeat_n(line.as_str(), 10).collect();
    for n in 0..60 {
        for event in words(&format!("Scout:w{n}"), "helper_text", &lines, true) {
            log.apply(event);
        }
    }
    let held: Vec<usize> = log
        .items
        .iter()
        .filter_map(|item| match item {
            crate::chat::Item::Tool(tool) if tool.kind == "helper_text" => Some(tool.details.iter().map(|detail| if let crate::chat::Detail::Output(line) = detail { line.len() } else { 0 }).sum()),
            _ => None,
        })
        .collect();
    assert_eq!(held.len(), 60, "a row that goes is emptied and stays where it was, so that nothing that counts the items by their place is moved");
    assert_eq!(held.iter().sum::<usize>(), 32 * 2000, "what is held is the newest 32 rows: 64,000 bytes, the most whole rows under 65,536");
    assert!(held[..28].iter().all(|size| *size == 0) && held[28..].iter().all(|size| *size == 2000), "the oldest go, whole, and none after a kept one: {held:?}");
}

// ---- the transcript chip (b1543) ---------------------------------------------------------------------------------------------------------------

/// The window over the card of a helper that is `status`, followed by `rows`, for an agent that `takes` the chip or does not (`Event::Steerable`: omp's
/// bridge is the one that takes it), with the call and the card inside it opened.
fn chip_window(cx: &mut TestAppContext, takes: bool, status: &str, rows: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut said = said(vec![helper(json!({"tool_count": 3, "tokens": 0, "millis": 0}), status)]);
    said.push(Event::Steerable { can: takes });
    said.extend(rows);
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        view.update(cx, |view, cx| {
            view.toggle("tool-1", 1, cx);
            view.toggle("tool-2", 1, cx);
        });
        window.render_frame(cx);
        // The rows that were opened ease in on the clock of the window (about 200 ms): a press is aimed at where the chip stands when they have settled, and
        // not at where it stood on the way, which the wall clock of a quick run would leave to chance.
        crate::widgets::advance_clock(std::time::Duration::from_millis(400));
        let _ = frames_of(window, cx);
    })
    .unwrap();
    (guard, handle, terminal, view)
}

/// A read of the helper's file that was asked for and has not been answered: a row that began.
fn reading(id: &str) -> Vec<Event> {
    vec![Event::ToolBegan { id: id.into(), title: String::new(), kind: "helper_read".into(), parent: Some("t1:Scout".into()), agent: None, args: None }]
}

/// Whether the card of the helper has the chip `Transcript`.
fn has_the_chip(cx: &mut TestAppContext, takes: bool, status: &str, rows: Vec<Event>) -> bool {
    let (_guard, handle, _terminal, _view) = chip_window(cx, takes, status, rows);
    cx.update_window(handle, |_, window, cx| frames_of(window, cx).contains_key("chat-subagent-transcript-Scout")).unwrap()
}

#[gpui_kit::test]
fn a_helper_that_is_over_and_has_no_words_in_its_card_has_the_chip_and_a_press_asks_omp_once_by_its_id(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chip_window(cx, true, "completed", Vec::new());
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-subagent-transcript-Scout"), "{:?}", names(&boxes));
        click_named(window, cx, "chat-subagent-transcript-Scout");
        assert_eq!(
            said_so(),
            vec![crate::chat::Input::ReadHelper { id: "Scout".into(), card: "t1:Scout".into() }],
            "one ask, by the helper's id and the card it is for, and nothing said to the agent beside it"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_chip_is_not_offered_while_the_helper_runs_nor_where_its_words_are_nor_while_a_read_is_out_nor_to_an_agent_that_does_not_take_it(cx: &mut TestAppContext) {
    assert!(has_the_chip(cx, true, "completed", Vec::new()), "a helper that is over and has said nothing here");
    assert!(!has_the_chip(cx, true, "running", Vec::new()), "a helper at work says its words as it goes");
    assert!(!has_the_chip(cx, false, "completed", Vec::new()), "an agent that does not take the chip has none");
    assert!(!has_the_chip(cx, true, "completed", words("Scout:w1", "helper_text", &["Done."], true)), "its words are in its card");
    assert!(!has_the_chip(cx, true, "completed", reading("Scout:r1")), "the read is out, and a second press would ask twice");
    let failed = words("Scout:r1", "helper_read", &["Could not read this subagent here: nobody asked"], false);
    assert!(has_the_chip(cx, true, "completed", failed), "a read that failed leaves the chip, to ask again");
}

#[gpui_kit::test]
fn a_failed_read_is_a_line_in_the_card_and_a_read_that_goes_on_takes_its_place(cx: &mut TestAppContext) {
    let failed = words("Scout:r1", "helper_read", &["Could not read this subagent here: it is over the 1 MiB that omp sends in one answer. Ask the agent what the subagent found"], false);
    let boxes = drawn(cx, failed.clone());
    assert!(boxes.contains_key("chat-helper-words-3"), "the failure is said in the card: {:?}", names(&boxes));
    let mut again = failed;
    again.extend(reading("Scout:r2"));
    let boxes = drawn(cx, again);
    assert!(!boxes.contains_key("chat-helper-words-3"), "the old failure is not said again beside the new read: {:?}", names(&boxes));
    assert!(boxes.contains_key("chat-helper-words-4"), "the read that is going on says so: {:?}", names(&boxes));
}

#[gpui_kit::test]
fn the_row_that_read_and_found_words_is_not_drawn_and_one_that_found_none_says_so(cx: &mut TestAppContext) {
    let mut rows = words("Scout:r1", "helper_read", &[], true);
    rows.extend(words("Scout:w1", "helper_text", &["Found it."], true));
    let boxes = drawn(cx, rows);
    assert!(!boxes.contains_key("chat-helper-words-3") && boxes.contains_key("chat-helper-words-4"), "{:?}", names(&boxes));
    let boxes = drawn(cx, words("Scout:r1", "helper_read", &["No words of this subagent to show."], true));
    assert!(boxes.contains_key("chat-helper-words-3"), "{:?}", names(&boxes));
}
