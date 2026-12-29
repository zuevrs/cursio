//! The door is shut (`h2`): each of the refusals that the task of the door names, as a test of its own, and the three questions in the order
//! they are asked. A request that fails one is answered with its status and with nothing else, and nothing is run for it.

use std::io::Write;
use std::time::{Duration, Instant};

use serde_json::json;

use super::kit::{Said, connect, door, door_within, raw, read_answer, request, usual};
use crate::mcp_http::access::{Access, Key, Verdict};
use crate::mcp_http::door::{MOST_BODY, READ_WITHIN};
use crate::mcp_http::wire::parse_head;
use crate::mcp_http::{Door, Limits, Wish};

fn wish() -> Wish {
    Wish { args: vec!["--panes".to_string()], pane: None, asker: None }
}

/// The key of a door, as the request that begins a session carries it.
fn key_of(door: &Door) -> String {
    door.entry("cursio")["headers"][0]["value"].as_str().unwrap().strip_prefix("Bearer ").unwrap().to_string()
}

/// A ping, with the headers that are given and no others.
fn knock(door: &Door, headers: &[(&str, String)]) -> Said {
    let headers: Vec<(String, String)> = headers.iter().map(|(name, value)| (name.to_string(), value.clone())).collect();
    raw(door, &request("POST", "/mcp", &headers, &json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}).to_string()))
}

fn host_of(door: &Door) -> String {
    door.address().to_string()
}

/// What an answer that says nothing but its status has: no body, no kind of body, and nothing about the server.
fn says_only_its_status(said: &Said) {
    assert!(said.body.is_empty(), "{said:?}");
    assert_eq!(said.header("content-length"), Some("0"), "{said:?}");
    for name in ["content-type", "server", "x-powered-by", "mcp-session-id"] {
        assert_eq!(said.header(name), None, "{name}: {said:?}");
    }
}

#[test]
fn a_request_that_has_the_name_no_origin_and_the_key_is_let_in() {
    let Some((door, _)) = door(wish()) else { return };
    let said = knock(&door, &[("Host", host_of(&door)), ("Authorization", format!("Bearer {}", key_of(&door)))]);
    assert_eq!((said.status, said.json()["result"].clone()), (200, json!({})), "{said:?}");
    // The word `Bearer` is the scheme's and has no case.
    let said = knock(&door, &[("Host", host_of(&door)), ("Authorization", format!("bearer {}", key_of(&door)))]);
    assert_eq!(said.status, 200, "{said:?}");
}

#[test]
fn a_wrong_or_missing_key_gets_401_and_nothing_else() {
    let Some((door, runner)) = door(wish()) else { return };
    let key = key_of(&door);
    let off_at_the_end = format!("{}{}", &key[..key.len() - 1], if key.ends_with('0') { '1' } else { '0' });
    let off_at_the_start = format!("{}{}", if key.starts_with('0') { '1' } else { '0' }, &key[1..]);
    let cases = [
        ("no header at all", None),
        ("nothing after the scheme", Some("Bearer ".to_string())),
        ("no scheme", Some(key.clone())),
        ("the scheme alone", Some("Bearer".to_string())),
        ("a key of another door", Some(format!("Bearer {}", "0".repeat(key.len())))),
        ("one digit off at the end", Some(format!("Bearer {off_at_the_end}"))),
        ("one digit off at the start", Some(format!("Bearer {off_at_the_start}"))),
        ("the key and one more digit", Some(format!("Bearer {key}0"))),
        ("the key less one digit", Some(format!("Bearer {}", &key[..key.len() - 1]))),
        ("the key in capitals", Some(format!("Bearer {}", key.to_uppercase()))),
        ("two spaces", Some(format!("Bearer  {key}"))),
        ("another scheme", Some(format!("Basic {key}"))),
        ("a token scheme", Some(format!("Token {key}"))),
    ];
    for (what, authorization) in cases {
        let mut headers = vec![("Host", host_of(&door))];
        headers.extend(authorization.map(|value| ("Authorization", value)));
        let said = knock(&door, &headers);
        assert_eq!(said.status, 401, "{what}: {said:?}");
        assert_eq!(said.header("www-authenticate"), Some("Bearer"), "{what}");
        says_only_its_status(&said);
    }
    // Two of them are not one: which would be read depends on the program that reads.
    let said = knock(
        &door,
        &[("Host", host_of(&door)), ("Authorization", format!("Bearer {key}")), ("Authorization", format!("Bearer {key}"))],
    );
    assert_eq!(said.status, 401, "{said:?}");
    assert!(runner.calls().is_empty());
}

#[test]
fn a_name_that_is_not_exactly_the_loopback_address_and_the_port_gets_403_whatever_the_key() {
    let Some((door, runner)) = door(wish()) else { return };
    let key = format!("Bearer {}", key_of(&door));
    let port = door.address().port();
    let names = [
        format!("localhost:{port}"),
        "127.0.0.1".to_string(),
        format!("127.0.0.1:{}", port.wrapping_add(1)),
        format!("127.0.0.1:{port}.evil.example"),
        format!("127.0.0.1.evil.example:{port}"),
        "evil.example".to_string(),
        format!("[::1]:{port}"),
        format!("0.0.0.0:{port}"),
        format!("127.0.0.1:{port}, evil.example"),
        String::new(),
    ];
    for name in names {
        let said = knock(&door, &[("Host", name.clone()), ("Authorization", key.clone())]);
        assert_eq!(said.status, 403, "{name:?}: {said:?}");
        says_only_its_status(&said);
    }
    let none = knock(&door, &[("Authorization", key.clone())]);
    assert_eq!(none.status, 403, "no Host at all: {none:?}");
    let two = knock(&door, &[("Host", host_of(&door)), ("Host", host_of(&door)), ("Authorization", key)]);
    assert_eq!(two.status, 403, "two of them: {two:?}");
    assert!(runner.calls().is_empty());
}

#[test]
fn any_origin_at_all_gets_403_whatever_the_name_and_the_key() {
    let Some((door, runner)) = door(wish()) else { return };
    let key = format!("Bearer {}", key_of(&door));
    for origin in [format!("http://{}", host_of(&door)), "null".to_string(), String::new(), "https://evil.example".to_string(), "http://localhost".to_string()] {
        let said = knock(&door, &[("Host", host_of(&door)), ("Authorization", key.clone()), ("Origin", origin.clone())]);
        assert_eq!(said.status, 403, "{origin:?}: {said:?}");
        says_only_its_status(&said);
    }
    let two = knock(&door, &[("Host", host_of(&door)), ("Authorization", key.clone()), ("Origin", "a".to_string()), ("Origin", "b".to_string())]);
    assert_eq!(two.status, 403, "{two:?}");
    assert!(runner.calls().is_empty());
}

#[test]
fn the_three_questions_are_asked_in_their_order_and_the_first_that_fails_is_answered() {
    let Some((door, _)) = door(wish()) else { return };
    let (host, good) = (host_of(&door), format!("Bearer {}", key_of(&door)));
    let wrong = "Bearer nope".to_string();
    let says = |headers: &[(&str, String)]| knock(&door, headers).status;
    // The name before everything.
    assert_eq!(says(&[("Host", "evil.example".into())]), 403, "a wrong name and no key");
    assert_eq!(says(&[("Host", "evil.example".into()), ("Authorization", good.clone()), ("Origin", "x".into())]), 403);
    // The origin before the key.
    assert_eq!(says(&[("Host", host.clone()), ("Origin", "x".into())]), 403, "an origin and no key");
    assert_eq!(says(&[("Host", host.clone()), ("Authorization", wrong.clone()), ("Origin", "x".into())]), 403);
    // And the key last.
    assert_eq!(says(&[("Host", host.clone())]), 401);
    assert_eq!(says(&[("Host", host.clone()), ("Authorization", wrong)]), 401);
    assert_eq!(says(&[("Host", host), ("Authorization", good)]), 200);
}

#[test]
fn what_is_asked_of_the_door_is_not_looked_at_for_one_that_may_not_ask_it() {
    let Some((door, runner)) = door(wish()) else { return };
    // A path that is not there and a method that is not taken are told only to one that has the key; the others learn nothing of them.
    for (method, path) in [("GET", "/mcp"), ("POST", "/elsewhere"), ("DELETE", "/")] {
        let said = raw(&door, &request(method, path, &[("Host".to_string(), host_of(&door))], "{}"));
        assert_eq!(said.status, 401, "{method} {path}: {said:?}");
    }
    // Nor is the size of a body that nobody may send.
    let huge = format!("POST /mcp HTTP/1.1\r\nHost: {}\r\nContent-Length: 50000000\r\n\r\n", host_of(&door));
    assert_eq!(raw(&door, huge.as_bytes()).status, 401);
    let strange = "POST /mcp HTTP/1.1\r\nHost: evil.example\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\n";
    assert_eq!(raw(&door, strange.as_bytes()).status, 403);
    assert!(runner.calls().is_empty());
}

/// A message of exactly `size` bytes that the server is only told (so the answer is a plain 202).
fn notice_of(size: usize) -> String {
    let bare = json!({"jsonrpc": "2.0", "method": "notifications/x", "params": {"pad": ""}}).to_string().len();
    json!({"jsonrpc": "2.0", "method": "notifications/x", "params": {"pad": "a".repeat(size - bare)}}).to_string()
}

fn with_key(door: &Door) -> Vec<(String, String)> {
    usual(door)
}

#[test]
fn a_body_of_more_than_a_mebibyte_gets_413_and_one_of_exactly_that_is_taken() {
    let Some((door, runner)) = door(wish()) else { return };
    assert_eq!(MOST_BODY, 1024 * 1024);
    let exactly = notice_of(MOST_BODY);
    assert_eq!(exactly.len(), MOST_BODY);
    let said = raw(&door, &request("POST", "/mcp", &with_key(&door), &exactly));
    assert_eq!(said.status, 202, "{said:?}");
    let over = notice_of(MOST_BODY + 1);
    let said = raw(&door, &request("POST", "/mcp", &with_key(&door), &over));
    assert_eq!(said.status, 413, "{said:?}");
    // Said by the length, before a byte of the body is read: nothing of it is sent here and the answer comes at once.
    let began = Instant::now();
    let head = request("POST", "/mcp", &with_key(&door), "");
    let head = String::from_utf8(head).unwrap().replace("Content-Length: 0", &format!("Content-Length: {}", MOST_BODY + 1));
    assert_eq!(raw(&door, head.as_bytes()).status, 413);
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(3), Duration::from_secs(10)));
    for length in ["99999999999999999999999999", "18446744073709551616"] {
        let head = request("POST", "/mcp", &with_key(&door), "");
        let head = String::from_utf8(head).unwrap().replace("Content-Length: 0", &format!("Content-Length: {length}"));
        assert_eq!(raw(&door, head.as_bytes()).status, 413, "{length}");
    }
    // The same in chunks that add up to more.
    let mut stream = connect(&door);
    let mut head = String::from("POST /mcp HTTP/1.1\r\n");
    for (name, value) in with_key(&door) {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("Transfer-Encoding: chunked\r\n\r\n");
    stream.write_all(head.as_bytes()).unwrap();
    let chunk = "a".repeat(MOST_BODY / 2 + 1);
    for _ in 0..2 {
        let _ = stream.write_all(format!("{:x}\r\n{chunk}\r\n", chunk.len()).as_bytes());
    }
    let _ = stream.write_all(b"0\r\n\r\n");
    assert_eq!(read_answer(&mut stream).status, 413);
    assert!(runner.calls().is_empty());
}

#[test]
fn the_head_is_bounded_too() {
    let Some((door, _)) = door(wish()) else { return };
    let mut long = String::from("POST /mcp HTTP/1.1\r\n");
    long.push_str(&format!("Host: {}\r\n", host_of(&door)));
    long.push_str(&format!("X-Long: {}\r\n\r\n", "a".repeat(20_000)));
    assert_eq!(raw(&door, long.as_bytes()).status, 431);
    let mut many = String::from("POST /mcp HTTP/1.1\r\n");
    for n in 0..80 {
        many.push_str(&format!("X-{n}: 1\r\n"));
    }
    many.push_str("\r\n");
    assert_eq!(raw(&door, many.as_bytes()).status, 431);
    assert_eq!(raw(&door, b"this is not HTTP at all\r\n\r\n").status, 400);
}

#[test]
fn a_slow_client_is_cut_and_the_bound_is_ten_seconds() {
    assert_eq!(READ_WITHIN, Duration::from_secs(10));
    assert_eq!(Limits::default().read_within, READ_WITHIN);
    let limits = Limits { read_within: Duration::from_millis(400), ..Limits::default() };
    let Some((door, runner)) = door_within(wish(), limits) else { return };
    // Nothing at all, half a head, and a head whose body does not come.
    let head = String::from_utf8(request("POST", "/mcp", &with_key(&door), "")).unwrap().replace("Content-Length: 0", "Content-Length: 100");
    let pieces: [&[u8]; 3] = [b"", b"POST /mcp HTTP/1.1\r\nHost: 127.0", head.as_bytes()];
    for piece in pieces {
        let began = Instant::now();
        let mut stream = connect(&door);
        stream.write_all(piece).unwrap();
        stream.write_all(if piece.is_empty() { b"" } else { b"{\"a\":" }).unwrap();
        let said = read_answer(&mut stream);
        assert_eq!(said.status, 408, "{piece:?}: {said:?}");
        assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(10)), "cut after {:?}", began.elapsed());
    }
    assert!(runner.calls().is_empty());
}

#[test]
fn a_door_serves_as_many_connections_as_it_may_and_tells_the_next_it_is_busy() {
    let limits = Limits { most_live: 2, read_within: Duration::from_secs(5), ..Limits::default() };
    let Some((door, _)) = door_within(wish(), limits) else { return };
    let idle: Vec<_> = (0..2).map(|_| connect(&door)).collect();
    let said = knock(&door, &[("Host", host_of(&door))]);
    assert_eq!(said.status, 503, "{said:?}");
    drop(idle);
    super::kit::wait_for("the door to serve again", || {
        knock(&door, &[("Host", host_of(&door)), ("Authorization", format!("Bearer {}", key_of(&door)))]).status == 200
    });
}

#[test]
fn a_key_is_32_random_bytes_in_hex_and_each_door_has_one_of_its_own() {
    let Some((first, _)) = door(wish()) else { return };
    let Some((second, _)) = door(wish()) else { return };
    let (one, two) = (key_of(&first), key_of(&second));
    assert_eq!(one.len(), 64);
    assert!(one.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)), "{one}");
    assert_ne!(one, two);
    assert_eq!(Key::of([0xab; 32]).reveal(), "ab".repeat(32));
    let made = Key::make().expect("the system has random numbers");
    assert_ne!(made, Key::make().unwrap());
}

#[test]
fn the_key_is_compared_whole_and_a_word_that_is_one_off_anywhere_is_not_it() {
    let key = Key::of([7; 32]);
    let word = key.reveal().to_string();
    assert!(key.is(&word));
    assert!(!key.is(""));
    assert!(!key.is(&word[1..]));
    assert!(!key.is(&format!("{word}0")));
    for at in [0, 1, 31, 62, 63] {
        let mut bytes = word.clone().into_bytes();
        bytes[at] = if bytes[at] == b'0' { b'1' } else { b'0' };
        assert!(!key.is(&String::from_utf8(bytes).unwrap()), "{at}");
    }
}

#[test]
fn the_key_is_not_in_what_a_door_or_a_key_says_of_itself() {
    let Some((door, _)) = door(wish()) else { return };
    let key = key_of(&door);
    assert!(!format!("{door:?}").contains(&key), "{door:?}");
    let made = Key::of([9; 32]);
    assert!(!format!("{made:?}").contains(made.reveal()), "{made:?}");
    // What the door says to the one that knocks wrongly has no trace of it either.
    let said = knock(&door, &[("Host", host_of(&door))]);
    assert!(!format!("{said:?}").contains(&key));
}

/// The text of the door's own files, outside their tests.
fn sources() -> Vec<(&'static str, &'static str)> {
    vec![
        ("access.rs", include_str!("../access.rs")),
        ("door.rs", crate::testkit::tree::read("core/src/mcp_http/door.rs")),
        ("wire.rs", crate::testkit::tree::read("core/src/mcp_http/wire.rs")),
        ("../mcp_http.rs", include_str!("../../mcp_http.rs")),
    ]
}

#[test]
fn the_key_is_read_out_in_one_place_and_written_nowhere() {
    let mut readers = Vec::new();
    for (file, text) in sources() {
        for line in text.lines().filter(|line| !line.trim_start().starts_with("//")) {
            if line.contains(".reveal()") {
                readers.push(file);
            }
            for banned in ["println!", "eprintln!", "dbg!", "fs::write", "File::create", "OpenOptions", "write_all(key", "to_string_lossy"] {
                assert!(!line.contains(banned), "{file}: the door says or keeps something it must not: {line}");
            }
        }
    }
    assert_eq!(readers, ["door.rs"], "the key is put in words by `Door::entry` and by no other line");
}

#[test]
fn the_verdicts_are_the_same_without_a_socket_and_are_given_in_their_order() {
    let access = Access::new(Key::of([5; 32]), 4242);
    let key = access.key().reveal().to_string();
    let verdict = |lines: &str| access.judge(&parse_head(format!("POST /mcp HTTP/1.1\r\n{lines}").as_bytes()).unwrap());
    let host = "Host: 127.0.0.1:4242\r\n";
    let bearer = format!("Authorization: Bearer {key}");
    assert_eq!(verdict(&format!("{host}{bearer}")), Verdict::Let);
    assert_eq!(verdict(&format!("{host}Authorization: Bearer nope")), Verdict::Unauthorized);
    assert_eq!(verdict(host.trim_end()), Verdict::Unauthorized);
    assert_eq!(verdict(&format!("{host}{bearer}\r\nOrigin: http://127.0.0.1:4242")), Verdict::Forbidden);
    assert_eq!(verdict(&format!("Host: 127.0.0.1:4243\r\n{bearer}")), Verdict::Forbidden);
    assert_eq!(verdict(&bearer), Verdict::Forbidden);
}
