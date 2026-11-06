//! A window behind a slow line that looks at a pane which prints faster than the line brings it (b480, fix151; b469 made the window wait for a
//! slow picture, this is the server's side of the same line). Each window has a queue of 1,024 frames that its writer thread empties into the
//! line. A pane that prints more than the line carries fills it, and the thread that reads the pane (which holds the pane's lock) then waited
//! for room, a frame at a time, and for 10 s at most: the pane was held up by its slowest window (every other window, and the program that
//! prints, with it), and a window that was slower still was cut, looked for again by its Computer, sent the whole picture from its first byte
//! again, and cut again. The line here brings 4,000 bytes in a second (`Filter::Slow`), and the pane prints a hundred times that in a moment.
//! Nothing here starts a real agent or a pseudo-terminal: the pane is the server's test pane, which has no program.
//!
//! What the second test measures is BYTES, never how long it took (b722, fix189 t6: it waited 20 s for the last row and failed six times in the
//! sharded gate, with the window's screen 78 reads short of it, and never alone). The line was paced by sleeps of 10 ms, so a loaded Mac carried
//! less than its 4,000 bytes a second, and what the window has to be given took as long as the load asked: 6 s alone, 24 s with the test held still
//! for six parts of seven of the time (since b983 the line counts its speed on the clock, `slow_piece`, and keeps it on average whatever the machine
//! does with its sleeps; the numbers below were measured before that and are bounds that it still keeps). So the wait is for the line's progress (it ends at the last row, or when the line has carried nothing for
//! 30 s) and what is judged is how many bytes the line had carried by then. A server that lets go of what the line cannot carry has carried what
//! stood in the sockets (about 18 KB), a picture of the pane each time its queue overflowed (twice at the most in 3,000 reads) and the reads that
//! were queued after the last picture (the queue holds 1,024 frames, 84 KB): 18 KB when quiet, 61 KB on a Mac that was loaded, 95 KB at the most
//! that was seen. A server that sends every read has carried every one of the 246,000 bytes by the time the last of them is on the screen
//! (`carried_most`). The same measure is run on a server that does send every read, and it has to fail.

use super::hostile_kit::*;
use super::*;
use crate::testkit::slack_for;

/// The patience of the window's own side: long, for what is tested here is what the server does.
const LONG: Duration = Duration::from_secs(20);

/// How many reads of the program are printed: each is 82 bytes with its frame, so that the 4,000 bytes a second of the line carry forty-nine
/// of them in a second, and the queue of 1,024 frames is full in the first moments.
const READS: usize = 3_000;

/// The rate of the line of the test (bytes a second): what the pane prints in a moment is more than a minute of it.
const SLOW: usize = 4_000;

/// A line twenty-five times as fast, for the test that runs a server which does send every read: it has to fail, and to see that it has carried
/// every read it does not need to wait for a line of 4,000 bytes a second.
const FAST: usize = 100_000;

/// How long a line may carry nothing before the wait for the last row is given up: a line that stands still (nothing here ever did), so a test
/// that is broken ends, and a line that is only slow is waited for.
const STANDS_STILL: Duration = Duration::from_secs(30);

/// What the pane prints in its `n`th read, and what is its last row: one row of the pane's 80 columns, so that none of them wraps.
fn read_of(n: usize) -> String {
    format!("line {n:05} {}\r\n", "x".repeat(60))
}

/// What all the reads are as frames on the line (`wire::output`: five bytes of head, four of the pane's number, the read): what sending every
/// one of them would have asked of it.
fn printed_in_all() -> usize {
    (0..READS).map(|n| wire::output(7, read_of(n).as_bytes()).len()).sum()
}

/// The most that the line may have carried when the window is shown the last row of the pane, for a server that lets go of what the line cannot
/// carry: nine tenths of what was printed. That server has carried the sockets, a picture or two and the queue that followed the last picture
/// (1,024 frames of 82 bytes), so a run has needed 18 KB quiet, 61 KB loaded and 95 KB at the most, of the 246,000 bytes: the size of the queue
/// keeps it under the bound for as long as the pane prints faster than the line, which it does a hundred times over. One that sends every read
/// has carried all of them by the time the last is shown, and the tenth that is left over is only room for a frame shorter than it was reckoned.
fn carried_most(printed: usize) -> usize {
    printed / 10 * 9
}

/// A real server of this build behind a line of `rate` bytes a second, a window that looks at its pane (7), and what that window has of it. The
/// pane of a Thread (`thread`) is the one that the server does NOT let go of the output of: a window that cannot keep up with it is waited for,
/// frame by frame, as every pane was before b480 (`Pane::broadcast_output`), which is a server that sends every read.
fn slow_window(rate: usize, thread: bool) -> (RealFar, Closing, Arc<Sink>, std::sync::mpsc::Receiver<Vec<u8>>) {
    let far = RealFar::new(Filter::Slow(rate));
    let inputs = far.server().add_test_pane(7, None, if thread { "cursio" } else { "zsh" }, thread.then_some("a thread's pane"));
    far.server().feed_test_pane(7, "THE FIRST LINE\r\n");
    let session = far.session(LONG, LONG).expect("a real server of this build");
    let (sink, _told) = pane_of(&session, 7);
    session.request(&Request::Attach { pane: 7, cols: 0, rows: 0, cell_w: 0, cell_h: 0 });
    assert!(within(Duration::from_secs(10), || screen_of(&sink).contains("THE FIRST LINE")), "the window never was shown the pane");
    (far, session, sink, inputs)
}

/// The pane prints every read, from a thread of its own as the thread that reads a program does.
fn print_all(far: &RealFar) -> std::thread::JoinHandle<()> {
    let server = far.server().clone();
    std::thread::Builder::new()
        .name("the pane prints".into())
        .spawn(move || (0..READS).for_each(|n| server.print_test_pane(7, &read_of(n))))
        .expect("a thread")
}

/// What a window was given by the time it was shown the last row of the pane.
#[derive(Debug)]
struct Went {
    /// What its line carried in all (`RealFar::carried`), by the time it was shown the row or the wait ended.
    carried: usize,
    /// What all the reads are as frames.
    printed: usize,
    /// Whether the last row of the pane is on its screen.
    shown: bool,
}

/// Waits until the window is shown the last row, and says what its line had carried by then. The wait ends at the row, at the moment the line has
/// carried `carried_most` (a server that sends every read sends the last one last, so the row is not coming soon: it is not waited for to the
/// end, which would be a minute on a slow line), or when the line has carried nothing for `STANDS_STILL`. Not at a time of day: a slow line is
/// waited for as long as it moves.
fn watch(far: &RealFar, sink: &Sink, last: &str) -> Went {
    let printed = printed_in_all();
    let (mut seen, mut since) = (far.carried.load(Ordering::SeqCst), Instant::now());
    let until = Instant::now() + slack_for(Duration::from_secs(600));
    loop {
        // The row first and the bytes after it: a row that is on the screen has been carried, so that what is counted is not less than it needed.
        let shown = screen_of(sink).contains(last);
        let carried = far.carried.load(Ordering::SeqCst);
        if shown || carried >= carried_most(printed) || Instant::now() >= until {
            return Went { carried, printed, shown };
        }
        if carried != seen {
            (seen, since) = (carried, Instant::now());
        } else if since.elapsed() >= slack_for(STANDS_STILL) {
            return Went { carried, printed, shown };
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Whether what the window was given is what a server that lets go of what a line cannot carry gives: the last row shown, and the line not
/// made to carry the reads that it could not. What the line carried is the bytes, and a loaded machine does not make them more than a few
/// pictures; it only makes them take longer, which is not asked.
fn verdict(went: &Went) -> Result<(), String> {
    let Went { carried, printed, shown } = *went;
    if carried >= carried_most(printed) {
        return Err(format!(
            "its line carried {carried} of the {printed} bytes that were printed: the server queued the reads that the line could not carry, and not the pane as it is now"
        ));
    }
    if !shown {
        return Err(format!("the window was never shown the last row of the pane: its line carried {carried} of the {printed} bytes that were printed"));
    }
    Ok(())
}

#[test]
fn a_pane_that_prints_faster_than_a_window_reads_is_not_held_up_by_it() {
    let (far, _session, _sink, _inputs) = slow_window(SLOW, false);
    let printing = print_all(&far);
    let began = Instant::now();
    let done = within(Duration::from_secs(3), || printing.is_finished());
    assert!(done, "the pane had not printed {READS} reads after {:?}: it waits for a window whose line brings 4,000 bytes a second", began.elapsed());
    printing.join().expect("the printing ended");
}

#[test]
fn a_window_that_cannot_keep_up_stays_and_is_shown_the_pane_as_it_is_now() {
    let (far, session, sink, _inputs) = slow_window(SLOW, false);
    let last = read_of(READS - 1).trim_end().to_string();
    let printing = print_all(&far);
    // The window is given the pane as it is at the end: not the 3,000 reads (246,000 bytes: more than a minute on this line), but a picture of
    // the pane, whose rows are the last of them. How long that takes is the line's, and a loaded machine's: what is asked is how many bytes
    // the line carried to bring it.
    let went = watch(&far, &sink, &last);
    let connects = far.connects.load(Ordering::SeqCst);
    eprintln!(
        "slow busy pane: the line carried {} of the {} bytes that were printed by the time the last row was shown ({})",
        went.carried,
        went.printed,
        if went.shown { "shown" } else { "not shown" }
    );
    if let Err(why) = verdict(&went) {
        panic!("{why}; {connects} connections; its screen is {:?}", screen_of(&sink));
    }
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

#[test]
fn what_a_window_was_given_is_judged_by_the_bytes_its_line_carried_and_not_by_the_time_it_took() {
    let printed = 246_000;
    let went = |carried: usize, shown: bool| Went { carried, printed, shown };
    // A server that lets go of what a line cannot carry: the sockets and a picture are carried, quiet or held still.
    assert_eq!(verdict(&went(18_000, true)), Ok(()));
    assert_eq!(verdict(&went(95_000, true)), Ok(()), "a loaded machine carries a few pictures more, and that is not what is judged");
    assert_eq!(verdict(&went(carried_most(printed) - 1, true)), Ok(()), "and a byte under the bound is not over it");
    // A server that sent every read has carried every one of them by the time the last is on the screen.
    assert!(verdict(&went(printed, true)).is_err(), "all the reads were carried");
    assert!(verdict(&went(carried_most(printed), true)).is_err(), "the bound itself is already too much");
    // A window that was not shown the row at all is not given a pass by how little was carried.
    assert!(verdict(&went(100, false)).is_err());
}

#[test]
fn a_server_that_sends_every_read_fails_the_measurement_that_a_server_that_lets_go_of_them_passes() {
    // The pane of a Thread is sent every read: the pane waits for the window, frame by frame (that is what every pane did before b480), so that
    // the line carries all of them. The line is fast here, so that this is reached in a moment and the measurement says so without a minute of
    // waiting; the same pane on the slow line is the test above.
    let (far, session, sink, _inputs) = slow_window(FAST, true);
    let last = read_of(READS - 1).trim_end().to_string();
    let printing = print_all(&far);
    let went = watch(&far, &sink, &last);
    let why = verdict(&went).expect_err("a server that sends every read was let pass");
    assert!(went.carried >= carried_most(went.printed), "it failed for another reason than the bytes: {why}");
    // The window and its line go, so that the thread that prints is not held by a queue that nobody empties any more.
    drop(session);
    drop(far);
    printing.join().expect("the printing ended");
}
