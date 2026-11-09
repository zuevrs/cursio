//! What a window is asked while a program prints a great deal (r3 of `build82_terminal_feel`): the output of a burst wakes the window ONCE until
//! it has looked, so thousands of chunks are one frame's work and not thousands, and nothing that is printed is lost or put out of order.
//! The measure of a whole window under 50 MB (frames and keys) is a script (`heavy_output_gui.sh`, on a Mac mini: it counts time).

use super::*;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Config;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};

/// The terminal a sink feeds.
type Shared = Arc<FairMutex<Term<Proxy>>>;

/// A sink of a pane with `rows` rows, the terminal it feeds, the flag that says a wake is on its way, and what the window is told.
fn sink(rows: usize) -> (Arc<Sink>, Shared, Arc<AtomicBool>, UnboundedReceiver<Incoming>) {
    let (tx, rx) = unbounded();
    let pending = Arc::new(AtomicBool::new(false));
    let proxy = Proxy::new(tx, pending.clone());
    let term = Arc::new(FairMutex::new(Term::new(Config::default(), &GridSize { cols: 80, rows }, proxy.clone())));
    (Sink::new(term.clone(), proxy), term, pending, rx)
}

/// How many times the window was told to look.
fn wakes(rx: &mut UnboundedReceiver<Incoming>) -> usize {
    std::iter::from_fn(|| rx.try_recv().ok()).filter(|told| matches!(told, Incoming::Pty(PtyEvent::Wakeup))).count()
}

/// Numbered lines, `count` of them from `from`: a chunk of what a program that prints a lot sends.
fn lines(from: usize, count: usize) -> Vec<u8> {
    (from..from + count)
        .flat_map(|number| format!("{number:08} 0123456789abcdef 0123456789abcdef 0123456789abcdef\r\n").into_bytes())
        .collect()
}

/// The text of a row of the screen (a negative line is the history above it).
fn row_text(term: &Term<Proxy>, line: i32) -> String {
    (0..80).map(|column| term.grid()[Line(line)][Column(column)].c).collect::<String>().trim_end().to_string()
}

#[test]
fn a_burst_of_chunks_wakes_the_window_once_until_it_has_looked_and_then_once_for_the_next() {
    let (sink, _term, pending, mut rx) = sink(24);
    for chunk in 0..200 {
        sink.feed(&lines(chunk * 800, 800));
    }
    assert_eq!(wakes(&mut rx), 1, "two hundred chunks are one wake: the frame that follows looks at all of them");
    // The window looks (what `Terminal` does when it handles the wake): the next chunk asks for the next frame, and only once.
    pending.store(false, Ordering::Release);
    sink.feed(&lines(0, 800));
    sink.feed(&lines(0, 800));
    assert_eq!(wakes(&mut rx), 1);
}

#[test]
fn nothing_that_a_burst_prints_is_lost_or_put_out_of_order() {
    let (sink, term, _, _) = sink(24);
    let total = 100 * 800;
    for chunk in 0..100 {
        sink.feed(&lines(chunk * 800, 800));
    }
    let term = term.lock();
    // The cursor is on the empty row under the last line printed; each row above it is the number before.
    assert_eq!(row_text(&term, 23), "");
    for (up, row) in [(1, 22), (2, 21), (22, 1), (23, 0)] {
        assert!(row_text(&term, row).starts_with(&format!("{:08} ", total - up)), "row {row}: {}", row_text(&term, row));
    }
    // And the history above the screen goes on in order, a chunk's edge and more than a chunk away.
    for above in [1, 17, 800, 4_000, 9_000] {
        let number = total - 24 - above + 1;
        assert!(row_text(&term, -above).starts_with(&format!("{number:08} ")), "{above} rows above the screen: {}", row_text(&term, -above));
    }
}
