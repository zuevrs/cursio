//! A start that waits in the server (`Reply::Queued`, `server_place`) is told to the person or the agent in the words of a start that the command line holds itself (`place_queue`), is asked for only of
//! a server that said `queued` in its welcome (an older one hangs up on a request it cannot read), and gives back what the server answered. The server is a hand-made one on a pair of sockets that
//! reads the requests it is given a row of replies for and tells that row after each; the thread gives back what it read.

use super::place_line::Unordered;
use super::place_queue::{PATIENCE, queued_words, wait_in_turn};
use super::*;
use crate::config::OrchestrationConfig;
use crate::os_socket::Stream as UnixStream;
use crate::server::{Relation, check_orchestration_caps};
use crate::wire::{Incoming, VERSION, control, read_raw};
use std::io::Write;

/// What a test keeps of a hand-made server: its thread, and the hold on that thread that `asked` lets go.
struct HandMade {
    thread: std::thread::JoinHandle<Vec<Request>>,
    /// The thread waits for this to be dropped after its last row, so that it does not shut its end of the connection while the test still goes on with the line. None: a server that goes.
    hold: Option<std::sync::mpsc::Sender<()>>,
}

impl HandMade {
    /// What the server was asked, once the test is through with the line: the hold is let go and the thread is waited for.
    fn asked(self) -> Vec<Request> {
        drop(self.hold);
        self.thread.join().unwrap()
    }
}

/// A line to a hand-made server that says `reads` in its welcome and answers the requests it reads with `rows`, one row of replies for each. The server keeps the connection after its last row, as the real one
/// keeps it until the line hangs up. One that shut its end the moment its last reply was told shut it while the line, when its thread was a little slower than the server's, was still to set its own timeout, and
/// a socket whose other end is shut refuses that on macOS with `invalid argument`: a start that had been answered came back as `the session server: invalid argument`, once, in a shard on a loaded machine.
fn line_to_a_server(reads: &[&str], rows: Vec<Vec<Reply>>) -> (Line, HandMade) {
    hand_made(reads, rows, true)
}

/// `line_to_a_server`, but the server hangs up the moment its last row is told: the server that goes while a start waits.
fn line_to_a_server_that_goes(reads: &[&str], rows: Vec<Vec<Reply>>) -> (Line, HandMade) {
    hand_made(reads, rows, false)
}

/// The one body of the two: `stays` says whether the server keeps its end of the connection open after its last row.
fn hand_made(reads: &[&str], rows: Vec<Vec<Reply>>, stays: bool) -> (Line, HandMade) {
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
        if stays {
            // Ends when the test lets go of the hold (`HandMade::asked`, or its end by a failed assert).
            let _ = held.recv();
        }
        asked
    });
    (Line::over(client_stream).unwrap(), HandMade { thread, hold: stays.then_some(hold) })
}

/// A start under Manager 1, as an agent makes it.
fn start() -> Launch {
    Launch { parent_pane: Some(1), input: Some("sleep 1\r".into()), ..Launch::default() }
}

/// What the server says of a start under a Manager whose two places both hold a helper at work: the real refusal, made by the caps' own check.
fn full() -> String {
    let config = OrchestrationConfig { enabled: true, max_depth: 2, max_children: 2, max_tab_panes: 8, ..Default::default() };
    let manager = Relation { id: 1, parent: None, exited: None, is_agent: true, state: None };
    let helper = |id| Relation { id, parent: Some(1), exited: None, is_agent: true, state: Some(crate::wire::AgentState::Working) };
    check_orchestration_caps(&config, &[manager, helper(2), helper(3)], Some(1)).unwrap_err()
}

fn refused_list() -> Vec<Reply> {
    vec![Reply::Error { pane: None, message: "no list".into() }]
}

#[test]
fn a_start_is_held_by_the_server_and_each_piece_of_news_before_its_answer_is_said() {
    let rows = vec![
        vec![],
        vec![Reply::Queued { parent: 1, ahead: 1, working: 2 }, Reply::Queued { parent: 1, ahead: 0, working: 2 }, Reply::Launched { pane: 12 }],
    ];
    let (mut line, server) = line_to_a_server(&["queued"], rows);
    let mut said = Vec::new();
    let made = launch_held(&mut line, &start(), PATIENCE, |words| said.push(words.to_string()));
    assert_eq!(made, Ok(12));
    let asked = server.asked();
    assert!(
        matches!(asked.as_slice(), [Request::Queues { patience_secs }, Request::Launch(_)] if *patience_secs == PATIENCE.as_secs() as u32),
        "the server is told how long the start may wait, and then the start: {asked:?}"
    );
    assert_eq!(said.len(), 2, "{said:?}");
    assert_eq!(said[0], queued_words(2, 1, Duration::ZERO, PATIENCE));
    assert!(said[0].contains("2 helpers are at work") && said[0].contains("1 start asked before this one"), "{}", said[0]);
    assert!(said[1].starts_with("still waiting for a place ("), "a later piece of news says that it still waits: {}", said[1]);
}

#[test]
fn the_news_says_what_a_start_that_the_command_line_holds_itself_says() {
    let mut script = vec![Err(full()), Ok(5)].into_iter();
    let mut held = Vec::new();
    wait_in_turn(&mut Unordered, PATIENCE, || script.next().unwrap(), |_| {}, |words| held.push(words.to_string())).unwrap();
    assert_eq!(held, [queued_words(2, 0, Duration::ZERO, PATIENCE)]);
    assert!(held[0].contains("2 helpers are at work and every place for helpers is taken"), "{}", held[0]);
}

#[test]
fn the_refusal_that_the_server_gives_when_no_place_came_free_is_the_answer_as_it_is() {
    let refusal = format!("{}; it waited 20 minutes for a place and none came free", full());
    let (mut line, server) = line_to_a_server(&["queued"], vec![vec![], vec![Reply::Error { pane: None, message: refusal.clone() }]]);
    let mut said = Vec::new();
    let made = launch_held(&mut line, &start(), PATIENCE, |words| said.push(words.to_string()));
    assert_eq!(made, Err(refusal));
    assert!(said.is_empty(), "no news came: {said:?}");
    server.asked();
}

#[test]
fn a_server_that_goes_while_the_start_waits_ends_the_call_and_does_not_hold_it() {
    let (mut line, server) = line_to_a_server_that_goes(&["queued"], vec![vec![]]);
    let made = launch_held(&mut line, &start(), PATIENCE, |_| {});
    assert!(made.is_err(), "{made:?}");
    server.asked();
}

#[test]
fn a_server_that_says_queued_is_asked_to_hold_the_start_and_one_that_does_not_is_not() {
    let (mut line, server) = line_to_a_server(&["queued"], vec![refused_list(), vec![], vec![Reply::Launched { pane: 12 }]]);
    assert_eq!(launch(&mut line, start()), Ok(12));
    let asked = server.asked();
    assert!(matches!(asked.as_slice(), [Request::List, Request::Queues { .. }, Request::Launch(_)]), "{asked:?}");

    let (mut older, server) = line_to_a_server(&[], vec![refused_list(), vec![Reply::Launched { pane: 13 }]]);
    assert_eq!(launch(&mut older, start()), Ok(13));
    let asked = server.asked();
    assert!(matches!(asked.as_slice(), [Request::List, Request::Launch(_)]), "a server that did not say it reads `Queues` is not sent it: {asked:?}");
}

#[test]
fn a_start_with_no_manager_is_not_held_for_a_place_it_never_needs() {
    let (mut line, server) = line_to_a_server(&["queued"], vec![vec![Reply::Launched { pane: 14 }]]);
    let person = Launch { parent_pane: None, ..start() };
    assert_eq!(launch(&mut line, person), Ok(14));
    let asked = server.asked();
    assert!(matches!(asked.as_slice(), [Request::Launch(_)]), "{asked:?}");
}
