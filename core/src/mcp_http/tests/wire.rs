//! The HTTP that the door reads: what a head may be, and how a body comes (whole, in pieces, in chunks), and the shapes it will not take.

use std::io::{Read, Write};
use std::time::Duration;

use serde_json::json;

use super::kit::{connect, door, raw, read_answer, request, usual};
use crate::mcp_http::Wish;
use crate::mcp_http::wire::{Has, Refused, parse_head};

fn head(text: &str) -> Result<crate::mcp_http::wire::Head, Refused> {
    parse_head(text.as_bytes())
}

#[test]
fn a_head_is_read_into_its_line_and_its_headers_with_names_in_lower_case() {
    let parsed = head("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:5\r\nAuthorization:\tBearer abc \r\nX-Two: 1\r\nx-two: 2").unwrap();
    assert_eq!((parsed.method.as_str(), parsed.target.as_str()), ("POST", "/mcp"));
    assert_eq!(parsed.header("host"), Has::One("127.0.0.1:5"));
    assert_eq!(parsed.header("authorization"), Has::One("Bearer abc"));
    assert_eq!(parsed.header("x-two"), Has::Many);
    assert_eq!(parsed.header("origin"), Has::No);
    assert!(head("GET / HTTP/1.0").is_ok());
}

#[test]
fn a_head_that_is_not_the_plain_shape_is_refused_whole() {
    let line = "POST /mcp HTTP/1.1";
    let bad = [
        ("two words", "GET /".to_string()),
        ("four words", "GET / HTTP/1.1 x".to_string()),
        ("a method in lower case", "get / HTTP/1.1".to_string()),
        ("a target that is no path", "GET http://x/ HTTP/1.1".to_string()),
        ("a target with a space in it", "GET /a\u{7f}b HTTP/1.1".to_string()),
        ("HTTP/2", "GET / HTTP/2".to_string()),
        ("a header with no colon", format!("{line}\r\nHost")),
        ("a header that goes on from the one before", format!("{line}\r\nHost: a\r\n folded: b")),
        ("a space before the colon", format!("{line}\r\nHost : a")),
        ("a header with no name", format!("{line}\r\n: a")),
        ("a NUL in a value", format!("{line}\r\nHost: a\0b")),
        ("a bare line feed in a value", format!("{line}\r\nHost: a\nOrigin: b")),
    ];
    for (what, text) in bad {
        assert!(matches!(head(&text), Err(Refused::Bad(_))), "{what}: {text:?}");
    }
    assert!(matches!(parse_head(b"GET / HTTP/1.1\r\nHost: \xff"), Err(Refused::Bad(_))), "bytes that are no text");
    let many: String = (0..70).map(|n| format!("\r\nX-{n}: 1")).collect();
    assert_eq!(head(&format!("{line}{many}")).unwrap_err(), Refused::HeadTooBig);
}

fn head_of(door: &crate::mcp_http::Door, more: &str) -> String {
    let mut text = String::from("POST /mcp HTTP/1.1\r\n");
    for (name, value) in usual(door) {
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    text.push_str(more);
    text.push_str("\r\n");
    text
}

#[test]
fn a_body_that_comes_in_pieces_is_put_together() {
    let Some((door, _)) = door(Wish { args: vec!["--panes".to_string()], pane: None, asker: None }) else { return };
    let message = json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}).to_string();
    let (first, second) = message.split_at(11);
    let mut stream = connect(&door);
    stream.write_all(head_of(&door, &format!("Content-Length: {}\r\n", message.len())).as_bytes()).unwrap();
    stream.write_all(first.as_bytes()).unwrap();
    stream.flush().unwrap();
    std::thread::sleep(Duration::from_millis(150));
    stream.write_all(second.as_bytes()).unwrap();
    let said = read_answer(&mut stream);
    assert_eq!((said.status, said.json()["result"].clone()), (200, json!({})), "{said:?}");
}

#[test]
fn a_chunked_body_is_put_together_with_its_extensions_and_trailers_let_go() {
    let Some((door, _)) = door(Wish { args: vec!["--panes".to_string()], pane: None, asker: None }) else { return };
    let message = json!({"jsonrpc": "2.0", "id": 3, "method": "ping"}).to_string();
    let (first, second) = message.split_at(20);
    let mut body = String::new();
    body.push_str(&format!("{:x};name=value\r\n{first}\r\n", first.len()));
    body.push_str(&format!("{:X}\r\n{second}\r\n", second.len()));
    body.push_str("0\r\nTrailer: x\r\n\r\n");
    let mut stream = connect(&door);
    stream.write_all(head_of(&door, "Transfer-Encoding: chunked\r\n").as_bytes()).unwrap();
    stream.write_all(body.as_bytes()).unwrap();
    let said = read_answer(&mut stream);
    assert_eq!((said.status, said.json()["id"].clone()), (200, json!(3)), "{said:?}");
}

#[test]
fn a_body_whose_shape_is_wrong_is_refused_with_a_word_and_nothing_is_run() {
    let Some((door, runner)) = door(Wish { args: vec!["--panes".to_string()], pane: None, asker: None }) else { return };
    let tool = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "pane_list", "arguments": {}}}).to_string();
    let refused = |more: &str, body: &str| {
        let mut stream = connect(&door);
        stream.write_all(head_of(&door, more).as_bytes()).unwrap();
        stream.write_all(body.as_bytes()).unwrap();
        read_answer(&mut stream).status
    };
    // Two lengths, a coding that is not chunked, both, a length that is no number, a chunk that is cut short or no number.
    assert_eq!(refused(&format!("Content-Length: {}\r\nContent-Length: {}\r\n", tool.len(), tool.len()), &tool), 400);
    assert_eq!(refused("Transfer-Encoding: gzip\r\n", &tool), 400);
    assert_eq!(refused(&format!("Transfer-Encoding: chunked\r\nContent-Length: {}\r\n", tool.len()), &tool), 400);
    for length in ["-1", "+5", "5 5", "0x10", ""] {
        assert_eq!(refused(&format!("Content-Length: {length}\r\n"), &tool), 400, "{length:?}");
    }
    assert_eq!(refused("Transfer-Encoding: chunked\r\n", "zz\r\nabc\r\n0\r\n\r\n"), 400);
    assert_eq!(refused("Transfer-Encoding: chunked\r\n", "3\r\nabcXY0\r\n\r\n"), 400);
    assert!(runner.calls().is_empty(), "{:?}", runner.calls());
}

#[test]
fn a_client_that_waits_to_be_told_to_go_on_is_told() {
    let Some((door, _)) = door(Wish { args: vec!["--panes".to_string()], pane: None, asker: None }) else { return };
    let message = json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}).to_string();
    let mut stream = connect(&door);
    stream.write_all(head_of(&door, &format!("Expect: 100-continue\r\nContent-Length: {}\r\n", message.len())).as_bytes()).unwrap();
    let mut interim = [0_u8; 25];
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    stream.read_exact(&mut interim).unwrap();
    assert_eq!(&interim, b"HTTP/1.1 100 Continue\r\n\r\n");
    stream.write_all(message.as_bytes()).unwrap();
    assert_eq!(read_answer(&mut stream).status, 200);
}

#[test]
fn a_connection_is_ended_after_its_one_answer_and_the_answer_is_never_kept() {
    let Some((door, _)) = door(Wish { args: vec!["--panes".to_string()], pane: None, asker: None }) else { return };
    let said = raw(&door, &request("POST", "/mcp", &usual(&door), &json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}).to_string()));
    assert_eq!(said.header("connection"), Some("close"));
    assert_eq!(said.header("cache-control"), Some("no-store"));
    assert_eq!(said.header("content-type"), Some("application/json"));
    assert_eq!(said.header("content-length").and_then(|length| length.parse::<usize>().ok()), Some(said.body.len()));
}

#[test]
fn a_client_that_is_still_sending_a_body_that_was_refused_is_told_so_and_is_not_reset() {
    use crate::mcp_http::door::MOST_BODY;
    let Some((door, runner)) = door(Wish { args: vec!["--panes".to_string()], pane: None, asker: None }) else { return };
    let mut stream = connect(&door);
    let length = MOST_BODY + 1;
    let mut head = String::from("POST /mcp HTTP/1.1\r\n");
    for (name, value) in usual(&door) {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!("Content-Length: {length}\r\n\r\n"));
    stream.write_all(head.as_bytes()).unwrap();
    // The door says no by the length, at once; a client that goes on sending must not find its answer taken away by a reset.
    let piece = vec![b'a'; 64 << 10];
    let mut sent = 0;
    while sent < length {
        let now = piece.len().min(length - sent);
        stream.write_all(&piece[..now]).expect("the door reads what it refused, so the client is not reset");
        sent += now;
    }
    let said = read_answer(&mut stream);
    assert_eq!(said.status, 413, "{said:?}");
    assert!(runner.calls().is_empty());
}
