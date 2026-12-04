//! The checker of strict mode (`acp::strict`, fix135 `s1`): what it says of a line that Cursio builds, held against fixtures that are taken from real
//! requests and from the shapes that a real adapter refuses. The adapters validate with the schema of their SDK and answer `-32602 Invalid params`;
//! this is the stand-in that does the same, so these fixtures are what the stand-ins now refuse.

use super::*;
use crate::acp::strict::table::{self, EXTENSIONS, Kind, Verdict};
use crate::acp::strict::walk::{ANNOTATIONS, HANDLED, Walker};

/// What a fixture must be told.
enum Want {
    Valid,
    Unstable,
    Extension,
    /// The whole words of the first failure.
    Bad(&'static str),
}

/// One line that Cursio builds or that a person made up to see it refused: its name, what it is, the method, the parameters (or the result), and what the checker must say.
struct Fixture {
    name: &'static str,
    kind: Kind,
    method: &'static str,
    payload: Value,
    want: Want,
}

fn fixture(name: &'static str, kind: Kind, method: &'static str, payload: Value, want: Want) -> Fixture {
    Fixture { name, kind, method, payload, want }
}

/// What Cursio's own `initialize` says of the client, key for key as the recorded wires have it.
fn capabilities() -> Value {
    json!({
        "fs": {"readTextFile": false, "writeTextFile": false},
        "terminal": false,
        "subagents": {},
        "session": {"configOptions": {"boolean": {}}},
    })
}

/// What `session/update` carries: the session and the update.
fn said(update: Value) -> Value {
    json!({"sessionId": "s1", "update": update})
}

fn stdio_server() -> Value {
    json!({"name": "cursio", "command": "/usr/local/bin/cursio", "args": ["mcp"], "env": [{"name": "CURSIO_PANE", "value": "3"}]})
}

fn fixtures() -> Vec<Fixture> {
    use Kind::{Notification as N, Request as Q, Response as A};
    use Want::{Bad, Extension, Unstable, Valid};
    vec![
        // initialize
        fixture("initialize as Cursio says it", Q, "initialize", json!({"protocolVersion": 1, "clientCapabilities": capabilities(), "clientInfo": {"name": "cursio", "version": "0.1.0"}}), Valid),
        fixture("initialize with the version as text", Q, "initialize", json!({"protocolVersion": "1"}), Bad("params.protocolVersion: wants an integer, got \"1\"")),
        fixture("initialize with no version", Q, "initialize", json!({"clientCapabilities": {}}), Bad("params: wants \"protocolVersion\"")),
        fixture("initialize with a capability of the wrong kind", Q, "initialize", json!({"protocolVersion": 1, "clientCapabilities": {"fs": {"readTextFile": "yes"}}}), Bad("params.clientCapabilities.fs.readTextFile: wants a boolean, got \"yes\"")),
        // session/new, with each kind of server a Thread may name
        fixture("session/new with no servers", Q, "session/new", json!({"cwd": "/work", "mcpServers": []}), Valid),
        fixture("session/new with the stdio server", Q, "session/new", json!({"cwd": "/work", "mcpServers": [stdio_server()]}), Valid),
        fixture(
            "session/new with an http server",
            Q,
            "session/new",
            json!({"cwd": "/work", "mcpServers": [{"type": "http", "name": "docs", "url": "http://127.0.0.1:8900/mcp", "headers": [{"name": "Authorization", "value": "Bearer x"}]}]}),
            Valid,
        ),
        fixture("session/new with an sse server", Q, "session/new", json!({"cwd": "/work", "mcpServers": [{"type": "sse", "name": "old", "url": "http://127.0.0.1:8901/sse", "headers": []}]}), Valid),
        fixture("session/new with no server list", Q, "session/new", json!({"cwd": "/work"}), Bad("params: wants \"mcpServers\"")),
        fixture("session/new with no folder", Q, "session/new", json!({"mcpServers": []}), Bad("params: wants \"cwd\"")),
        fixture(
            "session/new with the env of a server as an object",
            Q,
            "session/new",
            json!({"cwd": "/work", "mcpServers": [{"name": "cursio", "command": "cursio", "args": [], "env": {"A": "b"}}]}),
            Bad("params.mcpServers[0]: none of the 3 variants fits: the stdio one: env wants an array, got an object"),
        ),
        fixture(
            "session/new with an http server that has no headers",
            Q,
            "session/new",
            json!({"cwd": "/work", "mcpServers": [{"type": "http", "name": "docs", "url": "http://127.0.0.1:8900/mcp"}]}),
            Bad("params.mcpServers[0]: none of the 3 variants fits: the http one wants \"headers\""),
        ),
        // the other ways to a session
        fixture("session/load", Q, "session/load", json!({"sessionId": "s1", "cwd": "/work", "mcpServers": []}), Valid),
        fixture("session/load with no folder", Q, "session/load", json!({"sessionId": "s1", "mcpServers": []}), Bad("params: wants \"cwd\"")),
        fixture("session/resume", Q, "session/resume", json!({"sessionId": "s1", "cwd": "/work", "mcpServers": [stdio_server()]}), Valid),
        fixture("session/list with nothing", Q, "session/list", json!({}), Valid),
        fixture("session/list with a folder and a place in the list", Q, "session/list", json!({"cwd": "/work", "cursor": "c2"}), Valid),
        fixture("session/list with the folder as a number", Q, "session/list", json!({"cwd": 5}), Bad("params.cwd: wants a string or null, got 5")),
        fixture("session/close", Q, "session/close", json!({"sessionId": "s1"}), Valid),
        fixture("session/close with no session", Q, "session/close", json!({}), Bad("params: wants \"sessionId\"")),
        fixture("session/delete", Q, "session/delete", json!({"sessionId": "s1"}), Valid),
        fixture("session/fork is for the unstable schema only", Q, "session/fork", json!({"sessionId": "s1", "cwd": "/work"}), Unstable),
        // modes and options
        fixture("session/set_mode", Q, "session/set_mode", json!({"sessionId": "s1", "modeId": "plan"}), Valid),
        fixture("session/set_mode with the key of another word", Q, "session/set_mode", json!({"sessionId": "s1", "mode": "plan"}), Bad("params: wants \"modeId\"")),
        fixture("session/set_config_option for a switch, typed", Q, "session/set_config_option", json!({"sessionId": "s1", "configId": "fast_mode", "type": "boolean", "value": true}), Valid),
        fixture(
            "session/set_config_option for a switch, untyped (C42: the way until r124)",
            Q,
            "session/set_config_option",
            json!({"sessionId": "s1", "configId": "fast_mode", "value": true}),
            Bad("params: none of the 2 variants fits: the boolean one wants \"type\""),
        ),
        fixture("session/set_config_option for a choice", Q, "session/set_config_option", json!({"sessionId": "s1", "configId": "effort", "value": "high"}), Valid),
        fixture("session/set_config_option with no option", Q, "session/set_config_option", json!({"sessionId": "s1", "value": "high"}), Bad("params: wants \"configId\"")),
        // the prompt, with each block that Cursio sends
        fixture("session/prompt with text", Q, "session/prompt", json!({"sessionId": "s1", "prompt": [{"type": "text", "text": "hi"}]}), Valid),
        fixture("session/prompt with a picture", Q, "session/prompt", json!({"sessionId": "s1", "prompt": [{"type": "image", "data": "iVBORw0KGgo=", "mimeType": "image/png"}]}), Valid),
        fixture("session/prompt with a link to a file", Q, "session/prompt", json!({"sessionId": "s1", "prompt": [{"type": "resource_link", "name": "a.txt", "uri": "file:///work/a.txt"}]}), Valid),
        fixture(
            "session/prompt with the text of a file",
            Q,
            "session/prompt",
            json!({"sessionId": "s1", "prompt": [{"type": "resource", "resource": {"uri": "file:///work/a.txt", "mimeType": "text/plain", "text": "hi"}}]}),
            Valid,
        ),
        fixture("session/prompt with the bytes of a file", Q, "session/prompt", json!({"sessionId": "s1", "prompt": [{"type": "resource", "resource": {"uri": "file:///work/a.bin", "blob": "AAAA"}}]}), Valid),
        fixture("session/prompt with sound", Q, "session/prompt", json!({"sessionId": "s1", "prompt": [{"type": "audio", "data": "AAAA", "mimeType": "audio/wav"}]}), Valid),
        fixture("session/prompt with a block that has no type", Q, "session/prompt", json!({"sessionId": "s1", "prompt": [{"text": "hi"}]}), Bad("params.prompt[0]: none of the 5 variants fits: the text one wants \"type\"")),
        fixture(
            "session/prompt with a block of a type that there is none of",
            Q,
            "session/prompt",
            json!({"sessionId": "s1", "prompt": [{"type": "video"}]}),
            Bad("params.prompt[0].type: wants one of \"text\", \"image\", \"audio\", \"resource_link\" or \"resource\", got \"video\""),
        ),
        fixture("session/prompt with a picture that has no bytes", Q, "session/prompt", json!({"sessionId": "s1", "prompt": [{"type": "image", "mimeType": "image/png"}]}), Bad("params.prompt[0]: none of the 5 variants fits: the image one wants \"data\"")),
        fixture("session/prompt with the words as a string", Q, "session/prompt", json!({"sessionId": "s1", "prompt": "hi"}), Bad("params.prompt: wants an array, got \"hi\"")),
        fixture("session/prompt with text that is a number", Q, "session/prompt", json!({"sessionId": "s1", "prompt": [{"type": "text", "text": 3}]}), Bad("params.prompt[0]: none of the 5 variants fits: the text one: text wants a string, got 3")),
        fixture(
            "session/prompt with a file that has neither text nor bytes",
            Q,
            "session/prompt",
            json!({"sessionId": "s1", "prompt": [{"type": "resource", "resource": {"uri": "file:///work/a.txt"}}]}),
            Bad("params.prompt[0].resource: none of the 2 variants fits: the TextResourceContents one wants \"text\""),
        ),
        fixture("session/prompt with no session", Q, "session/prompt", json!({"prompt": []}), Bad("params: wants \"sessionId\"")),
        // signing in
        fixture("authenticate", Q, "authenticate", json!({"methodId": "login"}), Valid),
        fixture("authenticate with no method", Q, "authenticate", json!({}), Bad("params: wants \"methodId\"")),
        // notices
        fixture("session/cancel", N, "session/cancel", json!({"sessionId": "s1"}), Valid),
        fixture("session/cancel with no session", N, "session/cancel", json!({}), Bad("params: wants \"sessionId\"")),
        fixture("session/prompt said as a notice", N, "session/prompt", json!({}), Bad("the schema has no notice of this name")),
        // what Cursio answers to the agent's own requests
        fixture("an answer to session/request_permission: the option picked", A, "session/request_permission", json!({"outcome": {"outcome": "selected", "optionId": "allow"}}), Valid),
        fixture("an answer to session/request_permission: cancelled", A, "session/request_permission", json!({"outcome": {"outcome": "cancelled"}}), Valid),
        fixture(
            "an answer to session/request_permission: selected with no option",
            A,
            "session/request_permission",
            json!({"outcome": {"outcome": "selected"}}),
            Bad("result.outcome: none of the 2 variants fits: the selected one wants \"optionId\""),
        ),
        fixture(
            "an answer to session/request_permission: the outcome as a word",
            A,
            "session/request_permission",
            json!({"outcome": "cancelled"}),
            Bad("result.outcome: none of the 2 variants fits: the cancelled one wants an object, got \"cancelled\""),
        ),
        fixture(
            "an answer to session/request_permission: an outcome that there is none of",
            A,
            "session/request_permission",
            json!({"outcome": {"outcome": "maybe"}}),
            Bad("result.outcome.outcome: wants one of \"cancelled\" or \"selected\", got \"maybe\""),
        ),
        fixture("an answer to fs/read_text_file", A, "fs/read_text_file", json!({"content": "abc"}), Valid),
        fixture("an answer to fs/read_text_file with no content", A, "fs/read_text_file", json!({}), Bad("result: wants \"content\"")),
        fixture("an answer to elicitation/create: accepted", A, "elicitation/create", json!({"action": "accept", "content": {"name": "a"}}), Valid),
        fixture("an answer to elicitation/create: declined", A, "elicitation/create", json!({"action": "decline"}), Valid),
        // what the agent says of itself (the recorded wires hold the real ones)
        fixture("the answer to session/new", A, "session/new", json!({"sessionId": "S1"}), Valid),
        fixture("the answer to session/new with no session", A, "session/new", json!({}), Bad("result: wants \"sessionId\"")),
        fixture("the answer to session/prompt that ends a turn", A, "session/prompt", json!({"stopReason": "end_turn"}), Valid),
        fixture(
            "the answer to session/prompt that ends for a reason there is none of",
            A,
            "session/prompt",
            json!({"stopReason": "tired"}),
            Bad("result.stopReason: wants one of \"end_turn\", \"max_tokens\", \"max_turn_requests\", \"refusal\" or \"cancelled\", got \"tired\""),
        ),
        // what an agent may say in `session/update` since SDK 2.12.0, in the shapes the schema gives: a plan by its id, a helper told and where it stands, and
        // the messages between sessions
        fixture("session/update: a plan of items, by its id", N, "session/update", said(json!({"sessionUpdate": "plan_update", "plan": {"type": "items", "planId": "plan", "entries": [{"content": "Read the parser", "priority": "high", "status": "in_progress"}]}})), Valid),
        fixture("session/update: a plan as markdown with the file that holds it", N, "session/update", said(json!({"sessionUpdate": "plan_update", "plan": {"type": "markdown", "planId": "plan-mode", "content": "# Plan\n\n1. Read it\n", "path": "/work/plan.md"}})), Valid),
        fixture("session/update: a plan taken away", N, "session/update", said(json!({"sessionUpdate": "plan_removed", "planId": "plan"})), Valid),
        fixture("session/update: a helper that is told and set to work", N, "session/update", said(json!({"sessionUpdate": "subagent_update", "sessionId": "s1:subagent:t1", "title": "hubble", "description": "explorer", "capabilities": {"cancel": {}}, "state": {"state": "running"}})), Valid),
        fixture("session/update: a helper that stopped on a fault", N, "session/update", said(json!({"sessionUpdate": "subagent_update", "sessionId": "s1:subagent:t1", "state": {"state": "idle", "stopReason": "error", "error": {"code": -32603, "message": "the model gave up"}}})), Valid),
        fixture("session/update: a helper whose state is cleared", N, "session/update", said(json!({"sessionUpdate": "subagent_update", "sessionId": "s1:subagent:t1", "state": null, "title": null})), Valid),
        fixture("session/update: a message between two sessions", N, "session/update", said(json!({"sessionUpdate": "session_message", "messageId": "m1", "senderSessionId": "s1", "recipientSessionId": "s1:subagent:t1", "content": [{"type": "text", "text": "look at the tests"}]})), Valid),
        fixture("session/update: a piece of such a message", N, "session/update", said(json!({"sessionUpdate": "session_message_chunk", "messageId": "m1", "content": {"type": "text", "text": "look at"}})), Valid),
        fixture("session/update: a call that points at another session", N, "session/update", said(json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "Ask hubble", "kind": "other", "status": "in_progress", "content": [{"type": "session", "sessionId": "s1:subagent:t1"}]})), Valid),
        fixture("session/update: a helper with no session", N, "session/update", said(json!({"sessionUpdate": "subagent_update", "title": "hubble"})), Bad("params.update: none of the 19 variants fits: the subagent_update one wants \"sessionId\"")),
        fixture("session/update: a plan as markdown with no words", N, "session/update", said(json!({"sessionUpdate": "plan_update", "plan": {"type": "markdown", "planId": "plan-mode"}})), Bad("params.update.plan: none of the 2 variants fits: the markdown one wants \"content\"")),
        // the unstable copy says of an MCP request that a call that names a tool call names its session too (`if` and `then`)
        fixture("mcp/message with a session and its tool call", Q, "mcp/message", json!({"serverId": "docs", "requestId": "r1", "method": "tools/list", "sessionId": "s1", "toolCallId": "t1"}), Unstable),
        fixture("mcp/message with neither", Q, "mcp/message", json!({"serverId": "docs", "requestId": "r1", "method": "tools/list"}), Unstable),
        fixture("mcp/message with a tool call and no session", Q, "mcp/message", json!({"serverId": "docs", "requestId": "r1", "method": "tools/list", "toolCallId": "t1"}), Bad("params: wants \"sessionId\"")),
        // names that no schema has
        fixture("a method that is an agent's own", Q, "cursor/ask_question", json!({"anything": 1}), Extension),
        fixture("a slip in the protocol's own names", Q, "session/promt", json!({}), Bad("no schema has this method, and it is not one of the known extensions")),
    ]
}

fn told(fixture: &Fixture) -> Verdict {
    table::check(fixture.kind, fixture.method, &fixture.payload)
}

#[test]
fn the_untyped_switch_is_refused_and_the_typed_one_is_taken() {
    // C42 of the real checks of 2026-10-29: until r124 the Thread's switch for Codex's fast mode and Claude's ultracode sent no "type", both real adapters
    // answered -32602, and every stand-in took it. This is what the stand-ins refuse now.
    let untyped = json!({"sessionId": "s1", "configId": "fast_mode", "value": true});
    let typed = json!({"sessionId": "s1", "configId": "fast_mode", "type": "boolean", "value": true});
    assert_eq!(
        table::check(Kind::Request, "session/set_config_option", &untyped),
        Verdict::Invalid("params: none of the 2 variants fits: the boolean one wants \"type\"".to_string()),
        "the shape of C42 is refused, in these words"
    );
    assert_eq!(table::check(Kind::Request, "session/set_config_option", &typed), Verdict::Valid, "the typed shape is taken");
    // The same for the other word of the pair: a switch that is turned off.
    assert!(matches!(table::check(Kind::Request, "session/set_config_option", &json!({"sessionId": "s1", "configId": "fast_mode", "value": false})), Verdict::Invalid(_)));
    assert_eq!(table::check(Kind::Request, "session/set_config_option", &json!({"sessionId": "s1", "configId": "fast_mode", "type": "boolean", "value": false})), Verdict::Valid);
}

#[test]
fn every_fixture_is_told_what_it_must_be_told() {
    let all = fixtures();
    let mut wrong = Vec::new();
    for fixture in &all {
        let said = told(fixture);
        let right = match (&fixture.want, &said) {
            (Want::Valid, Verdict::Valid) | (Want::Unstable, Verdict::Unstable) | (Want::Extension, Verdict::Extension) => true,
            (Want::Bad(words), Verdict::Invalid(why)) => why == words,
            _ => false,
        };
        if !right {
            wrong.push(format!("{}: {} {}: the checker says {:?}", fixture.name, fixture.method, fixture.payload, said));
        }
    }
    assert!(wrong.is_empty(), "{} of {} fixtures are told otherwise:\n{}", wrong.len(), all.len(), wrong.join("\n"));
}

#[test]
fn there_are_fixtures_of_each_kind_of_line_and_enough_of_them() {
    let all = fixtures();
    assert!(all.len() >= 30, "the pack asks for thirty fixtures at least, there are {}", all.len());
    let valid = all.iter().filter(|fixture| matches!(fixture.want, Want::Valid)).count();
    let bad = all.iter().filter(|fixture| matches!(fixture.want, Want::Bad(_))).count();
    assert!(valid >= 15 && bad >= 15, "valid and refused, both: {valid} valid, {bad} refused");
    for kind in [Kind::Request, Kind::Notification, Kind::Response] {
        assert!(all.iter().any(|fixture| fixture.kind == kind && matches!(fixture.want, Want::Valid)), "{kind:?} has no valid fixture");
        assert!(all.iter().any(|fixture| fixture.kind == kind && matches!(fixture.want, Want::Bad(_))), "{kind:?} has no refused fixture");
    }
    // Every method that the pack names has its fixture.
    for method in [
        "initialize", "session/new", "session/load", "session/resume", "session/list", "session/close", "session/set_mode", "session/set_config_option", "session/prompt", "session/cancel",
        "session/request_permission",
    ] {
        assert!(all.iter().any(|fixture| fixture.method == method), "{method} has no fixture");
    }
    let names: std::collections::HashSet<&str> = all.iter().map(|fixture| fixture.name).collect();
    assert_eq!(names.len(), all.len(), "a fixture's name says which one it is: no two alike");
}

#[test]
fn the_requests_of_the_recorded_wires_that_cursio_sent_fit_the_schema() {
    let mut seen = 0;
    let mut wrong = Vec::new();
    for name in cassette::wire_names() {
        let wire = cassette::Cassette::load(&name);
        if wire.is_rpc() {
            continue;
        }
        for line in wire.lines.iter().filter(|line| line.d == '>') {
            let value: Value = serde_json::from_str(&line.text).unwrap_or_else(|error| panic!("{name}, line {}: {error}", line.at));
            let method = value["method"].as_str().unwrap_or_else(|| panic!("{name}, line {}: no method", line.at));
            let kind = if value.get("id").is_some() { Kind::Request } else { Kind::Notification };
            seen += 1;
            if let Verdict::Invalid(why) = table::check(kind, method, &value["params"]) {
                wrong.push(format!("{name}, line {}: {method}: {why}", line.at));
            }
        }
    }
    assert!(seen >= 20, "the recorded wires hold more lines of Cursio than {seen}");
    assert!(wrong.is_empty(), "what Cursio said in a real recording does not fit the schema:\n{}", wrong.join("\n"));
}

/// The ids of a request are numbers or words; null is what the schema also takes and no request has.
#[test]
fn an_id_is_a_number_or_a_word() {
    assert_eq!(table::check_id(&json!(7)), Verdict::Valid);
    assert_eq!(table::check_id(&json!("a-7")), Verdict::Valid);
    for bad in [json!(null), json!(1.5), json!(true), json!({}), json!([1])] {
        assert!(matches!(table::check_id(&bad), Verdict::Invalid(_)), "{bad} is no id");
    }
}

#[test]
fn an_error_has_a_code_and_words() {
    assert_eq!(table::check_error(-32601, "Method not found", None), Verdict::Valid);
    assert_eq!(table::check_error(-32602, "Invalid params", Some(&json!({"why": "x"}))), Verdict::Valid);
    // A code outside the list is the schema's `Other`, and it is a number: any integer takes.
    assert_eq!(table::check_error(-31999, "ours", None), Verdict::Valid);
}

#[test]
fn a_list_that_is_shorter_than_the_schema_asks_is_refused_and_one_that_is_long_enough_is_not() {
    // SDK 2.12.0 (unstable): a suggestion of the next prompt holds at least one block, which is `minItems`, a keyword that the walk did not read.
    let doc = table::unstable();
    let walker = Walker::new(doc.root());
    let suggestion = &doc.root()["$defs"]["PromptSuggestion"];
    assert!(walker.fits(suggestion, &json!({"prompt": [{"type": "text", "text": "run the tests"}]})).is_ok());
    let refused = walker.fits(suggestion, &json!({"prompt": []})).map_err(|fail| fail.told("params"));
    assert_eq!(refused, Err("params.prompt: wants at least 1 item, got 0".to_string()));
    // The list that the update of suggestions carries is not asked for a length: an empty one withdraws what was offered.
    let update = &doc.root()["$defs"]["PromptSuggestionsUpdate"];
    assert!(walker.fits(update, &json!({"suggestions": []})).is_ok());
}

// ---- the schema's own copies

/// The keywords that a schema object has, the ones inside `properties` and the lists of variants included, with where they were met.
fn keywords_of(schema: &Value, at: &str, into: &mut Vec<(String, String)>) {
    let Some(object) = schema.as_object() else { return };
    for (key, inner) in object {
        into.push((key.clone(), at.to_string()));
        match key.as_str() {
            "properties" | "$defs" => {
                for (name, part) in inner.as_object().into_iter().flatten() {
                    keywords_of(part, &format!("{at}/{name}"), into);
                }
            }
            "items" | "not" | "additionalProperties" => keywords_of(inner, at, into),
            "anyOf" | "oneOf" | "allOf" => {
                for part in inner.as_array().into_iter().flatten() {
                    keywords_of(part, at, into);
                }
            }
            _ => {}
        }
    }
}

#[test]
fn the_walk_reads_every_keyword_of_both_copies() {
    // The keywords that the walk reads are `HANDLED`; the ones that are only notes are `ANNOTATIONS`. A new copy of the schema that brings another
    // is a keyword that would be passed over without a word: this is the test that says so.
    let mut met = std::collections::BTreeMap::new();
    for (copy, doc) in [("stable", table::stable()), ("unstable", table::unstable())] {
        let mut all = Vec::new();
        keywords_of(doc.root(), "", &mut all);
        for (keyword, at) in all {
            met.entry(keyword).or_insert_with(Vec::new).push(format!("{copy}{at}"));
        }
    }
    let unknown: Vec<String> = met.iter().filter(|(keyword, _)| !HANDLED.contains(&keyword.as_str()) && !ANNOTATIONS.contains(&keyword.as_str())).map(|(keyword, at)| format!("{keyword} (first at {})", at[0])).collect();
    assert!(unknown.is_empty(), "the schema has keywords that the walk does not read and no note names: {unknown:?}");
    // The other way: a keyword of the list that no copy uses is a line that does nothing.
    let idle: Vec<&&str> = HANDLED.iter().filter(|keyword| !met.contains_key(**keyword)).collect();
    assert!(idle.is_empty(), "keywords that the walk reads and no copy of the schema has: {idle:?}");
}

#[test]
fn every_reference_of_both_copies_is_to_a_definition_that_the_copy_has() {
    fn refs(value: &Value, into: &mut Vec<String>) {
        match value {
            Value::Object(object) => {
                for (key, inner) in object {
                    match (key.as_str(), inner) {
                        ("$ref", Value::String(target)) => into.push(target.clone()),
                        _ => refs(inner, into),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|item| refs(item, into)),
            _ => {}
        }
    }
    for (copy, doc) in [("stable", table::stable()), ("unstable", table::unstable())] {
        let defs = doc.root()["$defs"].as_object().unwrap_or_else(|| panic!("{copy} has no $defs"));
        let mut all = Vec::new();
        refs(doc.root(), &mut all);
        assert!(all.len() > 100, "{copy}: {} references is too few for this schema", all.len());
        let missing: Vec<&String> = all.iter().filter(|target| target.strip_prefix("#/$defs/").is_none_or(|name| !defs.contains_key(name))).collect();
        assert!(missing.is_empty(), "{copy}: references to what the copy does not have: {missing:?}");
    }
}

#[test]
fn each_method_of_a_copy_has_its_request_its_answer_or_its_notice_by_name() {
    // A definition with an `x-method` whose name ends in none of Request, Response and Notification would be left out of the table without a word.
    for (copy, doc) in [("stable", table::stable()), ("unstable", table::unstable())] {
        let defs = doc.root()["$defs"].as_object().expect("$defs");
        let methodical: Vec<&String> = defs.iter().filter(|(_, def)| def.get("x-method").is_some()).map(|(name, _)| name).collect();
        let named: Vec<&&String> = methodical.iter().filter(|name| name.ends_with("Request") || name.ends_with("Response") || name.ends_with("Notification")).collect();
        assert_eq!(named.len(), methodical.len(), "{copy}: definitions of a method that the table cannot sort: {methodical:?}");
        assert!(doc.methods().len() >= 25, "{copy} has {} methods", doc.methods().len());
    }
    // What the unstable copy adds is whole: it has every method of the stable one.
    let stable = table::stable().methods();
    let unstable = table::unstable().methods();
    assert!(stable.iter().all(|method| unstable.contains(method)), "the unstable copy lacks a method of the stable one");
    assert!(unstable.iter().any(|method| !stable.contains(method)), "the unstable copy adds nothing");
}

#[test]
fn every_extension_has_its_reason_and_is_in_no_copy_of_the_schema() {
    for (method, why) in EXTENSIONS {
        assert!(why.split_whitespace().count() >= 6, "{method}: a reason is a sentence, not a word: {why:?}");
        assert!(!table::stable().methods().iter().any(|own| own == method) && !table::unstable().methods().iter().any(|own| own == method), "{method} is in the schema: it is no extension");
    }
}
