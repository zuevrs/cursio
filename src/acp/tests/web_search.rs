//! A search of the web is a call of its own kind, `web_search` (`activity::WEB_SEARCH`), and no page fetched: the agents give it the kind `fetch` that
//! a page fetched has too, so its row said `Fetched` and showed the query as if it were an address. What tells the two apart is the name of the tool
//! (Claude Code `WebSearch`, Codex `web_search`, OpenCode `websearch`, Gemini `google_web_search`) or the words of the title, and only for the kinds
//! that a search of the web can come under; a command, a read or an edit that says `web search` somewhere is what its kind says.

use super::hostile::at_work;
use super::*;

/// The kind that the window is told for a call that began with this update.
fn kind_of(update: Value) -> String {
    let mut talk = at_work();
    talk.update(update);
    talk.heard()
        .into_iter()
        .find_map(|event| match event {
            chat::Event::ToolBegan { kind, .. } => Some(kind),
            _ => None,
        })
        .expect("the window is told that the call began")
}

/// A call as an agent tells it, with the name of its tool in the meta where the agent says one (Claude Code does).
fn tool(title: &str, kind: &str, name: Option<&str>) -> Value {
    let mut update = call("w1", title, kind, "pending");
    if let Some(name) = name {
        update["_meta"] = json!({"claudeCode": {"toolName": name}});
    }
    update
}

#[test]
fn a_search_of_the_web_is_a_kind_of_its_own_in_the_words_of_each_agent_and_a_page_fetched_stays_a_fetch() {
    // Claude Code: the title is the query, the kind is `fetch`, the name of the tool is in the meta.
    assert_eq!(kind_of(tool("\"rust gpui table layout\"", "fetch", Some("WebSearch"))), "web_search");
    // Codex words it `Web search: ...`, Gemini `Searching the web for: ...` (under the kind `search`), OpenCode names its tool, and so does Gemini's.
    assert_eq!(kind_of(tool("Web search: rust gpui table layout", "fetch", None)), "web_search");
    assert_eq!(kind_of(tool("Searching the web for: \"rust gpui\"", "search", None)), "web_search");
    assert_eq!(kind_of(tool("websearch", "other", None)), "web_search");
    assert_eq!(kind_of(tool("google_web_search", "fetch", None)), "web_search");
    // What is fetched is fetched, whoever words it.
    assert_eq!(kind_of(tool("Fetch https://example.com/docs", "fetch", Some("WebFetch"))), "fetch");
    assert_eq!(kind_of(tool("https://example.com/docs", "fetch", None)), "fetch");
    assert_eq!(kind_of(tool("webfetch", "other", None)), "fetch");
    // The words are near and the call is another: a search of files, a command and a read keep their kinds.
    assert_eq!(kind_of(tool("Searching for TODO", "search", None)), "search");
    assert_eq!(kind_of(tool("echo web search", "execute", None)), "execute");
    assert_eq!(kind_of(tool("Read web_search.rs", "read", None)), "read");
    assert_eq!(kind_of(tool("Web search settings", "edit", None)), "edit");
}

#[test]
fn omp_names_a_search_of_the_web_as_the_kind_of_one_and_still_a_fetch_as_a_fetch() {
    use crate::acp::omp_rpc::tool_kind;
    assert_eq!(tool_kind("web_search"), "web_search");
    assert_eq!(tool_kind("fetch"), "fetch");
    assert_eq!(tool_kind("render_mermaid"), "fetch");
    assert_eq!(tool_kind("grep"), "search");
}

#[test]
fn a_kind_that_was_told_is_told_again_as_it_was_and_a_title_of_a_megabyte_does_not_hold_the_engine() {
    // The call is told again as it goes on (its output, its end) and the kind stays what it was said to be.
    let mut talk = at_work();
    talk.update(tool("\"rust gpui\"", "fetch", Some("WebSearch")));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "w1", "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": "Links: []"}}]}));
    let mut log = chat::ChatLog::default();
    super::hostile::thread_of(&mut talk, &mut log);
    let kinds: Vec<&str> = log.items.iter().filter_map(|item| if let chat::Item::Tool(tool) = item { Some(tool.kind.as_str()) } else { None }).collect();
    assert_eq!(kinds, ["web_search"]);
    // A title of a megabyte of the one phrase is read once and is one call, whatever it says.
    let started = std::time::Instant::now();
    assert_eq!(kind_of(tool(&"web search ".repeat(100_000), "fetch", None)), "web_search");
    assert_eq!(kind_of(tool(&"x".repeat(1_000_000), "fetch", None)), "fetch");
    assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "{:?}", started.elapsed());
}
