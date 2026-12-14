//! What the card of a helper opens to in the Thread, as one strip (`subagent_card::strip_of`): the last of its calls, with what the helper said from the first of them on, and its answer; where the
//! strip leaves calls out it counts them, and where it shows only the last lines of the answer it says how many (`earlier_words`, `cut_words`). A helper that is done, one at work and one whose
//! answer is cut, as data. None of it is about how the strip looks.

use super::*;
use crate::chat::{ChatLog, Detail, Event, HELPER_TEXT, Item};
use crate::chat_tools::Tree;
use crate::testkit::small::{log_of, user};
use subagent_card::{STRIP_CALLS, STRIP_LINES, Strip, cut_words, earlier_words, split_steps, strip_of};

fn began(id: &str, kind: &str, title: &str, parent: Option<&str>) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: parent.map(str::to_string), agent: None, args: None }
}

fn ended(id: &str, title: &str, details: Vec<Detail>) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details, stopped: false }
}

fn lines(count: usize) -> Vec<Detail> {
    (1..=count).map(|n| Detail::Output(format!("answer line {n}"))).collect()
}

/// A helper's card, and under it `calls` calls that came one after the other; after each call named in `said_after` the helper said something. When `answer` is given the helper ended with it.
fn helper(calls: usize, said_after: &[usize], answer: Option<Vec<Detail>>) -> ChatLog {
    let mut told = vec![user("look at it"), Event::Started, began("h", "subagent", "Map the callers", None)];
    for n in 1..=calls {
        let (id, title) = (format!("c{n}"), format!("Read src/file{n}.rs"));
        told.push(began(&id, "read", &title, Some("h")));
        told.push(ended(&id, &title, Vec::new()));
        if said_after.contains(&n) {
            let words = format!("w{n}");
            told.push(began(&words, HELPER_TEXT, "", Some("h")));
            told.push(ended(&words, "", vec![Detail::Output(format!("I read file {n}."))]));
        }
    }
    told.extend(answer.map(|details| ended("h", "Map the callers", details)));
    log_of(told)
}

/// The strip of the card named `h`, as the card of the Thread reads it.
fn strip_for(log: &ChatLog, why: Option<&str>) -> Strip {
    let tree = Tree::of(&log.items);
    let at = log.items.iter().position(|item| matches!(item, Item::Tool(tool) if tool.id == "h")).expect("the card");
    let (_, rest) = split_steps(&log.items, tree.steps(at));
    let Item::Tool(card) = &log.items[at] else { unreachable!() };
    strip_of(&log.items, &rest, rows::lines_of(&card.details), why)
}

/// The ids of the rows of a strip, in order.
fn ids(log: &ChatLog, strip: &Strip) -> Vec<String> {
    strip.steps.iter().map(|at| if let Item::Tool(tool) = &log.items[*at] { tool.id.clone() } else { String::new() }).collect()
}

#[test]
fn a_helper_that_is_done_shows_all_of_its_calls_and_all_of_its_answer_and_says_nothing_of_a_cut() {
    let log = helper(3, &[2], Some(lines(3)));
    let strip = strip_for(&log, None);
    assert_eq!(ids(&log, &strip), ["c1", "c2", "w2", "c3"], "its calls and what it said, as they came");
    assert_eq!((strip.earlier, strip.answer_cut), (0, None));
    assert_eq!(strip.answer, lines(3));
    // The most that the strip holds is shown whole as well.
    let log = helper(STRIP_CALLS, &[], Some(lines(STRIP_LINES)));
    let strip = strip_for(&log, None);
    assert_eq!((strip.steps.len(), strip.earlier, strip.answer.len(), strip.answer_cut), (STRIP_CALLS, 0, STRIP_LINES, None));
}

#[test]
fn a_helper_at_work_shows_its_last_calls_and_counts_the_calls_that_came_before_them() {
    let log = helper(STRIP_CALLS + 4, &[2, STRIP_CALLS + 3], None);
    let strip = strip_for(&log, None);
    let shown = ids(&log, &strip);
    assert_eq!(strip.earlier, 4, "four calls came before the last ten");
    assert_eq!(shown.iter().filter(|id| id.starts_with('c')).count(), STRIP_CALLS);
    assert_eq!((shown.first().map(String::as_str), shown.last().map(String::as_str)), (Some("c5"), Some("c14")), "the last calls, the last of them last");
    assert!(shown.contains(&format!("w{}", STRIP_CALLS + 3)), "what it said after a call that is shown is shown");
    assert!(!shown.contains(&"w2".to_string()), "what it said before the first call that is shown is in its side view: {shown:?}");
    assert!(strip.answer.is_empty() && strip.answer_cut.is_none(), "it has not answered");
    // A helper that has made no call yet has nothing but its head and the word that it works.
    let none = strip_for(&helper(0, &[], None), None);
    assert_eq!((none.steps.len(), none.earlier, none.answer.len()), (0, 0, 0));
}

#[test]
fn an_answer_of_more_lines_than_the_strip_holds_shows_its_last_lines_and_says_how_many() {
    let log = helper(2, &[], Some(lines(30)));
    let strip = strip_for(&log, None);
    assert_eq!(strip.answer_cut, Some(STRIP_LINES));
    assert_eq!(strip.answer, lines(30)[30 - STRIP_LINES..], "the last lines, in order");
    // One line more than it holds is a cut; the lines that it holds are not.
    let one_more = strip_for(&helper(1, &[], Some(lines(STRIP_LINES + 1))), None);
    assert_eq!((one_more.answer.len(), one_more.answer_cut), (STRIP_LINES, Some(STRIP_LINES)));
    assert_eq!(one_more.answer.first(), Some(&Detail::Output("answer line 2".into())));
    // What the strip says is how many lines it shows and how many calls it left out.
    assert!(cut_words(STRIP_LINES).contains(&STRIP_LINES.to_string()), "{}", cut_words(STRIP_LINES));
    assert!(earlier_words(4).contains('4'), "{}", earlier_words(4));
}

#[test]
fn an_answer_that_was_kept_as_its_first_lines_and_its_last_shows_the_last_ones_and_says_how_many() {
    // The first six lines of a long answer and its last ten, with the mark of the four that were left out: the strip draws the ten and not the six before the mark.
    let mut kept = lines(6);
    kept.push(Detail::Left(4));
    kept.extend((11..=20).map(|n| Detail::Output(format!("answer line {n}"))));
    let strip = strip_for(&helper(1, &[], Some(kept)), None);
    assert_eq!(strip.answer.len(), 10, "the lines after the mark");
    assert_eq!(strip.answer.first(), Some(&Detail::Output("answer line 11".into())));
    assert_eq!(strip.answer_cut, Some(10), "what it says is how many lines it shows");
    // More after the mark than the strip holds: the last of them.
    let mut kept = lines(2);
    kept.push(Detail::Left(50));
    kept.extend(lines(30));
    let strip = strip_for(&helper(1, &[], Some(kept)), None);
    assert_eq!((strip.answer.len(), strip.answer_cut), (STRIP_LINES, Some(STRIP_LINES)));
    assert_eq!(strip.answer, lines(30)[30 - STRIP_LINES..]);
    // A mark with nothing after it leaves nothing to say it of.
    let mut kept = lines(3);
    kept.push(Detail::Left(9));
    let strip = strip_for(&helper(1, &[], Some(kept)), None);
    assert_eq!((strip.answer.len(), strip.answer_cut), (0, None));
}

#[test]
fn a_helper_that_failed_says_why_in_its_head_and_the_strip_does_not_say_it_again() {
    let why = |lines: &[Detail]| rich::why_of(lines);
    let one = vec![Detail::Output("The benchmarks could not start: no such file benches/old.rs".into())];
    let log = helper(1, &[], Some(one.clone()));
    let strip = strip_for(&log, why(&one).as_deref());
    assert!(strip.answer.is_empty(), "the head has said it: {:?}", strip.answer);
    assert_eq!(strip.steps.len(), 1, "its call is still there");
    // More than the reason is shown, all of it.
    let two = vec![one[0].clone(), Detail::Output("Run `git restore benches` and try again.".into())];
    let strip = strip_for(&helper(1, &[], Some(two.clone())), why(&two).as_deref());
    assert_eq!(strip.answer, two);
    // A reason that the head cut short is not said whole there: the answer holds the rest of it.
    let long = vec![Detail::Output(format!("It failed: {}", "very long reason ".repeat(12)))];
    let strip = strip_for(&helper(1, &[], Some(long.clone())), why(&long).as_deref());
    assert_eq!(strip.answer, long);
    // A helper that did not fail has no reason, and its one line is its answer.
    let strip = strip_for(&helper(1, &[], Some(one.clone())), None);
    assert_eq!(strip.answer, one);
}

#[test]
fn the_line_under_the_title_of_a_helper_at_work_is_left_to_the_strip_only_where_it_says_no_word_of_the_agents_own() {
    use subagent_card::{Phase, says_nothing};
    // At work with no word of its own: the line says the call that is at work, or that there is none yet, which the open strip shows.
    assert!(says_nothing(Phase::Working, None));
    assert!(says_nothing(Phase::Working, Some("  \n")), "words that hold nothing say nothing");
    // What the agent says it is at is no call of the strip's: the line stays.
    assert!(!says_nothing(Phase::Working, Some("Planning the move")));
    // A helper that waits, is done, failed or was stopped says how it stands, which the strip does not.
    for phase in [Phase::Waiting, Phase::Done, Phase::Failed, Phase::Stopped, Phase::Unreadable] {
        assert!(!says_nothing(phase, None), "{phase:?}");
    }
}
