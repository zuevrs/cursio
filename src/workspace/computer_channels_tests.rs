//! What the window says to the file connection of its Computer when something happens that concerns it: the session is up again (a person may have signed in), the Computer is let go of. The file
//! connection is a far end in this process that counts how often it was dialled, and refuses the login as ssh does, so that what is told is the dials that were made and the questions' answers.

use super::*;
use crate::far::{Dial, Far, Question};
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::workspace::agent_door_tests::window_of;
use gpui_kit::TestAppContext;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A file connection whose login is refused each time it is dialled, and the count of the dials.
fn refused() -> (Arc<Far>, Arc<AtomicUsize>) {
    let dials = Arc::new(AtomicUsize::new(0));
    let counted = dials.clone();
    let dial: Dial = Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
        Err(std::io::Error::other("me@build-box: Permission denied (publickey)."))
    });
    (Far::over("build-box".into(), std::time::Duration::from_secs(60), dial), dials)
}

#[gpui_kit::test]
fn a_session_that_is_up_again_lets_the_file_connection_that_was_refused_try_once_and_no_more(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-after-link");
    let home = TestHome::new("channels-after-link");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let (far, dials) = refused();
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some("build-box".to_string());
            ws.far = Some(far.clone());
        })
    });
    assert!(far.ask(Question::Home).unwrap_err().contains("Permission denied"));
    assert!(far.ask(Question::Home).unwrap_err().contains("Permission denied"), "told why, and not dialled again");
    assert_eq!(dials.load(Ordering::SeqCst), 1);
    // The session of the Computer came up: that is the only thing that is said to the file connection, and it is let to try on the next question.
    cx.update(|cx| ws.update(cx, |ws, _| ws.channels_after_link()));
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2, "one try");
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2, "and the refusal waits for a person again, however often the session comes up");
}

#[gpui_kit::test]
fn a_computer_that_is_let_go_of_does_not_dial_its_file_connection_again(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-let-go");
    let home = TestHome::new("channels-let-go");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let (far, dials) = refused();
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some("build-box".to_string());
            ws.far = Some(far.clone());
        })
    });
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 1);
    cx.update(|cx| ws.update(cx, |ws, cx| ws.disconnect(cx)));
    // A question of a thread that was already on its way, a press of Try again and the session coming up: none of them reaches the computer.
    cx.update(|cx| ws.update(cx, |ws, _| ws.channels_after_link()));
    assert!(far.ask(Question::Home).unwrap_err().contains("let go of"));
    assert_eq!(dials.load(Ordering::SeqCst), 1, "nothing was dialled after the disconnect");
}
