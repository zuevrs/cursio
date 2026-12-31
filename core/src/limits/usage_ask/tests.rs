//! Asking Grok and omp for the limits of their plans: which agents, when a question is started (a press at once, the Thread by itself only when the last one ended ten minutes ago), what stands after it and what
//! the card says of a failure. No program is started: a question is answered what the test said (`answer_in_test`), and "on this computer" is what the test says (`present_in_test`).

use super::*;
use crate::limits::{Shown, Window, now};

fn said(used: f32) -> Limits {
    let at = now();
    Limits { pools: Vec::new(), five_hour: Some(Window { used, resets_at: at + 3600 }), week: Some(Window { used: used / 2.0, resets_at: at + 4 * 86_400 }), month: None, seen_at: at, plan: None }
}

#[test]
fn grok_and_omp_are_the_two_asked_this_way_by_every_name_that_their_cards_know() {
    for name in ["Grok", "Grok Build", "grok", "gork", "omp", "OMP"] {
        assert!(can_ask(name), "{name}");
        assert!(crate::limits::can_ask(name), "{name}: the window asks it by the same name");
    }
    for name in ["Codex", "Claude Code", "Cursor Agent", "Antigravity", "pi", "OpenCode", "Droid", "dsh", "", "   "] {
        assert!(!can_ask(name), "{name:?}");
        assert!(!ask_now(name) && !ask_if_due(name), "{name:?} is not asked by this way");
    }
}

#[test]
fn nothing_is_asked_where_the_program_is_not_here() {
    assert!(!installed("Grok") && !installed("omp"), "a test is told which programs are here, and says none until it does");
    assert!(!crate::limits::can_ask_here("Grok Build") && !crate::limits::can_ask_here("omp"));
    assert!(!ask_now("Grok") && !ask_if_due("Grok") && !ask_now("omp") && !ask_if_due("omp"));
    assert_eq!((ask_state_for("Grok"), ask_state_for("omp")), (Ask::Idle, Ask::Idle), "no question was out, and none was started");
    assert_eq!(asked(Which::Grok, now()), None);
    {
        let _here = present_in_test(Which::Omp);
        assert!(installed("omp") && crate::limits::can_ask_here("omp"), "what the test says is here is here");
        assert!(!installed("Grok"), "and the other is not");
    }
    assert!(!installed("omp"), "what a test said does not outlive it");
}

#[test]
fn groks_service_is_there_when_its_socket_is_in_its_folder_and_nothing_of_it_is_read() {
    let home = crate::testkit::scratch::Scratch::new("grok_service");
    home.create();
    assert!(!service_is_up(home.path()), "an empty folder has no service");
    std::fs::write(home.path().join("config.toml"), "x = 1\n").expect("a file of its own");
    assert!(!service_is_up(home.path()), "its other files are not its service");
    std::fs::write(home.path().join(LEADER), "").expect("the socket's place");
    assert!(service_is_up(home.path()));
    assert!(!service_is_up(&home.path().join("missing")), "a folder that is not there has none");
}

#[test]
fn a_press_asks_and_what_is_said_stands_for_that_agent_alone() {
    let _here = present_in_test(Which::Grok);
    let _answering = answer_in_test(Which::Grok, Ok(said(40.0)));
    assert!(ask_now("Grok Build"), "a press is asked by any name of the agent");
    let told = asked(Which::Grok, now()).expect("what Grok said");
    assert_eq!(told.five_hour.map(|window| window.used), Some(40.0));
    assert_eq!(told.week.map(|window| window.used), Some(20.0));
    assert_eq!(asked(Which::Omp, now()), None, "omp was not asked");
    assert_eq!(ask_state_for("Grok"), Ask::Idle, "and the sign is as it was");
    let shown = beside(Shown::default());
    assert!(shown.grok.is_some() && shown.omp.is_none());
    assert_eq!((shown.of("Grok").is_some(), shown.of("Grok Build").is_some(), shown.of("omp").is_some()), (true, true, false), "the card and the chip find it by the names they use");
    assert!(told.seen_at > 0, "when it was told is kept with it");
}

#[test]
fn what_was_said_ends_with_its_windows() {
    let _here = present_in_test(Which::Omp);
    let _answering = answer_in_test(Which::Omp, Ok(said(70.0)));
    assert!(ask_now("omp"));
    assert!(asked(Which::Omp, now()).is_some());
    assert_eq!(asked(Which::Omp, now() + 5 * 86_400), None, "a window that has reset is the next one, of which nothing is known");
    let later = asked(Which::Omp, now() + 2 * 3600).expect("the week is still on");
    assert_eq!((later.five_hour, later.week.map(|window| window.used)), (None, Some(35.0)), "the five hours are over, the week is not");
}

#[test]
fn a_failure_of_a_press_is_said_in_the_head_of_the_card_and_one_of_the_threads_own_question_says_nothing() {
    let _here = present_in_test(Which::Omp);
    {
        let _answering = answer_in_test(Which::Omp, Err(Failure::SignIn));
        assert!(ask_now("omp"));
        assert_eq!(ask_state_for("omp"), Ask::Failed("Sign in to omp to refresh".to_string()));
        assert_eq!(ask_state_for("Grok"), Ask::Idle, "the other's own question is not the one that went wrong");
        assert_eq!(asked(Which::Omp, now()), None, "and nothing was said");
    }
    let _answering = answer_in_test(Which::Omp, Err(Failure::Silent));
    assert!(ask_if_due("omp"), "the Thread asked");
    assert_eq!(ask_state_for("omp"), Ask::Idle, "and its failure is not said: nobody pressed anything");
}

#[test]
fn the_thread_asks_by_itself_once_in_ten_minutes_whatever_the_answer_and_a_press_does_not_wait() {
    let _here = present_in_test(Which::Grok);
    let _answering = answer_in_test(Which::Grok, Err(Failure::NoQuotas(String::new())));
    assert!(ask_if_due("Grok"), "nothing was asked yet");
    assert!(!ask_if_due("Grok"), "a failure is kept as well: a program that has nothing to say is not started again at the next tick");
    assert!(ask_now("Grok"), "a press asks at once");
    with_book(Which::Grok, |book| book.finished = Instant::now().checked_sub(KEPT - Duration::from_secs(5)));
    assert!(!ask_if_due("Grok"), "a little short of the time");
    with_book(Which::Grok, |book| book.finished = Instant::now().checked_sub(KEPT + Duration::from_secs(5)));
    assert!(ask_if_due("Grok"), "past it");
}

#[test]
fn a_question_that_is_out_is_not_asked_twice() {
    let _here = present_in_test(Which::Omp);
    with_book(Which::Omp, |book| book.standing = Standing::Asking);
    assert!(!ask_now("omp") && !ask_if_due("omp"));
    assert_eq!(ask_state_for("omp"), Ask::Asking, "the sign says that it is out");
    with_book(Which::Omp, |book| book.standing = Standing::Idle);
}

#[test]
fn the_words_of_the_card_name_the_agent_and_say_only_what_is_known() {
    assert_eq!(words(Which::Omp, &Failure::NotInstalled), "omp is not installed");
    assert_eq!(words(Which::Grok, &Failure::SignIn), "Sign in to Grok to refresh");
    assert_eq!(words(Which::Grok, &Failure::Silent), "Grok did not answer");
    assert_eq!(words(Which::Grok, &Failure::NoQuotas(String::new())), "Grok told no limits");
    assert_eq!(words(Which::Omp, &Failure::NoQuotas("<token>".to_string())), "Unreadable answer: <token>");
    assert_eq!(words(Which::Omp, &Failure::Refused(String::new())), "omp would not say");
    assert_eq!(words(Which::Omp, &Failure::Refused("error: down".to_string())), "omp said: error: down");
    assert_eq!(words(Which::Grok, &Failure::NothingUsed), "No usage counted yet in Grok");
    let long = "word ".repeat(30);
    assert!(words(Which::Grok, &Failure::Refused(long)).chars().count() < 80, "one quiet line of the head");
}

#[test]
fn the_programs_are_asked_only_the_command_that_reads_and_never_a_verb_that_changes_something() {
    assert_eq!(Which::Grok.args(), ["usage", "--json"]);
    assert_eq!(Which::Omp.args(), ["usage", "--json", "--redact"], "the names of accounts are left out of what omp prints");
    for which in [Which::Grok, Which::Omp] {
        for word in which.args() {
            assert!(!["reset", "invalidate", "accounts", "login", "logout", "clear"].contains(&word.as_str()), "{which:?} is asked `{word}`, which changes what the program keeps or is not a read");
        }
    }
}
