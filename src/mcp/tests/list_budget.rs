//! How many bytes the lists of tools that `cursio mcp` serves may hold (I02, C96). On 2026-11-05 a real Claude Code started with `--tools all` took
//! the whole list of 56 tools, 51,765 bytes of `tools/list`, into its first turn with no tool search, and `panes` (19 tools, 20,227 bytes) and
//! `read` (18 tools, 14,423) are the lists that most helpers get. A list is paid for in every turn of every agent that holds it, and an agent that
//! defers an MCP server's tools behind a tool search finds a tool late when the list is long. So each level has a line that its list may not pass; the
//! lines stand a little above what the lists were, so that a few words may be added and a whole tool may not, without somebody saying so.
//! After b855 (one sentence of where a tool works, on every tool that takes `project`) and b860 (the longer words of `agent_list`) the three lists
//! measure 52,875, 20,293 and 15,065 bytes, against the 51,765, 20,227 and 14,423 of 2026-11-05: they are inside the lines, so no line was moved.

use super::*;

/// What the list of `--tools all` may hold, in the bytes of the JSON of its tools (51,765 when it was measured, 52,875 after b855 and b860; 56 tools).
/// MOVED from 56,000 to 56,500 in r191, on purpose: fix209 (`prompt` is the first turn of `agent_start`, and several helpers are waited for by ONE `pane_wait`) and
/// build150 (`agent_start` takes a `profile`) each stayed inside the old line alone, and together they are 56,191 bytes in 58 tools. The 500 buys those words, which
/// say how an agent that runs the calls of one message one after another (omp) is to hand work to helpers; it is no room for a tool.
const ALL: usize = 56_500;
/// What the list of `--tools panes` may hold (20,227 when it was measured, 20,293 after b855 and b860; 19 tools).
const PANES: usize = 24_000;
/// What the list of `--tools read` may hold (14,423 when it was measured, 15,065 after b855 and b860; 18 tools).
const READ: usize = 17_000;

/// What a level of `--tools` serves, built the way `tools/list` does it: how many tools, and the bytes of their JSON as the client is sent it.
fn served(level: &str) -> (usize, usize) {
    let options = Options::parse(&["--tools".to_string(), level.to_string()]).expect("a level of --tools");
    let server = Server::new(&options, Box::new(NoRunner));
    let answer = server.answer(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}), &Cancel::default()).expect("tools/list is answered");
    let tools = answer["result"]["tools"].as_array().expect("a list of tools");
    (tools.len(), serde_json::to_string(tools).expect("tools are JSON").len())
}

/// The list of `level` is no bigger than `most`, in words that say what the line protects and where it is moved.
fn within(level: &str, most: usize) {
    let (tools, bytes) = served(level);
    assert!(tools >= 10, "`--tools {level}` served {tools} tools: the test is not looking at a list");
    assert!(
        bytes <= most,
        "`cursio mcp --tools {level}` serves {tools} tools in {bytes} bytes, past the {most} that this test allows. The line protects the agents that hold \
         the whole list in every turn (Claude Code did, with no tool search first) and the ones that put the tools behind a tool search and so find \
         them late: a tool or a long text added to the list costs each of them. First make the words of the tools shorter. A line is moved HERE, in \
         `{}` (`ALL`, `PANES`, `READ`), on purpose and with a line in the commit that says what the new bytes buy; never to make a red go away.",
        file!()
    );
}

#[test]
fn the_list_of_every_tool_is_not_more_than_56500_bytes() {
    within("all", ALL);
}

#[test]
fn the_list_of_the_pane_tools_is_not_more_than_24000_bytes() {
    within("panes", PANES);
}

#[test]
fn the_list_of_the_tools_that_only_read_is_not_more_than_17000_bytes() {
    within("read", READ);
}

#[test]
fn a_shorter_level_is_never_the_bigger_list() {
    let (every, panes, read) = (served("all"), served("panes"), served("read"));
    assert!(every.0 > panes.0 && every.0 > read.0, "`all` has the most tools: {every:?} {panes:?} {read:?}");
    assert!(every.1 > panes.1 && every.1 > read.1, "`all` is the biggest list: {every:?} {panes:?} {read:?}");
}

/// b881: one tool's text may not pass `MOST_ABOUT`, and three stood AT it (`tab_open` 697, `thread_read` 695, `worktree_new` 695), so the next clause that any of them
/// needed failed that pin and the quick mend was to loosen it. A sentence that only explains ONE argument now stands in that argument's own text, where an agent reads
/// it as it fills the argument in, and the three have room for a clause again. `agent_start` alone stands at the line, on purpose (`MOST_ABOUT` says why).
#[test]
fn the_tools_that_stood_at_the_line_have_room_for_a_clause_and_say_what_moved_in_the_argument_it_explains() {
    // About the size of the sentence that a change of a tool's text adds: `Changes nothing.` and a few words more.
    const ROOM: usize = 40;
    let tools = all_tools(&Options::default());
    for (name, arg, moved) in [("tab_open", "focus", "agents_may_focus"), ("thread_read", "tail", "40 at most"), ("worktree_new", "setup", ".cursio/worktree.toml")] {
        let tool = tools.iter().find(|tool| tool.name == name).unwrap_or_else(|| panic!("{name} is a tool"));
        let spare = MOST_ABOUT.saturating_sub(tool.about.len());
        assert!(spare >= ROOM, "{name} is {} bytes: {spare} of the {MOST_ABOUT} to spare, and a clause needs {ROOM}. Move the sentence that explains one argument into that argument's text", tool.about.len());
        let schema = tool.listed();
        let words = schema["inputSchema"]["properties"][arg]["description"].as_str().unwrap_or_default();
        assert!(words.contains(moved), "`{arg}` of {name} does not say `{moved}`, which the tool's text no longer does: {words}");
    }
}
