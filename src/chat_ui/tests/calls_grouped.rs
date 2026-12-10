//! How the work of a turn is set among the rows with the choice `Grouped / Every call` (`build120_thread_calm`, t2; his form `thread_calm`, Q2 A):
//! as data, in `slots_when`, with no window. `Grouped` makes a run of two or more rows of work one line that is shut from the first call to the
//! end of the turn and after it, folds no narration into it and says no time over it; `Every` is the Thread as it was set before the choice.

use super::*;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn thought(text: &str) -> Item {
    Item::Thought(text.into())
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn read(n: usize) -> Item {
    Item::Tool(Tool {
        id: format!("r{n}"),
        title: format!("Read src/file{n}.rs"),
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
    Item::Footer { how: How::Fine, words: "done".into(), secs: 9 }
}

fn set(calls: Calls, items: &[Item], from: usize, prev: &[Slot]) -> Vec<Slot> {
    slots_when(Thoughts::On, calls, 0, items, &[], &chat_tools::Tree::of(items), from, prev, None)
}

/// The turn that ends well: a question, a thought and forty reads, the answer and the end.
fn forty() -> Vec<Item> {
    let mut items = vec![user("go"), thought("Mapping the loader")];
    items.extend((1..=40).map(read));
    items.push(said("Read forty files."));
    items.push(footer());
    items
}

#[test]
fn forty_calls_are_one_run_that_is_shut_while_the_turn_goes_on_and_after_it_and_says_no_time() {
    let items = forty();
    for end in [items.len() - 2, items.len() - 1, items.len()] {
        // With no answer yet (the turn goes on), with the answer, and with the end of the turn.
        let slots = set(Calls::Grouped, &items[..end], 0, &[]);
        assert_eq!(slots[1].shown, Shown::Run(41), "the first {end} items: one run of the thought and the forty reads");
        assert!(slots[2..=41].iter().all(|slot| slot.shown == Shown::Inside(1)), "the forty reads are inside it");
        assert!(slots[1..=41].iter().all(|slot| slot.shut), "it is shut in the turn that goes on, as it is in the turn that is over");
        assert_eq!(slots[1].worked, None, "and no time is said over it: the footer says how long the turn took");
    }
}

#[test]
fn every_call_is_the_run_of_before_open_while_the_turn_goes_on_and_shut_with_its_time_after_it() {
    let items = forty();
    let going = set(Calls::Every, &items[..items.len() - 2], 0, &[]);
    assert_eq!(going[1].shown, Shown::Run(41));
    assert!(!going[1].shut && going[1].worked.is_none(), "open while the turn goes on");
    let over = set(Calls::Every, &items, 0, &[]);
    assert!(over[1].shut && over[1].worked.is_some(), "shut, with the time of the turn, at its end");
}

#[test]
fn what_the_agent_says_between_calls_ends_a_run_and_is_folded_into_none() {
    let items = vec![user("go"), read(1), read(2), said("I read the first two."), read(3), read(4), said("That is all."), footer()];
    let grouped = set(Calls::Grouped, &items, 0, &[]);
    assert_eq!((grouped[1].shown, grouped[2].shown), (Shown::Run(2), Shown::Inside(1)));
    assert_eq!(grouped[3].shown, Shown::Plain, "what was said stands where it was said, at the end of the turn too");
    assert_eq!((grouped[4].shown, grouped[5].shown), (Shown::Run(2), Shown::Inside(4)), "and the next call begins a new line");
    assert_eq!(grouped[6].shown, Shown::Plain);
    // Every call folds it into the run once the turn is over, as before the choice.
    let every = set(Calls::Every, &items, 0, &[]);
    assert!(matches!(every[1].shown, Shown::Run(n) if n > 2), "folded: {:?}", every[1].shown);
}

#[test]
fn a_run_is_two_rows_of_work_or_more_and_one_row_stands_as_it_is() {
    let one_thought = [user("go"), thought("hmm")];
    assert_eq!(set(Calls::Grouped, &one_thought, 0, &[])[1].shown, Shown::Plain, "a thought that is alone is its row");
    let one_call = [user("go"), read(1)];
    assert_eq!(set(Calls::Grouped, &one_call, 0, &[])[1].shown, Shown::Plain, "a call that is alone is its row");
    let thought_and_call = [user("go"), thought("hmm"), read(1)];
    assert_eq!(set(Calls::Grouped, &thought_and_call, 0, &[])[1].shown, Shown::Run(2), "a thought and a call are two rows of work: one line");
    // MENDED to the new fact (b2494, his A987a): with every call set as a row they were two rows with nothing over them, before the choice; a thought with ONE call is a group line in both ways now.
    assert_eq!(set(Calls::Every, &thought_and_call, 0, &[])[1].shown, Shown::Run(2), "every call has its row, and the thought and the call are one line over them all the same");
    let two_thoughts = [user("go"), thought("a"), thought("b")];
    assert_eq!(set(Calls::Grouped, &two_thoughts, 0, &[])[1].shown, Shown::Run(2));
    // A thought that has no row (`Show thinking` off) is no row of work: a call and such a thought are one row.
    let hidden = slots_when(Thoughts::Off, Calls::Grouped, 0, &thought_and_call, &[], &chat_tools::Tree::of(&thought_and_call), 0, &[], None);
    assert_eq!(hidden[2].shown, Shown::Plain);
}

#[test]
fn the_slots_of_the_last_turn_set_on_the_ones_before_are_the_slots_of_the_whole_in_either_way() {
    let mut items = forty();
    let first_turn = items.len();
    items.extend([user("and again"), thought("again"), read(41), read(42), said("Two more.")]);
    for calls in [Calls::Grouped, Calls::Every] {
        let before = set(calls, &items[..first_turn], 0, &[]);
        let tail = set(calls, &items, first_turn, &before);
        assert_eq!(tail, set(calls, &items, 0, &[]), "{calls:?}: the rows of the added turn on the earlier ones are the rows of the whole");
    }
}

#[test]
fn the_end_waits_for_a_fold_only_where_the_work_folds_when_the_turn_ends() {
    let items = forty();
    let grouped = set(Calls::Grouped, &items, 0, &[]);
    let every = set(Calls::Every, &items, 0, &[]);
    assert!(!rest::work_folds(Calls::Grouped, &grouped[1..]), "grouped work is shut from the first: nothing folds when the turn ends");
    assert!(rest::work_folds(Calls::Every, &every[1..]), "work that is set one row for each call folds into its line at the end");
    let going = set(Calls::Every, &items[..items.len() - 2], 0, &[]);
    assert!(!rest::work_folds(Calls::Every, &going[1..]), "and has not folded while the turn goes on");
}
