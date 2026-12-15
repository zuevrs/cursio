//! What a window does with a line that turns hostile after the first frame (`night_computer_wire_hostile`, the matrix's parts b and c):
//! bytes that are no frame, frames at every size, a known word at the wrong time, a line that drips or goes silent, and a server of
//! another build. The far end is the test's own (`scripted`: it writes the bytes) or a REAL `Server` of this build behind a filter
//! (`RealFar`). What is pinned is what the window's own thread and the pane see: no panic (a reader that panicked leaves a window
//! that says Up and hears nothing, so every case ends in a connection that works again), no call of the window's thread that waits,
//! a pane told once and not each second, and a wait that has an end.

use super::hostile_kit::*;
use super::*;

fn header(kind: u8, len: u32) -> Vec<u8> {
    let mut bytes = vec![kind];
    bytes.extend(len.to_le_bytes());
    bytes
}

fn with(mut bytes: Vec<u8>, rest: &[u8]) -> Vec<u8> {
    bytes.extend_from_slice(rest);
    bytes
}

/// Keeps a line open until the window lets go of it.
fn hold(mut read: BufReader<UnixStream>) {
    let _ = std::io::copy(&mut read, &mut std::io::sink());
}

/// A far end whose first connection says `first` right after its welcome, once the test lets it (`go`); every later connection is
/// greeted, and left alone.
fn says_after_welcome(first: Vec<u8>) -> (Scripted, Arc<AtomicBool>) {
    let go = Arc::new(AtomicBool::new(false));
    let waits = go.clone();
    let far = scripted(move |number, mut write, read| {
        let _ = write.write_all(&welcome_bytes(7, vec![info(7)]));
        if number == 0 {
            while !waits.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(2));
            }
            let _ = write.write_all(&first);
        }
        hold(read);
    });
    (far, go)
}

#[test]
fn what_a_far_end_says_that_is_no_frame_ends_that_conversation_and_the_window_mends_it() {
    let json = |text: &str| with(header(0, text.len() as u32), text.as_bytes());
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("text", b"Connection to devbox closed.\r\n".to_vec()),
        ("text of a login", b"Last login: Tue Oct 27 10:00:00 2026 from 10.0.0.1\r\n".to_vec()),
        ("a kind that is none", with(header(9, 3), b"abc")),
        ("control of no bytes", header(0, 0)),
        ("control of one byte", with(header(0, 1), b"{")),
        ("control, not json", with(header(0, 5), b"hello")),
        ("control, a word of another build", json("{\"AWordOfANewerBuild\":{\"pane\":3}}")),
        ("control, a number for the word", json("42")),
        ("control, invalid utf-8", with(header(0, 4), &[0xff, 0xfe, 0xfd, 0xfc])),
        ("control, json that stops", json("{\"Panes\":[")),
        ("control, extra bytes after the json", json("\"Ok\" and then some")),
        ("output of no bytes", header(2, 0)),
        ("output of three bytes", with(header(2, 3), b"abc")),
        ("snapshot of no bytes", header(3, 0)),
        ("snapshot of seven bytes", with(header(3, 7), &[0; 7])),
        ("input, which only a window says", with(header(1, 5), &[7, 0, 0, 0, b'x'])),
        ("a frame of 512 MiB and one more byte", header(0, (512 << 20) + 1)),
        ("a frame of 2^32 - 1", header(0, u32::MAX)),
        ("a header cut after its kind", vec![2]),
        ("a header cut in its length", vec![2, 1, 0]),
    ];
    for (name, bad) in cases {
        // A header that is cut in the middle leaves the reader inside a frame of a line that stays open: the heartbeat ends that wait, and
        // at this pace (quiet 1 s, 1 s to answer) it does so within two seconds. A call of the window's own thread that waited for the
        // frame would wait for the quiet of the line, a second, and a quarter of a second is where it is held.
        never_held(HELD, &format!("in the case of {name}"), || {
            let (far, go) = says_after_welcome(bad.clone());
            let session = far.session(Duration::from_secs(1), Duration::from_secs(1));
            let mut news = session.news();
            let (_sink, mut pane) = pane_of(&session, 7);
            go.store(true, Ordering::SeqCst);
            let (mended, longest) =
                watch_calls(&session, crate::testkit::slack_for(Duration::from_secs(8)), || far.connects.load(Ordering::SeqCst) >= 2 && session.condition() == Condition::Up);
            assert!(mended, "{name}: the window did not come back ({} connections, {:?})", far.connects.load(Ordering::SeqCst), session.condition());
            assert_eq!(links(&mut news), vec![Condition::Mending { tries: 1 }, Condition::Up], "{name}");
            assert_eq!(told(&mut pane), vec!["reconnecting", "reconnected"], "{name}: a pane is told once, and again when it is back");
            longest
        });
    }
}

#[test]
fn a_frame_that_promises_512_mib_and_sends_nothing_is_cut_with_the_silent_line_and_never_holds_the_window() {
    // Header of the largest frame there is, and silence: the reader waits inside it, and the heartbeat is what ends the wait.
    let quiet = Duration::from_millis(800);
    // The reader is in the frame: the window's own thread is not held by it for as long as the line is quiet. A call that waited for the
    // frame would wait for all of the 800 ms, so half of them is where a call is held (`never_held`).
    never_held(quiet / 2, "while the reader was inside a frame", || {
        let (far, go) = says_after_welcome(header(2, 512 << 20));
        let session = far.session(quiet, quiet);
        let mut news = session.news();
        let (_sink, mut pane) = pane_of(&session, 7);
        go.store(true, Ordering::SeqCst);
        let (_, longest) = watch_calls(&session, Duration::from_millis(1100), || false);
        assert_eq!(far.connects.load(Ordering::SeqCst), 1, "cut before quiet + answer");
        let (mended, _) = watch_calls(&session, crate::testkit::slack_for(Duration::from_secs(8)), || far.connects.load(Ordering::SeqCst) >= 2 && session.condition() == Condition::Up);
        assert!(mended, "{:?}", session.condition());
        assert_eq!(links(&mut news), vec![Condition::Mending { tries: 1 }, Condition::Up]);
        assert_eq!(told(&mut pane), vec!["reconnecting", "reconnected"]);
        longest
    });
}

#[test]
fn a_known_word_at_the_wrong_time_is_no_end_of_the_conversation_and_changes_nothing_that_the_window_has() {
    // A second welcome, answers to nothing that was asked, and things about panes that this window never made: ignored, in order, and the
    // window still hears what comes after them.
    let mut junk = welcome_bytes(99, vec![info(1), info(2)]);
    for reply in [
        Reply::Ok,
        Reply::Gone { pane: 4242 },
        Reply::Error { pane: Some(4242), message: "no such pane".into() },
        Reply::Text { pane: 4242, text: "text of nothing".into() },
        Reply::Panes(vec![info(5)]),
    ] {
        junk.extend(wire::control(&reply));
    }
    junk.extend(wire::output(4242, b"output of a pane that is not here"));
    junk.extend(wire::snapshot(4242, 80, 24, b"a screen of a pane that is not here"));
    junk.extend(wire::output(7, b"still here"));
    never_held(HELD, "while the words that came at the wrong time were read", || {
        let (far, go) = says_after_welcome(junk.clone());
        let session = far.session(Duration::from_secs(5), Duration::from_secs(5));
        let mut news = session.news();
        let (sink, mut pane) = pane_of(&session, 7);
        go.store(true, Ordering::SeqCst);
        let (heard, longest) = watch_calls(&session, crate::testkit::slack_for(Duration::from_secs(5)), || screen_of(&sink).contains("still here"));
        assert!(heard, "the window stopped hearing after the words that came at the wrong time: {:?}", screen_of(&sink));
        assert_eq!(far.connects.load(Ordering::SeqCst), 1, "a known word at the wrong time is no reason to look for the server again");
        assert_eq!(session.condition(), Condition::Up);
        assert_eq!(session.server_id(), 7, "a second welcome is not another server");
        assert!(links(&mut news).is_empty(), "the link was told of");
        assert!(told(&mut pane).is_empty(), "the pane was told of");
        assert!(!screen_of(&sink).contains("not here"), "{:?}", screen_of(&sink));
        longest
    });
}

#[test]
fn a_snapshot_that_is_no_size_a_pane_can_have_is_taken_as_the_size_it_can() {
    use alacritty_terminal::grid::Dimensions as _;
    // A server of another build, or a broken one, says what a pane is: the window is not made to hold a screen of a billion cells, nor one
    // that has no row. (65535 x 65535 is left out of the list because, without the bound, it asks a hundred gigabytes of the machine.)
    let session = Session::from_panes_for_test(7, vec![info(7)]);
    for (cols, rows) in [(0_u16, 0_u16), (0, 24), (80, 0), (1, 1), (u16::MAX, 1), (1, u16::MAX), (3000, 2000)] {
        let (sink, _pane) = pane_of(&session, 7);
        let (done, held) =
            crate::testkit::alloc::peak_of(|| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| sink.restore(cols, rows, b"text"))));
        assert!(done.is_ok(), "a snapshot of {cols} x {rows} made the window panic");
        assert!(held < 256 << 20, "a screen of {cols} x {rows} held {held} bytes");
        let term = sink.term.lock();
        // Mended from one column to two, as the server keeps a pane: a pane of one column panics the library at a wide letter.
        assert!(term.columns() >= 2 && term.screen_lines() >= 1, "{cols} x {rows} left a screen of {} x {}", term.columns(), term.screen_lines());
        assert!(term.columns() <= 2000 && term.screen_lines() <= 1000, "{cols} x {rows} left a screen of {} x {}", term.columns(), term.screen_lines());
    }
}

#[test]
fn a_wide_letter_after_a_snapshot_of_one_column_is_taken_as_a_pane_has_two_at_the_least() {
    let session = Session::from_panes_for_test(7, vec![info(7)]);
    let (sink, _pane) = pane_of(&session, 7);
    sink.restore(1, 4, b"");
    let fed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| sink.feed("\u{65e5}\u{672c} \u{1f600}\r\n".as_bytes())));
    assert!(fed.is_ok(), "a wide letter made the feed panic after a snapshot of one column");
}

#[test]
fn a_snapshot_of_a_size_that_a_pane_can_have_is_taken_whole() {
    use alacritty_terminal::grid::Dimensions as _;
    let session = Session::from_panes_for_test(7, vec![info(7)]);
    let (sink, _pane) = pane_of(&session, 7);
    sink.restore(200, 50, b"text");
    let term = sink.term.lock();
    assert_eq!((term.columns(), term.screen_lines()), (200, 50));
}

#[test]
fn a_drip_that_never_completes_a_frame_is_cut_at_the_pace_of_the_line() {
    // One byte of an output frame every 100 ms for ever: the line is alive and the frame is never whole, which is no better than a line
    // that is silent. Quiet 0.6 s and 0.6 s to answer: cut at 1.2 s from the last whole frame. A call of the window's own thread that waited
    // for the frame would wait for the quiet of 0.6 s, so half of it is where a call is held (`never_held`).
    let quiet = Duration::from_millis(600);
    never_held(quiet / 2, "while a drip of one byte at a time was read", || {
        let far = scripted(|number, mut write, read| {
            let _ = write.write_all(&welcome_bytes(7, vec![info(7)]));
            if number == 0 {
                let _ = write.write_all(&header(2, 1000));
                for _ in 0..300 {
                    if write.write_all(b"x").is_err() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
            hold(read);
        });
        let session = far.session(quiet, quiet);
        let began = Instant::now();
        let (mended, longest) = watch_calls(&session, crate::testkit::slack_for(Duration::from_secs(10)), || far.connects.load(Ordering::SeqCst) >= 2 && session.condition() == Condition::Up);
        assert!(mended, "a drip held the conversation for {:?}", began.elapsed());
        assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(6), Duration::from_secs(30)), "{:?}", began.elapsed());
        longest
    });
}

#[test]
fn a_real_server_heard_one_byte_at_a_time_or_in_clumps_is_the_same_conversation() {
    for (name, filter) in [("one byte at a time", Filter::OneByte), ("clumps", Filter::Glued)] {
        never_held(HELD, &format!("of a line that said it {name}"), || {
            let far = RealFar::new(filter.clone());
            let session = far.session(Duration::from_secs(5), Duration::from_secs(5)).unwrap_or_else(|error| panic!("{name}: {error}"));
            let mut news = session.news();
            let before = heard_at(&session);
            for _ in 0..20 {
                session.request(&Request::List);
            }
            let (answered, longest) = watch_calls(&session, crate::testkit::slack_for(Duration::from_secs(10)), || heard_at(&session) > before);
            assert!(answered, "{name}: the answers of a real server never came through the line");
            assert_eq!(session.condition(), Condition::Up, "{name}");
            assert_eq!(far.connects.load(Ordering::SeqCst), 1, "{name}: the window cut a line that was slow");
            assert!(links(&mut news).is_empty(), "{name}");
            longest
        });
    }
}

#[test]
fn a_line_that_is_silent_for_less_than_the_pace_stays_and_for_more_is_cut_and_said_once() {
    // The pace of a far computer is 15 s of quiet and 10 s to answer, so a line is cut at 25 s of silence and the chip says that the
    // computer does not answer after 3 s of an unanswered question (18 s). The same rule is looked at here at a fraction of the time: quiet
    // 1 s and 5 s to answer, so the chip comes at 4 s and the cut at 6 s; 4.5 s of silence is the 24 s, and the cut is the 26 s.
    assert!(matches!(Pace::FAR, Pace::Far { quiet, answer } if quiet == Duration::from_secs(15) && answer == Duration::from_secs(10)));
    let far = RealFar::new(Filter::Straight);
    let session = far.session(Duration::from_secs(1), Duration::from_secs(5)).expect("a real server of this build");
    let mut news = session.news();

    far.silent(true);
    std::thread::sleep(Duration::from_millis(4500));
    assert_eq!(far.connects.load(Ordering::SeqCst), 1, "cut before the time was up");
    far.silent(false);
    assert!(within(Duration::from_secs(3), || !session.is_quiet()), "the chip still says that the computer does not answer");
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(far.connects.load(Ordering::SeqCst), 1, "a line that answered in time was cut");
    assert_eq!(session.condition(), Condition::Up);
    let quiet: Vec<bool> = std::iter::from_fn(|| news.try_recv().ok()).filter_map(|item| if let News::Quiet(on) = item { Some(on) } else { None }).collect();
    assert_eq!(quiet, vec![true, false], "the chip is said once to be quiet and once to be well, not every second");

    far.silent(true);
    assert!(within(Duration::from_secs(10), || matches!(session.condition(), Condition::Mending { .. })), "a line silent past the pace was not cut");
    far.silent(false);
    assert!(within(Duration::from_secs(8), || session.condition() == Condition::Up && far.connects.load(Ordering::SeqCst) >= 2), "{:?}", session.condition());
    assert_eq!(far.connects.load(Ordering::SeqCst), 2);
}

#[test]
fn a_greeting_that_comes_a_byte_at_a_time_is_given_up_when_the_time_for_a_greeting_is_up() {
    // The welcome, 130 bytes or so, one every 150 ms: 20 s of it for a greeting that is given 1 s. Each read is within a second.
    let far = scripted(|_, mut write, read| {
        for byte in welcome_bytes(7, vec![info(7)]) {
            if write.write_all(&[byte]).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        hold(read);
    });
    let began = Instant::now();
    let stream = (far.connect)().expect("a far end of a test");
    let failed = greet(stream, Duration::from_secs(1));
    assert!(failed.is_err(), "a greeting that took {:?} was taken", began.elapsed());
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(19)), "the greeting waited {:?} for a time of 1 s", began.elapsed());
}

#[test]
fn what_a_far_end_that_is_no_server_says_to_the_greeting_is_said_in_a_persons_words() {
    // A far end that is ready and then: says nothing, hangs up, says a frame that is not a welcome, says what is no frame.
    let cases: Vec<(&str, Option<Vec<u8>>)> = vec![
        ("nothing", None),
        ("a hang up", Some(Vec::new())),
        ("an output frame", Some(wire::output(1, b"x"))),
        ("a snapshot", Some(wire::snapshot(1, 80, 24, b"x"))),
        ("another reply", Some(wire::control(&Reply::Ok))),
        ("text", Some(b"Connection closed by remote host\r\n".to_vec())),
        ("a frame too large", Some(header(0, u32::MAX))),
        ("not json", Some(with(header(0, 5), b"hello"))),
    ];
    for (name, says) in cases {
        let far = scripted(move |_, mut write, read| match &says {
            None => hold(read),
            Some(bytes) => {
                let _ = write.write_all(bytes);
                // A hang up is the end of the line; the rest are left open, as a far end that is still there leaves them.
                if !bytes.is_empty() {
                    hold(read);
                }
            }
        });
        let began = Instant::now();
        let stream = (far.connect)().expect("a far end of a test");
        let failed = greet(stream, Duration::from_millis(700)).err().unwrap_or_else(|| panic!("{name}: it was taken for a server"));
        assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "{name}: {:?}", began.elapsed());
        let said = crate::remote::explain(&failed.to_string(), "me@devbox.example.com");
        assert!(!said.contains("os error"), "{name}: a number of the system in a person's words: {said}");
        assert!(!said.contains("fill whole buffer"), "{name}: a sentence of the language, not of the person: {said}");
        assert!(!said.contains("Resource temporarily unavailable"), "{name}: {said}");
        assert!(said.len() < 2000, "{name}");
    }
}

#[test]
fn a_server_that_is_older_or_newer_than_this_window_is_a_server_while_it_says_what_it_must() {
    // Older: the welcome of a build that had none of the later words. Newer: a welcome with words that this build does not know.
    let value = |extra: &dyn Fn(&mut serde_json::Value)| {
        let mut welcome = serde_json::to_value(Reply::Welcome {
            version: wire::VERSION,
            server_id: 7,
            pid: 1,
            panes: vec![info(7)],
            chat_tokens: true,
            parent_panes: Vec::new(),
            plugins: true,
            manager: true,
            wake: None,
            park: true,
            reads: wire::reads(),
            build: None,
        })
        .expect("a welcome as json");
        extra(&mut welcome);
        welcome
    };
    let bytes = |value: serde_json::Value| {
        let text = serde_json::to_vec(&value).expect("json");
        with(header(0, text.len() as u32), &text)
    };
    let older = bytes(value(&|welcome| {
        let body = welcome.get_mut("Welcome").and_then(|body| body.as_object_mut()).expect("a body");
        for later in ["chat_tokens", "parent_panes", "plugins", "manager", "wake", "park", "reads"] {
            body.remove(later);
        }
    }));
    let newer = bytes(value(&|welcome| {
        let body = welcome.get_mut("Welcome").and_then(|body| body.as_object_mut()).expect("a body");
        body.insert("a_later_word".into(), serde_json::json!({"nested": [1, 2, 3], "text": "x"}));
        body.insert("another".into(), serde_json::json!(null));
    }));
    for (name, welcome, older) in [("older", older, true), ("newer", newer, false)] {
        let far = scripted(move |_, mut write, read| {
            let _ = write.write_all(&welcome);
            hold(read);
        });
        let session = far.session(Duration::from_secs(5), Duration::from_secs(5));
        assert_eq!(session.server_id(), 7, "{name}");
        assert_eq!(session.condition(), Condition::Up, "{name}");
        // What an older server did not say, it does not do: nothing is asked of it that it would hang up on.
        assert_eq!(session.serves_managers(), !older, "{name}");
        assert_eq!(session.serves_park(), !older, "{name}");
        assert_eq!(session.speaks_plugins(), !older, "{name}");
        assert_eq!(session.serves("float"), !older, "{name}");
    }
}

#[test]
fn a_server_that_speaks_another_version_is_a_build_that_no_waiting_mends_and_is_said_once() {
    // What `Server::serve` says to a window of another version, from the real server: the error, in words, and then the line is closed.
    let far = RealFar::new(Filter::Straight);
    let (window, serving) = UnixStream::pair().expect("a pair");
    let server = far.server().clone();
    std::thread::spawn(move || server.serve(serving));
    let mut write = window.try_clone().expect("a clone");
    write.write_all(&wire::control(&Request::Hello { version: wire::VERSION + 1, outside: true, native: false, tabs: true })).expect("hello");
    let failed = greet_as_if(window).expect_err("a window of another version is not welcome");
    let said = crate::remote::explain(&failed.to_string(), "me@devbox.example.com");
    assert_eq!(crate::remote::needs_of(&said), Some(crate::remote::Needs::Build), "{said}");
    assert!(!said.contains("os error"), "{said}");
}

/// What `greet` makes of an answer that has been given already: the welcome, or the error that a server said instead.
fn greet_as_if(stream: UnixStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream);
    match wire::read_raw(&mut reader)?.into_outgoing()? {
        Outgoing::Reply(Reply::Error { message, .. }) => Err(std::io::Error::other(message)),
        Outgoing::Reply(Reply::Welcome { .. }) => Ok(()),
        _ => Err(std::io::Error::other("unexpected greeting")),
    }
}

#[test]
fn a_clock_that_jumps_is_not_a_line_that_is_silent() {
    // `watch` takes the time to wait from the steady clock, and uses the wall clock only to notice that the computer slept: a jump of the
    // wall clock backwards is no sleep, a short one forwards is none either, and one of an hour while the steady clock moved a second is.
    assert!(!slept(Duration::ZERO, Duration::from_secs(1)), "a wall clock that went back reads as no time at all");
    assert!(!slept(Duration::from_millis(1100), Duration::from_secs(1)));
    assert!(!slept(Duration::from_secs(3), Duration::from_secs(1)));
    assert!(slept(Duration::from_secs(3600), Duration::from_secs(1)));
    assert!(slept(Duration::from_secs(60), Duration::from_millis(50)));
}

/// How many times the window's own thread got the screen of `sink` while `work` parsed into it on a thread of its own: this thread takes
/// the screen over and over, as the window does to draw it, and counts each take that ended while the work was still going on. It is a COUNT
/// and no time on purpose: a screen that is let go of between the pieces of a frame is taken once for each of them, whatever the speed of
/// the machine, and a screen that is held for the whole of the frame is taken once, after it.
fn takes_of_the_screen_during(sink: &Arc<Sink>, work: impl FnOnce(&Sink) + Send + 'static) -> usize {
    let feeder = {
        let sink = sink.clone();
        std::thread::spawn(move || work(&sink))
    };
    let mut taken = 0;
    while !feeder.is_finished() {
        drop(sink.term.lock());
        if !feeder.is_finished() {
            taken += 1;
        }
        std::thread::sleep(Duration::from_micros(200));
    }
    feeder.join().expect("the pane's parser did not panic");
    taken
}

/// What a hostile far end says as ONE frame of 48 MiB: lines with colours, over and over.
fn a_frame_of_48_mib() -> Vec<u8> {
    let line: &[u8] = b"\x1b[31mred\x1b[0m \x1b[1;32mgreen\x1b[0m the quick brown fox jumps over the lazy dog 0123456789 \x1b[44mblue\x1b[0m\r\n";
    line.iter().copied().cycle().take(48 << 20).collect()
}

#[test]
fn a_frame_of_many_megabytes_does_not_hold_the_screen_for_the_whole_of_it() {
    // What a far end says as ONE frame is parsed under the lock of the screen, which the window's own thread takes to draw it: a frame of
    // tens of megabytes (a far end that means harm, or a snapshot of a very long history) is a stop of the window for as long as the
    // parse. It is parsed in pieces of `FEED_PIECE` and the screen is let go of between them, so this thread, which takes the screen over and
    // over while another feeds the pane the frame, gets it once for each piece at the most (768 of them) and held for the whole of the
    // frame it gets it once, after it. A sixteenth of the pieces is where the screen is held: a count, which no machine can make short.
    let session = Session::from_panes_for_test(7, vec![info(7)]);
    let (sink, _pane) = pane_of(&session, 7);
    let frame = a_frame_of_48_mib();
    let pieces = frame.len().div_ceil(FEED_PIECE);
    let taken = takes_of_the_screen_during(&sink, move |sink| sink.feed(&frame));
    assert!(taken >= pieces / 16, "the screen was taken {taken} times while one frame of {pieces} pieces was parsed: it was held for the whole of it");
}

#[test]
fn a_line_that_drops_in_the_middle_of_a_frame_is_mended_like_any_other_cut() {
    // How long the welcome of a real server is, from one connection that is read as far as that.
    let far = RealFar::new(Filter::Straight);
    let welcome = {
        let (window, serving) = UnixStream::pair().expect("a pair");
        let server = far.server().clone();
        std::thread::spawn(move || server.serve(serving));
        let mut write = window.try_clone().expect("a clone");
        write.write_all(&wire::control(&Request::Hello { version: wire::VERSION, outside: true, native: false, tabs: true })).expect("hello");
        let mut reader = BufReader::new(window);
        let mut header = [0_u8; 5];
        std::io::Read::read_exact(&mut reader, &mut header).expect("the header of the welcome");
        5 + u32::from_le_bytes([header[1], header[2], header[3], header[4]]) as usize
    };
    never_held(HELD, "while a line that dropped inside a frame was mended", || {
        let far = RealFar::new(Filter::Straight);
        let session = far.session(Duration::from_secs(5), Duration::from_secs(5)).expect("a real server of this build");
        let mut news = session.news();
        // The second connection is cut nine bytes into the first frame that follows the welcome (the answer to what the mend asks), the third is whole.
        far.once(Filter::CutAfter(welcome + 9));
        session.sever();
        let (mended, longest) =
            watch_calls(&session, crate::testkit::slack_for(Duration::from_secs(10)), || far.connects.load(Ordering::SeqCst) >= 3 && session.condition() == Condition::Up);
        assert!(mended, "the window did not come back from a frame that was cut: {} connections, {:?}", far.connects.load(Ordering::SeqCst), session.condition());
        assert_eq!(far.connects.load(Ordering::SeqCst), 3);
        let seen = links(&mut news);
        assert_eq!(seen.first(), Some(&Condition::Mending { tries: 1 }), "{seen:?}");
        assert_eq!(seen.last(), Some(&Condition::Up), "{seen:?}");
        assert!(seen.len() <= 4, "told more often than the cuts were: {seen:?}");
        longest
    });
}

#[test]
fn a_snapshot_of_many_megabytes_does_not_hold_the_screen_for_the_whole_of_it() {
    // The picture that a server gives a pane that attaches is put in as a frame of output is: a snapshot of tens of megabytes (a very long
    // history, or a far end that means harm) is no stop of the window for as long as its parse, either: `restore` lets go of the screen between
    // the pieces too, and a sixteenth of them is where it is held (a count, as in the test of the frame).
    let session = Session::from_panes_for_test(7, vec![info(7)]);
    let (sink, _pane) = pane_of(&session, 7);
    let snapshot = a_frame_of_48_mib();
    let pieces = snapshot.len().div_ceil(FEED_PIECE);
    let taken = takes_of_the_screen_during(&sink, move |sink| sink.restore(80, 24, &snapshot));
    assert!(taken >= pieces / 16, "the screen was taken {taken} times while one snapshot of {pieces} pieces was parsed: it was held for the whole of it");
}
