//! The words between the command line and the window, and how the window is asked (`open_door`, build84, c2).

use super::*;
use std::time::Instant;

#[cfg(unix)]
fn path_of(bytes: &[u8]) -> PathBuf {
    PathBuf::from(OsString::from_vec(bytes.to_vec()))
}

#[test]
fn a_plain_path_is_written_as_it_is() {
    for plain in ["/", "/Users/me/work-1/a_b.c", "~/src", "./a/../b", "x"] {
        assert_eq!(encode(Path::new(plain)), plain);
    }
}

#[test]
fn a_name_with_a_space_a_newline_or_a_percent_is_one_word_on_one_line() {
    let word = encode(Path::new("/tmp/My App\nnew%20"));
    assert_eq!(word, "/tmp/My%20App%0Anew%2520");
    assert!(!word.contains(' ') && !word.contains('\n'));
    assert_eq!(decode(&word), Some(PathBuf::from("/tmp/My App\nnew%20")));
}

#[cfg(unix)]
#[test]
fn every_byte_that_a_name_may_hold_comes_back_as_it_went() {
    for byte in 1..=255u8 {
        let path = path_of(&[b'/', b'a', byte, b'b']);
        let word = encode(&path);
        assert!(word.bytes().all(|b| b.is_ascii_graphic()), "byte {byte}: {word:?}");
        assert_eq!(decode(&word), Some(path), "byte {byte}");
    }
}

#[cfg(unix)]
#[test]
fn a_name_that_is_not_utf8_comes_back_as_it_went() {
    let path = path_of(b"/tmp/caf\xe9/\xff\xfe");
    assert_eq!(encode(&path), "/tmp/caf%E9/%FF%FE");
    assert_eq!(decode("/tmp/caf%E9/%FF%FE"), Some(path));
}

#[cfg(unix)]
#[test]
fn the_question_is_one_line_and_what_it_asks_is_read_back() {
    for asked in [
        Asked::Open(PathBuf::from("/Users/me/My App")),
        Asked::Open(path_of(b"/x\xff\n")),
        Asked::Open(PathBuf::from("rel/ative")),
        Asked::Go(0),
        Asked::Go(7),
        Asked::Go(u32::MAX),
    ] {
        let line = question(&asked);
        assert!(!line.contains('\n'), "{line:?}");
        assert_eq!(parse(&line), Some(asked));
    }
}

#[test]
fn what_is_not_a_question_of_this_kind_is_nobodys() {
    // `status` is the rail's, and the rest is cut, wrong or a path that no system call could name.
    for line in [
        "", "status", "status json", "open", "open ", "go", "go x", "go -1", "go 4294967296", "open %zz", "open %2", "open a%00b", "fly",
        "opened /x",
    ] {
        assert_eq!(parse(line), None, "{line:?}");
    }
}

#[test]
fn what_the_window_says_goes_back_as_one_line_and_is_read_again() {
    for said in [Said::Opened, Said::Shown, Said::Went, Said::Forward, Said::NotYet, Said::Refused("/x is not there any more".into())] {
        let line = said.line();
        assert_eq!(line.matches('\n').count(), 1, "{line:?}");
        assert!(line.ends_with('\n'));
        assert_eq!(Said::read(&line), said);
    }
    assert_eq!(Said::Refused("two\nlines  here".into()).line(), "cursio: two lines here\n");
}

#[test]
fn a_window_of_an_older_build_that_does_not_know_the_question_is_a_refusal_in_its_own_words() {
    assert_eq!(Said::read("no answer to \"go 3\"\n"), Said::Refused("no answer to \"go 3\"".into()));
}

// ---- asking the window --------------------------------------------------------------------------------------------------------------

fn socket(name: &str) -> PathBuf {
    // A short folder where the temporary folder is long: a socket's path holds 103 bytes on a Mac (b370, `testkit::scratch::socket_folder`).
    crate::testkit::scratch::socket_folder(&format!("door-{name}"), "w.sock").join("w.sock")
}

/// A listener that takes one question and gives back what `answer` says of it (nothing, when it says none), as the window does on its door.
fn listens(path: &Path, answer: impl Fn(&str) -> Option<String> + Send + 'static) -> std::thread::JoinHandle<()> {
    let listener = crate::os_socket::Listener::bind(path).unwrap();
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(&stream), &mut line).unwrap();
        if let Some(text) = answer(line.trim()) {
            (&stream).write_all(text.as_bytes()).unwrap();
        }
    })
}

#[test]
fn a_window_that_answers_is_heard_and_one_that_is_not_there_is_nobody() {
    let path = socket("answers");
    let server = listens(&path, |question| Some(format!("you asked: {question}\n")));
    assert_eq!(ask_at(&path, "open /x"), Door::Answered("you asked: open /x\n".to_string()));
    server.join().unwrap();
    // The file stays after the listener is gone, and nothing answers at it: nobody, so the app may be started.
    assert_eq!(ask_at(&path, "status"), Door::Nobody);
    // No file at all is the same.
    std::fs::remove_file(&path).unwrap();
    assert_eq!(ask_at(&path, "status"), Door::Nobody);
}

#[test]
fn a_window_that_hangs_up_is_a_door_that_could_not_be_asked_and_not_nobody() {
    let path = socket("hangs-up");
    let server = listens(&path, |_| None);
    let said = ask_at(&path, "open /x");
    server.join().unwrap();
    assert!(matches!(&said, Door::Failed(why) if why.contains("answered nothing")), "{said:?}");
}

#[test]
fn a_path_makes_a_long_question_and_it_goes_whole() {
    let long = PathBuf::from(format!("/tmp/{}", "ab/".repeat(1500)));
    let line = question(&Asked::Open(long));
    assert!(line.len() > 4000, "{}", line.len());
    let path = socket("long");
    let server = listens(&path, |question| Some(format!("{}\n", question.len())));
    assert_eq!(ask_at(&path, &line), Door::Answered(format!("{}\n", line.len())));
    server.join().unwrap();
}

// ---- a second Cursio asks the first to come forward (Windows, b1929) -----------------------------------------------------------------

#[test]
fn a_second_cursio_asks_in_one_word_and_that_word_alone_is_read_as_its_question() {
    assert_eq!(question(&Asked::Show), "show");
    for line in ["show", " show\n", "show \r\n"] {
        assert_eq!(parse(line), Some(Asked::Show), "{line:?}");
    }
    // Words that look like it are nobody's: a word after it, another case, a cut one, and a second line.
    for line in ["shown", "Show", "SHOW", "show it", "show 1", "sho", "show\nopen /x"] {
        assert_eq!(parse(line), None, "{line:?}");
    }
}

#[test]
fn a_window_says_to_a_second_cursio_that_it_came_forward_or_that_it_is_leaving_for_a_new_build() {
    assert_eq!(said_to_a_second(false), Said::Forward);
    assert!(matches!(said_to_a_second(true), Said::Refused(why) if why.contains("leaving")));
    for leaving in [false, true] {
        let said = said_to_a_second(leaving);
        assert_eq!(said.line().matches('\n').count(), 1, "{said:?}");
        assert_eq!(Said::read(&said.line()), said);
    }
}

/// A window on its door as the shell answers `show` (`Shell::show_asked`): what `said_to_a_second` says of the state it is in, and the older kind of answer to any other question.
fn window_that_answers_show(path: &Path, leaving: bool) -> std::thread::JoinHandle<()> {
    listens(path, move |question| match parse(question) {
        Some(Asked::Show) => Some(said_to_a_second(leaving).line()),
        _ => Some("cursio: the window has no answer to that\n".to_string()),
    })
}

#[test]
fn a_second_cursio_has_nothing_to_open_when_the_window_that_runs_came_forward() {
    let path = socket("second-forward");
    let window = window_that_answers_show(&path, false);
    assert!(first_comes_forward_at(&path));
    window.join().unwrap();
}

#[test]
fn the_new_build_of_an_update_is_not_sent_away_by_the_window_that_is_leaving_for_it() {
    let path = socket("second-leaving");
    let window = window_that_answers_show(&path, true);
    assert!(!first_comes_forward_at(&path), "the window that answers is going: the second one opens");
    window.join().unwrap();
}

#[test]
fn a_second_cursio_opens_when_no_window_answers_that_it_came_forward() {
    // No file for the door: the first start of a home.
    let path = socket("second-nobody");
    assert!(!first_comes_forward_at(&path));
    // A file that nothing listens at any more, as a window leaves it that was killed.
    let window = window_that_answers_show(&path, false);
    assert!(first_comes_forward_at(&path));
    window.join().unwrap();
    assert!(!first_comes_forward_at(&path), "the file stays and nothing answers at it");
    // A window of an older build does not know the question, and says what the rail says to one it does not know: that is no word that it came forward.
    let older = socket("second-older-build");
    let window = listens(&older, |question| Some(format!("cursio: the window has no answer to {question:?}\n")));
    assert!(!first_comes_forward_at(&older));
    window.join().unwrap();
    // Nor is a window that hangs up on the question.
    let hung_up = socket("second-hung-up");
    let window = listens(&hung_up, |_| None);
    assert!(!first_comes_forward_at(&hung_up));
    window.join().unwrap();
}


// ---- two starts a moment apart are one window (Windows, b2596) -----------------------------------------------------------------------

/// A made-up data folder for the claim of a start, and the door of the window that it would open.
fn start_place(name: &str) -> (PathBuf, PathBuf) {
    (crate::testkit::scratch::fresh(&format!("start-{name}")), socket(&format!("start-{name}")))
}

/// Whether the thread of a listener took its question within `wait`. A test joins one only when it was asked: nothing else ends it.
fn was_asked(window: &std::thread::JoinHandle<()>, wait: Duration) -> bool {
    let until = Instant::now() + wait;
    while !window.is_finished() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    window.is_finished()
}

#[test]
fn two_starts_a_moment_apart_are_one_window_the_second_waits_for_the_door_of_the_first_and_asks_it_to_come_forward() {
    // b2596: the window of the first start opens its door a second or two after the start begins. A second start that came within that time asked, found no door, and opened a window of its
    // own: two windows and two icons in the notification area.
    let (folder, door) = start_place("two");
    let first = start_at(&folder, &door, Duration::from_secs(5));
    assert!(matches!(first, Start::Window(Some(_))), "the first start of a home is its window, and it holds the claim while it runs");
    let second = std::thread::spawn({
        let (folder, door) = (folder.clone(), door.clone());
        move || start_at(&folder, &door, Duration::from_secs(10))
    });
    // The first is not up yet, and the second does not open a window of its own meanwhile.
    std::thread::sleep(Duration::from_millis(500));
    assert!(!second.is_finished(), "the second start did not wait for the window of the first");
    // The window of the first comes up and answers.
    let window = window_that_answers_show(&door, false);
    assert!(matches!(second.join().unwrap(), Start::Forward), "the window came forward at the asking of the second start, which has nothing to open");
    window.join().unwrap();
    drop(first);
}

#[test]
fn a_start_that_finds_no_door_in_the_time_it_has_opens_a_window_too_as_it_always_did() {
    let (folder, door) = start_place("patience");
    let _first = start_at(&folder, &door, Duration::from_secs(1));
    let began = Instant::now();
    let second = start_at(&folder, &door, Duration::from_millis(400));
    assert!(matches!(second, Start::Window(None)), "no door and no claim: it opens a window, as every start did before the claim");
    assert!(began.elapsed() >= Duration::from_millis(400) && began.elapsed() < crate::testkit::slack_for(Duration::from_secs(5)), "it waited {:?}", began.elapsed());
}

#[test]
fn the_claim_goes_with_the_first_start_and_the_next_start_is_a_window_at_once() {
    let (folder, door) = start_place("ended");
    let first = start_at(&folder, &door, Duration::from_secs(1));
    assert!(matches!(first, Start::Window(Some(_))));
    // A window that ends, or is killed, holds nothing: the system lets a lock go with its process.
    drop(first);
    let began = Instant::now();
    let next = start_at(&folder, &door, Duration::from_secs(10));
    assert!(matches!(next, Start::Window(Some(_))), "the claim of an ended window is for the next start");
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(2), Duration::from_secs(10)), "the next start waited {:?} for a window that is gone", began.elapsed());
}

// Mended to the new fact (b2809): a window that says it is leaving was a row of this test, one that is no reason to wait. It is waited for now, as one on its way up is, and the two tests below say how.
#[test]
fn a_window_that_is_of_an_older_build_or_hangs_up_is_no_reason_to_wait_and_the_start_opens() {
    for (name, answer) in [
        ("older", Some("cursio: the window has no answer to that\n".to_string())),
        ("hangs-up", None),
    ] {
        let (folder, door) = start_place(name);
        let first = start_at(&folder, &door, Duration::from_secs(1));
        assert!(matches!(first, Start::Window(Some(_))), "{name}: the first start has the claim");
        let window = listens(&door, move |_| answer.clone());
        let began = Instant::now();
        let second = start_at(&folder, &door, Duration::from_secs(10));
        assert!(matches!(second, Start::Window(None)), "{name}: a window that does not come forward leaves the start to open one, with no claim: the first still holds it");
        assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(3), Duration::from_secs(10)), "{name}: the start waited {:?} for a window that had answered", began.elapsed());
        assert!(was_asked(&window, Duration::from_secs(3)), "{name}: the window was not asked");
        window.join().unwrap();
        drop(first);
    }
}

// ---- a window that is opened beside one that is leaving (Windows, b2809) -----------------------------------------------------------------

/// A window that answers `show` once, as `window_that_answers_show` does, and has no door after that: the file of a window whose process has ended is as good as none (`os_socket` asks
/// after the process that wrote it, and a start finds nobody), and a test has no process to end. The thread ends when the door is gone.
fn window_that_answers_once_and_has_no_door_after(path: &Path, leaving: bool) -> std::thread::JoinHandle<()> {
    let window = window_that_answers_show(path, leaving);
    let path = path.to_path_buf();
    std::thread::spawn(move || {
        let _ = window.join();
        let _ = std::fs::remove_file(&path);
    })
}

#[test]
fn a_start_that_comes_while_the_window_that_was_leaving_has_ended_and_the_new_window_has_no_door_yet_waits_for_that_door() {
    // b2809: the start of the new build of an update finds the window that runs saying that it is leaving for it. The window that it opens beside that one took no claim, for the leaving
    // window held it, and the leaving window ends a moment later and its claim goes with it. Until the new window has its door (a second or two) a start that comes finds no door and a
    // free claim, and opens a window too: two windows and two icons in the notification area, as before b2596 for two starts a moment apart.
    let (folder, door) = start_place("leaving-then-third");
    let leaving = start_at(&folder, &door, Duration::from_secs(1));
    assert!(matches!(leaving, Start::Window(Some(_))), "the window that runs holds the claim");
    // It answers that it is leaving to the first question and has no door after it; its process ends 300 ms later, and the claim with it.
    let answered = window_that_answers_once_and_has_no_door_after(&door, true);
    let ends = std::thread::spawn(move || {
        assert!(was_asked(&answered, Duration::from_secs(10)), "the leaving window was not asked");
        std::thread::sleep(Duration::from_millis(300));
        drop(leaving);
    });
    // The start of the new build comes while the leaving window is still there.
    let new_build = start_at(&folder, &door, Duration::from_secs(10));
    assert!(matches!(new_build, Start::Window(_)), "the new build opens its window");
    ends.join().unwrap();
    // A third start comes before the new window has its door.
    let third = std::thread::spawn({
        let (folder, door) = (folder.clone(), door.clone());
        move || start_at(&folder, &door, Duration::from_secs(10))
    });
    std::thread::sleep(Duration::from_millis(500));
    assert!(!third.is_finished(), "the third start opened a window of its own while the new one came up: two windows");
    // The new window has its door: the third start asks it to come forward and has nothing to open.
    let window = window_that_answers_show(&door, false);
    assert!(matches!(third.join().unwrap(), Start::Forward), "the new window came forward at the asking of the third start");
    window.join().unwrap();
    drop(new_build);
}

#[test]
fn a_window_that_says_it_is_leaving_and_stays_is_waited_for_while_the_start_has_patience_and_then_the_start_opens_with_no_claim() {
    let (folder, door) = start_place("leaving-stays");
    let first = start_at(&folder, &door, Duration::from_secs(1));
    assert!(matches!(first, Start::Window(Some(_))), "the first start has the claim");
    let answered = window_that_answers_once_and_has_no_door_after(&door, true);
    let began = Instant::now();
    let second = start_at(&folder, &door, Duration::from_millis(600));
    assert!(matches!(second, Start::Window(None)), "a window that is leaving and does not end holds the claim: the start opens, with none, when its patience is spent");
    assert!(began.elapsed() >= Duration::from_millis(600) && began.elapsed() < crate::testkit::slack_for(Duration::from_secs(5)), "the start waited {:?}", began.elapsed());
    assert!(was_asked(&answered, Duration::from_secs(3)), "the window was not asked");
    drop(first);
}

/// What a window that was killed leaves on Windows is a door whose port nothing listens on, which the system refuses only after two seconds (it tries three times). The command that asks
/// is told that nobody is there, so that the app may be started, in a part of that.
#[cfg(windows)]
#[test]
fn a_door_that_a_killed_window_left_is_told_as_nobody_before_the_two_seconds_that_windows_takes_to_refuse_it() {
    let path = socket("dead-port");
    crate::os_socket::loopback::leave_a_key_file_of_a_dead_port(&path).unwrap();
    let began = std::time::Instant::now();
    let door = ask_at(&path, "status");
    let took = began.elapsed();
    assert_eq!(door, Door::Nobody);
    assert!(took < crate::testkit::slack_for(Duration::from_millis(1500)), "a door whose port nothing listens on was waited for {took:?}");
}
