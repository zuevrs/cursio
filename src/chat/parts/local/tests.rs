//! What the count of a Thread's own rows says and does not say: logic only, no window.

use super::*;
use crate::chat::{How, ToolState};

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn call(title: &str, printed: &[&str]) -> Item {
    Item::Tool(Tool {
        id: "c".into(),
        title: title.into(),
        kind: "execute".into(),
        state: ToolState::Done,
        details: printed.iter().map(|line| Detail::Output((*line).into())).collect(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "Done".into(), secs: 3 }
}

fn said(bytes: usize) -> Item {
    Item::Said("a".repeat(bytes))
}

#[test]
fn a_word_is_never_none_and_a_count_is_by_four_bytes() {
    for (bytes, tokens) in [(0, 0), (1, 1), (4, 1), (5, 2), (400, 100), (401, 101)] {
        assert_eq!(tokens_of(bytes), tokens, "{bytes}");
    }
}

#[test]
fn the_turns_are_what_lies_between_the_footers_and_each_is_counted_by_who_said_it() {
    let rows = vec![user(&"q".repeat(40)), Item::Thought("t".repeat(80)), said(400), call("Ran ls", &["one", "two"]), footer(), user("again"), said(8), footer()];
    let estimate = Estimate::of(&rows);
    assert_eq!(estimate.turns.iter().map(|turn| turn.n).collect::<Vec<_>>(), [1, 2]);
    let first = &estimate.turns[0].sum;
    assert_eq!((first.user.tokens, first.user.rows), (10, 1));
    assert_eq!((first.thought.tokens, first.agent.tokens), (20, 100));
    assert_eq!(first.tool.rows, 1);
    // The headline "Ran ls" (6) and its two printed lines with a newline each (4 + 4) are 14 bytes: four tokens.
    assert_eq!(first.tool.tokens, 4);
    let second = &estimate.turns[1].sum;
    assert_eq!((second.user.tokens, second.agent.tokens), (2, 2));
    assert_eq!(estimate.tokens(), first.tokens() + second.tokens());
    assert!(!estimate.is_empty());
}

#[test]
fn two_messages_in_a_row_are_one_turn_and_a_message_after_the_agent_spoke_is_the_next() {
    let rows = vec![user("one"), user("two"), said(4), user("three"), said(4)];
    let estimate = Estimate::of(&rows);
    assert_eq!(estimate.turns.len(), 2, "the second message went into the turn that had no answer yet, and the third began another");
    assert_eq!(estimate.turns[0].sum.user.rows, 2);
    assert_eq!(estimate.turns[1].sum.user.rows, 1);
}

#[test]
fn what_the_agent_does_on_its_own_after_a_footer_is_a_turn_with_no_message_of_the_person() {
    let rows = vec![user("go"), said(4), footer(), said(40)];
    let estimate = Estimate::of(&rows);
    assert_eq!(estimate.turns.len(), 2);
    assert_eq!(estimate.turns[1].sum.user.rows, 0);
    assert_eq!(estimate.turns[1].sum.agent.tokens, 10);
}

#[test]
fn a_message_that_waits_and_the_notes_of_the_window_are_no_part_of_what_the_agent_was_told() {
    let rows = vec![
        user("go"),
        Item::User { text: "later".repeat(100), queued: true, files: Vec::new() },
        Item::Note { text: "x".repeat(4_000), bad: false },
        said(4),
    ];
    let estimate = Estimate::of(&rows);
    assert_eq!(estimate.tokens(), 1 + 1, "a message that waits has not been told and a note is the window's own");
}

#[test]
fn files_that_went_along_are_counted_as_files_and_never_as_words_that_were_not_seen() {
    let rows = vec![Item::User { text: "look".into(), queued: false, files: vec!["/a/b.rs".into(), "/a/c.rs".into()] }, said(4)];
    let estimate = Estimate::of(&rows);
    assert_eq!(estimate.totals().files, 2);
    assert_eq!(estimate.tokens(), 1 + 1, "their contents are not in the Thread, so no tokens are made up for them");
}

#[test]
fn a_call_is_what_it_printed_where_the_thread_has_all_of_it_and_what_is_kept_where_it_has_a_part() {
    let mut long = call("Ran cat", &["a"; 3]);
    if let Item::Tool(tool) = &mut long {
        tool.whole = (0..50).map(|_| Detail::Output("x".repeat(99))).collect();
    }
    let part = call("Ran cat", &["a"; 3]);
    let whole = Estimate::of(&[user("q"), long]).totals().tool.tokens;
    let kept = Estimate::of(&[user("q"), part]).totals().tool.tokens;
    assert!(whole > kept * 100, "the whole print of the call is what was told: {whole} against {kept}");
}

#[test]
fn a_long_thread_keeps_its_last_turns_by_name_and_sums_the_rest_so_that_the_total_stays_whole() {
    let mut rows = Vec::new();
    for _ in 0..MOST_TURNS + 25 {
        rows.extend([user("q"), said(4), footer()]);
    }
    let estimate = Estimate::of(&rows);
    assert_eq!(estimate.turns.len(), MOST_TURNS);
    assert_eq!(estimate.earlier_turns, 25);
    assert_eq!(estimate.turns.first().map(|turn| turn.n), Some(26), "the turns keep the numbers that the person counts by");
    assert_eq!(estimate.turns.last().map(|turn| turn.n), Some((MOST_TURNS + 25) as u32));
    assert_eq!(estimate.totals().tokens(), (MOST_TURNS as u64 + 25) * 2);
    assert_eq!(estimate.earlier.user.rows, 25);
}

#[test]
fn a_turn_names_its_largest_contributions_in_the_order_they_were_said_and_cuts_every_name() {
    let mut rows = vec![user(&format!("{}\nsecond line", "w".repeat(300)))];
    for at in 0..10usize {
        rows.push(said(4 * (at + 1)));
    }
    let estimate = Estimate::of(&rows);
    let turn = &estimate.turns[0];
    assert_eq!(turn.pieces.len(), MOST_PIECES);
    assert!(turn.pieces.windows(2).all(|pair| pair[0].tokens >= 1 && pair[1].tokens >= 1));
    let sizes: Vec<u64> = turn.pieces.iter().filter(|piece| piece.kind == Kind::Agent).map(|piece| piece.tokens).collect();
    assert!(sizes.windows(2).all(|pair| pair[0] < pair[1]), "the largest are kept and stay in the order that they were said: {sizes:?}");
    let message = turn.pieces.iter().find(|piece| piece.kind == Kind::User).expect("the long message is among the largest");
    assert!(message.name.ends_with('\u{2026}') && message.name.chars().count() <= PREVIEW + 1, "{}", message.name);
    assert!(!message.name.contains("second line"), "a name is the first line");
}

#[test]
fn a_thread_with_nothing_said_has_no_estimate() {
    assert!(Estimate::of(&[]).is_empty());
    assert!(Estimate::of(&[footer(), Item::Note { text: "hi".into(), bad: false }]).is_empty());
    assert_eq!(Estimate::of(&[]).tokens(), 0);
}

#[test]
fn the_sums_do_not_wrap_at_the_end_of_the_numbers() {
    let mut sum = Sum { tokens: u64::MAX - 1, rows: u32::MAX };
    sum.add(10);
    assert_eq!((sum.tokens, sum.rows), (u64::MAX, u32::MAX));
    assert_eq!(tokens_of(usize::MAX), (usize::MAX as u64).div_ceil(4));
}
