//! A reply that did not reach some Threads comes back for those Threads alone (`reply_group.rs`: `Group::unreached` and `Group::back_to`), as plain data: who is named, who is found again in the next
//! list, who is ticked there, who is never named because another door of the Thread holds the message, and who is let go when a list that held them is left (`Group::still_unreached`).

use super::*;

/// A Thread on this computer that is free, in the folder `alpha`, whose conversation has the name `session`.
fn thread(pane: u32, session: &str) -> Candidate {
    Candidate {
        pane,
        who: Who { host: String::new(), project: "/w/alpha".into(), agent: "claude".into(), account: String::new(), session: Some(session.into()) },
        tab: format!("Thread {pane}"),
        folder: "alpha".into(),
        computer: "This Mac".into(),
        agent: "Claude Code".into(),
        how: String::new(),
        stand: Stand::Free,
        takes: Takes { here: true, pictures: true },
        far: None,
    }
}

fn panes(found: &[Candidate]) -> Vec<u32> {
    found.iter().map(|cand| cand.pane).collect()
}

fn ticks(group: &Group) -> Vec<bool> {
    group.rows().iter().map(|row| row.ticked).collect()
}

/// The six Threads of one list, as a sheet lists them.
fn six() -> Group {
    Group::gather((1..=6).map(|pane| thread(pane, &format!("s{pane}"))).collect())
}

/// The six Threads, the reply sent, and what became of it in each: the first has it, the second was refused before the line was asked, the third was taken by the line that then said it never left,
/// the fourth may have arrived, the fifth was closed, and the sixth was left out.
fn sent_to_six() -> Group {
    let mut group = six();
    assert!(group.toggle(5), "the sixth is left out");
    group.begin().expect("the reply is sent");
    group.handed(0, Attempt::next(), Way::Turn);
    group.refused(1, Why::Block(Block::Asking));
    group.handed(2, Attempt::next(), Way::Turn);
    group.standing(2, Some(Standing::NotSent));
    group.handed(3, Attempt::next(), Way::Turn);
    group.standing(3, Some(Standing::Unknown));
    group.refused(4, Why::Block(Block::Gone));
    group
}

#[test]
fn only_a_thread_that_was_refused_before_the_line_was_asked_is_unreached_and_none_is_while_the_words_are_written() {
    assert!(six().unreached().is_empty(), "nothing was sent, so nothing was refused");
    let group = sent_to_six();
    // The one that has it, the one whose try the line took and gave back (its own card over its field offers it), the one that may have arrived, the one that was closed and the one that was left out
    // are not named: the words are in another place for each of them, or there is no one to tell.
    assert_eq!(panes(&group.unreached()), [2], "the Thread that was refused before the line was asked has the words nowhere else");
}

#[test]
fn the_next_list_ticks_only_the_thread_that_was_not_reached_and_marks_it_as_come_back() {
    let unreached = sent_to_six().unreached();
    let mut next = six();
    assert_eq!(next.restored(), 0, "a list that is made anew has no row that came back");
    assert_eq!(next.back_to(&unreached), 1);
    assert_eq!(ticks(&next), [false, true, false, false, false, false], "the Threads that have the reply, or may have it, are not ticked for it again");
    assert_eq!(next.restored(), 1);
    assert_eq!(next.phase(), Phase::Writing);
}

#[test]
fn a_thread_comes_back_as_the_conversation_it_was_and_never_as_another_one_that_stands_in_its_place() {
    let unreached = vec![thread(2, "b")];
    // The tab was closed and the conversation is open in another pane: the same Thread, and the Thread that stands in the pane that it had is not.
    let mut reopened = Group::gather(vec![thread(9, "b"), thread(2, "other")]);
    assert_eq!(reopened.back_to(&unreached), 1);
    assert_eq!(ticks(&reopened), [true, false]);
    // The pane holds another conversation, folder, agent or computer now: nothing is found, and a list that has none of them is left as it was made.
    let mut renamed = thread(2, "new");
    let mut elsewhere = thread(2, "b");
    elsewhere.who.project = "/w/beta".into();
    let mut other_agent = thread(2, "b");
    other_agent.who.agent = "codex".into();
    let mut other_computer = thread(2, "b");
    other_computer.who.host = "devbox".into();
    for (what, now) in [("conversation", renamed.clone()), ("folder", elsewhere), ("agent", other_agent), ("computer", other_computer)] {
        let mut group = Group::gather(vec![now]);
        assert_eq!(group.back_to(&unreached), 0, "{what} is another Thread");
        assert_eq!((ticks(&group), group.restored()), (vec![true], 0), "{what}: nothing of the list was changed");
    }
    // A conversation that was not named yet when the reply went is the Thread, whatever it is named later; an account that is not told is no other account, and one that is told twice and differs is.
    let mut unnamed = thread(2, "b");
    unnamed.who.session = None;
    renamed.who.session = Some("named later".into());
    assert_eq!(Group::gather(vec![renamed]).back_to(&[unnamed]), 1);
    let (mut home, mut work) = (thread(2, "b"), thread(2, "b"));
    home.who.account = "home".into();
    work.who.account = "work".into();
    assert_eq!(Group::gather(vec![work.clone()]).back_to(&[home.clone()]), 0, "another account");
    assert_eq!(Group::gather(vec![thread(2, "b")]).back_to(&[home]), 1, "an account that is not told is no other");
    assert_eq!(Group::gather(vec![work.clone()]).back_to(&[work]), 1);
}

#[test]
fn a_thread_that_still_cannot_take_it_comes_back_unticked_and_stays_unreached_while_it_is_not_tried() {
    let mut still = thread(2, "b");
    still.stand = Stand::Blocked(Block::Asking);
    let mut group = Group::gather(vec![thread(1, "a"), still]);
    assert_eq!(group.back_to(&[thread(2, "b")]), 1);
    assert_eq!(ticks(&group), [false, false], "a Thread that asks something is listed with its reason and is not ticked");
    assert!(!group.toggle(1), "and it cannot be ticked while it asks");
    assert_eq!(group.begin(), Err(Declined::Nobody), "nobody is ticked: nothing is sent");
    // The person ticks a Thread that did not come back, and the reply goes there alone.
    assert!(group.toggle(0));
    group.begin().expect("the reply is sent");
    group.handed(0, Attempt::next(), Way::Turn);
    assert_eq!(panes(&group.unreached()), [2], "the Thread that came back and was not tried is still not reached");
}

#[test]
fn a_thread_that_comes_back_and_is_reached_is_forgotten_and_one_that_is_refused_again_is_named_again() {
    let mut group = Group::gather(vec![thread(1, "a"), thread(2, "b"), thread(3, "c")]);
    assert_eq!(group.back_to(&[thread(2, "b"), thread(3, "c")]), 2);
    assert_eq!(ticks(&group), [false, true, true]);
    group.begin().expect("the reply is sent");
    group.handed(1, Attempt::next(), Way::Turn);
    group.refused(2, Why::Block(Block::Asking));
    assert_eq!(panes(&group.unreached()), [3], "the one that took it is not named, the one that was refused again is");
    // What the line takes and gives back on the way is in its Thread's own book, and is that Thread's to offer.
    group.standing(1, Some(Standing::NotSent));
    assert_eq!(panes(&group.unreached()), [3]);
}

#[test]
fn a_thread_that_came_back_and_could_take_it_but_was_left_out_is_let_go_and_one_that_could_not_is_still_named() {
    let mut asking = thread(3, "c");
    asking.stand = Stand::Blocked(Block::Asking);
    let mut group = Group::gather(vec![thread(1, "a"), thread(2, "b"), asking]);
    assert_eq!(group.back_to(&[thread(2, "b"), thread(3, "c")]), 2);
    assert_eq!(ticks(&group), [false, true, false]);
    // The person leaves the Thread that came back out, and ticks one that did not: the reply goes there alone.
    assert!(group.toggle(1) && group.toggle(0));
    group.begin().expect("the reply is sent");
    group.handed(0, Attempt::next(), Way::Turn);
    assert_eq!(panes(&group.unreached()), [3], "what the person left out of their own will is theirs, and what could not be told still waits");
}

#[test]
fn a_list_that_is_left_lets_go_of_the_threads_that_could_take_the_reply_and_keeps_the_ones_that_could_not_or_were_not_in_it() {
    let mut asking = thread(3, "c");
    asking.stand = Stand::Blocked(Block::Asking);
    let kept = [thread(2, "b"), asking.clone(), thread(4, "d")];
    // Left before the press: the Thread that could take it was in the person's hands, the one that asks still cannot, and the one that was not listed was not looked at.
    let group = Group::gather(vec![thread(1, "a"), thread(2, "b"), asking.clone()]);
    assert_eq!(panes(&group.still_unreached(&kept)), [3, 4]);
    // A list that was sent: a Thread that was told is not waiting any more, whatever it shows now, and one that was not tried and still asks is.
    let mut sent = Group::gather(vec![thread(2, "b"), asking]);
    assert_eq!(sent.back_to(&kept), 2);
    sent.begin().expect("the reply is sent");
    sent.handed(0, Attempt::next(), Way::Turn);
    sent.rows[0].cand.stand = Stand::Blocked(Block::Busy);
    assert_eq!(panes(&sent.still_unreached(&kept)), [3, 4]);
    // A Thread that is another one now is not the one that was kept: it stays, as it was, for the Thread that it was.
    assert_eq!(panes(&Group::gather(vec![thread(2, "other")]).still_unreached(&kept)), [2, 3, 4]);
    // Nothing kept, nothing left.
    assert!(group.still_unreached(&[]).is_empty());
}

#[test]
fn a_worker_on_another_computer_is_never_named_and_never_comes_back() {
    let mut worker = thread(4, "w");
    worker.far = Some(Far { id: "assignment-1".into(), bound: None });
    let mut group = Group::gather(vec![thread(1, "a"), worker.clone()]);
    assert!(group.toggle(1), "the person ticks it: it is never ticked for them");
    group.begin().expect("the reply is sent");
    group.handed(0, Attempt::next(), Way::Turn);
    group.refused(1, Why::Said("its pane is busy".into()));
    assert!(group.unreached().is_empty(), "its Computer says what became of it, in its own words, and nothing of it is kept here");
    let mut next = Group::gather(vec![worker.clone()]);
    assert_eq!(next.back_to(&[worker]), 0);
}

#[test]
fn a_list_that_was_sent_does_not_take_a_thread_back() {
    let mut group = Group::gather(vec![thread(1, "a"), thread(2, "b")]);
    group.begin().expect("the reply is sent");
    assert_eq!(group.back_to(&[thread(2, "b")]), 0);
    assert_eq!((group.restored(), ticks(&group)), (0, vec![true, true]));
}
