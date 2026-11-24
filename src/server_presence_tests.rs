//! Who else is attached to the server (b3716, `server_presence.rs`): a window that said `Request::Away` is told how many OTHER windows there are, how many of those are
//! away and for how long, when it says it and whenever another window comes, goes or says it is away or back. A window of an older build says nothing, so it is counted
//! as one that is here and is never sent a word that it cannot read; a command line is no window. The windows are the server's test windows (a queue to read, no socket).

use super::light_tests::window;
use super::*;

type Frame = Arc<Vec<u8>>;

/// A window of the person: a connection that said `outside` in its greeting, as every window does.
fn person(id: u64) -> (Arc<Client>, mpsc::Receiver<Frame>) {
    let (out, queue) = mpsc::sync_channel::<Frame>(1024);
    let (stream, _far_end) = UnixStream::pair().expect("a pair of sockets");
    let client = Client { id, out, stream, alive: Arc::new(AtomicBool::new(true)), outside: true, native: false, feeds: AtomicBool::new(false), tabs: true, lag: Arc::new(Lag::default()) };
    (Arc::new(client), queue)
}

/// A window comes the way `serve_within` takes one: it is among the clients, and the windows that count the others are told.
fn join(server: &Arc<Server>, window: &Arc<Client>) {
    lock(&server.clients).push(window.clone());
    server.window_joined(window);
}

/// A window goes the way `serve_within` lets one go.
fn leave(server: &Arc<Server>, window: &Arc<Client>) {
    lock(&server.clients).retain(|other| other.id != window.id);
    server.forget_presence(window);
}

fn say(server: &Arc<Server>, window: &Arc<Client>, away: bool) {
    assert!(server.handle(window, Request::Away { away }), "the connection goes on");
}

/// What the window was told of the others, oldest first: how many, how many are away, and whether a length of time came with it.
fn told(heard: &mpsc::Receiver<Frame>) -> Vec<(u32, u32, bool)> {
    std::iter::from_fn(|| heard.try_recv().ok())
        .filter_map(|frame| {
            let mut bytes: &[u8] = &frame;
            match wire::read_raw(&mut bytes).ok()?.into_outgoing().ok()? {
                wire::Outgoing::Reply(Reply::Attached { others, away, away_for_ms }) => Some((others, away, away_for_ms.is_some())),
                _ => None,
            }
        })
        .collect()
}

#[test]
fn the_count_is_of_the_others_with_the_longest_away_named() {
    let now = Instant::now();
    assert_eq!(presence::tally(&[], now), (0, 0, None), "nobody else is nobody to tell of");
    assert_eq!(presence::tally(&[presence::Seen::Here, presence::Seen::Here], now), (2, 0, None), "windows that are here are counted and no time is named");
    let (long, short) = (now - Duration::from_secs(900), now - Duration::from_secs(30));
    let seen = [presence::Seen::Here, presence::Seen::Away(short), presence::Seen::Away(long), presence::Seen::Here];
    assert_eq!(presence::tally(&seen, now), (4, 2, Some(Duration::from_secs(900))), "of two that are away, the time is the one that has been away the longest");
}

#[test]
fn a_window_that_says_away_is_told_who_else_is_attached_and_again_when_the_others_come_go_or_turn_away() {
    let server = Server::new_test_server();
    let ((one, heard_one), (two, heard_two)) = (person(1), person(2));
    join(&server, &one);
    assert!(told(&heard_one).is_empty(), "a window that has said nothing is told nothing, even when it is alone");

    say(&server, &one, false);
    assert_eq!(told(&heard_one), vec![(0, 0, false)], "saying that it is here tells it that it is the only one");

    join(&server, &two);
    assert_eq!(told(&heard_one), vec![(1, 0, false)], "a window that comes is one more of the others");
    assert!(told(&heard_two).is_empty(), "and the one that came has said nothing yet, so it is told nothing");

    say(&server, &two, true);
    assert_eq!(told(&heard_two), vec![(1, 0, false)], "the window that went away is told of the one that is here, and not of itself");
    assert_eq!(told(&heard_one), vec![(1, 1, true)], "the one that is here is told that the other is away, and for how long");

    say(&server, &two, false);
    assert_eq!(told(&heard_one), vec![(1, 0, false)], "when it is back nobody is away");
    leave(&server, &two);
    assert_eq!(told(&heard_one), vec![(0, 0, false)], "and when it goes it is one fewer");
    assert!(!lock(&server.presence.said).contains_key(&2), "what a window said of itself goes with it");
}

#[test]
fn a_window_of_an_older_build_is_counted_as_here_and_is_told_nothing() {
    let server = Server::new_test_server();
    let ((new, heard_new), (old, heard_old)) = (person(1), person(2));
    join(&server, &new);
    say(&server, &new, false);
    join(&server, &old);
    leave(&server, &old);
    assert_eq!(told(&heard_new), vec![(0, 0, false), (1, 0, false), (0, 0, false)], "the older window is one of the others while it is attached");
    assert!(heard_old.try_recv().is_err(), "a word that the older window cannot read ends its conversation, so it is sent no word at all");
}

#[test]
fn a_command_line_is_no_window() {
    let server = Server::new_test_server();
    let (one, heard_one) = person(1);
    let (line, heard_line) = window(3);
    join(&server, &one);
    say(&server, &one, false);
    join(&server, &line);
    leave(&server, &line);
    assert_eq!(told(&heard_one), vec![(0, 0, false)], "a program that connects for a moment is neither counted nor told");
    assert!(heard_line.try_recv().is_err(), "and says nothing to it");
}

#[test]
fn saying_away_again_keeps_the_moment_that_the_window_went() {
    let server = Server::new_test_server();
    let (one, _heard) = person(1);
    join(&server, &one);
    say(&server, &one, true);
    let first = lock(&server.presence.said).get(&1).copied().flatten().expect("it is away");
    std::thread::sleep(Duration::from_millis(5));
    say(&server, &one, true);
    assert_eq!(lock(&server.presence.said).get(&1).copied().flatten(), Some(first), "away since the first time, and not since the last time it said it");
}

/// A window that is served over a socket pair by `serve`, as a connection of the real server is: it greets, and what the server says to it is read off its end. It says
/// no `outside`, so the server starts no plugin host for it; it is a window by what it says next, `Away`.
struct Seat {
    stream: UnixStream,
    heard: mpsc::Receiver<Reply>,
}

fn seated(server: &Arc<Server>) -> Seat {
    let (mine, theirs) = UnixStream::pair().expect("a pair of sockets");
    let serving = server.clone();
    std::thread::spawn(move || serving.serve(theirs));
    let mut writer = mine.try_clone().expect("a second handle");
    writer.write_all(&wire::control(&Request::Hello { version: wire::VERSION, outside: false, native: false, tabs: true })).expect("the greeting");
    let mut reader = BufReader::new(mine.try_clone().expect("a third handle"));
    let (tx, heard) = mpsc::channel();
    std::thread::spawn(move || {
        while let Ok(raw) = wire::read_raw(&mut reader) {
            if let Ok(wire::Outgoing::Reply(reply)) = raw.into_outgoing()
                && tx.send(reply).is_err()
            {
                break;
            }
        }
    });
    Seat { stream: mine, heard }
}

impl Seat {
    fn says(&mut self, request: &Request) {
        self.stream.write_all(&wire::control(request)).expect("the request");
    }

    /// The window goes: the connection is cut at both ends, which a mere drop of this handle does not do while the thread that reads it holds another.
    fn goes(self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }

    /// The next count that this window is told of the others, within the slack: how many, how many are away, and whether a length of time came with it.
    fn attached(&self) -> Option<(u32, u32, bool)> {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(3));
        loop {
            let left = until.checked_duration_since(Instant::now())?;
            match self.heard.recv_timeout(left) {
                Ok(Reply::Attached { others, away, away_for_ms }) => return Some((others, away, away_for_ms.is_some())),
                Ok(_) => {}
                Err(_) => return None,
            }
        }
    }
}

#[test]
fn over_real_connections_a_window_hears_of_the_others_that_say_away_and_of_the_one_that_leaves() {
    let server = Server::new_test_server();
    let (mut one, mut two) = (seated(&server), seated(&server));
    one.says(&Request::Away { away: false });
    assert_eq!(one.attached(), Some((0, 0, false)), "alone, as far as the server knows");
    two.says(&Request::Away { away: true });
    assert_eq!(two.attached(), Some((1, 0, false)), "the second window is told of the first, which is here");
    assert_eq!(one.attached(), Some((1, 1, true)), "and the first is told that the second is away, and for how long");
    two.says(&Request::Away { away: false });
    assert_eq!(one.attached(), Some((1, 0, false)), "the second is back");
    // The second window goes: its connection ends, and the first is told that it is alone again.
    two.goes();
    assert_eq!(one.attached(), Some((0, 0, false)), "a window that is gone is not counted");
}
