//! A Thread set not to show what the agent thought (`Thoughts::Off`, the switch `Show thinking` of the settings): which rows it has. The rule
//! that all of these say in turn is that the conversation is set as it would be had the agent never thought, with the thoughts still in
//! the items. The window that shows it is `window_tests/thoughts_off.rs`.

use super::*;
use crate::chat_ui::history_rail::{answers_of, marks_of};

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn thought(text: &str) -> Item {
    Item::Thought(text.into())
}

fn tool(id: &str) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: format!("Read {id}"),
        kind: "read".into(),
        state: ToolState::Done,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 7 }
}

fn slots_of(thoughts: Thoughts, items: &[Item]) -> Vec<Slot> {
    slots_when(thoughts, Calls::Every, 0, items, &[], &chat_tools::Tree::of(items), 0, &[], None)
}

/// What a slot says that does not depend on where the items stand among the others: the room above, the head, whether it is shut, the
/// time it tells, the fold, and what it is of a run (a line of this many rows that are drawn, a row inside, nothing, or a plain row).
#[derive(Debug, PartialEq)]
struct Look {
    gap: f32,
    head: bool,
    shut: bool,
    worked: Option<u64>,
    fresh: bool,
    fold: chat::Fold,
    kind: &'static str,
    drawn: usize,
}

/// For each item that is no thought: how it is set (see `Look`), with the rows of a run counted as the ones that are drawn.
fn projected(items: &[Item], slots: &[Slot]) -> Vec<Look> {
    let mut out = Vec::new();
    for (at, (item, slot)) in items.iter().zip(slots).enumerate() {
        if matches!(item, Item::Thought(_)) {
            continue;
        }
        let (kind, drawn) = match slot.shown {
            Shown::Plain => ("plain", 0),
            Shown::Run(count) => ("run", items[at..at + count].iter().filter(|item| !matches!(item, Item::Thought(_))).count()),
            Shown::Inside(_) => ("inside", 0),
            Shown::Hidden => ("hidden", 0),
        };
        out.push(Look { gap: slot.gap, head: slot.head, shut: slot.shut, worked: slot.worked, fresh: slot.fresh, fold: slot.fold, kind, drawn });
    }
    out
}

fn without_thoughts(items: &[Item]) -> Vec<Item> {
    items.iter().filter(|item| !matches!(item, Item::Thought(_))).cloned().collect()
}

/// What `a` and `b` are made of, in one line, for the message of a failed comparison.
fn story(items: &[Item]) -> String {
    items
        .iter()
        .map(|item| match item {
            Item::User { .. } => "user",
            Item::Said(_) => "said",
            Item::Thought(_) => "thought",
            Item::Tool(_) => "tool",
            Item::Footer { .. } => "footer",
            _ => "other",
        })
        .collect::<Vec<_>>()
        .join(" ")
}

// ---- on: as it always was -------------------------------------------------------------------------------------------------------------

#[test]
fn with_the_thoughts_shown_the_rows_are_set_as_they_were_before_the_switch() {
    let turn = |first: Vec<Item>| {
        let mut items = vec![user()];
        items.extend(first);
        items.push(footer());
        items
    };
    let cases = [
        turn(vec![thought("a"), tool("1"), said("A"), tool("2"), said("done")]),
        turn(vec![thought("a"), said("A"), thought("b"), said("B")]),
        turn(vec![tool("1"), thought("a"), tool("2"), said("done")]),
        turn(vec![thought("only")]),
        vec![user(), thought("going"), tool("1"), thought("streaming")],
    ];
    for items in cases {
        let old_way = slots_the_old_way(&items, &[]);
        assert_eq!(slots_of(Thoughts::On, &items), old_way, "{}", story(&items));
        assert!(old_way.iter().zip(&items).any(|(slot, item)| matches!(item, Item::Thought(_)) && !matches!(slot.shown, Shown::Hidden)), "a thought has its row: {}", story(&items));
    }
}

// ---- off: no row, no gap ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_thought_with_no_row_is_hidden_and_the_rows_round_it_are_neighbours() {
    let items = vec![user(), thought("one"), said("A"), thought("two"), said("B"), thought("three"), said("C"), footer()];
    let on = slots_of(Thoughts::On, &items);
    let off = slots_of(Thoughts::Off, &items);
    for at in [1, 3, 5] {
        assert!(matches!(off[at].shown, Shown::Hidden), "thought {at} has no row");
        assert_eq!(off[at].gap, 0.0, "and asks no room");
        assert!(!matches!(on[at].shown, Shown::Hidden), "with the thoughts shown it has one");
    }
    // The answers are neighbours: the room between two of them is the room that a step of the list has, as with no thought at all (the copy line of the older one is in
    // its own row: mended to the new fact, b4720; it asked for more room before).
    for at in [4, 6] {
        assert_eq!(off[at].gap, gap_above(Some(Kind::Voice), Kind::Voice, false), "the answer {at} is set under the one before it");
    }
    let drawn: f32 = off.iter().filter(|slot| !matches!(slot.shown, Shown::Hidden)).map(|slot| slot.gap).sum();
    let plain = slots_of(Thoughts::On, &without_thoughts(&items));
    assert_eq!(drawn, plain.iter().map(|slot| slot.gap).sum::<f32>(), "the same room in all as with no thought in the items");
    // The first row of the agent's turn is set near the words it answers, whatever stood before it.
    assert_eq!(off[2].gap, gap_above(Some(Kind::User), Kind::Voice, true));
    assert!(on[2].gap > 0.0);
}

#[test]
fn the_slots_with_the_thoughts_left_out_are_the_slots_of_the_items_without_them() {
    // One run of work with a thought in each place it can stand: first, between, last, and apart.
    let cases = [
        vec![user(), thought("a"), tool("1"), said("done"), footer()],
        vec![user(), tool("1"), thought("a"), tool("2"), said("done"), footer()],
        vec![user(), tool("1"), thought("streaming")],
        vec![user(), thought("a"), thought("b"), tool("1"), thought("c"), thought("d")],
        vec![user(), thought("only"), footer()],
        vec![user(), said("A"), thought("a"), tool("1"), said("B"), thought("b"), said("C"), footer()],
        vec![user(), tool("1"), said("A"), thought("a"), said("B"), footer()],
        vec![user(), thought("a"), said("A"), tool("1"), footer(), user(), tool("2"), thought("b"), tool("3"), said("end"), footer()],
    ];
    for items in cases {
        let off = projected(&items, &slots_of(Thoughts::Off, &items));
        let plain = without_thoughts(&items);
        let on = projected(&plain, &slots_of(Thoughts::On, &plain));
        assert_eq!(off, on, "{}", story(&items));
    }
}

#[test]
fn a_thought_that_streams_after_a_call_makes_no_run_of_two_where_it_has_no_row_and_one_group_line_where_it_has() {
    let items = vec![user(), tool("1"), thought("Thinking")];
    let off = slots_of(Thoughts::Off, &items);
    // Cursor's way (fix7_thread_look): a run of one call is that call's row, with no line over it; a thought that has no row is no row of the run.
    assert_eq!(off[1].shown, Shown::Plain, "the call is a run of one: its row, and no line over it");
    assert!(turn::is_bare(1, true, off[1].shut, off[1].worked), "a run of one that is open of itself is still bare, as a lone thought is");
    assert!(matches!(off[2].shown, Shown::Hidden));
    let on = slots_of(Thoughts::On, &items);
    // MENDED to the new fact (b2494, his A987a): with the thought shown, the call and the thought were two rows, no line; they are a group line, `Ran 1 command`, now, as Cursor's are.
    assert_eq!((on[1].shown, on[2].shown), (Shown::Run(2), Shown::Inside(1)), "with the thought shown the call and the thought are one group line");
}

#[test]
fn a_thought_between_two_calls_does_not_cut_their_run_in_two_and_a_lone_one_makes_none() {
    let items = vec![user(), tool("1"), thought("between"), tool("2"), said("done"), footer()];
    let off = slots_of(Thoughts::Off, &items);
    assert_eq!(off[1].shown, Shown::Run(3), "the run goes on over a thought that has no row");
    assert_eq!(off[2].shown, Shown::Hidden);
    assert_eq!(off[3].shown, Shown::Inside(1));
    let alone = vec![user(), thought("only one"), footer()];
    assert!(slots_of(Thoughts::Off, &alone).iter().all(|slot| !matches!(slot.shown, Shown::Run(_) | Shown::Inside(_))), "no line of work for work that is not shown");
    assert!(matches!(slots_of(Thoughts::On, &alone)[1].shown, Shown::Run(1)));
}

#[test]
fn what_the_agent_said_before_a_thought_that_has_no_row_is_folded_as_it_would_be_with_nothing_there() {
    // Said, thought, answer: with the thought shown the first words are said while it worked and the fold takes them in; with it left
    // out there was no work after them, so they stay where they are, as every answer does.
    let items = vec![user(), tool("1"), said("first"), thought("a"), said("answer"), footer()];
    assert_eq!(turn::folded_narration_when(Thoughts::On, &items), vec![false, false, true, false, false, false]);
    assert_eq!(turn::folded_narration_when(Thoughts::Off, &items), vec![false; 6]);
    assert_eq!(turn::folded_narration_when(Thoughts::Off, &without_thoughts(&items)), vec![false; 5]);
    // The work that follows is a call: the words before the thought are taken in either way.
    let worked = vec![user(), tool("1"), said("first"), thought("a"), tool("2"), said("answer"), footer()];
    assert_eq!(turn::folded_narration_when(Thoughts::Off, &worked), vec![false, false, true, false, false, false, false]);
}

#[test]
fn the_end_of_the_conversation_for_the_eye_is_the_last_row_that_is_drawn() {
    let items = vec![user(), said("answer"), thought("still thinking")];
    assert_eq!(last_drawn(&slots_of(Thoughts::On, &items)), Some(2));
    assert_eq!(last_drawn(&slots_of(Thoughts::Off, &items)), Some(1), "a thought with no row is not where the list ends");
}

#[test]
fn the_thoughts_are_still_in_the_items_and_the_strip_counts_neither_way() {
    let items = vec![user(), thought("a"), said("A"), thought("b"), footer()];
    let plain = without_thoughts(&items);
    assert_eq!(items.iter().filter(|item| matches!(item, Item::Thought(_))).count(), 2, "nothing is taken out of the session");
    assert_eq!(marks_of(&items), vec![0]);
    assert_eq!(answers_of(&items), vec![2], "a thought is not one of the answers that the strip has");
    assert_eq!(marks_of(&plain).len(), marks_of(&items).len());
    assert_eq!(answers_of(&plain).len(), answers_of(&items).len());
}

#[test]
fn a_run_that_a_thought_began_begins_with_the_next_thing_and_says_the_same_words() {
    // The line of the run is the row of its first thing: with the thought left out it is the call's row.
    let items = vec![user(), thought("first"), tool("1"), tool("2"), said("done"), footer()];
    let off = slots_of(Thoughts::Off, &items);
    assert_eq!(off[2].shown, Shown::Run(2));
    assert_eq!(off[3].shown, Shown::Inside(2));
    assert!(off[2].shut, "the turn is over and the agent said something after the work: shut, as it was");
    assert_eq!(off[2].worked, slots_of(Thoughts::On, &items)[1].worked, "it tells the same time");
    let tally = |slice: &[Item]| rows::run_tally(slice, 0, |_| false).words();
    assert_eq!(tally(&items[2..4]), tally(&items[1..4]), "the words of the line are the same with the thought in the run or not");
}

// ---- a few hundred turns, made up -----------------------------------------------------------------------------------------------------

/// The same thing for turns that nobody wrote: whatever a turn is made of, the rows with the thoughts left out are the rows of the turn
/// without them.
#[test]
fn any_turn_with_the_thoughts_left_out_is_set_as_the_turn_without_them() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move |most: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % most
    };
    for case in 0..400 {
        let mut items = Vec::new();
        for turn in 0..(1 + next(3)) {
            items.push(user());
            for step in 0..next(8) {
                let n = format!("{case}-{turn}-{step}");
                items.push(match next(5) {
                    0 | 1 => thought(&n),
                    2 | 3 => tool(&n),
                    _ => said(&n),
                });
            }
            if next(4) != 0 {
                items.push(footer());
            }
        }
        let off = projected(&items, &slots_of(Thoughts::Off, &items));
        let plain = without_thoughts(&items);
        let on = projected(&plain, &slots_of(Thoughts::On, &plain));
        assert_eq!(off, on, "case {case}: {}", story(&items));
        let hidden = slots_of(Thoughts::Off, &items);
        assert!(items.iter().zip(&hidden).all(|(item, slot)| !matches!(item, Item::Thought(_)) || matches!(slot.shown, Shown::Hidden)), "case {case}: {}", story(&items));
    }
}

/// The turns that were set before, and a turn that is added: the slots that are set from the last turn on, with the thoughts left out,
/// are the slots that are set from the beginning.
#[test]
fn the_slots_of_the_last_turn_are_set_again_with_the_thoughts_left_out_as_all_of_them_are() {
    let first = vec![user(), thought("a"), tool("1"), said("done"), footer()];
    let mut items = first.clone();
    items.extend([user(), tool("2"), thought("b"), tool("3"), thought("streaming")]);
    for thoughts in [Thoughts::On, Thoughts::Off] {
        let base = slots_when(thoughts, Calls::Every, 0, &first, &[], &chat_tools::Tree::of(&first), 0, &[], None);
        let tree = chat_tools::Tree::of(&items);
        let from_the_turn = slots_when(thoughts, Calls::Every, 0, &items, &[], &tree, first.len(), &base, None);
        assert_eq!(from_the_turn, slots_when(thoughts, Calls::Every, 0, &items, &[], &tree, 0, &[], None), "{thoughts:?}");
    }
}

#[test]
fn a_thought_that_has_no_row_leaves_no_sign_in_what_tells_a_row_from_what_it_was() {
    // It streams: the list is not told of it, since nothing it says is drawn.
    let log_of = |text: &str| chat::ChatLog { items: vec![user(), tool("1"), thought(text)].into(), ..Default::default() };
    let (short, long) = (log_of("a"), log_of("a thought that has grown a good deal since"));
    let (off_short, off_long) = (slots_of(Thoughts::Off, &short.items), slots_of(Thoughts::Off, &long.items));
    assert_eq!(signatures(&short, &off_short), signatures(&long, &off_long), "off: the same rows");
    let (on_short, on_long) = (slots_of(Thoughts::On, &short.items), slots_of(Thoughts::On, &long.items));
    assert_ne!(signatures(&short, &on_short), signatures(&long, &on_long), "on: a thought that grows is measured again");
    assert_ne!(signatures(&short, &off_short)[2], signatures(&short, &on_short)[2], "the row that was a thought and is none is not the same row");
}

// ---- the find -------------------------------------------------------------------------------------------------------------------------

#[test]
fn what_the_agent_thought_is_not_found_while_the_thoughts_have_no_rows_and_is_found_again_when_they_have() {
    let items = vec![user(), thought("The tokenizer drops a newline"), said("Fixed the tokenizer."), tool("tokenizer.rs"), footer()];
    let mut find = find::Find::default();
    find.open(&items);
    find.ask(&items, "tokenizer");
    assert_eq!(find.count(), 3, "the thought, the answer and the call");
    assert!(find.hit(1).is_some());
    find.leave_out_thoughts(true, &items);
    assert_eq!(find.count(), 2, "the answer and the call");
    assert!(find.hit(1).is_none(), "a row that is not there is not lit");
    assert_eq!(find.item(), Some(2));
    // Typed on: the matches are narrowed from the last pass, and still leave the thought out.
    find.ask(&items, "tokenizer.rs");
    assert_eq!(find.count(), 1);
    find.ask(&items, "newline");
    assert_eq!(find.count(), 0, "only the thought says it");
    assert!(find.nothing_found());
    find.leave_out_thoughts(false, &items);
    assert_eq!(find.count(), 1);
    assert_eq!(find.item(), Some(1));
}

#[test]
fn the_find_that_is_asked_before_the_thoughts_are_left_out_forgets_them_when_the_bar_is_shut_and_opened_again() {
    let items = vec![user(), thought("a long thought about parsing"), said("done")];
    let mut find = find::Find::default();
    find.leave_out_thoughts(true, &items);
    find.ask(&items, "parsing");
    find.open(&items);
    assert_eq!(find.count(), 0, "the setting is the Thread's and not the bar's");
    find.close();
    find.open(&items);
    assert_eq!(find.count(), 0);
}
