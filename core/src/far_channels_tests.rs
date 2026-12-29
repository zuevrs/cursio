//! The file connection of a Computer as a connection of its own, next to its session and its forwards: what it does when the computer slept, when a login is refused, when it is asked to try
//! again and when the Computer is let go of. Each is a Computer that is a far end in this process (`far::tests::there`, a connection that never answers, one that answers with an error), so
//! what is counted is the connections that were dialled and what each question was told.

use super::tests::{silent, there};
use super::*;
use crate::os_socket::Stream as UnixStream;
use crate::testkit::slack_for;

/// Waits for something to be so, as long as a busy machine needs.
fn until(what: &str, mut so: impl FnMut() -> bool) {
    let ends = Instant::now() + slack_for(Duration::from_secs(20));
    while !so() {
        assert!(Instant::now() < ends, "waited for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn is_up(far: &Far) -> bool {
    matches!(&*far.state(), State::Up(_))
}

fn is_down(far: &Far) -> bool {
    matches!(&*far.state(), State::Down(..))
}

/// What the connection that is up keeps for an answer.
fn kept_for_answer(far: &Far) -> usize {
    match &*far.state() {
        State::Up(up) => up.answers.lock().unwrap().len(),
        _ => 0,
    }
}

fn answers_of(far: &Far) -> Answers {
    match &*far.state() {
        State::Up(up) => up.answers.clone(),
        _ => panic!("the connection is not up"),
    }
}

/// The while that a failure has is taken as gone by moving the failure back in time, and not by waiting for it.
fn back_in_time(far: &Far, seconds: u64) {
    let mut state = far.state();
    let State::Down(at, ..) = &mut *state else { panic!("the connection is down") };
    *at = at.checked_sub(Duration::from_secs(seconds)).expect("the clock has run long enough");
}

/// A far end that says it is ready and answers every question with an error of its own.
fn answering_with(error: &'static str) -> Dial {
    Arc::new(move || {
        let (window_in, far_in) = UnixStream::pair()?;
        let (far_out, window_out) = UnixStream::pair()?;
        let mut talk = far_out.try_clone()?;
        std::thread::spawn(move || {
            let _ = talk.write_all(format!("{READY} {VERSION}\n").as_bytes());
            for line in BufReader::new(far_in).lines().map_while(Result::ok) {
                let id = serde_json::from_str::<serde_json::Value>(&line).ok().and_then(|value| value["id"].as_u64()).unwrap_or(0);
                let said = serde_json::to_string(&Told { id, error: Some(error.to_string()), ..Told::default() }).unwrap();
                if talk.write_all(format!("{said}\n").as_bytes()).is_err() {
                    break;
                }
            }
        });
        let hangs = window_in.try_clone()?;
        let hangs_too = window_out.try_clone()?;
        Ok(Line {
            input: Box::new(window_in),
            output: Box::new(window_out),
            said: Arc::new(Mutex::new(String::new())),
            hang_up: Box::new(move || {
                let _ = hangs.shutdown(std::net::Shutdown::Both);
                let _ = hangs_too.shutdown(std::net::Shutdown::Both);
            }),
        })
    })
}

#[test]
fn a_connection_that_does_not_answer_after_a_sleep_is_cut_and_the_next_question_makes_a_new_one() {
    let dials = Arc::new(AtomicUsize::new(0));
    let (counted, behind, healthy) = (dials.clone(), silent(), there("", Arc::new(AtomicUsize::new(0))));
    // The first connection is one that a sleeping computer left behind: it is up and says nothing. The one after it is a computer that is there.
    let dial: Dial = Arc::new(move || if counted.fetch_add(1, Ordering::SeqCst) == 0 { behind() } else { healthy() });
    let far = Far::over("devbox".into(), Duration::from_secs(2), dial);
    assert!(far.ask_within(Question::Home, Duration::from_millis(200)).is_err());
    until("the connection is up", || is_up(&far));
    // The computer woke: the thread that keeps the patience says so, and this connection alone is asked after.
    patience_turn(&answers_of(&far), "devbox", Some((&far.me, Duration::from_millis(200))));
    until("the connection that does not answer is cut", || is_down(&far));
    {
        let state = far.state();
        let State::Down(_, why, failures) = &*state else { panic!("the connection is down") };
        assert_eq!((why.as_str(), *failures), ("devbox did not answer", 1), "one failure, with the words of a computer that is quiet");
    }
    // What is asked while its short while lasts is told why, and nothing is dialled for it.
    assert!(far.ask(Question::Home).unwrap_err().contains("did not answer"));
    assert_eq!(dials.load(Ordering::SeqCst), 1);
    back_in_time(&far, 3);
    assert!(far.ask(Question::Home).is_ok(), "the next question makes a new connection");
    assert_eq!(dials.load(Ordering::SeqCst), 2, "one more, and not one for each question");
}

#[test]
fn a_connection_that_answers_after_a_sleep_is_left_as_it_is() {
    let dials = Arc::new(AtomicUsize::new(0));
    let far = Far::over("devbox".into(), Duration::from_secs(2), there("", dials.clone()));
    assert!(far.ask(Question::Home).is_ok());
    patience_turn(&answers_of(&far), "devbox", Some((&far.me, Duration::from_secs(30))));
    until("the look was answered", || kept_for_answer(&far) == 0);
    assert!(is_up(&far), "an answer is all it takes");
    assert!(far.ask(Question::Home).is_ok());
    assert_eq!(dials.load(Ordering::SeqCst), 1, "the same connection, and nothing was dialled for the look");
}

#[test]
fn a_far_end_that_answers_a_look_with_an_error_is_there_and_is_not_cut() {
    let far = Far::over("devbox".into(), Duration::from_secs(2), answering_with("does not know that question"));
    assert!(far.ask(Question::Home).unwrap_err().contains("does not know that question"));
    patience_turn(&answers_of(&far), "devbox", Some((&far.me, Duration::from_millis(200))));
    until("the look was answered", || kept_for_answer(&far) == 0);
    std::thread::sleep(Duration::from_millis(700));
    assert!(is_up(&far), "an older Cursio that does not know a word is a Cursio that answers");
}

#[test]
fn nothing_is_dialled_for_a_look_at_a_connection_that_is_not_up() {
    let dials = Arc::new(AtomicUsize::new(0));
    let far = Far::over("devbox".into(), Duration::from_secs(2), there("", dials.clone()));
    far.look(Duration::from_millis(100));
    assert!(matches!(&*far.state(), State::Idle), "never asked for: it stays so");
    assert_eq!(dials.load(Ordering::SeqCst), 0);
    let refused = Arc::new(AtomicUsize::new(0));
    let counted = refused.clone();
    let down = Far::over(
        "devbox".into(),
        Duration::from_secs(2),
        Arc::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
            Err(io::Error::other("connection refused"))
        }),
    );
    assert!(down.ask(Question::Home).is_err());
    down.look(Duration::from_millis(100));
    assert!(is_down(&down));
    assert_eq!(refused.load(Ordering::SeqCst), 1, "a connection that is down is not dialled for a look");
}

#[test]
fn a_login_that_is_refused_is_not_knocked_at_again_until_a_person_asks() {
    let dials = Arc::new(AtomicUsize::new(0));
    let counted = dials.clone();
    let far = Far::over(
        "devbox".into(),
        Duration::from_secs(5),
        Arc::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
            Err(io::Error::other("me@devbox: Permission denied (publickey)."))
        }),
    );
    assert!(far.ask(Question::Home).unwrap_err().contains("Permission denied"));
    assert_eq!(dials.load(Ordering::SeqCst), 1);
    // However long it is since: what a person has to see to is not mended by waiting.
    for _ in 0..3 {
        back_in_time(&far, 3600);
        assert!(far.ask(Question::Home).unwrap_err().contains("Permission denied"), "told why, at once");
    }
    assert_eq!(dials.load(Ordering::SeqCst), 1, "not dialled again by itself");
    // The person signed in and asked: one try, which is told what it finds.
    far.try_again();
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2, "one try for the ask");
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2, "and the refusal waits for a person once more");
}

#[test]
fn a_connection_that_failed_for_another_reason_is_still_tried_again_by_itself() {
    let dials = Arc::new(AtomicUsize::new(0));
    let counted = dials.clone();
    let far = Far::over(
        "devbox".into(),
        Duration::from_secs(5),
        Arc::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
            Err(io::Error::other("ssh: connect to host devbox port 22: Connection refused"))
        }),
    );
    assert!(far.ask(Question::Home).is_err());
    back_in_time(&far, 6);
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2, "a network that was away is what waiting mends");
}

#[test]
fn what_no_waiting_mends_is_told_from_what_does_not_need_a_person() {
    for said in [
        "me@devbox: Permission denied (publickey).",
        "Host key verification failed.",
        "@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@\nOffending ECDSA key in /Users/x/.ssh/known_hosts:3",
        &trouble_of("sh: 1: exec: cursio: not found", "me@devbox"),
        &trouble_of("cursio: unknown option --far", "me@devbox"),
        &explained("the far end does not know that question", "me@devbox"),
    ] {
        assert!(waits_for_a_person(said), "{said}");
    }
    for said in [
        "ssh: connect to host devbox port 22: Connection refused",
        "me@devbox did not answer in time",
        "devbox did not answer",
        "the connection was lost",
        "a thread could not be made",
        "cannot run ssh: not here",
    ] {
        assert!(!waits_for_a_person(said), "{said}");
    }
}

#[test]
fn a_connection_that_is_up_or_being_made_is_not_touched_by_a_request_to_try_again() {
    let dials = Arc::new(AtomicUsize::new(0));
    let far = Far::over("devbox".into(), Duration::from_secs(2), there("", dials.clone()));
    assert!(far.ask(Question::Home).is_ok());
    far.try_again();
    assert!(is_up(&far));
    assert!(far.ask(Question::Home).is_ok());
    assert_eq!(dials.load(Ordering::SeqCst), 1, "what is up is not made twice");
    // One that is being made: the dial takes a moment, and the request is made in it.
    let slow_dials = Arc::new(AtomicUsize::new(0));
    let (counted, inner) = (slow_dials.clone(), there("", Arc::new(AtomicUsize::new(0))));
    let slow: Dial = Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(1500));
        inner()
    });
    let making = Far::over("devbox".into(), Duration::from_secs(2), slow);
    let (tx, rx) = mpsc::channel();
    making.send(Question::Home, move |told| {
        let _ = tx.send(told);
    });
    making.try_again();
    assert!(matches!(&*making.state(), State::Connecting(..)), "it goes on being made");
    assert!(rx.recv_timeout(slack_for(Duration::from_secs(20))).expect("answered").is_ok());
    assert_eq!(slow_dials.load(Ordering::SeqCst), 1, "no second connection for the request");
}

#[test]
fn what_a_replaced_connection_says_late_is_told_to_what_waited_on_it_and_leaves_the_new_one_alone() {
    let dials = Arc::new(AtomicUsize::new(0));
    let (counted, behind, healthy) = (dials.clone(), silent(), there("", Arc::new(AtomicUsize::new(0))));
    // The first connection is one that a sleeping computer left behind: it is up and says nothing. The one after it is a computer that is there.
    let dial: Dial = Arc::new(move || if counted.fetch_add(1, Ordering::SeqCst) == 0 { behind() } else { healthy() });
    let far = Far::over("devbox".into(), Duration::from_secs(2), dial);
    assert!(far.ask_within(Question::Home, Duration::from_millis(200)).is_err());
    until("the first connection is up", || is_up(&far));
    let old = answers_of(&far);
    patience_turn(&old, "devbox", Some((&far.me, Duration::from_millis(200))));
    until("the first connection is cut", || is_down(&far));
    back_in_time(&far, 3);
    assert!(far.ask(Question::Home).is_ok(), "the next question makes a new connection");
    assert_eq!(dials.load(Ordering::SeqCst), 2);
    // The reader of the first connection tells that it ended a moment after it was hung up, which can be when the second one is up. What was left on the first is told why, and nothing of the second is.
    let (tx, rx) = mpsc::channel();
    let left: Done = Box::new(move |told| {
        let _ = tx.send(told);
    });
    old.lock().unwrap().insert(900, Pending { done: left, until: Instant::now() + Duration::from_secs(60) });
    far.broke(&old, "the old connection ended".to_string());
    let told = rx.recv_timeout(slack_for(Duration::from_secs(20))).expect("what was left on the old connection was told");
    assert_eq!(told.unwrap_err(), "the old connection ended");
    assert!(is_up(&far), "the connection that is up is not the one that ended");
    assert!(far.ask(Question::Home).is_ok(), "and it still answers");
    assert_eq!(dials.load(Ordering::SeqCst), 2, "no connection was made for the late word");
}

#[test]
fn a_computer_that_was_let_go_of_is_not_dialled_by_a_question_that_comes_late() {
    let dials = Arc::new(AtomicUsize::new(0));
    let far = Far::over("devbox".into(), Duration::from_secs(2), there("", dials.clone()));
    assert!(far.ask(Question::Home).is_ok());
    far.close();
    assert!(far.ask(Question::Home).unwrap_err().contains("let go of"));
    // Not by a request to try again, and not by a look, either.
    far.try_again();
    far.look(Duration::from_millis(100));
    assert!(far.ask(Question::Home).unwrap_err().contains("let go of"));
    assert_eq!(dials.load(Ordering::SeqCst), 1, "nothing was dialled after it");
    assert!(matches!(&*far.state(), State::Closed));
}

#[test]
fn a_connection_that_was_being_made_when_the_computer_was_let_go_of_is_hung_up_and_not_kept() {
    let hung_up = Arc::new(AtomicUsize::new(0));
    let (counted, inner) = (hung_up.clone(), there("", Arc::new(AtomicUsize::new(0))));
    let slow: Dial = Arc::new(move || {
        std::thread::sleep(Duration::from_millis(1500));
        let mut line = inner()?;
        let mut hang_up = std::mem::replace(&mut line.hang_up, Box::new(|| {}));
        let counted = counted.clone();
        line.hang_up = Box::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
            hang_up();
        });
        Ok(line)
    });
    let far = Far::over("devbox".into(), Duration::from_secs(2), slow);
    let (tx, rx) = mpsc::channel();
    far.send(Question::Home, move |told| {
        let _ = tx.send(told);
    });
    far.close();
    let told = rx.recv_timeout(slack_for(Duration::from_secs(20))).expect("what waited was told");
    assert!(told.unwrap_err().contains("let go of"));
    until("the connection that was made is hung up", || hung_up.load(Ordering::SeqCst) == 1);
    assert!(matches!(&*far.state(), State::Closed), "and it is not kept up");
}

#[test]
fn the_session_coming_back_asks_after_a_file_connection_that_is_up_and_dials_none_that_is_not() {
    // A connection that was never asked for is not dialled for the look, and one that was let go of stays so.
    let dials = Arc::new(AtomicUsize::new(0));
    let idle = Far::over("devbox".into(), Duration::from_secs(2), there("", dials.clone()));
    idle.look_after_return();
    assert!(matches!(&*idle.state(), State::Idle), "never asked for: it stays so");
    idle.close();
    idle.look_after_return();
    assert!(matches!(&*idle.state(), State::Closed));
    assert_eq!(dials.load(Ordering::SeqCst), 0, "nothing was dialled for a look");
    // One that is up and says nothing, as a break of the network leaves it, is asked after at once: the look waits for its answer, which is what cuts it when none comes.
    let far = Far::over("devbox".into(), Duration::from_secs(2), silent());
    assert!(far.ask_within(Question::Home, Duration::from_millis(200)).is_err());
    until("the connection is up", || is_up(&far));
    until("the question that was not answered is let go of", || kept_for_answer(&far) == 0);
    far.look_after_return();
    assert_eq!(kept_for_answer(&far), 1, "the look is waiting for its answer");
}
