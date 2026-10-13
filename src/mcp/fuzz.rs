//! Tests only: what the reader of an agent's JSON-RPC lines is given by an agent that says what it should not (see
//! `testkit::mutate`): lines that are cut, long, deep or not text, and calls that are not what they say they are.

use super::*;
use crate::testkit::mutate::{self, INPUTS, within};

/// What the server wrote, kept for the test.
#[derive(Clone, Default)]
struct Written(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Written {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn server() -> Arc<Server> {
    Arc::new(Server::new(&Options::default(), Box::new(NoRunner)).in_pane(None))
}

/// What the server answers to `input`, a line each, each read as JSON.
fn served(server: &Arc<Server>, input: &[u8]) -> Vec<Value> {
    let written = Written::default();
    serve(server, std::io::BufReader::new(input), Box::new(written.clone()), Duration::ZERO);
    let bytes = written.0.lock().unwrap().clone();
    String::from_utf8(bytes)
        .expect("what is said is text")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|error| panic!("an answer that is not JSON ({error}): {line}")))
        .collect()
}

fn corpus() -> Vec<Vec<u8>> {
    let lines = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"x","version":"1"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"pane_list","arguments":{}}}"#,
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"pane_send","arguments":{"pane":1,"text":"ls"}}}"#,
        r#"{"jsonrpc":"2.0","id":5,"method":"ping"}"#,
        r#"[{"jsonrpc":"2.0","id":6,"method":"ping"},{"jsonrpc":"2.0","id":7,"method":"tools/list"}]"#,
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":3}}"#,
        r#"{"jsonrpc":"2.0","id":"a","method":"nope","params":[1,2,3]}"#,
    ];
    let mut items: Vec<Vec<u8>> = lines.iter().map(|line| format!("{line}\n").into_bytes()).collect();
    items.push(lines.join("\n").into_bytes());
    items
}

#[test]
fn the_reader_of_calls_is_given_what_an_agent_might_say() {
    let server = server();
    mutate::run("mcp lines", &corpus(), INPUTS, 0x3c9, |input| {
        let answers = served(&server, input);
        let lines = input.iter().filter(|byte| **byte == b'\n').count() + 1;
        assert!(answers.len() <= lines, "{} answers to {lines} lines", answers.len());
        for answer in &answers {
            let one = |value: &Value| value["jsonrpc"] == "2.0";
            assert!(answer.as_array().map_or_else(|| one(answer), |batch| batch.iter().all(one)), "an answer that is not JSON-RPC: {answer}");
        }
    });
}

#[test]
fn a_line_that_is_not_text_is_answered_and_the_conversation_goes_on() {
    let mut input = b"\xff\xfe not text at all\n".to_vec();
    input.extend(br#"{"jsonrpc":"2.0","id":9,"method":"ping"}"#);
    input.push(b'\n');
    let answers = served(&server(), &input);
    assert_eq!(answers.len(), 2, "{answers:?}");
    assert_eq!(answers[0]["error"]["code"], -32700);
    assert_eq!(answers[1]["id"], 9);
}

#[test]
fn a_line_of_more_than_the_bound_is_refused_and_not_held_and_the_next_one_is_answered() {
    let mut input = vec![b'x'; MOST_LINE + (4 << 20)];
    input.extend(b"\n{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"ping\"}\n");
    let answers = within("a line of 20 MiB", 10, || served(&server(), &input));
    assert_eq!(answers.len(), 2, "{answers:?}");
    assert_eq!(answers[0]["error"]["code"], -32600);
    assert!(answers[0]["error"]["message"].as_str().unwrap().contains("16 MiB"), "{}", answers[0]);
    assert_eq!(answers[1]["id"], 9);
}

#[test]
fn what_is_deep_is_refused_and_does_not_end_the_server() {
    for (what, text) in [("arrays", "[".repeat(1_000_000)), ("objects", "{\"a\":".repeat(1_000_000))] {
        let mut input = text.into_bytes();
        input.extend(b"\n{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"ping\"}\n");
        let answers = within(what, 10, || served(&server(), &input));
        assert_eq!(answers.len(), 2, "{what}: {answers:?}");
        assert_eq!(answers[0]["error"]["code"], -32700, "{what}");
        assert_eq!(answers[1]["id"], 9, "{what}");
    }
}
