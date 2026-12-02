//! The title that a tool of a server is told with, when the adapter of Claude Code words it as the two names: `github: create_issue` (from its 0.109.1 preview 2), with the
//! programmatic name, `mcp__github__create_issue`, only in `_meta.claudeCode.toolName`. The window reads the server of a call from the title it is told (`chat_tools::server_of`:
//! `mcp__server__tool`, or Codex's `Tool: server/tool`) and never from `_meta`, so where the adapter's title is the two names that the name itself says, what is told is the name, as it
//! was with the title the adapter said before: the row says the tool and the server (`Ran search_issues in github`), the live line says `Running` them, and Cursio's own question tool is the question it is. A title
//! with a colon in it that is not that (omp's `bash: cargo test`) is a plain title and is not read as a server and a tool.

use super::*;

/// What the adapter of Claude Code says of a call of a tool of a server: the title it gives, the name in `_meta` and what it was given.
fn claude_call(id: &str, title: &str, tool: &str, input: Value) -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": title, "kind": "other", "status": "in_progress", "rawInput": input, "_meta": {"claudeCode": {"toolName": tool}}})
}

/// The titles that a window is told for the calls, in the order they are told (`Began`, and `Info` where a call is told again), and the arguments that were last told.
fn told_by(transcript: &mut Transcript, updates: &[Value]) -> (Vec<String>, Option<String>) {
    let (mut titles, mut args) = (Vec::new(), None);
    for update in updates {
        for draw in transcript.tool_call(update) {
            if let Draw::Began { title, args: said, .. } | Draw::Info { title, args: said, .. } = draw {
                titles.push(title);
                args = said.or(args);
            }
        }
    }
    (titles, args)
}

#[test]
fn a_tool_of_a_server_that_is_titled_as_its_two_names_is_told_by_its_programmatic_name() {
    let given = json!({"title": "A tool row does not say its exit code", "repo": "cursio/cursio"});
    let (titles, args) = told_by(&mut Transcript::default(), &[claude_call("m1", "github: create_issue", "mcp__github__create_issue", given)]);
    assert_eq!(titles, ["mcp__github__create_issue"]);
    assert_eq!(args.as_deref(), Some("title: A tool row does not say its exit code, repo: cursio/cursio"), "what it was given is told as it is for any tool of a server");
}

#[test]
fn a_server_with_underscores_and_a_tool_with_two_of_them_are_split_where_the_window_splits_them() {
    // The window cuts `mcp__server__tool` at the first `__`: the title that is the two names is made of the same two.
    let (titles, _) = told_by(&mut Transcript::default(), &[claude_call("m1", "plugin_github_github: list__open_issues", "mcp__plugin_github_github__list__open_issues", json!({}))]);
    assert_eq!(titles, ["mcp__plugin_github_github__list__open_issues"]);
}

#[test]
fn the_title_that_is_said_again_in_a_later_update_does_not_bring_the_other_wording_back() {
    let again = json!({"sessionUpdate": "tool_call_update", "toolCallId": "m1", "title": "github: create_issue", "status": "in_progress", "rawInput": {"title": "Fix it"}});
    let (titles, args) = told_by(&mut Transcript::default(), &[claude_call("m1", "github: create_issue", "mcp__github__create_issue", json!({})), again]);
    assert!(titles.len() >= 2 && titles.iter().all(|title| title == "mcp__github__create_issue"), "{titles:?}");
    assert_eq!(args.as_deref(), Some("title: Fix it"));
}

#[test]
fn the_title_that_the_adapter_said_before_is_told_as_it_was() {
    let call = claude_call("m2", "mcp__github__search_issues", "mcp__github__search_issues", json!({"query": "is:open"}));
    let (titles, args) = told_by(&mut Transcript::default(), &[call]);
    assert_eq!(titles, ["mcp__github__search_issues"]);
    assert_eq!(args.as_deref(), Some("query: is:open"));
}

#[test]
fn a_title_that_is_not_the_two_names_of_the_tool_is_kept_as_the_agent_said_it() {
    // A phrase of the agent's own, two names that are not the tool's, and a name that is no tool of a server: only the title that the name says is put back to it.
    for (title, tool) in [
        ("Create an issue in cursio/cursio", "mcp__github__create_issue"),
        ("github: something else", "mcp__github__create_issue"),
        ("gitlab: create_issue", "mcp__github__create_issue"),
        ("github: create_issue", "create_issue"),
        ("github: create_issue", "mcp__github"),
    ] {
        let (titles, _) = told_by(&mut Transcript::default(), &[claude_call("m1", title, tool, json!({}))]);
        assert_eq!(titles, [title], "{tool}");
    }
}

#[test]
fn omps_title_with_a_colon_in_it_stays_a_plain_title() {
    let omp = json!({"sessionUpdate": "tool_call", "toolCallId": "o1", "title": "bash: cargo test", "kind": "execute", "status": "in_progress", "rawInput": {"command": "cargo test"}});
    let (titles, args) = told_by(&mut Transcript::default(), &[omp]);
    assert_eq!(titles, ["bash: cargo test"]);
    assert_eq!(args, None, "a command is no tool of a server");
}

#[cfg(feature = "gui")]
#[test]
fn what_is_told_is_what_the_window_reads_as_a_server_and_a_tool() {
    let own = claude_call("q1", "cursio: ask_user_question", "mcp__cursio__ask_user_question", json!({"questions": []}));
    let other = claude_call("m1", "github: create_issue", "mcp__github__create_issue", json!({}));
    let plain = json!({"sessionUpdate": "tool_call", "toolCallId": "o1", "title": "bash: cargo test", "kind": "execute", "status": "in_progress", "rawInput": {"command": "cargo test"}});
    let (titles, _) = told_by(&mut Transcript::default(), &[own, other, plain]);
    let read: Vec<_> = titles.iter().map(|title| crate::chat_tools::server_of(title)).collect();
    assert_eq!(
        read,
        [
            Some((crate::mcp_setup::NAME.to_string(), crate::mcp::ask::NAME.to_string())),
            Some(("github".to_string(), "create_issue".to_string())),
            None,
        ],
        "{titles:?}"
    );
}
