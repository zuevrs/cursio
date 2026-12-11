//! What the roster of a Thread says of a helper that was stopped: it did not finish, so its row is not the row of a helper that is done, what it ended with (`Cancelled`) is no words of
//! the row, and the head never counts it among the helpers that are done. Plain words, no window.

use super::*;
use crate::rail::Look;

fn kin(pane: u32, name: &str, look: Look, said: Option<&str>) -> Kin {
    Kin { pane, name: name.into(), look, said: said.map(str::to_string), offers: None, how: None, mark: None, held: None }
}

#[test]
fn a_helper_that_ended_with_the_words_of_a_stop_is_stopped_and_one_that_ended_with_an_answer_is_done() {
    let bar = Bar::new(
        vec![kin(4, "builder", Look::Done, Some("Cancelled")), kin(5, "docs", Look::Done, Some("Notes written")), kin(6, "scout", Look::Done, Some("Stopped: out of tokens")), kin(7, "bare", Look::Done, None)],
        None,
    );
    assert_eq!(bar.event_of(&bar.kids[0], None), Event::Halted(None));
    assert_eq!(bar.event_of(&bar.kids[1], None), Event::Finished);
    assert_eq!(bar.event_of(&bar.kids[2], None), Event::Halted(Some("out of tokens".into())));
    assert_eq!(bar.event_of(&bar.kids[3], None), Event::Finished);
}

#[test]
fn only_a_helper_that_is_done_can_be_stopped() {
    for look in [Look::Working, Look::Waiting, Look::Error, Look::Idle] {
        let bar = Bar::new(vec![kin(4, "builder", look, Some("Cancelled"))], None);
        assert!(!matches!(bar.event_of(&bar.kids[0], None), Event::Halted(_)), "{look:?}");
    }
}

#[test]
fn a_stopped_helper_is_not_the_colour_of_done_and_its_row_has_no_words_of_the_protocol() {
    let halted = Event::Halted(None);
    assert_ne!(halted.look(), Look::Done);
    assert_ne!(halted.words(), Event::Finished.words());
    // What it ended with is the protocol's word for a stop: it is not said under the state, and the tip over the row does not add it.
    assert_eq!(halted.row_words(Some("Cancelled")).1, None);
    assert_eq!(row_tip(&halted, Some("Cancelled")).and_then(|(_, more)| more), None);
    // A reason that the agent gave is said under the state.
    assert_eq!(Event::Halted(Some("out of tokens".into())).row_words(None).1.as_deref(), Some("out of tokens"));
}

#[test]
fn the_head_counts_a_stopped_helper_as_ended_and_never_as_done() {
    let ended = |kids: Vec<Kin>| Bar::new(kids, None).over_words();
    let done = kin(4, "docs", Look::Done, Some("Notes written"));
    let stopped = kin(5, "builder", Look::Done, Some("Cancelled"));
    let failed = kin(6, "fixer", Look::Error, Some("Build failed"));
    // Every helper has ended, so the head says how they ended; it says a different thing for a stopped one than for one that is done.
    let all_done = ended(vec![done.clone(), kin(7, "more", Look::Done, Some("Done it"))]).expect("both are done");
    let one_stopped = ended(vec![done.clone(), stopped.clone()]).expect("a stopped helper has ended");
    assert_ne!(all_done, one_stopped);
    assert_ne!(ended(vec![stopped.clone(), kin(8, "again", Look::Done, Some("Cancelled"))]).expect("both ended"), all_done);
    assert_ne!(ended(vec![done.clone(), stopped.clone(), failed.clone()]), None);
    // A helper that still works keeps the head from saying that they ended.
    assert_eq!(ended(vec![stopped, kin(9, "busy", Look::Working, Some("Reading"))]), None);
}
