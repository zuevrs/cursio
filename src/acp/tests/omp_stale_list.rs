//! What omp lists that it holds behind its turn (`queue_update`) is a word on the messages that it was given and has named, and on no other. A list can be older than the hand-over of a message (omp answers `follow_up`
//! in an order of its own, and may list what it held before it has read the message), and a message that omp does not queue (a command of its own, or one that an extension handled) is named by no list at all. Neither
//! began, so neither is shown as begun, written away from the file that a Thread that is closed is brought back from, or left out of what a Stop takes back out of omp, and each goes once. Only a message that omp has
//! named and then no longer lists was taken up by it, and so was one that omp lists under other words than were said (a template is listed as its body). Stand-in frames only: no omp runs.

use super::dialect_helpers::{ends_turn, say};
use super::*;

/// A Thread of omp over its own protocol whose first turn (`go`) is at work, and the window that watches it from the start.
fn omp_at_work() -> (Talk, chat::ChatLog) {
    let mut talk = Talk::new(Options { omp_rpc: true, prompt: Some("go".into()), ..chatty() });
    talk.up();
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
    let mut log = chat::ChatLog::default();
    drawn(&mut talk, &mut log);
    (talk, log)
}

/// What omp says that it holds behind its turn (`queue_update`, as the bridge makes it of omp's frame): the follow-ups that it has queued.
fn omp_holds(talk: &mut Talk, follow_up: &[&str]) {
    talk.update(json!({"sessionUpdate": "queue_update", "steering": [], "followUp": follow_up}));
}

/// The rows of the person's words in the Thread, in order (the words that the Thread was begun with left out): the words, and `(waits)` after the rows that still wait for their turn.
fn rows(log: &chat::ChatLog) -> Vec<String> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { text, queued, .. } if text != "go" => Some(if *queued { format!("{text} (waits)") } else { text.clone() }),
            _ => None,
        })
        .collect()
}

/// What the window that watches is told since it last looked, and the rows that it draws of it.
fn drawn(talk: &mut Talk, log: &mut chat::ChatLog) -> Vec<String> {
    for event in talk.heard() {
        log.apply(event);
    }
    rows(log)
}

/// The words that a Stop gave back to the field, in the order they were given.
fn given_back(log: &chat::ChatLog) -> Vec<String> {
    log.dropped_queue.iter().flat_map(|(_, held)| held.iter().map(|message| message.text.clone())).collect()
}

/// A window that comes now (one of another computer, or one that came back) is told what the Thread kept for it, and draws what the window that watched draws, while the agent is asked nothing for it.
fn late_window_draws_the_same(talk: &mut Talk, log: &mut chat::ChatLog, step: &str) {
    let watched = drawn(talk, log);
    let asked = talk.sent.len();
    talk.says(chat::Input::Resend);
    let mut newcomer = chat::ChatLog::default();
    for event in talk.heard() {
        newcomer.apply(event);
    }
    assert_eq!(rows(&newcomer), watched, "{step}: the window that comes late draws the rows of the one that watched");
    assert_eq!(talk.sent.len(), asked, "{step}: nothing is said to omp for a window that comes: {:?}", talk.sent_methods());
}

/// The person says a message in a turn that is at work, and omp lists none: the list is older than the hand-over, and the message is no more taken up than it was before it. It stays in the queue and in its row, the
/// list that names it shows it once (no twin waits behind it), and the list that comes after, without it, is the word that omp took it up: it is told as begun, once, and nothing is sent for it when the turn ends.
#[test]
fn a_list_of_omp_that_is_older_than_the_hand_over_takes_nothing_and_the_message_shows_once_and_is_never_sent() {
    let (mut talk, mut log) = omp_at_work();
    say(&mut talk, "A");
    assert_eq!(drawn(&mut talk, &mut log), ["A (waits)"]);
    omp_holds(&mut talk, &[]);
    assert_eq!(talk.engine.queued_words(), ["A"], "a list of none that omp made before it was given the message takes nothing away");
    assert_eq!(drawn(&mut talk, &mut log), ["A (waits)"], "and its row waits still");
    omp_holds(&mut talk, &["A"]);
    assert_eq!(talk.engine.queued_words(), ["A"], "the list that names it holds it once: no second message waits behind it");
    assert_eq!(drawn(&mut talk, &mut log), ["A (waits)"], "and no second row is shown");
    omp_holds(&mut talk, &[]);
    assert!(talk.engine.queued_words().is_empty(), "omp took it up, and that is what the list that no longer names it says");
    assert_eq!(drawn(&mut talk, &mut log), ["A"], "it stands, once");
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["go"], "nothing is sent for what omp took up: {:?}", talk.sent_methods());
    assert_eq!(drawn(&mut talk, &mut log), ["A"]);
}

/// Two messages are said in a turn that is at work, and omp queues only the second (the first is a command of its own, or one that an extension handled: omp is given it and does not queue it). The list that names the
/// second says nothing of the first, nor does the list that no longer names it: the second was taken up and is told as begun where it stood, and the first waits behind the turn, goes once when the turn ends, and
/// is not lost.
#[test]
fn a_message_that_omp_never_queued_is_not_taken_away_by_the_lists_that_name_the_others_and_goes_once_when_the_turn_ends() {
    let (mut talk, mut log) = omp_at_work();
    say(&mut talk, "A");
    say(&mut talk, "B");
    omp_holds(&mut talk, &["B"]);
    assert_eq!(talk.engine.queued_words(), ["A", "B"], "omp holds the second, and the first is not what it lists");
    assert_eq!(drawn(&mut talk, &mut log), ["A (waits)", "B (waits)"]);
    omp_holds(&mut talk, &[]);
    assert_eq!(talk.engine.queued_words(), ["A"], "only what omp named and then no longer lists was taken up");
    assert_eq!(drawn(&mut talk, &mut log), ["B", "A (waits)"], "the row that begins is the one that omp took up");
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["go", "A"], "the first goes when the turn ends: {:?}", talk.sent_methods());
    assert_eq!(drawn(&mut talk, &mut log), ["B", "A"]);
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["go", "A"], "and goes once: {:?}", talk.sent_methods());
    assert!(talk.engine.queued_words().is_empty());
}

/// A list that was older than the hand-over leaves the message with the Thread, so a Stop that comes after it takes the message out of omp's own queue (omp's abort leaves what it holds there to begin a run of its own
/// once the stopped one has settled) and gives it back to the field, once.
#[test]
fn a_stop_after_a_list_that_was_older_than_the_hand_over_takes_the_message_out_of_omp_and_gives_it_back_once() {
    let (mut talk, mut log) = omp_at_work();
    say(&mut talk, "A");
    omp_holds(&mut talk, &[]);
    let from = talk.sent.len();
    talk.says(chat::Input::Cancel);
    drawn(&mut talk, &mut log);
    let removed = talk.sent[from..].iter().filter(|line| line["method"] == "omp/remove_queued_message" && line["params"]["message"] == "A").count();
    assert_eq!(removed, 1, "omp is told to drop its copy, once: {:?}", talk.sent_methods());
    assert_eq!(given_back(&log), ["A"], "the words are back in the field, once: {:?}", log.dropped_queue);
}

/// A list that holds words that no message of the Thread has is what omp says of a message that it holds under other words than were said (a prompt template is listed as its body): the message that omp was given and has
/// not named was taken up with it, so it is told as begun, and the words that omp holds are waiting once and then taken up in their turn. Nothing is sent when the turn ends: omp ran it.
#[test]
fn a_message_that_omp_lists_in_other_words_than_were_said_is_taken_up_and_is_not_sent_again() {
    let (mut talk, mut log) = omp_at_work();
    say(&mut talk, "review the patch");
    omp_holds(&mut talk, &["Review the patch for mistakes and for style"]);
    let shown = drawn(&mut talk, &mut log);
    assert_eq!(shown[0], "review the patch", "the message that was said began, for omp holds it under other words: {shown:?}");
    omp_holds(&mut talk, &[]);
    assert!(talk.engine.queued_words().is_empty(), "omp took up what it listed: {:?}", talk.engine.queued_words());
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["go"], "nothing is sent for what omp ran: {:?}", talk.sent_methods());
}

/// A message that omp lists without having been given it by this Thread (it held it before) is waiting once, and the list that no longer names it says that omp took it up: it is told as begun and is not sent.
#[test]
fn a_message_that_omp_listed_without_being_given_it_is_taken_up_when_a_later_list_lacks_it_and_is_not_sent() {
    let (mut talk, mut log) = omp_at_work();
    omp_holds(&mut talk, &["held elsewhere"]);
    assert_eq!(drawn(&mut talk, &mut log), ["held elsewhere (waits)"]);
    assert_eq!(talk.engine.queued_words(), ["held elsewhere"]);
    omp_holds(&mut talk, &[]);
    assert_eq!(drawn(&mut talk, &mut log), ["held elsewhere"]);
    assert!(talk.engine.queued_words().is_empty());
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["go"], "{:?}", talk.sent_methods());
}

/// The lists that are out of step with what was handed over change nothing in what a window that comes late is told: at each step it draws the rows of the window that watched, asks omp for nothing, and the message
/// that omp never queued goes once at the end of the turn.
#[test]
fn a_window_that_comes_late_draws_the_same_rows_as_the_one_that_watched_and_omp_is_asked_nothing() {
    let (mut talk, mut log) = omp_at_work();
    say(&mut talk, "A");
    say(&mut talk, "B");
    late_window_draws_the_same(&mut talk, &mut log, "two messages wait");
    omp_holds(&mut talk, &[]);
    late_window_draws_the_same(&mut talk, &mut log, "a list that is older than the hand-over");
    omp_holds(&mut talk, &["B"]);
    late_window_draws_the_same(&mut talk, &mut log, "omp names the second");
    omp_holds(&mut talk, &[]);
    late_window_draws_the_same(&mut talk, &mut log, "omp took the second up");
    assert_eq!(drawn(&mut talk, &mut log), ["B", "A (waits)"]);
    ends_turn(&mut talk, "end_turn");
    late_window_draws_the_same(&mut talk, &mut log, "the turn ended and the first goes");
    assert_eq!(drawn(&mut talk, &mut log), ["B", "A"]);
    assert_eq!(prompts_sent(&talk), ["go", "A"], "{:?}", talk.sent_methods());
}

/// The same words said twice behind a turn are two messages in omp's queue, and its list is counted: both listed hold both, one listed means the first was taken up, none means both were, and no twin is made of either.
#[test]
fn the_same_words_queued_twice_are_taken_up_one_by_one_as_omp_lists_fewer_copies() {
    let (mut talk, mut log) = omp_at_work();
    say(&mut talk, "again");
    say(&mut talk, "again");
    assert_eq!(drawn(&mut talk, &mut log), ["again (waits)", "again (waits)"]);
    omp_holds(&mut talk, &["again", "again"]);
    assert_eq!(talk.engine.queued_words(), ["again", "again"], "both copies are listed: both are held, and nothing is added");
    assert_eq!(drawn(&mut talk, &mut log), ["again (waits)", "again (waits)"]);
    omp_holds(&mut talk, &["again"]);
    assert_eq!(talk.engine.queued_words(), ["again"], "one copy is listed: the first was taken up");
    assert_eq!(drawn(&mut talk, &mut log), ["again", "again (waits)"]);
    omp_holds(&mut talk, &[]);
    assert!(talk.engine.queued_words().is_empty(), "none is listed: the second was taken up too");
    assert_eq!(drawn(&mut talk, &mut log), ["again", "again"]);
    assert_eq!(prompts_sent(&talk), ["go"], "nothing is sent for what omp took up: {:?}", talk.sent_methods());
}

/// Words that omp holds twice and that this Thread never gave it came from elsewhere twice: both are shown waiting, and a list that says them again adds none.
#[test]
fn the_same_words_held_twice_by_omp_that_the_thread_never_gave_it_show_as_two_messages_once() {
    let (mut talk, mut log) = omp_at_work();
    omp_holds(&mut talk, &["elsewhere", "elsewhere"]);
    assert_eq!(talk.engine.queued_words(), ["elsewhere", "elsewhere"]);
    assert_eq!(drawn(&mut talk, &mut log), ["elsewhere (waits)", "elsewhere (waits)"]);
    omp_holds(&mut talk, &["elsewhere", "elsewhere"]);
    assert_eq!(talk.engine.queued_words(), ["elsewhere", "elsewhere"], "the same list again adds no copy");
    assert_eq!(drawn(&mut talk, &mut log), ["elsewhere (waits)", "elsewhere (waits)"]);
}

/// Twins that omp never named (its list is none: older than the hand-over, or a command that it cannot queue) are no more taken up than one message is: each goes when a turn ends, once, in order.
#[test]
fn twins_that_omp_never_named_each_go_once_at_the_end_of_successive_turns() {
    let (mut talk, mut log) = omp_at_work();
    say(&mut talk, "again");
    say(&mut talk, "again");
    omp_holds(&mut talk, &[]);
    assert_eq!(talk.engine.queued_words(), ["again", "again"], "a list that names neither takes neither");
    assert_eq!(drawn(&mut talk, &mut log), ["again (waits)", "again (waits)"]);
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["go", "again"], "the first goes when the turn ends: {:?}", talk.sent_methods());
    assert_eq!(talk.engine.queued_words(), ["again"]);
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["go", "again", "again"], "and the second when that ends: {:?}", talk.sent_methods());
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["go", "again", "again"], "and nothing goes a third time");
    assert_eq!(drawn(&mut talk, &mut log), ["again", "again"]);
}
