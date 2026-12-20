//! What goes over ssh when an answer is sent to an agent of a computer that is not open, against a far computer that is a folder of the test (`far_computer_tests`): the real transport runs (`send`, `far_exec`,
//! `remote::exec_until`, a program of ssh's own kind started and read), and the far side says what it saw. A connection that drops presses nothing and is not tried again inside the call; a question
//! that moved on refuses what was picked for the one before; an ask that is given up on ends its connection, so that what was held up on the way never arrives after the person was told it did not;
//! and one press is one command. No network and no agent: ssh and Cursio there are scripts of the test.

use super::far_computer_tests::Peer;
use super::*;

fn choose(option: usize, label: &str) -> FarJob {
    FarJob::Choose { option, label: label.to_string() }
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

#[test]
fn a_reply_that_was_lost_is_told_as_not_sent_while_the_press_is_there_and_the_transport_does_not_press_it_again() {
    let peer = Peer::new("far-lost-reply");
    peer.screen(7, "Run ls?", &["Yes", "No"]);
    peer.mode("lose_reply");
    let _ssh = crate::testkit::remote::program_in_test(peer.ssh());

    // The command ran there and the connection fell before the word of it came back: all that the window can know is that nothing came back.
    let sent = send(&peer.machine(), 7, &choose(0, "Yes"));
    assert!(matches!(&sent, Err(failed) if failed.away), "{sent:?}");
    assert_eq!(peer.presses(), ["7|Yes|1|Run ls?"], "it was pressed once, over the connection that fell");
    assert_eq!(peer.calls(), 1, "and the transport did not send it a second time of itself");

    // The person presses again on what they see: the question is answered there, so the far side refuses it and nothing is pressed twice.
    peer.mode("ok");
    let again = send(&peer.machine(), 7, &choose(0, "Yes"));
    assert!(matches!(&again, Err(failed) if !failed.away), "{again:?}");
    assert_eq!(peer.presses().len(), 1);
}
