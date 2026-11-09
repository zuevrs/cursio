//! What a login prints before the far end speaks, and what ssh and the far end say when it does not (`night_computer_wire_hostile`, the
//! matrix's part a). Every case runs the REAL `remote::connect_with` against a stand-in for ssh (a script) and the window's own `Session`
//! behind it, so what is seen is what a person's window does, bounded in time: the test gives the far end seconds, not the 25 of a login.

#[cfg(unix)]
use super::hostile_kit::*;
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::remote;

/// What a window may say of a failure: the words of the cause, in a person's words, never a number of the system.
#[cfg(unix)]
fn plain(said: &str) {
    assert!(!said.contains("os error"), "a number of the system in a person's words: {said}");
    assert!(!said.trim().is_empty(), "no words at all");
}

#[cfg(unix)]
#[test]
fn what_a_login_prints_before_the_far_end_is_ready_is_skipped_and_the_window_is_not_slowed() {
    let cases: &[(&str, &str)] = &[
        ("one-line", "echo 'Welcome to devbox'"),
        // Mended to the new fact (r123, fix129 c7): the talk before the ready line is skipped up to 64 lines and 64 KiB, so each case that is
        // to be SKIPPED is under both (it was 200 lines, a line of 200 KiB and 1,000 blank lines under the old bound of 256 KiB). What is over
        // them is refused at once and in words: `a_login_that_talks_more_than_is_skipped_is_refused_at_once_and_in_words` below, and
        // `computers_tests::login` for the bound itself.
        (
            "motd-60",
            "i=0; while [ $i -lt 60 ]; do echo \"line $i of the message of the day, which is long enough to be a line\"; i=$((i+1)); done",
        ),
        ("nul-bytes", "printf '\\000\\000\\000\\000\\n'"),
        ("frame-start", "printf '\\003\\377\\377\\377\\377\\n\\002\\000\\000\\000\\000\\n'"),
        ("last-login", "echo 'Last login: Tue Oct 27 10:00:00 2026 from 10.0.0.1'"),
        ("warning-on-stderr", "echo 'Warning: Permanently added devbox to the list of known hosts.' >&2"),
        ("carriage-returns", "printf 'Welcome\\r\\nline two\\r\\n\\r\\n'"),
        ("not-text", "printf '\\377\\376 banner \\300\\n'"),
        ("a-long-line", "head -c 40960 /dev/zero | tr '\\000' 'x'; echo"),
        ("a-flood-on-stderr", "head -c 3000000 /dev/zero | tr '\\000' 'e' >&2"),
        ("blank-lines", "i=0; while [ $i -lt 60 ]; do echo; i=$((i+1)); done"),
        ("a-lookalike", "echo 'cursio-stdio-readyish'; echo '  cursio-stdio-ready 2'"),
    ];
    for (name, before) in cases {
        let far = StandIn::after(name, before);
        let session = far.session(Duration::from_secs(20), Pace::FAR).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(session.condition(), Condition::Up, "{name}");
        assert_eq!(session.server_id(), 7, "{name}: the welcome that came after the talk is the server's");
        let longest = longest_call_least(&session);
        assert!(longest < Duration::from_millis(50), "{name}: a call of the window's own thread took {longest:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_login_that_talks_more_than_is_skipped_is_refused_at_once_and_in_words() {
    // The cases that the test above skips, made longer than the bound of 64 lines and of 64 KiB (r123, fix129 c7): the connection is not
    // made, it is not waited for, and the words say that the login talks. No call of the window's own thread is held up by it.
    for (name, before) in [
        ("motd-200", "i=0; while [ $i -lt 200 ]; do echo \"line $i of the message of the day, which is long enough to be a line\"; i=$((i+1)); done"),
        ("a-long-line", "head -c 204800 /dev/zero | tr '\\000' 'x'; echo"),
        ("blank-lines", "i=0; while [ $i -lt 1000 ]; do echo; i=$((i+1)); done"),
    ] {
        let far = StandIn::after(name, before);
        let began = Instant::now();
        let failed = far.session(Duration::from_secs(20), Pace::FAR).err().unwrap_or_else(|| panic!("{name}: a login that talks that much is not a connection"));
        assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(20)), "{name}: the window waited {:?} for a login that was cut at once", began.elapsed());
        let said = failed.to_string();
        plain(&said);
        assert!(said.contains(remote::TALKING_LOGIN), "{name}: {said}");
    }
}

#[cfg(unix)]
#[test]
fn a_ready_line_that_is_glued_to_a_banner_that_did_not_end_its_line_is_still_found() {
    // A login that prints a prompt with no newline (`echo -n`, a `printf` with no `\n`) leaves the far end's ready line on the same line.
    for (name, before) in [
        ("prompt", "printf 'loading...'"),
        ("password", "printf 'Password: '"),
        ("nuls", "printf '\\000\\000\\000'"),
        ("carriage-return", "printf 'Welcome\\r'"),
        ("a-lone-carriage-return", "printf '\\r'"),
        ("escape-sequence", "printf '\\033]0;devbox\\007\\033[0m'"),
    ] {
        let far = StandIn::after(name, before);
        let session = far.session(Duration::from_secs(4), Pace::FAR);
        assert!(session.is_ok(), "{name}: {}", session.err().map(|error| error.to_string()).unwrap_or_default());
    }
}

#[cfg(unix)]
#[test]
fn a_banner_that_never_ends_is_cut_at_a_size_and_says_so() {
    // 10 MB with no newline in it, and then ready: more than the window reads, and more than it keeps.
    let far = StandIn::after("no-newline-10m", "head -c 10485760 /dev/zero | tr '\\000' 'x'");
    let began = Instant::now();
    let failed = far.session(Duration::from_secs(20), Pace::FAR).err().expect("a banner that is never over is not a connection");
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(20)), "the window waited {:?} for a banner that was cut at once", began.elapsed());
    let said = failed.to_string();
    plain(&said);
    assert!(!said.contains("closed the connection"), "the window cut it, the far end did not close it: {said}");
    // Mended to the new fact (r123, fix129 c7): it was `before Cursio was ready`; it is the login that talks now.
    assert!(said.contains(remote::TALKING_LOGIN), "the words do not say what happened: {said}");
    assert!(said.len() < 2000, "a message of {} bytes", said.len());

    // Lines for ever: the same cut, and no ghost of the far end left running.
    let far = StandIn::new(
        "lines-for-ever",
        7,
        vec![info(7)],
        "while :; do echo 'a line of a banner that does not end, line after line after line'; done",
    );
    let began = Instant::now();
    let failed = far.session(Duration::from_secs(20), Pace::FAR).err().expect("a banner that is never over is not a connection");
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(20)), "{:?}", began.elapsed());
    let said = failed.to_string();
    plain(&said);
    assert!(said.contains(remote::TALKING_LOGIN), "{said}");
    let pid = far.pid().expect("the stand-in began");
    assert!(within(Duration::from_secs(5), || !alive(pid)), "the far end that talked for ever is still running");
}

#[cfg(unix)]
#[test]
fn a_far_end_that_says_nothing_is_waited_for_as_long_as_it_was_given_and_no_longer() {
    let far = StandIn::new("silent", 7, vec![info(7)], "exec sleep 30");
    let began = Instant::now();
    let failed = far.session(Duration::from_secs(2), Pace::FAR).err().expect("nothing was said");
    let waited = began.elapsed();
    assert!(
        waited >= Duration::from_secs(2) && waited < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30)),
        "{waited:?}"
    );
    let said = failed.to_string();
    plain(&said);
    assert!(said.contains("did not answer within 2 seconds"), "{said}");
    let pid = far.pid().expect("the stand-in began");
    assert!(within(Duration::from_secs(5), || !alive(pid)), "the far end that said nothing is still running");
}

/// What ssh says on its error output as it gives up, and what a person's window does with it.
#[cfg(unix)]
pub(super) const REFUSALS: &[(&str, &str, Option<remote::Needs>)] = &[
    ("denied", "me@devbox.example.com: Permission denied (publickey,password).", Some(remote::Needs::Login)),
    ("host-key", "Host key verification failed.", Some(remote::Needs::HostKey { changed: false })),
    (
        "host-key-changed",
        "@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@\nOffending ECDSA key in /Users/me/.ssh/known_hosts:12\nHost key verification failed.",
        Some(remote::Needs::HostKey { changed: true }),
    ),
    ("refused", "ssh: connect to host devbox.example.com port 22: Connection refused", None),
    ("resolve", "ssh: Could not resolve hostname devbox.example.com: nodename nor servname provided, or not known", None),
    ("not-found", "sh: cursio: command not found", Some(remote::Needs::Cursio)),
    ("zsh-not-found", "zsh:1: command not found: cursio", Some(remote::Needs::Cursio)),
    ("timed-out", "ssh: connect to host devbox.example.com port 22: Operation timed out", None),
    ("passphrase", "Enter passphrase for key '/Users/me/.ssh/id_ed25519': ", None),
    ("password", "me@devbox.example.com's password: ", None),
    ("reset", "Connection reset by 10.0.0.1 port 22", None),
    ("kex", "kex_exchange_identification: Connection closed by remote host", None),
    ("broken-pipe", "client_loop: send disconnect: Broken pipe", None),
];

#[cfg(unix)]
#[test]
fn what_ssh_says_as_it_gives_up_reaches_the_person_in_plain_words_and_is_classified() {
    for (name, said, needs) in REFUSALS {
        let far = StandIn::new(name, 7, vec![info(7)], "cat \"$D/said.txt\" >&2; exit 255");
        far.put("said.txt", format!("{said}\n"));
        let failed = far.session(Duration::from_secs(10), Pace::FAR).err().unwrap_or_else(|| panic!("{name}: a refusal connected"));
        let text = failed.to_string();
        plain(&text);
        assert_eq!(remote::needs_of(&text), *needs, "{name}: {text}");
        assert!(text.lines().count() <= 12, "{name}: {} lines", text.lines().count());
    }
}

#[cfg(unix)]
#[test]
fn what_a_login_prompts_for_is_answered_by_nobody_and_does_not_hold_the_window() {
    // ssh is asked for no prompt (`BatchMode`); a login that prompts anyway (a far end's profile) is a banner, and ends with the line.
    let far = StandIn::new("prompts", 7, vec![info(7)], "printf 'Password:'; exec sleep 30");
    let began = Instant::now();
    let failed = far.session(Duration::from_secs(2), Pace::FAR).err().expect("a prompt is not a connection");
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30)), "{:?}", began.elapsed());
    plain(&failed.to_string());
    let pid = far.pid().expect("the stand-in began");
    assert!(within(Duration::from_secs(5), || !alive(pid)), "the far end that prompts is still running");
}
