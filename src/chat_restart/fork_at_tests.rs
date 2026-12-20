//! Which message of the agent a fork is made at, and the line that says so (`fork_at`): the logic that a Thread taken back to before a message of Claude Code or Codex is forked by, in place of a brief in a new session.

use super::fork_at::{fingerprint, has_point, is_own_history, line, point, went_on_after_another};
use crate::acp::ForkPoint;
use crate::chat::{ChatLog, Item};

fn user(text: &str) -> Item {
    Item::User { text: text.to_string(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.to_string())
}

fn footer() -> Item {
    Item::Footer { how: crate::chat::How::Fine, words: "done".to_string(), secs: 1 }
}

// The log's other fields are its own and cannot be named from here, so a struct update could not stand for the two that are set.
#[allow(clippy::field_reassign_with_default)]
fn thread(who: &str, items: Vec<Item>) -> ChatLog {
    let mut log = ChatLog::default();
    log.who = who.to_string();
    log.items = items.into();
    log
}

fn at(words: &str, occurrence: usize) -> Option<ForkPoint> {
    Some(ForkPoint { fingerprint: fingerprint(words), occurrence })
}

/// Three turns of one agent, as the rows stand: each person's message, the answer and the line under the turn.
fn three_turns() -> ChatLog {
    thread("Claude Code", vec![user("one"), said("ONE"), footer(), user("two"), said("TWO"), footer(), user("three"), said("THREE"), footer()])
}

#[test]
fn the_fingerprint_is_the_sha256_of_the_words_as_lower_case_hex() {
    // The two test vectors of FIPS 180-4, so that the digest is the one that the bridges compute and no other.
    assert_eq!(fingerprint("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert_eq!(fingerprint(""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
}

#[test]
fn the_point_is_the_last_answer_before_the_cut() {
    let log = three_turns();
    // Taken back to before the third message (the row 6): the fork keeps the first two turns and is made at the answer to the second.
    assert_eq!(point(&log, 6), at("TWO", 1));
    assert_eq!(point(&log, 3), at("ONE", 1));
    // A cut at the end keeps all of it, and one past the end is the end.
    assert_eq!(point(&log, 9), at("THREE", 1));
    assert_eq!(point(&log, 99), at("THREE", 1));
}

#[test]
fn a_cut_before_any_answer_has_no_point() {
    let log = three_turns();
    assert_eq!(point(&log, 0), None, "nothing is kept: the first message is taken back");
    assert_eq!(point(&log, 1), None, "only what the person said is kept: the agent said nothing to fork at");
    assert_eq!(point(&thread("Claude Code", Vec::new()), 5), None);
}

#[test]
fn the_rows_between_the_answer_and_the_cut_do_not_move_the_point() {
    let log = thread("Codex", vec![user("one"), said("ONE"), footer(), Item::Note { text: "a note of the window".into(), bad: false }, user("two")]);
    assert_eq!(point(&log, 4), at("ONE", 1));
}

#[test]
fn equal_answers_are_counted_up_to_and_with_the_one_at_the_cut_from_the_first() {
    let log = thread(
        "Claude Code",
        vec![user("a"), said("Done."), footer(), user("b"), said("Something else."), footer(), user("c"), said("Done."), footer(), user("d"), said("Done."), footer()],
    );
    assert_eq!(point(&log, 3), at("Done.", 1));
    assert_eq!(point(&log, 9), at("Done.", 2), "the second answer that says `Done.`");
    assert_eq!(point(&log, 12), at("Done.", 3));
    assert_eq!(point(&log, 6), at("Something else.", 1), "a different answer between them is not counted");
}

#[test]
fn only_the_words_of_the_agent_the_thread_is_with_are_counted_and_an_answer_of_another_one_is_no_point() {
    // Alpha said the first three rows; the Thread went on with Beta, whose own session has none of them (`ChatLog::voices`).
    let mut log = thread("Beta", vec![user("one"), said("Done."), footer(), user("carry on"), said("Done."), footer()]);
    log.voices = vec![(3, "Alpha".to_string())];
    assert_eq!(point(&log, 6), at("Done.", 1), "Alpha's answer is not one that Beta's session holds");
    assert_eq!(point(&log, 3), None, "the last answer before the cut is Alpha's: Beta's session cannot be forked there");
}

#[test]
fn a_blank_answer_is_no_message_to_fork_at() {
    let log = thread("Claude Code", vec![user("one"), said("  \n"), footer()]);
    assert_eq!(point(&log, 3), None);
}

fn the_point() -> ForkPoint {
    ForkPoint { fingerprint: "a".repeat(64), occurrence: 2 }
}

const SHELL_LINE: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" --tools standard -- npx -y @agentclientprotocol/claude-agent-acp@0.115.1";

#[test]
fn a_line_that_goes_back_to_a_session_forks_it_at_the_point_and_keeps_its_other_words() {
    let resumed = SHELL_LINE.replace(" --tools", " --resume old-1 --tools");
    let made = line(&resumed, "abc-123", &the_point()).expect("a chat line of Cursio's");
    assert_eq!(made, format!("\"$CURSIO_BIN\" acp --name \"Claude Code\" --tools standard --fork abc-123 --fork-point {}:2 -- npx -y @agentclientprotocol/claude-agent-acp@0.115.1", "a".repeat(64)));
}

#[test]
fn a_line_that_began_a_new_session_gets_the_fork_before_the_agent_begins() {
    let made = line(SHELL_LINE, "abc-123", &the_point()).expect("a chat line of Cursio's");
    assert!(made.contains(" --tools standard --fork abc-123 --fork-point "), "{made}");
    assert!(made.ends_with(" -- npx -y @agentclientprotocol/claude-agent-acp@0.115.1"), "the agent's own words are untouched: {made}");
    assert_eq!(made.matches(" -- ").count(), 1, "{made}");
}

#[test]
fn an_earlier_fork_and_its_point_are_replaced_and_never_repeated() {
    let forked = SHELL_LINE.replace(" --tools", &format!(" --fork older --fork-point {}:1 --tools", "b".repeat(64)));
    let made = line(&forked, "newer", &the_point()).expect("a chat line of Cursio's");
    assert_eq!(made.matches("--fork ").count(), 1, "{made}");
    assert_eq!(made.matches("--fork-point ").count(), 1, "{made}");
    assert!(made.contains("--fork newer ") && !made.contains("older") && !made.contains(&"b".repeat(64)), "{made}");
}

/// The line that a Thread is kept by (`Terminal::chat_command`) is the line that began it with the words of that one start taken out (`fresh_chat_command`): a Thread begun by a fork at a message is kept as the
/// plain line of its agent, so that every later start of it (`Resume Thread`, `Try again`, the window coming back, a copy) is not refused for a point with no fork, and never forks at the old message again.
#[test]
fn the_line_that_a_forked_thread_is_kept_by_has_neither_the_fork_nor_its_point() {
    let forked = line(SHELL_LINE, "abc-123", &the_point()).expect("a chat line of Cursio's");
    assert!(forked.contains(" --fork abc-123 --fork-point "), "{forked}");
    assert_eq!(crate::agents::fresh_chat_command(&forked).as_deref(), Some(SHELL_LINE));
    // A point with no fork before it is taken out too.
    let alone = SHELL_LINE.replace(" --tools", &format!(" --fork-point {}:2 --tools", "a".repeat(64)));
    assert_eq!(crate::agents::fresh_chat_command(&alone).as_deref(), Some(SHELL_LINE));
}

#[test]
fn what_is_not_a_chat_of_cursio_or_an_id_that_an_agent_does_not_write_gets_no_line() {
    assert_eq!(line("claude --resume abc -- npx x", "abc", &the_point()), None, "a screen of the agent is no Thread of Cursio's");
    assert_eq!(line("claude --resume abc", "abc", &the_point()), None);
    for id in ["", "--tools", "-x", "a b", "a;b", "a\"b"] {
        assert_eq!(line(SHELL_LINE, id, &the_point()), None, "{id:?}");
    }
}

#[test]
fn the_session_holds_the_thread_to_the_cut_word_for_word_only_where_the_last_answer_before_it_is_its_agents_own() {
    // Alpha said the first turn; the Thread went on with Beta, which said the second (`ChatLog::voices`).
    let mut log = thread("Beta", vec![user("one"), said("ONE"), footer(), user("carry on"), said("TWO"), footer()]);
    log.voices = vec![(3, "Alpha".to_string())];
    assert!(is_own_history(&log, 6), "Beta said the last answer: its session holds it");
    assert!(!is_own_history(&log, 3), "the last answer before the cut is Alpha's: Beta's session was told it in a brief");
    assert!(is_own_history(&log, 1) && is_own_history(&log, 0), "nothing was answered before the cut, so there is nothing of another's");
    assert!(is_own_history(&log, 99), "past the end is the end");
    // Beta has not said a word yet: the last answer is the one that the Thread left.
    let mut waiting = thread("Beta", vec![user("one"), said("ONE"), footer()]);
    waiting.voices = vec![(3, "Alpha".to_string())];
    assert!(!is_own_history(&waiting, 3));
    assert!(is_own_history(&three_turns(), 9), "a Thread that never went on with another agent is its own all through");
    // A blank answer is no answer: the one before it counts.
    let mut blank = thread("Beta", vec![user("one"), said("ONE"), footer(), user("two"), said("  "), footer()]);
    blank.voices = vec![(3, "Alpha".to_string())];
    assert!(!is_own_history(&blank, 6), "the last answer with words is Alpha's");
}

#[test]
fn the_rows_that_a_fork_from_a_summary_put_in_are_no_words_of_the_session_whoever_said_them() {
    // Claude Code said all of it, and a new session of Claude Code was told the first two turns in a brief: it holds none of them (`ChatLog::brief_rows`).
    let mut log = three_turns();
    log.brief_rows = 6;
    assert_eq!(point(&log, 6), None, "the last answer before the cut is in the brief, not in the session");
    assert!(!has_point(&log, 3) && !has_point(&log, 6));
    assert_eq!(point(&log, 9), at("THREE", 1), "the answer that the session gave itself is a message to fork at");
    assert!(!is_own_history(&log, 6), "the session was told the first two turns in a brief");
    assert!(is_own_history(&log, 9), "and holds the third word for word");
    assert!(is_own_history(&log, 1), "nothing was answered before the cut");
    // Nothing has been answered since: the last answer is still the brief's.
    let mut told = thread("Claude Code", vec![user("one"), said("ONE"), footer(), user("two"), said("TWO"), footer()]);
    told.brief_rows = 6;
    assert!(!is_own_history(&told, 6) && !has_point(&told, 6));
    // The equal answers are counted over what the session said itself, and not over what the brief carried.
    let mut same = thread("Claude Code", vec![user("a"), said("Done."), footer(), user("b"), said("Done."), footer()]);
    same.brief_rows = 3;
    assert_eq!(point(&same, 6), at("Done.", 1), "the session said it once");
    // A Thread that was told nothing in a brief is its own all through, as it was.
    same.brief_rows = 0;
    assert_eq!(point(&same, 6), at("Done.", 2));
    assert!(is_own_history(&same, 6) && has_point(&same, 6));
}

#[test]
fn a_thread_shows_the_words_of_another_agent_only_where_a_voice_that_is_not_its_own_stands() {
    let mut log = three_turns();
    assert!(!went_on_after_another(&log), "no voice: its agent said all of it");
    log.voices = vec![(3, "Claude Code ".to_string())];
    assert!(!went_on_after_another(&log), "a run of its own words stands in the table where the Thread went back to its first agent");
    log.voices = vec![(3, "Claude Code".to_string()), (6, "Codex".to_string())];
    assert!(went_on_after_another(&log));
}
