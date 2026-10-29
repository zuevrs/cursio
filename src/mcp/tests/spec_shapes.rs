//! s5 of `fix135_strict_stand_ins`: what `cursio mcp` says, held against what the Model Context Protocol requires of a server
//! (`mcp::spec_table`). An agent's own client checks every answer with the protocol's schema, and an answer that does not fit is refused
//! whole, so one tool with a schema of the wrong kind in `tools/list` hides every tool of Cursio from that agent. The first test gives the
//! table its teeth (a fixture for each row, each broken in one way); the others run it over every tool Cursio lists, over a result of every
//! kind, over `initialize`, and over what a plugin gives, which is the one place where Cursio passes on words that it did not write.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use super::{ask, outcome, text_of, words};
use crate::mcp::ask::{Answer, Asker, Question, Said};
use crate::mcp::spec_table::{self, NAME_LIMIT, answer_faults, faults};
use crate::mcp::{Call, Cancel, End, MOST_PICTURE, Options, Outcome, Runner, Server, VERSIONS, all_tools};
use crate::plugin_proto::{PluginListedTool, ToolCallResult, ToolContentBlock};

fn without(mut value: Value, key: &str) -> Value {
    value.as_object_mut().expect("an object").remove(key);
    value
}

fn with(mut value: Value, key: &str, given: Value) -> Value {
    value[key] = given;
    value
}

fn good_tool() -> Value {
    json!({
        "name": "pane_list",
        "title": "Pane list",
        "description": "Lists the panes.",
        "inputSchema": {"type": "object", "properties": {"pane": {"type": "string"}}, "required": ["pane"]},
        "annotations": {"title": "Pane list", "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
    })
}

fn good_initialize() -> Value {
    json!({
        "protocolVersion": "2025-06-18",
        "capabilities": {"tools": {"listChanged": true}},
        "serverInfo": {"name": "cursio", "title": "Cursio", "version": "0.1.0"},
        "instructions": "Use the tools.",
    })
}

/// A fixture that must be refused by exactly the row named.
fn refused_by(rows: &[spec_table::Row], what: &str, value: &Value, id: &str) {
    let found = faults(rows, value);
    assert_eq!(found.len(), 1, "{what}: {value} should break `{id}` and nothing else, and it breaks {found:?}");
    assert!(found[0].starts_with(&format!("{id}: ")), "{what}: {value} should break `{id}` and it breaks {found:?}");
}

#[test]
fn the_table_refuses_what_a_client_refuses_and_takes_what_it_takes() {
    assert_eq!(faults(spec_table::TOOL, &good_tool()), Vec::<String>::new());
    assert_eq!(faults(spec_table::INITIALIZE, &good_initialize()), Vec::<String>::new());
    assert_eq!(faults(spec_table::RESULT, &json!({"content": [], "isError": false, "structuredContent": {"a": 1}})), Vec::<String>::new());
    // A tool needs no title, no description and no annotations, and may take no arguments at all.
    assert_eq!(faults(spec_table::TOOL, &json!({"name": "a-b_C9", "inputSchema": {"type": "object"}})), Vec::<String>::new());

    let broken_tools = [
        ("no name", without(good_tool(), "name"), "tool-name"),
        ("a name with a space", with(good_tool(), "name", json!("pane list")), "tool-name"),
        ("a name that is empty", with(good_tool(), "name", json!("")), "tool-name"),
        ("a name of 52 letters", with(good_tool(), "name", json!("a".repeat(NAME_LIMIT + 1))), "tool-name"),
        ("a name that is a number", with(good_tool(), "name", json!(7)), "tool-name"),
        ("a title that is a number", with(good_tool(), "title", json!(1)), "tool-words"),
        ("no input schema", without(good_tool(), "inputSchema"), "tool-input-schema"),
        ("a schema with no type", with(good_tool(), "inputSchema", json!({"properties": {}})), "tool-input-schema"),
        ("a schema of a string", with(good_tool(), "inputSchema", json!({"type": "string"})), "tool-input-schema"),
        ("a schema that is a word", with(good_tool(), "inputSchema", json!("object")), "tool-input-schema"),
        ("properties that are a list", with(good_tool(), "inputSchema", json!({"type": "object", "properties": []})), "tool-properties"),
        ("a property that is a word", with(good_tool(), "inputSchema", json!({"type": "object", "properties": {"id": "string"}})), "tool-properties"),
        ("required that is a word", with(good_tool(), "inputSchema", json!({"type": "object", "required": "pane"})), "tool-required"),
        ("required with a number in it", with(good_tool(), "inputSchema", json!({"type": "object", "required": [1]})), "tool-required"),
        ("a oneOf at the root", with(good_tool(), "inputSchema", json!({"type": "object", "oneOf": []})), "tool-root"),
        ("a hint that is a word", with(good_tool(), "annotations", json!({"readOnlyHint": "yes"})), "tool-annotations"),
        ("annotations that are a list", with(good_tool(), "annotations", json!([])), "tool-annotations"),
        ("an output schema that is a list", with(good_tool(), "outputSchema", json!([])), "tool-output-schema"),
    ];
    for (what, tool, id) in &broken_tools {
        refused_by(spec_table::TOOL, what, tool, id);
    }

    let good_blocks = [
        json!({"type": "text", "text": "words"}),
        json!({"type": "text", "text": ""}),
        json!({"type": "image", "data": "iVBORw0KGgo=", "mimeType": "image/png"}),
        json!({"type": "audio", "data": "AAAA", "mimeType": "audio/wav"}),
        json!({"type": "resource_link", "uri": "file:///a", "name": "a"}),
        json!({"type": "resource", "resource": {"uri": "file:///a", "text": "words"}}),
        json!({"type": "resource", "resource": {"uri": "file:///a", "blob": "AAAA"}}),
    ];
    for block in &good_blocks {
        assert_eq!(faults(spec_table::BLOCK, block), Vec::<String>::new(), "{block}");
    }
    let broken_blocks = [
        ("a kind that the protocol does not have", json!({"type": "markdown", "text": "x"}), "block-type"),
        ("a block with no type", json!({"text": "x"}), "block-type"),
        ("a block that is a word", json!("x"), "block-type"),
        ("text with no text", json!({"type": "text"}), "block-text"),
        ("text that is a number", json!({"type": "text", "text": 5}), "block-text"),
        ("an image with no mime type", json!({"type": "image", "data": "AAAA"}), "block-media"),
        ("an image whose data is not base64", json!({"type": "image", "data": "not base64!", "mimeType": "image/png"}), "block-media"),
        ("an image with the mime type of audio", json!({"type": "image", "data": "AAAA", "mimeType": "audio/wav"}), "block-media"),
        ("an image that is only text", json!({"type": "image", "text": ""}), "block-media"),
        ("a link with no uri", json!({"type": "resource_link", "name": "n"}), "block-link"),
        ("a resource with neither text nor blob", json!({"type": "resource", "resource": {"uri": "file:///x"}}), "block-resource"),
    ];
    for (what, block, id) in &broken_blocks {
        refused_by(spec_table::BLOCK, what, block, id);
    }

    let broken_results = [
        ("content that is a word", json!({"content": "x"}), "result-content"),
        ("no content", json!({"isError": false}), "result-content"),
        ("an isError that is a word", json!({"content": [], "isError": "no"}), "result-is-error"),
        ("structured content that is a list", json!({"content": [], "structuredContent": []}), "result-structured"),
    ];
    for (what, result, id) in &broken_results {
        refused_by(spec_table::RESULT, what, result, id);
    }

    let broken_starts = [
        ("a version that is not spoken", with(good_initialize(), "protocolVersion", json!("2099-01-01")), "init-version"),
        ("no capabilities", without(good_initialize(), "capabilities"), "init-capabilities"),
        ("a listChanged that is a word", with(good_initialize(), "capabilities", json!({"tools": {"listChanged": "yes"}})), "init-tools"),
        ("no version of the server", with(good_initialize(), "serverInfo", json!({"name": "cursio"})), "init-server-info"),
        ("a name of the server that is empty", with(good_initialize(), "serverInfo", json!({"name": "", "version": "1"})), "init-server-info"),
        ("instructions that are a number", with(good_initialize(), "instructions", json!(5)), "init-words"),
    ];
    for (what, result, id) in &broken_starts {
        refused_by(spec_table::INITIALIZE, what, result, id);
    }

    let answer = json!({"jsonrpc": "2.0", "id": 7, "result": {}});
    assert_eq!(faults(spec_table::ANSWER, &answer), Vec::<String>::new());
    let broken_answers = [
        ("an old JSON-RPC", with(answer.clone(), "jsonrpc", json!("1.0")), "answer-jsonrpc"),
        ("a result and an error", with(answer.clone(), "error", json!({"code": -32602, "message": "x"})), "answer-one-of"),
        ("neither a result nor an error", without(answer.clone(), "result"), "answer-one-of"),
        ("no id", without(answer.clone(), "id"), "answer-id"),
        (
            "an error whose code is a word",
            with(without(answer.clone(), "result"), "error", json!({"code": "bad", "message": "x"})),
            "answer-error",
        ),
    ];
    for (what, bad, id) in &broken_answers {
        let found = faults(spec_table::ANSWER, bad);
        assert!(found.iter().any(|fault| fault.starts_with(&format!("{id}: "))), "{what}: {bad} should break `{id}` and it breaks {found:?}");
    }
    // The id given back is the one that was asked.
    let echoed = answer_faults("ping", &json!(8), &answer);
    assert_eq!(echoed.len(), 1, "{echoed:?}");
    assert!(echoed[0].starts_with("answer-echo: "), "{echoed:?}");
    // Two tools of one name make a list that a client takes for broken.
    let twice = json!({"tools": [good_tool(), good_tool()]});
    refused_by(spec_table::LISTING, "two tools of one name", &twice, "list-names");
}

// ---- what a runner is told to say ----

/// How a program that a tool runs ends.
#[derive(Clone, Copy, Debug)]
enum Way {
    Works,
    Silent,
    Fails,
    Long,
    TimedOut,
    Unstarted,
    BigPicture,
}

const WAYS: [Way; 7] = [Way::Works, Way::Silent, Way::Fails, Way::Long, Way::TimedOut, Way::Unstarted, Way::BigPicture];

fn ran(way: Way, call: &Call) -> Outcome {
    if let Some(picture) = &call.picture {
        match way {
            Way::BigPicture => std::fs::File::create(picture).unwrap().set_len(MOST_PICTURE + 1).unwrap(),
            _ => std::fs::write(picture, b"\x89PNG\r\n\x1a\nnot a picture, but its bytes").unwrap(),
        }
    }
    let end = |end: End| Outcome { code: -1, out: String::new(), err: String::new(), end };
    match way {
        Way::Silent => outcome(0, "", ""),
        Way::Fails => outcome(1, "", "it broke"),
        Way::Long => outcome(0, &"a line of words\n".repeat(20_000), ""),
        Way::TimedOut => end(End::TimedOut),
        Way::Unstarted => end(End::Unstarted("no such file".to_string())),
        Way::Works | Way::BigPicture => outcome(0, "all good", ""),
    }
}

/// A runner that gives some plugin tools, answers a plugin's tool as it is told to, and ends every other tool in the way it is given.
struct Plugged {
    way: Way,
    tools: Vec<PluginListedTool>,
    says: Result<ToolCallResult, String>,
}

impl Plugged {
    fn of(tools: Vec<PluginListedTool>) -> Plugged {
        Plugged { way: Way::Works, tools, says: Ok(ToolCallResult::text("done it", false)) }
    }
}

impl Runner for Plugged {
    fn run(&self, call: &Call, _: &Cancel) -> Outcome {
        ran(self.way, call)
    }

    fn plugin_tools(&self) -> Vec<PluginListedTool> {
        self.tools.clone()
    }

    fn call_plugin_tool(&self, _: &str, _: Value) -> Result<ToolCallResult, String> {
        self.says.clone()
    }
}

fn plugin_tool(id: &str, tool: &str, schema: Value) -> PluginListedTool {
    PluginListedTool {
        plugin_id: id.to_string(),
        plugin_name: format!("The {id} plugin"),
        tool_name: tool.to_string(),
        mcp_name: crate::plugin_host::plugin_tool_name(id, tool),
        description: "Does a thing.".to_string(),
        input_schema: schema,
        readonly: false,
        timeout_ms: 5000,
    }
}

fn usual_plugins() -> Vec<PluginListedTool> {
    vec![
        plugin_tool("notes", "add", json!({"type": "object", "properties": {"text": {"type": "string"}}, "required": ["text"]})),
        plugin_tool("notes", "list", crate::plugin_proto::default_tool_schema()),
    ]
}

/// What the person's side says to a question.
#[derive(Debug)]
struct Says(Result<Said, String>);

impl Asker for Says {
    fn ask(&self, _: &[Question], _: &Cancel, _: Option<Duration>) -> Result<Said, String> {
        self.0.clone()
    }
}

fn server_of(args: &[&str], runner: Plugged, asker: Option<Result<Said, String>>) -> Server {
    let options = Options::parse(&words(args)).unwrap();
    let asker = asker.map(|said| Arc::new(Says(said)) as Arc<dyn Asker>);
    Server::new(&options, Box::new(runner)).in_pane(None).with_asker(asker)
}

fn request(id: i64, method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

/// The answer to a call of a tool, and what is wrong with it.
fn called(server: &Server, name: &str, arguments: Value) -> (Value, Vec<String>) {
    let message = request(7, "tools/call", json!({"name": name, "arguments": arguments}));
    let answer = ask(server, message).expect("an answer");
    let found = answer_faults("tools/call", &json!(7), &answer);
    (answer, found)
}

// ---- what is listed ----

#[test]
fn every_tool_that_cursio_lists_fits_what_a_client_checks_in_every_group_and_with_read_only() {
    let sets: [&[&str]; 10] = [
        &[],
        &["--panes"],
        &["--browser"],
        &["--screen"],
        &["--project"],
        &["--publish"],
        &["--plugins"],
        &["--all"],
        &["--all", "--read-only"],
        &["--screen-only", "Safari"],
    ];
    for args in sets {
        let server = server_of(args, Plugged::of(usual_plugins()), Some(Ok(Said::Skipped)));
        let listed = ask(&server, request(3, "tools/list", json!({}))).expect("an answer");
        let found = answer_faults("tools/list", &json!(3), &listed);
        assert!(found.is_empty(), "{args:?}: {found:#?}");
        let tools = listed["result"]["tools"].as_array().expect("a list");
        let options = Options::parse(&words(args)).unwrap();
        let plugins = (if options.read_only { 0 } else { 2 }) * usize::from(options.groups.contains(&crate::mcp::Group::Plugins));
        let built_in = server.tools().len();
        assert_eq!(tools.len(), built_in + plugins + 1, "{args:?}: the built-in tools, the plugin's and the one that asks");
        assert!(tools.iter().any(|tool| tool["name"] == "ask_user_question"), "{args:?}");
    }
    // Every tool there is, all at once: the longest name that Cursio gives of its own is within what the clients take.
    let all = Options::parse(&words(&["--all"])).unwrap();
    let longest = all_tools(&all).iter().map(|tool| tool.name.len()).max().unwrap();
    assert!(longest <= NAME_LIMIT, "a built-in name of {longest} letters is one that a client may refuse");
    assert!(all_tools(&all).len() > 50, "{} tools: the list is the whole list", all_tools(&all).len());
}

/// What a person's way of calling a tool is: the arguments that make the call whole.
fn arguments_for(tool: &crate::mcp::Tool) -> Value {
    let seed = json!({
        "pane": "2", "text": "ls", "keys": ["enter"], "command": "claude", "prompt": "hi", "tab": "1", "url": "https://example.com",
        "ref": 1, "choice": "ok", "key": "Enter", "to": "down", "javascript": "1+1", "action": "back", "name": "task", "path": "src/main.rs",
        "message": "fix", "paths": ["src/main.rs"], "title": "Fix", "window": 1, "x": 10, "y": 20, "from_x": 10, "from_y": 20, "to_x": 30,
        "to_y": 40, "lines": 5,
    });
    let mut given = serde_json::Map::new();
    for arg in &tool.args {
        let wanted = arg.need
            || (tool.name == "pane_wait" && arg.name == "pane")
            || (matches!(tool.name, "screen_screenshot" | "screen_tree") && arg.name == "window")
            || (tool.name == "screen_click" && matches!(arg.name, "x" | "y"));
        if !wanted {
            continue;
        }
        if tool.name == "browser_tab" && arg.name == "action" {
            given.insert("action".into(), json!("new"));
        } else if tool.name == "browser_session" && arg.name == "action" {
            given.insert("action".into(), json!("status"));
        } else if let Some(value) = seed.get(arg.name) {
            given.insert(arg.name.to_string(), value.clone());
        }
    }
    Value::Object(given)
}

#[test]
fn every_tool_answers_in_the_shape_of_the_protocol_however_its_program_ends() {
    let all = Options::parse(&words(&["--all"])).unwrap();
    let mut seen = 0;
    let mut pictures = 0;
    for way in WAYS {
        let mut runner = Plugged::of(usual_plugins());
        runner.way = way;
        let server = server_of(&["--all"], runner, Some(Ok(Said::Skipped)));
        for tool in all_tools(&all) {
            let (answer, found) = called(&server, tool.name, arguments_for(&tool));
            assert!(found.is_empty(), "{} when its program ends as {way:?}: {found:#?}\n{answer}", tool.name);
            seen += 1;
            pictures += usize::from(answer["result"]["content"][0]["type"] == "image");
        }
    }
    assert_eq!(seen, WAYS.len() * all_tools(&all).len());
    assert!(pictures >= 2, "a picture is what some tools answer with, and {pictures} answers had one");
}

#[test]
fn a_call_that_is_wrong_is_answered_with_an_error_of_the_protocol() {
    let server = server_of(&["--all"], Plugged::of(usual_plugins()), Some(Ok(Said::Skipped)));
    let calls = [
        ("a tool that is not there", json!({"name": "no_such_tool", "arguments": {}})),
        ("no name", json!({"arguments": {}})),
        ("a name that is a number", json!({"name": 5})),
        ("a tool that is given no arguments at all", json!({"name": "pane_send"})),
        ("arguments that are a list", json!({"name": "pane_list", "arguments": [1, 2]})),
    ];
    for (what, params) in calls {
        let answer = ask(&server, request(9, "tools/call", params)).expect("an answer");
        let found = answer_faults("tools/call", &json!(9), &answer);
        assert!(found.is_empty(), "{what}: {found:#?}\n{answer}");
    }
    let unknown = ask(&server, request(10, "no/such/method", json!({}))).expect("an answer");
    assert_eq!(unknown["error"]["code"], -32601, "{unknown}");
    assert!(answer_faults("no/such/method", &json!(10), &unknown).is_empty(), "{unknown}");
    for method in ["ping", "logging/setLevel"] {
        let answer = ask(&server, request(11, method, json!({}))).expect("an answer");
        assert!(answer_faults(method, &json!(11), &answer).is_empty(), "{method}: {answer}");
    }
}

#[test]
fn the_tool_that_asks_answers_in_the_shape_of_the_protocol_for_each_thing_the_person_can_do() {
    let questions = json!({"questions": [{
        "id": "which", "question": "Which one?", "options": [{"label": "A", "description": "the first"}, {"label": "B"}],
    }]});
    let said = [
        Ok(Said::Answers(vec![Answer { id: "which".to_string(), selected: vec!["A".to_string()], custom: None }])),
        Ok(Said::Answers(vec![Answer { id: "which".to_string(), selected: Vec::new(), custom: Some("neither".to_string()) }])),
        Ok(Said::Skipped),
        Ok(Said::Pending),
        Err("the turn ended".to_string()),
    ];
    for what in said {
        let server = server_of(&["--panes"], Plugged::of(Vec::new()), Some(what.clone()));
        let (answer, found) = called(&server, "ask_user_question", questions.clone());
        assert!(found.is_empty(), "{what:?}: {found:#?}\n{answer}");
        assert!(answer["result"]["content"][0]["text"].is_string(), "{what:?}: {answer}");
    }
    // Questions that are wrong are told to the agent as a result that failed, in words.
    let server = server_of(&["--panes"], Plugged::of(Vec::new()), Some(Ok(Said::Skipped)));
    for wrong in [json!({}), json!({"questions": []}), json!({"questions": [{"id": "x"}]}), json!({"questions": "which?"})] {
        let (answer, found) = called(&server, "ask_user_question", wrong.clone());
        assert!(found.is_empty(), "{wrong}: {found:#?}\n{answer}");
        assert_eq!(answer["result"]["isError"], true, "{wrong}: {answer}");
    }
}

// ---- initialize ----

#[test]
fn initialize_answers_with_a_version_it_speaks_for_every_version_that_is_asked() {
    let server = server_of(&[], Plugged::of(Vec::new()), None);
    let asked: Vec<Value> = VERSIONS
        .iter()
        .map(|version| json!({"protocolVersion": version, "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}))
        .chain([
            json!({"protocolVersion": "2099-01-01"}),
            json!({"protocolVersion": ""}),
            json!({"protocolVersion": 7}),
            json!({"capabilities": {}}),
            json!({}),
            Value::Null,
        ])
        .collect();
    for params in asked {
        let answer = ask(&server, request(1, "initialize", params.clone())).expect("an answer");
        let found = answer_faults("initialize", &json!(1), &answer);
        assert!(found.is_empty(), "{params}: {found:#?}\n{answer}");
        // A version that the server speaks is the version that it answers with; any other is told the way it is spoken.
        let version = answer["result"]["protocolVersion"].as_str().unwrap();
        if let Some(wanted) = params["protocolVersion"].as_str().filter(|wanted| VERSIONS.contains(wanted)) {
            assert_eq!(version, wanted, "{params}");
        }
    }
}

// ---- what a plugin gives, and Cursio passes on ----

/// The list of tools with one plugin tool in it that has this schema, and the entry of that tool.
fn listed_with_schema(schema: Value) -> (Vec<String>, Value) {
    let tool = plugin_tool("odd", "tool", schema);
    let server = server_of(&[], Plugged::of(vec![tool]), None);
    let listed = ask(&server, request(5, "tools/list", json!({}))).expect("an answer");
    let found = answer_faults("tools/list", &json!(5), &listed);
    let entry = listed["result"]["tools"].as_array().unwrap().iter().find(|tool| tool["name"] == "plugin_odd_tool").cloned().expect("listed");
    (found, entry)
}

#[test]
fn a_plugin_tool_whose_schema_is_not_an_object_schema_is_listed_with_one_a_client_takes() {
    // The plugin host asks that `input_schema` be an object and no more: a schema without `type`, which is easy to write, was passed on as it was,
    // and a client that checks the list (the protocol's own SDK does) refuses the WHOLE list for it, so no tool of Cursio was left for that agent.
    let wrong = [
        ("no type", json!({"properties": {"id": {"type": "string"}}, "required": ["id"]})),
        ("a type that is not object", json!({"type": "string"})),
        ("a type that is a list", json!({"type": ["object", "null"], "properties": {}})),
        ("properties that are a list", json!({"type": "object", "properties": ["id"]})),
        ("required that is a word", json!({"type": "object", "properties": {"id": {"type": "string"}}, "required": "id"})),
        ("required with a number in it", json!({"type": "object", "required": ["id", 2]})),
        ("a property that is a word", json!({"type": "object", "properties": {"id": "string", "name": {"type": "string"}}})),
        ("a oneOf at the root", json!({"type": "object", "oneOf": [{"required": ["id"]}], "properties": {"id": {"type": "string"}}})),
        ("nothing in it", json!({})),
        ("a word", json!("object")),
        ("nothing", Value::Null),
    ];
    for (what, schema) in wrong {
        let (found, entry) = listed_with_schema(schema.clone());
        assert!(found.is_empty(), "{what}: {schema} is listed so that a client refuses it: {found:#?}");
        assert_eq!(entry["inputSchema"]["type"], "object", "{what}");
    }
    // A property that is a word is still listed, as one that takes anything, and the one beside it that was right stays as it was.
    let (_, entry) = listed_with_schema(json!({"type": "object", "properties": {"id": "string", "name": {"type": "string"}}}));
    assert_eq!(entry["inputSchema"]["properties"], json!({"id": {}, "name": {"type": "string"}}));
    // What was right in a schema is kept: its properties, what is required and what else it says.
    let (found, entry) = listed_with_schema(json!({"properties": {"id": {"type": "string"}}, "required": ["id"], "additionalProperties": false}));
    assert!(found.is_empty(), "{found:#?}");
    assert_eq!(entry["inputSchema"]["properties"], json!({"id": {"type": "string"}}));
    assert_eq!(entry["inputSchema"]["required"], json!(["id"]));
    assert_eq!(entry["inputSchema"]["additionalProperties"], false);
    // A schema that was right is the schema that is listed, as it was.
    let right = json!({"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]});
    assert_eq!(listed_with_schema(right.clone()).1["inputSchema"], right);
}

#[test]
fn a_plugin_that_names_a_kind_of_block_the_protocol_does_not_have_is_answered_in_text() {
    // A plugin's block is its words and the name of a kind (`ToolContentBlock`). A kind that is not one of the five, or an `image` that has no data, made
    // a result that a client refuses, and the agent that called the tool was told of a failure in the client and not of what the plugin said.
    for kind in ["markdown", "json", "image", "audio", "resource", "resource_link", "html", "", "TEXT"] {
        let mut runner = Plugged::of(usual_plugins());
        runner.says = Ok(ToolCallResult { content: vec![ToolContentBlock { kind: kind.to_string(), text: "the words".to_string() }], is_error: false });
        let server = server_of(&[], runner, None);
        let (answer, found) = called(&server, "plugin_notes_add", json!({"text": "x"}));
        assert!(found.is_empty(), "a block of the kind {kind:?}: {found:#?}\n{answer}");
        assert_eq!(text_of(&answer), "the words", "a block of the kind {kind:?}");
        assert_eq!(answer["result"]["content"][0]["type"], "text", "a block of the kind {kind:?}");
    }
    // Every other way that a plugin may end a call.
    let says = [
        ("blocks of text", Ok(ToolCallResult { content: vec![ToolContentBlock::text("a"), ToolContentBlock::text("b")], is_error: false })),
        ("no block", Ok(ToolCallResult { content: Vec::new(), is_error: false })),
        ("a failure", Ok(ToolCallResult::text("it broke", true))),
        ("a failure with no words", Ok(ToolCallResult { content: Vec::new(), is_error: true })),
        ("a block that is too long", Ok(ToolCallResult::text("x".repeat(400_000), false))),
        ("an error of the server", Err("plugin notes is not running".to_string())),
    ];
    for (what, result) in says {
        let mut runner = Plugged::of(usual_plugins());
        runner.says = result;
        let server = server_of(&[], runner, None);
        let (answer, found) = called(&server, "plugin_notes_add", json!({"text": "x"}));
        assert!(found.is_empty(), "{what}: {found:#?}\n{answer}");
    }
}

#[test]
fn the_name_of_a_plugin_tool_that_is_longer_than_a_client_takes_is_listed_short_and_a_call_by_it_is_answered() {
    // The plugin host takes an id of 40 letters and a tool of 40, and builds the full name `plugin_ID_TOOL`: 88 letters. A client puts `mcp__cursio__` in
    // front of it, and the Messages API takes 64 in all, so what a client could send is 51. This was the one known slip of the table (fix135, owed).
    // Since fix139 (b421, mended to the new fact here, r129) such a name is LISTED short, the first 42 letters, `_` and 8 hex letters of the hash of the
    // whole name (`tool_names.rs`), and a call by the short name is run under the full one (`tests/long_names.rs` has the cases, with a runner that
    // writes down the names it is called by): the list that a client checks has no fault, and the call is answered in the protocol's shape.
    let id = "i".repeat(40);
    let tool = "t".repeat(40);
    assert!(crate::plugin_host::is_valid_plugin_id(&id) && crate::plugin_host::is_valid_tool_name(&tool));
    let long = plugin_tool(&id, &tool, json!({"type": "object"}));
    assert_eq!(long.mcp_name.len(), 7 + 40 + 1 + 40);
    let server = server_of(&[], Plugged::of(vec![long.clone()]), None);
    let listed = ask(&server, request(5, "tools/list", json!({}))).expect("an answer");
    let found = answer_faults("tools/list", &json!(5), &listed);
    assert!(found.is_empty(), "{found:?}");
    let names: Vec<&str> = listed["result"]["tools"].as_array().unwrap().iter().filter_map(|tool| tool["name"].as_str()).filter(|name| name.starts_with("plugin_")).collect();
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(names[0].len() <= NAME_LIMIT, "listed as {:?}, {} letters", names[0], names[0].len());
    assert_ne!(names[0], long.mcp_name, "the long name is not what is listed");
    let (answer, found) = called(&server, names[0], json!({}));
    assert!(found.is_empty(), "{found:#?}\n{answer}");
    assert_eq!(text_of(&answer), "done it", "a call by the short name reaches the plugin");
    // The name that the host builds is the long one, and the entry as the host would list it is what the table refuses: the rule is in the listing.
    let entry = json!({"name": long.mcp_name, "inputSchema": {"type": "object"}});
    let found = faults(spec_table::TOOL, &entry);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("tool-name: "), "{found:?}");
    // The longest pair that every client takes: the id and the tool of 43 letters between them.
    let fits = crate::plugin_host::plugin_tool_name(&"i".repeat(21), &"t".repeat(22));
    assert_eq!(fits.len(), NAME_LIMIT);
    assert!(faults(spec_table::TOOL, &json!({"name": fits, "inputSchema": {"type": "object"}})).is_empty());
}
