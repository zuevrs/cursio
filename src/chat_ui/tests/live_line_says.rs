//! What the line says where it said `Thinking` with no title, the raw name of a tool, or `Working` (`build328`, his A949a: Cursor's line says what the agent does next, and not a bare
//! `Working`): the title of a thought beside `Thinking`, the kind of a helper that works, and the calls of each agent that had no verb of their own. All of it is data over the items
//! of a Thread, with no window. The window's drawing of the line is `window_tests::live_line`; what the rows of the Thread say of the same calls is `chat_tools` and is not touched.

use super::waits_for_person::thread_of;
use crate::chat::{Event, Item, Tool, ToolState};
use crate::chat_ui::live_line::{Facts, doing_of, words};

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

/// A call that goes on, as an engine tells it: its kind, its title (the name of the tool where the agent says nothing more) and the kind of helper where it is one.
fn call(kind: &str, title: &str, agent: Option<&str>) -> Item {
    Item::Tool(Tool {
        id: "c1".into(),
        title: title.into(),
        kind: kind.into(),
        state: ToolState::Running,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: agent.map(str::to_string),
        args: None,
    })
}

/// What the line says while `last` goes on in a turn that the person began.
fn says(last: Item) -> Option<String> {
    doing_of(&[user(), last]).map(|doing| doing.trim().to_string())
}

/// What the line says of a call of `kind` and `title`.
fn call_says(kind: &str, title: &str) -> String {
    says(call(kind, title, None)).unwrap_or_default()
}

fn thought(text: &str) -> Option<String> {
    doing_of(&[user(), Item::Thought(text.into())])
}

// ---- 1. the title of a thought ----------------------------------------------------------------------------------------------------

#[test]
fn a_thought_that_has_a_title_is_said_with_it_after_thinking() {
    // The title is the object after the verb, as `Reading src/main.rs` is, and it is the very words of the thought's own row while it grows (`rows::thought_words`).
    let titled = thought("**Mapping the loader**\n\nI should read the parser first.");
    assert_eq!(titled.as_deref(), Some("Thinking \u{b7} Mapping the loader"));
    assert_eq!(titled.as_deref(), Some(crate::chat_ui::rows::thought_words(true, None, Some("Mapping the loader")).as_str()), "the row and the line say it one way");
    let line = words(true, titled.as_deref(), 3).unwrap();
    assert_eq!((line.verb.as_str(), line.rest.as_str()), ("Thinking", "\u{b7} Mapping the loader"));
    // The latest title is the one that stands while the thought grows, and a heading is a title too.
    assert_eq!(thought("**Mapping the loader**\n\nbody\n\n**Reading the parser**\n\nmore").as_deref(), Some("Thinking \u{b7} Reading the parser"));
    assert_eq!(thought("# Checking the cache\n\nbody\n").as_deref(), Some("Thinking \u{b7} Checking the cache"));
    // A title that is not closed yet is no title, and a thought that names nothing is `Thinking` alone, as it was.
    for plain in ["**Mapping the lo", "hm", "", "**  **", "a ** b"] {
        assert_eq!(thought(plain).as_deref(), Some("Thinking"), "{plain:?}");
    }
}

#[test]
fn a_long_title_is_cut_where_the_row_cuts_it_and_never_runs_the_line_over() {
    let said = thought(&format!("**{}**", "w".repeat(400))).unwrap();
    assert_eq!(said, format!("Thinking \u{b7} {}\u{2026}", "w".repeat(48)));
    let line = words(true, Some(&said), 3).unwrap();
    assert_eq!((line.verb.as_str(), line.rest.chars().count()), ("Thinking", 2 + 48 + 1));
}

#[test]
fn a_thought_that_waits_for_the_person_keeps_thinking_alone_for_the_notice_of_the_wait_says_it_in_full() {
    // Codex titles the thought with the wait itself (`Waiting for your response`), which the notice of the wait says after twenty seconds with what to do: the title is not
    // said beside `Thinking` too, so that a narrow pane keeps its room for the notice.
    let waiting = |who: &str, text: &str| crate::chat_ui::live_line::facts(&thread_of(who, vec![Event::Thought { text: text.into() }]), false, None).expect("an agent at work has facts");
    let told = waiting("Codex", "**Waiting for your response**");
    assert!(told.waits, "{told:?}");
    assert_eq!(told.doing.as_deref(), Some("Thinking"));
    // A thought of the same agent that does not wait, and the same title in a thought of an agent that is not said to wait on it, are titles.
    assert_eq!(waiting("Codex", "**Checking the folder**").doing.as_deref(), Some("Thinking \u{b7} Checking the folder"));
    let other = waiting("Claude", "**Waiting for your response**");
    assert!(!other.waits);
    assert_eq!(other.doing.as_deref(), Some("Thinking \u{b7} Waiting for your response"));
}

// ---- 3. `Wrapping up` ------------------------------------------------------------------------------------------------------------

#[test]
fn nothing_says_wrapping_up_because_no_engine_says_that_the_agent_is_done_before_its_turn_ends() {
    // An engine tells that a turn is over once: the stop reason of the prompt (`turn_ended` of the ACP engine), `agent_end` of omp's RPC and `turn/completed` of Codex's bridge, and each of
    // them is the `Done` that takes the line away in the very frame in which it comes. There is no moment in which the agent has said that it is done and the Thread still waits for
    // its words, so the last row being the result of a call (what a guess would take for the end) is `Planning next moves`, and no word is made up for the rest.
    let finished = [user(), match call("execute", "cargo test", None) {
        Item::Tool(tool) => Item::Tool(Tool { state: ToolState::Done, ..tool }),
        other => other,
    }];
    assert_eq!(doing_of(&finished).as_deref(), Some("Planning next moves"));
    for state in [ToolState::Done, ToolState::Failed, ToolState::Stopped] {
        let items = [user(), match call("edit", "Edit src/main.rs", None) {
            Item::Tool(tool) => Item::Tool(Tool { state, ..tool }),
            other => other,
        }];
        let said = doing_of(&items);
        assert_ne!(said.as_deref(), Some("Wrapping up"), "{state:?}");
    }
}
