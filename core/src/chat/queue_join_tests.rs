//! What the window keeps of the program's names for the lines that wait (`Event::QueueFacts`), and how it takes the program's combining and splitting (`Event::QueueReplaced`): a row has a name
//! only where the facts are the facts of THESE rows, whatever the lines say and whatever place they are in, and a change that does not fit the rows is not made.

use super::queue_join::{line_sum, QueueFact, Why, Words, MOST_FACTS};
use super::*;

fn say(log: &mut ChatLog, text: &str, files: &[&str]) {
    log.apply(Event::User { text: text.into(), queued: true, files: files.iter().map(|file| file.to_string()).collect() });
}

fn waiting(lines: &[(&str, &[&str])]) -> ChatLog {
    let mut log = ChatLog::default();
    for (text, files) in lines {
        say(&mut log, text, files);
    }
    log
}

fn fact_of(id: u64, text: &str, files: &[&str]) -> QueueFact {
    QueueFact { id, sum: line_sum(text, &files.iter().map(|file| file.to_string()).collect::<Vec<_>>()), parts: 0, edited: false }
}

fn told(log: &mut ChatLog, facts: &[QueueFact]) {
    log.apply(Event::QueueFacts { lines: facts.to_vec(), total: facts.len() });
}

fn words(log: &ChatLog) -> Vec<String> {
    log.items.iter().filter_map(|item| if let Item::User { text, queued: true, .. } = item { Some(text.clone()) } else { None }).collect()
}

fn ids(log: &ChatLog) -> Vec<Option<u64>> {
    log.queue_facts_by_row().into_iter().map(|fact| fact.map(|fact| fact.id)).collect()
}

#[test]
fn the_asks_and_the_answers_are_one_json_line_each_and_the_defaults_are_left_out() {
    let join = Input::QueueJoin { ids: vec![4, 5] };
    assert_eq!(serde_json::to_string(&join).unwrap(), r#"{"t":"queue_join","ids":[4,5]}"#);
    assert_eq!(serde_json::to_string(&Input::QueueSplit { id: 9, discard: false }).unwrap(), r#"{"t":"queue_split","id":9}"#);
    assert_eq!(serde_json::from_str::<Input>(r#"{"t":"queue_split","id":9,"discard":true}"#).unwrap(), Input::QueueSplit { id: 9, discard: true });
    let again = Input::SayAgain { text: "x".into(), files: Vec::new(), was: 3 };
    assert_eq!(serde_json::to_string(&again).unwrap(), r#"{"t":"say_again","text":"x","was":3}"#);
    let refused = Event::QueueRefused { split: false, why: Why::TooManyFiles, id: 0 };
    assert_eq!(serde_json::to_string(&refused).unwrap(), r#"{"t":"queue_refused","split":false,"why":"too_many_files","id":0}"#);
    let plain = QueueFact { id: 7, sum: 1, parts: 0, edited: false };
    assert_eq!(serde_json::to_string(&plain).unwrap(), r#"{"id":7,"sum":1}"#, "a message that is no combination says nothing of parts");
    let combined = QueueFact { id: 8, sum: 2, parts: 3, edited: true };
    assert_eq!(serde_json::from_str::<QueueFact>(&serde_json::to_string(&combined).unwrap()).unwrap(), combined);
    let replaced = Event::QueueReplaced { at: 1, count: 2, with: vec![Words { text: "a\n\nb".into(), files: vec!["/t/a.png".into()] }] };
    assert_eq!(serde_json::from_str::<Event>(&serde_json::to_string(&replaced).unwrap()).unwrap(), replaced);
}

#[test]
fn a_row_has_a_name_where_the_facts_are_those_of_the_rows_and_none_where_they_are_not() {
    let mut log = waiting(&[("one", &[]), ("two", &["/t/a.png"])]);
    assert_eq!(ids(&log), [None, None], "no facts told: no row is picked by a name");
    told(&mut log, &[fact_of(11, "one", &[]), fact_of(12, "two", &["/t/a.png"])]);
    assert_eq!(ids(&log), [Some(11), Some(12)]);
    // A row of other words in the place of one that the facts name (a move that the window made before the program said so) is a row with no name, and so is every other.
    told(&mut log, &[fact_of(11, "two", &["/t/a.png"]), fact_of(12, "one", &[])]);
    assert_eq!(ids(&log), [None, None], "the facts are of the rows in another order: all or none");
    told(&mut log, &[fact_of(11, "one", &[]), fact_of(12, "two", &[])]);
    assert_eq!(ids(&log), [None, None], "a file that the row has and the fact has not");
}

#[test]
fn facts_of_more_or_fewer_lines_than_the_rows_name_none() {
    let mut log = waiting(&[("one", &[]), ("two", &[])]);
    log.apply(Event::QueueFacts { lines: vec![fact_of(1, "one", &[]), fact_of(2, "two", &[])], total: 3 });
    assert_eq!(ids(&log), [None, None], "the program holds a line that the window has no row for");
    log.apply(Event::QueueFacts { lines: vec![fact_of(1, "one", &[])], total: 2 });
    assert_eq!(ids(&log), [None, None], "a fact is missing for a row");
}

#[test]
fn two_lines_that_say_the_same_words_have_their_own_names_in_their_own_places() {
    let mut log = waiting(&[("same", &[]), ("same", &[]), ("same", &["/t/a.png"])]);
    told(&mut log, &[fact_of(31, "same", &[]), fact_of(32, "same", &[]), fact_of(33, "same", &["/t/a.png"])]);
    assert_eq!(ids(&log), [Some(31), Some(32), Some(33)]);
}

#[test]
fn words_of_any_script_and_the_same_file_name_in_two_folders_sum_to_their_own_numbers() {
    let a = line_sum("привет \u{1f600} e\u{301}", &["/one/note.txt".to_string()]);
    let b = line_sum("привет \u{1f600} \u{e9}", &["/one/note.txt".to_string()]);
    assert_ne!(a, b, "a letter and the same letter made of two marks are not one text");
    assert_ne!(line_sum("x", &["/one/note.txt".to_string()]), line_sum("x", &["/two/note.txt".to_string()]), "the same file name in another folder is another file");
    assert_ne!(line_sum("ab", &[]), line_sum("a", &["b".to_string()]), "a file is not part of the words");
    let mut log = waiting(&[("привет \u{1f600}", &["/one/note.txt"]), ("日本語", &[])]);
    told(&mut log, &[fact_of(1, "привет \u{1f600}", &["/one/note.txt"]), fact_of(2, "日本語", &[])]);
    assert_eq!(ids(&log), [Some(1), Some(2)]);
}

#[test]
fn only_the_first_lines_are_named_and_the_rest_have_none() {
    let mut log = ChatLog::default();
    let texts: Vec<String> = (0..MOST_FACTS + 3).map(|n| format!("line {n}")).collect();
    for text in &texts {
        say(&mut log, text, &[]);
    }
    let facts: Vec<QueueFact> = texts.iter().take(MOST_FACTS).enumerate().map(|(n, text)| fact_of(n as u64 + 1, text, &[])).collect();
    log.apply(Event::QueueFacts { lines: facts, total: texts.len() });
    let named = ids(&log);
    assert_eq!(named.len(), texts.len());
    assert!(named.iter().take(MOST_FACTS).all(Option::is_some));
    assert!(named.iter().skip(MOST_FACTS).all(Option::is_none));
}

#[test]
fn two_lines_become_one_in_the_place_of_the_first_and_the_lines_around_stay() {
    let mut log = waiting(&[("one", &[]), ("two", &["/t/a.png"]), ("three", &[]), ("four", &[])]);
    log.apply(Event::QueueReplaced { at: 1, count: 2, with: vec![Words { text: "two\n\nthree".into(), files: vec!["/t/a.png".into()] }] });
    assert_eq!(words(&log), ["one", "two\n\nthree", "four"]);
    let Some(Item::User { files, queued: true, .. }) = log.items.get(1) else { panic!("the combination is a waiting row") };
    assert_eq!(files, &["/t/a.png".to_string()]);
}

#[test]
fn a_combination_is_split_into_the_rows_it_was_made_of_in_its_place() {
    let mut log = waiting(&[("one", &[]), ("two\n\nthree", &["/t/a.png"]), ("four", &[])]);
    log.apply(Event::QueueReplaced { at: 1, count: 1, with: vec![Words { text: "two".into(), files: vec!["/t/a.png".into()] }, Words { text: "three".into(), files: Vec::new() }] });
    assert_eq!(words(&log), ["one", "two", "three", "four"]);
}

#[test]
fn a_change_that_does_not_fit_the_rows_that_wait_is_not_made() {
    let mut log = waiting(&[("one", &[]), ("two", &[])]);
    log.apply(Event::QueueReplaced { at: 1, count: 2, with: vec![Words { text: "x".into(), files: Vec::new() }] });
    assert_eq!(words(&log), ["one", "two"], "past the last row");
    log.apply(Event::QueueReplaced { at: 0, count: 0, with: vec![Words { text: "x".into(), files: Vec::new() }] });
    assert_eq!(words(&log), ["one", "two"], "nothing to replace");
    // A row that is no message of the queue stands between two that wait: they are not next to each other as rows.
    let mut log = waiting(&[("one", &[]), ("two", &[])]);
    log.items.insert(1, Item::Note { text: "between".into(), bad: false });
    log.apply(Event::QueueReplaced { at: 0, count: 2, with: vec![Words { text: "x".into(), files: Vec::new() }] });
    assert_eq!(words(&log), ["one", "two"]);
}

#[test]
fn what_the_window_told_meanwhile_is_counted_from_the_places_as_they_are_after_the_change() {
    let mut log = waiting(&[("one", &[]), ("two", &[]), ("three", &[]), ("four", &[])]);
    // The window took back the last line and swapped the last two before it heard of the combination of the first two.
    log.spent(ChatLog::UNQUEUE_TAG + 3);
    assert_eq!(words(&log), ["one", "two", "three"]);
    assert_eq!(log.optimistic_unqueues, [3]);
    log.apply(Event::QueueReplaced { at: 0, count: 2, with: vec![Words { text: "one\n\ntwo".into(), files: Vec::new() }] });
    assert_eq!(words(&log), ["one\n\ntwo", "three"]);
    assert_eq!(log.optimistic_unqueues, [2], "one line fewer before it: the echo of the taking back names the place it has now");
    // A split puts lines in: the places after it move the other way.
    log.apply(Event::QueueReplaced { at: 0, count: 1, with: vec![Words { text: "one".into(), files: Vec::new() }, Words { text: "two".into(), files: Vec::new() }] });
    assert_eq!(words(&log), ["one", "two", "three"]);
    assert_eq!(log.optimistic_unqueues, [3]);
}

#[test]
fn a_refusal_is_kept_with_the_number_of_its_telling_and_a_later_one_has_a_later_number() {
    let mut log = waiting(&[("one", &[])]);
    assert_eq!(log.queue_refusal(), None);
    log.apply(Event::QueueRefused { split: false, why: Why::Apart, id: 0 });
    let (first, split, why, id) = log.queue_refusal().expect("the refusal is kept");
    assert_eq!((split, why, id), (false, Why::Apart, 0));
    log.apply(Event::QueueRefused { split: true, why: Why::Edited, id: 5 });
    let (second, split, why, id) = log.queue_refusal().expect("and the next");
    assert!(second > first, "a window that said the first says the second");
    assert_eq!((split, why, id), (true, Why::Edited, 5));
}
