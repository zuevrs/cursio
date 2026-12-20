//! The rules of a reply written once for several Threads, as plain data (`reply_group.rs`): who is on the list, what each Thread stands as, and what became of the reply in each.

use super::*;

/// A Thread on this computer that is free, in the folder `folder`, whose conversation has the name `session`.
fn thread(pane: u32, session: Option<&str>) -> Candidate {
    Candidate {
        pane,
        who: Who { host: String::new(), project: "/w/alpha".into(), agent: "claude".into(), account: String::new(), session: session.map(str::to_string) },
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

fn panes(group: &Group) -> Vec<u32> {
    group.rows().iter().map(|row| row.cand.pane).collect()
}

fn attempt() -> Attempt {
    Attempt::next()
}

#[test]
fn a_tab_that_is_chosen_and_is_also_a_helper_of_the_chosen_manager_is_listed_once() {
    let group = Group::gather(vec![thread(7, Some("a")), thread(8, Some("b")), thread(7, Some("a"))]);
    assert_eq!(panes(&group), [7, 8]);
    assert_eq!(group.merged(), 1, "and the list says one was the same");
}

#[test]
fn one_conversation_in_two_panes_is_one_row_but_two_conversations_in_one_folder_are_two() {
    let group = Group::gather(vec![thread(1, Some("same")), thread(2, Some("same")), thread(3, Some("other"))]);
    assert_eq!(panes(&group), [1, 3], "the second pane shows the conversation of the first");
    let group = Group::gather(vec![thread(1, Some("one")), thread(2, Some("two"))]);
    assert_eq!(panes(&group), [1, 2], "the same folder, agent and name of tab do not make two Threads one");
}

#[test]
fn the_same_conversation_name_under_another_agent_or_another_account_or_on_another_computer_is_another_thread() {
    let mut other_agent = thread(2, Some("same"));
    other_agent.who.agent = "codex".into();
    let mut other_account = thread(3, Some("same"));
    other_account.who.account = "work".into();
    let mut first = thread(1, Some("same"));
    first.who.account = "home".into();
    let mut far = thread(4, Some("same"));
    far.who.host = "devbox".into();
    far.who.account = "home".into();
    let group = Group::gather(vec![first, other_agent, other_account, far]);
    assert_eq!(panes(&group), [1, 2, 3, 4], "an id that two agents, two accounts or two computers happen to share is no identity");
}

#[test]
fn an_account_that_is_not_told_is_no_other_account() {
    let mut named = thread(1, Some("same"));
    named.who.account = "home".into();
    let unnamed = thread(2, Some("same"));
    assert_eq!(panes(&Group::gather(vec![named, unnamed])), [1], "a Thread that says no account is told by what it does say");
}

#[test]
fn threads_that_have_not_named_their_conversation_are_told_by_their_panes_alone() {
    let group = Group::gather(vec![thread(1, None), thread(2, None), thread(1, None)]);
    assert_eq!(panes(&group), [1, 2]);
    assert_eq!(group.merged(), 1);
}

#[test]
fn the_same_pane_number_on_another_computer_is_another_thread() {
    let mut far = thread(1, None);
    far.who.host = "devbox".into();
    assert_eq!(panes(&Group::gather(vec![thread(1, None), far])), [1, 1]);
}

#[test]
fn two_tabs_that_carry_one_name_are_told_apart_and_never_made_one() {
    let mut one = thread(1, Some("a"));
    let mut two = thread(2, Some("b"));
    one.tab = "fix tests".into();
    two.tab = "Fix Tests".into();
    two.folder = "beta".into();
    let alone = thread(3, Some("c"));
    let group = Group::gather(vec![one, two, alone]);
    let labels: Vec<&str> = group.rows().iter().map(|row| row.label.as_str()).collect();
    assert_eq!(labels, ["fix tests \u{b7} alpha", "Fix Tests \u{b7} beta", "Thread 3"], "folders tell them apart; a name that is alone stays as it is");
}

#[test]
fn names_in_one_folder_are_told_apart_by_the_computer_and_at_last_by_the_pane() {
    let mut one = thread(1, Some("a"));
    let mut two = thread(2, Some("b"));
    one.tab = "x".into();
    two.tab = "x".into();
    two.computer = "devbox".into();
    two.who.host = "devbox".into();
    let group = Group::gather(vec![one.clone(), two]);
    assert_eq!(group.rows()[0].label, "x \u{b7} alpha \u{b7} This Mac");
    assert_eq!(group.rows()[1].label, "x \u{b7} alpha \u{b7} devbox");
    let mut third = thread(3, Some("c"));
    third.tab = "x".into();
    let group = Group::gather(vec![one, third]);
    assert_eq!(group.rows()[0].label, "x \u{b7} alpha \u{b7} This Mac \u{b7} #1");
    assert_eq!(group.rows()[1].label, "x \u{b7} alpha \u{b7} This Mac \u{b7} #3");
}

#[test]
fn a_tab_with_no_name_is_called_by_its_agent() {
    let mut nameless = thread(1, Some("a"));
    nameless.tab = "  ".into();
    assert_eq!(Group::gather(vec![nameless]).rows()[0].label, "Claude Code");
}

#[test]
fn a_thread_that_can_take_a_reply_is_ticked_and_one_that_cannot_is_listed_unticked_with_its_reason() {
    let mut asking = thread(2, Some("b"));
    asking.stand = Stand::Blocked(Block::Asking);
    let mut busy = thread(3, Some("c"));
    busy.stand = Stand::AtWork(Way::Queue);
    let mut group = Group::gather(vec![thread(1, Some("a")), asking, busy]);
    let ticks: Vec<bool> = group.rows().iter().map(|row| row.ticked).collect();
    assert_eq!(ticks, [true, false, true], "a Thread at work takes a reply behind its turn, and one that asks takes none");
    assert!(!group.toggle(1), "a press on a row that cannot take it ticks nothing");
    assert!(group.toggle(0));
    assert_eq!(group.ticked(), 1);
    group.stands(1, Stand::Free);
    assert!(group.toggle(1), "it is ticked once it can take it");
    assert_eq!(group.ticked(), 2);
}

#[test]
fn the_list_is_edited_only_while_the_reply_is_being_written() {
    let mut group = Group::gather(vec![thread(1, Some("a")), thread(2, Some("b"))]);
    assert!(group.toggle(1));
    assert_eq!(group.begin(), Ok(vec![0]));
    assert!(!group.toggle(1), "a list that was sent is not edited: the rows say what became of it");
    assert_eq!(group.ticked(), 1);
}

#[test]
fn a_reply_is_sent_once_and_a_second_press_of_the_same_key_sends_nothing() {
    let mut group = Group::gather(vec![thread(1, Some("a")), thread(2, Some("b"))]);
    assert_eq!(group.begin(), Ok(vec![0, 1]));
    assert_eq!(group.begin(), Err(Declined::Sent));
    assert_eq!(group.begin(), Err(Declined::Sent));
}

#[test]
fn nothing_ticked_sends_nothing_and_leaves_the_reply_unsent() {
    let mut group = Group::gather(vec![thread(1, Some("a"))]);
    group.toggle(0);
    assert_eq!(group.begin(), Err(Declined::Nobody));
    assert_eq!(group.phase(), Phase::Writing, "so that the person can tick one and send");
    group.toggle(0);
    assert_eq!(group.begin(), Ok(vec![0]));
}

#[test]
fn what_the_book_says_is_read_into_four_words_and_nothing_is_made_up() {
    assert_eq!(delivery_of(Way::Turn, Some(Standing::Sending)), Delivery::Sending);
    assert_eq!(delivery_of(Way::Turn, Some(Standing::NotSent)), Delivery::Refused(Why::NeverLeft));
    assert_eq!(delivery_of(Way::Queue, Some(Standing::Unknown)), Delivery::Unknown);
    for standing in [Some(Standing::Accepted), Some(Standing::Taken), Some(Standing::Finished), None] {
        assert_eq!(delivery_of(Way::Turn, standing), Delivery::Acknowledged);
        assert_eq!(delivery_of(Way::Steer, standing), Delivery::Acknowledged);
    }
    // Behind the turn that is at work it is queued as long as the server's word is all there is. MENDED to the new fact: the Thread's row for a message that waits is a row all the same, so
    // the book letting go of the message (`Taken`, or nothing) says that the Thread has it and no more; only the end of a turn after its row (`Finished`) says the turn began from it. Which
    // of the two a shown row is, is asked of the Thread's rows (`delivery_seen`).
    assert_eq!(delivery_of(Way::Queue, Some(Standing::Accepted)), Delivery::Queued);
    for standing in [Some(Standing::Taken), None] {
        assert_eq!(delivery_of(Way::Queue, standing), Delivery::Queued, "a row that waits is no turn");
    }
    assert_eq!(delivery_of(Way::Queue, Some(Standing::Finished)), Delivery::Acknowledged, "the turn began from it");
}

/// A list of one Thread whose reply was handed over the way `way`.
fn sent_as(way: Way) -> Group {
    let mut group = Group::gather(vec![thread(1, Some("a"))]);
    group.begin().unwrap();
    group.handed(0, attempt(), way);
    group
}

/// The names that a Thread gives to `count` rows, as it gives them to the rows of a reply (`Rows::id_of`): none of them is another's.
fn names(count: usize) -> Vec<RowId> {
    let rows = crate::chat::filed_rows::Rows::new((0..count).map(|at| crate::chat::Item::User { text: format!("row {at}"), queued: false, files: Vec::new() }).collect());
    (0..count).map(|at| rows.id_of(at).expect("a row that is there has a name")).collect()
}

fn delivery(group: &Group, at: usize) -> Delivery {
    group.row(at).unwrap().delivery.clone()
}

#[test]
fn a_reply_that_waits_behind_a_turn_is_queued_when_the_book_lets_go_of_it_and_received_when_its_own_row_has_had_its_turn() {
    let mut group = sent_as(Way::Queue);
    assert!(group.observe(0, Some(Standing::Accepted), None));
    assert_eq!(delivery(&group, 0), Delivery::Queued, "the server read it, and the Thread shows nothing of it yet");
    // The Thread shows it at once as a message that waits, and the book lets go of it: the Thread has it, which is no word that the agent has begun on it.
    assert!(!group.observe(0, None, Some(Seat::Waiting)));
    assert_eq!(delivery(&group, 0), Delivery::Queued, "a row that waits is no turn");
    assert!(!group.observe(0, None, Some(Seat::Waiting)), "and asked again it says the same");
    assert_eq!(group.counts(), Counts { queued: 1, ..Counts::default() });
    // The turn at work ends and the agent takes the message up as a turn of its own: its own row has had its turn.
    assert!(group.observe(0, None, Some(Seat::Turn)));
    assert_eq!(delivery(&group, 0), Delivery::Acknowledged);
    assert_eq!(group.counts(), Counts { received: 1, ..Counts::default() });
}

#[test]
fn a_reply_that_goes_as_a_turn_is_received_by_its_row_and_one_that_the_thread_queued_after_all_says_so() {
    let mut turn = sent_as(Way::Turn);
    turn.observe(0, None, Some(Seat::Turn));
    assert_eq!(delivery(&turn, 0), Delivery::Acknowledged);
    // A Thread that was free when it was listed and was at work when the reply came put it in its queue: its rows are its own word, and the sheet follows them.
    let mut late = sent_as(Way::Turn);
    late.observe(0, Some(Standing::Accepted), None);
    assert_eq!(delivery(&late, 0), Delivery::Acknowledged, "the server's word, where the rows say nothing yet");
    late.observe(0, None, Some(Seat::Waiting));
    assert_eq!(delivery(&late, 0), Delivery::Queued);
    // A message that was steered into the turn is a row of the turn; where the steer was not taken and it waits instead, the sheet says that.
    let mut steered = sent_as(Way::Steer);
    steered.observe(0, None, Some(Seat::Turn));
    assert_eq!(delivery(&steered, 0), Delivery::Acknowledged);
    steered.observe(0, None, Some(Seat::Waiting));
    assert_eq!(delivery(&steered, 0), Delivery::Queued, "the Thread put it back in its queue");
}

#[test]
fn a_reply_that_was_taken_out_of_the_queue_is_never_received_by_what_comes_after_it() {
    let mut group = sent_as(Way::Queue);
    group.observe(0, None, Some(Seat::Waiting));
    assert_eq!(delivery(&group, 0), Delivery::Queued);
    // A stop empties the queue and the words are back in the field of the Thread: no row is the reply's any more.
    assert!(group.observe(0, None, Some(Seat::Gone)));
    assert_eq!(delivery(&group, 0), Delivery::Unknown, "it may not have arrived: the Thread holds what is left of it");
    // The person writes another message in that Thread, and the agent takes it up: that is the other message, and no word of the reply.
    assert!(!group.observe(0, None, Some(Seat::Turn)));
    assert_eq!(delivery(&group, 0), Delivery::Unknown);
    assert!(!group.row(0).unwrap().may_try_again(), "the words are in the Thread already: the sheet does not say them again");
    assert_eq!(group.counts(), Counts { unknown: 1, ..Counts::default() });
}

#[test]
fn a_reply_that_the_person_took_out_of_a_queue_that_still_holds_others_is_not_said_to_wait_and_is_never_received_by_their_turn() {
    // MENDED to the new fact. The sheet used to go on saying that the reply waits for as long as the counts showed a waiting row, because a count cannot tell WHICH row waits, and then said
    // that it was not received when the counts showed that none was left. The Thread names the row of the message now, so a removal is seen at once, whatever else waits.
    let mut group = sent_as(Way::Queue);
    group.observe(0, None, Some(Seat::Waiting));
    // The person takes the reply out; a message of their own still waits in the queue.
    assert!(group.observe(0, None, Some(Seat::Gone)));
    assert_eq!(delivery(&group, 0), Delivery::Unknown, "no row is the reply's, and the one that waits is another message's");
    // The earlier message has its turn: never a word of the reply.
    assert!(!group.observe(0, None, Some(Seat::Turn)));
    assert_eq!(delivery(&group, 0), Delivery::Unknown, "never received for a turn that was another message's");
}

#[test]
fn where_the_rows_cannot_be_read_nothing_is_made_better_than_it_was() {
    let mut waiting = sent_as(Way::Queue);
    waiting.observe(0, None, Some(Seat::Waiting));
    assert!(!waiting.observe(0, None, None));
    assert_eq!(delivery(&waiting, 0), Delivery::Queued);
    let mut unread = sent_as(Way::Queue);
    unread.observe(0, None, None);
    assert_eq!(delivery(&unread, 0), Delivery::Queued, "a message that was to wait is not received because the book let go of it");
    let mut had = sent_as(Way::Queue);
    had.observe(0, None, Some(Seat::Turn));
    assert!(!had.observe(0, None, None));
    assert_eq!(delivery(&had, 0), Delivery::Acknowledged, "what the rows said stays said");
    // The cut of the rows (a Thread that starts again) does not take back a turn that was seen; it is a turn that was never seen that may not have arrived.
    had.observe(0, None, Some(Seat::Gone));
    assert_eq!(delivery(&had, 0), Delivery::Acknowledged);
    let mut cut = sent_as(Way::Queue);
    cut.observe(0, None, Some(Seat::Waiting));
    cut.observe(0, None, Some(Seat::Gone));
    assert_eq!(delivery(&cut, 0), Delivery::Unknown);
    // The end of a turn after its row is the book's own word that the turn began from it.
    let mut ended = sent_as(Way::Queue);
    ended.observe(0, Some(Standing::Finished), None);
    assert_eq!(delivery(&ended, 0), Delivery::Acknowledged);
}

#[test]
fn while_the_book_still_holds_a_message_its_word_stands_whatever_the_rows_say() {
    for seat in [Seat::Turn, Seat::Waiting, Seat::Gone] {
        assert_eq!(delivery_seen(Way::Queue, Some(Standing::Accepted), Some(seat), &Delivery::Queued), Delivery::Queued, "{seat:?}");
        assert_eq!(delivery_seen(Way::Turn, Some(Standing::Accepted), Some(seat), &Delivery::Sending), Delivery::Acknowledged, "{seat:?}");
        assert_eq!(delivery_seen(Way::Queue, Some(Standing::Sending), Some(seat), &Delivery::Sending), Delivery::Sending, "{seat:?}");
    }
}

#[test]
fn what_a_thread_shows_moves_a_row_that_was_handed_over_and_no_other() {
    let mut group = Group::gather(vec![thread(1, Some("a")), thread(2, Some("b")), thread(3, Some("c"))]);
    // Left out, never tried and refused: whatever the Thread shows, nothing of it is theirs.
    group.toggle(2);
    group.begin().unwrap();
    group.refused(1, Why::Block(Block::Asking));
    assert!(!group.observe(0, None, Some(Seat::Turn)), "it was not handed over");
    assert!(!group.observe(1, None, Some(Seat::Turn)));
    assert!(!group.observe(2, None, Some(Seat::Turn)));
    assert_eq!(group.row(0).unwrap().delivery, Delivery::Waiting);
    assert_eq!(group.row(1).unwrap().delivery, Delivery::Refused(Why::Block(Block::Asking)));
    assert!(!group.observe(7, None, Some(Seat::Turn)), "a row that is not there");
}

#[test]
fn a_second_try_has_its_own_place_and_its_own_name_and_never_the_firsts() {
    let mut group = sent_as(Way::Queue);
    let ids = names(2);
    let (first, second) = (ids[0], ids[1]);
    group.placed(0, Some(6));
    group.pinned(0, first);
    group.observe(0, Some(Standing::NotSent), None);
    assert_eq!(delivery(&group, 0), Delivery::Refused(Why::NeverLeft));
    assert!(group.pick_again(0, true));
    group.again().unwrap();
    group.handed(0, attempt(), Way::Queue);
    let row = group.row(0).unwrap();
    assert_eq!((row.place, row.pin), (None, None), "the first try's place and row are not the second's");
    // The row that the first try named is not the second try's, however the Thread seats it: with no name of its own the second try is only what the book says.
    group.observe(0, None, None);
    assert_eq!(delivery(&group, 0), Delivery::Queued);
    group.placed(0, Some(7));
    group.pinned(0, second);
    assert_eq!(group.row(0).unwrap().pin, Some(second));
    group.pinned(0, first);
    assert_eq!(group.row(0).unwrap().pin, Some(second), "a try that has a name keeps it: another name for it would be another row");
    group.observe(0, None, Some(Seat::Waiting));
    assert_eq!(delivery(&group, 0), Delivery::Queued);
    group.observe(0, None, Some(Seat::Turn));
    assert_eq!(delivery(&group, 0), Delivery::Acknowledged);
    // A try that the Thread refused has no place and no name at all.
    group.refused(0, Why::Block(Block::Busy));
    let row = group.row(0).unwrap();
    assert_eq!((row.place, row.pin), (None, None));
}

#[test]
fn a_row_that_was_not_handed_over_takes_no_name() {
    let mut group = Group::gather(vec![thread(1, Some("a")), thread(2, Some("b"))]);
    group.begin().unwrap();
    let name = names(1)[0];
    group.pinned(0, name);
    assert_eq!(group.row(0).unwrap().pin, None, "left out or not yet tried");
    group.refused(1, Why::Block(Block::Asking));
    group.pinned(1, name);
    assert_eq!(group.row(1).unwrap().pin, None, "refused");
    group.pinned(9, name);
}

#[test]
fn threads_that_carry_one_name_and_work_in_one_folder_each_keep_their_own_outcome() {
    let named = |pane: u32, session: &str| {
        let mut one = thread(pane, Some(session));
        one.tab = "work".into();
        one
    };
    let mut group = Group::gather(vec![named(701, "a"), named(702, "b"), named(703, "c")]);
    let labels: Vec<&str> = group.rows().iter().map(|row| row.label.as_str()).collect();
    assert_eq!(labels, ["work \u{b7} alpha \u{b7} This Mac \u{b7} #701", "work \u{b7} alpha \u{b7} This Mac \u{b7} #702", "work \u{b7} alpha \u{b7} This Mac \u{b7} #703"]);
    group.begin().unwrap();
    // The first is idle and takes the reply as a turn, the second is at work and queues it, and the third was asked something and takes none.
    group.handed(0, attempt(), Way::Turn);
    group.handed(1, attempt(), Way::Queue);
    group.refused(2, Why::Block(Block::Asking));
    // Each Thread shows one message of the person's: a turn in the first, a row that waits in the second. Each row reads its own Thread.
    group.observe(0, None, Some(Seat::Turn));
    group.observe(1, None, Some(Seat::Waiting));
    group.observe(2, None, Some(Seat::Turn));
    assert_eq!(panes(&group), [701, 702, 703]);
    let seen: Vec<Delivery> = group.rows().iter().map(|row| row.delivery.clone()).collect();
    assert_eq!(seen, [Delivery::Acknowledged, Delivery::Queued, Delivery::Refused(Why::Block(Block::Asking))]);
    assert_eq!(group.counts().words(), "1 received \u{b7} 1 queued \u{b7} 1 not sent", "the partial outcome is said as it is");
    // The second Thread's turn ends and the agent takes the message up: only that row moves.
    group.observe(1, None, Some(Seat::Turn));
    assert_eq!(group.counts().words(), "2 received \u{b7} 1 not sent");
}

#[test]
fn a_thread_that_is_closed_while_the_reply_waits_in_it_is_not_said_to_have_it_for_good() {
    let mut group = sent_as(Way::Queue);
    group.observe(0, None, Some(Seat::Waiting));
    assert_eq!(delivery(&group, 0), Delivery::Queued);
    assert!(group.closed(0));
    assert_eq!(delivery(&group, 0), Delivery::Unknown, "nothing can tell the sheet of its turn any more");
    // A turn that the Thread had told of stays told.
    let mut turn = sent_as(Way::Queue);
    turn.observe(0, None, Some(Seat::Turn));
    assert!(turn.closed(0));
    assert_eq!(delivery(&turn, 0), Delivery::Acknowledged);
}

#[test]
fn a_reply_that_waits_in_a_program_that_ended_is_not_said_to_wait() {
    // The agent's program ended with the reply waiting in its queue: the rows stay (they are the person's words, and the Thread keeps them), and so does the book's word that the server read it.
    let mut group = sent_as(Way::Queue);
    group.observe(0, Some(Standing::Accepted), None);
    assert_eq!(delivery(&group, 0), Delivery::Queued);
    assert!(group.ended(0));
    assert_eq!(delivery(&group, 0), Delivery::Unknown, "nothing is left to take it up: it may not have arrived");
    assert!(!group.ended(0), "told twice, the same thing changes nothing");
    assert!(!group.row(0).unwrap().may_try_again(), "the Thread holds its words: the sheet does not say them again");
    assert_eq!(group.counts(), Counts { unknown: 1, ..Counts::default() });
    // The program begins again. The book still holds its old word that the server read the message, and the rows that the new program tells may show the very words again: no word of the reply.
    assert!(!group.observe(0, Some(Standing::Accepted), None));
    assert!(!group.observe(0, None, Some(Seat::Waiting)));
    assert!(!group.observe(0, None, Some(Seat::Turn)));
    assert!(!group.observe(0, Some(Standing::Finished), None));
    assert_eq!(delivery(&group, 0), Delivery::Unknown, "nothing turns it back");
    assert!(group.row(0).unwrap().ended);
    // The same for a Thread whose program ended before the Thread showed the message: the book is all there is.
    let mut unseen = sent_as(Way::Queue);
    unseen.observe(0, Some(Standing::Accepted), None);
    unseen.ended(0);
    assert!(!unseen.observe(0, Some(Standing::Accepted), None), "the same old word of the book is no news");
    assert_eq!(delivery(&unseen, 0), Delivery::Unknown);
}

#[test]
fn the_end_of_the_program_takes_back_nothing_that_was_known() {
    // A message that the Thread had as a turn stays received.
    let mut had = sent_as(Way::Queue);
    had.observe(0, None, Some(Seat::Turn));
    assert!(!had.ended(0));
    assert_eq!(delivery(&had, 0), Delivery::Acknowledged);
    // One that went as a turn and was read stays received.
    let mut turn = sent_as(Way::Turn);
    turn.observe(0, Some(Standing::Accepted), None);
    assert!(!turn.ended(0));
    assert_eq!(delivery(&turn, 0), Delivery::Acknowledged);
    // One that the line has not told of is the line's to say, and one that was refused or was never tried is not touched.
    let mut sending = sent_as(Way::Queue);
    assert!(!sending.ended(0));
    assert_eq!(delivery(&sending, 0), Delivery::Sending);
    let mut group = Group::gather(vec![thread(1, Some("a")), thread(2, Some("b"))]);
    group.begin().unwrap();
    group.refused(1, Why::Block(Block::Offline));
    assert!(!group.ended(0), "never tried");
    assert!(!group.ended(1), "refused");
    assert!(!group.ended(5), "a row that is not there");
    assert_eq!(group.row(1).unwrap().delivery, Delivery::Refused(Why::Block(Block::Offline)));
}

#[test]
fn each_row_moves_with_what_its_own_thread_says_and_not_with_another() {
    let mut group = Group::gather(vec![thread(1, Some("a")), thread(2, Some("b")), thread(3, Some("c"))]);
    group.begin().unwrap();
    for (at, way) in [(0, Way::Turn), (1, Way::Queue), (2, Way::Turn)] {
        group.handed(at, attempt(), way);
    }
    group.standing(0, Some(Standing::Accepted));
    group.standing(1, Some(Standing::Accepted));
    group.standing(2, Some(Standing::Unknown));
    let seen: Vec<Delivery> = group.rows().iter().map(|row| row.delivery.clone()).collect();
    assert_eq!(seen, [Delivery::Acknowledged, Delivery::Queued, Delivery::Unknown]);
    assert!(group.is_settled());
    let counts = group.counts();
    assert_eq!((counts.received, counts.queued, counts.unknown, counts.refused), (1, 1, 1, 0));
}

#[test]
fn a_row_that_may_not_have_arrived_is_never_made_received_by_its_record_going_and_a_refused_row_is_not_moved_at_all() {
    let mut group = Group::gather(vec![thread(1, Some("a")), thread(2, Some("b"))]);
    group.begin().unwrap();
    group.handed(0, attempt(), Way::Turn);
    group.standing(0, Some(Standing::Unknown));
    assert_eq!(group.row(0).unwrap().delivery, Delivery::Unknown);
    // The record is gone from the book: the Thread may have shown the message, or the person may have put its card away without looking. Nothing here knows which, so nothing is said.
    assert!(!group.standing(0, None));
    assert_eq!(group.row(0).unwrap().delivery, Delivery::Unknown, "a record that is gone settles nothing");
    // What the server says of it afterwards is a fact.
    assert!(group.standing(0, Some(Standing::Accepted)));
    assert_eq!(group.row(0).unwrap().delivery, Delivery::Acknowledged);
    group.refused(1, Why::Block(Block::Asking));
    group.standing(1, None);
    assert_eq!(group.row(1).unwrap().delivery, Delivery::Refused(Why::Block(Block::Asking)), "a row that was never handed over has nothing in a book to be settled by");
}

#[test]
fn only_a_row_that_is_known_not_to_have_arrived_can_be_picked_for_another_try() {
    let mut group = Group::gather(vec![thread(1, Some("a")), thread(2, Some("b")), thread(3, Some("c")), thread(4, Some("d")), thread(5, Some("e"))]);
    group.begin().unwrap();
    group.handed(0, attempt(), Way::Turn);
    group.standing(0, Some(Standing::Accepted));
    group.handed(1, attempt(), Way::Queue);
    group.standing(1, Some(Standing::Accepted));
    group.handed(2, attempt(), Way::Turn);
    group.standing(2, Some(Standing::Unknown));
    group.refused(3, Why::NeverLeft);
    group.refused(4, Why::Block(Block::Offline));
    assert!(!group.pick_again(0, true), "it has it");
    assert!(!group.pick_again(1, true), "it has it, behind its turn");
    assert!(!group.pick_again(2, true), "it may have it: saying it again may ask for the work twice");
    assert!(group.pick_again(3, true));
    assert!(group.pick_again(4, true));
    assert_eq!(group.again(), Ok(vec![3, 4]));
    assert!(group.pick_again(4, false));
    assert_eq!(group.again(), Ok(vec![3]), "only what was picked");
}

#[test]
fn a_thread_that_is_another_one_now_or_is_closed_or_cannot_be_written_to_at_all_is_never_offered_another_try() {
    let mut group = Group::gather(vec![thread(1, Some("a")), thread(2, Some("b")), thread(3, Some("c")), thread(4, Some("d"))]);
    group.begin().unwrap();
    group.refused(0, Why::Moved(Moved::Conversation));
    group.refused(1, Why::Block(Block::Gone));
    group.refused(2, Why::Text(Problem::Command));
    group.refused(3, Why::Block(Block::NotThread));
    for at in 0..4 {
        assert!(!group.pick_again(at, true), "row {at}");
    }
    assert!(!group.has_refused());
    assert_eq!(group.again(), Err(Declined::Nobody));
}

#[test]
fn nothing_is_tried_again_unless_picked_and_never_while_a_try_is_on_its_way() {
    let mut group = Group::gather(vec![thread(1, Some("a")), thread(2, Some("b"))]);
    group.begin().unwrap();
    group.refused(0, Why::NeverLeft);
    group.refused(1, Why::NeverLeft);
    assert_eq!(group.again(), Err(Declined::Nobody), "a refused row is only a candidate until the person picks it");
    assert!(group.pick_again(0, true));
    assert!(group.pick_again(1, true));
    let go = group.again().unwrap();
    for at in &go {
        group.handed(*at, attempt(), Way::Turn);
    }
    assert_eq!(group.again(), Err(Declined::Going), "a second press while the tries are on their way sends nothing");
    group.standing(0, Some(Standing::Accepted));
    group.standing(1, Some(Standing::Accepted));
    assert_eq!(group.again(), Err(Declined::Nobody), "the picks were used up with the tries");
    assert_eq!(group.rows().iter().map(|row| row.tries).collect::<Vec<_>>(), [1, 1]);
}

#[test]
fn a_row_that_was_tried_again_counts_its_tries_and_keeps_only_the_last_attempt() {
    let mut group = Group::gather(vec![thread(1, Some("a"))]);
    group.begin().unwrap();
    let first = attempt();
    group.handed(0, first, Way::Turn);
    group.standing(0, Some(Standing::NotSent));
    assert_eq!(group.row(0).unwrap().delivery, Delivery::Refused(Why::NeverLeft));
    assert!(group.pick_again(0, true));
    group.again().unwrap();
    let second = attempt();
    group.handed(0, second, Way::Turn);
    let row = group.row(0).unwrap();
    assert_eq!((row.tries, row.attempt, row.again), (2, Some(second), false));
    assert_ne!(first, second);
}

#[test]
fn a_try_that_is_refused_between_two_tries_leaves_the_name_of_the_one_that_never_left() {
    let mut group = Group::gather(vec![thread(1, Some("a"))]);
    group.begin().unwrap();
    let first = attempt();
    group.handed(0, first, Way::Turn);
    group.standing(0, Some(Standing::NotSent));
    // The person picks it again, and the Thread cannot take the words just then: once, and once more. The first try is still the one in the Thread's book.
    for _ in 0..2 {
        assert!(group.pick_again(0, true));
        group.again().unwrap();
        group.refused(0, Why::Block(Block::Offline));
        assert_eq!(group.row(0).unwrap().attempt, Some(first), "the try that never left is taken out of the book when another takes its place, so it is named until then");
    }
    // What the book says of that first try moves nothing: the row is known not to have arrived.
    assert!(!group.standing(0, Some(Standing::NotSent)));
    assert_eq!(delivery(&group, 0), Delivery::Refused(Why::Block(Block::Offline)));
    // The try that the line takes next is the name of the row from then on.
    let second = attempt();
    assert!(group.pick_again(0, true));
    group.again().unwrap();
    group.handed(0, second, Way::Turn);
    assert_eq!(group.row(0).unwrap().attempt, Some(second));
    // A Thread that refused a first try has no try to name.
    let mut fresh = Group::gather(vec![thread(1, Some("a"))]);
    fresh.begin().unwrap();
    fresh.refused(0, Why::Block(Block::Asking));
    assert_eq!(fresh.row(0).unwrap().attempt, None);
}

#[test]
fn words_that_begin_as_a_command_of_the_agents_own_screen_are_no_reply() {
    assert_eq!(problem("   "), Some(Problem::Empty));
    assert_eq!(problem(""), Some(Problem::Empty));
    for command in ["/compact", "  /plugin:run now", "!rm -rf build", "# remember this", "/"] {
        assert_eq!(problem(command), Some(Problem::Command), "{command:?}");
    }
    for said in ["yes", "go ahead", "approve it", "/Users/me/a.rs is wrong", "what does a/b mean", "fix the # of rows"] {
        assert_eq!(problem(said), None, "{said:?} is something said: it is sent as words, and a Thread that asks is not written to at all");
    }
}

#[test]
fn files_are_flagged_for_the_thread_that_cannot_take_them_and_for_no_other() {
    let shot = Added { name: "shot.png".into(), picture: true };
    let note = Added { name: "notes.md".into(), picture: false };
    let here = Takes { here: true, pictures: true };
    assert_eq!(trouble(here, &[]), None);
    assert_eq!(trouble(here, &[shot.clone(), note.clone()]), None);
    assert_eq!(trouble(Takes { here: false, ..here }, &[note.clone()]), Some(Trouble::OtherComputer));
    assert_eq!(trouble(Takes { here: false, ..here }, &[]), None, "words go to another computer; files do not");
    assert_eq!(trouble(Takes { pictures: false, ..here }, &[note.clone(), shot.clone()]), Some(Trouble::NoPictures("shot.png".into())));
    assert_eq!(trouble(Takes { pictures: false, ..here }, &[note]), None, "a text file goes where a picture does not");
}

#[test]
fn a_file_whose_folder_does_not_answer_is_said_so_by_name_and_is_no_file_that_changed_and_may_be_tried_again() {
    let silent = Trouble::NotAnswering("План работ.pdf".into());
    assert_eq!(silent.words(), "План работ.pdf is not answering.");
    assert_ne!(silent.words(), Trouble::Changed("План работ.pdf".into()).words(), "a file that is not known is no file that changed or is gone");
    assert!(Why::Files(silent).may_try_again(), "the press on the row asks the disk again");
}

#[test]
fn the_line_over_the_list_counts_each_place_that_has_a_row_and_no_other() {
    let mut group = Group::gather(vec![thread(1, Some("a")), thread(2, Some("b")), thread(3, Some("c")), thread(4, Some("d"))]);
    group.toggle(3);
    group.begin().unwrap();
    group.handed(0, attempt(), Way::Turn);
    group.standing(0, Some(Standing::Accepted));
    group.refused(1, Why::Block(Block::Asking));
    group.handed(2, attempt(), Way::Turn);
    group.standing(2, Some(Standing::Unknown));
    let counts = group.counts();
    assert_eq!(counts, Counts { queued: 0, received: 1, refused: 1, unknown: 1, left_out: 1, sending: 0 });
    assert_eq!(counts.words().split('\u{b7}').count(), 4, "one part for each place that has a row");
    assert_eq!(Counts::default().words(), "", "and none for a place that has none");
    assert_eq!(Counts { sending: 2, ..Counts::default() }.words().split('\u{b7}').count(), 1);
}

#[test]
fn a_stand_says_the_way_a_reply_would_go_and_a_blocked_one_has_none() {
    assert_eq!(Stand::Free.way(), Some(Way::Turn));
    assert_eq!(Stand::AtWork(Way::Steer).way(), Some(Way::Steer));
    assert_eq!(Stand::Blocked(Block::Ended).way(), None);
    assert!(Stand::AtWork(Way::Queue).is_open());
    assert!(!Stand::Blocked(Block::Budget).is_open());
}

#[test]
fn a_thread_that_is_closed_keeps_what_it_had_told_and_loses_what_was_only_handed_to_it() {
    let mut group = Group::gather(vec![thread(1, Some("a")), thread(2, Some("b")), thread(3, Some("c"))]);
    group.begin().unwrap();
    group.handed(0, attempt(), Way::Turn);
    group.standing(0, Some(Standing::Accepted));
    group.handed(1, attempt(), Way::Turn);
    group.refused(2, Why::NeverLeft);
    assert!(group.pick_again(2, true), "before its Thread is closed the row may be picked");
    for at in 0..3 {
        assert!(group.closed(at), "row {at}");
        assert_eq!(group.row(at).unwrap().cand.stand, Stand::Blocked(Block::Gone));
    }
    assert_eq!(group.row(0).unwrap().delivery, Delivery::Acknowledged, "what the Thread told stays told");
    assert_eq!(group.row(1).unwrap().delivery, Delivery::Unknown, "a message that the Thread never said it had may have arrived, and is not called received");
    assert_eq!(group.row(2).unwrap().delivery, Delivery::Refused(Why::NeverLeft));
    assert!(!group.closed(1), "told twice, the same thing changes nothing");
    assert!(!group.closed(9), "a row that is not there");
    assert!(!group.pick_again(2, true), "no one is left to be told again");
    assert!(!group.has_refused());
    assert_eq!(group.again(), Err(Declined::Nobody), "and a pick that was made before the Thread went is not carried out");
}

#[test]
fn a_row_says_how_its_thread_stands_before_the_reply_and_what_became_of_it_after() {
    let mut group = Group::gather(vec![thread(1, Some("a")), thread(2, Some("b")), thread(3, Some("c")), thread(4, Some("d"))]);
    let no_files: Vec<Added> = Vec::new();
    let before = group.row(0).unwrap().says(Phase::Writing, &no_files);
    assert_eq!(before.word, Stand::Free.words());
    assert_eq!(before.detail, None);
    // Files that this Thread cannot take are said on its row, and not on the rows that can.
    let shot = vec![Added { name: "shot.png".into(), picture: true }];
    let mut no_pictures = group.row(1).unwrap().clone();
    no_pictures.cand.takes.pictures = false;
    assert_eq!(group.row(0).unwrap().says(Phase::Writing, &shot).detail, None);
    let flagged = no_pictures.says(Phase::Writing, &shot);
    assert_eq!(flagged.ink, Ink::Warn);
    assert_eq!(flagged.detail, Some((Trouble::NoPictures("shot.png".into()).words(), Ink::Warn)));
    group.begin().unwrap();
    group.handed(0, attempt(), Way::Turn);
    group.standing(0, Some(Standing::Accepted));
    group.refused(1, Why::NeverLeft);
    group.handed(2, attempt(), Way::Turn);
    group.standing(2, Some(Standing::Unknown));
    let received = group.row(0).unwrap().says(Phase::Sent, &no_files);
    assert_eq!((received.ink, received.detail), (Ink::Good, None));
    let refused = group.row(1).unwrap().says(Phase::Sent, &no_files);
    assert_eq!((refused.ink, refused.detail), (Ink::Warn, Some((Why::NeverLeft.words(), Ink::Warn))), "a refusal says why");
    let unknown = group.row(2).unwrap().says(Phase::Sent, &no_files);
    assert_eq!(unknown.ink, Ink::Warn, "a message that may not have arrived is never shown as good news");
    assert!(unknown.detail.is_some(), "and says what to do");
    assert_ne!(unknown.word, received.word);
    assert_ne!(unknown.word, refused.word);
    let left_out = group.row(3).unwrap().says(Phase::Sent, &no_files);
    assert_eq!((left_out.ink, left_out.detail), (Ink::Faint, None), "a row that was left out says nothing of a send");
}

#[test]
fn the_picks_for_another_try_are_counted_and_used_up_with_the_try() {
    let mut group = Group::gather(vec![thread(1, Some("a")), thread(2, Some("b")), thread(3, Some("c"))]);
    group.begin().unwrap();
    for at in 0..3 {
        group.refused(at, Why::NeverLeft);
    }
    assert_eq!(group.picked(), 0);
    group.pick_again(0, true);
    group.pick_again(2, true);
    assert_eq!(group.picked(), 2);
    group.pick_again(2, false);
    assert_eq!(group.picked(), 1);
    group.again().unwrap();
    group.handed(0, attempt(), Way::Turn);
    assert_eq!(group.picked(), 0, "the pick went with the try");
}
