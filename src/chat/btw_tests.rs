//! The side questions of omp as the log keeps them (`btw::Log`, `ChatLog::apply` of `Event::BtwTurn`, `BtwDelta`, `BtwHistory`, `BtwRefused`) and how the new words go over the
//! wire, where a window on another computer talks to a server of another build.

use super::btw::{self, Status, Turn};
use super::*;

fn turn(n: usize, question: &str, answer: &str, status: Status) -> Turn {
    Turn { n, question: question.into(), answer: answer.into(), status, why: None }
}

fn told(topic: &str, n: usize, question: &str, answer: &str, status: Status) -> Event {
    Event::BtwTurn { topic: topic.into(), turn: n, question: question.into(), answer: answer.into(), status, why: None, at: Some(1_700_000_000_000) }
}

#[test]
fn a_question_told_again_is_the_same_question_and_a_new_number_comes_where_it_belongs() {
    let mut log = ChatLog::default();
    log.apply(told("a1", 0, "which file starts it?", "", Status::Running));
    log.apply(told("a1", 0, "which file starts it?", "src/main.rs", Status::Complete));
    let topic = log.btw.topic("a1").expect("the topic was told");
    assert_eq!(topic.turns, [turn(0, "which file starts it?", "src/main.rs", Status::Complete)], "the record told again took the place of the one before it");
    assert_eq!(topic.at, 1_700_000_000_000);
    // A follow-up is the next number; one that is told before the one under it comes in its order.
    log.apply(told("a1", 2, "and the tests?", "", Status::Running));
    log.apply(told("a1", 1, "and the config?", "config.rs", Status::Complete));
    let numbers: Vec<usize> = log.btw.topic("a1").expect("the topic").turns.iter().map(|turn| turn.n).collect();
    assert_eq!(numbers, [0, 1, 2]);
    assert!(log.btw.topic("a1").expect("the topic").running(), "its newest question is still being answered");
    assert_eq!(log.btw.topic("a1").expect("the topic").opening(), "which file starts it?");
}

#[test]
fn words_go_to_the_end_of_the_answer_that_is_being_written_and_late_words_are_let_go() {
    let mut log = ChatLog::default();
    log.apply(told("a1", 0, "why?", "", Status::Running));
    log.apply(Event::BtwDelta { topic: "a1".into(), text: "Because ".into() });
    log.apply(Event::BtwDelta { topic: "a1".into(), text: "of the cache.".into() });
    assert_eq!(log.btw.topic("a1").expect("topic").latest().expect("a question").answer, "Because of the cache.");
    log.apply(told("a1", 0, "why?", "Because of the cache.", Status::Complete));
    log.apply(Event::BtwDelta { topic: "a1".into(), text: " late".into() });
    assert_eq!(log.btw.topic("a1").expect("topic").latest().expect("a question").answer, "Because of the cache.", "words after the end are not part of the answer");
}

#[test]
fn words_for_a_topic_that_was_not_told_make_it_with_an_answer_that_is_being_written() {
    // A window that came while an answer was at work hears the words before the record that says what was asked.
    let mut log = ChatLog::default();
    log.apply(Event::BtwDelta { topic: "late-1".into(), text: "so far".into() });
    let topic = log.btw.topic("late-1").expect("the words made it");
    assert_eq!(topic.turns.len(), 1);
    assert_eq!(topic.turns[0].answer, "so far");
    assert!(topic.running());
    log.apply(told("late-1", 0, "what is it?", "so far, and the end", Status::Complete));
    let topic = log.btw.topic("late-1").expect("the topic");
    assert_eq!(topic.turns.len(), 1, "the record takes the place of the one the words made");
    assert_eq!(topic.opening(), "what is it?");
    assert!(!topic.running());
}

#[test]
fn an_answer_stops_at_its_bound_at_the_end_of_a_whole_letter() {
    let mut log = ChatLog::default();
    log.apply(told("a1", 0, "q", "", Status::Running));
    let word = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} ";
    for _ in 0..(btw::MOST_ANSWER / word.len() + 50) {
        log.apply(Event::BtwDelta { topic: "a1".into(), text: word.into() });
    }
    let answer = &log.btw.topic("a1").expect("topic").latest().expect("a question").answer;
    assert!(answer.len() <= btw::MOST_ANSWER, "{} bytes", answer.len());
    assert!(answer.len() > btw::MOST_ANSWER - 2 * word.len(), "it takes what fits: {} bytes", answer.len());
    assert!(answer.ends_with(' '), "cut at the end of a whole family of letters, never inside one: {:?}", &answer[answer.len().saturating_sub(24)..]);
}

/// MENDED to the new fact: the panel looks through all the topics that began after its question went (`began_after`, which was `after` and gave the first), for it takes the one that
/// has the question's words and not the first that came (`record_of` of the panel's model); the fact that a topic told before the count is never one of them is what stays.
#[test]
fn the_topics_that_began_after_a_count_are_the_ones_a_new_question_may_have_made() {
    let mut log = ChatLog::default();
    log.apply(told("old-1", 0, "first", "done", Status::Complete));
    let before = log.btw.born;
    let ids = |log: &ChatLog| log.btw.began_after(before).map(|topic| topic.id.clone()).collect::<Vec<_>>();
    assert!(ids(&log).is_empty(), "nothing began since");
    log.apply(told("new-2", 0, "second", "", Status::Running));
    assert_eq!(ids(&log), ["new-2"]);
    // The topic that was told before the count is never the answer to a question asked after it, even when it is told again.
    log.apply(told("old-1", 0, "first", "done", Status::Complete));
    assert_eq!(ids(&log), ["new-2"]);
    log.apply(told("new-3", 0, "third", "", Status::Running));
    assert_eq!(ids(&log), ["new-2", "new-3"], "in the order they began");
}

#[test]
fn a_question_is_the_one_a_record_has_by_its_words_however_the_spaces_lie_and_by_nothing_else() {
    assert!(btw::same_question("which file starts it?", "which file starts it?"));
    assert!(btw::same_question("  which file\tstarts   it?\n", "which file starts it?"), "the spaces and the line breaks between the words are no part of the question");
    assert!(btw::same_question("one\r\ntwo", "one\ntwo"), "a line break as a terminal writes it is the line break of the record");
    assert!(btw::same_question("a\u{202e}b", "ab"), "what turns a line round was taken out of the question that omp kept, so it is taken out of the one that was typed");
    assert!(!btw::same_question("which file starts it?", "which file starts the tests?"));
    assert!(!btw::same_question("which file starts it?", ""), "a topic that was made by the words of an answer, before its record, has no question yet and is nobody's");
    assert!(!btw::same_question("which file", "which file starts it?"), "a part of a question is not the question");
    let long = "x ".repeat(btw::MOST_QUESTION);
    let kept = btw::clean(long.trim(), btw::MOST_QUESTION);
    assert!(btw::same_question(&long, &kept), "a question that was cut by the engine is the cut question that omp kept");
}

#[test]
fn the_log_keeps_the_newest_topics_and_never_drops_one_that_is_at_work() {
    let mut log = ChatLog::default();
    log.apply(told("busy-0", 0, "still going", "", Status::Running));
    for n in 1..=btw::MOST_TOPICS + 5 {
        log.apply(told(&format!("t{n}"), 0, "q", "a", Status::Complete));
    }
    assert_eq!(log.btw.topics.len(), btw::MOST_TOPICS);
    assert!(log.btw.topic("busy-0").is_some(), "the topic at work stays");
    assert!(log.btw.topic("t1").is_none(), "the oldest that was over went");
    assert!(log.btw.topic(&format!("t{}", btw::MOST_TOPICS + 5)).is_some(), "the newest is there");
}

#[test]
fn only_the_newest_questions_of_a_topic_are_kept() {
    let mut log = ChatLog::default();
    for n in 0..btw::MOST_TURNS + 3 {
        log.apply(told("long-1", n, &format!("q{n}"), "a", Status::Complete));
    }
    let topic = log.btw.topic("long-1").expect("topic");
    assert_eq!(topic.turns.len(), btw::MOST_TURNS);
    assert_eq!(topic.turns.last().map(|turn| turn.n), Some(btw::MOST_TURNS + 2));
    assert_eq!(topic.turns.first().map(|turn| turn.n), Some(3));
}

#[test]
fn the_list_and_the_refusal_are_told_with_a_count_that_moves() {
    let mut log = ChatLog::default();
    assert!(log.btw.history.is_none() && log.btw.refused.is_none());
    log.apply(Event::BtwHistory { order: vec!["b".into(), "a".into()], why: None, lasting: false });
    log.apply(Event::BtwHistory { order: vec!["b".into()], why: Some("Unknown command: get_btw_history".into()), lasting: false });
    let listed = log.btw.history.clone().expect("told");
    assert_eq!((listed.seq, listed.order.as_slice(), listed.why.as_deref(), listed.lasting), (2, &["b".to_string()][..], Some("Unknown command: get_btw_history"), false));
    // A list that says by its own word that the Thread has no side questions keeps the word, whatever the sentence is.
    log.apply(Event::BtwHistory { order: Vec::new(), why: Some("in another language".into()), lasting: true });
    assert_eq!(log.btw.history.as_ref().map(|told| (told.seq, told.lasting)), Some((3, true)));
    log.apply(Event::BtwRefused { topic: None, why: "Unknown command: btw".into(), lasting: false });
    log.apply(Event::BtwRefused { topic: Some("a".into()), why: "no such topic".into(), lasting: false });
    let refused = log.btw.refused.clone().expect("told");
    assert_eq!((refused.seq, refused.topic.as_deref(), refused.why.as_str()), (2, Some("a"), "no such topic"));
    assert!(!refused.lasting, "a refusal that does not say it lasts is one that may be asked again");
}

#[test]
fn a_refusal_that_lasts_is_kept_as_one_and_the_next_that_does_not_takes_its_place() {
    let mut log = ChatLog::default();
    log.apply(Event::BtwRefused { topic: None, why: "no side questions".into(), lasting: true });
    let refused = log.btw.refused.clone().expect("told");
    assert_eq!((refused.seq, refused.lasting), (1, true));
    log.apply(Event::BtwRefused { topic: None, why: "rate limited".into(), lasting: false });
    let refused = log.btw.refused.clone().expect("told");
    assert_eq!((refused.seq, refused.lasting), (2, false), "a program that began anew and refused for another reason is not told as one that has none");
}

#[test]
fn the_word_that_a_refusal_lasts_is_on_the_wire_only_when_it_does_and_an_older_wire_reads_as_no() {
    let plain = serde_json::to_value(Event::BtwRefused { topic: None, why: "w".into(), lasting: false }).expect("an event is JSON");
    assert_eq!(plain, serde_json::json!({"t": "btw_refused", "why": "w"}), "the wire of a refusal that may be asked again is what it was");
    let lasting = serde_json::to_value(Event::BtwRefused { topic: None, why: "w".into(), lasting: true }).expect("an event is JSON");
    assert_eq!(lasting, serde_json::json!({"t": "btw_refused", "why": "w", "lasting": true}));
    let older: Event = serde_json::from_value(plain).expect("an older program's word reads");
    assert_eq!(older, Event::BtwRefused { topic: None, why: "w".into(), lasting: false });
    let newer: Event = serde_json::from_value(lasting).expect("it reads back");
    assert_eq!(newer, Event::BtwRefused { topic: None, why: "w".into(), lasting: true });
}

#[test]
fn an_id_is_omps_pattern_and_nothing_else_is_ever_sent() {
    for good in ["a", "0", "a1b2", "ab-cd_ef", &"x".repeat(btw::MOST_ID)] {
        assert!(btw::is_id(good), "{good} is an id");
    }
    for bad in ["", "-a", "_a", "a b", "a/b", "a.b", "a\"b", "a\nb", "\u{e9}a", &"x".repeat(btw::MOST_ID + 1)] {
        assert!(!btw::is_id(bad), "{bad:?} is none");
    }
}

#[test]
fn the_words_of_omp_keep_their_lines_and_lose_what_would_turn_them_round_or_move_the_cursor() {
    assert_eq!(btw::clean("one\r\ntwo\tthree\u{1b}[31mred", 100), "one\ntwo\tthree [31mred");
    assert_eq!(btw::clean("a\u{202e}b\u{2066}c", 100), "abc", "what turns a line round goes");
    let cut = btw::clean(&"\u{e9}".repeat(100), 21);
    assert!(cut.len() <= 21, "{} bytes", cut.len());
    assert!(cut.ends_with('\u{2026}'), "a cut says that it was one");
    assert_eq!(btw::clean("short", 100), "short");
    assert_eq!(btw::Status::named("complete"), Some(Status::Complete));
    assert_eq!(btw::Status::named("interrupted"), Some(Status::Interrupted));
    assert_eq!(btw::Status::named("Complete"), None, "omp's words are lower case, and a word that is not one of the five is none");
}

#[test]
fn the_events_and_inputs_are_words_on_the_wire_that_an_older_window_lets_go_of() {
    let event = told("a1", 1, "and then?", "it stops", Status::Cancelled);
    let json = serde_json::to_string(&event).expect("JSON");
    assert!(json.starts_with(r#"{"t":"btw_turn","topic":"a1","turn":1,"#), "{json}");
    assert!(json.contains(r#""status":"cancelled""#), "{json}");
    assert!(!json.contains("why"), "a turn that did not fail says no why: {json}");
    assert_eq!(serde_json::from_str::<Event>(&json).expect("read back"), event);
    // A window that does not know the word reads none of it: serde fails the tag, and the window drops the line (`Next::Skip`'s way for an unknown event).
    #[derive(serde::Deserialize, Debug)]
    #[serde(tag = "t", rename_all = "snake_case")]
    enum Older {
        Reset,
    }
    assert!(serde_json::from_str::<Older>(&json).is_err());

    for input in [
        Input::Btw { question: "which file starts it?".into(), topic: None },
        Input::Btw { question: "and the tests?".into(), topic: Some("a1".into()) },
        Input::BtwCancel { topic: None },
        Input::BtwCancel { topic: Some("a1".into()) },
        Input::ReadBtw,
    ] {
        let line = input_json(&input);
        assert_eq!(input_of(&line), Some(input.clone()), "{line}");
        assert!(!too_long_to_say(&input), "the longest question that is sent fits one command");
    }
    assert_eq!(input_json(&Input::Btw { question: "q".into(), topic: None }), r#"{"t":"btw","question":"q"}"#, "no topic is no field");
    let longest = Input::Btw { question: "q".repeat(btw::MOST_QUESTION), topic: Some("x".repeat(btw::MOST_ID)) };
    assert!(!too_long_to_say(&longest), "the bound of a question is under what one command holds");
}

#[test]
fn the_longest_turn_that_is_told_is_an_event_a_window_takes() {
    // Every letter of the answer that needs escaping counts twice in the JSON; the bound is for the worst of them.
    let event = Event::BtwTurn {
        topic: "x".repeat(btw::MOST_ID),
        turn: btw::MOST_TURNS,
        question: "\"".repeat(btw::MOST_QUESTION),
        answer: "\"".repeat(btw::MOST_ANSWER),
        status: Status::Error,
        why: Some("w".repeat(btw::MOST_WHY)),
        at: Some(u64::MAX),
    };
    let json = serde_json::to_string(&event).expect("JSON");
    assert!(json.len() < crate::osc::REPORT_LIMIT, "{} bytes of JSON against {}", json.len(), crate::osc::REPORT_LIMIT);
}
