//! A login that talks (`fix129`, c7). A far login shell that prints text before Cursio does (an `echo` in `~/.zshenv`, a message of the
//! day, `Last login`) is an ordinary thing. Cursio skips what comes before its own first line, up to a bound, and a connection that never
//! gets to that line is told as what it is: a login that talks, and not a computer that said nothing.
//!
//! The far end is a stand-in ssh that prints what a login prints and then, or never, the line that a far Cursio prints when it is ready
//! (`stdio::ready_line`), and goes on as `cat` so that the test can talk through the connection.

#[cfg(unix)]
use super::{Stand, computer};
use crate::remote::TALKING_LOGIN;
#[cfg(unix)]
use crate::remote::connect_with;
#[cfg(unix)]
use std::io::{Read, Write};
#[cfg(unix)]
use crate::os_socket::Stream as UnixStream;
#[cfg(unix)]
use std::time::Duration;
#[cfg(unix)]
use std::time::Instant;

/// A wait that only a bound can end first: far more than any of them takes, so that a test of the bound cannot be ended by the clock.
#[cfg(unix)]
const LONG: Duration = Duration::from_secs(30);

/// What a test of a bound allows it to take to end: the bound ends it at once, and this is room for a machine that is very busy.
#[cfg(unix)]
const ENDED_BY_THE_BOUND: Duration = Duration::from_secs(20);

/// A script that prints `lines` lines of `width` bytes each (the newline is one more), then says it is ready and goes on as `cat`.
#[cfg(unix)]
fn talks_then_greets(lines: usize, width: usize) -> String {
    format!(
        "i=0; while [ $i -lt {lines} ]; do printf '%{width}s\\n' x; i=$((i+1)); done; printf 'cursio-stdio-ready 1\\n'; exec cat"
    )
}

/// A script that prints `lines` lines of talk and then neither says anything nor ends, for as long as the test allows.
#[cfg(unix)]
fn talks_then_waits(lines: usize) -> String {
    format!("i=0; while [ $i -lt {lines} ]; do printf 'Last login: Tue Oct 28 22:14:03 on ttys001\\n'; i=$((i+1)); done; exec sleep 20")
}

/// The connection that `script` as ssh gives (`wait` is how long it is waited for).
#[cfg(unix)]
fn connect(name: &str, script: &str, wait: Duration) -> std::io::Result<UnixStream> {
    let stand = Stand::new(name);
    let ssh = stand.ssh_looked_at("ssh", script);
    connect_with(&ssh, &computer(None), wait)
}

/// Whether what is said through the connection comes back as it was said: the far end is `cat` after its greeting.
#[cfg(unix)]
fn talks_through(mut socket: UnixStream) {
    socket.set_read_timeout(Some(LONG)).unwrap();
    socket.write_all(b"ping").unwrap();
    let mut back = [0_u8; 4];
    socket.read_exact(&mut back).unwrap();
    assert_eq!(&back, b"ping");
}

#[cfg(unix)]
#[test]
fn three_lines_of_talk_before_the_greeting_and_the_connection_opens() {
    let socket = connect(
        "login-three",
        "echo 'Welcome to devbox'; echo 'Last login: Tue Oct 28 22:14:03 on ttys001'; echo; printf 'cursio-stdio-ready 1\\n'; exec cat",
        LONG,
    )
    .expect("a login that says three lines first is one that opens");
    talks_through(socket);
}

#[cfg(unix)]
#[test]
fn sixty_four_lines_of_talk_are_skipped() {
    let socket = connect("login-64", &talks_then_greets(64, 1), LONG).expect("64 lines are the most that are skipped");
    talks_through(socket);
}

#[cfg(unix)]
#[test]
fn the_sixty_fifth_line_of_talk_ends_it_at_once_and_says_why() {
    let started = Instant::now();
    // Thirty seconds are allowed: that it ends sooner is the bound's doing, and not the clock's. The test ends when the bound does, in a
    // moment; twenty is what a machine under a load of 25 may take to start the stand-in, and a bound that did not work takes all thirty.
    let error = connect("login-65", &talks_then_greets(65, 1), LONG).unwrap_err();
    assert_eq!(error.to_string(), TALKING_LOGIN);
    assert!(started.elapsed() < crate::testkit::slack_below(ENDED_BY_THE_BOUND, LONG), "it was waited for {:?}", started.elapsed());
}

#[cfg(unix)]
#[test]
fn thirty_long_lines_of_talk_are_below_the_bound_of_bytes() {
    // 30 lines of 1,701 bytes are 51,030 bytes: under 64 KiB, and under the 64 lines.
    let socket = connect("login-bytes-under", &talks_then_greets(30, 1700), LONG).expect("51 KB of talk is skipped");
    talks_through(socket);
}

#[cfg(unix)]
#[test]
fn forty_long_lines_of_talk_are_over_the_bound_of_bytes_and_end_it_at_once() {
    // 40 lines of 1,701 bytes are 68,040 bytes: over 64 KiB, and under the 64 lines, so it is the bytes that end it.
    let started = Instant::now();
    let error = connect("login-bytes-over", &talks_then_greets(40, 1700), LONG).unwrap_err();
    assert_eq!(error.to_string(), TALKING_LOGIN);
    assert!(started.elapsed() < crate::testkit::slack_below(ENDED_BY_THE_BOUND, LONG), "it was waited for {:?}", started.elapsed());
}

#[cfg(unix)]
#[test]
fn one_line_that_does_not_end_is_given_up_on_at_once_and_said_to_be_talk() {
    let started = Instant::now();
    let error = connect("login-one-line", "printf '%70000s' x; exec sleep 40", LONG).unwrap_err();
    assert_eq!(error.to_string(), TALKING_LOGIN);
    assert!(started.elapsed() < crate::testkit::slack_below(ENDED_BY_THE_BOUND, LONG), "it was waited for {:?}", started.elapsed());
}

#[cfg(unix)]
#[test]
fn talk_that_never_ends_in_a_greeting_is_said_as_a_login_that_talks_once_when_the_time_is_out() {
    // The clock ends this one, so it must be long enough for the stand-in to have started and printed: the first run of a script that was
    // written a moment ago takes a second or more on a busy machine (at 1 s this was told as silence, under a load of 25).
    let (started, wait) = (Instant::now(), Duration::from_secs(6));
    let error = connect("login-waits", &talks_then_waits(3), wait).unwrap_err().to_string();
    assert_eq!(error, TALKING_LOGIN, "it is not told as silence");
    assert_eq!(error.matches("prints text when a login begins").count(), 1, "{error}");
    assert!(started.elapsed() >= wait, "it was given up on before the time: {:?}", started.elapsed());
    assert!(started.elapsed() < ENDED_BY_THE_BOUND, "it was waited for {:?}", started.elapsed());
}

#[cfg(unix)]
#[test]
fn a_computer_that_says_nothing_is_not_called_a_login_that_talks() {
    // Silent and waited for: it did not answer. Silent and gone: it closed the connection. Neither is talk.
    let error = connect("login-silent-waits", "exec sleep 20", Duration::from_secs(1)).unwrap_err().to_string();
    assert!(error.contains("did not answer within 1 seconds"), "{error}");
    let error = connect("login-silent-gone", "exit 0", LONG).unwrap_err().to_string();
    assert!(error.contains("closed the connection without saying why"), "{error}");
    assert!(!error.contains("prints text"), "{error}");
}

#[cfg(unix)]
#[test]
fn what_ssh_says_on_its_error_output_is_said_before_the_talk_is() {
    let error = connect(
        "login-denied",
        "echo 'Welcome to devbox'; echo 'Last login: yesterday'; echo 'me@devbox.example.com: Permission denied (publickey).' >&2; exit 255",
        LONG,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("Permission denied (publickey)"), "{error}");
    assert!(!error.contains("prints text"), "the failure's own words come first: {error}");
}

#[cfg(unix)]
#[test]
fn ssh_telling_that_it_added_a_key_is_not_the_words_of_a_failure() {
    // The note is on the error output on every first connection, and says nothing of why a connection ended.
    let error = connect(
        "login-note",
        "echo \"Warning: Permanently added 'devbox.example.com' (ED25519) to the list of known hosts.\" >&2; echo 'hello'; exec sleep 20",
        // The clock ends this one, so it is long enough for the stand-in to have started and said `hello` (see the test of the login that waits).
        Duration::from_secs(6),
    )
    .unwrap_err()
    .to_string();
    assert_eq!(error, TALKING_LOGIN);
}

#[cfg(unix)]
#[test]
fn a_command_that_works_panes_says_it_with_the_computers_name_once() {
    let stand = Stand::new("login-panes");
    // Endless talk: it is the bound that ends it, so the 25 seconds that a connection is given are not spent.
    let ssh = stand.ssh_looked_at("ssh", "exec yes 'Last login: Tue Oct 28 22:14:03 on ttys001'");
    let _in_the_place_of_ssh = crate::testkit::remote::program_in_test(&ssh);
    let started = Instant::now();
    let Err(said) = crate::control::connect_to(Some(&computer(None)), false) else { panic!("it was reached") };
    assert_eq!(said, format!("devbox: {TALKING_LOGIN}"));
    assert_eq!(said.matches("prints text when a login begins").count(), 1, "{said}");
    assert!(started.elapsed() < ENDED_BY_THE_BOUND, "it was waited for {:?}", started.elapsed());
}

#[test]
fn the_sentence_is_plain_and_the_window_does_not_take_it_for_a_login_or_a_key() {
    assert!(TALKING_LOGIN.starts_with("that computer prints text when a login begins"), "{TALKING_LOGIN}");
    assert!(TALKING_LOGIN.contains("~/.zshenv") && TALKING_LOGIN.contains("~/.zprofile"), "{TALKING_LOGIN}");
    assert!(!TALKING_LOGIN.ends_with('.'), "{TALKING_LOGIN}");
    // It is told as an error of its own: no chip of the window says that a login, a host key or a Cursio is what it needs.
    assert_eq!(crate::remote::needs_of(TALKING_LOGIN), None, "{TALKING_LOGIN}");
}
