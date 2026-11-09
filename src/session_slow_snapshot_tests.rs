//! A computer across a slow line, and the first picture that its window is shown of a pane (b469; Tern 0.9.8: "large sessions load over slow
//! links instead of timing out after 10 seconds"). A pane that a window looks at is sent as ONE frame: the screen and the whole history under
//! it (`Server::attach`, `snapshot::snapshot`), and the window counts the line as heard only when a frame is whole (`listen_until_broken`). The
//! heartbeat asks a computer that has been quiet for `quiet`, and cuts the line when it has no answer within `answer` (`watch`): on a slow line
//! the frame is long in coming, the question waits behind it, and a line that was bringing the picture all the time was cut like a silent one,
//! looked for again, and sent the picture again from its first byte, for ever. The pace of a far computer is 15 s and 10 s (`Pace::FAR`); here
//! it is 0.3 s and 0.3 s (three times that on a runner, `pace`), and the line brings 4,000 bytes in a second (`Filter::Slow`), so that a picture of
//! ten thousand bytes is 2.5 s in coming: the same thing as a history of 100,000 rows over a line that brings a few hundred thousand a second, a
//! hundred times faster.
//! Nothing here starts a real agent or a pseudo-terminal: the pane is the server's test pane, which has no program.

use super::hostile_kit::*;
use super::*;

/// The pace of these tests on a quiet Mac: a line that is silent for 0.3 s is asked, and cut when it has not answered in 0.3 s more.
const QUIET: Duration = Duration::from_millis(300);

/// What the line takes to bring the picture of `far_with_a_picture`: about ten thousand bytes at 4,000 a second.
const PICTURE_TIME: Duration = Duration::from_millis(2_500);

/// The pace of the tests that wait for the whole picture: `QUIET` times the slack of the machine that runs them (`testkit::slack`: 1 on a gate, 3 in CI), but
/// under half of `PICTURE_TIME`, so that the quiet and the answer together stay shorter than the picture is in coming and the fault that these tests pin still
/// shows (a question that waits behind a frame that is longer in coming than they are). What it measures is the heartbeat against the picture and not against the
/// pauses of a machine: a thread that the system has put in the background wakes 150 ms after the 10 ms it asked, and a heartbeat of 0.3 s is then about the width
/// of its own pauses (b983: with the line cut in four or five tries in ten seconds, as before b469, and no fault in the code).
fn pace() -> Duration {
    crate::testkit::slack_below(QUIET, PICTURE_TIME / 2)
}

/// The line that the pane's last row says, which is the last thing that a picture of it has.
const LAST: &str = "THE LAST LINE";

/// A real server of this build behind `filter`, with a pane (7) that has a history and a screen: about ten thousand bytes of picture.
fn far_with_a_picture(filter: Filter) -> (RealFar, std::sync::mpsc::Receiver<Vec<u8>>) {
    let far = RealFar::new(filter);
    let inputs = far.server().add_test_pane(7, None, "zsh", None);
    let mut text: String = (0..130).map(|n| format!("line {n:03} {}\r\n", "abcdefghij".repeat(7))).collect();
    text.push_str(LAST);
    text.push_str("\r\n");
    far.server().feed_test_pane(7, &text);
    (far, inputs)
}

/// What a window that has a pane open does when its Computer is looked at again: it says no size and asks for the picture.
fn look(session: &Session) {
    session.request(&Request::Attach { pane: 7, cols: 0, rows: 0, cell_w: 0, cell_h: 0 });
}

#[test]
fn a_line_that_brings_a_kilobyte_a_second_is_alive_and_a_drip_is_not() {
    let tick = Duration::from_millis(150);
    assert!(brings_enough(600, tick), "4,000 bytes a second is a slow line");
    assert!(brings_enough(154, tick), "a hair over the floor of 1,024 bytes a second");
    assert!(!brings_enough(150, tick), "a hair under it");
    assert!(!brings_enough(1, Duration::from_millis(100)), "a byte in a tenth of a second is a drip");
    assert!(!brings_enough(0, tick), "nothing is nothing");
    assert!(!brings_enough(0, Duration::ZERO));
}

#[test]
fn a_slow_line_whose_thread_wakes_late_brings_the_bytes_of_the_time_that_passed_and_keeps_its_speed() {
    // A wake on time brings the hundredth of a second that it asked for, and one that is 150 ms late brings the 160 ms that it slept: the speed is the clock's.
    assert_eq!(slow_piece(4_000, Duration::from_millis(10)), 40);
    assert_eq!(slow_piece(4_000, Duration::from_millis(160)), 640);
    // Over ten wakes that were late by whatever the machine made of them the line has brought what its speed says for the time they took.
    let waits = [10_u64, 160, 35, 200, 10, 10, 90, 250, 5, 220];
    let brought: usize = waits.iter().map(|ms| slow_piece(4_000, Duration::from_millis(*ms))).sum();
    assert_eq!(brought, 4_000 * waits.iter().sum::<u64>() as usize / 1_000, "the bytes of the wakes are the speed times the time they took");
    // A line that has waited for nothing still goes on.
    assert_eq!(slow_piece(4_000, Duration::ZERO), 1);
}

/// One try at the slow picture: what it found wrong, in words, or nothing.
fn slow_picture_once() -> Result<(), String> {
    let (far, _inputs) = far_with_a_picture(Filter::Slow(4_000));
    let session = far.session(pace(), pace()).expect("a real server of this build");
    let mut news = session.news();
    let (sink, _told) = pane_of(&session, 7);
    let began = Instant::now();
    look(&session);
    let came = within(Duration::from_secs(10), || screen_of(&sink).contains(LAST));
    let connects = far.connects.load(Ordering::SeqCst);
    if !came {
        return Err(format!("the picture of the pane never came through a line of 4,000 bytes a second: {connects} connections in {:?}", began.elapsed()));
    }
    // 2.5 s of the line itself: what is waited for is the picture and not a number of cuts and tries of it (a slow machine is given three times).
    if began.elapsed() >= Duration::from_secs(8) {
        return Err(format!("ten thousand bytes took {:?} at 4,000 a second", began.elapsed()));
    }
    if connects != 1 {
        return Err(format!("a line that was bringing the picture was cut and looked for again ({connects} connections)"));
    }
    if session.condition() != Condition::Up {
        return Err(format!("the line is {:?} and not up", session.condition()));
    }
    if !links(&mut news).is_empty() {
        return Err("the window was told that the line was lost, while it was bringing the picture".into());
    }
    if session.is_quiet() {
        return Err("the window says that the computer does not answer, while it was bringing the picture".into());
    }
    Ok(())
}

#[test]
fn a_snapshot_that_is_slow_to_come_is_waited_for_and_the_line_is_not_cut() {
    // What this pins is certain, not a matter of luck: before b469 a line that was bringing the picture was cut EVERY time and the picture was sent
    // again from its first byte, for ever (5 connections in 10 s). What a loaded machine adds is a pause of the thread that counts the bytes, or of
    // the server's, that is longer than the heartbeat's 0.3 s: run 41088504840 of CI on our own runner (nice 10, beside six other jobs) failed this one
    // test of 13,177 once, with that very message. So a try that is cut is made again, up to three times, each with a server of its own, and the test
    // fails only when every try is cut, as the fault would cut it. What the tries were not enough for, on a runner whose timers wake late (a Mac's background
    // thread: 150 ms after the 10 ms it asked), is a heartbeat of 0.3 s as wide as its own pauses over a line that brought a sixteenth of its speed: both are the
    // machine's and not the code's, so the pace is the slack's (`pace`) and the line holds its speed on the clock (`slow_piece`), b983.
    let mut found = Vec::new();
    for _ in 0..3 {
        match slow_picture_once() {
            Ok(()) => return,
            Err(why) => found.push(why),
        }
    }
    panic!("the picture was cut in each of three tries: {}", found.join(" | "));
}

#[test]
fn a_line_that_stops_in_the_middle_of_a_snapshot_is_cut_at_the_pace_all_the_same() {
    // What counts for a line that is slow is that it goes on: when what it brings stops, it is a line that is silent, and is cut when the
    // time to answer is up.
    let (far, _inputs) = far_with_a_picture(Filter::Slow(4_000));
    let session = far.session(QUIET, QUIET).expect("a real server of this build");
    let (_sink, _told) = pane_of(&session, 7);
    look(&session);
    std::thread::sleep(Duration::from_millis(400));
    far.silent(true);
    let stopped = Instant::now();
    assert!(
        within(Duration::from_secs(5), || matches!(session.condition(), Condition::Mending { .. })),
        "a line that brought some of a picture and then nothing was never cut"
    );
    assert!(stopped.elapsed() < Duration::from_secs(3), "it was cut {:?} after it stopped", stopped.elapsed());
    far.silent(false);
}

#[cfg(unix)]
#[test]
fn a_first_connection_that_is_refused_once_leaves_nothing_behind_and_the_next_try_comes_up() {
    // What Try again of a Computer that failed makes (`Shell::retry`, which starts `Session::remote` again from nothing): the same connection
    // once more, to a far end that refuses the first time and is well the second. Nothing tries again by itself: the first failure is said to
    // the person, in words, with the button (`shell.rs`, `machine-retry`), and what is pinned is that the second try is not made worse by the
    // first.
    let body = format!(
        "{TRY}\nif [ \"$n\" = 1 ]; then echo 'ssh: connect to host devbox.example.com port 22: Connection refused' >&2; exit 255; fi\n{READY_THEN_WELCOME}"
    );
    let far = StandIn::new("refused-once", 7, vec![info(7)], &body);
    let refused = far.session(Duration::from_secs(5), Pace::FAR).err().expect("the first try is refused");
    assert!(refused.to_string().contains("refused"), "{refused}");
    let ghost = far.pid().expect("the first try began");
    assert!(within(Duration::from_secs(3), || !alive(ghost)), "the refused try left a program of ssh behind");
    let session = far.session(Duration::from_secs(5), Pace::FAR).expect("the second try comes up");
    assert_eq!(session.condition(), Condition::Up);
    assert_eq!(far.tries(), 2);
}

#[test]
fn the_first_screen_of_a_far_pane_is_told_by_its_sink_and_how_long_the_wait_for_it_is_is_measured() {
    // `Terminal::loading_from` says `Loading from NAME` after `LOADING_AFTER` of a pane that is blank, and takes the line away with the first screen (`t5`
    // of `build97_p3_threads_browser_computers`). What it needs is this: the sink knows the moment the picture is whole, and not before. The wait is
    // measured as the person has it, from the window's ask to the picture: over this line (4,000 bytes a second, ten thousand bytes of picture) 3.3 s
    // on a Mac mini (2026-10-31, the printed `t5 measured`), eight times what a pane waits before it says so, and over a fast line a few milliseconds,
    // which the pane never says anything for. The pace is the slack's (`pace`) and the line's speed is its own on the clock (`slow_piece`): what is measured is the
    // wait for the picture, and a loaded machine that wakes its threads late is neither a cut line nor a slow one (b983).
    let (far, _inputs) = far_with_a_picture(Filter::Slow(4_000));
    let session = far.session(pace(), pace()).expect("a real server of this build");
    let (sink, _told) = pane_of(&session, 7);
    assert!(!sink.has_first_screen(), "a pane that has asked for nothing has no screen");
    let began = Instant::now();
    look(&session);
    assert!(!sink.has_first_screen(), "the picture is seconds of the line away, and a pane that has just asked has none");
    let came = within(Duration::from_secs(10), || sink.has_first_screen());
    let waited = began.elapsed();
    eprintln!("t5 measured: the first screen of a pane over a line of 4,000 bytes a second came {waited:?} after the window asked for it");
    assert!(came, "the picture never came through a line of 4,000 bytes a second");
    assert!(screen_of(&sink).contains(LAST), "the sink says the screen is there when the picture is whole");
    assert!(waited > crate::terminal::LOADING_AFTER, "the wait ({waited:?}) is longer than what a pane waits before it says it is loading");
}
