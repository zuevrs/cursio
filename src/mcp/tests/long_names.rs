//! A plugin tool with a long name through the server (fix139, b421): listed short, called by the short name, and run by the plugin host under
//! the full one. The rule of the names is `tool_names.rs` and has its own tests; these are the three places of the server that it touches:
//! `tools/list`, `tools/call`, and the read-only server's refusal.

use super::*;
use crate::plugin_proto::{PluginListedTool, ToolCallResult};

/// A plugin tool whose full MCP name is `mcp_name`.
fn tool(mcp_name: &str, readonly: bool) -> PluginListedTool {
    PluginListedTool {
        plugin_id: "demo".to_string(),
        plugin_name: "Demo Plugin".to_string(),
        tool_name: "a tool".to_string(),
        mcp_name: mcp_name.to_string(),
        description: "Does a thing.".to_string(),
        input_schema: json!({"type": "object", "properties": {}}),
        readonly,
        timeout_ms: 5000,
    }
}

/// A plugin host that lists `tools` and writes down the names it is called by.
struct Host {
    tools: Mutex<Vec<PluginListedTool>>,
    called: Mutex<Vec<String>>,
}

impl Runner for Arc<Host> {
    fn run(&self, _: &Call, _: &Cancel) -> Outcome {
        outcome(0, "", "")
    }

    fn plugin_tools(&self) -> Vec<PluginListedTool> {
        locked(&self.tools).clone()
    }

    fn call_plugin_tool(&self, full_name: &str, _: Value) -> Result<ToolCallResult, String> {
        locked(&self.called).push(full_name.to_string());
        if locked(&self.tools).iter().any(|tool| tool.mcp_name == full_name) {
            Ok(ToolCallResult::text(format!("ran {full_name}"), false))
        } else {
            Err("plugin demo is not running".to_string())
        }
    }
}

/// `len` letters from a plugin tool's start: the first sixty are the same for every name this makes, and the end tells them apart.
fn long(len: usize, end: &str) -> String {
    format!("plugin_demo_{}{end}", "w".repeat(len - "plugin_demo_".len() - end.len()))
}

/// The names that the server lists plugin tools under, in the order of the list.
fn listed_plugin_names(server: &Server) -> Vec<String> {
    let listed = ask(server, json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})).expect("an answer");
    listed["result"]["tools"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .filter(|name| name.starts_with("plugin_"))
        .map(str::to_string)
        .collect()
}

#[test]
fn a_long_plugin_tool_is_listed_short_called_by_that_name_and_run_by_the_host_under_its_full_name() {
    let (one, two, fits) = (long(70, "_alpha"), long(70, "_beta"), "plugin_demo_greet".to_string());
    assert_eq!(one[..60], two[..60]);
    let host = Arc::new(Host { tools: Mutex::new(vec![tool(&one, true), tool(&two, false), tool(&fits, true)]), called: Mutex::new(Vec::new()) });
    let server = Server::new(&Options::default(), Box::new(Arc::clone(&host))).in_pane(None);

    let names = listed_plugin_names(&server);
    assert_eq!(names.len(), 3, "{names:?}");
    assert!(names.iter().all(|name| name.chars().count() <= 51), "every listed name is short enough to take a prefix of 13: {names:?}");
    assert_eq!(names[2], fits, "a name that fits is not changed");
    assert!(names[0] != one && names[1] != two && names[0] != names[1], "the two long names are two other names: {names:?}");

    // Called by the listed name, each reaches the host under the full name of its own.
    for (listed, full) in [(&names[0], &one), (&names[1], &two)] {
        let answer = call_tool(&server, listed, json!({}));
        assert_eq!(answer["result"]["isError"], false, "{answer}");
        assert_eq!(text_of(&answer), format!("ran {full}"));
    }
    // The name that fits goes as it always did, and so does a call by a full long name that an agent already knows.
    assert_eq!(text_of(&call_tool(&server, &fits, json!({}))), format!("ran {fits}"));
    assert_eq!(text_of(&call_tool(&server, &one, json!({}))), format!("ran {one}"));
    assert_eq!(*locked(&host.called), vec![one.clone(), two.clone(), fits, one]);
}

#[test]
fn a_read_only_server_neither_lists_nor_runs_a_long_tool_that_touches_what_it_is_called_by_its_short_name() {
    let (reads, touches) = (long(72, "_reads"), long(72, "_touches"));
    let host = Arc::new(Host { tools: Mutex::new(vec![tool(&reads, true), tool(&touches, false)]), called: Mutex::new(Vec::new()) });
    let options = Options::parse(&words(&["--read-only"])).unwrap();
    let server = Server::new(&options, Box::new(Arc::clone(&host))).in_pane(None);
    let names = listed_plugin_names(&server);
    assert_eq!(names.len(), 1, "only the tool that looks is listed: {names:?}");
    let touching = tool_names::listed(&[&reads, &touches], &[])[1].clone();
    assert_ne!(names[0], touching);
    let answer = call_tool(&server, &touching, json!({}));
    assert_eq!(answer["error"]["code"], -32602, "{answer}");
    assert!(answer["error"]["message"].as_str().unwrap().contains("read-only"), "{answer}");
    assert_eq!(text_of(&call_tool(&server, &names[0], json!({}))), format!("ran {reads}"), "and the one that looks runs");
    assert_eq!(*locked(&host.called), vec![reads], "the host was never asked to run the one that touches");
}

#[test]
fn a_name_that_looks_like_a_short_form_and_is_none_goes_to_the_host_as_it_was_said() {
    let host = Arc::new(Host { tools: Mutex::new(vec![tool("plugin_demo_greet", true)]), called: Mutex::new(Vec::new()) });
    let server = Server::new(&Options::default(), Box::new(Arc::clone(&host))).in_pane(None);
    let answer = call_tool(&server, "plugin_other_deadbeef", json!({}));
    assert_eq!(answer["result"]["isError"], true, "{answer}");
    assert!(text_of(&answer).starts_with("plugin_other_deadbeef: "), "{}", text_of(&answer));
    assert_eq!(*locked(&host.called), vec!["plugin_other_deadbeef".to_string()], "the host is told the name as it was said, and answers for it");
}

#[test]
fn the_change_of_the_list_is_told_by_the_full_names_and_a_tool_keeps_its_listed_name_when_another_comes() {
    let (one, two) = (long(70, "_alpha"), long(70, "_beta"));
    let host = Arc::new(Host { tools: Mutex::new(vec![tool(&one, true)]), called: Mutex::new(Vec::new()) });
    let server = Server::new(&Options::default(), Box::new(Arc::clone(&host))).in_pane(None);
    let before = listed_plugin_names(&server);
    assert!(!server.check_plugin_tools_changed(), "nothing changed since the list was asked for");
    locked(&host.tools).push(tool(&two, true));
    assert!(server.check_plugin_tools_changed(), "a tool came: the agent is told that the list changed");
    assert!(!server.check_plugin_tools_changed(), "and only once");
    let after = listed_plugin_names(&server);
    assert_eq!(after[0], before[0], "a tool keeps its listed name when another comes: {before:?} then {after:?}");
    assert_ne!(after[1], after[0]);
}
