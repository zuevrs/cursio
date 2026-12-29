//! Typed words and the keys of an answer that are held to what the agent has said (`--said`; `Request::SayIf`, `Request::KeysIf`) are asked of a server that said `input_if` in its welcome and of no other:
//! an older one hangs up on a request it cannot read, and there is no way round that which would not type them to a question that may be another. What is sent is the one request that the server holds to the
//! status, and a refusal for the count is nothing typed. The server is a hand-made one on a pair of sockets that reads the requests it is given a row of replies for; the thread gives back what it read.

use super::*;
use crate::os_socket::Stream as UnixStream;
use crate::wire::{Incoming, VERSION, control, read_raw};
use std::io::Write;

/// What a test keeps of a hand-made server: its thread, and the hold on that thread that `asked` lets go.
struct HandMade {
    thread: std::thread::JoinHandle<Vec<Request>>,
    hold: std::sync::mpsc::Sender<()>,
}

impl HandMade {
    /// What the server read, once the test is through with the line (a server that is waiting for a request that never comes ends with the line).
    fn asked(self) -> Vec<Request> {
        drop(self.hold);
        self.thread.join().unwrap()
    }
}

/// A line to a hand-made server that says `reads` in its welcome and answers each request it reads with the next row of `rows`.
fn line_to_a_server(reads: &[&str], rows: Vec<Vec<Reply>>) -> (Line, HandMade) {
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let reads: Vec<String> = reads.iter().map(|word| word.to_string()).collect();
    let (hold, held) = std::sync::mpsc::channel::<()>();
    let thread = std::thread::spawn(move || {
        let mut stream = server_stream;
        let mut input = std::io::BufReader::new(stream.try_clone().unwrap());
        let _hello = read_raw(&mut input);
        let welcome = Reply::Welcome {
            version: VERSION,
            server_id: 7,
            pid: 1,
            panes: Vec::new(),
            chat_tokens: true,
            parent_panes: Vec::new(),
            plugins: false,
            manager: true,
            wake: None,
            park: true,
            reads,
            build: None,
        };
        let _ = stream.write_all(&control(&welcome));
        let mut asked = Vec::new();
        for replies in rows {
            match read_raw(&mut input).and_then(|raw| raw.into_incoming()) {
                Ok(Incoming::Request(request)) => asked.push(request),
                _ => break,
            }
            for reply in replies {
                let _ = stream.write_all(&control(&reply));
            }
        }
        // Ends when the test lets go of the hold.
        let _ = held.recv();
        asked
    });
    (Line::over(client_stream).unwrap(), HandMade { thread, hold })
}

/// What the pane asks, as `cursio read` brings it.
fn screen() -> Reply {
    Reply::Text { pane: 5, text: "Run it?\n  > 1. Yes\n    2. No\n".into() }
}

/// What the server says where the agent has said something since the input was written.
fn moved() -> Reply {
    Reply::Error { pane: Some(5), message: format!("{}: pane 5 has said something since it was written", crate::wire::SAID_MOVED) }
}

#[test]
fn input_held_to_what_the_agent_said_is_not_sent_to_a_server_that_cannot_read_it_and_nothing_is_typed() {
    // Only the screen is read: a server that says no `input_if` (it is of a build from before it) is sent no words and no keys, whatever else its welcome says.
    let (mut line, server) = line_to_a_server(&["queued", "upgrade"], vec![vec![screen()]]);
    let words = send_on(&mut line, 5, "use the second", true, Some(9), None, false, true);
    assert_eq!(words, Err(OLDER_SERVER_FOR_SAID.to_string()), "an error of the command, in words that name the flag, which a window tells from the other failures");
    assert!(OLDER_SERVER_FOR_SAID.contains("--said"));
    let keys = answer_on(&mut line, 5, Some("2"), Some("No"), Some(9), None);
    assert_eq!(keys, Err(OLDER_SERVER_FOR_SAID.to_string()), "the keys of an answer are held to the status the same way, and not pressed unheld");
    drop(line);
    assert_eq!(server.asked(), [Request::Read { pane: 5, lines: 0, marked: true }], "the screen was read, and nothing was typed or pressed: no Say, Keys, SayIf or KeysIf");
}

#[test]
fn words_that_wait_for_idle_are_not_held_to_a_status_and_are_refused_before_anything_is_sent() {
    let (mut line, server) = line_to_a_server(&["input_if"], vec![]);
    let words = send_on(&mut line, 5, "use the second", true, Some(9), None, true, true);
    assert!(words.is_err_and(|why| why.contains("--said") && why.contains("--when idle")), "said in words that name both flags");
    drop(line);
    assert_eq!(server.asked(), Vec::<Request>::new(), "nothing was sent");
}

#[test]
fn input_held_to_what_the_agent_said_goes_in_the_one_request_that_the_server_holds_and_a_refusal_for_the_count_is_nothing_typed() {
    let other = Reply::Error { pane: Some(5), message: "refused: the agent is waiting for you; answer it first".into() };
    let rows = vec![
        vec![Reply::Ok],
        vec![moved()],
        vec![screen()],
        vec![Reply::Ok],
        vec![screen()],
        vec![moved()],
        vec![other],
    ];
    let (mut line, server) = line_to_a_server(&["input_if"], rows);
    assert_eq!(send_on(&mut line, 5, "use the second", true, Some(9), None, false, true), Ok(0), "typed");
    assert_eq!(send_on(&mut line, 5, "use the second", true, Some(9), None, false, true), Ok(1), "refused for the count: exit 1, and nothing was typed");
    assert_eq!(answer_on(&mut line, 5, Some("2"), Some("No"), Some(9), None), Ok(0), "pressed");
    assert_eq!(answer_on(&mut line, 5, Some("2"), Some("No"), Some(9), None), Ok(1), "refused for the count: exit 1, and nothing was pressed");
    assert_eq!(
        send_on(&mut line, 5, "use the second", true, Some(9), None, false, false),
        Err("refused: the agent is waiting for you; answer it first".to_string()),
        "any other word of the server is what went wrong"
    );
    drop(line);
    let asked = server.asked();
    assert_eq!(asked.len(), 7, "{asked:?}");
    // Who it is said to be from is what the environment of the command says, and is not what is looked at here.
    let words = |request: &Request, force: bool| {
        matches!(request, Request::SayIf { pane: 5, text, enter: true, said: 9, force: forced, .. } if text == "use the second" && *forced == force)
    };
    assert!(words(&asked[0], true), "the words and the count went in the one request that types, forced as a person's answer is: {:?}", asked[0]);
    assert!(words(&asked[1], true), "{:?}", asked[1]);
    assert_eq!(asked[2], Request::Read { pane: 5, lines: 0, marked: true });
    assert!(matches!(&asked[3], Request::KeysIf { pane: 5, keys, said: 9, force: true, .. } if !keys.is_empty()), "the keys and the count went in the one request that presses: {:?}", asked[3]);
    assert_eq!(asked[4], Request::Read { pane: 5, lines: 0, marked: true });
    assert!(matches!(&asked[5], Request::KeysIf { said: 9, .. }), "{:?}", asked[5]);
    assert!(words(&asked[6], false), "not forced where the caller did not force it: {:?}", asked[6]);
}

#[test]
fn an_intent_is_asked_of_a_server_that_says_it_carries_input_out_once_and_of_no_other_and_nothing_is_typed() {
    // A server that says `input_if` and not `input_once` reads the request and drops the intent, and would type the words each time they came: it is sent nothing, whatever else its welcome says.
    let (mut line, server) = line_to_a_server(&["input_if", "upgrade"], vec![vec![screen()]]);
    let words = send_once_on(&mut line, 5, "use the second", true, Some(9), Some(77), None, false, true);
    assert_eq!(words, Err(OLDER_SERVER_FOR_INTENT.to_string()), "an error of the command, in words that name the flag, which a window tells from the other failures");
    assert!(OLDER_SERVER_FOR_INTENT.contains("--intent"));
    let keys = answer_once_on(&mut line, 5, Some("2"), Some("No"), Some(9), Some(77), None);
    assert_eq!(keys, Err(OLDER_SERVER_FOR_INTENT.to_string()), "the keys of an answer are held the same way, and not pressed without the intent");
    drop(line);
    assert_eq!(server.asked(), [Request::Read { pane: 5, lines: 0, marked: true }], "the screen was read, and nothing was typed or pressed");
}

#[test]
fn an_intent_goes_in_the_one_request_that_holds_the_input_to_the_count_and_none_where_there_is_none() {
    let rows = vec![vec![Reply::Ok], vec![screen()], vec![Reply::Ok], vec![Reply::Ok]];
    let (mut line, server) = line_to_a_server(&["input_if", "input_once"], rows);
    assert_eq!(send_once_on(&mut line, 5, "use the second", true, Some(9), Some(77), None, false, true), Ok(0), "typed");
    assert_eq!(answer_once_on(&mut line, 5, Some("2"), Some("No"), Some(9), Some(78), None), Ok(0), "pressed");
    assert_eq!(send_once_on(&mut line, 5, "use the second", true, Some(9), None, None, false, true), Ok(0), "typed, with no intent");
    // An intent with no count is no hold: it is refused in words before a server is asked, whatever the server says.
    assert!(send_once_on(&mut line, 5, "use the second", true, None, Some(77), None, false, true).is_err_and(|why| why.contains("--intent") && why.contains("--said")));
    assert!(answer_once_on(&mut line, 5, Some("2"), Some("No"), None, Some(77), None).is_err_and(|why| why.contains("--intent") && why.contains("--said")));
    drop(line);
    let asked = server.asked();
    assert_eq!(asked.len(), 4, "{asked:?}");
    assert!(matches!(&asked[0], Request::SayIf { pane: 5, said: 9, intent: Some(77), .. }), "{:?}", asked[0]);
    assert_eq!(asked[1], Request::Read { pane: 5, lines: 0, marked: true });
    assert!(matches!(&asked[2], Request::KeysIf { pane: 5, said: 9, intent: Some(78), .. }), "{:?}", asked[2]);
    assert!(matches!(&asked[3], Request::SayIf { said: 9, intent: None, .. }), "{:?}", asked[3]);
}
