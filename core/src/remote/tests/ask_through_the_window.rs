//! A connection that ssh may ask something of (`ssh_ask`): ssh is told that it may ask, its question reaches the window and the answer reaches ssh, the time that the far end
//! is given does not run while a person is asked, and what is not answered ends the attempt in words of its own (`Needs::Unanswered`). ssh is a stand-in script, and the
//! program that it runs for a question is a small script that talks to the hub's socket as Cursio's own program does (the test binary is not Cursio).

use super::*;
#[cfg(unix)]
use crate::ssh_ask::{Hub, Kind, Reply, Through};
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(unix)]
fn devbox() -> MachineConfig {
    MachineConfig { name: "devbox".into(), host: "me@devbox".into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// Says that a question waits, or not, as the test sets it.
struct Waits {
    asking: AtomicBool,
    patience: Duration,
}

impl Waits {
    fn asking(patience: Duration) -> Waits {
        Waits { asking: AtomicBool::new(true), patience }
    }
}

impl Asked for Waits {
    fn ready(&self, _: &mut Command) {}

    fn is_asking(&self) -> bool {
        self.asking.load(Ordering::SeqCst)
    }

    fn patience(&self) -> Duration {
        self.patience
    }
}

#[test]
fn the_time_that_the_far_end_is_given_does_not_run_while_a_person_is_asked() {
    let waits = Waits::asking(Duration::from_secs(60));
    let (told, ready) = mpsc::channel::<u8>();
    let given = Duration::from_millis(300);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            // Three times what it is given: only a clock that stood still while the question waited gets there.
            std::thread::sleep(given * 3);
            let _ = told.send(7);
        });
        assert!(matches!(wait_for_ready(&ready, given, Some(&waits)), Ok(7)));
    });
}

#[test]
fn without_a_question_the_time_runs_as_it_always_did() {
    let waits = Waits::asking(Duration::from_secs(60));
    waits.asking.store(false, Ordering::SeqCst);
    let (_held, ready) = mpsc::channel::<u8>();
    let began = std::time::Instant::now();
    assert!(matches!(wait_for_ready(&ready, Duration::from_millis(150), Some(&waits)), Err(Missed::TimedOut)));
    assert!(matches!(wait_for_ready(&ready, Duration::from_millis(150), None), Err(Missed::TimedOut)));
    assert!(began.elapsed() >= Duration::from_millis(300));
}

#[test]
fn a_question_that_nobody_answers_ends_the_wait_when_the_answers_have_had_their_time() {
    let waits = Waits::asking(Duration::from_millis(200));
    let (_held, ready) = mpsc::channel::<u8>();
    assert!(matches!(wait_for_ready(&ready, Duration::from_secs(60), Some(&waits)), Err(Missed::Unanswered)));
}

#[test]
fn a_connection_that_ends_is_told_apart_from_a_wait_that_ran_out() {
    let waits = Waits::asking(Duration::from_secs(60));
    let (told, ready) = mpsc::channel::<u8>();
    drop(told);
    assert!(matches!(wait_for_ready(&ready, Duration::from_secs(60), Some(&waits)), Err(Missed::Ended)));
    assert!(matches!(wait_for_ready(&ready, Duration::from_secs(60), None), Err(Missed::Ended)));
}

// Mended: what nobody answered was read as a login that is refused (`Needs a login`, and the line that logs in by hand); it is a question that was not answered now, which asking again
// mends and a line typed by hand does not.
#[test]
fn what_nobody_answered_is_a_question_that_was_not_answered_for_the_window() {
    let said = format!("{UNANSWERED} (me@devbox): it was ended");
    assert_eq!(needs_of(&said), Some(Needs::Unanswered));
    assert!(!Needs::Unanswered.asks_by_hand(), "the line that logs in by hand is not what mends it");
}

/// A stand-in for ssh that asks what it is told to ask through (`SSH_ASKPASS`), says what it was given in files beside it, and is ready only when the answer is
/// `open sesame`. A refusal ends it the way that ssh ends when no key is taken.
#[cfg(unix)]
fn ssh_that_asks(folder: &Path) -> PathBuf {
    let script = format!(
        "#!/bin/sh\n\
         here='{here}'\n\
         printf '%s\\n' \"$@\" > \"$here/args\"\n\
         printf '%s\\n' \"$SSH_ASKPASS_REQUIRE\" > \"$here/require\"\n\
         answer=$(\"$SSH_ASKPASS\" \"Enter passphrase for key '/Users/me/.ssh/id_ed25519': \")\n\
         code=$?\n\
         if [ \"$code\" = 0 ] && [ \"$answer\" = 'open sesame' ]; then\n\
         \x20 echo '{ready}'\n\
         \x20 cat > /dev/null\n\
         else\n\
         \x20 echo 'me@devbox: Permission denied (publickey).' >&2\n\
         \x20 exit 255\n\
         fi\n",
        here = folder.display(),
        ready = crate::stdio::ready_line(),
    );
    stage::executable(&folder.join("ssh"), script)
}

/// The program that ssh runs for a question: it says the question to the socket of the hub as Cursio's own program does, and prints the answer.
#[cfg(unix)]
fn askpass_that_talks(folder: &Path) -> PathBuf {
    let script = "#!/usr/bin/perl\n\
        use strict; use warnings; use IO::Socket::UNIX;\n\
        my $prompt = $ARGV[0] // '';\n\
        $prompt =~ s/([\"\\\\])/\\\\$1/g;\n\
        my $socket = IO::Socket::UNIX->new(Peer => $ENV{CURSIO_ASKPASS}) or exit 1;\n\
        my $ticket = $ENV{CURSIO_ASKPASS_TICKET} // '';\n\
        print $socket qq({\"ticket\":\"$ticket\",\"prompt\":\"$prompt\"}\\n);\n\
        my $line = <$socket>;\n\
        exit 1 unless defined $line;\n\
        if ($line =~ /\"answer\":\"((?:[^\"\\\\]|\\\\.)*)\"/) { print \"$1\\n\"; exit 0 }\n\
        exit 1;\n";
    stage::executable(&folder.join("askpass"), script)
}

#[cfg(unix)]
fn place_for_a_socket() -> Scratch {
    let place = Scratch::for_socket_in(&std::env::temp_dir(), "asked", "cursio-ask-1000/1234567-0.sock");
    place.create();
    place
}

#[cfg(unix)]
fn wait_until(what: &str, mut ready: impl FnMut() -> bool) {
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    while !ready() {
        assert!(std::time::Instant::now() < until, "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(unix)]
#[test]
fn ssh_puts_its_question_to_the_window_and_the_answer_that_is_given_gets_it_in() {
    let place = place_for_a_socket();
    let (ssh, askpass) = (ssh_that_asks(place.path()), askpass_that_talks(place.path()));
    let hub = Hub::in_folder(place.path());
    let ticket = hub.ticket("devbox").unwrap();
    let through = Through { ticket: &ticket, askpass: &askpass, patience: Duration::from_secs(60) };
    let connected = std::thread::scope(|scope| {
        let attempt = scope.spawn(|| connect_inner(ssh.to_str().unwrap(), &devbox(), crate::testkit::slack_for(Duration::from_secs(30)), Some(&through)));
        wait_until("ssh asks the window", || hub.is_asking("devbox"));
        let open = hub.open();
        assert_eq!(open.len(), 1);
        assert_eq!((open[0].machine.as_str(), open[0].kind), ("devbox", Kind::Secret));
        assert!(open[0].text.contains("passphrase"), "{}", open[0].text);
        hub.answer(open[0].id, Reply::Answer("open sesame".into()));
        attempt.join().unwrap()
    });
    let stream = connected.expect("the connection is made when the answer is the one that ssh wanted");
    let args = std::fs::read_to_string(place.path().join("args")).unwrap();
    assert!(args.lines().any(|arg| arg == "BatchMode=no") && !args.lines().any(|arg| arg == "BatchMode=yes"), "ssh may ask: {args}");
    assert!(args.lines().any(|arg| arg == "ClearAllForwardings=yes"), "{args}");
    assert_eq!(std::fs::read_to_string(place.path().join("require")).unwrap().trim(), "force", "the program is run without a terminal and a display");
    assert!(hub.open().is_empty(), "an answered question is not open any more");
    drop(stream);
}

// Mended: a Cancel ended the attempt in ssh's own `Permission denied`, which is read as a login that no key opens; it is told as the question that was put away now, whatever ssh says
// after it (`not_answered.rs` has the table of what else ssh may say).
#[cfg(unix)]
#[test]
fn a_question_that_the_person_refuses_ends_the_attempt_as_a_question_that_was_not_answered() {
    let place = place_for_a_socket();
    let (ssh, askpass) = (ssh_that_asks(place.path()), askpass_that_talks(place.path()));
    let hub = Hub::in_folder(place.path());
    let ticket = hub.ticket("devbox").unwrap();
    let through = Through { ticket: &ticket, askpass: &askpass, patience: Duration::from_secs(60) };
    let outcome = std::thread::scope(|scope| {
        let attempt = scope.spawn(|| connect_inner(ssh.to_str().unwrap(), &devbox(), crate::testkit::slack_for(Duration::from_secs(30)), Some(&through)));
        wait_until("ssh asks the window", || hub.is_asking("devbox"));
        hub.answer(hub.open()[0].id, Reply::Refuse);
        attempt.join().unwrap()
    });
    let error = outcome.expect_err("no answer, no connection").to_string();
    assert!(error.contains(CANCELLED) && error.contains("me@devbox") && !error.contains("Permission denied"), "{error}");
    assert_eq!(needs_of(&error), Some(Needs::Unanswered));
    assert!(ticket.is_refused(), "the rest of the attempt is not asked");
}

#[cfg(unix)]
#[test]
fn a_question_that_nobody_answers_ends_the_attempt_in_words_and_does_not_hold_it_for_ever() {
    let place = place_for_a_socket();
    let (ssh, askpass) = (ssh_that_asks(place.path()), askpass_that_talks(place.path()));
    let hub = Hub::in_folder(place.path());
    let ticket = hub.ticket("devbox").unwrap();
    let through = Through { ticket: &ticket, askpass: &askpass, patience: Duration::from_millis(400) };
    let error = connect_inner(ssh.to_str().unwrap(), &devbox(), Duration::from_secs(60), Some(&through)).expect_err("nobody answered").to_string();
    assert!(error.contains(UNANSWERED) && error.contains("me@devbox"), "{error}");
    // Mended: it was read as a login that is refused; it is the question that was not answered now. Either way it waits to be told to try again, and does not ask again by itself.
    assert_eq!(needs_of(&error), Some(Needs::Unanswered), "it waits to be told to try again, and does not ask again by itself");
    drop(ticket);
    wait_until("the question is withdrawn with its attempt", || hub.open().is_empty());
}

#[cfg(unix)]
#[test]
fn an_attempt_that_is_not_given_a_way_to_ask_is_made_as_it_always_was() {
    let place = place_for_a_socket();
    let ssh = ssh_that_asks(place.path());
    // The stand-in asks through `SSH_ASKPASS`, which a plain attempt does not set: what it runs is nothing, and it ends as a login that is refused.
    let error = connect_inner(ssh.to_str().unwrap(), &devbox(), Duration::from_secs(30), None).expect_err("it asks and nobody is there").to_string();
    assert!(error.contains("Permission denied"), "{error}");
    let args = std::fs::read_to_string(place.path().join("args")).unwrap();
    assert!(args.lines().any(|arg| arg == "BatchMode=yes") && !args.lines().any(|arg| arg == "BatchMode=no"), "{args}");
}
