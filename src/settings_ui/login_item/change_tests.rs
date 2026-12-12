//! A change of the login item that the system has not answered yet (`Change`): the press returns at once while the system is slow, the switch stands where the press put it, a second press is not
//! heard, and the answer, or the reason of a refusal, is what the row takes when it comes. A latch stands in for a system that is slow to say; no window is made and no login item is touched.

use super::change::{Answer, Change, settled, shown};
use super::{LoginItemStatus, login_item_row};
use futures::channel::oneshot;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// The answer of a change, waited for a while: the thread of a change is a real one, so the answer is there when it has run.
fn heard(mut answer: oneshot::Receiver<Answer>) -> Result<Answer, oneshot::Canceled> {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    loop {
        match answer.try_recv() {
            Ok(Some(said)) => return Ok(said),
            Err(canceled) => return Err(canceled),
            Ok(None) if Instant::now() >= until => panic!("the answer of the system did not come"),
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}

#[test]
fn a_press_returns_while_the_system_is_slow_and_the_model_says_what_is_pending() {
    let (release, held) = mpsc::channel::<()>();
    let (began, asked) = mpsc::channel::<()>();
    let mut change = Change::default();
    assert_eq!(change.pending(), None, "nothing is out at first");
    let mut answer = change
        .ask(true, move |wanted| {
            began.send(()).unwrap();
            held.recv().unwrap();
            Ok(if wanted { LoginItemStatus::Enabled } else { LoginItemStatus::NotRegistered })
        })
        .expect("the press was heard");
    assert_eq!(change.pending(), Some(true), "the model says pending, and for what");
    asked.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))).expect("the system was asked, on a thread of its own");
    assert!(matches!(answer.try_recv(), Ok(None)), "the system has not answered and the press did not wait for it");
    let row = shown(change.pending(), login_item_row(LoginItemStatus::NotRegistered));
    assert!(row.checked, "the switch stands where the press put it, not where the system last said");
    release.send(()).unwrap();
    assert_eq!(heard(answer), Ok(Ok(LoginItemStatus::Enabled)), "the answer is the system's own");
    change.answered();
    assert_eq!(change.pending(), None, "and nothing is out once it has come");
}

#[test]
fn a_second_press_while_the_system_has_not_answered_is_not_heard_and_asks_it_nothing() {
    let asked = Arc::new(AtomicUsize::new(0));
    let (release, held) = mpsc::channel::<()>();
    let counted = asked.clone();
    let mut change = Change::default();
    let answer = change
        .ask(true, move |_| {
            counted.fetch_add(1, Ordering::SeqCst);
            held.recv().unwrap();
            Ok(LoginItemStatus::Enabled)
        })
        .expect("the first press was heard");
    let again = asked.clone();
    let second = change.ask(false, move |_| {
        again.fetch_add(1, Ordering::SeqCst);
        Ok(LoginItemStatus::NotRegistered)
    });
    assert!(second.is_none(), "the second press is not heard");
    assert_eq!(change.pending(), Some(true), "the first press is still what the row shows");
    release.send(()).unwrap();
    assert_eq!(heard(answer), Ok(Ok(LoginItemStatus::Enabled)));
    assert_eq!(asked.load(Ordering::SeqCst), 1, "the system was asked once");
    change.answered();
    let next = change.ask(false, |_| Ok(LoginItemStatus::NotRegistered)).expect("a press after the answer is heard");
    assert_eq!(heard(next), Ok(Ok(LoginItemStatus::NotRegistered)));
}

#[test]
fn a_refusal_of_the_system_comes_back_with_its_reason_and_the_row_stands_failed() {
    let reason = "the registry said no (access is denied)";
    let mut change = Change::default();
    let answer = change.ask(true, move |_| Err(reason.to_string())).expect("the press was heard");
    let (status, why) = settled(heard(answer));
    assert_eq!(status, LoginItemStatus::Failed);
    assert_eq!(why.as_deref(), Some(reason), "the reason is what the system said");
}

#[test]
fn a_change_that_ended_without_an_answer_is_a_failure_with_no_words_and_an_answer_is_what_it_says() {
    assert_eq!(settled(Err(oneshot::Canceled)), (LoginItemStatus::Failed, None));
    assert_eq!(settled(Ok(Ok(LoginItemStatus::RequiresApproval))), (LoginItemStatus::RequiresApproval, None));
}

#[test]
fn a_row_with_nothing_out_is_the_row_of_its_status() {
    let row = login_item_row(LoginItemStatus::Enabled);
    assert_eq!(shown(None, row), row);
    assert!(!shown(Some(false), row).checked, "a switch turned off is off at once, whatever the system said before");
}
