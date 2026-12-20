//! What goes over ssh when an answer is sent to an agent of a computer that is not open, against a far computer that is a folder of the test (`far_computer_tests`): the real transport runs (`send`, `far_exec`,
//! `remote::exec_until`, a program of ssh's own kind started and read), and the far side says what it saw. A connection that drops presses nothing and is not tried again inside the call; a question
//! that moved on refuses what was picked for the one before, and a press of the Board that is held to the question as the agent had it refuses the next one that offers the same things, also when
//! the command was held up on the way and arrives after the agent went on; an ask that is given up on ends its connection, so that what was held up on the way never arrives after the person was told it did not;
//! and one press is one command. No network and no agent: ssh and Cursio there are scripts of the test.

use super::far_computer_tests::Peer;
use super::*;

fn choose(option: usize, label: &str) -> FarJob {
    FarJob::Choose { option, label: label.to_string(), said: None }
}

/// The same press of a card of the Board, held to the question as the agent had it when it was picked: how many times the agent had said anything.
fn choose_for(option: usize, label: &str, said: u64) -> FarJob {
    FarJob::Choose { option, label: label.to_string(), said: Some(said) }
}

#[test]
fn a_connection_that_drops_presses_nothing_is_not_tried_again_inside_the_call_and_one_press_is_one_command() {
    let peer = Peer::new("far-dropped");
    peer.screen(7, "Run ls?", &["Yes", "No"]);
    peer.mode("drop");
    let _ssh = crate::testkit::remote::program_in_test(peer.ssh());

    let sent = send(&peer.machine(), 7, &choose(0, "Yes"));
    assert!(matches!(&sent, Err(failed) if failed.away), "nothing reached the computer: {sent:?}");
    assert_eq!((peer.calls(), peer.asked(), peer.presses()), (1, Vec::<String>::new(), Vec::<String>::new()), "one connection for one answer, and nothing ran or was pressed over it");

    // The computer is reachable again and the question is still there: the next answer is the person's own press, one command and one press.
    peer.mode("ok");
    assert_eq!(send(&peer.machine(), 7, &choose(0, "Yes")), Ok(()));
    assert_eq!(peer.calls(), 2);
    assert_eq!(peer.asked(), ["answer --label Yes 7 1"], "one `cursio answer`, which reads what is asked and presses in the same breath");
    assert_eq!(peer.presses(), ["7|Yes|1|Run ls?"]);
}

#[test]
fn an_answer_picked_for_the_question_before_is_refused_by_the_one_that_is_there_and_by_none() {
    let peer = Peer::new("far-moved");
    let _ssh = crate::testkit::remote::program_in_test(peer.ssh());
    // `Yes` was picked as the first of `Yes` and `No`; the agent asks something else by the time the command is there.
    peer.screen(7, "Make this edit?", &["Apply", "Skip"]);
    let moved = send(&peer.machine(), 7, &choose(0, "Yes"));
    assert!(matches!(&moved, Err(failed) if !failed.away), "the computer was reached and said no: {moved:?}");
    // Or it asks nothing at all any more.
    peer.quiet(7);
    let nothing = send(&peer.machine(), 7, &choose(0, "Yes"));
    assert!(matches!(&nothing, Err(failed) if !failed.away), "{nothing:?}");
    assert_eq!(peer.presses(), Vec::<String>::new(), "nothing was pressed for a question that was not the one");
    assert_eq!(peer.calls(), 2, "each answer was one command, and none was tried again");
}

#[test]
fn an_ask_that_is_given_up_on_ends_its_connection_and_what_was_held_up_on_the_way_never_arrives() {
    let peer = Peer::new("far-given-up");
    peer.screen(7, "Run ls?", &["Yes", "No"]);
    // The connection sits on the command for a second before it goes on, and the window gives up on it in half of that.
    peer.mode("late");
    peer.late_for(1);
    let _ssh = crate::testkit::remote::program_in_test(peer.ssh());
    let limit = limit_in_test(Duration::from_millis(500));

    let sent = send(&peer.machine(), 7, &choose(0, "Yes"));
    assert!(matches!(&sent, Err(failed) if failed.away), "an ask that was not answered in time did not get there: {sent:?}");
    // Well past the time that the command was held for: it was never pressed, for the connection that it was on is ended. Pressed now, it would be the old answer
    // on whatever the agent asks by then.
    std::thread::sleep(Duration::from_millis(1800));
    assert_eq!(peer.presses(), Vec::<String>::new());
    assert_eq!((peer.calls(), peer.asked()), (1, Vec::<String>::new()));

    // The same hold, waited for, does arrive: so that what was not pressed above is the ending of the connection, and nothing else.
    drop(limit);
    assert_eq!(send(&peer.machine(), 7, &choose(0, "Yes")), Ok(()));
    assert_eq!(peer.presses(), ["7|Yes|1|Run ls?"]);
    assert_eq!(peer.calls(), 2);
}

// Mended to the new fact: this said `told as not sent`, and that is false of a press that was made. The transport still ends a lost reply as `away`, which is no word back and no more; what
// the card of the Board says of it is what is known (`board_says`), never `Not sent`, which it says only of a press that the computer was reached for and refused.
#[test]
fn a_reply_that_was_lost_is_no_word_back_while_the_press_is_there_and_the_transport_does_not_press_it_again() {
    let peer = Peer::new("far-lost-reply");
    peer.screen(7, "Run ls?", &["Yes", "No"]);
    peer.mode("lose_reply");
    let _ssh = crate::testkit::remote::program_in_test(peer.ssh());

    // The command ran there and the connection fell before the word of it came back: all that the window can know is that nothing came back.
    let sent = send(&peer.machine(), 7, &choose_for(0, "Yes", 0));
    assert!(matches!(&sent, Err(failed) if failed.away), "{sent:?}");
    assert_eq!(peer.presses(), ["7|Yes|1|Run ls?"], "it was pressed once, over the connection that fell");
    assert_eq!(peer.calls(), 1, "and the transport did not send it a second time of itself");
    // What the card of the Board says of it is not what it says of a press that was refused there, which was not sent.
    let lost = sent.expect_err("no word came back");
    let refused = NotSent { why: lost.why.clone(), away: false };
    assert_ne!(board_says("box", &lost), board_says("box", &refused), "a press that may have been made is not said to be unsent");
    assert!(board_says("box", &lost).contains(&lost.why), "and the reason that ssh gave is said");

    // The person presses again on what they see: the question is answered there, so the far side refuses it and nothing is pressed twice.
    peer.mode("ok");
    let again = send(&peer.machine(), 7, &choose_for(0, "Yes", 0));
    assert!(matches!(&again, Err(failed) if !failed.away), "{again:?}");
    assert_eq!(peer.presses().len(), 1);
}

#[test]
fn a_press_held_up_on_the_way_is_not_the_answer_to_a_later_question_that_offers_the_same_things() {
    let peer = Peer::new("far-held-up");
    // The agent asks to run `ls`, and the press is picked on its card of the Board when the agent has said 4 things to the server there.
    peer.screen(7, "Run ls?", &["Yes", "No"]);
    peer.said(7, 4);
    // The connection holds the command on the way. Meanwhile the question was answered at the keyboard, the agent went on and asks the very same question with the very same offers: it has
    // said more since. The label of the offer is the same, so it is the count that tells that this is not what the press was picked for.
    peer.mode("moves_on");
    peer.later(7, "Run ls?", &["Yes", "No"], 6);
    let _ssh = crate::testkit::remote::program_in_test(peer.ssh());

    let sent = send(&peer.machine(), 7, &choose_for(0, "Yes", 4));
    assert!(matches!(&sent, Err(failed) if !failed.away && failed.why == tr!("it asks something else now")), "the computer was reached and said no: {sent:?}");
    assert_eq!(peer.presses(), Vec::<String>::new(), "nothing was pressed on the later question");
    assert_eq!((peer.calls(), peer.asked()), (1, vec!["answer --label Yes --said 4 7 1".to_string()]), "one command, which carried the count that the press was picked at");
}

#[test]
fn a_press_held_to_a_question_is_made_while_the_agent_has_said_what_it_had_and_is_refused_when_it_has_said_more_or_less() {
    let peer = Peer::new("far-bound");
    let _ssh = crate::testkit::remote::program_in_test(peer.ssh());
    peer.screen(7, "Run ls?", &["Yes", "No"]);
    peer.said(7, 5);

    // Picked when the agent had said 4 things: it has said one more since, whatever it asks now.
    let stale = send(&peer.machine(), 7, &choose_for(0, "Yes", 4));
    assert!(matches!(&stale, Err(failed) if !failed.away), "{stale:?}");
    assert_eq!(peer.presses(), Vec::<String>::new());
    // A count that is not the agent's, from either side, is no question that it asks.
    let ahead = send(&peer.machine(), 7, &choose_for(0, "Yes", 6));
    assert!(matches!(&ahead, Err(failed) if !failed.away), "{ahead:?}");
    assert_eq!(peer.presses(), Vec::<String>::new());
    // As it is, the press is made, on the question that it was picked for.
    assert_eq!(send(&peer.machine(), 7, &choose_for(0, "Yes", 5)), Ok(()));
    assert_eq!(peer.presses(), ["7|Yes|1|Run ls?"]);
    assert_eq!(peer.asked().last().map(String::as_str), Some("answer --label Yes --said 5 7 1"));

    // An agent that has said nothing has said 0 times: a press that was picked for it says so, and one that was picked for an agent that had said something is refused.
    peer.screen(8, "Edit it?", &["Apply", "Skip"]);
    let wrong = send(&peer.machine(), 8, &choose_for(0, "Apply", 3));
    assert!(matches!(&wrong, Err(failed) if !failed.away), "{wrong:?}");
    assert_eq!(send(&peer.machine(), 8, &choose_for(0, "Apply", 0)), Ok(()));
    assert_eq!(peer.presses(), ["7|Yes|1|Run ls?", "8|Apply|1|Edit it?"]);
}

#[test]
fn a_cursio_there_from_before_the_count_presses_nothing_for_a_press_held_to_a_question_and_is_told_to_be_updated() {
    let peer = Peer::new("far-old");
    peer.screen(7, "Run ls?", &["Yes", "No"]);
    peer.is_old();
    let _ssh = crate::testkit::remote::program_in_test(peer.ssh());

    let sent = send(&peer.machine(), 7, &choose_for(0, "Yes", 4));
    assert!(matches!(&sent, Err(failed) if !failed.away && failed.why == tr!("update Cursio there")), "{sent:?}");
    assert_eq!((peer.presses(), peer.calls()), (Vec::<String>::new(), 1), "nothing was pressed, and it was not asked again some other way");
    // The press of the rail has no count to be held to, and is made there as it always was.
    assert_eq!(send(&peer.machine(), 7, &choose(0, "Yes")), Ok(()));
    assert_eq!(peer.presses(), ["7|Yes|1|Run ls?"]);
}
