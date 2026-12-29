//! How a card says a call that its agent worded in a way of its own (`VendorAcpQuirks::reword_call`, b5380), from the words that five real agents sent for ONE call of Cursio's `pane_list` (the replay of
//! each whole wire is `acp::trace_tests`, `wire_trace_*_tools`): Droid 1.25.0, Hermes Agent 0.23.2, Antigravity 1.5.14, Gemini CLI 0.68.0 and Grok 1.0.89. Each becomes `mcp__cursio__pane_list`, the shape that
//! the window reads as a tool of a server (`Ran pane_list in cursio`), and a title that is not the agent's way of saying a tool of a server is left alone: `None`, to the byte.

use super::{CallWords, Reworded, VendorId};
use serde_json::{Value, json};

const SAID: &str = "mcp__cursio__pane_list";

fn call<'a>(title: &'a str, meta: Option<&'a Value>, input: Option<&'a Value>) -> CallWords<'a> {
    CallWords { title, kind: "other", meta, input, places: None }
}

fn said(id: VendorId, call: &CallWords<'_>) -> Option<Reworded> {
    id.spec().acp_quirks.reword_call(call)
}

#[test]
fn a_tool_of_a_server_is_said_as_mcp_server_tool_and_a_name_that_could_not_be_told_apart_again_is_none() {
    assert_eq!(Reworded::mcp("cursio", "pane_list"), Some(Reworded { title: SAID.into(), given: None }));
    // A tool may have `__` in its name (the window cuts at the first), a server may not; and an empty name, or a name with a space, is no name of a server or a tool.
    assert_eq!(Reworded::mcp("fs", "read__file").map(|said| said.title), Some("mcp__fs__read__file".to_string()));
    for (server, tool) in [("", "pane_list"), ("cursio", ""), ("my__server", "tool"), ("my server", "tool"), ("cursio", "pane list"), (" ", "x")] {
        assert_eq!(Reworded::mcp(server, tool), None, "{server:?} {tool:?}");
    }
}

#[test]
fn droid_says_the_tool_from_the_meta_of_the_first_frame_of_the_call_and_nothing_else() {
    // The first frame of the real call: title `cursio: Pane list`, `_meta.factory` names the server and the tool exactly.
    let meta = json!({"factory": {"source": "mcp", "server": "cursio", "tool": "pane_list"}});
    assert_eq!(said(VendorId::Droid, &call("cursio: Pane list", Some(&meta), Some(&json!({})))), Some(Reworded::titled(SAID)));
    // The frames that follow have no such `_meta`, and the title is not a name that can be read: nothing is said of them.
    assert_eq!(said(VendorId::Droid, &call("cursio: Pane list", None, None)), None);
    assert_eq!(said(VendorId::Droid, &call("Search tools: cursio___pane_list", None, Some(&json!({"query": "select:cursio___pane_list"})))), None);
    // A source that is no server, and a meta that has the source and not the names.
    for meta in [json!({"factory": {"source": "builtin", "server": "cursio", "tool": "pane_list"}}), json!({"factory": {"source": "mcp"}}), json!({"factory": {"source": "mcp", "server": "cursio"}}), json!({"other": 1})] {
        assert_eq!(said(VendorId::Droid, &call("x", Some(&meta), None)), None, "{meta}");
    }
}

#[test]
fn hermes_says_the_name_that_the_client_sent_and_not_the_agents_own_bookkeeping_for_it() {
    // The title of the real call: the prefix `editor_` and the eight hexadecimal digits are Hermes' own.
    assert_eq!(said(VendorId::Hermes, &call("mcp__editor_cursio_86ff2559__pane_list", None, None)), Some(Reworded::titled(SAID)));
    // A name with an underscore of its own keeps it (the hash is what comes after the LAST one).
    assert_eq!(said(VendorId::Hermes, &call("mcp__editor_my_server_86ff2559__x", None, None)).map(|said| said.title), Some("mcp__my_server__x".to_string()));
    // A server of its own list, a hash that is not eight lower-case digits, no name, and words that are no call of a server are left as they are.
    for title in [
        "mcp__github__search_issues",
        "mcp__editor_cursio_86FF2559__pane_list",
        "mcp__editor_cursio_86ff255__pane_list",
        "mcp__editor_cursio_86ff25590__pane_list",
        "mcp__editor__86ff2559__pane_list",
        "mcp__editor_cursio__pane_list",
        "mcp__editor_cursio_86ff2559__",
        "Read notes.txt \u{2014} 3 total lines",
    ] {
        assert_eq!(said(VendorId::Hermes, &call(title, None, None)), None, "{title:?}");
    }
    // Mended to the new fact: the real title of the call that looks a tool up, which was among the words left as they are, is said as the words after the name of the agent's own tool
    // (`hermes_result_tests` has the cases of it, and the titles that only look like it).
    assert_eq!(said(VendorId::Hermes, &call("tool_describe: Reading tool details \u{b7} 1 tool", None, None)), Some(Reworded::titled("Reading tool details \u{b7} 1 tool")));
}

#[test]
fn antigravity_says_a_tool_of_cursios_own_server_and_gives_no_words_of_what_it_was_given() {
    // The real title; its `rawInput` was `{"toolSummary": "Pane list check"}`, a line of the agent's own about the call.
    let input = json!({"toolSummary": "Pane list check"});
    assert_eq!(said(VendorId::Antigravity, &call("Run mcp_cursio_pane_list", None, Some(&input))), Some(Reworded::titled(SAID).with_given(json!({}))));
    // The server and the tool are joined by one underscore, so only the server that is known can be told from its tool: another server, a title with no tool, and a command are left as they are.
    for title in ["Run mcp_github_search_issues", "Run mcp_cursio_", "Run mcp_cursio", "Run ls -la", "File notes.txt", "mcp_cursio_pane_list", "Run mcp_cursio_pane list"] {
        assert_eq!(said(VendorId::Antigravity, &call(title, None, None)), None, "{title:?}");
    }
}

#[test]
fn gemini_says_the_tool_and_the_server_that_its_title_names() {
    assert_eq!(said(VendorId::Gemini, &call("pane_list (cursio MCP Server)", None, None)), Some(Reworded::titled(SAID)));
    assert_eq!(said(VendorId::Gemini, &call("  pane_list (cursio MCP Server) ", None, None)), Some(Reworded::titled(SAID)));
    // The words of any other title, a tool of Gemini's own, a name with a space in it and a title that only ends alike are left as they are.
    for title in ["read_file", "Read notes.txt", "pane list (cursio MCP Server)", "(cursio MCP Server)", "pane_list ( MCP Server)", "pane_list (cursio MCP Server) now", "pane_list (cursio)"] {
        assert_eq!(said(VendorId::Gemini, &call(title, None, None)), None, "{title:?}");
    }
}

#[test]
fn grok_says_the_tool_that_use_tool_was_given_and_what_it_was_given_for_it() {
    // The first frame of the real call: its title is `use_tool`, and the name is in its input.
    let first = json!({"tool_input": {}, "tool_name": "cursio__pane_list"});
    assert_eq!(said(VendorId::Grok, &call("use_tool", None, Some(&first))), Some(Reworded::titled(SAID).with_given(json!({}))));
    // The update that follows says the same words and a `variant`, and a call that was given something has it as the words after the names.
    let update = json!({"variant": "UseTool", "tool_name": "cursio__pane_list", "tool_input": {"pane": 3}});
    assert_eq!(said(VendorId::Grok, &call("cursio__pane_list", None, Some(&update))), Some(Reworded::titled(SAID).with_given(json!({"pane": 3}))));
    // The first call of the real run was refused for a name that is not `server__tool`: it keeps its words. So do a call with no input, one with no `tool_input` and one of another tool.
    let refused = json!({"tool_input": {}, "tool_name": "pane_list"});
    assert_eq!(said(VendorId::Grok, &call("use_tool", None, Some(&refused))), None);
    assert_eq!(said(VendorId::Grok, &call("use_tool", None, None)), None);
    assert_eq!(said(VendorId::Grok, &call("use_tool", None, Some(&json!({"tool_name": "cursio__pane_list"})))), None);
    assert_eq!(said(VendorId::Grok, &call("read_file", None, Some(&json!({"path": "notes.txt"})))), None);
}

#[test]
fn no_other_card_rewords_the_words_of_the_five_and_a_title_that_is_said_already_is_left_alone() {
    let droid = json!({"factory": {"source": "mcp", "server": "cursio", "tool": "pane_list"}});
    let grok = json!({"tool_input": {}, "tool_name": "cursio__pane_list"});
    for id in VendorId::ALL {
        if matches!(id, VendorId::Droid | VendorId::Hermes | VendorId::Antigravity | VendorId::Gemini | VendorId::Grok) {
            continue;
        }
        for (title, meta, input) in [
            ("cursio: Pane list", Some(&droid), None),
            ("mcp__editor_cursio_86ff2559__pane_list", None, None),
            ("Run mcp_cursio_pane_list", None, None),
            ("pane_list (cursio MCP Server)", None, None),
            ("use_tool", None, Some(&grok)),
        ] {
            assert_eq!(said(id, &call(title, meta, input)), None, "{}: {title:?}", id.spec().key);
        }
    }
    // The title that the five end up with is the one that Claude Code and omp already say, so no card says it again.
    for id in VendorId::ALL {
        assert_eq!(said(id, &call(SAID, None, None)), None, "{}", id.spec().key);
    }
}

// ---- a read whose title names no file (b5377) -----------------------------------------------------------------------------

const PLACES: &str = r#"{"locations": [{"path": "/work/project/notes.txt"}]}"#;

fn read<'a>(title: &'a str, places: Option<&'a Value>, input: Option<&'a Value>) -> CallWords<'a> {
    CallWords { title, kind: "read", meta: None, input, places }
}

#[test]
fn devin_says_a_read_whose_title_names_no_file_from_the_file_that_the_call_named() {
    let (places, given): (Value, Value) = (serde_json::from_str(PLACES).unwrap(), json!({"file_path": "/work/project/notes.txt"}));
    let said_as = Some(Reworded::titled("Read /work/project/notes.txt"));
    // The real read: the title `Read file`, the place and the argument. Either of the two is enough, and the place is the first to be asked.
    for (places, input) in [(Some(&places), Some(&given)), (Some(&places), None), (None, Some(&given))] {
        for title in ["Read file", "read file", "file", " Read file ", ""] {
            assert_eq!(said(VendorId::Devin, &read(title, places, input)), said_as, "{title:?} {places:?} {input:?}");
        }
    }
    // A title that names a file, a call that is no read, a read that named no file, and a path that is no name of a file are left as they were said.
    assert_eq!(said(VendorId::Devin, &read("Read notes.txt", Some(&places), None)), None);
    assert_eq!(said(VendorId::Devin, &CallWords { kind: "other", ..read("Read file", Some(&places), None) }), None);
    assert_eq!(said(VendorId::Devin, &read("Read file", None, None)), None);
    assert_eq!(said(VendorId::Devin, &read("Read file", Some(&json!({"locations": []})), Some(&json!({"file_path": " "})))), None);
    assert_eq!(said(VendorId::Devin, &read("Read file", None, Some(&json!({"file_path": "a.txt\nb.txt"})))), None);
}

#[test]
fn antigravity_says_a_read_from_the_file_that_the_call_named_and_from_its_name_where_it_named_none() {
    let (places, given): (Value, Value) = (serde_json::from_str(PLACES).unwrap(), json!({"Path": "/work/project/notes.txt"}));
    let said_as = Some(Reworded::titled("Read /work/project/notes.txt"));
    assert_eq!(said(VendorId::Antigravity, &read("File notes.txt", Some(&places), Some(&given))), said_as);
    assert_eq!(said(VendorId::Antigravity, &read("File notes.txt", None, Some(&given))), said_as);
    assert_eq!(said(VendorId::Antigravity, &read("File notes.txt", None, None)), Some(Reworded::titled("Read notes.txt")));
    // Only a read or a write: the same words on a call of another kind, a title that is no `File` and a name, and the word alone are left as they were said. (Mended to the new fact: the
    // same words on a write are said as an edit of the file now, `antigravity_file_rows_tests`; this line said that they were left as they came.)
    assert_eq!(said(VendorId::Antigravity, &CallWords { kind: "other", ..read("File notes.txt", Some(&places), None) }), None);
    assert_eq!(said(VendorId::Antigravity, &CallWords { kind: "edit", ..read("File notes.txt", Some(&places), None) }), Some(Reworded::titled("Edit /work/project/notes.txt")));
    for title in ["Read notes.txt", "File", "Files notes.txt", "file notes.txt"] {
        assert_eq!(said(VendorId::Antigravity, &read(title, Some(&places), None)), None, "{title:?}");
    }
}

#[test]
fn gemini_says_a_read_from_the_place_when_its_title_is_only_the_name_of_that_file() {
    let places: Value = serde_json::from_str(PLACES).unwrap();
    assert_eq!(said(VendorId::Gemini, &read("notes.txt", Some(&places), None)), Some(Reworded::titled("Read /work/project/notes.txt")));
    assert_eq!(said(VendorId::Gemini, &read(" notes.txt ", Some(&places), None)), Some(Reworded::titled("Read /work/project/notes.txt")));
    let spaced = json!({"locations": [{"path": "/work/project/my notes.txt"}]});
    assert_eq!(said(VendorId::Gemini, &read("my notes.txt", Some(&spaced), None)), Some(Reworded::titled("Read /work/project/my notes.txt")));
    // A title that is not the name of the file that the call named (another file, a sentence), a read that named no file, and a title that names a folder with the file are left as they were said.
    for (title, places) in [("other.txt", Some(&places)), ("Read notes.txt", Some(&places)), ("src/notes.txt", Some(&places)), ("notes.txt", None)] {
        assert_eq!(said(VendorId::Gemini, &read(title, places, None)), None, "{title:?}");
    }
    assert_eq!(said(VendorId::Gemini, &read("notes.txt", Some(&json!({"locations": [{"path": ""}]})), None)), None);
}

#[test]
fn hermes_says_a_read_from_the_file_that_the_call_named_and_from_the_name_after_the_colon_where_it_named_none() {
    // The real call: `read_file: notes.txt`, kind `read`, and the file in `locations` as the relative name that the tool was given.
    let relative = json!({"locations": [{"path": "notes.txt"}]});
    let places: Value = serde_json::from_str(PLACES).unwrap();
    assert_eq!(said(VendorId::Hermes, &read("read_file: notes.txt", Some(&relative), None)), Some(Reworded::titled("Read notes.txt")));
    assert_eq!(said(VendorId::Hermes, &read("read_file: notes.txt", Some(&places), None)), Some(Reworded::titled("Read /work/project/notes.txt")));
    assert_eq!(said(VendorId::Hermes, &read("read_file: notes.txt", None, None)), Some(Reworded::titled("Read notes.txt")));
    assert_eq!(said(VendorId::Hermes, &read("  read_file:   my notes.txt ", None, None)), Some(Reworded::titled("Read my notes.txt")));
    // The words of a call that is no read of a file by that tool, a title with no name after the colon, and the other words of Hermes are left as they were said.
    assert_eq!(said(VendorId::Hermes, &CallWords { kind: "other", ..read("read_file: notes.txt", Some(&relative), None) }), None);
    for title in ["read_file", "read_file:", "read_file:   ", "Read notes.txt", "search_files: notes", "terminal: ls", "mcp_read_file: notes.txt"] {
        assert_eq!(said(VendorId::Hermes, &read(title, None, None)), None, "{title:?}");
    }
}

#[test]
fn a_read_that_a_card_does_not_say_is_left_alone_by_every_card_that_has_no_such_words() {
    let places: Value = serde_json::from_str(PLACES).unwrap();
    for id in VendorId::ALL {
        if matches!(id, VendorId::Devin | VendorId::Antigravity | VendorId::Gemini) {
            continue;
        }
        for title in ["Read file", "File notes.txt", "notes.txt", "Read notes.txt"] {
            assert_eq!(said(id, &read(title, Some(&places), None)), None, "{}: {title:?}", id.spec().key);
        }
        // The title of Hermes's own tool is its card's, and no other card says it.
        if id != VendorId::Hermes {
            assert_eq!(said(id, &read("read_file: notes.txt", Some(&places), None)), None, "{}", id.spec().key);
        }
    }
}
