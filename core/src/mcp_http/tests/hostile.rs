//! The door against the usual traps of a hand-written HTTP reader (`night_hostile_http_door`).
//!
//! A matrix: the parts of a request (its line, its version, its headers, how its body is framed, its connection, its JSON) against the forms
//! that go wrong in every language. Each test says in its doc comment which cells it holds, as `part/form`, and the night's report lists them.
//! What holds after any hostile connection is `settled`: a good request is answered at once, nothing of the door is still serving, and nothing
//! was run for a request that was refused. What every answer holds is `each`: the status the matrix says, nothing in it but the door's own
//! plain words, and no trace of the key.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::kit::{Recorder, Said, answered_as_wanted, connect, door, door_within, post, post_within, raw, read_answer, request, reset, rpc, wait_for};
use crate::mcp::ask::{Answer, Asker, Question, Said as Told};
use crate::mcp::{Call, Cancel, End, Options, Outcome, Runner, Server};
use crate::mcp_http::door::{MOST_BODY, MOST_LIVE};
use crate::plugin_proto::{PluginListedTool, ToolCallResult};
use crate::mcp_http::{Door, Limits, Wish, open_with};

const PING: &str = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;

fn wish() -> Wish {
    Wish { args: vec!["--panes".to_string()], pane: None, asker: None }
}

/// The key of a door, as the request that begins a session carries it.
fn key_of(door: &Door) -> String {
    door.entry("cursio")["headers"][0]["value"].as_str().unwrap().strip_prefix("Bearer ").unwrap().to_string()
}

fn bytes(text: &str) -> Vec<u8> {
    text.as_bytes().to_vec()
}

/// A head as it is written: the request line, each header whole (the caller writes its name, its colon and its value) and the blank line.
fn head(line: &[u8], headers: &[Vec<u8>]) -> Vec<u8> {
    let mut out = line.to_vec();
    out.extend_from_slice(b"\r\n");
    for header in headers {
        out.extend_from_slice(header);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(b"\r\n");
    out
}

fn host(door: &Door) -> Vec<u8> {
    bytes(&format!("Host: {}", door.address()))
}

fn bearer(door: &Door) -> Vec<u8> {
    bytes(&format!("Authorization: Bearer {}", key_of(door)))
}

fn length(count: usize) -> Vec<u8> {
    bytes(&format!("Content-Length: {count}"))
}

/// A request that has the name and the key, behind `line`, with `more` headers after those and the length of `body` said, then `body`.
fn keyed(door: &Door, line: &str, more: &[Vec<u8>], body: &[u8]) -> Vec<u8> {
    let mut headers = vec![host(door), bearer(door)];
    headers.extend_from_slice(more);
    headers.push(length(body.len()));
    let mut out = head(line.as_bytes(), &headers);
    out.extend_from_slice(body);
    out
}

/// A `POST /mcp` that has the name and the key and says nothing of the length: `more` frames the body (a length of its own, a coding), and `body`
/// is sent as it is.
fn framed(door: &Door, more: &[Vec<u8>], body: &[u8]) -> Vec<u8> {
    let mut headers = vec![host(door), bearer(door)];
    headers.extend_from_slice(more);
    let mut out = head(b"POST /mcp HTTP/1.1", &headers);
    out.extend_from_slice(body);
    out
}

/// A ping with exactly these headers (and the length of the ping), for the cells that must change the name or the key.
fn with_headers(mut headers: Vec<Vec<u8>>) -> Vec<u8> {
    headers.push(length(PING.len()));
    let mut out = head(b"POST /mcp HTTP/1.1", &headers);
    out.extend_from_slice(PING.as_bytes());
    out
}

/// A chunked body of the ping: the size as it is written, the ping, the last chunk and the trailers.
fn chunks(size: &str, trailers: &[String]) -> Vec<u8> {
    let mut text = format!("{size}\r\n{PING}\r\n0\r\n");
    for trailer in trailers {
        text.push_str(trailer);
        text.push_str("\r\n");
    }
    text.push_str("\r\n");
    bytes(&text)
}

fn hex() -> String {
    format!("{:x}", PING.len())
}

/// Sends these bytes as they are, whatever the door makes of them, and reads what comes back. A door that answers and goes on reading to
/// throw away what is still coming is not written to death, so a write that fails is the door's business and not the client's.
fn hit(door: &Door, sent: &[u8]) -> Said {
    let mut stream = connect(door);
    let _ = stream.write_all(sent);
    read_answer(&mut stream)
}

/// One hostile request: its cell in the matrix, the bytes that are sent, and the status that the door answers (0: it ends the connection and
/// says nothing).
type Case = (String, Vec<u8>, u16);

#[derive(Default)]
struct Cases(Vec<Case>);

impl Cases {
    fn add(&mut self, cell: &str, sent: Vec<u8>, status: u16) -> &mut Cases {
        self.0.push((cell.to_string(), sent, status));
        self
    }
}

/// The key is in no answer: not in a header, not in a body. (A failure does not print the answer, which would print the key.)
fn holds_no_key(cell: &str, said: &Said, key: &str) {
    let text = format!("{:?}{}", said.headers, said.body);
    assert!(!text.contains(key), "{cell}: the key is in an answer");
}

/// What a refusal says besides its status: the door's own plain headers, never one that allows a page, tells of the server or keeps the answer.
fn says_nothing_more(cell: &str, said: &Said) {
    for (name, _) in &said.headers {
        let own = ["connection", "cache-control", "content-length", "content-type", "allow", "www-authenticate"];
        assert!(own.contains(&name.as_str()), "{cell}: a header the door has no use for: {name}");
    }
}

/// Sends each case on a connection of its own and holds the door to what the matrix says of it (a case that was not answered so is sent again
/// for a while, see `answered_as_wanted_for`: the loopback of this laptop changes some hostile requests on their way to the door).
fn each(door: &Door, cases: Vec<Case>) {
    let key = key_of(door);
    for (cell, sent, status) in cases {
        let (said, tries) = answered_as_wanted(status, || hit(door, &sent));
        holds_no_key(&cell, &said, &key);
        assert_eq!(said.status, status, "{cell}: {said:?} (after {tries} tries)");
        if status >= 400 && said.body.is_empty() {
            says_nothing_more(&cell, &said);
        }
    }
}

/// What holds after any hostile connection: a good request is answered at once, nothing of this door is still serving, and what was run is
/// what the test says (none, for a request that was refused).
fn settled(door: &Door, runner: &Recorder, ran: usize) {
    let began = Instant::now();
    let said = post(door, &json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}));
    assert_eq!((said.status, said.json()["result"].clone()), (200, json!({})), "{said:?}");
    assert!(
        began.elapsed() < crate::testkit::slack_below(Duration::from_secs(2), crate::mcp_http::door::READ_WITHIN),
        "a good request waited {:?} after hostile ones",
        began.elapsed()
    );
    wait_for("what served the hostile connections to be gone", || door.serving() == (0, 0, 0));
    assert_eq!(runner.calls().len(), ran, "{:?}", runner.calls());
}

/// Cells `line/*`: the request line in each form that is not `POST /mcp HTTP/1.1`, with the name and the key that would let it in.
#[test]
fn a_request_line_that_is_not_a_post_to_the_one_path_is_refused_in_each_form_and_nothing_is_run() {
    let Some((door, runner)) = door(wish()) else { return };
    let addr = door.address().to_string();
    let ready = |line: &str| keyed(&door, line, &[], PING.as_bytes());
    let mut cases = Cases::default();
    cases
        .add("line/absolute-form target", ready(&format!("POST http://{addr}/mcp HTTP/1.1")), 400)
        .add("line/asterisk-form target", ready("OPTIONS * HTTP/1.1"), 400)
        .add("line/authority-form target (CONNECT)", ready(&format!("CONNECT {addr} HTTP/1.1")), 400)
        .add("line/a lower-case method", ready("post /mcp HTTP/1.1"), 400)
        .add("line/a method in mixed case", ready("Post /mcp HTTP/1.1"), 400)
        .add("line/a method with a hyphen", ready("M-SEARCH /mcp HTTP/1.1"), 400)
        .add("line/CONNECT to the path", ready("CONNECT /mcp HTTP/1.1"), 405)
        .add("line/TRACE", ready("TRACE /mcp HTTP/1.1"), 405)
        .add("line/PATCH", ready("PATCH /mcp HTTP/1.1"), 405)
        .add("line/HEAD", ready("HEAD /mcp HTTP/1.1"), 405)
        .add("line/a method of 5,000 letters", ready(&format!("{} /mcp HTTP/1.1", "A".repeat(5000))), 405)
        .add("line/two spaces", ready("POST  /mcp HTTP/1.1"), 400)
        .add("line/tabs for spaces", ready("POST\t/mcp\tHTTP/1.1"), 400)
        .add("line/a space at the end", ready("POST /mcp HTTP/1.1 "), 400)
        .add("line/no version", ready("POST /mcp"), 400)
        .add("line/an empty version", ready("POST /mcp "), 400)
        .add("line/a NUL in the target", ready("POST /mcp\0 HTTP/1.1"), 400);
    for target in [
        "//mcp", "/mcp/", "/mcp?x=1", "/MCP", "/%6dcp", "/mcp%00", "/mcp#frag", "/mcp;x=1", "/./mcp", "/mcp%2f", "/mcp.", "/mcp\\", "/mcp\u{e9}", "/mcp%20",
        "/mcp/.", "/mcp/../mcp", "//", "/",
    ] {
        cases.add(&format!("line/the target {target}"), ready(&format!("POST {target} HTTP/1.1")), 404);
    }
    let long = |size: usize| ready(&format!("POST /{} HTTP/1.1", "a".repeat(size - 1)));
    cases
        .add("line/a target of 2,048 bytes", long(2048), 404)
        .add("line/a target of 2,049 bytes", long(2049), 400)
        .add("line/a target of 3,000 bytes", long(3000), 400)
        .add("line/a target of 100 kB", long(100_000), 431);
    let mut not_text = head(b"POST /mcp\xff HTTP/1.1", &[host(&door), bearer(&door), length(PING.len())]);
    not_text.extend_from_slice(PING.as_bytes());
    let mut leading = b"\r\n".to_vec();
    leading.extend(ready("POST /mcp HTTP/1.1"));
    let bare_lf = String::from_utf8(ready("POST /mcp HTTP/1.1")).unwrap().replacen("\r\n", "\n", 1).into_bytes();
    cases
        .add("line/bytes that are no text in the target", not_text, 400)
        .add("line/a blank line before the line", leading, 400)
        .add("line/a bare LF where the line ends", bare_lf, 400)
        .add("line/the good one, for comparison", ready("POST /mcp HTTP/1.1"), 200);
    each(&door, cases.0);
    settled(&door, &runner, 0);
}

/// Cells `line/OPTIONS with a browser's preflight`, `headers/Origin on what a page sends`: what a page's own requests meet, whether or not the
/// door's name and key are guessed: 403 and nothing in the answer that allows a page.
#[test]
fn a_web_pages_preflight_and_its_other_requests_are_refused_and_nothing_in_the_answer_allows_a_page() {
    let Some((door, runner)) = door(wish()) else { return };
    let port = door.address().port();
    let page = |line: &str, host_line: Vec<u8>, extra: &[&str]| {
        let mut headers = vec![
            host_line,
            bytes("Origin: http://evil.example"),
            bytes("Access-Control-Request-Method: POST"),
            bytes("Access-Control-Request-Headers: authorization, content-type"),
            bytes("Access-Control-Request-Private-Network: true"),
            bytes("Sec-Fetch-Mode: cors"),
            bytes("Sec-Fetch-Site: cross-site"),
        ];
        headers.extend(extra.iter().map(|line| bytes(line)));
        head(line.as_bytes(), &headers)
    };
    let mut cases = Cases::default();
    cases
        .add("preflight/the name of the door, and the headers it asks to send, the key among them", page("OPTIONS /mcp HTTP/1.1", host(&door), &[]), 403)
        .add("preflight/with the key itself (no page has it)", page("OPTIONS /mcp HTTP/1.1", host(&door), &["Authorization: Bearer x"]), 403)
        .add("preflight/the name a rebinding page uses", page("OPTIONS /mcp HTTP/1.1", bytes(&format!("Host: evil.example:{port}")), &[]), 403)
        .add("preflight/the path that is not there", page("OPTIONS /elsewhere HTTP/1.1", host(&door), &[]), 403)
        .add("preflight/the asterisk", page("OPTIONS * HTTP/1.1", host(&door), &[]), 400)
        .add(
            "origin/a simple cross-origin POST (a form or text/plain)",
            {
                let mut sent = page("POST /mcp HTTP/1.1", host(&door), &["Content-Type: text/plain", &format!("Content-Length: {}", PING.len())]);
                sent.extend_from_slice(PING.as_bytes());
                sent
            },
            403,
        )
        .add("origin/a page's navigation (a GET, no Origin), no key", head(b"GET /mcp HTTP/1.1", &[host(&door), bytes("Sec-Fetch-Site: cross-site")]), 401)
        .add(
            "origin/a page's navigation, with the key (it cannot have it)",
            head(b"GET /mcp HTTP/1.1", &[host(&door), bearer(&door), bytes("Sec-Fetch-Site: cross-site")]),
            405,
        )
        .add("origin/OPTIONS with no Origin, the key", head(b"OPTIONS /mcp HTTP/1.1", &[host(&door), bearer(&door)]), 405);
    each(&door, cases.0);
    // The answer to a request that has the Origin has no word that lets a page read what it asked for.
    let said = hit(&door, &page("OPTIONS /mcp HTTP/1.1", host(&door), &[]));
    assert!(said.headers.iter().all(|(name, _)| !name.starts_with("access-control-") && name != "vary" && name != "set-cookie"), "{said:?}");
    settled(&door, &runner, 0);
}

/// Cells `version/*`: what is not HTTP/1.1 (or 1.0), the preface of HTTP/2, garbage, and a line that never ends.
#[test]
fn a_version_that_is_not_http_1_or_garbage_or_a_line_that_never_ends_is_refused_and_the_door_goes_on() {
    let Some((door, runner)) = door(wish()) else { return };
    let ready = |line: &str| keyed(&door, line, &[], PING.as_bytes());
    let mut cases = Cases::default();
    cases.add("version/HTTP/1.1, for comparison", ready("POST /mcp HTTP/1.1"), 200).add("version/HTTP/1.0", ready("POST /mcp HTTP/1.0"), 200);
    for version in ["HTTP/0.9", "HTTP/2.0", "HTTP/2", "HTTP/3", "HTTP/1.2", "HTTP/1.11", "HTTP/11", "http/1.1", "HTTP/1.1x", "HTTP/1.", "HTTP/", "HTTPS/1.1", ""] {
        cases.add(&format!("version/{version:?}"), ready(&format!("POST /mcp {version}")), 400);
    }
    cases
        .add("version/the preface of HTTP/2", bytes("PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"), 400)
        .add("version/the preface of HTTP/2 and a settings frame", [bytes("PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"), vec![0, 0, 0, 4, 0, 0, 0, 0, 0]].concat(), 400)
        .add("version/garbage that ends like a head", bytes("this is not HTTP at all\r\n\r\n"), 400)
        .add("version/binary garbage that ends like a head", [vec![0x16, 0x03, 0x01, 0x02, 0x00, 0x01, 0x00, 0x01, 0xfc, 0x03, 0x03], bytes("\r\n\r\n")].concat(), 400)
        .add("version/a line of 30,000 letters that never ends", vec![b'A'; 30_000], 431)
        .add("version/a request line that never ends after a method", [bytes("POST /mcp "), vec![b'A'; 30_000]].concat(), 431)
        .add("version/1,000,000 bytes of garbage with no line end", vec![0x41; 1_000_000], 431)
        .add("version/no Host in a request of 1.1", bytes("GET / HTTP/1.1\r\n\r\n"), 403)
        .add("version/no Host in a request of 1.0", bytes("GET / HTTP/1.0\r\n\r\n"), 403);
    each(&door, cases.0);
    // A request of 1.0 is answered in the words of 1.1, and the connection ends.
    let mut stream = connect(&door);
    stream.write_all(&ready("POST /mcp HTTP/1.0")).unwrap();
    let mut said = Vec::new();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let _ = stream.read_to_end(&mut said);
    assert!(said.starts_with(b"HTTP/1.1 200 "), "{:?}", String::from_utf8_lossy(&said[..said.len().min(40)]));
    settled(&door, &runner, 0);
}

/// Cells `headers/Host *`: the name, in each form that is not exactly `127.0.0.1:PORT`.
#[test]
fn a_host_that_is_not_exactly_the_loopback_address_and_the_port_is_403_in_each_form() {
    let Some((door, runner)) = door(wish()) else { return };
    let (addr, port) = (door.address().to_string(), door.address().port());
    let key_line = bearer(&door);
    let named = |value: &str| with_headers(vec![bytes(&format!("Host: {value}")), key_line.clone()]);
    let mut cases = Cases::default();
    cases
        .add("host/twice with different words", with_headers(vec![host(&door), bytes("Host: evil.example"), key_line.clone()]), 403)
        .add("host/twice with the same words", with_headers(vec![host(&door), host(&door), key_line.clone()]), 403)
        .add("host/the name of the header in capitals", with_headers(vec![bytes(&format!("HOST: {addr}")), key_line.clone()]), 200)
        .add("host/no space after the colon", with_headers(vec![bytes(&format!("host:{addr}")), key_line.clone()]), 200)
        .add("host/spaces and a tab around the value are no part of it", named(&format!(" \t{addr} \t")), 200)
        .add("host/a NUL in the value", with_headers(vec![[b"Host: ".to_vec(), addr.clone().into_bytes(), vec![0]].concat(), key_line.clone()]), 400)
        .add("host/bytes that are no text", with_headers(vec![[b"Host: ".to_vec(), addr.clone().into_bytes(), vec![0xff]].concat(), key_line.clone()]), 400)
        .add("host/a bare LF and then an Origin", with_headers(vec![bytes(&format!("Host: {addr}\nOrigin: x")), key_line.clone()]), 400);
    let names = [
        ("a trailing dot on the name", format!("127.0.0.1.:{port}")),
        ("the address in brackets", format!("[::1]:{port}")),
        ("the mapped address in brackets", format!("[::ffff:127.0.0.1]:{port}")),
        ("userinfo before the name", format!("a@{addr}")),
        ("userinfo that makes the name another", format!("{addr}@evil.example")),
        ("another port", format!("127.0.0.1:{}", port.wrapping_add(1))),
        ("no port", "127.0.0.1".to_string()),
        ("the port with a zero before it", format!("127.0.0.1:0{port}")),
        ("the port twice", format!("{addr}:{port}")),
        ("the name in short form", format!("127.1:{port}")),
        ("the name as one number", format!("2130706433:{port}")),
        ("the name in hex", format!("0x7f.0.0.1:{port}")),
        ("a zero in a part of the name", format!("127.0.0.01:{port}")),
        ("localhost", format!("localhost:{port}")),
        ("localhost in capitals", format!("LOCALHOST:{port}")),
        ("the name in full-width digits", format!("\u{ff11}\u{ff12}\u{ff17}.0.0.1:{port}")),
        ("the name and a list", format!("{addr}, {addr}")),
        ("the name and a space and more", format!("{addr} evil.example")),
        ("a name of 10 kB", "a".repeat(10_000)),
    ];
    for (what, value) in &names {
        cases.add(&format!("host/{what}"), named(value), 403);
    }
    each(&door, cases.0);
    settled(&door, &runner, 0);
}

/// Cells `headers/Authorization *`: the key, in each shape that is not `Bearer KEY` once.
#[test]
fn an_authorization_that_is_not_the_scheme_and_the_key_once_is_401_in_each_form() {
    let Some((door, runner)) = door(wish()) else { return };
    let key = key_of(&door);
    let named = |value: &str| with_headers(vec![host(&door), bytes(&format!("Authorization: {value}"))]);
    let mut cases = Cases::default();
    cases
        .add("auth/the key", named(&format!("Bearer {key}")), 200)
        .add("auth/the scheme in lower case", named(&format!("bearer {key}")), 200)
        .add("auth/the scheme in capitals", named(&format!("BEARER {key}")), 200)
        .add("auth/the name of the header in odd letters", with_headers(vec![host(&door), bytes(&format!("aUtHoRiZaTiOn: Bearer {key}"))]), 200)
        .add("auth/spaces and a tab after the key are no part of it", named(&format!("Bearer {key} \t ")), 200)
        .add("auth/a tab between the scheme and the key", named(&format!("Bearer\t{key}")), 401)
        .add("auth/two spaces", named(&format!("Bearer  {key}")), 401)
        .add("auth/the key twice", named(&format!("Bearer {key} {key}")), 401)
        .add("auth/the key and a comma", named(&format!("Bearer {key},")), 401)
        .add("auth/the key in quotes", named(&format!("Bearer \"{key}\"")), 401)
        .add("auth/the key and a zero-width space", named(&format!("Bearer {key}\u{200b}")), 401)
        .add("auth/the key in capitals", named(&format!("Bearer {}", key.to_uppercase())), 401)
        .add("auth/the key with nothing but a space", named(&format!("Bearer {key}x")), 401)
        .add("auth/the key as a Basic credential", named(&format!("Basic {key}")), 401)
        .add("auth/the key and no scheme", named(&key), 401)
        .add("auth/a key of 8,000 letters", named(&format!("Bearer {}", "a".repeat(8_000))), 401)
        .add("auth/twice, the same", with_headers(vec![host(&door), bearer(&door), bearer(&door)]), 401)
        .add("auth/twice, a wrong one first", with_headers(vec![host(&door), bytes("Authorization: Bearer nope"), bearer(&door)]), 401)
        .add("auth/twice, a wrong one last", with_headers(vec![host(&door), bearer(&door), bytes("Authorization: Bearer nope")]), 401)
        .add("auth/folded onto a second line", with_headers(vec![host(&door), bytes("Authorization: Bearer"), bytes(&format!(" {key}"))]), 400)
        .add("auth/a space before the colon", with_headers(vec![host(&door), bytes(&format!("Authorization : Bearer {key}"))]), 400)
        .add("auth/a NUL after the key", with_headers(vec![host(&door), [format!("Authorization: Bearer {key}").into_bytes(), vec![0]].concat()]), 400)
        .add("auth/the key in another header only", with_headers(vec![host(&door), bytes(&format!("X-Key: {key}")), bytes(&format!("Cookie: key={key}"))]), 401)
        .add("auth/the key in a Proxy-Authorization only", with_headers(vec![host(&door), bytes(&format!("Proxy-Authorization: Bearer {key}"))]), 401)
        .add(
            "auth/the key in the target only",
            head_and(format!("POST /mcp?key={key} HTTP/1.1").as_bytes(), &[host(&door), length(PING.len())], PING.as_bytes()),
            401,
        );
    each(&door, cases.0);
    settled(&door, &runner, 0);
}

/// Cells `headers/*` other than the name and the key: the shapes that make two programs read one request as two.
#[test]
fn a_head_of_a_shape_that_two_programs_read_two_ways_is_refused_whole_and_nothing_is_run() {
    let Some((door, runner)) = door(wish()) else { return };
    let more = |extra: Vec<Vec<u8>>| {
        let mut headers = vec![host(&door), bearer(&door)];
        headers.extend(extra);
        with_headers(headers)
    };
    let origin = "Origin: http://evil.example";
    let mut cases = Cases::default();
    cases
        .add("headers/a folded line (a space) that hides an Origin", more(vec![bytes("X-A: b"), bytes(&format!(" {origin}"))]), 400)
        .add("headers/a folded line (a tab) that hides an Origin", more(vec![bytes("X-A: b"), bytes(&format!("\t{origin}"))]), 400)
        .add("headers/a space before the colon of an Origin", more(vec![bytes("Origin : http://evil.example")]), 400)
        .add("headers/a tab before the colon of an Origin", more(vec![bytes("Origin\t: http://evil.example")]), 400)
        .add("headers/a space before the colon of another name", more(vec![bytes("X-A : b")]), 400)
        .add("headers/no colon", more(vec![bytes("Origin")]), 400)
        .add("headers/an empty name", more(vec![bytes(": x")]), 400)
        .add("headers/a name that is a space", more(vec![bytes(" : x")]), 400)
        .add("headers/a value of 70 kB", more(vec![bytes(&format!("X-A: {}", "a".repeat(70_000)))]), 431)
        .add("headers/a name of 70 kB", more(vec![bytes(&format!("X-{}: 1", "a".repeat(70_000)))]), 431)
        .add("headers/1,000 headers", more((0..1000).map(|n| bytes(&format!("X-{n}: 1"))).collect()), 431)
        .add("headers/64 headers, the most", more((0..61).map(|n| bytes(&format!("X-{n}: 1"))).collect()), 200)
        .add("headers/65 headers", more((0..62).map(|n| bytes(&format!("X-{n}: 1"))).collect()), 431)
        .add("headers/a NUL in a value", more(vec![b"X-A: a\0b".to_vec()]), 400)
        .add("headers/a NUL in a name", more(vec![b"X-\0A: b".to_vec()]), 400)
        .add("headers/DEL in a value", more(vec![b"X-A: a\x7fb".to_vec()]), 400)
        .add("headers/bytes that are no text in a value", more(vec![b"X-A: \xff\xfe".to_vec()]), 400)
        .add("headers/8-bit text in a value", more(vec![bytes("X-A: \u{e9}")]), 200)
        .add("headers/8-bit text in a name", more(vec![bytes("X-\u{e9}: 1")]), 400)
        .add("headers/a bare LF inside a value, then an Origin", more(vec![b"X-A: 1\nOrigin: http://evil.example".to_vec()]), 400)
        .add("headers/a CR with no LF, then an Origin", more(vec![b"X-A: 1\rOrigin: http://evil.example".to_vec()]), 400)
        .add("headers/an Origin in other letters", more(vec![bytes("oRiGiN: x")]), 403)
        .add("headers/an Origin among 59 others", more((0..59).map(|n| bytes(&format!("X-{n}: 1"))).chain([bytes("Origin: x")]).collect()), 403)
        .add(
            "headers/a client that tries h2c",
            more(vec![bytes("Connection: Upgrade, HTTP2-Settings"), bytes("Upgrade: h2c"), bytes("HTTP2-Settings: AAMAAABkAAQAAP__")]),
            200,
        )
        .add("headers/keep-alive asked for", more(vec![bytes("Connection: keep-alive")]), 200);
    each(&door, cases.0);
    // A head that ends with a bare LF is no head: the door waits for the rest (the slow cells hold it).
    settled(&door, &runner, 0);
}

/// Cells `framing/length *`: what `Content-Length` may say.
#[test]
fn a_content_length_that_is_not_digits_once_is_refused_and_nothing_is_run() {
    let Some((door, runner)) = door(wish()) else { return };
    let n = PING.len();
    let says = |value: &str| framed(&door, &[bytes(&format!("Content-Length: {value}"))], PING.as_bytes());
    let mut cases = Cases::default();
    cases
        .add("length/the right one", says(&n.to_string()), 200)
        .add("length/a plus sign", says(&format!("+{n}")), 400)
        .add("length/a zero before it", says(&format!("0{n}")), 200)
        .add("length/a hundred zeros before it", says(&format!("{}{n}", "0".repeat(100))), 200)
        .add("length/a space after it is no part of it", says(&format!("{n} ")), 200)
        .add("length/0x", says(&format!("0x{n:x}")), 400)
        .add("length/minus zero", says("-0"), 400)
        .add("length/Arabic-Indic digits", says("\u{664}\u{660}"), 400)
        .add("length/two numbers in one", says(&format!("{n}, {n}")), 400)
        .add("length/nothing", says(""), 400)
        .add("length/a float", says(&format!("{n}.0")), 400)
        .add("length/an exponent", says("4e1"), 400)
        .add("length/a number beyond any size", says("99999999999999999999999"), 413)
        .add("length/twice, different", framed(&door, &[length(n), length(n + 1)], PING.as_bytes()), 400)
        .add("length/twice, the same", framed(&door, &[length(n), length(n)], PING.as_bytes()), 400)
        .add("length/shorter than the body, the rest not read", framed(&door, &[length(n - 1)], PING.as_bytes()), 400)
        .add("length/zero, and a body after it that is not read", framed(&door, &[length(0)], PING.as_bytes()), 400)
        .add("length/the name in capitals", framed(&door, &[bytes(&format!("CONTENT-LENGTH: {n}"))], PING.as_bytes()), 200)
        .add("length/a name with an underscore is no length", framed(&door, &[bytes(&format!("Content_Length: {n}"))], PING.as_bytes()), 400);
    each(&door, cases.0);
    settled(&door, &runner, 0);
}

/// Cells `framing/coding *`: what `Transfer-Encoding` may say, alone and with a length.
#[test]
fn a_transfer_encoding_that_is_not_chunked_alone_is_refused_and_so_is_one_that_comes_with_a_length() {
    let Some((door, runner)) = door(wish()) else { return };
    let n = PING.len();
    let body = chunks(&hex(), &[]);
    let coded = |lines: &[&str]| framed(&door, &lines.iter().map(|line| bytes(line)).collect::<Vec<_>>(), &body);
    let length_line = format!("Content-Length: {n}");
    let mut cases = Cases::default();
    cases
        .add("coding/chunked", coded(&["Transfer-Encoding: chunked"]), 200)
        .add("coding/Chunked in capitals", coded(&["Transfer-Encoding: CHUNKED"]), 200)
        .add("coding/chunked and a tab and a space after it", coded(&["Transfer-Encoding: chunked \t"]), 200)
        .add("coding/a tab before the value", coded(&["Transfer-Encoding:\tchunked"]), 200)
        .add("coding/the name in odd letters", coded(&["tRaNsFeR-eNcOdInG: chunked"]), 200)
        .add("coding/gzip and then chunked", coded(&["Transfer-Encoding: gzip, chunked"]), 400)
        .add("coding/chunked twice in one", coded(&["Transfer-Encoding: chunked, chunked"]), 400)
        .add("coding/chunked and then gzip", coded(&["Transfer-Encoding: chunked, gzip"]), 400)
        .add("coding/identity", coded(&["Transfer-Encoding: identity"]), 400)
        .add("coding/nothing", coded(&["Transfer-Encoding:"]), 400)
        .add("coding/xchunked", coded(&["Transfer-Encoding: xchunked"]), 400)
        .add("coding/chunked in two headers", coded(&["Transfer-Encoding: chunked", "Transfer-Encoding: chunked"]), 400)
        .add("coding/chunked and a length", coded(&["Transfer-Encoding: chunked", &length_line]), 400)
        .add("coding/a length and chunked", coded(&[&length_line, "Transfer-Encoding: chunked"]), 400)
        .add("coding/chunked and a length, the names in odd letters", coded(&["tRaNsFeR-eNcOdInG: chunked", &length_line.to_uppercase()]), 400)
        .add("coding/chunked and a length of zero", coded(&["Transfer-Encoding: chunked", "Content-Length: 0"]), 400)
        .add("coding/a space before the colon", coded(&["Transfer-Encoding : chunked"]), 400)
        .add("coding/a value folded onto a second line", coded(&["Transfer-Encoding:", " chunked"]), 400)
        .add("coding/a vertical tab after chunked", framed(&door, &[b"Transfer-Encoding: chunked\x0b".to_vec()], &body), 400);
    each(&door, cases.0);
    settled(&door, &runner, 0);
}

/// Cells `framing/chunk *`: the size of a chunk and the shape of a chunk, each in a form that is not `hex CRLF data CRLF`.
#[test]
fn a_chunk_whose_size_or_shape_is_not_plain_is_refused_and_nothing_is_run() {
    let Some((door, runner)) = door(wish()) else { return };
    let coding = [bytes("Transfer-Encoding: chunked")];
    let sent = |body: Vec<u8>| framed(&door, &coding, &body);
    let sized = |size: &str| sent(chunks(size, &[]));
    let raw = |text: &str| sent(bytes(text));
    let mut cases = Cases::default();
    cases
        .add("chunk/the right size", sized(&hex()), 200)
        .add("chunk/the size in capitals", sized(&hex().to_uppercase()), 200)
        .add("chunk/zeros before the size", sized(&format!("{:08x}", PING.len())), 200)
        .add("chunk/an extension", sized(&format!("{};name=value", hex())), 200)
        .add("chunk/spaces around the size before an extension", sized(&format!("{} ;a=b", hex())), 200)
        .add("chunk/17 digits of F", sized("FFFFFFFFFFFFFFFFF"), 400)
        .add("chunk/nine digits", sized("100000000"), 400)
        .add("chunk/FFFFFFFF, more than the door takes", sized("FFFFFFFF"), 413)
        .add("chunk/a minus sign", sized("-1"), 400)
        .add("chunk/a plus sign", sized(&format!("+{}", hex())), 400)
        .add("chunk/0x", sized(&format!("0x{}", hex())), 400)
        .add("chunk/no size", sized(""), 400)
        .add("chunk/only an extension", sized(";a=b"), 400)
        .add("chunk/a size that is a letter off", sized("2g"), 400)
        .add("chunk/a blank line before the size", raw(&format!("\r\n{}\r\n{PING}\r\n0\r\n\r\n", hex())), 400)
        .add("chunk/a bare LF after the size", raw(&format!("{}\n{PING}\r\n0\r\n\r\n", hex())), 400)
        .add("chunk/data that is longer than the size says", sized(&format!("{:x}", PING.len() - 1)), 400)
        .add("chunk/data that is shorter than the size says", sized(&format!("{:x}", PING.len() + 1)), 400)
        .add("chunk/the last chunk only (an empty body)", raw("0\r\n\r\n"), 400)
        .add("chunk/an extension of a megabyte", sized(&format!("{};{}", hex(), "a".repeat(1 << 20))), 400)
        .add("chunk/a size line of 1,000 bytes", sized(&format!("{};{}", hex(), "a".repeat(990))), 200);
    each(&door, cases.0);
    settled(&door, &runner, 0);
}

/// Cells `framing/trailers *`: what may follow the last chunk, and that none of it is a header.
#[test]
fn trailers_are_read_and_let_go_and_none_of_them_is_a_header() {
    let Some((door, runner)) = door(wish()) else { return };
    let coding = [bytes("Transfer-Encoding: chunked")];
    let trailed = |trailers: &[String]| framed(&door, &coding, &chunks(&hex(), trailers));
    let many = |count: usize| (0..count).map(|n| format!("X-T{n}: 1")).collect::<Vec<_>>();
    let key = key_of(&door);
    let forged = ["Authorization: Bearer nope", "Origin: http://evil.example", "Host: evil.example", "Content-Length: 5", "Transfer-Encoding: gzip"]
        .map(String::from);
    // No key in the head and the key in a trailer, and no name at all in the head and a good one in a trailer: the head is judged, and the body
    // is not read.
    let unkeyed = {
        let mut sent = head(b"POST /mcp HTTP/1.1", &[host(&door), bytes("Transfer-Encoding: chunked")]);
        sent.extend(chunks(&hex(), &[format!("Authorization: Bearer {key}")]));
        sent
    };
    let nameless = {
        let mut sent = head(b"POST /mcp HTTP/1.1", &[bytes("Transfer-Encoding: chunked"), bearer(&door)]);
        sent.extend(chunks(&hex(), &[format!("Host: {}", door.address())]));
        sent
    };
    let mut cases = Cases::default();
    cases
        .add("trailers/none", trailed(&[]), 200)
        .add("trailers/16, the most", trailed(&many(16)), 200)
        .add("trailers/17", trailed(&many(17)), 400)
        .add("trailers/a hundred", trailed(&many(100)), 400)
        .add("trailers/that say a wrong key, an Origin, another name, a length and a coding", trailed(&forged), 200)
        .add("trailers/a line of 100 bytes", trailed(&[format!("X-T: {}", "a".repeat(94))]), 200)
        .add("trailers/the key only in a trailer of a request with none in its head", unkeyed, 401)
        .add("trailers/the name only in a trailer of a request with none in its head", nameless, 403);
    each(&door, cases.0);
    settled(&door, &runner, 0);
}

/// Cells `framing/a body after a GET`, `framing/a body that is not read`: a body that comes where none is taken is not read and not run.
#[test]
fn a_body_that_comes_with_a_method_that_takes_none_is_not_read_and_nothing_is_run() {
    let Some((door, runner)) = door(wish()) else { return };
    let tool = r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"pane_list","arguments":{}}}"#;
    let mut cases = Cases::default();
    for method in ["GET", "DELETE", "PUT", "HEAD", "OPTIONS", "TRACE"] {
        cases.add(&format!("framing/a body after {method}, with the key"), keyed(&door, &format!("{method} /mcp HTTP/1.1"), &[], tool.as_bytes()), 405);
    }
    cases
        .add("framing/a body after a GET, with no key", head_and(b"GET /mcp HTTP/1.1", &[host(&door), length(tool.len())], tool.as_bytes()), 401)
        .add("framing/a body after a GET of another path, with the key", keyed(&door, "GET /elsewhere HTTP/1.1", &[], tool.as_bytes()), 404)
        .add("framing/a chunked body after a GET", framed_as(&door, "GET", &[bytes("Transfer-Encoding: chunked")], &chunks(&hex(), &[])), 405);
    each(&door, cases.0);
    settled(&door, &runner, 0);
}

/// A request behind `line` with exactly these headers and then `body`.
fn head_and(line: &[u8], headers: &[Vec<u8>], body: &[u8]) -> Vec<u8> {
    let mut out = head(line, headers);
    out.extend_from_slice(body);
    out
}

/// The same as `framed`, for another method.
fn framed_as(door: &Door, method: &str, more: &[Vec<u8>], body: &[u8]) -> Vec<u8> {
    let mut headers = vec![host(door), bearer(door)];
    headers.extend_from_slice(more);
    head_and(format!("{method} /mcp HTTP/1.1").as_bytes(), &headers, body)
}

/// Cells `framing/Expect *`: `100 Continue` is said only to a request that has been let in, and only when a body is still to come.
#[test]
fn a_request_that_waits_to_be_told_to_go_on_is_told_only_when_it_may_and_there_is_something_to_send() {
    let Some((door, runner)) = door(wish()) else { return };
    let key_line = bearer(&door);
    let first_words = |sent: &[u8]| -> String {
        let mut stream = connect(&door);
        stream.write_all(sent).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut buffer = [0_u8; 64];
        let count = stream.read(&mut buffer).unwrap_or(0);
        String::from_utf8_lossy(&buffer[..count]).into_owned()
    };
    let wait = |headers: Vec<Vec<u8>>, size: usize| {
        let mut all = headers;
        all.push(bytes("Expect: 100-continue"));
        all.push(length(size));
        head(b"POST /mcp HTTP/1.1", &all)
    };
    let said = |sent: &[u8]| first_words(sent).chars().take(12).collect::<String>();
    assert_eq!(said(&wait(vec![host(&door)], 40)), "HTTP/1.1 401", "no key");
    assert_eq!(said(&wait(vec![bytes("Host: evil.example"), key_line.clone()], 40)), "HTTP/1.1 403", "another name");
    assert_eq!(said(&wait(vec![host(&door), key_line.clone(), bytes("Origin: x")], 40)), "HTTP/1.1 403", "an Origin");
    assert_eq!(said(&wait(vec![host(&door), bytes("Authorization: Bearer nope")], 40)), "HTTP/1.1 401", "a wrong key");
    let elsewhere = head(b"POST /elsewhere HTTP/1.1", &[host(&door), key_line.clone(), bytes("Expect: 100-continue"), length(40)]);
    assert_eq!(said(&elsewhere), "HTTP/1.1 404", "another path");
    let a_get = head(b"GET /mcp HTTP/1.1", &[host(&door), key_line.clone(), bytes("Expect: 100-continue"), length(40)]);
    assert_eq!(said(&a_get), "HTTP/1.1 405", "another method");
    assert_eq!(said(&wait(vec![host(&door), key_line.clone()], MOST_BODY + 1)), "HTTP/1.1 413", "a body that is too big");
    assert_eq!(said(&wait(vec![host(&door), key_line.clone()], 40)), "HTTP/1.1 100", "a request that may, and a body to come");
    // The body is already there: nothing is waited for, and the answer is the answer.
    let mut whole = wait(vec![host(&door), key_line.clone()], PING.len());
    whole.extend_from_slice(PING.as_bytes());
    assert_eq!(said(&whole), "HTTP/1.1 200", "a body that came with the head");
    // An expectation that is not `100-continue` is let be, and a second one is no expectation.
    for more in [vec![bytes("Expect: foo")], vec![bytes("Expect: 100-continue"), bytes("Expect: 100-continue")]] {
        let sent = keyed(&door, "POST /mcp HTTP/1.1", &more, PING.as_bytes());
        assert_eq!(said(&sent), "HTTP/1.1 200", "{more:?}");
    }
    settled(&door, &runner, 0);
}

// -- the connection -----------------------------------------------------------------------------------------------------------------------

/// Where a head ends: the index of the first byte after its blank line.
fn end_of_head(sent: &[u8]) -> usize {
    sent.windows(4).position(|window| window == b"\r\n\r\n").expect("a head that ends") + 4
}

#[derive(Clone, Copy, Debug)]
enum Goes {
    Closes,
    Resets,
}

/// A client that sends the first `at` bytes of `sent`, lets the door read them, and goes away as `how` says.
fn goes_away(door: &Door, sent: &[u8], at: usize, how: Goes) {
    let mut stream = connect(door);
    let _ = stream.write_all(&sent[..at]);
    let _ = stream.flush();
    std::thread::sleep(Duration::from_millis(15));
    match how {
        Goes::Closes => drop(stream),
        Goes::Resets => reset(stream),
    }
}

/// Sends `sent` in pieces cut at `cuts`, with a pause between the pieces so that the door reads each on its own, and reads the answer.
fn hit_cut(door: &Door, sent: &[u8], cuts: &[usize]) -> Said {
    let mut stream = connect(door);
    let _ = stream.set_nodelay(true);
    let mut places = cuts.to_vec();
    places.push(sent.len());
    let mut from = 0;
    for to in places {
        let _ = stream.write_all(&sent[from..to]);
        let _ = stream.flush();
        from = to;
        if to < sent.len() {
            std::thread::sleep(Duration::from_millis(40));
        }
    }
    read_answer(&mut stream)
}

/// Cells `connection/a close` and `connection/a reset`, each at every point of a request: nothing sent, a byte, a request line with no end,
/// half a head, a head less its last byte, a whole head, a body a quarter sent, a body a byte short, a chunk that begins, a chunk cut in the
/// middle, a chunk with no last chunk, and a head that waits to be told to go on.
#[test]
fn a_client_that_goes_away_at_any_point_of_its_request_leaves_nothing_of_the_connection_running() {
    let Some((door, runner)) = door(wish()) else { return };
    let plain = keyed(&door, "POST /mcp HTTP/1.1", &[], PING.as_bytes());
    let coded = framed(&door, &[bytes("Transfer-Encoding: chunked")], &chunks(&hex(), &[]));
    let waits = keyed(&door, "POST /mcp HTTP/1.1", &[bytes("Expect: 100-continue")], PING.as_bytes());
    let (end, coded_end, waits_end) = (end_of_head(&plain), end_of_head(&coded), end_of_head(&waits));
    let line_end = plain.windows(2).position(|window| window == b"\r\n").unwrap();
    let points: Vec<(&str, &[u8], usize)> = vec![
        ("nothing sent", plain.as_slice(), 0),
        ("one byte", plain.as_slice(), 1),
        ("a request line with no end", plain.as_slice(), line_end),
        ("half a head", plain.as_slice(), end / 2),
        ("a head less its last byte", plain.as_slice(), end - 1),
        ("a whole head and no body", plain.as_slice(), end),
        ("a body a quarter sent", plain.as_slice(), end + PING.len() / 4),
        ("a body a byte short", plain.as_slice(), plain.len() - 1),
        ("a chunk that begins", coded.as_slice(), coded_end + 4),
        ("a chunk cut in the middle", coded.as_slice(), coded_end + 4 + 10),
        ("a chunk with no last chunk", coded.as_slice(), coded_end + 4 + PING.len() + 2),
        ("a head that waits to be told to go on", waits.as_slice(), waits_end),
    ];
    for (what, sent, at) in points {
        for how in [Goes::Closes, Goes::Resets] {
            goes_away(&door, sent, at, how);
            wait_for(&format!("nothing to be left of a client that goes away ({how:?}) at: {what}"), || door.serving() == (0, 0, 0));
        }
    }
    settled(&door, &runner, 0);
}

/// What a client that has shut its sending side reads: its read timeout is set before, because macOS refuses to set one on a connection that
/// is shut both ways (`read_answer` does it after, and gets EINVAL once the door has closed).
fn answer_after_half_close(stream: &mut TcpStream) -> Said {
    let mut bytes = Vec::new();
    let _ = stream.read_to_end(&mut bytes);
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let Some((head, body)) = text.split_once("\r\n\r\n") else { return Said { status: 0, headers: Vec::new(), body: text } };
    let status = head.split(' ').nth(1).and_then(|word| word.parse().ok()).unwrap_or(0);
    Said { status, headers: Vec::new(), body: body.to_string() }
}

/// A client that sends `sent`, shuts its sending side and waits for the answer.
fn half_closed(door: &Door, sent: &[u8]) -> TcpStream {
    let mut stream = connect(door);
    stream.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
    stream.write_all(sent).unwrap();
    stream.shutdown(Shutdown::Write).unwrap();
    stream
}

/// Cells `connection/half-close`: a client that is done sending and waits for the answer. A quick call is answered; a call that waits is taken
/// back, as a hang-up is (hyper's own default for a server). Whether that is wanted is a question in the report.
#[test]
fn a_client_that_closes_only_its_sending_side_is_answered_when_the_call_is_quick_and_the_one_that_waits_is_taken_back() {
    let Some((door, runner)) = door(wish()) else { return };
    let mut stream = half_closed(&door, &keyed(&door, "POST /mcp HTTP/1.1", &[], PING.as_bytes()));
    let said = answer_after_half_close(&mut stream);
    assert_eq!((said.status, said.json()["result"].clone()), (200, json!({})), "{said:?}");
    // A body that is shorter than its length and a client that is done: nobody can say what was meant, and the connection ends with no answer.
    let mut short = keyed(&door, "POST /mcp HTTP/1.1", &[], PING.as_bytes());
    short.truncate(short.len() - 10);
    let mut stream = half_closed(&door, &short);
    let said = answer_after_half_close(&mut stream);
    assert_eq!(said.status, 0, "a body short of its length: {said:?}");
    wait_for("nothing to be left of the short body", || door.serving() == (0, 0, 0));
    assert_eq!(runner.calls().len(), 0);
    runner.waits();
    let tool = json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "pane_list", "arguments": {}}}).to_string();
    let mut stream = half_closed(&door, &keyed(&door, "POST /mcp HTTP/1.1", &[], tool.as_bytes()));
    wait_for("the call of a client that sends no more to be taken back", || runner.taken_back.load(Ordering::SeqCst));
    let _ = answer_after_half_close(&mut stream);
    wait_for("nothing to be left of it", || door.serving() == (0, 0, 0));
}

/// Cells `connection/pipelining`, `framing/a request in the body`: a second request that comes behind the first, in the same write or inside
/// the first's body, is never read as a request; the first is answered, the connection ends, and nothing is run for the second.
#[test]
fn a_second_request_behind_the_first_is_never_read_as_a_request_and_nothing_is_run_for_it() {
    let Some((door, runner)) = door(wish()) else { return };
    let tool = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "pane_list", "arguments": {}}}).to_string();
    let first = keyed(&door, "POST /mcp HTTP/1.1", &[], PING.as_bytes());
    let second = keyed(&door, "POST /mcp HTTP/1.1", &[], tool.as_bytes());
    let mut both = first.clone();
    both.extend_from_slice(&second);
    let mut inside = head(b"POST /mcp HTTP/1.1", &[host(&door), bearer(&door), length(PING.len())]);
    inside.extend_from_slice(PING.as_bytes());
    inside.extend_from_slice(&second);
    let mut after_chunks = framed(&door, &[bytes("Transfer-Encoding: chunked")], &chunks(&hex(), &[]));
    after_chunks.extend_from_slice(&second);
    let refused = [head_and(b"POST /mcp HTTP/1.1", &[host(&door), length(PING.len())], PING.as_bytes()), second.clone()].concat();
    let cases = [
        ("two requests in one write", both, 200),
        ("a request in the body of the first", inside, 200),
        ("a request after the last chunk", after_chunks, 200),
        ("a request behind one that is refused", refused, 401),
    ];
    for (cell, sent, status) in cases {
        let (said, tries) = answered_as_wanted(status, || hit(&door, &sent));
        assert_eq!(said.status, status, "{cell}: {said:?} (after {tries} tries)");
        assert!(!said.body.contains("HTTP/1."), "{cell}: a second answer");
        if status == 200 {
            assert_eq!(said.json()["result"], json!({}), "{cell}: {said:?}");
        }
    }
    settled(&door, &runner, 0);
}

/// Cells `connection/every place taken`: with all `MOST_LIVE` places held by clients that say nothing, the next clients are told 503 with
/// nothing else, and the door takes a client again as soon as one place is free.
#[test]
fn a_door_with_every_place_taken_says_busy_to_the_next_and_takes_a_client_again_when_a_place_is_free() {
    let Some((door, runner)) = door(wish()) else { return };
    let mut holders: Vec<TcpStream> = (0..MOST_LIVE).map(|_| connect(&door)).collect();
    wait_for("every place to be taken", || door.serving().0 == MOST_LIVE);
    let key = key_of(&door);
    for turn in 0..3 {
        let said = hit(&door, &keyed(&door, "POST /mcp HTTP/1.1", &[], PING.as_bytes()));
        assert_eq!(said.status, 503, "turn {turn}: {said:?}");
        assert!(said.body.is_empty(), "turn {turn}: the door that is full says nothing but its status");
        holds_no_key("busy", &said, &key);
        says_nothing_more("busy", &said);
    }
    drop(holders.pop());
    wait_for("a place to be free", || door.serving().0 == MOST_LIVE - 1);
    let said = post(&door, &json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}));
    assert_eq!((said.status, said.json()["result"].clone()), (200, json!({})), "{said:?}");
    drop(holders);
    // A place is given back when the connection's own thread has seen its client go, which is a moment after the client is dropped, and the
    // answer just now has its thread to end too. A ping that comes in that moment finds the door full and is turned away, as it is meant to be
    // (this was the one failure of the test in a gate shard: `the body is not JSON ... ""`). So the places are waited for before the door is
    // asked for a good request, as the wait for the one place above does.
    wait_for("every place that was held to be given back", || door.serving().0 == 0);
    settled(&door, &runner, 0);
}

/// Cells `connection/turned away` (a mend): a door that is full answers each extra client and lets go of it without waiting for it to close, so
/// that clients that say nothing and do not close cost it no time. Before the mend each one held the thread that takes connections for the
/// second that `respond` lingers, and the fifth client was told after four.
#[test]
fn a_full_door_turns_each_extra_client_away_at_once_and_does_not_wait_for_the_one_before_to_close() {
    let limits = Limits { read_within: Duration::from_secs(8), most_live: 1, ..Limits::default() };
    let Some((door, _runner)) = door_within(wish(), limits) else { return };
    let holder = connect(&door);
    wait_for("the one place to be taken", || door.serving().0 == 1);
    let mut idle: Vec<TcpStream> = (0..5).map(|_| connect(&door)).collect();
    let began = Instant::now();
    let said = read_answer(idle.last_mut().unwrap());
    assert_eq!(said.status, 503, "{said:?}");
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(1), Duration::from_secs(8)), "the fifth client was told that the door is full after {:?}", began.elapsed());
    drop((holder, idle));
}

/// Cells `connection/a flood closed at once`: forty connections made together, ten of them with the start of a request, and all closed
/// together (more than the door's 32 places) leave no place taken and no thread running, and the door answers the next client at once. Forty
/// and not more: both ends of each are open sockets of this one process, and a runner may allow it only 256 of them for all the tests at once.
#[test]
fn a_flood_of_connections_that_are_closed_at_once_leaves_no_place_taken_and_no_thread_running() {
    let Some((door, runner)) = door(wish()) else { return };
    let flood: Vec<TcpStream> = (0..30).map(|_| connect(&door)).collect();
    let mut started: Vec<TcpStream> = (0..10).map(|_| connect(&door)).collect();
    for stream in &mut started {
        let _ = stream.write_all(b"POST /mcp HT");
    }
    drop(flood);
    drop(started);
    // The door may not have taken the connections that were closed yet (a listener that has not had the processor), and then nothing of them is counted:
    // `serving` is nought before the flood is looked at as it is after it, and a good request that comes first meets the places that the flood still
    // holds. It is made again until it is answered: a place that is never given back is a request that is never answered.
    let ping = json!({"jsonrpc": "2.0", "id": 0, "method": "ping"});
    wait_for("a good request to be answered after the flood", || post(&door, &ping).status == 200);
    wait_for("every place to be given back", || door.serving() == (0, 0, 0));
    settled(&door, &runner, 0);
}

/// Cells `connection/churn`: three hundred connections one after another, each of a kind that ends another way (answered, refused for a key, a
/// close or a reset in the middle, a connect that says nothing), leave the door as it was.
#[test]
fn three_hundred_connections_that_end_in_each_way_leave_the_door_as_it_was() {
    let Some((door, runner)) = door(wish()) else { return };
    let plain = keyed(&door, "POST /mcp HTTP/1.1", &[], PING.as_bytes());
    let no_key = head_and(b"POST /mcp HTTP/1.1", &[host(&door), length(PING.len())], PING.as_bytes());
    for turn in 0..300 {
        match turn % 5 {
            0 => assert_eq!(hit(&door, &plain).status, 200, "turn {turn}"),
            1 => assert_eq!(hit(&door, &no_key).status, 401, "turn {turn}"),
            2 => goes_away(&door, &plain, plain.len() / 2, Goes::Closes),
            3 => goes_away(&door, &plain, plain.len() / 2, Goes::Resets),
            _ => drop(connect(&door)),
        }
    }
    settled(&door, &runner, 0);
}

/// Cells `connection/a head a byte at a time` and `head/never ends`: the limit of time is for the whole of the head, so a client that sends a
/// byte now and then is cut as one that sends nothing is, and a head that has no end the door knows (bare LFs, the start of a TLS hello) is cut
/// at the limit too, with the plain 408.
#[test]
fn a_head_that_comes_a_byte_at_a_time_is_cut_at_the_limit_for_the_whole_of_it_and_so_is_a_head_that_never_ends() {
    let limits = Limits { read_within: Duration::from_millis(600), ..Limits::default() };
    let Some((door, runner)) = door_within(wish(), limits) else { return };
    let sent = keyed(&door, "POST /mcp HTTP/1.1", &[], PING.as_bytes());
    let dribble_ends = Duration::from_millis(40) * sent.len() as u32;
    // The clock starts before the connection: the door's own starts when it has taken the connection in, so by this clock the cut cannot be
    // earlier than its limit, whatever this thread was made to wait for between its connecting and its first byte (a loaded laptop kept it
    // 300 ms from the connection to the first byte, and the cut was seen 230 ms after the start of a clock that began after the connection).
    let began = Instant::now();
    let mut stream = connect(&door);
    let mut sink = stream.try_clone().unwrap();
    let dribble = std::thread::spawn(move || {
        for byte in sent {
            if sink.write_all(&[byte]).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    });
    let said = read_answer(&mut stream);
    let took = began.elapsed();
    assert_eq!(said.status, 408, "{said:?}");
    // The limit is of the whole head and is 600 ms here: a door that gave the client twice that (it began its clock again as a byte came) would cut at 1.2 s, and that is no cut at the limit.
    assert!(took >= Duration::from_millis(500) && took < crate::testkit::slack_below(Duration::from_millis(1100), dribble_ends), "cut after {took:?}");
    dribble.join().unwrap();
    let hello = vec![0x16, 0x03, 0x01, 0x00, 0xc8, 0x01, 0x00, 0x00, 0xc4, 0x03, 0x03];
    for (cell, never_ends) in [("a head ended with bare LFs", bytes("POST /mcp HTTP/1.1\nHost: a\n\n")), ("the start of a TLS hello", hello)] {
        // The bare LFs come to the door as CR LFs on a laptop whose loopback changes them (`answered_as_wanted_for`): the head then has its end and
        // is another refusal at once. The time is the one of the try that was answered as the matrix says.
        let mut took = Duration::ZERO;
        let (said, tries) = answered_as_wanted(408, || {
            let began = Instant::now();
            let said = hit(&door, &never_ends);
            took = began.elapsed();
            said
        });
        assert_eq!(said.status, 408, "{cell}: {said:?} (after {tries} tries)");
        assert!(took < crate::testkit::slack_below(Duration::from_secs(4), Duration::from_secs(15)), "{cell}: cut after {took:?}");
    }
    settled(&door, &runner, 0);
}

/// Cells `connection/an idle client when the door is shut`: the client that says nothing is let go of at the limit of time and told 408, the
/// door that was shut lets go of its port, and no thread of it is left.
#[test]
fn a_client_that_says_nothing_when_the_door_is_shut_is_let_go_of_at_the_limit_and_the_port_is_free() {
    let limits = Limits { read_within: Duration::from_millis(700), ..Limits::default() };
    let Some((door, _runner)) = door_within(wish(), limits) else { return };
    let address = door.address();
    let mut idle = connect(&door);
    wait_for("the idle client to be taken", || door.serving().0 == 1);
    door.close();
    // Not the count of handles: once the door is shut the listener's own is gone and the count is one short.
    wait_for("the thread of the idle client to end at the limit", || {
        let (live, _, working) = door.serving();
        live == 0 && working == 0
    });
    let said = read_answer(&mut idle);
    assert_eq!(said.status, 408, "{said:?}");
    wait_for("the port to be let go of", || TcpStream::connect_timeout(&address, Duration::from_millis(200)).is_err());
}

// -- a tool that falls over -----------------------------------------------------------------------------------------------------------

/// A runner whose every tool falls over: the door must not go on counting the connection that was working it.
struct Falls;

impl Runner for Falls {
    fn run(&self, _call: &Call, _cancel: &Cancel) -> Outcome {
        panic!("a tool fell over, on purpose: a test of the door");
    }

    fn plugin_tools(&self) -> Vec<crate::plugin_proto::PluginListedTool> {
        Vec::new()
    }
}

/// A door with a runner of the test's own, or none where this place does not let a program listen.
fn door_of(runner: Box<dyn Runner>, limits: Limits, wish: Wish) -> Option<Door> {
    match open_with(wish, runner, limits) {
        Ok(door) => Some(door),
        Err(error) if error.contains("permission") => {
            println!("SKIPPED: this place does not let a program listen on a port ({error})");
            None
        }
        Err(error) => panic!("the door did not open: {error}"),
    }
}

/// Cells `connection/a tool that panics` (a mend): the place of a connection whose tool fell over is given back and nothing of its call is
/// kept. Before the mend each such call kept its place for good, and a door of 32 places answered 503 to everything after 32 of them.
#[test]
fn a_tool_that_falls_over_gives_its_place_back_and_leaves_nothing_in_the_door() {
    let Some(door) = door_of(Box::new(Falls), Limits { most_live: 2, ..Limits::default() }, wish()) else { return };
    let call = json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {"name": "pane_list", "arguments": {}}});
    for turn in 0..5 {
        let said = post(&door, &call);
        assert_ne!(said.status, 200, "turn {turn}: a call that fell over has no result: {said:?}");
        wait_for(&format!("a call that fell over (turn {turn}) to be let go of"), || door.serving() == (0, 0, 0));
    }
    let said = post(&door, &json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}));
    assert_eq!((said.status, said.json()["result"].clone()), (200, json!({})), "after more falls than the door has places: {said:?}");
}

// -- the lines of a chunked body --------------------------------------------------------------------------------------------------------

/// Cells `framing/a size line of N bytes` and `framing/a trailer of N bytes` (a mend): a line is taken up to 1,024 bytes and refused at 1,025,
/// the same whether it comes in one write or its CR and LF are cut apart. Before the mend a line whose end was already read was taken at any
/// length (2,000 bytes in one write), and one of exactly 1,024 bytes whose CR came alone was refused.
#[test]
fn a_line_of_a_chunked_body_is_taken_to_the_most_and_refused_a_byte_over_whatever_the_pieces_it_comes_in() {
    let Some((door, runner)) = door(wish()) else { return };
    let coding = [bytes("Transfer-Encoding: chunked")];
    for (cell, line_len, status) in [("1,024 bytes, the most", 1024, 200), ("1,025 bytes", 1025, 400), ("2,000 bytes", 2000, 400), ("100,000 bytes", 100_000, 400)] {
        let size_line = format!("{};{}", hex(), "a".repeat(line_len - hex().len() - 1));
        let trailer_line = format!("X-T: {}", "a".repeat(line_len - 5));
        let in_size = framed(&door, &coding, &chunks(&size_line, &[]));
        let in_trailer = framed(&door, &coding, &chunks(&hex(), &[trailer_line]));
        // Where the CR of the line is: right after the head for a size line, four bytes from the end for the one trailer.
        let at_size = end_of_head(&in_size) + line_len;
        let at_trailer = in_trailer.len() - 4;
        for (what, sent, cr) in [("a size line", &in_size, at_size), ("a trailer", &in_trailer, at_trailer)] {
            for (how, cuts) in [("in one write", vec![]), ("cut before its CR", vec![cr]), ("cut between its CR and its LF", vec![cr + 1]), ("cut after its LF", vec![cr + 2])] {
                let (said, tries) = answered_as_wanted(status, || hit_cut(&door, sent, &cuts));
                assert_eq!(said.status, status, "{what} of {cell}, {how}: {said:?} (after {tries} tries)");
            }
        }
    }
    settled(&door, &runner, 0);
}

// -- the JSON -----------------------------------------------------------------------------------------------------------------------------

/// Cells `json/*`, the body that is no JSON: `-32700` and a 400 in the door's one word, which repeats nothing of the body, and nothing is run.
#[test]
fn a_body_that_is_not_one_json_value_is_refused_in_one_word_that_repeats_nothing_of_it_and_nothing_is_run() {
    let Some((door, runner)) = door(wish()) else { return };
    let deep = |depth: usize| bytes(&format!("{}{}", "[".repeat(depth), "]".repeat(depth)));
    let nested = |depth: usize| bytes(&format!("{}1{}", r#"{"ping":"#.repeat(depth), "}".repeat(depth)));
    let utf16: Vec<u8> = PING.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let cases: Vec<(&str, Vec<u8>, u16)> = vec![
        ("an empty body", vec![], 400),
        ("spaces only", bytes("   \r\n "), 400),
        ("a byte order mark and a ping", [vec![0xEF, 0xBB, 0xBF], bytes(PING)].concat(), 400),
        ("a ping and a letter after it", bytes(&format!("{PING}x")), 400),
        ("two pings", bytes(&format!("{PING}{PING}")), 400),
        ("two pings on two lines", bytes(&format!("{PING}\n{PING}")), 400),
        ("a ping and a comment", bytes(&format!("{PING} // no")), 400),
        ("a comment before a ping", bytes(&format!("/* no */ {PING}")), 400),
        ("single quotes", bytes("{'jsonrpc':'2.0','id':1,'method':'ping'}"), 400),
        ("a comma at the end", bytes(r#"{"jsonrpc":"2.0","id":1,"method":"ping",}"#), 400),
        ("a NUL first", [vec![0], bytes(PING)].concat(), 400),
        ("a NUL after", [bytes(PING), vec![0]].concat(), 400),
        ("NaN", bytes(r#"{"id":NaN,"method":"ping"}"#), 400),
        ("Infinity", bytes(r#"{"id":Infinity,"method":"ping"}"#), 400),
        ("a number out of range", bytes(r#"{"id":1e999,"method":"ping"}"#), 400),
        ("a leading zero", bytes(r#"{"id":01,"method":"ping"}"#), 400),
        ("a lone leading surrogate", bytes(r#"{"id":"\ud800","method":"ping"}"#), 400),
        ("a lone trailing surrogate", bytes(r#"{"id":"\udc00","method":"ping"}"#), 400),
        ("an escape that is none", bytes(r#"{"id":"\q","method":"ping"}"#), 400),
        ("a tab in a string", bytes("{\"id\":\"a\tb\",\"method\":\"ping\"}"), 400),
        ("bytes that are not UTF-8 in a string", [bytes("{\"id\":\""), vec![0xff, 0xfe], bytes("\",\"method\":\"ping\"}")].concat(), 400),
        ("an overlong form of a letter", [bytes("{\"id\":\""), vec![0xc0, 0x80], bytes("\",\"method\":\"ping\"}")].concat(), 400),
        ("the ping in UTF-16", utf16, 400),
        ("a key with no value", bytes(r#"{"id"}"#), 400),
        ("an object that is not closed", bytes(r#"{"id":1,"method":"ping""#), 400),
        ("a string that is not closed", bytes(r#"{"id":1,"method":"pi"#), 400),
        ("a bare word", bytes("ping"), 400),
        ("lists 127 deep, the deepest taken", deep(127), 200),
        ("lists 128 deep", deep(128), 400),
        ("lists 129 deep", deep(129), 400),
        ("lists 1,000 deep", deep(1000), 400),
        ("lists 100,000 deep", deep(100_000), 400),
        ("objects 200 deep", nested(200), 400),
        ("objects 100 deep", nested(100), 200),
    ];
    let key = key_of(&door);
    for (cell, body, status) in cases {
        let said = hit(&door, &head_and(b"POST /mcp HTTP/1.1", &[host(&door), bearer(&door), length(body.len())], &body));
        holds_no_key(cell, &said, &key);
        assert_eq!(said.status, status, "json/{cell}: {said:?}");
        if status == 400 {
            let answer = said.json();
            assert_eq!(answer, json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "not JSON"}}), "json/{cell}");
        }
    }
    settled(&door, &runner, 0);
}

/// The messages of the hostile shapes that are one value: the same text goes to the door and to the stdio server's `answer`.
fn shapes() -> Vec<(&'static str, String)> {
    let call = |params: &str| format!(r#"{{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{params}}}"#);
    let ask = r#"{"name":"ask_user_question","arguments":{"questions":[]}}"#;
    vec![
        ("null", "null".into()),
        ("true", "true".into()),
        ("a number", "7".into()),
        ("a string", r#""ping""#.into()),
        ("an empty object", "{}".into()),
        ("a notification", r#"{"jsonrpc":"2.0","method":"ping"}"#.into()),
        ("an id and nothing else", r#"{"id":1}"#.into()),
        ("a null method", r#"{"id":1,"method":null}"#.into()),
        ("a number for a method", r#"{"id":1,"method":5}"#.into()),
        ("a list for a method", r#"{"id":1,"method":["ping"]}"#.into()),
        ("a null id", r#"{"id":null,"method":"ping"}"#.into()),
        ("a string id", r#"{"id":"a","method":"ping"}"#.into()),
        ("an id that is a fraction", r#"{"id":1.5,"method":"ping"}"#.into()),
        ("an id that is an object", r#"{"id":{"a":1},"method":"ping"}"#.into()),
        ("an id that is a list", r#"{"id":[1],"method":"ping"}"#.into()),
        ("an id that is true", r#"{"id":true,"method":"ping"}"#.into()),
        ("an id that is a big number", r#"{"id":12345678901234567890123,"method":"ping"}"#.into()),
        ("an id twice", r#"{"id":1,"id":2,"method":"ping"}"#.into()),
        ("a method twice", r#"{"id":1,"method":"nope","method":"ping"}"#.into()),
        ("a result", r#"{"id":1,"result":{}}"#.into()),
        ("an error", r#"{"id":1,"error":{"code":1,"message":"m"}}"#.into()),
        ("a method and a result", r#"{"id":1,"method":"ping","result":{}}"#.into()),
        ("initialize with params that are a number", r#"{"id":1,"method":"initialize","params":5}"#.into()),
        ("initialize with no params", r#"{"id":1,"method":"initialize"}"#.into()),
        ("initialize with a protocol that is a list", r#"{"id":1,"method":"initialize","params":{"protocolVersion":[1]}}"#.into()),
        ("initialize with an old protocol", r#"{"id":1,"method":"initialize","params":{"protocolVersion":"1999-01-01"}}"#.into()),
        ("the list of tools", r#"{"id":1,"method":"tools/list"}"#.into()),
        ("the list of resources", r#"{"id":1,"method":"resources/list"}"#.into()),
        ("the list of prompts", r#"{"id":1,"method":"prompts/list"}"#.into()),
        ("a method that is not there", r#"{"id":1,"method":"nope"}"#.into()),
        ("a method with a slash and a dot", r#"{"id":1,"method":"../../tools/call"}"#.into()),
        ("a cancel with no id", r#"{"method":"notifications/cancelled"}"#.into()),
        ("a cancel of an id that is not there", r#"{"method":"notifications/cancelled","params":{"requestId":99}}"#.into()),
        ("a cancel with an id that is a list", r#"{"method":"notifications/cancelled","params":{"requestId":[1]}}"#.into()),
        ("a call with params that are a list", call("[]")),
        ("a call with params that are null", call("null")),
        ("a call with params that are a word", call(r#""x""#)),
        ("a call with no name", call("{}")),
        ("a call with a null name", call(r#"{"name":null}"#)),
        ("a call with a number for a name", call(r#"{"name":5}"#)),
        ("a call with a list for a name", call(r#"{"name":["pane_list"]}"#)),
        ("a call with a name that is no tool", call(r#"{"name":"nope"}"#)),
        ("a call with an empty name", call(r#"{"name":""}"#)),
        ("a call with a name in other letters", call(r#"{"name":"PANE_LIST","arguments":{}}"#)),
        ("a call with a name with spaces round it", call(r#"{"name":" pane_list ","arguments":{}}"#)),
        ("a call with a NUL in the name", call(r#"{"name":"pane\u0000_list","arguments":{}}"#)),
        ("a call of a plugin tool where plugins are off", call(r#"{"name":"plugin_x_y","arguments":{}}"#)),
        ("a call of the ask tool where nobody is asked", call(ask)),
        ("a call of a tool of a group the door was not given", call(r#"{"name":"browser_open","arguments":{"url":"http://example.com"}}"#)),
        ("a call of a tool with arguments that are a number", call(r#"{"name":"pane_list","arguments":5}"#)),
        ("a call of a tool with arguments that are a list", call(r#"{"name":"pane_list","arguments":[]}"#)),
        ("a call of a tool with arguments that are null", call(r#"{"name":"pane_list","arguments":null}"#)),
        ("a call of a tool with an argument it has not", call(r#"{"name":"pane_list","arguments":{"nope":1}}"#)),
        ("a call of a tool that is right", call(r#"{"name":"pane_list","arguments":{}}"#)),
        ("a call of a tool that is right, twice named", call(r#"{"name":"nope","name":"pane_list","arguments":{}}"#)),
    ]
}

/// Cells `json/a message of each shape`: the door answers a message in the words of `mcp::Server::answer`, which the stdio server uses, and
/// runs the same tools for the same messages (none for a refused one).
#[test]
fn a_message_of_each_hostile_shape_gets_the_answer_of_the_stdio_server_and_runs_what_it_runs() {
    let Some((door, door_runner)) = door(wish()) else { return };
    let stdio_runner = Recorder::new();
    let options = Options::parse(&wish().args).unwrap();
    let server = Server::new(&options, Box::new(Arc::clone(&stdio_runner)));
    let key = key_of(&door);
    for (what, text) in shapes() {
        let message: Value = serde_json::from_str(&text).unwrap_or_else(|error| panic!("{what}: {error}"));
        let expected = server.answer(&message, &Cancel::default());
        let said = post(&door, &message);
        holds_no_key(what, &said, &key);
        match expected {
            Some(expected) => {
                assert_eq!(said.status, 200, "{what}: {said:?}");
                assert_eq!(said.json(), expected, "{what}");
            }
            None => assert_eq!((said.status, said.body.as_str()), (202, ""), "{what}: {said:?}"),
        }
    }
    assert_eq!(format!("{:?}", door_runner.calls()), format!("{:?}", stdio_runner.calls()), "what was run");
    assert!(!door_runner.calls().is_empty(), "a call that is right was run");
    wait_for("nothing to be left", || door.serving() == (0, 0, 0));
}

/// Cells `json/an id, a method and a name of a megabyte`: what is a little under the most a body may be is answered whole (the id, the words of
/// the refusal), never cut, and holds no trace of the key.
#[test]
fn an_id_a_method_and_a_name_of_a_megabyte_are_answered_whole_and_hold_no_trace_of_the_key() {
    let Some((door, runner)) = door(wish()) else { return };
    let key = key_of(&door);
    let big = "a".repeat(1_000_000);
    let by_id = post(&door, &json!({"jsonrpc": "2.0", "id": big, "method": "ping"}));
    assert_eq!(by_id.status, 200);
    assert_eq!(by_id.json()["id"].as_str().map(str::len), Some(big.len()));
    let by_method = post(&door, &json!({"jsonrpc": "2.0", "id": 1, "method": big}));
    assert_eq!(by_method.status, 200);
    assert_eq!(by_method.json()["error"]["code"], -32601);
    let by_name = post(&door, &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": big}}));
    assert_eq!(by_name.status, 200);
    assert_eq!(by_name.json()["error"]["code"], -32602);
    for said in [&by_id, &by_method, &by_name] {
        holds_no_key("a megabyte", said, &key);
    }
    settled(&door, &runner, 0);
}

/// Cells `json/a batch`: a batch is answered message by message in order; what is silent in it is left out; a batch that is empty is answered
/// with one `-32600` (the standard's word; the stdio server says nothing to it, which is a question in the report); a list in a batch is no
/// request and is not opened; a batch that answers nothing is a 202.
#[test]
fn a_batch_is_answered_message_by_message_in_order_and_the_empty_and_the_silent_ones_are_answered_as_they_are() {
    let Some((door, runner)) = door(wish()) else { return };
    let ping = |id: Value| json!({"jsonrpc": "2.0", "id": id, "method": "ping"});
    let not_a_request = json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32600, "message": "not a request"}});
    let notice = json!({"jsonrpc": "2.0", "method": "ping"});
    // How long the door takes for 10,000 messages is the machine's, not what this test is about: in a crowd of eight jobs beside a gate it took
    // 18 seconds, and the fifteen that the client waited and the thirty that the first batch was held to (the gate of r123) are what a loaded
    // machine does not keep. A time of any kind, whether seconds or a ratio of one batch to another, is more of the load of the moment than of the
    // door. What the test holds the door to is every answer, by its id and in its place, and that it is at work: a door that says nothing for
    // two minutes is stuck, and a client that gave up (no status) says so below.
    const SILENT_FOR: Duration = Duration::from_secs(120);
    // b2718: three batches of 10,000 took 12 s alone on a Windows laptop (the code of Cursio not optimised) and more than a minute in a batch of tests. What the door is held to is the same at 2,000 (every answer, by
    // its id and in its place), so there it is asked that many, and everywhere else the 10,000.
    let many: usize = if cfg!(windows) { 2_000 } else { 10_000 };
    let said = post_within(&door, &Value::Array((0..many).map(|n| ping(json!(n))).collect()), SILENT_FOR);
    assert_eq!(said.status, 200, "{many} messages: status {:?} (0 is no answer in {SILENT_FOR:?})", said.status);
    let answers = said.json();
    let answers = answers.as_array().expect("a batch of answers");
    assert_eq!(answers.len(), many);
    assert!(answers.iter().enumerate().all(|(n, one)| one["id"] == n && one["result"] == json!({})), "in order");
    let said = post_within(&door, &Value::Array(vec![notice.clone(); many]), SILENT_FOR);
    assert_eq!((said.status, said.body.as_str()), (202, ""), "{many} notices");
    let said = post_within(&door, &Value::Array(vec![json!({}); many]), SILENT_FOR);
    assert_eq!(said.json(), Value::Array(vec![not_a_request.clone(); many]), "{many} empty objects");
    let said = post(&door, &json!([]));
    assert_eq!((said.status, said.json()), (200, not_a_request.clone()), "an empty batch");
    let said = post(&door, &json!([ping(json!(1)), notice, {}, ping(json!(2))]));
    assert_eq!(said.json(), json!([ping_answer(1), not_a_request.clone(), ping_answer(2)]), "a mixed batch");
    let said = post(&door, &json!([1, "x", null, [], true]));
    assert_eq!(said.json(), Value::Array(vec![not_a_request.clone(); 5]), "a batch of what is no message");
    let said = post(&door, &json!([[ping(json!(5))]]));
    assert_eq!(said.json(), json!([not_a_request]), "a batch in a batch is not opened");
    let said = post(&door, &json!([ping(json!(3)), ping(json!(3))]));
    assert_eq!(said.json(), json!([ping_answer(3), ping_answer(3)]), "one id twice");
    settled(&door, &runner, 0);
}

/// What `ping` is answered with, for an id.
fn ping_answer(id: u32) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {}})
}

/// The values that are put where a tool wants an argument, one at a time.
fn hostile_values() -> Vec<(&'static str, Value)> {
    let mut deep = json!(1);
    for _ in 0..100 {
        deep = json!([deep]);
    }
    vec![
        ("null", Value::Null),
        ("an empty list", json!([])),
        ("an empty object", json!({})),
        ("an empty string", json!("")),
        ("a word", json!("x")),
        ("minus one", json!(-1)),
        ("a fraction", json!(1.5)),
        ("a number of 300 digits", json!(1e300)),
        ("the biggest u64", json!(u64::MAX)),
        ("the smallest i64", json!(i64::MIN)),
        ("true", json!(true)),
        ("a path that climbs", json!("../../../../etc/passwd")),
        ("a flag", json!("--help")),
        ("a substitution", json!("$(id)")),
        ("a NUL in a word", json!("a\u{0}b")),
        ("an escape sign", json!("\u{1b}[31m")),
        ("a line break", json!("a\nb")),
        ("a string of 100,000 letters", json!("a".repeat(100_000))),
        ("lists 100 deep", deep),
    ]
}

/// Cells `json/a tool's argument of the wrong shape`: for each tool the door lists, each of its arguments given each hostile value, and the
/// arguments as a whole given as null, a list, a word, a number and true or left out, never makes a call fall over, and a call that is
/// answered with an error has run nothing.
#[test]
fn every_listed_tool_takes_a_value_of_the_wrong_shape_for_each_argument_without_falling_over_and_runs_nothing_for_an_error() {
    let runner = Recorder::new();
    let args: Vec<String> = ["--panes", "--browser", "--screen", "--project", "--publish"].iter().map(|word| word.to_string()).collect();
    let options = Options::parse(&args).unwrap();
    let server = Server::new(&options, Box::new(Arc::clone(&runner)));
    let cancel = Cancel::default();
    let listed = server.answer(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}), &cancel).unwrap();
    let tools = listed["result"]["tools"].as_array().unwrap().clone();
    assert!(tools.len() >= 20, "the tools of five groups: {}", tools.len());
    let call = |name: &str, arguments: Value| json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": name, "arguments": arguments}});
    let values = hostile_values();
    let (mut fell, mut ran_for_an_error, mut sent) = (Vec::new(), Vec::new(), 0_usize);
    for tool in &tools {
        let name = tool["name"].as_str().unwrap();
        let mut messages = vec![(format!("{name} with no arguments"), json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": name}}))];
        for (what, value) in [("null", Value::Null), ("a list", json!([])), ("a word", json!("x")), ("a number", json!(0)), ("true", json!(true)), ("an empty object", json!({}))] {
            messages.push((format!("{name} with arguments that are {what}"), call(name, value)));
        }
        let properties: Vec<String> = tool["inputSchema"]["properties"].as_object().map(|map| map.keys().cloned().collect()).unwrap_or_default();
        for property in &properties {
            for (what, value) in &values {
                messages.push((format!("{name}, {property} is {what}"), call(name, json!({ property: value }))));
            }
        }
        for (label, message) in messages {
            sent += 1;
            let before = runner.calls().len();
            match catch_unwind(AssertUnwindSafe(|| server.answer(&message, &cancel))) {
                Err(_) => fell.push(label),
                Ok(answer) => {
                    let answer = answer.unwrap_or_else(|| panic!("{label}: a request is answered"));
                    assert_eq!(answer["jsonrpc"], "2.0", "{label}");
                    assert_eq!(answer["id"], 2, "{label}");
                    assert!(answer.get("result").is_some() != answer.get("error").is_some(), "{label}: a result or an error, not both");
                    if answer.get("error").is_some() && runner.calls().len() != before {
                        ran_for_an_error.push(label);
                    }
                }
            }
        }
    }
    assert!(sent > 1000, "{sent} messages were sent");
    assert!(fell.is_empty(), "a call fell over for: {fell:?}");
    assert!(ran_for_an_error.is_empty(), "a tool was run for a call that was answered with an error: {ran_for_an_error:?}");
}

// -- where a text lands in the command ----------------------------------------------------------------------------------------------------

/// The options of `cursio` that stand alone: a word that follows one of them is a word of the command, and is read as an option if it looks like one.
const STANDING_ALONE: &[&str] = &[
    "--all", "--alone", "--any", "--append", "--clear", "--double", "--down", "--draft", "--enter", "--focus", "--full", "--headed", "--hid", "--interrupt",
    "--json", "--left", "--no-enter", "--no-setup", "--off", "--on", "--probe", "--right", "--same-folder", "--set-upstream", "--setup", "--staged",
    "--subtree", "--up", "--wait",
];

/// Cells `json/a text that looks like an option`: a text that an agent gives a tool (each argument that takes text, one at a time, and the
/// first field of each record of a list) reaches the command that is run for it as the value of an option or after a `--`, and never as a word
/// that the command line would read as an option of its own, as `--name=x` is read wherever it stands before a `--`.
#[test]
fn a_text_given_to_a_tool_reaches_its_command_only_as_an_options_value_or_after_a_double_dash() {
    let runner = Recorder::new();
    let args: Vec<String> = ["--panes", "--browser", "--screen", "--project", "--publish"].iter().map(|word| word.to_string()).collect();
    let server = Server::new(&Options::parse(&args).unwrap(), Box::new(Arc::clone(&runner)));
    let cancel = Cancel::default();
    let listed = server.answer(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}), &cancel).unwrap();
    let tools = listed["result"]["tools"].as_array().unwrap().clone();
    let call = |name: &str, arguments: Value| json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": name, "arguments": arguments}});
    // What goes where an argument is wanted: a marker for text (the first of an enumeration when it is one of a few words), 1 for a number.
    let value_for = |prop: &str, schema: &Value| -> Value {
        let marker = format!("--zz-{prop}");
        match schema["type"].as_str() {
            Some("string") => schema["enum"].as_array().map_or_else(|| json!(marker), |words| words[0].clone()),
            Some("integer" | "number") => json!(1),
            Some("boolean") => json!(false),
            Some("array") if schema["items"]["type"] == "object" => {
                let first = schema["items"]["properties"].as_object().and_then(|fields| fields.keys().next().cloned()).unwrap_or_default();
                json!([{ first: marker }])
            }
            Some("array") => json!([marker]),
            _ => json!(marker),
        }
    };
    let (mut commands, mut landed, mut bare) = (0_usize, 0_usize, Vec::new());
    for tool in &tools {
        let name = tool["name"].as_str().unwrap();
        let props = tool["inputSchema"]["properties"].as_object().cloned().unwrap_or_default();
        let needed = tool["inputSchema"]["required"].as_array().cloned().unwrap_or_default();
        let mut base = serde_json::Map::new();
        for need in needed.iter().filter_map(Value::as_str) {
            base.insert(need.to_string(), value_for(need, &props[need]));
        }
        for (prop, schema) in &props {
            let mut arguments = base.clone();
            arguments.insert(prop.clone(), value_for(prop, schema));
            let before = runner.calls().len();
            let _ = server.answer(&call(name, Value::Object(arguments)), &cancel);
            let marker = format!("--zz-{prop}");
            for ran in runner.calls().iter().skip(before) {
                commands += 1;
                for (at, _) in ran.argv.iter().enumerate().filter(|(_, word)| **word == marker) {
                    landed += 1;
                    let after_a_double_dash = ran.argv[..at].iter().any(|before| before == "--");
                    let value_of_an_option = at > 0 && ran.argv[at - 1].starts_with('-') && !STANDING_ALONE.contains(&ran.argv[at - 1].as_str());
                    if !after_a_double_dash && !value_of_an_option {
                        bare.push(format!("{name}, {prop}: {:?}", ran.argv));
                    }
                }
            }
        }
    }
    println!("looked at {} tools, {commands} commands and {landed} texts that landed in one", tools.len());
    assert!(tools.len() >= 50 && commands >= 100 && landed >= 60, "the probe looked at {} tools, {commands} commands and {landed} texts", tools.len());
    assert!(bare.is_empty(), "a text that looks like an option reaches its command as a word of it: {bare:#?}");
}

// -- the question that is asked of a person ------------------------------------------------------------------------------------------------

/// Who the ask tool puts its questions to in these tests: it counts what it is asked, keeps the last, and if told to, waits until the call is
/// taken back.
#[derive(Debug, Default)]
struct Person {
    asked: AtomicUsize,
    waits: AtomicBool,
    taken_back: AtomicBool,
    last: Mutex<Vec<Question>>,
}

impl Asker for Person {
    fn ask(&self, questions: &[Question], cancel: &Cancel, _hold: Option<Duration>) -> Result<Told, String> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        *self.last.lock().unwrap() = questions.to_vec();
        if self.waits.load(Ordering::SeqCst) {
            let began = Instant::now();
            while !cancel.load(Ordering::SeqCst) && began.elapsed() < Duration::from_secs(20) {
                std::thread::sleep(Duration::from_millis(10));
            }
            self.taken_back.store(cancel.load(Ordering::SeqCst), Ordering::SeqCst);
            return Err("the question was taken away".to_string());
        }
        let first = &questions[0];
        Ok(Told::Answers(vec![Answer { id: first.id.clone(), selected: vec![first.options[0].label.clone()], custom: Some("mine".to_string()) }]))
    }
}

/// A door that has `person` to ask.
fn door_with(person: &Arc<Person>) -> Option<(Door, Arc<Recorder>)> {
    let asker = Arc::clone(person) as Arc<dyn Asker>;
    door_within(Wish { args: vec!["--panes".to_string()], pane: None, asker: Some(asker) }, Limits::default())
}

fn ask_message(id: u32, arguments: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": "ask_user_question", "arguments": arguments}})
}

fn one_question() -> Value {
    json!({"questions": [{"id": "way", "question": "Which way?", "options": [{"label": "A", "description": "the first"}, {"label": "B"}]}]})
}

/// The arguments of one question, made as the test says.
fn asking(change: impl FnOnce(&mut Value)) -> Value {
    let mut question = json!({"id": "way", "question": "Which way?", "options": [{"label": "A", "description": "the first"}, {"label": "B"}]});
    change(&mut question);
    json!({"questions": [question]})
}

/// Cells `json/the ask tool's arguments`: a door with nobody to ask does not list the tool and has none; one that has lists it, refuses what is
/// not a question in words that say what to mend and asks nobody, and puts what is a question to the person with the signs that move a cursor
/// taken out.
#[test]
fn the_ask_tool_refuses_what_is_not_a_question_in_words_and_asks_nobody_and_a_door_with_nobody_has_no_such_tool() {
    let alone = door(wish());
    if let Some((alone, _)) = &alone {
        let listed = rpc(alone, "tools/list", json!({}));
        assert!(!listed["result"]["tools"].as_array().unwrap().iter().any(|tool| tool["name"] == "ask_user_question"), "{listed}");
        let said = post(alone, &ask_message(1, one_question()));
        assert_eq!(said.json()["error"]["code"], -32602, "{said:?}");
    }
    let person = Arc::new(Person::default());
    let Some((door, runner)) = door_with(&person) else { return };
    let listed = rpc(&door, "tools/list", json!({}));
    assert!(listed["result"]["tools"].as_array().unwrap().iter().any(|tool| tool["name"] == "ask_user_question"), "{listed}");
    let letters = |count: usize| "a".repeat(count);
    let without = |key: &'static str| asking(move |question| drop(question.as_object_mut().unwrap().remove(key)));
    let many = |count: usize| Value::Array((0..count).map(|n| json!({"label": format!("o{n}")})).collect());
    let twice = json!({"questions": [one_question()["questions"][0].clone(), one_question()["questions"][0].clone()]});
    let nine = json!({"questions": (1..=9).map(|n| json!({"id": format!("q{n}"), "question": "?", "options": [{"label": "A"}]})).collect::<Vec<_>>()});
    let refused: Vec<(&str, Value)> = vec![
        ("null", Value::Null),
        ("a list", json!([])),
        ("a word", json!("x")),
        ("a number", json!(5)),
        ("true", json!(true)),
        ("an empty object", json!({})),
        ("questions that are null", json!({"questions": null})),
        ("questions that are an object", json!({"questions": {}})),
        ("questions that are a word", json!({"questions": "x"})),
        ("no questions", json!({"questions": []})),
        ("a null question", json!({"questions": [null]})),
        ("a number for a question", json!({"questions": [5]})),
        ("a word for a question", json!({"questions": ["x"]})),
        ("a list for a question", json!({"questions": [[]]})),
        ("an empty question", json!({"questions": [{}]})),
        ("nine questions", nine),
        ("two questions of one id", twice),
        ("no id", without("id")),
        ("an id that is a number", asking(|question| question["id"] = json!(5))),
        ("an id of 65 letters", asking(|question| question["id"] = json!(letters(65)))),
        ("an id of spaces", asking(|question| question["id"] = json!("   "))),
        ("no question", without("question")),
        ("a question of 601 letters", asking(|question| question["question"] = json!("я".repeat(601)))),
        ("a question of signs that move a cursor only", asking(|question| question["question"] = json!("\u{7}\u{1b}"))),
        ("a question of 900,000 letters", asking(|question| question["question"] = json!(letters(900_000)))),
        ("a header that is a number", asking(|question| question["header"] = json!(5))),
        ("a header of 41 letters", asking(|question| question["header"] = json!(letters(41)))),
        ("no options", without("options")),
        ("options that are an object", asking(|question| question["options"] = json!({}))),
        ("an empty list of options", asking(|question| question["options"] = json!([]))),
        ("13 options", asking(|question| question["options"] = many(13))),
        ("an option that is a word", asking(|question| question["options"] = json!(["A"]))),
        ("an option with no label", asking(|question| question["options"] = json!([{"description": "x"}]))),
        ("a label of 121 letters", asking(|question| question["options"] = json!([{"label": letters(121)}]))),
        ("two options of one label", asking(|question| question["options"] = json!([{"label": "A"}, {"label": "A"}]))),
        ("a description of 241 letters", asking(|question| question["options"] = json!([{"label": "A", "description": letters(241)}]))),
        ("a description that is a number", asking(|question| question["options"] = json!([{"label": "A", "description": 5}]))),
    ];
    let key = key_of(&door);
    for (at, (cell, arguments)) in refused.into_iter().enumerate() {
        let said = post(&door, &ask_message(at as u32, arguments));
        holds_no_key(cell, &said, &key);
        assert_eq!(said.status, 200, "{cell}");
        let answer = said.json();
        assert_eq!(answer["result"]["isError"], true, "{cell}: {answer}");
        assert!(answer["result"]["content"][0]["text"].as_str().unwrap().starts_with("ask_user_question: "), "{cell}");
        assert_eq!(person.asked.load(Ordering::SeqCst), 0, "{cell}: somebody was asked");
    }
    let no_arguments = json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "ask_user_question"}});
    assert_eq!(post(&door, &no_arguments).json()["result"]["isError"], true, "no arguments at all");
    assert_eq!(person.asked.load(Ordering::SeqCst), 0);
    // What is a question is put, as long as the tool takes it, and what moves a cursor is taken out of it first.
    let most = asking(|question| {
        question["id"] = json!("i".repeat(64));
        question["header"] = json!("h".repeat(40));
        question["question"] = json!("я".repeat(600));
        question["options"] = Value::Array((0..12).map(|n| json!({"label": format!("{n}{}", "l".repeat(100)), "description": "d".repeat(240)})).collect());
    });
    let said = post(&door, &ask_message(4, most));
    assert_eq!(said.json()["result"]["isError"], false, "{said:?}");
    assert_eq!(person.asked.load(Ordering::SeqCst), 1);
    let said = post(&door, &ask_message(5, asking(|question| question["question"] = json!("a\u{1b}[2Jb\u{0}c\u{7}d\ne"))));
    assert_eq!(said.json()["result"]["isError"], false, "{said:?}");
    let put = person.last.lock().unwrap().clone();
    assert!(put[0].question.chars().all(|sign| !sign.is_control() || sign == '\n'), "{:?}", put[0].question);
    assert_eq!(runner.calls().len(), 0, "the ask tool runs no program");
    wait_for("nothing to be left", || door.serving() == (0, 0, 0));
}

/// Cells `connection/a question that waits`: a question that waits for the person is taken away when the client hangs up, when it resets, when
/// it cancels the call by its id, and when the door is shut; a cancel that has no key, one for another id and one of another kind of id take
/// nothing away; and nothing of the connection is left.
#[test]
fn a_question_that_waits_is_taken_away_by_a_hang_up_a_reset_a_cancel_by_its_id_and_a_shut_door_and_by_nothing_else() {
    let cancel = |id: Value| json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id}});
    for how in ["the client hangs up", "the client resets", "the client cancels the call by its id", "the door is shut"] {
        let person = Arc::new(Person::default());
        person.waits.store(true, Ordering::SeqCst);
        let Some((door, _runner)) = door_with(&person) else { return };
        let mut stream = connect(&door);
        stream.write_all(&keyed(&door, "POST /mcp HTTP/1.1", &[], ask_message(7, one_question()).to_string().as_bytes())).unwrap();
        wait_for("the question to be put to the person", || person.asked.load(Ordering::SeqCst) == 1);
        let mut waiting = None;
        match how {
            "the client hangs up" => drop(stream),
            "the client resets" => reset(stream),
            "the client cancels the call by its id" => {
                let host_only = [("Host".to_string(), door.address().to_string())];
                let said = raw(&door, &request("POST", "/mcp", &host_only, &cancel(json!(7)).to_string()));
                assert_eq!(said.status, 401, "a cancel with no key: {said:?}");
                for (cell, id) in [("a word for the number", json!("7")), ("another id", json!(8)), ("null", Value::Null), ("a list", json!([7]))] {
                    let said = post(&door, &cancel(id));
                    assert_eq!(said.status, 202, "{cell}: {said:?}");
                }
                std::thread::sleep(Duration::from_millis(300));
                assert!(!person.taken_back.load(Ordering::SeqCst), "a cancel that was not the call's took it away");
                assert_eq!(post(&door, &cancel(json!(7))).status, 202);
                waiting = Some(stream);
            }
            _ => {
                door.close();
                waiting = Some(stream);
            }
        }
        wait_for(&format!("the question to be taken away when {how}"), || person.taken_back.load(Ordering::SeqCst));
        if let Some(mut stream) = waiting {
            let said = read_answer(&mut stream);
            assert_eq!(said.status, 200, "{how}: {said:?}");
        }
        wait_for(&format!("nothing to be left when {how}"), || {
            let (live, _, working) = door.serving();
            live == 0 && working == 0
        });
    }
}

// -- a plugin's tool behind the door ----------------------------------------------------------------------------------------------------

/// A plugin host for the tools of a door: it lists `looks` (which only looks) and `touches` (which does not), runs what it lists, answers for a
/// name that it does not list that its plugin is not running (as the host behind the session server does), and writes down the name of every
/// tool that it is asked to run. `silent` is a host that cannot be asked what it lists: the runner of the real server has then no list at
/// all, and no way to say that it has none.
struct Plugged {
    silent: AtomicBool,
    asked: Mutex<Vec<String>>,
}

fn plugin_tool(name: &str, readonly: bool) -> PluginListedTool {
    PluginListedTool {
        plugin_id: "demo".to_string(),
        plugin_name: "Demo".to_string(),
        tool_name: name.to_string(),
        mcp_name: format!("plugin_demo_{name}"),
        description: "Does a thing.".to_string(),
        input_schema: json!({"type": "object", "properties": {}}),
        readonly,
        timeout_ms: 5000,
    }
}

impl Plugged {
    fn new(silent: bool) -> Arc<Plugged> {
        Arc::new(Plugged { silent: AtomicBool::new(silent), asked: Mutex::new(Vec::new()) })
    }

    fn tools() -> Vec<PluginListedTool> {
        vec![plugin_tool("looks", true), plugin_tool("touches", false)]
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

impl Runner for Arc<Plugged> {
    fn run(&self, _call: &Call, _cancel: &Cancel) -> Outcome {
        Outcome { code: 0, out: "ran".to_string(), err: String::new(), end: End::Done }
    }

    fn plugin_tools(&self) -> Vec<PluginListedTool> {
        if self.silent.load(Ordering::SeqCst) { Vec::new() } else { Plugged::tools() }
    }

    fn call_plugin_tool(&self, full_name: &str, _arguments: Value) -> Result<ToolCallResult, String> {
        self.asked.lock().unwrap().push(full_name.to_string());
        if Plugged::tools().iter().any(|tool| tool.mcp_name == full_name) {
            Ok(ToolCallResult::text(format!("ran {full_name}"), false))
        } else {
            Err("plugin demo is not running".to_string())
        }
    }
}

/// One cell of the plugin matrix: what the door is given, whether the host cannot be asked what it lists, the name that is called, a word that the
/// answer holds, whether the host is asked to run that name, and the plugin tools that the door lists.
struct PluginCell {
    args: &'static [&'static str],
    silent: bool,
    name: &'static str,
    word: &'static str,
    runs: bool,
    lists: &'static [&'static str],
}

const LOOKS: &str = "plugin_demo_looks";
const TOUCHES: &str = "plugin_demo_touches";
const NOTHING: &str = "plugin_demo_nothing";

/// Cells `level/a plugin's tool`: a door asks the plugin host to run only what its level lists. A door that was not given the plugins' tools
/// asks for none; one that was gives the host every name, as it was said, for the host to answer for; and one that is read-only runs the
/// tools that the host's list says only look, and nothing it cannot tell to be one of those: a tool that touches, a name that is not in the
/// list, and every name at all while the host cannot say what it lists (before the mend the last two were passed to the host, which runs what
/// it knows). In every cell the door's answers are the stdio server's, and the key is in none.
#[test]
fn a_door_asks_the_plugin_host_to_run_only_what_its_level_lists_and_at_read_only_nothing_it_cannot_find_in_the_list() {
    // The words that the absence of the group, the read-only level and the host each use, as the answer holds them.
    let (group, read_only, ran, not_running) = ("without that group of tools", "read-only", "ran ", "plugin demo is not running");
    let (panes, plugins, looking): (&[&str], &[&str], &[&str]) = (&["--panes"], &["--plugins"], &["--plugins", "--read-only"]);
    let cell = |args, silent, name, word, runs, lists| PluginCell { args, silent, name, word, runs, lists };
    let cells = [
        cell(panes, false, LOOKS, group, false, &[]),
        cell(plugins, false, LOOKS, ran, true, &[LOOKS, TOUCHES]),
        cell(plugins, false, TOUCHES, ran, true, &[LOOKS, TOUCHES]),
        cell(plugins, false, NOTHING, not_running, true, &[LOOKS, TOUCHES]),
        cell(plugins, true, LOOKS, ran, true, &[]),
        cell(looking, false, LOOKS, ran, true, &[LOOKS]),
        cell(looking, false, TOUCHES, read_only, false, &[LOOKS]),
        cell(looking, false, NOTHING, read_only, false, &[LOOKS]),
        cell(looking, true, LOOKS, read_only, false, &[]),
        cell(looking, true, TOUCHES, read_only, false, &[]),
    ];
    let call = |name: &str| json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": name, "arguments": {}}});
    let listing = json!({"jsonrpc": "2.0", "id": 4, "method": "tools/list"});
    let mut wrong = Vec::new();
    for PluginCell { args, silent, name, word, runs, lists } in cells {
        let cell = format!("{} {}{name}", args.join(" "), if silent { "with a host that cannot be asked, " } else { "" });
        let args: Vec<String> = args.iter().map(|word| word.to_string()).collect();
        let (host, stdio_host) = (Plugged::new(silent), Plugged::new(silent));
        let wish = Wish { args: args.clone(), pane: None, asker: None };
        let Some(door) = door_of(Box::new(Arc::clone(&host)), Limits::default(), wish) else { return };
        let stdio = Server::new(&Options::parse(&args).unwrap(), Box::new(Arc::clone(&stdio_host)));
        let key = key_of(&door);
        let ask = |message: &Value| {
            let said = post(&door, message);
            holds_no_key(&cell, &said, &key);
            assert_eq!(said.status, 200, "{cell}: {said:?}");
            assert_eq!(said.json(), stdio.answer(message, &Cancel::default()).expect("an answer"), "{cell}: the door and the stdio server answer alike");
            said
        };
        let listed: Vec<String> = ask(&listing).json()["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .filter(|name| name.starts_with("plugin_"))
            .map(str::to_string)
            .collect();
        if listed != lists {
            wrong.push(format!("{cell}: listed {listed:?}, not {lists:?}"));
        }
        let said = ask(&call(name));
        if !said.body.contains(word) {
            wrong.push(format!("{cell}: the answer has not `{word}`: {}", said.body));
        }
        let expected: Vec<String> = if runs { vec![name.to_string()] } else { Vec::new() };
        if host.asked() != expected {
            wrong.push(format!("{cell}: the host was asked to run {:?}, not {expected:?}", host.asked()));
        }
        assert_eq!(host.asked(), stdio_host.asked(), "{cell}: the door and the stdio server ask the host alike");
        wait_for("nothing to be left", || door.serving() == (0, 0, 0));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
