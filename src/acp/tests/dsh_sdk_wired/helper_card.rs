//! The card of a helper of dsh over its SDK, with the engine of the Thread and the bridge joined: what the helper says and does in its own session (its words, its thoughts, each call and what it came to)
//! are rows and steps of the helper's card, in the order the helper did them, and none of it is the Thread's own words, its calls or the end of its turn. The frames are what the stand-in server says in
//! the shapes of the pages of the package; no real dsh is run.

use super::*;
use crate::chat::{HELPER_TEXT, HELPER_THOUGHT};

const CHILD: &str = "child-1";

/// The Thread, with a helper that began (`scout`, session `child-1`), and the log of what the window was told so far.
fn with_a_helper() -> (DshWired, String, chat::ChatLog) {
    let mut wired = DshWired::start(Server::new());
    let session = wired.session();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.server_says(&calls(&session, "c7", "subagent", json!({"name": "scout", "task": "find the loaders"})));
    wired.server_says(&server_notice("subagent.started", json!({"parentSessionId": session, "childSessionId": CHILD})));
    let mut log = chat::ChatLog::default();
    news(&mut wired, &mut log);
    (wired, session, log)
}

/// What the window was told since, kept in its log and returned.
fn news(wired: &mut DshWired, log: &mut chat::ChatLog) -> Vec<chat::Event> {
    let told = wired.heard();
    for event in &told {
        log.apply(event.clone());
    }
    told
}

fn helper_says(wired: &mut DshWired, id: &str, words: &str) {
    wired.server_says(&assistant_says(CHILD, id, words));
}

/// The rows of this kind that are steps of the helper's card, in the order that the window has them, each with its lines.
fn rows_of(log: &chat::ChatLog, kind: &str) -> Vec<String> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::Tool(tool) if tool.kind == kind && tool.parent.as_deref() == Some(CHILD) => Some(
                tool.details
                    .iter()
                    .map(|detail| match detail {
                        chat::Detail::Output(line) => line.clone(),
                        other => format!("{other:?}"),
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            _ => None,
        })
        .collect()
}

/// The place of an item of the log by the id of its call.
fn place_of(log: &chat::ChatLog, id: &str) -> usize {
    log.items.iter().position(|item| matches!(item, chat::Item::Tool(tool) if tool.id == id)).unwrap_or_else(|| panic!("no call {id}: {:?}", log.items))
}

#[test]
fn what_a_helper_says_and_does_is_rows_and_steps_of_its_card_in_the_order_it_did_them() {
    let (mut wired, _, mut log) = with_a_helper();
    wired.server_says(&sdk_event(CHILD, "assistant/message", json!({"message": {"id": "a1", "content": [{"type": "reasoning", "text": "the loaders first"}, {"type": "text", "text": "I will read the loader."}]}})));
    wired.server_says(&calls(CHILD, "cc1", "read", json!({"path": "/work/project/src/load.rs"})));
    wired.server_says(&sdk_event(CHILD, "tool/result", json!({"message": {"toolCallId": "cc1", "isError": false, "content": [{"type": "text", "text": "fn load() {}"}]}})));
    helper_says(&mut wired, "a2", "There is one loader.");
    // The helper's own end of turn is the helper's.
    wired.server_says(&turn_end(CHILD, "completed"));
    let told = news(&mut wired, &mut log);

    assert_eq!(rows_of(&log, HELPER_THOUGHT), ["the loaders first"], "{:?}", log.items);
    assert_eq!(rows_of(&log, HELPER_TEXT)[0], "I will read the loader.", "the words that stood before its call are rows before it");
    let call = log.items.iter().find_map(|item| match item {
        chat::Item::Tool(tool) if tool.id == "cc1" => Some(tool),
        _ => None,
    });
    let call = call.unwrap_or_else(|| panic!("the call of the helper is a step of its card: {:?}", log.items));
    assert_eq!(call.parent.as_deref(), Some(CHILD), "it is a step of the helper's card, not a call of the Thread's own");
    assert_eq!(call.state, chat::ToolState::Done);
    let (thought_at, said_at) = (log.items.iter().position(|item| matches!(item, chat::Item::Tool(tool) if tool.kind == HELPER_THOUGHT)).unwrap(), log.items.iter().position(|item| matches!(item, chat::Item::Tool(tool) if tool.kind == HELPER_TEXT)).unwrap());
    assert!(thought_at < said_at && said_at < place_of(&log, "cc1"), "in the order that the helper did them: {:?}", log.items);

    // None of it is the Thread's own words, and a helper's end of turn is not the Thread's.
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text.contains("loader"))), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Thought { .. })), "{told:?}");
    assert!(dones(&told).is_empty(), "the Thread's turn goes on: {told:?}");
}

#[test]
fn the_last_words_of_a_helper_are_rows_when_its_end_is_told_even_after_the_turn_of_the_thread_is_over() {
    let (mut wired, session, mut log) = with_a_helper();
    wired.server_says(&turn_end(&session, "completed"));
    news(&mut wired, &mut log);
    // A helper that goes on after the turn that began it: its last message comes, and then its end.
    helper_says(&mut wired, "a1", "Two loaders, in load.rs and in main.rs.");
    news(&mut wired, &mut log);
    wired.server_says(&server_notice("subagent.finished", json!({"parentSessionId": session, "childSessionId": CHILD, "status": "ok", "stopReason": "end_turn"})));
    news(&mut wired, &mut log);
    assert_eq!(rows_of(&log, HELPER_TEXT), ["Two loaders, in load.rs and in main.rs."], "{:?}", log.items);
    let sub = log.subagents.iter().find(|sub| sub.id == CHILD).expect("the helper is in the roster");
    assert_eq!(sub.status, crate::acp::plan::AgentStatus::Completed);
}

#[test]
fn the_calls_of_two_helpers_are_the_steps_of_each_card_and_the_words_of_one_are_not_the_other_s() {
    let (mut wired, session, mut log) = with_a_helper();
    wired.server_says(&calls(&session, "c8", "subagent", json!({"name": "reader", "task": "read the tests"})));
    wired.server_says(&server_notice("subagent.started", json!({"parentSessionId": session, "childSessionId": "child-2"})));
    news(&mut wired, &mut log);
    wired.server_says(&assistant_says("child-2", "b1", "the tests are in tests/"));
    wired.server_says(&calls("child-2", "dd1", "grep", json!({"pattern": "fn test"})));
    helper_says(&mut wired, "a1", "the loaders are in src/");
    wired.server_says(&calls(CHILD, "cc1", "read", json!({"path": "/work/project/src/load.rs"})));
    news(&mut wired, &mut log);
    let parent_of = |id: &str| log.items.iter().find_map(|item| match item {
        chat::Item::Tool(tool) if tool.id == id => Some(tool.parent.clone()),
        _ => None,
    });
    assert_eq!(parent_of("dd1"), Some(Some("child-2".to_string())));
    assert_eq!(parent_of("cc1"), Some(Some(CHILD.to_string())));
    let lines_of = |card: &str| -> Vec<String> {
        log.items
            .iter()
            .filter_map(|item| match item {
                chat::Item::Tool(tool) if tool.kind == HELPER_TEXT && tool.parent.as_deref() == Some(card) => Some(format!("{:?}", tool.details)),
                _ => None,
            })
            .collect()
    };
    assert!(lines_of("child-2").iter().all(|rows| rows.contains("tests")) && !lines_of("child-2").is_empty(), "{:?}", lines_of("child-2"));
    assert!(lines_of(CHILD).iter().all(|rows| rows.contains("loaders")) && !lines_of(CHILD).is_empty(), "{:?}", lines_of(CHILD));
}

#[test]
fn a_helper_that_says_a_great_deal_has_a_card_that_is_bounded_and_says_so() {
    let (mut wired, _, mut log) = with_a_helper();
    let message = "a long message of the helper, written to be one that has many lines in it. ".repeat(40);
    for at in 0..400 {
        helper_says(&mut wired, &format!("a{at}"), &message);
        wired.server_says(&calls(CHILD, &format!("cc{at}"), "read", json!({"path": format!("/work/project/f{at}.rs")})));
    }
    news(&mut wired, &mut log);
    let rows = rows_of(&log, HELPER_TEXT).len() + rows_of(&log, chat::HELPER_NOTE).len();
    assert!(rows <= 201, "a helper's card keeps a bound of rows however much it says: {rows}");
    assert!(rows_of(&log, chat::HELPER_NOTE).iter().any(|note| !note.is_empty()), "and it says that the rest is left out: {:?}", rows_of(&log, chat::HELPER_NOTE));
}
