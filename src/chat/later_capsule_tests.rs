//! The capsule of a question that the agent asks and does not wait for, as the Thread's log keeps it (`ChatLog::later`, told by `Event::Later` and `Event::LaterGone`): what a capsule is
//! known by, the ways it goes, and what none of them may touch. Every word is told by hand to a log of its own. The engine's side is `acp/tests/air_later.rs`, and the press on the capsule
//! is read in `chat_ui/window_tests/air_rows.rs`.

use super::*;
use crate::testkit::small::{log_of, user};

fn capsule(id: u64, count: usize, title: &str) -> Event {
    Event::Later { id, count, title: title.into() }
}

fn gone(id: u64) -> Event {
    Event::LaterGone { id }
}

fn done(how: How) -> Event {
    Event::Done { how, words: String::new(), secs: 4 }
}

/// The card that the capsule `id` opens into: the engine takes the capsule away and asks the same question, under the same number, as a card that says that the agent keeps working.
fn card(id: u64) -> Event {
    Event::Ask {
        id,
        what: AskKind::Question,
        title: "Which environment?".into(),
        details: Vec::new(),
        offers: vec!["Staging".into(), "Production".into()],
        shape: Shape { later: true, step: Some((0, 2)), ..Shape::default() },
    }
}

fn answered(id: u64) -> Event {
    Event::Answered { id, label: Some("Staging".into()), ok: true }
}

/// What a program says of itself as it begins (`ready: false`) and as it is up (`ready: true`).
fn hello(ready: bool) -> Event {
    Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready, session: Some("s1".into()) }
}

/// What a Thread is told when a person has sent a message and the agent has begun its turn, and then `more`.
fn at_work(more: Vec<Event>) -> Vec<Event> {
    let mut told = vec![hello(true), user("go"), Event::Started];
    told.extend(more);
    told
}

/// What the log holds of one capsule: its number, how many questions it holds and the first of them.
fn held(id: u64, count: usize, title: &str) -> (u64, usize, String) {
    (id, count, title.to_string())
}

fn ids(log: &ChatLog) -> Vec<u64> {
    log.later.iter().map(|(id, ..)| *id).collect()
}

#[test]
fn a_capsule_is_known_by_its_number_and_told_again_it_takes_the_new_count_and_words_where_it_stood() {
    let mut log = log_of(at_work(vec![capsule(5, 2, "Which environment?"), capsule(6, 1, "Keep it reversible?")]));
    assert_eq!(log.later, vec![held(5, 2, "Which environment?"), held(6, 1, "Keep it reversible?")], "in the order that the agent asked");
    // The same number again is the same capsule: it holds what it was last told, in the place that it had, and nothing is added.
    log.apply(capsule(5, 3, "Which region?"));
    assert_eq!(log.later, vec![held(5, 3, "Which region?"), held(6, 1, "Keep it reversible?")]);
    log.apply(capsule(6, 4, ""));
    assert_eq!(log.later, vec![held(5, 3, "Which region?"), held(6, 4, "")], "the one behind it is told again the same way, and the first is as it was");
    // A number that none holds is a capsule of its own, behind the others.
    log.apply(capsule(7, 1, "Third"));
    assert_eq!(ids(&log), [5, 6, 7]);
    assert!(log.asked().is_none(), "a capsule is no question that waits");
}

#[test]
fn the_card_that_a_capsule_opens_into_has_its_number_and_a_word_that_takes_the_capsule_again_does_not_touch_the_card() {
    // The ordinary open: the capsule goes, and the question stands as a card under the number that the capsule had.
    let mut log = log_of(at_work(vec![capsule(7, 2, "Which environment?"), gone(7), card(7)]));
    let the_card = |log: &ChatLog| log.asked().map(|ask| (ask.id, ask.shape.later));
    assert!(log.later.is_empty(), "the capsule went when it was opened");
    assert_eq!(the_card(&log), Some((7, true)), "the card stands and says that the agent does not wait");
    // The word that takes the capsule away, told again (a press that was on its way, a window that heard it twice): there is nothing to take, and the card is not it.
    log.apply(gone(7));
    assert!(log.later.is_empty());
    assert_eq!(the_card(&log), Some((7, true)), "the card stays");
    // Answered, the card is over, and the capsule does not come back with the answer.
    log.apply(answered(7));
    assert!(log.asked().is_none() && log.later.is_empty());
}

#[test]
fn two_threads_that_number_their_questions_alike_keep_each_its_own_capsules() {
    let mut one = log_of(at_work(vec![capsule(7, 2, "Which environment?")]));
    let mut other = log_of(at_work(vec![capsule(7, 1, "Keep it reversible?"), capsule(8, 1, "And the region?")]));
    // What the first is told of its 7 is no word of the second's.
    one.apply(gone(7));
    assert!(one.later.is_empty());
    assert_eq!(other.later, vec![held(7, 1, "Keep it reversible?"), held(8, 1, "And the region?")]);
    other.apply(capsule(7, 3, "Changed"));
    assert!(one.later.is_empty(), "nor is what the second is told again");
    // The end of one Thread's turn leaves the other's capsules where they are.
    one.apply(capsule(7, 2, "Which environment?"));
    other.apply(done(How::Fine));
    assert_eq!(one.later, vec![held(7, 2, "Which environment?")]);
    assert!(other.later.is_empty());
}

#[test]
fn the_end_of_a_turn_and_the_taking_back_of_its_questions_leave_the_same_thread_in_either_order() {
    for how in [How::Fine, How::Stopped, How::Failed] {
        let two = || at_work(vec![capsule(7, 2, "Which environment?"), capsule(8, 1, "Keep it reversible?")]);
        // The agent takes one back, and the turn ends.
        let mut back_first = log_of(two());
        back_first.apply(gone(7));
        assert_eq!(ids(&back_first), [8], "{how:?}: only the one that was taken back goes");
        back_first.apply(done(how));
        // The turn ends, and the words that take its questions back come behind it (a bridge takes its requests back as its turn ends): they find nothing.
        let mut end_first = log_of(two());
        end_first.apply(done(how));
        assert!(end_first.later.is_empty(), "{how:?}: the end of the turn takes them all");
        end_first.apply(gone(7));
        end_first.apply(gone(8));
        for (what, log) in [("taken back first", &back_first), ("the turn ended first", &end_first)] {
            assert!(log.later.is_empty() && log.asked().is_none(), "{how:?}, {what}: nothing is left to show or to wait for");
        }
        assert_eq!(back_first.describe(), end_first.describe(), "{how:?}: the conversation reads the same whichever came first");
    }
}

#[test]
fn a_capsule_taken_away_twice_is_taken_once_and_a_new_turn_begins_with_none_of_the_last() {
    let mut log = log_of(at_work(vec![capsule(7, 2, "Which environment?"), capsule(8, 1, "Keep it reversible?")]));
    log.apply(gone(7));
    log.apply(gone(7));
    assert_eq!(log.later, vec![held(8, 1, "Keep it reversible?")], "the second word finds nothing, and takes nothing else");
    log.apply(gone(9));
    assert_eq!(ids(&log), [8], "a number that none holds takes nothing");
    // The turn ends with the other still held: the next turn begins with no capsule, and what it asks is its own.
    log.apply(done(How::Fine));
    for event in [user("again"), Event::Started] {
        log.apply(event);
    }
    assert!(log.later.is_empty(), "a capsule of the turn before is not the next turn's");
    log.apply(capsule(8, 3, "Another?"));
    assert_eq!(log.later, vec![held(8, 3, "Another?")], "told under a number that the turn before had, it is one capsule, with the words of this turn");
}

#[test]
fn a_thread_told_again_from_its_beginning_holds_only_what_the_telling_holds() {
    let telling = vec![capsule(5, 2, "Which environment?"), capsule(6, 1, "Keep it reversible?"), gone(5)];
    let live = log_of(at_work(telling.clone()));
    assert_eq!(ids(&live), [6]);
    // A window that held other capsules (and one of the same number) when its link was mended is told the Thread from its first word, and holds what the telling says.
    let mut again = log_of(at_work(vec![capsule(9, 1, "A capsule that is gone"), capsule(5, 1, "Not the same words")]));
    again.apply(Event::Reset);
    for event in at_work(telling) {
        again.apply(event);
    }
    assert_eq!(again.later, live.later);
}

#[test]
fn a_program_that_begins_again_holds_none_of_the_capsules_of_the_one_before_it() {
    // The link was cut with a capsule held and the program was run again: the window heard neither `Over` nor `Reset`, and what it hears next is the start of the new program.
    let mut log = log_of(at_work(vec![capsule(5, 2, "Which environment?")]));
    for event in [hello(false), hello(true), user("again"), Event::Started] {
        log.apply(event);
    }
    assert!(log.later.is_empty(), "the capsule of the program that was is no capsule of this one: {:?}", log.later);
    // The new program numbers its questions from the start, and the one that it asks is the capsule that a press opens.
    log.apply(capsule(2, 1, "Keep it reversible?"));
    assert_eq!(log.later, vec![held(2, 1, "Keep it reversible?")]);
    // The same number as before the start, as the new program is as likely to give it, is the one capsule that it is.
    let mut same = log_of(at_work(vec![capsule(1, 2, "Which environment?"), hello(false), hello(true), user("again"), Event::Started]));
    same.apply(capsule(1, 1, "Keep it reversible?"));
    assert_eq!(same.later, vec![held(1, 1, "Keep it reversible?")]);
}

// ---- every order of the words

/// The words that the story of a capsule is told in, by number: a capsule (the same one told again with other words, and a second), the two ways of taking one away (and a number that none holds), the
/// turn that begins and the ways it ends, the Thread told again from its beginning, the card that a capsule opens into with its answer, and a program that begins again.
const WORDS: usize = 13;

fn word(n: usize) -> Event {
    match n {
        0 => capsule(5, 2, "first"),
        1 => capsule(5, 3, "again"),
        2 => capsule(6, 1, "second"),
        3 => gone(5),
        4 => gone(6),
        5 => gone(9),
        6 => Event::Started,
        7 => done(How::Fine),
        8 => done(How::Stopped),
        9 => Event::Reset,
        10 => card(5),
        11 => answered(5),
        _ => hello(false),
    }
}

/// What the capsules are after `event`, by the rule of each word, when they were `before`.
fn rule(event: &Event, before: &[(u64, usize, String)]) -> Vec<(u64, usize, String)> {
    let mut after = before.to_vec();
    match event {
        Event::Later { id, count, title } => match after.iter().position(|(known, ..)| known == id) {
            Some(at) => after[at] = (*id, *count, title.clone()),
            None => after.push((*id, *count, title.clone())),
        },
        Event::LaterGone { id } => after.retain(|(known, ..)| known != id),
        Event::Done { .. } | Event::Reset | Event::Hello { ready: false, .. } => after.clear(),
        _ => {}
    }
    after
}

#[test]
fn every_order_of_the_words_of_a_capsule_keeps_to_the_rule_of_each_and_a_capsule_never_opens_or_closes_a_card() {
    let mut orders = 0;
    for len in 1..=4u32 {
        for n in 0..WORDS.pow(len) {
            let order: Vec<usize> = (0..len).map(|place| n / WORDS.pow(place) % WORDS).collect();
            let mut log = ChatLog::default();
            for (step, at) in order.iter().enumerate() {
                let event = word(*at);
                let before = log.later.clone();
                let card_before = log.asked().map(|ask| ask.id);
                let want = rule(&event, &before);
                let of_capsules = matches!(event, Event::Later { .. } | Event::LaterGone { .. });
                log.apply(event);
                assert_eq!(log.later, want, "the words {order:?} (numbers of `word`), after the word at {step}");
                let mut numbers = ids(&log);
                numbers.sort_unstable();
                numbers.dedup();
                assert_eq!(numbers.len(), log.later.len(), "a number is one capsule: the words {order:?}, after the word at {step}");
                if of_capsules {
                    assert_eq!(log.asked().map(|ask| ask.id), card_before, "a word of a capsule leaves the card as it was: the words {order:?}, after the word at {step}");
                }
            }
            orders += 1;
        }
    }
    assert_eq!(orders, WORDS + WORDS.pow(2) + WORDS.pow(3) + WORDS.pow(4), "every order was told");
}
