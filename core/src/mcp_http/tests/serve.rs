//! The tools over the door: the same ones, the same answers and the same refusals as `cursio mcp`, because it is the same function that
//! answers (`mcp::Server::answer`); and what happens to a call that waits when its client goes, takes it back, or the door is shut.

use std::net::TcpStream;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use super::kit::{self, Recorder, connect, door, post, raw, request, rpc, text_of, usual, wait_for};
use crate::mcp::{Cancel, Options, Server};
use crate::mcp_http::Wish;

fn wish(args: &[&str], pane: Option<u32>) -> Wish {
    Wish { args: args.iter().map(|word| word.to_string()).collect(), pane, asker: None }
}

/// What the stdio server says to a message, for the same tools in the same pane: the answer that the door must give too.
fn stdio_says(args: &[&str], pane: Option<u32>, message: &Value) -> Option<Value> {
    let words: Vec<String> = args.iter().map(|word| word.to_string()).collect();
    let options = Options::parse(&words).unwrap();
    Server::new(&options, Box::new(Recorder::new())).in_pane(pane).answer(message, &Cancel::default())
}

#[test]
fn every_answer_is_the_one_the_stdio_server_gives_for_the_same_message() {
    let args = ["--panes", "--git"];
    let Some((door, _)) = door(wish(&args, Some(7))) else { return };
    let messages = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "ping"}),
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"}),
        json!({"jsonrpc": "2.0", "id": 4, "method": "resources/list"}),
        json!({"jsonrpc": "2.0", "id": 5, "method": "prompts/list"}),
        json!({"jsonrpc": "2.0", "id": 6, "method": "no/such/method"}),
        // A tool that exists and is not given says why; one that does not exist is only not there.
        json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {"name": "git_commit", "arguments": {"message": "x"}}}),
        json!({"jsonrpc": "2.0", "id": 8, "method": "tools/call", "params": {"name": "no_such_tool", "arguments": {}}}),
        json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": {}}),
        json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "pane_send", "arguments": {"pane": 7, "text": "hi"}}}),
    ];
    for message in &messages {
        let over_http = post(&door, message);
        assert_eq!(over_http.status, 200, "{message}: {over_http:?}");
        let expected = stdio_says(&args, Some(7), message).expect("the stdio server answers a request");
        assert_eq!(over_http.json(), expected, "{message}");
    }
}

#[test]
fn the_tools_listed_are_the_ones_of_the_level_that_was_asked_for() {
    let Some((read, _)) = door(wish(&["--read-only", "--panes"], None)) else { return };
    let Some((all, _)) = door(wish(&["--all"], None)) else { return };
    let names = |door: &crate::mcp_http::Door| -> Vec<String> {
        rpc(door, "tools/list", json!({}))["result"]["tools"].as_array().unwrap().iter().map(|tool| tool["name"].as_str().unwrap().to_string()).collect()
    };
    let (few, many) = (names(&read), names(&all));
    assert!(few.contains(&"pane_list".to_string()) && !few.contains(&"pane_send".to_string()), "{few:?}");
    assert!(many.contains(&"pane_send".to_string()) && many.len() > few.len(), "{many:?}");
}

#[test]
fn a_tool_is_run_by_the_runner_of_the_server_and_what_it_says_comes_back() {
    let Some((door, runner)) = door(wish(&["--panes"], None)) else { return };
    let answer = rpc(&door, "tools/call", json!({"name": "pane_list", "arguments": {}}));
    assert_eq!(text_of(&answer), "ran", "{answer}");
    let calls = runner.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].argv, ["ps", "--json"]);
}

#[test]
fn what_the_stdio_server_refuses_for_the_pane_it_is_in_is_refused_here_and_nothing_is_run() {
    let Some((door, runner)) = door(wish(&["--all"], Some(7))) else { return };
    for (tool, extra) in [
        ("pane_send", json!({"text": "hello"})),
        ("pane_keys", json!({"keys": ["enter"]})),
        ("agent_prompt", json!({"prompt": "go"})),
        ("agent_answer", json!({"option": 1})),
        ("pane_close", json!({})),
        ("agent_stop", json!({})),
    ] {
        let mut given = extra.clone();
        given["pane"] = json!(7);
        let answer = rpc(&door, "tools/call", json!({"name": tool, "arguments": given}));
        assert_eq!(answer["result"]["isError"], true, "{tool}: {answer}");
        assert!(text_of(&answer).starts_with(&format!("{tool}: pane 7 is the pane you are running in")), "{tool}: {answer}");
    }
    assert!(runner.calls().is_empty(), "{:?}", runner.calls());
}

#[test]
fn a_notice_and_an_answer_are_accepted_with_nothing_said_back() {
    let Some((door, runner)) = door(wish(&["--panes"], None)) else { return };
    for message in [
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 99}}),
        json!({"jsonrpc": "2.0", "id": 5, "result": {}}),
    ] {
        let said = post(&door, &message);
        assert_eq!((said.status, said.body.as_str()), (202, ""), "{message}");
    }
    assert!(runner.calls().is_empty());
}

#[test]
fn a_batch_is_answered_one_by_one_and_a_batch_of_notices_is_accepted() {
    let Some((door, _)) = door(wish(&["--panes"], None)) else { return };
    let batch = json!([
        {"jsonrpc": "2.0", "id": 1, "method": "ping"},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 2, "method": "ping"},
    ]);
    let said = post(&door, &batch);
    assert_eq!(said.status, 200, "{said:?}");
    assert_eq!(said.json(), json!([{"jsonrpc": "2.0", "id": 1, "result": {}}, {"jsonrpc": "2.0", "id": 2, "result": {}}]));
    let quiet = post(&door, &json!([{"jsonrpc": "2.0", "method": "notifications/initialized"}]));
    assert_eq!(quiet.status, 202, "{quiet:?}");
    let empty = post(&door, &json!([]));
    assert_eq!(empty.json()["error"]["code"], -32600, "{empty:?}");
}

#[test]
fn what_is_not_json_is_told_so_and_what_is_json_and_no_request_is_answered_as_the_stdio_server_does() {
    let Some((door, _)) = door(wish(&["--panes"], None)) else { return };
    let bad = raw(&door, &request("POST", "/mcp", &usual(&door), "{not json"));
    assert_eq!(bad.status, 400, "{bad:?}");
    assert_eq!(bad.json()["error"]["code"], -32700, "{bad:?}");
    let number = post(&door, &json!(7));
    assert_eq!(number.status, 200, "{number:?}");
    assert_eq!(number.json(), stdio_says(&["--panes"], None, &json!(7)).unwrap());
}

// MENDED TO THE NEW FACT: a GET was refused with `Allow: POST` and the door took a POST and nothing else. It now takes the GET that asks for its stream of events too (`stream_notices`), so what it says it
// takes is `GET, POST`; a GET with no word of events in what it accepts (these have none) is still refused, as is every other method.
#[test]
fn only_a_post_and_the_get_of_the_stream_to_the_one_path_are_taken() {
    let Some((door, _)) = door(wish(&["--panes"], None)) else { return };
    for method in ["GET", "DELETE", "PUT", "HEAD", "OPTIONS"] {
        let said = raw(&door, &request(method, "/mcp", &usual(&door), ""));
        assert_eq!((said.status, said.header("allow")), (405, Some("GET, POST")), "{method}: {said:?}");
    }
    for path in ["/", "/mcp/", "/mcp?x=1", "/mcp/../mcp", "/MCP", "/sse"] {
        let said = raw(&door, &request("POST", path, &usual(&door), "{}"));
        assert_eq!(said.status, 404, "{path}: {said:?}");
    }
}

/// Starts a call that waits (`pane_wait` is run by a runner that holds it until it is taken back) from a thread of its own, and waits for
/// the runner to have it: what is then done to the call is what is tried.
fn start_a_call_that_waits(door: &crate::mcp_http::Door, runner: &Arc<Recorder>, id: u64) -> std::thread::JoinHandle<kit::Said> {
    runner.waits();
    let sent = request(
        "POST",
        "/mcp",
        &usual(door),
        &json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": "pane_wait", "arguments": {"pane": "3"}}}).to_string(),
    );
    let mut stream = connect(door);
    std::io::Write::write_all(&mut stream, &sent).unwrap();
    let handle = std::thread::spawn(move || kit::read_answer(&mut stream));
    wait_for("the runner to have the call", || !runner.calls().is_empty());
    handle
}

#[test]
fn a_call_that_the_client_takes_back_ends() {
    let Some((door, runner)) = door(wish(&["--panes"], None)) else { return };
    let waiting = start_a_call_that_waits(&door, &runner, 9);
    let said = post(&door, &json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 9}}));
    assert_eq!(said.status, 202, "{said:?}");
    wait_for("the call to be taken back", || runner.taken_back.load(Ordering::SeqCst));
    let ended = waiting.join().unwrap();
    // A call that was taken back has no answer to give: the client asked for none.
    assert_eq!(ended.status, 202, "{ended:?}");
}

#[test]
fn a_client_that_hangs_up_takes_back_what_it_asked_for() {
    let Some((door, runner)) = door(wish(&["--panes"], None)) else { return };
    runner.waits();
    let mut stream: TcpStream = connect(&door);
    let sent = request(
        "POST",
        "/mcp",
        &usual(&door),
        &json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "pane_wait", "arguments": {"pane": "3"}}}).to_string(),
    );
    std::io::Write::write_all(&mut stream, &sent).unwrap();
    wait_for("the runner to have the call", || !runner.calls().is_empty());
    drop(stream);
    wait_for("the call to be taken back", || runner.taken_back.load(Ordering::SeqCst));
}

#[test]
fn a_call_that_waits_does_not_stop_the_others() {
    let Some((door, runner)) = door(wish(&["--panes"], None)) else { return };
    let first = start_a_call_that_waits(&door, &runner, 1);
    let ping = rpc(&door, "ping", json!({}));
    assert_eq!(ping["result"], json!({}));
    // Let go of the call that waits, by the way a door lets go of everything.
    door.close();
    let ended = first.join().unwrap();
    assert!(ended.status == 202 || ended.status == 200, "{ended:?}");
    assert!(runner.taken_back.load(Ordering::SeqCst));
}

#[test]
fn shutting_the_door_lets_go_of_the_port_and_a_dropped_door_does_too() {
    let Some((door, _)) = door(wish(&["--panes"], None)) else { return };
    let address = door.address();
    assert!(!door.is_closed());
    door.close();
    assert!(door.is_closed());
    wait_for("the port to be let go of", || TcpStream::connect_timeout(&address, Duration::from_millis(200)).is_err());
    let Some((second, _)) = kit::door(wish(&["--panes"], None)) else { return };
    let address = second.address();
    drop(second);
    wait_for("the port of a dropped door to be let go of", || TcpStream::connect_timeout(&address, Duration::from_millis(200)).is_err());
}

#[test]
fn the_door_listens_on_the_loopback_address_only_on_a_port_of_the_systems_pick() {
    let Some((first, _)) = door(wish(&["--panes"], None)) else { return };
    let Some((second, _)) = door(wish(&["--panes"], None)) else { return };
    for door in [&first, &second] {
        let address = door.address();
        assert_eq!(address.ip().to_string(), "127.0.0.1", "never 0.0.0.0 and never ::");
        assert!(address.port() > 1024, "{address}");
        assert_eq!(door.url(), format!("http://127.0.0.1:{}/mcp", address.port()));
    }
    assert_ne!(first.address().port(), second.address().port());
}

#[test]
fn the_way_the_engine_opens_a_door_gives_a_loopback_url_and_a_door_that_answers() {
    let opened = match crate::mcp_http::open(wish(&["--panes"], None)) {
        Ok(door) => door,
        Err(error) if error.contains("ermission") => {
            eprintln!("SKIPPED: the sandbox refuses a listener: {error}");
            return;
        }
        Err(error) => panic!("the door did not open: {error}"),
    };
    assert!(opened.url().starts_with("http://127.0.0.1:"), "{}", opened.url());
    let said = post(&opened, &json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}));
    assert_eq!(said.status, 200, "{said:?}");
    assert_eq!(said.json(), json!({"jsonrpc": "2.0", "id": 1, "result": {}}));
}

#[test]
fn a_wish_that_cursio_mcp_would_refuse_opens_no_door() {
    let result = crate::mcp_http::open_with(wish(&["--no-such-option"], None), Box::new(Recorder::new()), crate::mcp_http::Limits::default());
    let Err(error) = result else { panic!("a door opened for a wish that `cursio mcp` refuses") };
    assert!(error.contains("--no-such-option"), "{error}");
}
