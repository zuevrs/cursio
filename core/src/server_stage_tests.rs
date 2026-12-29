//! `server_stage`: the stage of a Thread that `agent explain` says (fix209). The panes are the server's test panes (no program, no terminal); the
//! folders of notes are the test's own.

use super::*;
use crate::switch_timeline::{self, Stage};
use crate::testkit::scratch;

/// A pane number that no other test of the server uses, for the one test that reads the notes folder of the process itself.
const PANE: u32 = 48_209;

fn frame(key: &str, json: &str) -> Vec<u8> {
    format!("\u{1b}]7700;{key};{json}\u{7}").into_bytes()
}

fn explained(server: &Server, pane: u32) -> wire::PaneExplain {
    server.explain(Some(pane)).expect("the pane is explained").remove(0)
}

#[test]
fn the_newer_of_what_was_noted_and_what_was_heard_is_the_stage_and_a_tie_goes_to_the_notes() {
    let noted = Some((Stage::Initialized, 2.0));
    assert_eq!(stage::newer(noted, Some((Stage::Hello, 5.0))), noted, "the note is the newer");
    assert_eq!(stage::newer(Some((Stage::Hello, 5.0)), Some((Stage::Ready, 0.5))), Some((Stage::Ready, 0.5)), "what was heard is the newer");
    assert_eq!(stage::newer(noted, Some((Stage::Hello, 2.0))), noted, "at the same time the finer one is the one of the notes");
    assert_eq!(stage::newer(None, Some((Stage::Hello, 1.0))), Some((Stage::Hello, 1.0)));
    assert_eq!(stage::newer(noted, None), noted);
    assert_eq!(stage::newer(None, None), None);
}

#[test]
fn a_thread_on_its_way_up_says_the_last_stage_of_its_notes_and_how_long_ago_it_came() {
    let dir = scratch::fresh("stage-of");
    let now = 100_000;
    switch_timeline::note_in(&dir, 7, &[(Stage::AcpStarted, now - 9_000), (Stage::Hello, now - 8_000), (Stage::LoadSent, now - 6_500)], None).unwrap();
    let (stage, ago) = stage::of_in(&dir, 7, None, now).expect("a stage");
    assert_eq!(stage, Stage::LoadSent);
    assert!((ago - 6.5).abs() < 0.001, "{ago}");
    // What the server heard after the last note is newer, and says more than the notes (the start's notes may be taken away by a window).
    let (stage, ago) = stage::of_in(&dir, 7, Some((Stage::Ready, Instant::now())), now).expect("a stage");
    assert_eq!((stage, ago < 1.0), (Stage::Ready, true));
    // The notes are gone (a window took them, or an hour went by): what was heard is all there is, and no pane has none.
    assert_eq!(stage::of_in(&dir, 8, Some((Stage::Hello, Instant::now())), now).map(|(stage, _)| stage), Some(Stage::Hello));
    assert_eq!(stage::of_in(&dir, 8, None, now), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn explain_says_the_stage_that_a_thread_told_and_no_stage_for_a_terminal_or_a_thread_that_is_over() {
    let server = Server::new_test_server();
    let _terminal = server.add_test_pane(PANE - 1, None, "claude", None);
    let _thread = server.add_test_pane(PANE, Some(PANE - 1), "cursio", Some("chat"));
    let pane = server.pane(PANE).expect("the pane");
    let key = pane.chat.as_ref().expect("a Thread has a key").reveal().to_string();
    let hear = |json: &str| {
        let mut inner = lock(&pane.inner);
        server.hear_output(&pane, &mut inner, &frame(&key, json));
    };

    let said_nothing = explained(&server, PANE);
    assert_eq!((said_nothing.thread_stage, said_nothing.thread_stage_secs), (None, None), "a Thread that has not said a word is in no stage yet");

    hear(r#"{"t":"hello","who":"Omp","cwd":"/work","ready":false}"#);
    let said_hello = explained(&server, PANE);
    assert_eq!(said_hello.thread_stage.as_deref(), Some("hello"));
    assert!(said_hello.thread_stage_secs.is_some_and(|secs| (0.0..5.0).contains(&secs)), "{:?}", said_hello.thread_stage_secs);

    hear(r#"{"t":"hello","who":"Omp","cwd":"/work","ready":true,"session":"s-1"}"#);
    assert_eq!(explained(&server, PANE).thread_stage.as_deref(), Some("ready"), "the agent answered: the stage moved on");

    // A Thread that sleeps and wakes says hello again, and the stage it is in is the last it said.
    hear(r#"{"t":"hello","who":"Omp","cwd":"/work","ready":false}"#);
    assert_eq!(explained(&server, PANE).thread_stage.as_deref(), Some("hello"));

    // A word that carries another key is nobody's.
    {
        let mut inner = lock(&pane.inner);
        let other = frame(&"0".repeat(32), r#"{"t":"hello","who":"Codex","cwd":"/x","ready":true}"#);
        server.hear_output(&pane, &mut inner, &other);
    }
    assert_eq!(explained(&server, PANE).thread_stage.as_deref(), Some("hello"));

    // A Terminal has no Thread, and says nothing of one.
    let terminal = explained(&server, PANE - 1);
    assert_eq!((terminal.thread_stage, terminal.thread_stage_secs), (None, None));

    // A Thread that is over has no start to say.
    hear(&serde_json::to_string(&crate::chat::Event::Over).unwrap());
    assert_eq!(explained(&server, PANE).thread_stage, None);
}

#[test]
fn explain_says_the_stage_in_words_and_in_json_and_says_nothing_of_it_for_a_pane_that_has_none() {
    let thread = wire::PaneExplain {
        pane: 3,
        process: "cursio".into(),
        thread_stage: Some("initialized".into()),
        thread_stage_secs: Some(31.4),
        ..Default::default()
    };
    let words = crate::control::format_explain(&thread, 120.0);
    assert!(words.contains("thread_stage: initialized, adapter answered initialize (31.4s ago)\n"), "{words}");
    let json = crate::control::explain_json(&thread, 120.0);
    assert_eq!((json["thread_stage"].as_str(), json["thread_stage_secs"].as_f64()), (Some("initialized"), Some(31.4)));

    let terminal = wire::PaneExplain { pane: 4, process: "zsh".into(), ..Default::default() };
    assert!(!crate::control::format_explain(&terminal, 120.0).contains("thread_stage"));
    let json = crate::control::explain_json(&terminal, 120.0);
    assert!(json["thread_stage"].is_null() && json["thread_stage_secs"].is_null());

    // A word of a newer build that this one does not know is said as it came, with no label.
    let newer = wire::PaneExplain { thread_stage: Some("warmed_up".into()), thread_stage_secs: Some(1.0), ..Default::default() };
    assert!(crate::control::format_explain(&newer, 120.0).contains("thread_stage: warmed_up (1.0s ago)\n"));
}
