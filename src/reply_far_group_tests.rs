//! The workers of a Manager that run on other Computers, as rows of the list of one reply (`Far` in `reply_group.rs`): none is ticked for the person, each is told by its assignment and never by the
//! number of its pane, the preview names where each ticked row goes, and the rows are read again as the Manager's ledger changes without a tick moving. Plain data: no window, no Computer, no ledger,
//! nothing is sent.

use super::*;

/// A Thread on this computer that is free, named `name`.
fn here(pane: u32, name: &str) -> Candidate {
    Candidate {
        pane,
        who: Who { host: String::new(), project: "/w/app".into(), agent: "claude".into(), account: String::new(), session: Some(format!("s{pane}")) },
        tab: name.into(),
        folder: "app".into(),
        computer: "This Mac".into(),
        agent: "Claude Code".into(),
        how: String::new(),
        stand: Stand::Free,
        takes: Takes { here: true, pictures: true },
        far: None,
    }
}

/// The worker that the assignment `id` started on the Computer `computer`, as its Manager's ledger holds it: the pane there and the process that a look bound to that pane.
fn there(id: &str, computer: &str, pane: u32, name: &str) -> Candidate {
    Candidate {
        pane,
        who: Who { host: computer.into(), project: "app".into(), agent: "claude".into(), account: String::new(), session: None },
        tab: name.into(),
        folder: "app".into(),
        computer: computer.into(),
        agent: "claude".into(),
        how: String::new(),
        stand: Stand::Free,
        takes: Takes { here: false, pictures: false },
        far: Some(Far { id: id.into(), bound: Some(Bound { server: 100, pid: 1_000 + pane }) }),
    }
}

fn blocked(mut cand: Candidate, block: Block) -> Candidate {
    cand.stand = Stand::Blocked(block);
    cand
}

fn delivery(group: &Group, at: usize) -> Delivery {
    group.row(at).unwrap().delivery.clone()
}

fn ticks(group: &Group) -> Vec<bool> {
    group.rows().iter().map(|row| row.ticked).collect()
}

#[test]
fn a_worker_on_another_computer_is_listed_and_is_never_ticked_for_the_person() {
    let group = Group::gather(vec![here(7, "ui"), there("a-1", "box", 12, "api"), there("a-2", "devbox", 4, "docs")]);
    assert_eq!(ticks(&group), [true, false, false], "a Thread of this window that can take it is ticked as before, a worker on another Computer only where the person ticks it");
    assert!(group.has_far());
    assert!(!Group::gather(vec![here(7, "ui")]).has_far());
    assert_eq!(group.preview().goes, ["ui (This Mac #7)"], "nothing is said to go to a row that nobody ticked");
}

#[test]
fn only_the_workers_that_the_person_ticks_are_tried_and_the_preview_names_each_by_its_computer_and_pane() {
    let mut group = Group::gather(vec![there("a-1", "box", 12, "api"), there("a-2", "box", 13, "web"), there("a-3", "devbox", 4, "docs")]);
    assert_eq!(group.begin(), Err(Declined::Nobody), "nothing is ticked: nothing is sent, and the sheet stays as it is");
    assert_eq!(group.phase(), Phase::Writing);
    assert!(group.toggle(0));
    assert!(group.toggle(2));
    let preview = group.preview();
    assert_eq!(preview.goes, ["api (box #12)", "docs (devbox #4)"]);
    assert!(preview.left_out.is_empty());
    assert!(preview.goes_words().is_some_and(|words| words.contains("api (box #12)") && words.contains("docs (devbox #4)")));
    assert_eq!(preview.left_words(), None);
    assert_eq!(group.begin(), Ok(vec![0, 2]), "the row that nobody ticked is not tried");
    assert_eq!(group.counts().left_out, 1, "and it is said to be left out");
    assert_eq!(delivery(&group, 1), Delivery::Waiting);
}

#[test]
fn a_worker_that_cannot_take_a_reply_is_listed_with_its_reason_and_cannot_be_ticked() {
    let mut group = Group::gather(vec![
        blocked(there("a-1", "box", 12, "api"), Block::Asking),
        blocked(there("a-2", "box", 13, "web"), Block::Unconfirmed),
        blocked(there("a-3", "box", 14, "db"), Block::Ended),
    ]);
    for at in 0..3 {
        assert!(!group.toggle(at), "row {at}: a worker that cannot take it is not ticked by a press");
    }
    assert_eq!(ticks(&group), [false, false, false]);
    let says = group.row(1).unwrap().says(Phase::Writing, &[]);
    assert_eq!((says.word.as_str(), says.ink), (Block::Unconfirmed.words(), Ink::Warn), "the row says why, in the words that a Thread's row says it with");
    assert_eq!(group.begin(), Err(Declined::Nobody));
}

#[test]
fn a_ticked_worker_that_cannot_take_it_now_stays_ticked_and_the_preview_names_it_with_its_reason() {
    let mut group = Group::gather(vec![here(7, "ui"), there("a-1", "box", 12, "api"), there("a-2", "devbox", 4, "docs")]);
    assert!(group.toggle(1));
    assert!(group.toggle(2));
    assert!(group.far_refresh(&[blocked(there("a-1", "box", 12, "api"), Block::Asking), there("a-2", "devbox", 4, "docs")]));
    assert_eq!(ticks(&group), [true, true, true], "what the person ticked is theirs to change, and the sheet never does");
    let preview = group.preview();
    assert_eq!(preview.goes, ["ui (This Mac #7)", "docs (devbox #4)"]);
    assert_eq!(preview.left_out, [("api (box #12)".to_string(), Block::Asking.words().to_string())]);
    assert!(preview.left_words().is_some_and(|words| words.contains("api (box #12)") && words.contains(Block::Asking.words())));
    assert!(group.toggle(1), "a tick on a row that cannot take it now may be taken back");
    assert_eq!(ticks(&group), [true, false, true]);
}

#[test]
fn two_workers_with_one_pane_number_and_a_thread_of_this_window_with_that_number_are_three_rows() {
    let group = Group::gather(vec![here(12, "api"), there("a-1", "box", 12, "api"), there("a-2", "devbox", 12, "api")]);
    assert_eq!(group.rows().len(), 3, "a number is a pane of one Computer's session server only: it makes no two rows one");
    assert_eq!(group.merged(), 0);
    let ids: Vec<Option<&str>> = group.rows().iter().map(|row| row.cand.far.as_ref().map(|far| far.id.as_str())).collect();
    assert_eq!(ids, [None, Some("a-1"), Some("a-2")], "each is itself by its assignment");
    let labels: Vec<&str> = group.rows().iter().map(|row| row.label.as_str()).collect();
    assert_ne!(labels[0], labels[1], "the Thread of this window and the worker on box are told apart");
    assert_ne!(labels[1], labels[2], "and so are the same pane number on two Computers");
    let again = Group::gather(vec![there("a-1", "box", 12, "api"), there("a-3", "box", 12, "api")]);
    assert_eq!(again.rows().len(), 2, "two assignments that were given one pane number by two runs of one Computer's server are two workers");
}

#[test]
fn a_worker_listed_twice_by_one_assignment_is_one_row() {
    let group = Group::gather(vec![there("a-1", "box", 12, "api"), there("a-1", "box", 12, "api")]);
    assert_eq!(group.rows().len(), 1);
    assert_eq!(group.merged(), 1);
}

#[test]
fn a_row_is_followed_by_its_assignment_and_never_to_another_pane_computer_or_process() {
    fn listed() -> Group {
        let mut group = Group::gather(vec![there("a-1", "box", 12, "api")]);
        assert!(group.toggle(0));
        group
    }
    let in_another_pane = {
        let mut cand = there("a-1", "box", 12, "api");
        cand.pane = 13;
        cand
    };
    let on_another_computer = {
        let mut cand = there("a-1", "box", 12, "api");
        cand.who.host = "devbox".into();
        cand.computer = "devbox".into();
        cand
    };
    let in_another_run = {
        let mut cand = there("a-1", "box", 12, "api");
        cand.far = Some(Far { id: "a-1".into(), bound: Some(Bound { server: 101, pid: 1_012 }) });
        cand
    };
    let with_another_process = {
        let mut cand = there("a-1", "box", 12, "api");
        cand.far = Some(Far { id: "a-1".into(), bound: Some(Bound { server: 100, pid: 77 }) });
        cand
    };
    let heard_of = [(in_another_pane, "pane"), (on_another_computer, "Computer"), (in_another_run, "run"), (with_another_process, "process")];
    for (cand, what) in heard_of {
        let mut group = listed();
        assert!(group.far_refresh(&[cand]), "{what}: the row stands as closed");
        let row = group.row(0).unwrap();
        assert_eq!(row.cand.stand, Stand::Blocked(Block::Gone), "{what}");
        assert_eq!((row.cand.pane, row.cand.who.host.as_str()), (12, "box"), "{what}: the row is not moved to where the number is now");
        assert_eq!(row.cand.far.as_ref().and_then(|far| far.bound.clone()), Some(Bound { server: 100, pid: 1_012 }), "{what}: nor is it bound to another process");
        assert!(row.ticked, "{what}: the tick is the person's");
        assert!(group.preview().goes.is_empty(), "{what}: and nothing is said to go there");
    }
    // The worker is not in the ledger any more, and another one has its number: the row is closed, and the other worker is not a row.
    let mut group = listed();
    assert!(group.far_refresh(&[there("a-2", "box", 12, "web")]));
    assert_eq!(group.rows().len(), 1, "a worker that was not listed is not added to a list that is being read");
    assert_eq!(group.row(0).unwrap().cand.stand, Stand::Blocked(Block::Gone));
    assert_eq!(group.row(0).unwrap().cand.tab, "api");
}

#[test]
fn a_worker_that_a_look_bound_after_it_was_listed_is_bound_in_the_list_and_its_tick_is_left_alone() {
    let mut unbound = blocked(there("a-1", "box", 12, "api"), Block::Starting);
    unbound.far = Some(Far { id: "a-1".into(), bound: None });
    let mut group = Group::gather(vec![unbound.clone()]);
    assert!(!group.toggle(0), "while nothing confirms the pane it cannot be ticked");
    assert!(group.far_refresh(&[there("a-1", "box", 12, "api")]));
    let row = group.row(0).unwrap();
    assert_eq!(row.cand.far.as_ref().and_then(|far| far.bound.clone()), Some(Bound { server: 100, pid: 1_012 }));
    assert_eq!((row.cand.stand, row.ticked), (Stand::Free, false), "it can be ticked now, and is not, until the person does");
    assert!(group.toggle(0));
    assert!(!group.far_refresh(&[there("a-1", "box", 12, "api")]), "reading the same ledger again changes nothing");
    // A ledger that says nothing of the binding does not take away the one that was found.
    group.far_refresh(&[unbound]);
    assert_eq!(group.row(0).unwrap().cand.far.as_ref().and_then(|far| far.bound.clone()), Some(Bound { server: 100, pid: 1_012 }));
    assert!(group.row(0).unwrap().ticked);
}

#[test]
fn the_threads_of_this_window_are_not_read_as_workers_of_the_ledger() {
    let mut group = Group::gather(vec![here(12, "api"), there("a-1", "box", 12, "api")]);
    assert!(group.toggle(1));
    assert!(group.far_refresh(&[]), "the worker is gone from the ledger");
    assert_eq!(group.row(0).unwrap().cand.stand, Stand::Free, "the Thread that has that pane number here is untouched");
    assert_eq!(group.row(1).unwrap().cand.stand, Stand::Blocked(Block::Gone));
    assert_eq!(ticks(&group), [true, true]);
    assert!(!group.far_refresh(&[]), "and a second look at the same ledger says nothing new");
    let mut only_here = Group::gather(vec![here(12, "api")]);
    assert!(!only_here.far_refresh(&[there("a-1", "box", 12, "api")]), "a list with no worker on another Computer is not changed by one");
}

#[test]
fn what_became_of_the_words_of_a_worker_is_what_its_pass_says_and_the_rows_that_were_not_sent_say_nothing() {
    let mut group = Group::gather(vec![here(7, "ui"), there("a-1", "box", 12, "api"), there("a-2", "devbox", 4, "docs"), there("a-3", "devbox", 5, "db")]);
    assert!(group.toggle(1));
    assert!(group.toggle(2));
    assert_eq!(group.begin(), Ok(vec![0, 1, 2]));
    assert!(!group.far_ended(1, FarEnd::Taken(Way::Turn)), "an answer that comes before the words went moves nothing");
    group.far_sending(1);
    group.far_sending(2);
    assert_eq!((delivery(&group, 1), delivery(&group, 2)), (Delivery::Sending, Delivery::Sending));
    assert_eq!(group.counts().sending, 2);
    assert!(group.far_ended(1, FarEnd::Taken(Way::Turn)));
    assert!(group.far_ended(2, FarEnd::Taken(Way::Queue)));
    assert_eq!((delivery(&group, 1), delivery(&group, 2)), (Delivery::Acknowledged, Delivery::Queued));
    assert_eq!((delivery(&group, 0), delivery(&group, 3)), (Delivery::Waiting, Delivery::Waiting), "a row that was not told is not moved by any answer");
    assert!(!group.far_ended(1, FarEnd::Refused(Why::Said("no".into()))), "a second answer for a row that has its answer says nothing");
    assert!(!group.far_ended(3, FarEnd::Taken(Way::Turn)), "nor does an answer for a row that was never tried");
    assert_eq!(delivery(&group, 1), Delivery::Acknowledged);
    let counts = group.counts();
    assert_eq!((counts.received, counts.queued, counts.sending, counts.left_out), (1, 1, 0, 1));
    assert!(group.is_settled());
}

#[test]
fn a_worker_that_refused_is_tried_again_by_a_pick_of_the_person_and_one_that_moved_or_may_have_it_is_not() {
    let mut group = Group::gather(vec![there("a-1", "box", 12, "api"), there("a-2", "box", 13, "web"), there("a-3", "box", 14, "db"), there("a-4", "box", 15, "ui")]);
    for at in 0..4 {
        assert!(group.toggle(at));
    }
    assert_eq!(group.begin(), Ok(vec![0, 1, 2, 3]));
    for at in 0..4 {
        group.far_sending(at);
    }
    assert!(group.far_ended(0, FarEnd::Refused(Why::Said("it is busy".into()))));
    assert!(group.far_ended(1, FarEnd::Refused(Why::Moved(Moved::Conversation))));
    assert!(group.far_ended(2, FarEnd::Lost));
    assert!(group.far_ended(3, FarEnd::Refused(Why::Block(Block::Asking))));
    assert_eq!(delivery(&group, 2), Delivery::Unknown, "an answer that did not come is not a refusal");
    assert_eq!(group.again(), Err(Declined::Nobody), "nothing is tried again unless the person picked it");
    assert!(group.pick_again(0, true));
    assert!(!group.pick_again(1, true), "a worker that is another one now is not tried again from a list that named the old one");
    assert!(!group.pick_again(2, true), "and one that may have it is never offered the same words again");
    assert!(group.pick_again(3, true));
    assert_eq!(group.again(), Ok(vec![0, 3]));
    group.far_sending(0);
    assert_eq!(group.row(0).unwrap().tries, 2);
    assert_eq!(group.again(), Err(Declined::Going), "a try that is on its way is waited for");
    assert!(group.far_ended(0, FarEnd::Taken(Way::Turn)));
    assert_eq!(delivery(&group, 0), Delivery::Acknowledged);
}
