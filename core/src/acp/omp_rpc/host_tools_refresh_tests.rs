//! The tools that omp is told of while a session goes on. omp takes its host tools only from what it is told, and a server of Cursio's own changes what it lists while a session goes on (a plugin that
//! was switched on or off, and the window that the person lends to a Thread or takes back, which a server lists only while it is lent), so the bridge asks the servers that run in its program again
//! before what the person says goes on to omp, and tells omp the whole set when it is not the one it has. The server here is a real one over a runner that runs nothing and lists the plugin tools that the
//! test sets: no program is started, no agent is run and nothing is asked of the session server.
//! The same servers ask for the window that the person lent to the Thread only while the session that listed them lasts (the last tests): the window there is a stand-in that the test lends and takes back.

use super::*;
use crate::mcp::window::NAME;
use crate::mcp::window::stand::{Stand, code_of, has_picture};
use crate::mcp::{Call, Cancel, End, Options, Outcome, Runner, Server};
use crate::plugin_proto::PluginListedTool;
use std::sync::{Arc, Mutex};

/// The plugin tools that a server lists now. The test changes them between two questions, as a session does while it goes on.
#[derive(Default)]
struct Listing {
    tools: Mutex<Vec<PluginListedTool>>,
}

impl Listing {
    /// From now on the server lists these plugin tools, by the name that a plugin gives each.
    fn say(&self, names: &[&str]) {
        *self.tools.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = names.iter().map(|name| plugin_tool(name)).collect();
    }
}

/// A runner that runs nothing and lists what `Listing` says.
struct Quiet(Arc<Listing>);

impl Runner for Quiet {
    fn run(&self, _: &Call, _: &Cancel) -> Outcome {
        Outcome { code: 0, out: String::new(), err: String::new(), end: End::Done }
    }

    fn plugin_tools(&self) -> Vec<PluginListedTool> {
        self.0.tools.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }
}

fn plugin_tool(name: &str) -> PluginListedTool {
    PluginListedTool {
        plugin_id: "demo".into(),
        plugin_name: "Demo".into(),
        tool_name: name.into(),
        mcp_name: format!("plugin_demo_{name}"),
        description: "A tool of a plugin.".into(),
        input_schema: json!({"type": "object", "properties": {}}),
        readonly: true,
        timeout_ms: 5000,
    }
}

/// A bridge in an open session whose one tool server is the one over `listing`, and omp has been told what that server listed at the start.
fn bridge_over(listing: &Arc<Listing>) -> OmpRpcBridge {
    let server = Server::new(&Options::default(), Box::new(Quiet(Arc::clone(listing)))).in_pane(None);
    let mut bridge = OmpRpcBridge::new();
    bridge.session_id = "omp-s1".into();
    bridge.host_tool_backends = vec![HostToolBackend::Cursio(Arc::new(server))];
    bridge.host_tool_listed = vec![Vec::new()];
    assert!(bridge.refresh_host_tools(&mut Vec::new()), "what a server lists at the start is told to omp");
    bridge
}

/// What the bridge writes to omp for one message of the person's, as the bridge itself sends it.
fn message(bridge: &mut OmpRpcBridge, text: &str) -> Vec<Value> {
    let mut out = Vec::new();
    bridge.send_cmd(RpcCommand::Prompt { message: text.into(), images: Vec::new(), streaming_behavior: None }, &mut out);
    frames(&out)
}

fn frames(lines: &[String]) -> Vec<Value> {
    lines.iter().map(|line| serde_json::from_str(line).expect("a frame of omp's wire")).collect()
}

fn kinds(frames: &[Value]) -> Vec<&str> {
    frames.iter().map(|frame| frame["type"].as_str().unwrap_or_default()).collect()
}

/// Where the first frame of `kind` is.
fn place(frames: &[Value], kind: &str) -> Option<usize> {
    frames.iter().position(|frame| frame["type"] == kind)
}

/// The names of the tools that a `set_host_tools` frame tells omp of.
fn told(frame: &Value) -> Vec<&str> {
    frame["tools"].as_array().map(|tools| tools.iter().filter_map(|tool| tool["name"].as_str()).collect()).unwrap_or_default()
}

#[test]
fn a_tool_that_a_server_began_to_list_is_told_to_omp_before_the_next_message() {
    let listing = Arc::new(Listing::default());
    let mut bridge = bridge_over(&listing);
    assert_eq!(kinds(&message(&mut bridge, "one")), ["prompt"], "a message with the tools as they were goes alone");
    listing.say(&["greet"]);
    let sent = message(&mut bridge, "two");
    assert_eq!(kinds(&sent), ["set_host_tools", "prompt"], "the tools are told first, so that the turn begins with them: {sent:?}");
    assert!(told(&sent[0]).contains(&"plugin_demo_greet"), "the tool that the server lists now is in what omp is told: {:?}", told(&sent[0]));
    assert_eq!(bridge.host_tool_routes.get("plugin_demo_greet"), Some(&0), "a call of it goes to the server that lists it");
    assert_eq!(kinds(&message(&mut bridge, "three")), ["prompt"], "what omp was told is not told again");
}

#[test]
fn the_message_of_a_person_that_the_engine_asks_for_is_told_the_tools_as_they_are_too() {
    // The same through the request that the engine makes of the bridge, where more may be written for a message than the message: the order is what is asked.
    let listing = Arc::new(Listing::default());
    let mut bridge = bridge_over(&listing);
    listing.say(&["greet"]);
    let (to_rpc, _) = bridge.from_engine(&request(5, "session/prompt", json!({"sessionId": "omp-s1", "prompt": [{"type": "text", "text": "look"}]})));
    let sent = frames(&to_rpc);
    let (told_at, prompt_at) = (place(&sent, "set_host_tools"), place(&sent, "prompt"));
    assert!(told_at.is_some() && prompt_at.is_some(), "the message goes on to omp with the tools told: {to_rpc:?}");
    assert!(told_at < prompt_at, "the tools are told before the message: {to_rpc:?}");
    assert!(told(&sent[told_at.unwrap_or_default()]).contains(&"plugin_demo_greet"));
}

#[test]
fn a_tool_that_a_server_stopped_listing_is_taken_away_from_omp_and_a_late_call_of_it_is_refused() {
    let listing = Arc::new(Listing::default());
    listing.say(&["greet"]);
    let mut bridge = bridge_over(&listing);
    assert!(bridge.host_tool_routes.contains_key("plugin_demo_greet"), "the tool is known from the start");
    listing.say(&[]);
    let sent = message(&mut bridge, "now");
    assert_eq!(kinds(&sent), ["set_host_tools", "prompt"], "{sent:?}");
    assert!(!told(&sent[0]).contains(&"plugin_demo_greet"), "a tool that the server no longer lists is not left with omp: {:?}", told(&sent[0]));
    assert!(!bridge.host_tool_routes.contains_key("plugin_demo_greet"));
    // A call that was already on its way when the tool was taken away is refused whole and reaches no server.
    let (to_rpc, _) = bridge.from_rpc(r#"{"type":"host_tool_call","id":"late-1","toolCallId":"call_1","toolName":"plugin_demo_greet","arguments":{}}"#);
    let answer = frames(&to_rpc).into_iter().find(|frame| frame["type"] == "host_tool_result").expect("the call is answered");
    assert_eq!(answer["id"], "late-1");
    assert_eq!(answer["isError"], true, "{answer}");
}

#[test]
fn a_steer_and_a_follow_up_are_told_the_tools_as_they_are_too_and_a_command_that_is_no_message_is_not() {
    let listing = Arc::new(Listing::default());
    let mut bridge = bridge_over(&listing);
    listing.say(&["greet"]);
    let mut out = Vec::new();
    bridge.send_cmd(RpcCommand::GetState, &mut out);
    assert_eq!(kinds(&frames(&out)), ["get_state"], "a question about the session asks no tool server");
    let mut out = Vec::new();
    bridge.send_cmd(RpcCommand::Steer { message: "look".into(), images: Vec::new() }, &mut out);
    assert_eq!(kinds(&frames(&out)), ["set_host_tools", "steer"], "{out:?}");
    listing.say(&["greet", "wave"]);
    let mut out = Vec::new();
    bridge.send_cmd(RpcCommand::FollowUp { message: "then".into(), images: Vec::new() }, &mut out);
    let sent = frames(&out);
    assert_eq!(kinds(&sent), ["set_host_tools", "follow_up"], "{out:?}");
    assert!(told(&sent[0]).contains(&"plugin_demo_wave"));
}

#[test]
fn the_first_server_that_names_a_tool_serves_it_as_when_the_session_listed_its_servers() {
    let listed = |names: &[&str]| mcp_tools_to_host_defs(&json!({"tools": names.iter().map(|name| json!({"name": name})).collect::<Vec<_>>()}));
    let (defs, routes) = OmpRpcBridge::registered(&[listed(&["a", "b"]), listed(&["b", "c"])]);
    let names: Vec<&str> = defs.iter().map(|def| def.name.as_str()).collect();
    assert_eq!(names, ["a", "b", "c"], "a name that two servers have is told once");
    assert_eq!((routes["a"], routes["b"], routes["c"]), (0, 0, 1), "and a call of it goes to the first");
}

#[test]
fn a_session_that_names_the_server_of_cursio_asks_it_again_and_finds_what_it_listed_at_the_start() {
    let params = json!({"mcpServers": [{"name": "cursio", "command": "/opt/cursio/bin/cursio", "args": ["mcp", "--tools", "panes"], "env": []}]});
    let mut bridge = OmpRpcBridge::new();
    let mut sent = Vec::new();
    bridge.configure_mcp_servers(&params, &mut sent);
    assert_eq!(bridge.host_tool_listed.len(), bridge.host_tool_backends.len(), "what each server listed is kept with the server");
    let (defs, routes) = OmpRpcBridge::registered(&bridge.host_tool_listed);
    assert_eq!(defs, bridge.host_tool_defs, "the start and a later asking make the same set of what is told");
    assert_eq!(routes, bridge.host_tool_routes);
    let mut again = Vec::new();
    assert!(!bridge.refresh_host_tools(&mut again), "a server that lists what it listed leaves omp as it is");
    assert!(again.is_empty(), "nothing is sent: {again:?}");
}

// -- the window that the person lent to the Thread, and how long a session's servers may ask for it ---------------------------------

/// What a session lists when it names the server of Cursio's own: the entry that the engine gives (`cursio mcp`), at a path that no program is started from.
fn cursio_session() -> Value {
    json!({"mcpServers": [{"name": "cursio", "command": "/opt/cursio/bin/cursio", "args": ["mcp", "--tools", "panes"], "env": []}]})
}

/// The server of Cursio's own that the bridge kept for its session.
fn server_of(bridge: &OmpRpcBridge) -> Arc<Server> {
    match bridge.host_tool_backends.first() {
        Some(HostToolBackend::Cursio(server)) => Arc::clone(server),
        other => panic!("the session listed the server of Cursio's own, and the bridge kept it: {other:?}"),
    }
}

/// Whether the server lists the tool of the window now.
fn window_listed(server: &Server) -> bool {
    let listed = server.answer(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {}}), &Cancel::default()).expect("an answer");
    listed["result"]["tools"].as_array().expect("tools").iter().any(|tool| tool["name"] == NAME)
}

/// One call of the tool of the window, as the result that omp is given.
fn window_called(server: &Server) -> Value {
    let message = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": NAME, "arguments": {"op": "preview"}}});
    server.answer(&message, &Cancel::default()).expect("an answer")["result"].clone()
}

#[test]
fn a_session_that_is_replaced_on_the_bridge_ends_what_the_servers_of_the_one_before_may_ask_of_the_window() {
    let stand = Stand::lent();
    let mut bridge = OmpRpcBridge::new();
    bridge.configure_mcp_servers_with(&cursio_session(), &mut Vec::new(), Some(stand.window()));
    let old = server_of(&bridge);
    assert!(window_listed(&old), "while the session lasts its server lists the window that is lent");
    // The session is replaced: another is begun on the same bridge (a new session, a load or a fork), the person stops, and the window is lent again, to the Thread's next session.
    stand.lend(false);
    bridge.configure_mcp_servers_with(&cursio_session(), &mut Vec::new(), Some(stand.window()));
    stand.lend(true);
    let new = server_of(&bridge);
    assert!(!Arc::ptr_eq(&old, &new), "the next session has a server of its own");
    assert!(window_listed(&new));
    assert!(has_picture(&window_called(&new)), "the next session is given what is lent to it");
    // A call of the first session that is still on its way, held by the server that it was made to, is not given what the next one was lent.
    let asked = (stand.probes(), stand.asked().len());
    assert!(!window_listed(&old), "the old server is not offered the new grant");
    let result = window_called(&old);
    assert_eq!(code_of(&result), "no_lease", "{result}");
    assert!(!has_picture(&result));
    assert_eq!((stand.probes(), stand.asked().len()), asked, "the old server asked the window nothing");
}

#[test]
fn a_session_that_lists_no_servers_still_ends_what_the_servers_of_the_one_before_may_ask_of_the_window() {
    let stand = Stand::lent();
    let mut bridge = OmpRpcBridge::new();
    bridge.configure_mcp_servers_with(&cursio_session(), &mut Vec::new(), Some(stand.window()));
    let old = server_of(&bridge);
    assert!(window_listed(&old));
    // The next session names no server (the person turned the tools off, or the engine had none to give): the bridge goes on with what it has, and what that may ask of the window is over.
    for none in [json!({"mcpServers": []}), json!({})] {
        bridge.configure_mcp_servers_with(&none, &mut Vec::new(), Some(stand.window()));
        let asked = (stand.probes(), stand.asked().len());
        assert!(!window_listed(&old), "{none}");
        assert_eq!(code_of(&window_called(&old)), "no_lease", "{none}");
        assert_eq!((stand.probes(), stand.asked().len()), asked, "{none}: the old server asked the window nothing");
    }
}

#[test]
fn a_bridge_that_ended_ends_what_the_servers_of_its_session_may_ask_of_the_window() {
    let stand = Stand::lent();
    let mut bridge = OmpRpcBridge::new();
    bridge.configure_mcp_servers_with(&cursio_session(), &mut Vec::new(), Some(stand.window()));
    let held_by_a_call = server_of(&bridge);
    assert!(window_listed(&held_by_a_call));
    drop(bridge);
    let asked = (stand.probes(), stand.asked().len());
    assert!(!window_listed(&held_by_a_call));
    assert!(!has_picture(&window_called(&held_by_a_call)));
    assert_eq!((stand.probes(), stand.asked().len()), asked, "the server of a session that is over asked the window nothing");
}

#[test]
fn what_omp_is_told_follows_the_window_through_a_stop_and_a_new_grant_of_the_same_session() {
    let stand = Stand::lent();
    let mut bridge = OmpRpcBridge::new();
    bridge.session_id = "omp-s1".into();
    let mut at_start = Vec::new();
    bridge.configure_mcp_servers_with(&cursio_session(), &mut at_start, Some(stand.window()));
    let told_at_start: Vec<Value> = frames(&at_start).into_iter().filter(|frame| frame["type"] == "set_host_tools").collect();
    assert!(told_at_start.iter().any(|frame| told(frame).contains(&NAME)), "omp is told of the window at the start, while it is lent: {at_start:?}");
    stand.lend(false);
    let sent = message(&mut bridge, "one");
    assert_eq!(kinds(&sent), ["set_host_tools", "prompt"], "{sent:?}");
    assert!(!told(&sent[0]).contains(&NAME), "taken back: omp is told that it is gone before the turn begins: {:?}", told(&sent[0]));
    stand.lend(true);
    let sent = message(&mut bridge, "two");
    assert_eq!(kinds(&sent), ["set_host_tools", "prompt"], "{sent:?}");
    assert!(told(&sent[0]).contains(&NAME), "lent again, to the same session: omp is told of it again: {:?}", told(&sent[0]));
}
