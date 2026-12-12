//! What a window is told while a program rings the bell, or asks of its terminal, a great many times: the rings that come one after another are one
//! piece of news until the window has looked, and what only the server answers is no news of the window's at all. Printing a binary file is a bell in
//! every 256 bytes, and the reader of a pane is much faster than the thread that draws: each ring that was a message was a queue without an end.
//! Nothing that is printed is lost or put out of order. The window as a whole under such a stream is a script (`heavy_output_gui.sh`, on a Mac mini).

use super::*;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Config;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};

type Shared = Arc<FairMutex<Term<Proxy>>>;
type Inbox = Arc<Mutex<Vec<Incoming>>>;

/// A sink of a pane of 24 rows, its terminal, what waits for the window to look (`Terminal::inbox`) and the messages that wake it.
fn sink() -> (Arc<Sink>, Shared, Inbox, UnboundedReceiver<Incoming>) {
    let (tx, rx) = unbounded();
    let inbox: Inbox = Arc::new(Mutex::new(Vec::new()));
    let proxy = Proxy::buffered(tx, inbox.clone(), Arc::new(AtomicBool::new(false)));
    let term = Arc::new(FairMutex::new(Term::new(Config::default(), &GridSize { cols: 80, rows: 24 }, proxy.clone())));
    (Sink::new(term.clone(), proxy), term, inbox, rx)
}

/// What the window takes when it looks, as `Terminal::flush_incoming` takes it.
fn taken(inbox: &Inbox) -> Vec<Incoming> {
    std::mem::take(&mut *lock(inbox))
}

/// How many bells are among what was taken.
fn rings(waiting: &[Incoming]) -> usize {
    waiting.iter().filter(|each| matches!(each, Incoming::Pty(PtyEvent::Bell))).count()
}

/// How many messages woke the window since it last asked.
fn messages(rx: &mut UnboundedReceiver<Incoming>) -> usize {
    std::iter::from_fn(|| rx.try_recv().ok()).count()
}

/// The text of a row of the screen (a negative line is the history above it).
fn row_text(term: &Term<Proxy>, line: i32) -> String {
    (0..80).map(|column| term.grid()[Line(line)][Column(column)].c).collect::<String>().trim_end().to_string()
}

#[test]
fn rings_that_come_one_after_another_are_one_piece_of_news_until_the_window_has_looked() {
    let (sink, _term, inbox, mut rx) = sink();
    // Four hundred thousand rings, in the pieces that a reader takes off a pane.
    for _ in 0..100 {
        sink.feed(&[7u8; 4096]);
    }
    let waiting = taken(&inbox);
    assert_eq!(rings(&waiting), 1, "four hundred thousand rings, and the window has one to hear: {} things wait", waiting.len());
    assert!(waiting.len() <= 2, "a ring and the wake of the pane, and nothing else waits: {}", waiting.len());
    assert!(messages(&mut rx) <= 2, "and the thread that draws is woken for that, not for each ring");

    // The window looked: the next ring is news, and it wakes the window again.
    sink.feed(&[7u8; 64]);
    assert_eq!(rings(&taken(&inbox)), 1);
    assert!(messages(&mut rx) >= 1, "a ring that nobody heard of wakes the window");
}

#[test]
fn a_ring_with_other_news_between_two_rings_keeps_its_place() {
    let (sink, _term, inbox, _rx) = sink();
    // A bell, a title (ended by ST, so that the title's own end is not a bell), a bell.
    sink.feed(b"\x07\x1b]0;one\x1b\\\x07\x07");
    let told: Vec<&'static str> = taken(&inbox)
        .iter()
        .filter_map(|each| match each {
            Incoming::Pty(PtyEvent::Bell) => Some("bell"),
            Incoming::Pty(PtyEvent::Title(_)) => Some("title"),
            _ => None,
        })
        .collect();
    assert_eq!(told, ["bell", "title", "bell"], "a title between two rings is said in its place, and the two rings after it are one");
}

#[test]
fn what_only_the_server_answers_is_no_news_for_the_window_however_often_it_is_asked() {
    let (sink, _term, inbox, mut rx) = sink();
    // The device attributes, the status and the cursor of the program's terminal, the colours of the screen and the size of the text area: asked
    // seven thousand times in all.
    let asks = b"\x1b[c\x1b[5n\x1b[6n\x1b]11;?\x1b\\\x1b]10;?\x1b\\\x1b[14t\x1b[18t".repeat(1000);
    sink.feed(&asks);
    let waiting = taken(&inbox);
    let news: Vec<&Incoming> = waiting.iter().filter(|each| !matches!(each, Incoming::Pty(PtyEvent::Wakeup))).collect();
    assert!(news.is_empty(), "{} things wait for the window to let go of", news.len());
    assert!(messages(&mut rx) <= 2, "and the thread that draws is not woken for each");
}

#[test]
fn nothing_that_is_printed_between_the_rings_is_lost_or_put_out_of_order() {
    let (sink, term, inbox, _rx) = sink();
    let total = 500;
    let text: Vec<u8> = (0..total).flat_map(|number| format!("line {number:05}\x07\x07\r\n\x07").into_bytes()).collect();
    for piece in text.chunks(1000) {
        sink.feed(piece);
    }
    assert_eq!(rings(&taken(&inbox)), 1);
    let term = term.lock();
    // The cursor is on the empty row under the last line; each row above it is the line before, and the history goes on in order.
    for (up, row) in [(1, 22), (2, 21), (22, 1), (23, 0)] {
        assert_eq!(row_text(&term, row), format!("line {:05}", total - up), "row {row}");
    }
    for above in [1, 17, 100, 400] {
        assert_eq!(row_text(&term, -above), format!("line {:05}", total - 24 - above + 1), "{above} rows above the screen");
    }
}
