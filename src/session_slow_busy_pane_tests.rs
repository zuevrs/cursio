//! A window behind a slow line that looks at a pane which prints faster than the line brings it (b480, fix151; b469 made the window wait for a
//! slow picture, this is the server's side of the same line). Each window has a queue of 1,024 frames that its writer thread empties into the
//! line. A pane that prints more than the line carries fills it, and the thread that reads the pane (which holds the pane's lock) then waited
//! for room, a frame at a time, and for 10 s at most: the pane was held up by its slowest window (every other window, and the program that
//! prints, with it), and a window that was slower still was cut, looked for again by its Computer, sent the whole picture from its first byte
//! again, and cut again. The line here brings 4,000 bytes in a second (`Filter::Slow`), and the pane prints a hundred times that in a moment.
//! Nothing here starts a real agent or a pseudo-terminal: the pane is the server's test pane, which has no program.

use super::hostile_kit::*;
use super::*;

/// The patience of the window's own side: long, for what is tested here is what the server does.
const LONG: Duration = Duration::from_secs(20);

/// How many reads of the program are printed: each is about ninety bytes with its frame, so that the 4,000 bytes a second of the line carry
/// forty of them in a second, and the queue of 1,024 frames is full in the first moments.
const READS: usize = 3_000;

/// What the pane prints in its `n`th read, and what is its last row: one row of the pane's 80 columns, so that none of them wraps.
fn read_of(n: usize) -> String {
    format!("line {n:05} {}\r\n", "x".repeat(60))
}

/// A real server of this build behind a line of 4,000 bytes a second, a window that looks at its pane (7), and what that window has of it.
fn slow_window() -> (RealFar, Closing, Arc<Sink>, std::sync::mpsc::Receiver<Vec<u8>>) {
    let far = RealFar::new(Filter::Slow(4_000));
    let inputs = far.server().add_test_pane(7, None, "zsh", None);
    far.server().feed_test_pane(7, "THE FIRST LINE\r\n");
    let session = far.session(LONG, LONG).expect("a real server of this build");
    let (sink, _told) = pane_of(&session, 7);
    session.request(&Request::Attach { pane: 7, cols: 0, rows: 0, cell_w: 0, cell_h: 0 });
    assert!(within(Duration::from_secs(10), || screen_of(&sink).contains("THE FIRST LINE")), "the window never was shown the pane");
    (far, session, sink, inputs)
}

#[test]
fn a_pane_that_prints_faster_than_a_window_reads_is_not_held_up_by_it() {
    let (far, _session, _sink, _inputs) = slow_window();
    let server = far.server().clone();
    let printing = std::thread::Builder::new()
        .name("the pane prints".into())
        .spawn(move || (0..READS).for_each(|n| server.print_test_pane(7, &read_of(n))))
        .expect("a thread");
    let began = Instant::now();
    let done = within(Duration::from_secs(3), || printing.is_finished());
    assert!(done, "the pane had not printed {READS} reads after {:?}: it waits for a window whose line brings 4,000 bytes a second", began.elapsed());
    printing.join().expect("the printing ended");
}

#[test]
fn a_window_that_cannot_keep_up_stays_and_is_shown_the_pane_as_it_is_now() {
    let (far, session, sink, _inputs) = slow_window();
    let server = far.server().clone();
    let last = read_of(READS - 1).trim_end().to_string();
    let printing = std::thread::Builder::new()
        .name("the pane prints".into())
        .spawn(move || (0..READS).for_each(|n| server.print_test_pane(7, &read_of(n))))
        .expect("a thread");
    // The window is given the pane as it is at the end: not the 3,000 reads (270,000 bytes: more than a minute on this line), but a picture of
    // the pane, whose rows are the last of them, within the time that a picture of a hundred rows takes.
    let came = within(Duration::from_secs(20), || screen_of(&sink).contains(&last));
    let connects = far.connects.load(Ordering::SeqCst);
    assert!(came, "the window never was shown the last row of the pane: {connects} connections; its screen is {:?}", screen_of(&sink));
    assert_eq!(connects, 1, "the window was cut and its Computer looked for it again");
    assert_eq!(session.condition(), Condition::Up);
    // Its screen is the pane's, row for row: the 24 last rows of what was printed, whole and in order.
    let rows: Vec<String> = screen_of(&sink).lines().map(str::to_string).collect();
    let first = READS - rows.len();
    for (at, row) in rows.iter().enumerate() {
        assert_eq!(*row, read_of(first + at).trim_end(), "row {at} of the window's screen");
    }
    printing.join().expect("the printing ended");
}
