//! The turn of the engine (`ENGINE`) is waited for for a while and no longer. A call into the system that does not come back holds it, and the pages that come after that call are
//! not drawn (a page that the engine does not give, a file that it does not open: the words that the viewer has for those already), and are drawn again when the call comes back.
//! Nothing here asks the system's drawing for anything where the code is as it should be: a call that has no turn never gets to it, which is what is looked at.

use super::tests::alone;
use super::*;
use std::sync::mpsc;

/// What a call for a page and a call for a file say, each asked for while the turn is not given.
type Said = (bool, Result<(), Trouble>);

/// A call that is in the drawing and does not answer until it is told to: the thread that holds the turn, and what tells it to go on.
fn call_that_does_not_answer() -> (std::thread::JoinHandle<()>, mpsc::Sender<()>) {
    let (go_on, waits) = mpsc::channel::<()>();
    let (holds, has_the_turn) = mpsc::channel::<()>();
    let thread = std::thread::spawn(move || {
        let _turn = ENGINE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let _ = holds.send(());
        let _ = waits.recv();
    });
    has_the_turn.recv().expect("the call has the turn");
    (thread, go_on)
}

#[test]
fn a_call_that_does_not_come_back_holds_up_the_pages_after_it_for_a_while_and_not_for_good() {
    let _alone = alone();
    let (stuck, go_on) = call_that_does_not_answer();
    let (said, heard) = mpsc::channel::<Said>();
    let asking = std::thread::spawn(move || {
        // On this thread a turn is waited for for a few tenths of a second, and not for the half minute that a window's pages wait.
        TEST_TURN_WAITS.with(|bound| bound.set(Some(Duration::from_millis(300))));
        let sample = Arc::new(crate::pdf_pages::samples::red_left());
        let pdf = Pdf { bytes: sample.clone(), total: 1, sizes: vec![LETTER] };
        let page = pdf.draw(0, 200, 100).is_some();
        let file = Pdf::open(sample).map(|_| ());
        let _ = said.send((page, file));
    });
    let heard = heard.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20)));
    // The call that holds the turn is let go of whether the others gave up or not, so that nothing is left waiting behind it.
    let _ = go_on.send(());
    stuck.join().unwrap();
    asking.join().unwrap();
    let (page, file) = heard.expect("the calls that waited for the turn did not give up: they say neither that there is no page nor that there is no file");
    assert!(!page, "a page that had no turn was drawn");
    assert_eq!(file, Err(Trouble::Damaged), "a file that had no turn was opened");
    // The call came back: the turn is the next call's.
    assert!(Apartment::enter().is_some(), "the turn is not given to the next call when the one that held it has let go");
}
