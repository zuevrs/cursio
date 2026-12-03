//! What a window does with its link when it comes to the front (`Session::pick_up_if_lost`): a link that was lost while it was away is picked up at once, and a link that is up, or that
//! only a person can mend, is left as it is. The server is the fake of `session.rs`'s tests.

use super::*;

/// What `Session::condition` is made to say, as the thread of the link would say it.
fn say(session: &Session, condition: Condition) {
    *lock(&session.shared.condition) = condition;
}

#[test]
fn a_link_that_is_up_and_answers_is_not_touched_when_the_window_comes_to_the_front() {
    let server = fake(11);
    let session = quiet_session(&server);
    server.heard_within(Duration::from_millis(100));
    assert!(!session.pick_up_if_lost(), "nothing was lost");
    assert!(!server.heard_within(Duration::from_millis(300)).iter().any(|item| matches!(item, Heard::Hello(_))), "and no new conversation was made");
    assert_eq!(session.condition(), Condition::Up);
}

#[test]
fn a_link_that_is_being_mended_is_picked_up_when_the_window_comes_to_the_front() {
    let server = fake(12);
    let session = quiet_session(&server);
    say(&session, Condition::Mending { tries: 4 });
    assert!(session.pick_up_if_lost(), "the pause that was left of the try is not waited for");
}

#[test]
fn a_link_that_only_a_person_can_mend_is_not_tried_again_by_the_window_coming_to_the_front() {
    let server = fake(13);
    let session = quiet_session(&server);
    say(&session, Condition::Stuck { short: "needs a login", said: "Permission denied".to_string() });
    assert!(!session.pick_up_if_lost(), "ssh would ask again for what only the person can give");
}

#[test]
fn a_link_that_is_up_and_does_not_answer_is_cut_and_made_again_at_once() {
    let server = fake(14);
    let session = quiet_session(&server);
    let mut news = session.news();
    server.heard_within(Duration::from_millis(100));
    std::thread::sleep(Duration::from_millis(150));
    server.silent.store(true, Ordering::SeqCst);
    session.input(5, b"a");
    assert_eq!(news_within(&mut news, 1), vec![News::Quiet(true)]);
    server.silent.store(false, Ordering::SeqCst);
    assert!(session.pick_up_if_lost());
    // The heartbeat waits 60 s before it would cut a link by itself, so a new conversation within 2 s is the window's doing.
    assert!(server.heard_within(Duration::from_secs(2)).contains(&Heard::Hello(1)), "a new conversation, not a wait for the old one");
}
