//! What a pane's Thread at rest wakes the window for. Its program says a heartbeat once a second (`Event::Beat`), however quiet it is, and the heartbeat is a command of the
//! terminal that puts nothing on the screen: a piece of output that is nothing else wakes the pane for nobody, so that a window with a Thread in every pane is not drawn again for each of
//! them each second. Whatever comes with it (text, another command, a word of the Thread, half of a command that began in an earlier piece) is output, and wakes the pane as it did.

use super::*;
use crate::chat::Event;
use alacritty_terminal::term::Config;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};

type Inbox = Arc<Mutex<Vec<Incoming>>>;

/// The key that the pane's Thread says its events with, and one that another pane's has.
const KEY: &str = "00112233445566778899aabbccddeeff";
const OTHER: &str = "ffeeddccbbaa99887766554433221100";

/// A sink of a pane that runs a Thread (the server told its key), what waits for the window to look, the flag that says that a wake of the pane is on its way, and the messages that wake it.
fn sink() -> (Arc<Sink>, Inbox, Arc<AtomicBool>, UnboundedReceiver<Incoming>) {
    let (tx, rx) = unbounded();
    let inbox: Inbox = Arc::new(Mutex::new(Vec::new()));
    let pending = Arc::new(AtomicBool::new(false));
    let proxy = Proxy::buffered(tx, inbox.clone(), pending.clone());
    let term = Arc::new(FairMutex::new(Term::new(Config::default(), &GridSize { cols: 80, rows: 24 }, proxy.clone())));
    let sink = Sink::new(term, proxy);
    sink.hold_key(token(KEY));
    (sink, inbox, pending, rx)
}

fn token(key: &str) -> chat::Token {
    chat::Token::parse(key).expect("a key of a pane")
}

/// The heartbeat as the program writes it on the screen.
fn beat(key: &str) -> String {
    chat::event_command(&token(key), &Event::Beat)
}

/// What the window takes when it looks, as the pump of the pane does: the wake that it was told of is answered.
fn taken(inbox: &Inbox, pending: &AtomicBool) -> Vec<Incoming> {
    pending.store(false, Ordering::Release);
    std::mem::take(&mut *lock(inbox))
}

fn wakes(waiting: &[Incoming]) -> usize {
    waiting.iter().filter(|each| matches!(each, Incoming::Pty(PtyEvent::Wakeup))).count()
}

fn heard(waiting: &[Incoming]) -> usize {
    waiting.iter().filter(|each| matches!(each, Incoming::Chat(_))).count()
}

#[test]
fn a_heartbeat_that_comes_alone_is_heard_by_the_window_and_wakes_the_pane_for_nobody() {
    let (sink, inbox, pending, mut rx) = sink();
    let one = beat(KEY);
    for _ in 0..5 {
        sink.feed(one.as_bytes());
    }
    let waiting = taken(&inbox, &pending);
    assert_eq!(heard(&waiting), 5, "the program hears every heartbeat that the pane said");
    assert_eq!(wakes(&waiting), 0, "and none of them is output that the screen shows: {} things wait", waiting.len());
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).count() >= 1, "the pump is woken to hear them, which is the wake of the chat and not the wake of the screen");
    // Two of them in one read are as much nothing.
    sink.feed(one.repeat(2).as_bytes());
    let waiting = taken(&inbox, &pending);
    assert_eq!((heard(&waiting), wakes(&waiting)), (2, 0));
}

#[test]
fn a_heartbeat_with_anything_else_in_the_piece_wakes_the_pane_as_it_did() {
    let one = beat(KEY);
    let said = chat::event_command(&token(KEY), &Event::Said { text: "hello".into(), fresh: true });
    for (what, piece) in [
        ("text before it", format!("hello\r\n{one}")),
        ("text after it", format!("{one}hello")),
        ("a command of the terminal between two", format!("{one}\x1b]0;a title\x07{one}")),
        ("a command that ends another way", one.replace('\x07', "\x1b\\")),
        ("a word of the Thread", said.clone()),
        ("a word of the Thread beside it", format!("{one}{said}")),
        ("the heartbeat of another pane", beat(OTHER)),
        ("a line that is not a command", "plain\r\n".to_string()),
    ] {
        let (sink, inbox, pending, _rx) = sink();
        sink.feed(piece.as_bytes());
        assert_eq!(wakes(&taken(&inbox, &pending)), 1, "{what}: the pane is woken");
    }
}

#[test]
fn text_that_follows_the_end_of_a_heartbeat_split_in_two_reads_is_output() {
    let (sink, inbox, pending, _rx) = sink();
    let whole = beat(KEY).into_bytes();
    let (head, tail) = whole.split_at(10);
    sink.feed(head);
    assert_eq!(wakes(&taken(&inbox, &pending)), 1, "half of a command is no heartbeat yet");
    // The end of the command and as much text as the head was long: the command is the length of the piece all the same, and the piece is not only the command.
    let mut second = tail.to_vec();
    second.extend(std::iter::repeat_n(b'x', head.len()));
    sink.feed(&second);
    assert_eq!(wakes(&taken(&inbox, &pending)), 1, "the text is on the screen and the pane is woken for it");
    // The scanner is between commands again, and a whole heartbeat is quiet again.
    sink.feed(&whole);
    let waiting = taken(&inbox, &pending);
    assert_eq!((heard(&waiting), wakes(&waiting)), (1, 0));
}

#[test]
fn a_pane_that_was_woken_and_has_not_been_looked_at_is_woken_once_whatever_the_heartbeats_say() {
    let (sink, inbox, pending, _rx) = sink();
    sink.feed(b"output\r\n");
    sink.feed(beat(KEY).as_bytes());
    sink.feed(b"more\r\n");
    let waiting = taken(&inbox, &pending);
    assert_eq!((heard(&waiting), wakes(&waiting)), (1, 1), "the wake of the output stands, and the heartbeat is heard once");
}
