//! The words of a Codex helper: what a child says and thinks on the session of its own (`agent_message_chunk` and `agent_thought_chunk` there, which the engine used to leave out) are rows of its card, as omp's
//! helper words are, up to a bound. What the bound leaves out is counted on the helper's row of the roster, for the panel to say in one line. The frames are the ones that Codex's adapter (`codex-acp` 2.6.0)
//! sends, as `codex_helper_card` has them; no real agent runs.

use super::*;
use crate::acp::omp_helper::{CLOSING_ROWS, MOST_CHILD_CHARS, MOST_CLOSING_CHARS, MOST_ROWS};

const CHILD: &str = "s1:subagent:019a1b2c-7d3e";

fn codex() -> Vec<String> {
    vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()]
}

/// A Codex Thread whose turn is at work, and the log of what a window was told of it.
fn at_work() -> (Talk, chat::ChatLog) {
    let mut talk = Talk::new(Options { command: codex(), prompt: Some("look at the tests with a helper".into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    (talk, log)
}

/// What the window was told since, kept in its log and returned.
fn news(talk: &mut Talk, log: &mut chat::ChatLog) -> Vec<chat::Event> {
    let told = talk.heard();
    for event in &told {
        log.apply(event.clone());
    }
    told
}

/// The helper is announced on the session of its parent and set to work, as the adapter does before a word of the child comes.
fn begun(talk: &mut Talk, log: &mut chat::ChatLog) {
    news(talk, log);
    talk.update(json!({"sessionUpdate": "subagent_update", "sessionId": CHILD, "capabilities": {}, "title": "hubble", "description": "explorer"}));
    talk.update(json!({"sessionUpdate": "subagent_update", "sessionId": CHILD, "state": {"state": "running"}}));
    news(talk, log);
}

fn idle(talk: &mut Talk) {
    talk.update(json!({"sessionUpdate": "subagent_update", "sessionId": CHILD, "state": {"state": "idle", "stopReason": "end_turn"}}));
}

fn says(talk: &mut Talk, words: &str) {
    in_session(talk, CHILD, said(words));
}

/// A piece of a message that the agent gave an id of its own.
fn says_in(talk: &mut Talk, message: &str, words: &str) {
    in_session(talk, CHILD, json!({"sessionUpdate": "agent_message_chunk", "messageId": message, "content": {"type": "text", "text": words}}));
}

fn thinks(talk: &mut Talk, words: &str) {
    in_session(talk, CHILD, json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": words}}));
}

fn finished(id: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed"})
}

/// The rows of this kind that are steps of the helper's card, in the order the window has them, with the place of each among the items.
fn rows_of(log: &chat::ChatLog, kind: &str) -> Vec<(usize, String)> {
    log.items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| match item {
            chat::Item::Tool(tool) if tool.kind == kind && tool.parent.as_deref() == Some(CHILD) => Some((at, lines_of(&tool.details))),
            _ => None,
        })
        .collect()
}

fn lines_of(details: &[chat::Detail]) -> String {
    details
        .iter()
        .map(|detail| match detail {
            chat::Detail::Output(line) => line.clone(),
            other => format!("{other:?}"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn place_of(log: &chat::ChatLog, id: &str) -> usize {
    log.items.iter().position(|item| matches!(item, chat::Item::Tool(tool) if tool.id == id)).unwrap_or_else(|| panic!("no call {id}: {:?}", log.items))
}

/// How many characters of what the helper said its card left out, as the roster of the window says.
fn left_out(log: &chat::ChatLog) -> u64 {
    log.subagents.iter().find(|sub| sub.id == CHILD).and_then(|sub| sub.glance.as_ref()).map_or(0, |glance| glance.words_left_out)
}

fn rosters_told(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Subagents { .. })).count()
}

#[test]
fn what_a_codex_helper_says_on_its_own_session_is_rows_of_its_card_in_the_order_it_said_them() {
    let (mut talk, mut log) = at_work();
    begun(&mut talk, &mut log);
    thinks(&mut talk, "Looking at the tests first.");
    says(&mut talk, "Found ");
    says(&mut talk, "two failing tests.");
    in_session(&mut talk, CHILD, call("c1", "Run cargo test", "execute", "in_progress"));
    in_session(&mut talk, CHILD, finished("c1"));
    says(&mut talk, "The first is in parse.rs.\n\nThe second is in lex.rs.");
    idle(&mut talk);
    news(&mut talk, &mut log);

    let thoughts = rows_of(&log, chat::HELPER_THOUGHT);
    let words = rows_of(&log, chat::HELPER_TEXT);
    assert_eq!(thoughts.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>(), ["Looking at the tests first."], "{:?}", log.items);
    assert_eq!(
        words.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>(),
        ["Found two failing tests.", "The first is in parse.rs.\nThe second is in lex.rs."],
        "the pieces of a message are one row, and a call of the helper ends what it said before it: {:?}",
        log.items
    );
    let call = place_of(&log, "c1");
    assert!(thoughts[0].0 < words[0].0 && words[0].0 < call && call < words[1].0, "the rows stand where the helper said them: {:?}", log.items);
    assert_eq!(left_out(&log), 0, "nothing was left out");
}

#[test]
fn a_helper_that_begins_and_says_nothing_has_no_words_and_nothing_left_out() {
    let (mut talk, mut log) = at_work();
    begun(&mut talk, &mut log);
    in_session(&mut talk, CHILD, call("c1", "Run ls", "execute", "in_progress"));
    in_session(&mut talk, CHILD, finished("c1"));
    // A piece of no words, and one that is blank, make no row.
    says(&mut talk, "");
    says(&mut talk, "  \n\n ");
    idle(&mut talk);
    prompt_ends(&mut talk);
    let told = news(&mut talk, &mut log);
    assert!(rows_of(&log, chat::HELPER_TEXT).is_empty() && rows_of(&log, chat::HELPER_THOUGHT).is_empty(), "{:?}", log.items);
    assert_eq!(left_out(&log), 0);
    assert!(rosters_told(&told) <= 2, "the roster is not told again for words that were never there: {told:?}");
    assert_eq!(log.subagents.iter().map(|sub| sub.id.as_str()).collect::<Vec<_>>(), [CHILD], "one helper, and no second made by its words");
}

#[test]
fn a_flood_of_words_stops_at_the_bound_and_the_roster_counts_what_was_left_out() {
    let (mut talk, mut log) = at_work();
    begun(&mut talk, &mut log);
    // 300 pieces of 400 letters: 120,000 characters, and no line ends in them.
    let piece = "abcdefghi ".repeat(40);
    let total = 300 * piece.chars().count();
    let mut rosters = 0;
    for _ in 0..300 {
        says(&mut talk, &piece);
        rosters += rosters_told(&news(&mut talk, &mut log));
    }
    idle(&mut talk);
    prompt_ends(&mut talk);
    rosters += rosters_told(&news(&mut talk, &mut log));

    let words = rows_of(&log, chat::HELPER_TEXT);
    let held: usize = words.iter().map(|(_, text)| text.chars().filter(|c| *c != crate::chat::CONTINUES && *c != crate::chat::CONTINUES_IN_WORD && *c != '\n').count()).sum();
    assert!(!words.is_empty() && words.len() <= 40, "a few rows, not one for each piece: {}", words.len());
    assert!(held <= MOST_CHILD_CHARS + MOST_CLOSING_CHARS, "the card holds no more than its two bounds, the start and the end: {held} of {}", MOST_CHILD_CHARS + MOST_CLOSING_CHARS);
    // The end of the words was kept besides the start (a pin of the first bound only, before the closing words): the middle is what is counted, whole.
    assert_eq!(left_out(&log), (total - MOST_CHILD_CHARS - MOST_CLOSING_CHARS) as u64, "the rest is counted, whole");
    assert!(rosters <= 12, "the roster is told a count that doubles, not one for each piece: {rosters}");
}

#[test]
fn a_helper_that_never_ends_keeps_the_card_within_its_bound_and_the_end_of_the_turn_says_the_count() {
    let (mut talk, mut log) = at_work();
    begun(&mut talk, &mut log);
    // Two megabytes of words from a child that never says it is idle, and thoughts among them.
    let piece = "x".repeat(1000);
    for at in 0..2000 {
        if at % 7 == 0 {
            thinks(&mut talk, &piece);
        } else {
            says(&mut talk, &piece);
        }
    }
    let told = news(&mut talk, &mut log);
    assert!(rosters_told(&told) <= 12, "{}", rosters_told(&told));
    // The turn ends with the child still at work: what it had open is told, and the count is the whole of what was left out.
    prompt_ends(&mut talk);
    news(&mut talk, &mut log);
    let kept: usize = rows_of(&log, chat::HELPER_TEXT).iter().chain(rows_of(&log, chat::HELPER_THOUGHT).iter()).map(|(_, text)| text.chars().filter(|c| *c == 'x').count()).sum();
    assert_eq!(kept as u64 + left_out(&log), 2000 * 1000, "what the card holds and what it left out are all that was said");
    assert!(kept <= MOST_CHILD_CHARS + MOST_CLOSING_CHARS, "the start and the end of the words, no more: {kept}");
}

#[test]
fn a_helper_that_changes_between_words_and_thoughts_at_every_piece_is_bounded_in_rows_and_every_character_is_counted() {
    let (mut talk, mut log) = at_work();
    begun(&mut talk, &mut log);
    // A row for each piece would be a thousand rows: the card is given `MOST_ROWS`, the end of the words as one row more, and the rest of what was said is counted.
    for at in 0..1000 {
        if at % 2 == 0 {
            says(&mut talk, "a");
        } else {
            thinks(&mut talk, "b");
        }
    }
    prompt_ends(&mut talk);
    news(&mut talk, &mut log);
    let (words, thoughts) = (rows_of(&log, chat::HELPER_TEXT), rows_of(&log, chat::HELPER_THOUGHT));
    assert_eq!(words.len() + thoughts.len(), MOST_ROWS + 1, "{:?}", log.items.len());
    assert_eq!(words.last().map(|(_, text)| text.chars().filter(|c| *c == 'a').count()), Some(400), "the words that came after the rows were used up are one row at the end, and the thoughts among them are not");
    let held: usize = words.iter().chain(thoughts.iter()).map(|(_, text)| text.chars().filter(|c| *c == 'a' || *c == 'b').count()).sum();
    assert_eq!(held as u64 + left_out(&log), 1000, "every piece is a row or is counted");
}

#[test]
fn words_that_come_after_the_helper_is_idle_are_rows_of_its_card_and_leave_it_as_it_was() {
    let (mut talk, mut log) = at_work();
    begun(&mut talk, &mut log);
    says(&mut talk, "Done.");
    idle(&mut talk);
    news(&mut talk, &mut log);
    let state = log.items.iter().find_map(|item| match item {
        chat::Item::Tool(tool) if tool.id == CHILD => Some(tool.state),
        _ => None,
    });
    assert_eq!(state, Some(chat::ToolState::Done));
    // The adapter's last piece comes behind its idle: it is the helper's last word, and goes under the card with the turn's end.
    says(&mut talk, "One more thing: the lexer is fine.");
    prompt_ends(&mut talk);
    news(&mut talk, &mut log);
    let words: Vec<String> = rows_of(&log, chat::HELPER_TEXT).into_iter().map(|(_, text)| text).collect();
    assert_eq!(words, ["Done.", "One more thing: the lexer is fine."], "{:?}", log.items);
    let after = log.items.iter().find_map(|item| match item {
        chat::Item::Tool(tool) if tool.id == CHILD => Some(tool.state),
        _ => None,
    });
    assert_eq!(after, Some(chat::ToolState::Done), "a word is no work: the card stays done");
}

#[test]
fn words_that_come_when_no_turn_is_at_work_are_told_as_they_come_and_the_count_of_the_turn_before_is_not_theirs() {
    let (mut talk, mut log) = at_work();
    begun(&mut talk, &mut log);
    // A flood that passes the bound in the first turn.
    let piece = "abcdefghi ".repeat(100);
    for _ in 0..40 {
        says(&mut talk, &piece);
    }
    idle(&mut talk);
    prompt_ends(&mut talk);
    news(&mut talk, &mut log);
    assert!(left_out(&log) > 0, "the first turn left words out");

    // No turn is at work: the helper goes on and says something short, which nothing would end if it were held.
    says(&mut talk, "Still here, and nothing more to add.");
    let told = news(&mut talk, &mut log);
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::ToolEnded { details, .. } if lines_of(details).contains("Still here"))),
        "a word with no turn at work is told at once: {told:?}"
    );
    assert_eq!(left_out(&log), 0, "the count of the card before it is not this one's");
}

/// The words of a flood: `count` messages of an id each, of about 430 letters, and the letters said.
fn flood_of_messages(talk: &mut Talk, count: usize) -> usize {
    let piece = "Line of the account of the parser. ".repeat(12);
    let mut said = 0;
    for at in 0..count {
        let words = format!("Message {at}. {piece}");
        said += words.chars().count();
        says_in(talk, &format!("m{at}"), &words);
    }
    said
}

fn text_rows(log: &chat::ChatLog) -> Vec<String> {
    rows_of(log, chat::HELPER_TEXT).into_iter().map(|(_, text)| text).collect()
}

#[test]
fn the_last_words_of_a_flood_are_told_when_the_helper_is_idle_after_the_rows_that_it_has() {
    let (mut talk, mut log) = at_work();
    begun(&mut talk, &mut log);
    let mut total = flood_of_messages(&mut talk, 60);
    let answer = "Final answer: the parser keeps no state.";
    says_in(&mut talk, "answer", answer);
    total += answer.chars().count();
    news(&mut talk, &mut log);
    let before = text_rows(&log);
    assert!(before.iter().all(|text| !text.contains("Final answer")), "the end is told when the helper is done, not as it is said: {before:?}");
    idle(&mut talk);
    news(&mut talk, &mut log);
    let words = text_rows(&log);
    assert_eq!(words.last().map(String::as_str), Some(answer), "the end of the words is the last row");
    assert_eq!(words.len(), before.len() + 1, "and the rows before it are the ones that there were: {words:?}");
    // The start is cut where a word ends, which keeps a little less than its bound: at most a piece of a message less.
    let expected = total - MOST_CHILD_CHARS - answer.chars().count();
    let counted = left_out(&log) as usize;
    assert!((expected..=expected + 450).contains(&counted), "what the card holds is not counted as left out: {counted} for {expected}");
}

#[test]
fn only_the_latest_message_is_the_closing_words_and_a_thought_after_it_does_not_take_its_place() {
    let (mut talk, mut log) = at_work();
    begun(&mut talk, &mut log);
    flood_of_messages(&mut talk, 40);
    says_in(&mut talk, "first", "The first of the last words.");
    says_in(&mut talk, "second", "The second of the last words, ");
    says_in(&mut talk, "second", "and the rest of them.");
    thinks(&mut talk, "Let me check that once more.");
    idle(&mut talk);
    news(&mut talk, &mut log);
    let words = text_rows(&log);
    assert_eq!(words.last().map(String::as_str), Some("The second of the last words, and the rest of them."), "{words:?}");
    assert!(words.iter().all(|text| !text.contains("The first of")), "an earlier message is left out when a later one comes: {words:?}");
    assert!(rows_of(&log, chat::HELPER_THOUGHT).iter().all(|(_, text)| !text.contains("check that once more")), "a thought after the words is counted and not told");
}

#[test]
fn the_closing_words_are_told_once_and_words_after_the_idle_are_the_closing_words_of_the_turns_end() {
    let (mut talk, mut log) = at_work();
    begun(&mut talk, &mut log);
    let mut total = flood_of_messages(&mut talk, 50);
    says_in(&mut talk, "answer", "Final answer.");
    total += "Final answer.".chars().count();
    idle(&mut talk);
    idle(&mut talk);
    news(&mut talk, &mut log);
    assert_eq!(text_rows(&log).iter().filter(|text| text.as_str() == "Final answer.").count(), 1, "an idle that comes twice tells it once");
    // The helper is woken and says one thing more; the turn ends with it at work.
    says_in(&mut talk, "late", "One more thing.");
    total += "One more thing.".chars().count();
    prompt_ends(&mut talk);
    news(&mut talk, &mut log);
    let words = text_rows(&log);
    assert_eq!(words.iter().rev().take(2).map(String::as_str).collect::<Vec<_>>(), ["One more thing.", "Final answer."], "{words:?}");
    let expected = total - MOST_CHILD_CHARS - "Final answer.".len() - "One more thing.".len();
    let counted = left_out(&log) as usize;
    assert!((expected..=expected + 450).contains(&counted), "{counted} for {expected}");
}

#[test]
fn a_message_of_very_many_short_lines_is_bounded_in_rows_at_the_start_and_at_the_end() {
    let (mut talk, mut log) = at_work();
    begun(&mut talk, &mut log);
    // Thirty thousand lines of a letter: a row holds sixteen lines, so the lines of the start alone would be hundreds of rows.
    says_in(&mut talk, "lines", &"a\n".repeat(30_000));
    idle(&mut talk);
    prompt_ends(&mut talk);
    news(&mut talk, &mut log);
    let rows = text_rows(&log).len();
    assert!(rows <= MOST_ROWS + CLOSING_ROWS, "the rows of the start, and a few at the end: {rows}");
    assert!(rows > MOST_ROWS, "the end was told as well: {rows}");
    assert!(left_out(&log) > 40_000, "what is not in the rows is counted: {}", left_out(&log));
}

#[test]
fn the_start_of_what_a_helper_said_is_cut_where_a_word_ends_and_not_in_it() {
    let (mut talk, mut log) = at_work();
    begun(&mut talk, &mut log);
    // A message of words of eight letters and a space, which is more than the card holds: a cut where the characters run out would stand in the middle of a word, and leave a stub of it.
    says_in(&mut talk, "words", &"abcdefgh ".repeat(5_000));
    news(&mut talk, &mut log);
    let words = text_rows(&log);
    let last = words.last().expect("the start of the words is rows");
    assert!(last.ends_with("abcdefgh"), "the last row ends in a whole word: {:?}", &last[last.len().saturating_sub(24)..]);
    assert!(left_out(&log) > 30_000, "the rest is counted: {}", left_out(&log));
}

#[test]
fn a_stub_of_the_next_message_is_not_kept_when_less_than_a_line_of_it_fits() {
    let (mut talk, mut log) = at_work();
    begun(&mut talk, &mut log);
    // Forty messages of 409 letters: twenty-nine of them fill the card but 139 letters, which would be the first words of the thirtieth and no more.
    for at in 0..40 {
        says_in(&mut talk, &format!("m{at}"), &format!("M{at:02} {}", "word ".repeat(81)));
    }
    idle(&mut talk);
    news(&mut talk, &mut log);
    let words = text_rows(&log);
    assert_eq!(words.len(), 30, "twenty-nine whole messages and the last: {:?}", words.iter().map(|row| &row[..3]).collect::<Vec<_>>());
    assert!(words[28].starts_with("M28 ") && words[29].starts_with("M39 "), "{:?}", words.iter().map(|row| &row[..3]).collect::<Vec<_>>());
    assert!(words.iter().all(|row| !row.starts_with("M29")), "no stub of the thirtieth");
    assert_eq!(left_out(&log), 10 * 409, "ten messages are counted, the whole of each");
}
