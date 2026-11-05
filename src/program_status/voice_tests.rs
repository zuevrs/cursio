//! What the rail is told of the records, and when: the words of each state, the one rule against a hook's word in both orders, the echo, the
//! gaps with a flood of reports, and what a program that ends takes with it. The times are made up, so no test sleeps.

use super::voice::*;
use super::{Event, Parsed, parse};
use std::time::{Duration, Instant};

fn b64(text: &str) -> String {
    crate::mcp::base64(text.as_bytes())
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn said(voice: &mut Voice, body: &str) {
    match parse(body.as_bytes(), 2) {
        Parsed::Report(report) => voice.hear(Event::Report(report)),
        other => panic!("{body:?} was read as {other:?}"),
    }
}

fn nothing_yet() -> Rail {
    Rail { gist: Gist::Nothing, source: Source::Other, ago: Duration::from_secs(3600) }
}

fn rail(gist: Gist, source: Source, ago_ms: u64) -> Rail {
    Rail { gist, source, ago: ms(ago_ms) }
}

fn told(body: &str) -> Told {
    let mut voice = Voice::default();
    said(&mut voice, body);
    voice.due(Instant::now(), nothing_yet()).unwrap_or(Told::Nothing)
}

fn working(words: &str) -> Told {
    Told::Working { words: Some(words.to_string()) }
}

#[test]
fn each_state_of_a_report_is_the_word_of_the_hooks_door_that_it_says() {
    // What real programs say (C98): Claude Code's shapes, omp's and Codex's, and the spec's own.
    assert_eq!(told(&format!("state=working:app=claude-code:msg={}", b64("Echo test string"))), working("Echo test string"));
    assert_eq!(told("state=working:app=omp"), Told::Working { words: None });
    assert_eq!(
        told(&format!("state=blocked:kind=permission:app=claude-code:msg={}", b64("approve Bash: git push"))),
        // The word that only names the kind of ask is taken off the front: the line already says `Needs approval`.
        Told::Waiting { approval: true, words: Some("Bash: git push".into()) }
    );
    assert_eq!(told("state=blocked:kind=permission:app=codex"), Told::Waiting { approval: true, words: None }, "Codex says no words: the rail says `Needs approval` alone");
    assert_eq!(
        told(&format!("state=blocked:kind=question:app=claude-code:msg={}", b64("answer: Which branch? (main, dev)"))),
        Told::Waiting { approval: false, words: Some("Which branch? (main, dev)".into()) }
    );
    assert_eq!(told("state=blocked:kind=auth"), Told::Waiting { approval: false, words: Some("Sign in".into()) }, "a login that said no words has the window's own");
    assert_eq!(
        told(&format!("state=blocked:kind=auth:msg={}", b64("Password required to install updates"))),
        Told::Waiting { approval: false, words: Some("Password required to install updates".into()) },
        "and one that said its own is told in them"
    );
    assert_eq!(told("state=blocked"), Told::Waiting { approval: false, words: None }, "a program that blocks and says no kind");
    assert_eq!(told(&format!("state=done:msg={}", b64("Upgraded 12 packages"))), Told::Done { words: Some("Upgraded 12 packages".into()) });
    assert_eq!(told("state=done:app=claude-code"), Told::Done { words: None });
    assert_eq!(told(&format!("state=error:msg={}", b64("tests failed"))), Told::Error { words: Some("tests failed".into()) });
    // Ready is what a hook calls ready: nothing in particular, and so is a pane that has no root.
    assert_eq!(told_of_body("state=idle"), Told::Nothing);
    assert_eq!(told_of(None), Told::Nothing);
    assert_eq!(told("state=working:id=only/child"), Told::Nothing, "a pane that is told only of children has no dot of them");
    assert!(AUTH_WORDS.chars().all(|ch| ch.is_ascii_alphabetic() || ch == ' '), "no `!`, no emoji");
}

/// The word of a look, whether or not the rail would be told it: a rail with nothing in it is not told `Nothing`.
fn told_of_body(body: &str) -> Told {
    let mut records = super::Records::default();
    match parse(body.as_bytes(), 2) {
        Parsed::Report(report) => records.apply(Event::Report(report)),
        other => panic!("{body:?} was read as {other:?}"),
    }
    told_of(records.look().as_ref())
}

#[test]
fn only_waiting_done_and_error_want_a_look() {
    let wants = |word: &Told| word.wants_a_look();
    assert!(wants(&Told::Waiting { approval: true, words: None }) && wants(&Told::Done { words: None }) && wants(&Told::Error { words: None }));
    assert!(!wants(&Told::Working { words: None }) && !wants(&Told::Nothing), "working and ready are never a notice");
}

#[test]
fn the_same_look_is_told_once_and_a_look_that_changed_by_a_word_is_told_again() {
    let mut voice = Voice::default();
    let now = Instant::now();
    said(&mut voice, &format!("state=working:msg={}", b64("Compiling")));
    assert_eq!(voice.due(now, nothing_yet()), Some(working("Compiling")));
    assert_eq!(voice.due(now + ms(500), nothing_yet()), None, "nothing came since");
    said(&mut voice, &format!("state=working:msg={}", b64("Compiling")));
    assert_eq!(voice.due(now + ms(600), nothing_yet()), None, "the same words again are no news");
    said(&mut voice, &format!("state=working:msg={}", b64("Linking")));
    assert_eq!(voice.due(now + ms(700), rail(Gist::Working, Source::Report, 700)), Some(working("Linking")));
}

#[test]
fn a_flood_of_a_thousand_reports_in_one_moment_is_told_once_and_ends_on_its_last_word() {
    let mut voice = Voice::default();
    let start = Instant::now();
    let mut told_words = Vec::new();
    for number in 0..1000 {
        let body = if number % 2 == 0 {
            format!("state=blocked:kind=permission:msg={}", b64("approve Bash: rm -rf build"))
        } else {
            "state=working".to_string()
        };
        said(&mut voice, &body);
        told_words.extend(voice.due(start, rail(Gist::Nothing, Source::Report, 0)));
    }
    assert_eq!(told_words.len(), 1, "every word after the first came inside the gap of the rail");
    assert_eq!(told_words[0].gist(), Gist::Waiting);
    // The last word of the flood was `working`: when the gap is over it is the one that is told, and the notice is not repeated for it.
    assert!(voice.is_pending());
    assert_eq!(voice.due(start + ms(100), rail(Gist::Waiting, Source::Report, 100)), Some(Told::Working { words: None }));
    assert!(!voice.is_pending());
    assert_eq!(voice.due(start + ms(300), rail(Gist::Working, Source::Report, 200)), None);
}

#[test]
fn a_flood_that_ends_on_a_word_that_wants_a_look_waits_for_the_notice_gap_and_is_told_then() {
    let mut voice = Voice::default();
    let start = Instant::now();
    said(&mut voice, "state=done");
    assert!(voice.due(start, nothing_yet()).is_some());
    said(&mut voice, "state=working");
    assert!(voice.due(start + ms(100), rail(Gist::Done, Source::Report, 100)).is_some(), "working is no notice, and is told at the rail's pace");
    said(&mut voice, &format!("state=blocked:kind=permission:msg={}", b64("approve Bash: ls")));
    assert_eq!(voice.due(start + ms(300), rail(Gist::Working, Source::Report, 200)), None, "a notice was told 300 ms ago");
    assert!(voice.is_pending());
    assert_eq!(voice.due(start + ms(1999), rail(Gist::Working, Source::Report, 1900)), None);
    assert_eq!(
        voice.due(start + ms(2000), rail(Gist::Working, Source::Report, 1900)),
        Some(Told::Waiting { approval: true, words: Some("Bash: ls".into()) })
    );
}

#[test]
fn fifty_reports_a_second_for_twenty_seconds_move_the_rail_ten_times_a_second_and_notify_once_in_two() {
    let mut voice = Voice::default();
    let start = Instant::now();
    let (mut moves, mut notices) = (0, 0);
    let mut rail_now = nothing_yet();
    let mut last_told = start;
    // A cycle of seven words: its period is no multiple of the five steps of the rail's gap, so each kind of word meets an open gap now and then.
    let words = [
        "state=working",
        "state=blocked:kind=permission",
        "state=working",
        "state=done",
        "state=working",
        "state=error",
        "state=idle",
    ];
    for step in 0..1000u64 {
        let now = start + ms(step * 20);
        // Every report differs from the one before it, by its state and by its words.
        said(&mut voice, &format!("{}:msg={}", words[(step % 7) as usize], b64(&format!("word {step}"))));
        if let Some(word) = voice.due(now, rail_now) {
            moves += 1;
            notices += usize::from(word.wants_a_look());
            last_told = now;
            rail_now = Rail { gist: word.gist(), source: Source::Report, ago: Duration::ZERO };
        } else {
            rail_now.ago = now.saturating_duration_since(last_told);
        }
    }
    assert!(moves <= 201, "{moves} moves in twenty seconds: at most ten a second");
    assert!(moves >= 150, "{moves} moves: the rail does move, at the pace");
    assert!(notices <= 11, "{notices} notices in twenty seconds: at most one in two seconds, and the first at once");
    assert!(notices >= 8, "{notices} notices: they do come, at the pace");
}

#[test]
fn a_report_that_says_what_a_hook_said_a_moment_ago_is_no_news() {
    let ask = format!("state=blocked:kind=permission:msg={}", b64("approve Bash: ls"));
    // The hook's word came first and 1 s ago: the report adds nothing, and is not told. It is marked as told, so it is not told later either.
    let mut voice = Voice::default();
    said(&mut voice, &ask);
    let start = Instant::now();
    assert_eq!(voice.due(start, rail(Gist::Waiting, Source::Hook, 1000)), None);
    assert_eq!(voice.due(start + ms(5000), rail(Gist::Waiting, Source::Hook, 6000)), None, "and it does not come back when the hook's word is old");
    // The hook's word is old (5 s): the report is news, and is told.
    let mut voice = Voice::default();
    said(&mut voice, &ask);
    assert!(voice.due(start, rail(Gist::Waiting, Source::Hook, 5000)).is_some());
    // The hook said another state: the report is news.
    let mut voice = Voice::default();
    said(&mut voice, &ask);
    assert!(voice.due(start, rail(Gist::Working, Source::Hook, 100)).is_some(), "newest wins: working was the hook's, waiting is the report's");
    // The rail's word is not a hook's: the report is told as it comes.
    let mut voice = Voice::default();
    said(&mut voice, &ask);
    assert!(voice.due(start, rail(Gist::Waiting, Source::Other, 100)).is_some());
    assert!(is_echo(Gist::Done, rail(Gist::Done, Source::Hook, 2999)) && !is_echo(Gist::Done, rail(Gist::Done, Source::Hook, 3000)));
    assert!(!is_echo(Gist::Working, rail(Gist::Working, Source::Hook, 10)), "working repeats are the server's own `repeat` rule, not an echo");
    assert!(!is_echo(Gist::Nothing, rail(Gist::Nothing, Source::Hook, 10)));
    assert!(!is_echo(Gist::Waiting, rail(Gist::Waiting, Source::Report, 10)), "a program that says its own word twice is not its own echo");
}

#[test]
fn a_report_after_a_hooks_word_of_another_state_is_the_newest_word_and_is_told() {
    // The hook said `done` 2 s ago and the program begins another turn: `working` is the newest word, the hook's old one is no reason to hold it.
    let mut voice = Voice::default();
    let now = Instant::now();
    said(&mut voice, &format!("state=working:msg={}", b64("Next turn")));
    assert_eq!(voice.due(now, rail(Gist::Done, Source::Hook, 2000)), Some(working("Next turn")));
}

#[test]
fn a_look_that_went_away_takes_the_rails_word_with_it_only_when_it_was_a_reports_word() {
    let start = Instant::now();
    let mut voice = Voice::default();
    said(&mut voice, "state=working");
    assert!(voice.due(start, nothing_yet()).is_some());
    voice.hear(Event::Prompt);
    assert_eq!(voice.due(start + ms(200), rail(Gist::Working, Source::Report, 200)), Some(Told::Nothing), "the program is gone: the word it said is not true");
    // The rail has a hook's word (newer, or not ours to take): the records go and the rail is left as it is.
    let mut voice = Voice::default();
    said(&mut voice, "state=working");
    assert!(voice.due(start, nothing_yet()).is_some());
    voice.hear(Event::Exit);
    assert_eq!(voice.due(start + ms(200), rail(Gist::Working, Source::Hook, 100)), None);
    // And after it a new word is told again, as the first of the pane.
    said(&mut voice, "state=working");
    assert!(voice.due(start + ms(400), rail(Gist::Working, Source::Hook, 300)).is_some());
    // A rail with nothing has nothing to take away.
    let mut voice = Voice::default();
    said(&mut voice, "state=working");
    assert!(voice.due(start, nothing_yet()).is_some());
    voice.hear(Event::Reset);
    assert_eq!(voice.due(start + ms(200), rail(Gist::Nothing, Source::Report, 200)), None);
}

#[test]
fn ready_is_told_when_the_rail_has_a_word_and_not_when_it_has_none() {
    let start = Instant::now();
    let mut voice = Voice::default();
    said(&mut voice, "state=idle");
    assert_eq!(voice.due(start, nothing_yet()), None, "omp says idle as it comes up: there is nothing to take away");
    said(&mut voice, "state=working");
    assert!(voice.due(start + ms(200), nothing_yet()).is_some());
    said(&mut voice, "state=idle");
    assert_eq!(voice.due(start + ms(400), rail(Gist::Working, Source::Report, 200)), Some(Told::Nothing), "an interrupted turn says idle: the rail is ready again");
}

#[test]
fn the_shell_coming_back_lets_go_of_the_records_and_keeps_the_gaps() {
    let start = Instant::now();
    let mut voice = Voice::default();
    said(&mut voice, "state=done");
    assert!(voice.due(start, nothing_yet()).is_some());
    voice.forget();
    assert_eq!(voice.due(start + ms(10), nothing_yet()), None, "nothing is left to tell");
    assert!(!voice.is_pending());
    // A word that comes right after is held by the gap of the notice that was told before it.
    said(&mut voice, "state=error");
    assert_eq!(voice.due(start + ms(500), nothing_yet()), None);
    assert!(voice.is_pending());
    assert!(voice.due(start + ms(2000), nothing_yet()).is_some());
}

#[test]
fn the_word_that_was_told_is_remembered_for_the_echo_of_a_hook_that_comes_after_it() {
    let start = Instant::now();
    let mut voice = Voice::default();
    assert!(!voice.said(Gist::Waiting, start), "nothing was told");
    said(&mut voice, "state=blocked:kind=question");
    assert!(voice.due(start, nothing_yet()).is_some());
    assert!(voice.said(Gist::Waiting, start + ms(60)));
    assert!(voice.said(Gist::Waiting, start + ms(2999)));
    assert!(!voice.said(Gist::Waiting, start + ms(3000)), "after the echo's time it is a word of its own");
    assert!(!voice.said(Gist::Done, start + ms(60)), "and only for the state it said");
    voice.forget();
    assert!(!voice.said(Gist::Waiting, start + ms(60)), "a program that ended has said nothing");
}

#[test]
fn ready_takes_off_work_and_a_wait_and_leaves_an_end_for_the_person_to_see() {
    let start = Instant::now();
    for (gist, taken) in [(Gist::Working, true), (Gist::Waiting, true), (Gist::Done, false), (Gist::Error, false), (Gist::Nothing, false)] {
        let mut voice = Voice::default();
        said(&mut voice, "state=idle");
        let told = voice.due(start, rail(gist, Source::Report, 200));
        assert_eq!(told, taken.then_some(Told::Nothing), "ready over {gist:?}");
        assert!(!voice.is_pending(), "{gist:?}");
    }
}

#[test]
fn what_claude_code_writes_for_an_ask_is_cut_of_the_word_that_only_names_the_kind_of_ask() {
    let ask = |body: &str| told_of_body(body);
    assert_eq!(
        ask(&format!("state=blocked:kind=permission:app=claude-code:msg={}", b64("approve Bash: git push"))),
        Told::Waiting { approval: true, words: Some("Bash: git push".into()) }
    );
    assert_eq!(
        ask(&format!("state=blocked:kind=question:app=claude-code:msg={}", b64("answer: Which branch? (main \u{b7} dev)"))),
        Told::Waiting { approval: false, words: Some("Which branch? (main \u{b7} dev)".into()) }
    );
    // The spec's own example is a sentence of its own and keeps its words but the first.
    assert_eq!(
        ask(&format!("state=blocked:kind=permission:msg={}", b64("Approve deploy to eu-west (production)?"))),
        Told::Waiting { approval: true, words: Some("deploy to eu-west (production)?".into()) }
    );
    // A text that is only that word, a word that merely begins with it and the other kind's word stay as they are.
    for (kind, text) in [("permission", "approve"), ("permission", "approved by the policy"), ("permission", "answer: x"), ("question", "approve this?"), ("question", "answered")] {
        let told = ask(&format!("state=blocked:kind={kind}:msg={}", b64(text)));
        assert!(matches!(&told, Told::Waiting { words: Some(words), .. } if words == text), "{kind}: {text}: {told:?}");
    }
}
