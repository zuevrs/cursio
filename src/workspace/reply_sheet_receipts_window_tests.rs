//! What the sheet of one reply says of each message once the Threads show it (`reply_sheet.rs`, `reply_group.rs`, `terminal/sends.rs`): a message that waits behind a turn is `Queued` for as long as its
//! own Thread shows it waiting and is `Received` only when the turn that is its own has begun; a Thread that refused it, lost it, or gave it back is told apart from the others even when the names of
//! the Threads are the same, and no try, no press and no sheet that is left takes the success of another for its own. What the person does to a queue around the reply (moves a message, sends one
//! now, takes one out), a program that ends and begins again, and a pane that holds another conversation are never read as the turn of the reply. The Threads are stand-in panes whose program tells
//! what an agent tells; nothing real is started, and what the line says of a message is said by hand.

use super::*;
use crate::chat::How;
use crate::reply_group::{Counts, Way};

/// A message of the person's that the agent tells as one that has had its turn.
fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

/// A message of the person's that the agent tells as one that waits for its turn.
fn waits(text: &str) -> Event {
    Event::User { text: text.into(), queued: true, files: Vec::new() }
}

/// A turn is at work, begun by a message of the person's.
fn at_work() -> Vec<Event> {
    vec![user("build it"), Event::Started, Event::Working { doing: Some("thinking".into()), secs: 2 }]
}

/// The turn that is at work ends, and the message that waited longest begins its own.
fn next_turn() -> Vec<Event> {
    vec![Event::Done { how: How::Fine, words: String::new(), secs: 3 }, Event::Started, Event::Working { doing: Some("thinking".into()), secs: 1 }]
}

/// A permission is asked, which a reply is no answer to.
fn ask() -> Event {
    Event::Ask { id: 5, what: AskKind::Permission, title: "Run cargo test".into(), details: Vec::new(), offers: vec!["Allow".into()], shape: Default::default() }
}

/// What each row says of its message, in the order of the rows.
fn deliveries(seen: &Seen) -> Vec<Delivery> {
    seen.rows.iter().map(|row| row.3.clone()).collect()
}

/// The words in the field of the Thread of `pane`.
fn draft_of(cx: &mut TestAppContext, opened: &Opened, pane: PaneId) -> String {
    cx.update(|cx| {
        let chat = opened.2.read(cx).panes[&pane].chat.clone().expect("a Thread");
        chat.read(cx).draft(cx)
    })
}

/// The person writes in the field of the Thread of `pane`.
fn type_in_field(cx: &mut TestAppContext, opened: &Opened, pane: PaneId, words: &str) {
    opened
        .1
        .update(cx, |_, window, cx| {
            let chat = opened.2.read(cx).panes[&pane].chat.clone().expect("a Thread");
            chat.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(words.to_string(), window, cx)));
        })
        .expect("the window is open");
}

/// How many messages of the person's the Thread of `pane` shows as waiting for their turn.
fn queued_in(cx: &mut TestAppContext, opened: &Opened, pane: PaneId) -> usize {
    cx.update(|cx| opened.2.read(cx).panes[&pane].terminal.read(cx).chat().map_or(0, |log| log.items.queued_users()))
}

/// How many messages the book of the Thread of `pane` still holds as open: the ones that the line follows, and the ones that it said never left.
fn followed_in(cx: &mut TestAppContext, opened: &Opened, pane: PaneId) -> usize {
    cx.update(|cx| opened.2.read(cx).panes[&pane].terminal.read(cx).sends().attempts().len())
}

/// Three Threads that carry one name and work in one folder: only their panes, and the conversations that they hold, tell them apart.
fn twins() -> [Spec; 3] {
    [thread("work", 701, "Claude Code", "same", "s-first"), thread("work", 702, "Codex", "same", "s-second"), thread("work", 703, "omp", "same", "s-third")]
}

#[gpui_kit::test]
fn a_reply_waiting_behind_a_turn_is_queued_until_its_own_turn_and_threads_of_one_name_keep_their_own_outcomes(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &twins());
    // The second Thread is at work. The first is idle, and the third will ask something.
    hear(cx, &opened, 702, at_work());
    open_for_tabs(cx, &opened, &[701, 702, 703]);
    let sheet = seen(cx, &opened);
    assert_eq!(sheet.panes, [701, 702, 703], "a row for each Thread, whatever the names say");
    assert_eq!((sheet.rows[0].2, sheet.rows[1].2), (Stand::Free, Stand::AtWork(Way::Queue)), "the Thread at work takes the reply behind its turn");
    write(cx, &opened, WORDS);
    // Between the look and the press the third asks a question: the words are no answer to it, and none of them is said there.
    hear(cx, &opened, 703, vec![Event::Started, ask()]);
    send(cx, &opened);
    assert_eq!(said(), [("s-first".to_string(), WORDS.to_string()), ("s-second".to_string(), WORDS.to_string())]);
    let asking = Delivery::Refused(Why::Block(Block::Asking));
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Sending, Delivery::Sending, asking.clone()]);
    // The server read the first two messages. That is all that it says: the one at work has it behind its turn.
    line_says(cx, &opened, 701, Outcome::Heard);
    line_says(cx, &opened, 702, Outcome::Heard);
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Acknowledged, Delivery::Queued, asking.clone()]);
    // Each Thread shows the message: the idle one as its turn, the one at work as a row that waits for its turn. The sheet keeps to what the Thread says.
    hear(cx, &opened, 701, vec![user(WORDS)]);
    hear(cx, &opened, 702, vec![waits(WORDS)]);
    assert_eq!(queued_in(cx, &opened, 702), 1, "the Thread says that the message waits");
    let sheet = seen(cx, &opened);
    assert_eq!(deliveries(&sheet), [Delivery::Acknowledged, Delivery::Queued, asking.clone()], "a message that waits is no turn that was had");
    assert_eq!(sheet.counts, Counts { received: 1, queued: 1, refused: 1, ..Counts::default() });
    // The turn that was at work ends and the message begins its own: only that row moves.
    hear(cx, &opened, 702, next_turn());
    assert_eq!(queued_in(cx, &opened, 702), 0);
    let sheet = seen(cx, &opened);
    assert_eq!(deliveries(&sheet), [Delivery::Acknowledged, Delivery::Acknowledged, asking]);
    assert_eq!(sheet.counts, Counts { received: 2, refused: 1, ..Counts::default() });
    assert_eq!(sheet.panes, [701, 702, 703], "and every outcome is still the one of its own Thread");
}

#[gpui_kit::test]
fn a_message_that_waits_when_the_link_drops_is_never_said_to_have_arrived_and_a_later_try_is_told_to_its_thread_alone(cx: &mut TestAppContext) {
    let link = crate::terminal::pretend_link_up();
    let opened = open(cx, &twins());
    hear(cx, &opened, 702, at_work());
    open_for_tabs(cx, &opened, &[701, 702, 703]);
    write(cx, &opened, WORDS);
    send(cx, &opened);
    // The first was read by the server, so was the second, which waits behind the turn at work, and the third never left.
    line_says(cx, &opened, 701, Outcome::Heard);
    line_says(cx, &opened, 702, Outcome::Heard);
    line_says(cx, &opened, 703, Outcome::NotSent);
    hear(cx, &opened, 702, vec![waits(WORDS)]);
    let unsent = Delivery::Refused(Why::NeverLeft);
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Acknowledged, Delivery::Queued, unsent.clone()]);
    assert_eq!(followed_in(cx, &opened, 703), 1, "the message that never left is in the book of its Thread, to be brought back from there");
    // The link goes down with the message in the queue. Nothing says that the turn came: the row says what it said, and no more.
    // Releasing the send override leaves the test session connected. Model the loss of the link itself.
    drop(link);
    cx.update(|cx| opened.2.read(cx).session.set_no_answer_for_test(true));
    hear(cx, &opened, 702, Vec::new());
    let sheet = seen(cx, &opened);
    assert_eq!(sheet.rows[1].2, Stand::Blocked(Block::Offline), "a Thread out of reach takes nothing");
    assert_eq!(deliveries(&sheet), [Delivery::Acknowledged, Delivery::Queued, unsent.clone()]);
    // The person picks the one that never left and asks again while the link is down: it is refused with its reason, and nothing is said to any Thread.
    ChatView::forget_told();
    press_row(cx, &opened, 2);
    press_again(cx, &opened);
    assert!(said().is_empty(), "nothing went while the link was down: {:?}", said());
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Acknowledged, Delivery::Queued, Delivery::Refused(Why::Block(Block::Offline))]);
    // The link is back: the same row, picked again, is told to its Thread alone and with the words as they were.
    cx.update(|cx| opened.2.read(cx).session.set_no_answer_for_test(false));
    let _link = crate::terminal::pretend_link_up();
    press_row(cx, &opened, 2);
    press_again(cx, &opened);
    assert_eq!(said(), [("s-third".to_string(), WORDS.to_string())], "no Thread that has it is told again");
    assert_eq!(deliveries(&seen(cx, &opened))[2], Delivery::Sending, "the new try starts from nothing: nothing of an earlier press is carried to it");
    assert_eq!(followed_in(cx, &opened, 703), 1, "and the try that never left gave way to it in the book of its Thread, where it would be offered again");
    line_says(cx, &opened, 703, Outcome::Heard);
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Acknowledged, Delivery::Queued, Delivery::Acknowledged]);
}

#[gpui_kit::test]
fn a_message_that_its_thread_gives_back_to_the_field_is_not_said_to_have_arrived_and_its_words_wait_there_after_the_draft(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[thread("work", 701, "Codex", "same", "s-busy"), thread("work", 702, "Claude Code", "same", "s-idle")]);
    hear(cx, &opened, 701, at_work());
    // The person has half written a thought of their own in the field of the Thread at work.
    type_in_field(cx, &opened, 701, "half a thought");
    open_for_tabs(cx, &opened, &[701, 702]);
    write(cx, &opened, WORDS);
    send(cx, &opened);
    line_says(cx, &opened, 701, Outcome::Heard);
    line_says(cx, &opened, 702, Outcome::Heard);
    hear(cx, &opened, 701, vec![waits(WORDS)]);
    hear(cx, &opened, 702, vec![user(WORDS)]);
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Queued, Delivery::Acknowledged]);
    assert_eq!(draft_of(cx, &opened, 701), "half a thought", "a reply that waits in the queue is nowhere in the field");
    // The agent is stopped, and gives back what waited: the message is out of the queue, and its words are in the field after the thought that was there.
    hear(cx, &opened, 701, vec![Event::Unqueued { at: 0 }, Event::QueueDropped { part: None, texts: vec![WORDS.to_string()], files: Vec::new() }]);
    assert_eq!(queued_in(cx, &opened, 701), 0, "nothing waits in the Thread any more");
    let field = draft_of(cx, &opened, 701);
    assert!(field.starts_with("half a thought") && field.ends_with(WORDS), "the words come back after what the person had written: {field:?}");
    let sheet = seen(cx, &opened);
    assert_eq!(deliveries(&sheet), [Delivery::Unknown, Delivery::Acknowledged], "the first Thread no longer has it in its queue and nothing says that its turn came; the other had its turn");
    assert_eq!(sheet.counts, Counts { unknown: 1, received: 1, ..Counts::default() });
    // The person writes something else to that Thread afterwards: a message at the place where the reply stood is no turn of the reply's.
    hear(cx, &opened, 701, vec![user("and something else")]);
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Unknown, Delivery::Acknowledged], "what comes after is not taken for it");
    // A press of `Send again` finds nobody picked, and no Thread is told twice.
    ChatView::forget_told();
    press_again(cx, &opened);
    assert!(said().is_empty(), "a message that may not have arrived is never said again by the sheet: {:?}", said());
}

#[gpui_kit::test]
fn leaving_the_sheet_before_the_press_sends_nothing_and_after_it_takes_nothing_back_and_the_next_sheet_starts_from_nothing(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta()]);
    hear(cx, &opened, 702, at_work());
    // Before: the words are written and the sheet is left.
    open_for_tabs(cx, &opened, &[701, 702]);
    write(cx, &opened, WORDS);
    key(cx, &opened, "escape");
    assert!(is_shut(cx, &opened));
    assert!(said().is_empty(), "nothing was sent: {:?}", said());
    // The sheet that opens next is a new one: the words of the one that was left are not in it.
    open_for_tabs(cx, &opened, &[701, 702]);
    assert_eq!(seen(cx, &opened).phase, Phase::Writing);
    assert!(cx.update(|cx| opened.2.read(cx).reply_words(cx)).is_some_and(|words| words.is_empty()), "nothing that was written before is kept for later");
    // After: the reply goes, the Thread at work has it behind its turn, and the sheet is left.
    write(cx, &opened, WORDS);
    send(cx, &opened);
    line_says(cx, &opened, 701, Outcome::Heard);
    line_says(cx, &opened, 702, Outcome::Heard);
    hear(cx, &opened, 701, vec![user(WORDS)]);
    hear(cx, &opened, 702, vec![waits(WORDS)]);
    key(cx, &opened, "escape");
    assert!(is_shut(cx, &opened));
    assert_eq!(said().len(), 2, "each Thread was told once: {:?}", said());
    assert_eq!(queued_in(cx, &opened, 702), 1, "leaving the sheet takes nothing back: the message still waits in its Thread");
    // The next sheet is a new reply: every row starts from nothing, and each Thread is told the new words alone, once.
    open_for_tabs(cx, &opened, &[701, 702]);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.phase, deliveries(&sheet)), (Phase::Writing, vec![Delivery::Waiting, Delivery::Waiting]), "nothing of the reply that went is in the next");
    ChatView::forget_told();
    write(cx, &opened, "and then the tests");
    send(cx, &opened);
    assert_eq!(said(), [("s-alpha".to_string(), "and then the tests".to_string()), ("s-beta".to_string(), "and then the tests".to_string())]);
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Sending, Delivery::Sending]);
}

#[gpui_kit::test]
fn two_threads_that_ask_the_same_question_are_each_refused_alone_and_a_thread_with_a_draft_takes_the_reply_and_keeps_its_draft(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &twins());
    type_in_field(cx, &opened, 703, "half a thought");
    open_for_tabs(cx, &opened, &[701, 702, 703]);
    write(cx, &opened, "yes");
    // The same question is asked in the first two Threads between the look and the press. The word is no answer to either, and is said to neither.
    for pane in [701, 702] {
        hear(cx, &opened, pane, vec![Event::Started, ask()]);
    }
    send(cx, &opened);
    assert_eq!(said(), [("s-third".to_string(), "yes".to_string())], "only the Thread that asks nothing was told");
    let asking = Delivery::Refused(Why::Block(Block::Asking));
    let sheet = seen(cx, &opened);
    assert_eq!(deliveries(&sheet), [asking.clone(), asking.clone(), Delivery::Sending]);
    for pane in [701, 702] {
        assert!(cx.update(|cx| opened.2.read(cx).panes[&pane].terminal.read(cx).chat().is_some_and(|log| log.asked().is_some())), "the question of {pane} still waits");
    }
    assert_eq!(draft_of(cx, &opened, 703), "half a thought", "the field of the Thread that took the reply is as the person left it");
    line_says(cx, &opened, 703, Outcome::Heard);
    // The person answers the question of the first Thread, and its turn ends. The second still asks.
    hear(cx, &opened, 701, vec![Event::Answered { id: 5, label: Some("Allow".into()), ok: true }, Event::Done { how: How::Fine, words: String::new(), secs: 2 }]);
    // Both are picked for another try: the one that asks nothing now takes the words, the other is refused again, and the Thread that has them is not told again.
    ChatView::forget_told();
    press_row(cx, &opened, 0);
    press_row(cx, &opened, 1);
    press_again(cx, &opened);
    assert_eq!(said(), [("s-first".to_string(), "yes".to_string())], "one Thread, once, with the words as they were");
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Sending, asking, Delivery::Acknowledged]);
    assert_eq!(draft_of(cx, &opened, 703), "half a thought");
}

#[gpui_kit::test]
fn a_reply_that_waits_in_a_program_that_ends_is_not_said_to_wait_or_to_have_arrived_and_the_program_that_follows_does_not_make_it_so(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta()]);
    // The second Thread is at work, so the reply waits behind its turn; the first is idle and takes it as a turn.
    hear(cx, &opened, 702, at_work());
    open_for_tabs(cx, &opened, &[701, 702]);
    write(cx, &opened, WORDS);
    send(cx, &opened);
    line_says(cx, &opened, 701, Outcome::Heard);
    line_says(cx, &opened, 702, Outcome::Heard);
    hear(cx, &opened, 701, vec![user(WORDS)]);
    hear(cx, &opened, 702, vec![waits(WORDS)]);
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Acknowledged, Delivery::Queued]);
    // Both programs end. The first had the message as a turn; the second still shows it as a row that waits, and no turn will come for it.
    hear(cx, &opened, 701, vec![Event::Over]);
    hear(cx, &opened, 702, vec![Event::Over]);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.rows[0].2, sheet.rows[1].2), (Stand::Blocked(Block::Ended), Stand::Blocked(Block::Ended)));
    assert_eq!(deliveries(&sheet), [Delivery::Acknowledged, Delivery::Unknown], "what the Thread had stays had, and what waited is not said to wait for a turn that cannot come or to have arrived");
    assert_eq!(sheet.counts, Counts { received: 1, unknown: 1, ..Counts::default() });
    assert_eq!(queued_in(cx, &opened, 702), 1, "the Thread still shows the words: the sheet takes nothing back from it");
    // Nobody is told again, and a message that may have arrived is not one that can be picked for another try.
    ChatView::forget_told();
    press_again(cx, &opened);
    assert!(said().is_empty(), "nothing is said again by the sheet: {:?}", said());
    // The program of the second Thread begins again, and what it kept says the very words once more: that row is a row of its own, and no word of the reply.
    let mut again = super::told(&beta());
    again.extend([user("build it"), waits(WORDS)]);
    hear(cx, &opened, 702, again);
    let sheet = seen(cx, &opened);
    assert_ne!(sheet.rows[1].2, Stand::Blocked(Block::Ended), "the program is up again");
    assert_eq!(deliveries(&sheet), [Delivery::Acknowledged, Delivery::Unknown], "the words that wait again are not the reply that waited before");
    ChatView::forget_told();
    press_again(cx, &opened);
    assert!(said().is_empty(), "and still nothing is said again: {:?}", said());
}

#[gpui_kit::test]
fn a_reply_in_a_queue_that_the_person_changes_is_received_by_its_own_turn_and_by_no_other_and_one_taken_out_never_is(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let specs = [
        thread("moved up", 801, "Codex", "one", "s-one"),
        thread("moved down", 802, "Codex", "two", "s-two"),
        thread("sent now", 803, "Codex", "three", "s-three"),
        thread("taken out", 804, "Codex", "four", "s-four"),
        thread("earlier taken out", 805, "Codex", "five", "s-five"),
    ];
    let panes = [801, 802, 803, 804, 805];
    let opened = open(cx, &specs);
    // Every Thread is at work. In three of them a message of the person's own waits before the reply is told; in two it will wait after it.
    for pane in panes {
        hear(cx, &opened, pane, at_work());
    }
    for pane in [801, 804, 805] {
        hear(cx, &opened, pane, vec![waits("mine")]);
    }
    open_for_tabs(cx, &opened, &panes);
    write(cx, &opened, WORDS);
    send(cx, &opened);
    for pane in panes {
        line_says(cx, &opened, pane, Outcome::Heard);
        hear(cx, &opened, pane, vec![waits(WORDS)]);
        // One more look once the Thread has let go of the message, so that the sheet has named its row before the person changes the queue.
        hear(cx, &opened, pane, Vec::new());
    }
    for pane in [802, 803] {
        hear(cx, &opened, pane, vec![waits("mine")]);
    }
    assert_eq!(deliveries(&seen(cx, &opened)), vec![Delivery::Queued; 5], "every Thread shows the reply waiting for its turn");
    // The person changes the queues. 801: the reply is moved up, ahead of the message that waited first. 802: it is moved down, behind the message that was told after it. 803: the message behind it is
    // sent now, so it goes to the front and into the turn at work. 804: the reply is taken out, where a message of the person's own still waits. 805: the message that waited before it is taken out.
    hear(cx, &opened, 801, vec![Event::QueueMoved { from: 1, to: 0 }]);
    hear(cx, &opened, 802, vec![Event::QueueMoved { from: 0, to: 1 }]);
    hear(cx, &opened, 803, vec![Event::QueueMoved { from: 1, to: 0 }, Event::Started]);
    hear(cx, &opened, 804, vec![Event::Unqueued { at: 1 }]);
    hear(cx, &opened, 805, vec![Event::Unqueued { at: 0 }]);
    let lost = Delivery::Unknown;
    assert_eq!(
        deliveries(&seen(cx, &opened)),
        [Delivery::Queued, Delivery::Queued, Delivery::Queued, lost.clone(), Delivery::Queued],
        "nothing has begun that was the reply's: only the one that was taken out is said not to be known to wait"
    );
    // The turn at work ends in each Thread and the message that is first in its queue begins.
    for pane in panes {
        hear(cx, &opened, pane, next_turn());
    }
    assert_eq!(
        deliveries(&seen(cx, &opened)),
        [Delivery::Acknowledged, Delivery::Queued, Delivery::Acknowledged, lost.clone(), Delivery::Acknowledged],
        "the reply is received where its own row began, and not where the turn was another message's"
    );
    // The next turn ends in the second Thread: now it is the reply's.
    hear(cx, &opened, 802, next_turn());
    let sheet = seen(cx, &opened);
    assert_eq!(deliveries(&sheet), [Delivery::Acknowledged, Delivery::Acknowledged, Delivery::Acknowledged, lost, Delivery::Acknowledged]);
    assert_eq!(sheet.counts, Counts { received: 4, unknown: 1, ..Counts::default() });
    assert_eq!(said().len(), 5, "each Thread was told once, and nothing was said again: {:?}", said());
}

#[gpui_kit::test]
fn a_pane_that_holds_another_conversation_is_not_the_thread_that_the_reply_waited_in(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[thread("one", 801, "Codex", "one", "s-one"), thread("two", 802, "Codex", "two", "s-two")]);
    hear(cx, &opened, 801, at_work());
    hear(cx, &opened, 802, at_work());
    open_for_tabs(cx, &opened, &[801, 802]);
    write(cx, &opened, WORDS);
    send(cx, &opened);
    line_says(cx, &opened, 801, Outcome::Heard);
    line_says(cx, &opened, 802, Outcome::Heard);
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Queued, Delivery::Queued], "the server read both, and the Threads have not shown them yet");
    // The first pane begins another conversation before its Thread shows the message. The book of the pane still holds the word of the server for the old one.
    let other = Event::Hello { who: "Codex".into(), cwd: "/w/one".into(), ready: true, session: Some("s-other".into()) };
    hear(cx, &opened, 801, vec![Event::Reset, other, user("something else"), waits(WORDS)]);
    hear(cx, &opened, 802, vec![waits(WORDS)]);
    hear(cx, &opened, 802, Vec::new());
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Unknown, Delivery::Queued], "the words that wait in the new conversation are not the reply that was told to the old one");
    // The turn at work ends in both; the one that begins in the first pane is the other conversation's own message.
    for pane in [801, 802] {
        hear(cx, &opened, pane, next_turn());
    }
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Unknown, Delivery::Acknowledged]);
    ChatView::forget_told();
    press_again(cx, &opened);
    assert!(said().is_empty(), "no Thread is told again: {:?}", said());
}
