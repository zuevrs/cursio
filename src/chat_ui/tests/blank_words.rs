//! Words and thoughts that are only blanks have no row and cut nothing (`list_slots::is_blank`). A model that answers beside each of its calls
//! with a text block of `"\n\n"` (DeepSeek through omp and OpenCode does, on every step) put an item of the Thread between every two calls: it took
//! the room of a row above and below it and cut the run of work in two, so that a run of five calls stood as five lines about 66 points apart where
//! the design has 30. The blank stays in the items (the strip, the find, the checkpoints and `turn::said_nothing` count by item), and a row
//! it becomes when more words of the same message come. The window that shows it is `window_tests/blank_words.rs`.

use super::*;

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn thought(text: &str) -> Item {
    Item::Thought(text.into())
}

fn tool(id: &str, kind: &str) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: format!("{kind} {id}"),
        kind: kind.into(),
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

fn slots_of(items: &[Item]) -> Vec<Slot> {
    slots_when(Thoughts::On, Calls::Every, 0, items, &[], &chat_tools::Tree::of(items), 0, &[], None)
}

fn grouped_slots_of(items: &[Item]) -> Vec<Slot> {
    slots_when(Thoughts::On, Calls::Grouped, 0, items, &[], &chat_tools::Tree::of(items), 0, &[], None)
}

/// What omp's own session file holds for the DeepSeek model, by structure: a thought and a call, and beside each step a text block of two newlines.
fn what_omp_sent() -> Vec<Item> {
    vec![
        user(),
        thought("**Looking at the file**"),
        tool("r1", "read"),
        said("\n\n"),
        thought("**Looking again**"),
        tool("r2", "read"),
        said("\n\n"),
        thought("**Running it**"),
        tool("x1", "execute"),
        said("\n\n"),
        tool("x2", "execute"),
        said("The answer."),
    ]
}

fn is_blank_item(item: &Item) -> bool {
    matches!(item, Item::Said(text) | Item::Thought(text) if text.trim().is_empty())
}

fn without_blanks(items: &[Item]) -> Vec<Item> {
    items.iter().filter(|item| !is_blank_item(item)).cloned().collect()
}

/// What a slot says that does not depend on where the items stand among the others: the room above, the head, whether it is shut, the time it
/// tells, the fold, and what it is of a run (a line of this many rows that are drawn, a row inside, nothing, or a plain row).
#[derive(Debug, PartialEq)]
struct Look {
    gap: f32,
    head: bool,
    shut: bool,
    worked: Option<u64>,
    fold: chat::Fold,
    kind: &'static str,
    drawn: usize,
    over: bool,
}

/// For each item that is no blank: how it is set (see `Look`), with the rows of a run counted as the ones that are drawn.
fn projected(items: &[Item], slots: &[Slot]) -> Vec<Look> {
    let mut out = Vec::new();
    for (at, (item, slot)) in items.iter().zip(slots).enumerate() {
        if is_blank_item(item) {
            continue;
        }
        let (kind, drawn) = match slot.shown {
            Shown::Plain => ("plain", 0),
            Shown::Run(count) => ("run", items[at..at + count].iter().filter(|item| !is_blank_item(item)).count()),
            Shown::Inside(_) => ("inside", 0),
            Shown::Hidden => ("hidden", 0),
        };
        out.push(Look { gap: slot.gap, head: slot.head, shut: slot.shut, worked: slot.worked, fold: slot.fold, kind, drawn, over: slot.over });
    }
    out
}

fn story(items: &[Item]) -> String {
    items
        .iter()
        .map(|item| match item {
            Item::User { .. } => "user".to_string(),
            Item::Said(text) if text.trim().is_empty() => "blank".to_string(),
            Item::Said(_) => "said".to_string(),
            Item::Thought(text) if text.trim().is_empty() => "blank-thought".to_string(),
            Item::Thought(_) => "thought".to_string(),
            Item::Tool(_) => "tool".to_string(),
            Item::Footer { .. } => "footer".to_string(),
            _ => "other".to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn the_blanks_beside_each_call_of_a_model_are_no_rows_and_the_work_is_one_run() {
    let items = what_omp_sent();
    let slots = slots_of(&items);
    // One run: its line is the first thing of the work, and it holds everything to the last call.
    assert_eq!(slots[1].shown, Shown::Run(10), "{:?}", slots.iter().map(|slot| slot.shown).collect::<Vec<_>>());
    assert_eq!(slots.iter().filter(|slot| matches!(slot.shown, Shown::Run(_))).count(), 1, "one run, not one for each step");
    for at in [3, 6, 9] {
        assert_eq!(slots[at].shown, Shown::Hidden, "the blank {at} has no row");
        assert_eq!(slots[at].gap, 0.0, "and takes no room");
    }
    for at in [2, 4, 5, 7, 8, 10] {
        assert_eq!(slots[at].shown, Shown::Inside(1), "the item {at} is in the run");
        assert_eq!(slots[at].gap, S1, "and is a tight row of it: {:?}", slots[at]);
    }
    assert_eq!(slots[11].shown, Shown::Plain, "the answer is the answer");
    assert_eq!(slots[11].gap, gap_above(Some(Kind::Work), Kind::Voice, false), "a step under the work, and not under a blank that had a step of its own");
    assert!(!slots[1].shut, "the turn goes on: the run is open");
    // Set as they are with the blanks away, the way every other pin of this file says it.
    assert_eq!(projected(&items, &slots), projected(&without_blanks(&items), &slots_of(&without_blanks(&items))), "{}", story(&items));
    // In the Thread of a person (`Calls::Grouped`) the same: one closed line of the whole run, not a line for each call.
    let grouped = grouped_slots_of(&items);
    assert_eq!(grouped.iter().filter(|slot| matches!(slot.shown, Shown::Run(_))).count(), 1, "one line of work, not five");
    assert_eq!(grouped[1].shown, Shown::Run(10));
    assert_eq!(projected(&items, &grouped), projected(&without_blanks(&items), &grouped_slots_of(&without_blanks(&items))));
}

#[test]
fn the_run_of_a_turn_that_is_over_is_one_run_too_and_a_blank_is_no_answer() {
    // The answer comes after the work: the run is shut, as it is with no blank in it.
    let mut over = what_omp_sent();
    over.push(footer());
    let slots = slots_of(&over);
    assert_eq!(slots[1].shown, Shown::Run(10));
    assert!(slots[1].shut, "the turn is over and the agent said something after the work");
    assert_eq!(slots[1].worked, Some(7), "and it is the only run of the turn, so it tells how long it took");
    // The blank is all that the agent said after the work: there is no answer, so nothing is shut over the work that is all there is.
    let only_blanks = vec![user(), tool("1", "read"), tool("2", "read"), said("\n\n"), footer()];
    let slots = slots_of(&only_blanks);
    assert_eq!(slots[1].shown, Shown::Run(2));
    assert!(!slots[1].shut, "work and a blank is work and nothing said: the run stays open, as it would with no blank");
    assert_eq!(slots[3].shown, Shown::Hidden);
    assert_eq!(projected(&only_blanks, &slots), projected(&without_blanks(&only_blanks), &slots_of(&without_blanks(&only_blanks))));
}

#[test]
fn a_blank_that_gets_more_words_is_a_row_at_once_and_the_item_is_the_same_item() {
    let mut log = chat::ChatLog::default();
    log.apply(chat::Event::User { text: "go".into(), queued: false, files: Vec::new() });
    log.apply(chat::Event::Said { text: "\n\n".into(), fresh: true });
    assert_eq!(log.items.len(), 2);
    assert_eq!(slots_of(&log.items)[1].shown, Shown::Hidden, "two newlines are no words yet");
    log.apply(chat::Event::Said { text: "text".into(), fresh: false });
    assert_eq!(log.items.len(), 2, "a later chunk of the message is that item, not another");
    let slots = slots_of(&log.items);
    assert_eq!(slots[1].shown, Shown::Plain, "with words in it it is a row");
    assert_eq!(slots[1].gap, gap_above(Some(Kind::User), Kind::Voice, true));
    // An indented block that comes in two chunks: the first is the blank, the second is code.
    let mut code = chat::ChatLog::default();
    code.apply(chat::Event::User { text: "go".into(), queued: false, files: Vec::new() });
    code.apply(chat::Event::Said { text: "    ".into(), fresh: true });
    assert_eq!(slots_of(&code.items)[1].shown, Shown::Hidden);
    code.apply(chat::Event::Said { text: "fn main() {}".into(), fresh: false });
    assert_eq!(code.items.len(), 2);
    assert_eq!(slots_of(&code.items)[1].shown, Shown::Plain);
    assert!(matches!(&code.items[1], Item::Said(text) if text == "    fn main() {}"), "the blanks are still in front of the code: {:?}", code.items[1]);
}

#[test]
fn a_blank_between_two_answers_leaves_one_gap_and_not_two() {
    let items = vec![user(), said("one"), said("\n\n"), said("two"), footer()];
    let slots = slots_of(&items);
    assert_eq!(slots[2].shown, Shown::Hidden);
    assert_eq!(slots[2].gap, 0.0);
    let alone = slots_of(&[user(), said("one"), said("two"), footer()]);
    assert_eq!(slots[3].gap, alone[2].gap, "the room between the answers is the one that two answers have");
    // DELETED (rule 8, a pin of look, b4720): `slots[3].gap == gap_above(Voice, Voice).max(STRIP_GAP)`, the copy line's room; the line hangs over the step now, and the line above is what holds.
    // The copy line of the first answer hangs over the step above the second, past the blank, as it does with none.
    assert_eq!((slots[1].over, slots[3].over), (alone[1].over, alone[2].over));
    assert!(slots[1].over, "the first answer keeps no room of its own under it: the second is the row after it");
}

#[test]
fn a_blank_at_the_end_while_the_agent_works_is_not_where_the_list_ends() {
    let items = vec![user(), tool("1", "read"), said("\n\n")];
    let slots = slots_of(&items);
    assert_eq!(last_drawn(&slots), Some(1), "the live line stands under the call, in the place of the blank");
    assert_eq!(slots[2].shown, Shown::Hidden);
    // And the row of the call is a plain row, as it is with nothing after it.
    assert_eq!(slots[1].shown, Shown::Plain);
}

#[test]
fn every_kind_of_blank_is_one_and_what_only_looks_like_nothing_is_not() {
    for blank in ["\n\n", "\n", " ", "    ", "\t\t", "\u{a0}", "\u{2003}\n\u{a0}\t", "\r\n\r\n", " \n \n "] {
        let items = vec![user(), tool("1", "read"), said(blank), tool("2", "read"), footer()];
        let slots = slots_of(&items);
        assert_eq!(slots[2].shown, Shown::Hidden, "{blank:?} is a blank");
        assert_eq!(slots[1].shown, Shown::Run(3), "{blank:?} does not cut the run");
        assert!(turn::said_nothing(&[user(), said(blank), footer()], 0, 2), "{blank:?}: the turn that said it said nothing, as the line of an empty turn says");
    }
    // A mark, a zero-width joiner of an emoji and a word are what a person can see, or a sign that a person means: they are rows.
    for words in ["x", "\n\n- a\n", "\u{200d}", ".", "\u{2022}"] {
        let items = vec![user(), tool("1", "read"), said(words), tool("2", "read"), footer()];
        let slots = slots_of(&items);
        let drawn = !matches!(slots[2].shown, Shown::Hidden);
        assert_eq!(drawn, !words.trim().is_empty(), "{words:?}");
    }
}

#[test]
fn a_turn_of_nothing_but_blanks_says_nothing_and_has_one_quiet_line_and_no_row_above_it() {
    let items = vec![user(), said("\n\n"), thought(" \n"), said("\t"), footer()];
    assert!(turn::said_nothing(&items, 0, 4), "the turn that said only blanks said nothing");
    let slots = slots_of(&items);
    for at in [1, 2, 3] {
        assert_eq!(slots[at].shown, Shown::Hidden, "item {at}");
        assert_eq!(slots[at].gap, 0.0);
    }
    assert_eq!(slots[4].gap, 0.0, "the end of a turn is close to what it ends");
    assert_eq!(last_drawn(&slots), Some(4));
    // They are all still in the items, which is what the strip, the find and the checkpoint rows count by.
    assert_eq!(items.iter().filter(|item| is_blank_item(item)).count(), 3);
}

#[test]
fn a_blank_thought_has_no_row_either_and_does_not_begin_or_cut_a_run() {
    let items = vec![user(), thought("\n\n"), tool("1", "read"), thought(""), tool("2", "read"), thought("  "), said("done"), footer()];
    let slots = slots_of(&items);
    for at in [1, 3, 5] {
        assert_eq!(slots[at].shown, Shown::Hidden, "the thought {at} has nothing to show");
    }
    assert_eq!(slots[2].shown, Shown::Run(3), "the run is the two calls, which begins at the first and ends at the last: {:?}", slots.iter().map(|slot| slot.shown).collect::<Vec<_>>());
    assert_eq!(slots[4].shown, Shown::Inside(2));
    assert_eq!(projected(&items, &slots), projected(&without_blanks(&items), &slots_of(&without_blanks(&items))), "{}", story(&items));
}

#[test]
fn the_slots_of_the_last_turn_are_set_again_with_blanks_in_it_as_all_of_them_are() {
    let first = vec![user(), thought("a"), tool("1", "read"), said("\n\n"), tool("2", "read"), said("done"), footer()];
    let mut items = first.clone();
    items.extend([user(), tool("3", "read"), said("\n\n"), thought("b"), tool("4", "execute"), said("\n\n")]);
    for calls in [Calls::Every, Calls::Grouped] {
        let base = slots_when(Thoughts::On, calls, 0, &first, &[], &chat_tools::Tree::of(&first), 0, &[], None);
        let tree = chat_tools::Tree::of(&items);
        let from_the_turn = slots_when(Thoughts::On, calls, 0, &items, &[], &tree, first.len(), &base, None);
        assert_eq!(from_the_turn, slots_when(Thoughts::On, calls, 0, &items, &[], &tree, 0, &[], None), "{calls:?}");
    }
    // The copy line of an answer that is followed by a blank and then by the next turn: the answer's room goes to the row after it, from either start.
    let answered = vec![user(), tool("1", "read"), said("the answer"), said("\n\n"), footer()];
    let mut next = answered.clone();
    next.extend([user(), tool("2", "read")]);
    let base = slots_of(&answered);
    let tree = chat_tools::Tree::of(&next);
    let from_the_turn = slots_when(Thoughts::On, Calls::Every, 0, &next, &[], &tree, answered.len(), &base, None);
    assert_eq!(from_the_turn, slots_when(Thoughts::On, Calls::Every, 0, &next, &[], &tree, 0, &[], None), "the answer before the blank is marked again");
}

#[test]
fn what_is_said_while_a_turn_that_is_over_worked_is_folded_with_or_without_the_blank_beside_it() {
    let items = vec![user(), tool("1", "read"), said("\n\n"), said("I will read it"), tool("2", "read"), said("\n\n"), said("done"), footer()];
    let narration = turn::folded_narration(&items);
    assert_eq!(narration, vec![false, false, false, true, false, false, false, false], "only the words that are said between work are taken in; a blank is neither");
    let plain = without_blanks(&items);
    assert_eq!(turn::folded_narration(&plain), vec![false, false, true, false, false, false]);
}

/// The same thing for turns that nobody wrote: whatever a turn is made of, the rows with blanks put in it are the rows of the turn without them.
#[test]
fn any_turn_with_blanks_in_it_is_set_as_the_turn_without_them() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = move |most: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % most
    };
    let blanks = ["\n\n", "\n", " ", "    ", "\t", "\u{a0}"];
    for case in 0..400 {
        let mut items = Vec::new();
        for turn in 0..(1 + next(3)) {
            items.push(user());
            for step in 0..next(9) {
                let n = format!("{case}-{turn}-{step}");
                items.push(match next(7) {
                    0 => thought(&n),
                    1 | 2 => tool(&n, "read"),
                    3 => said(&n),
                    4 | 5 => said(blanks[next(blanks.len() as u64) as usize]),
                    _ => thought(blanks[next(blanks.len() as u64) as usize]),
                });
            }
            if next(4) != 0 {
                items.push(footer());
            }
        }
        for calls in [Calls::Every, Calls::Grouped] {
            let with = slots_when(Thoughts::On, calls, 0, &items, &[], &chat_tools::Tree::of(&items), 0, &[], None);
            let plain = without_blanks(&items);
            let without = slots_when(Thoughts::On, calls, 0, &plain, &[], &chat_tools::Tree::of(&plain), 0, &[], None);
            assert_eq!(projected(&items, &with), projected(&plain, &without), "case {case}, {calls:?}: {}", story(&items));
            assert!(items.iter().zip(&with).all(|(item, slot)| !is_blank_item(item) || matches!(slot.shown, Shown::Hidden)), "case {case}, {calls:?}: {}", story(&items));
        }
    }
}
