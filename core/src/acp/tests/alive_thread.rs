//! A window that comes to a Thread whose adapter is alive (the Thread was there before this window, or the window's connection broke and came back) is told all of it from what the program holds,
//! and the agent is asked nothing: no `initialize`, no session, no prompt, and nothing is begun again, let go of or ended (`Engine::window_resend`). That is what keeps the switch to a Thread that
//! lives from costing the agent's own start, however long its history is; a Thread whose adapter was let go of comes back by loading its session instead (`asleep`).

use super::dialect_helpers::ends_turn;
use super::*;
use crate::testkit::small::log_of;

#[test]
fn a_window_that_comes_to_a_thread_whose_adapter_is_alive_is_told_it_from_memory_and_the_agent_is_asked_nothing() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    ends_turn(&mut talk, "end_turn");
    let before = log_of(talk.heard());
    assert!(before.ready && !before.over, "the Thread is up and waits for words: {:?}", before.describe());
    let asked = talk.sent.len();

    talk.says(chat::Input::Resend);
    assert_eq!(talk.sent.len(), asked, "nothing was said to the agent: {:?}", talk.sent_methods());
    assert_eq!((talk.restarts, talk.sleeps, talk.wakes.len(), talk.exit), (0, 0, 0, None), "and nothing was begun again, let go of or ended");
    let again = log_of(talk.heard());
    assert!(again.ready && !again.over, "the window has the Thread up, as it was: {:?}", again.describe());
    assert_eq!(again.items.len(), before.items.len(), "every row of it, from the beginning, once: {:?}", again.describe());
    assert_eq!(prompts_sent(&talk), ["go"], "and the first message was not sent twice");

    // The same for as many windows as come.
    for _ in 0..3 {
        talk.says(chat::Input::Resend);
    }
    assert_eq!(talk.sent.len(), asked, "{:?}", talk.sent_methods());
}
