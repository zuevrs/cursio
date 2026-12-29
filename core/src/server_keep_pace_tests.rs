//! The pace at which a pane that is kept for a closed tab is read (`server_keep.rs`, `Reads`): a program that floods fills its terminal and waits there, and a program that prints a
//! little goes on as it did. The reader is the server's own (`read_pane_paced`) on one end of a pair of sockets, with a thread that writes what a program would print on the other;
//! no program is started.

use super::keep::{Pace, Reads};
use super::*;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// A pace that a table can be read off: a thousand bytes at once and five hundred a second.
const SMALL: Pace = Pace { burst: 1000, per_sec: 500 };

#[test]
fn a_reader_of_a_kept_pane_takes_a_burst_and_then_earns_what_it_reads_at_the_pace() {
    let t0 = Instant::now();
    let mut reads = Reads::new(SMALL, t0);
    assert_eq!(reads.rest(true, t0), None, "the burst is there from the start");
    reads.took(600);
    assert_eq!(reads.rest(true, t0), None, "and what is left of it");
    reads.took(600);
    // 200 bytes owed at 500 a second is 400 ms, which is more than a reader waits in one piece.
    assert_eq!(reads.rest(true, t0), Some(ms(100)));
    // 100 ms earn 50 bytes: 150 are owed still.
    assert_eq!(reads.rest(true, t0 + ms(100)), Some(ms(100)));
    // 400 ms more earn 200: the 150 are paid and 50 of the next are in hand.
    assert_eq!(reads.rest(true, t0 + ms(500)), None);
    // The allowance never grows past the burst, whatever the pane rested.
    assert_eq!(reads.rest(true, t0 + ms(60_000)), None);
    reads.took(1000);
    assert!(reads.rest(true, t0 + ms(60_000)).is_some(), "a minute of rest is a burst and not a minute's worth");
}

#[test]
fn a_pane_that_is_not_kept_is_never_held_back_and_has_a_whole_burst_when_it_is_kept_next() {
    let t0 = Instant::now();
    let mut reads = Reads::new(SMALL, t0);
    for step in 0..50 {
        reads.took(100_000);
        assert_eq!(reads.rest(false, t0 + ms(step)), None, "an open pane is read as fast as its program writes");
    }
    assert_eq!(reads.rest(true, t0 + ms(50)), None, "kept: the first read is free");
    reads.took(1000);
    assert!(reads.rest(true, t0 + ms(50)).is_some(), "and the burst was that");
    // Taken back again: nothing is owed.
    assert_eq!(reads.rest(false, t0 + ms(51)), None);
    assert_eq!(reads.rest(true, t0 + ms(52)), None);
}

#[test]
fn a_wait_is_never_shorter_than_a_beat_nor_longer_than_a_tenth_of_a_second() {
    let t0 = Instant::now();
    let mut fast = Reads::new(Pace { burst: 10, per_sec: 1_000_000 }, t0);
    fast.took(11);
    assert_eq!(fast.rest(true, t0), Some(ms(10)), "a byte owed at a megabyte a second is a few microseconds, and the thread does not wake for that");
    let mut slow = Reads::new(Pace { burst: 10, per_sec: 1 }, t0);
    slow.took(1_000_000);
    assert_eq!(slow.rest(true, t0), Some(ms(100)), "a pane taken back is read at full speed within a tenth of a second, whatever it owes");
    let mut none = Reads::new(Pace { burst: 10, per_sec: 0 }, t0);
    none.took(11);
    assert_eq!(none.rest(true, t0), Some(ms(100)), "a pace of nothing does not divide by it");
}

/// The reader of a pane with a pair of sockets for its pty.
#[cfg(unix)]
mod on_a_pair_of_sockets {
    use super::super::light_tests::{numbers, pane_of};
    use super::*;
    use std::os::fd::OwnedFd;

    /// The pace of these readers: 32 KiB at once and 16 KiB a second, so that a test can tell a reader that waits from a reader that is only busy.
    const SLOW: Pace = Pace { burst: 32 << 10, per_sec: 16 << 10 };
    /// What a test writes: 60,000 lines of 13 bytes (a number of 11 digits and the end of the line), more than twenty times the burst and far more than a pair of sockets holds.
    const LINES: usize = 60_000;
    const DIGITS: usize = 11;
    const LINE: usize = DIGITS + 2;

    /// The reader of `pane` over one end of a pair of sockets, at `pace`, and the other end for the program.
    fn reader(server: &Arc<Server>, pane: &Arc<Pane>, pace: Pace) -> (std::thread::JoinHandle<()>, UnixStream) {
        let (reading, far) = UnixStream::pair().expect("a pair of sockets");
        let (server, pane) = (server.clone(), pane.clone());
        let reading = std::thread::spawn(move || read_pane_paced(server, pane, File::from(OwnedFd::from(reading)), pace));
        (reading, far)
    }

    /// The program: it prints `lines` numbered lines and ends, which the reader sees as the end of the output.
    fn print_in_a_thread(mut far: UnixStream, lines: usize) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || {
            let _ = far.write_all(&numbers(lines));
        })
    }

    /// How many of the numbered lines the pane's terminal has taken so far: the last whole number on its screen.
    fn reached(pane: &Pane) -> usize {
        let screen = snapshot::text(&lock(&pane.inner).term, 0);
        screen
            .lines()
            .filter(|line| line.len() == DIGITS)
            .filter_map(|line| line.parse::<u64>().ok())
            .max()
            .map_or(0, |last| (last - 10_000_000_000 + 1) as usize)
    }

    /// Waits for `reached` to be `lines`, as long as `most` allows, and says how far it got.
    fn wait_for(pane: &Pane, lines: usize, most: Duration) -> usize {
        let began = Instant::now();
        while reached(pane) < lines && began.elapsed() < most {
            std::thread::sleep(ms(5));
        }
        reached(pane)
    }

    #[test]
    fn a_kept_pane_that_floods_is_read_at_a_pace_and_the_rest_is_there_in_order_when_it_is_taken_back() {
        let server = Server::new_test_server();
        let (pane, _inputs) = pane_of(&server, 1, 100_000, 20, 24);
        server.keep_pane(1, 600, Instant::now()).unwrap();
        let (reading, far) = reader(&server, &pane, SLOW);
        let writing = print_in_a_thread(far, LINES);

        // The burst is read at once: a pane that is kept is read, and not stopped.
        let burst = SLOW.burst / LINE;
        let at_first = wait_for(&pane, burst, Duration::from_secs(60));
        assert!(at_first >= burst, "the burst was not read: {at_first} lines of {burst}");

        // Then it waits. In half a second it takes what the pace gives (and the one read that the pace cannot cut in two), and not what is there to take.
        let waited = Instant::now();
        std::thread::sleep(ms(500));
        let later = reached(&pane);
        let allowed = (64 << 10) + (SLOW.per_sec as f64 * waited.elapsed().as_secs_f64()) as usize;
        assert!(
            (later - at_first) * LINE <= allowed,
            "{} lines were read in {:?} at a pace of {} bytes a second",
            later - at_first,
            waited.elapsed(),
            SLOW.per_sec
        );
        assert!(later < LINES, "a flood that is read at a pace is not over in half a second");
        assert!(!writing.is_finished(), "the program is held at its full terminal and has not finished");

        // Taken back (Reopen Closed Tab): what is left comes at full speed, all of it, and in order.
        server.keep_pane(1, 0, Instant::now()).unwrap();
        assert_eq!(wait_for(&pane, LINES, Duration::from_secs(60)), LINES, "the last line of what the program printed is on the screen");
        writing.join().unwrap();
        reading.join().unwrap();
        let (history, _) = snapshot::scrollback(&lock(&pane.inner).term, LINES).expect("the history");
        let seen: Vec<u64> = String::from_utf8_lossy(&history).lines().filter_map(|line| line.trim().parse().ok()).collect();
        assert_eq!(seen.len(), LINES, "no line is missing from the history");
        assert!(seen.windows(2).all(|pair| pair[1] == pair[0] + 1), "the lines are in the order they were printed");
        assert_eq!(seen.first().copied(), Some(10_000_000_000));
    }

    #[test]
    fn a_kept_pane_that_prints_a_little_is_read_in_full_and_an_open_pane_is_not_paced_at_all() {
        let server = Server::new_test_server();
        // Kept, with less to say than the burst: it is never made to wait.
        let (pane, _inputs) = pane_of(&server, 1, 10_000, 20, 24);
        server.keep_pane(1, 600, Instant::now()).unwrap();
        let (reading, far) = reader(&server, &pane, SLOW);
        let little = SLOW.burst / LINE - 100;
        print_in_a_thread(far, little).join().unwrap();
        reading.join().unwrap();
        assert_eq!(reached(&pane), little, "a program that prints less than the burst is read in full while its pane is kept");

        // Not kept, and twenty times the burst: no pace applies, and it is read as fast as it is written.
        let (pane, _inputs) = pane_of(&server, 2, 10_000, 20, 24);
        let (reading, far) = reader(&server, &pane, SLOW);
        let began = Instant::now();
        print_in_a_thread(far, LINES).join().unwrap();
        reading.join().unwrap();
        assert_eq!(reached(&pane), LINES);
        assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(20)), "48 seconds is what that takes at the pace: {:?}", began.elapsed());
    }
}
