//! What keeps the update that goes by itself from restarting the window over and over, and from starting a restart at the moment the person has just come back to the computer
//! (`update_tried`, `woke_between`, `update_idle_cancel`): the decisions alone, and the window that holds a version that was begun. The windows are GPUI's test platform on folders of the test's own.

use super::*;
use crate::workspace::update_auto_window_tests::{NEWEST, open, phase, settle};
use gpui_kit::TestAppContext;
use std::time::SystemTime;

#[test]
fn a_wait_that_took_much_longer_than_it_was_set_for_is_a_computer_that_was_away() {
    let began = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    assert!(!woke_between(began, began + IDLE_LOOK + Duration::from_secs(1)), "a look that was a little late");
    assert!(!woke_between(began, began + WAKE_GAP - Duration::from_secs(1)));
    assert!(woke_between(began, began + WAKE_GAP));
    assert!(woke_between(began, began + Duration::from_secs(8 * 3600)), "a night's sleep");
    assert!(!woke_between(began, began - Duration::from_secs(60)), "a clock put back says nothing");
}

#[gpui_kit::test]
fn a_version_that_was_begun_and_never_worked_is_left_to_the_persons_press_even_out_of_sight(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "tried-holds", "install_updates = true\n", Some(Phase::Ready(Language::Same)), true);
    cx.update(|cx| view.update(cx, |ws, _| ws.update.tried = Some(NEWEST.to_string())));
    assert!(!cx.update(|cx| view.read(cx).update_goes_by_itself()), "the switch is on, and the version that waits is the one that was begun");
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto_seen(false, cx)));
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "out of sight and nothing busy, and it still waits for the press");
    // What the person asks for is their own word and is not held: a press of `Restart to update` goes on as it always did (`leave_step`), and so does `Update when idle`.
    cx.update(|cx| view.update(cx, |ws, _| ws.update.tried = Some("0.1.0-alpha.0".to_string())));
    assert!(cx.update(|cx| view.read(cx).update_goes_by_itself()), "another version was begun, and this one is not held");
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto(cx)));
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the same moment starts it once it is not the version that was begun");
    settle(cx, handle);
}

#[gpui_kit::test]
fn a_wait_that_the_person_cancels_is_not_carried_on_by_the_switch(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, "cancel-holds", "install_updates = true\n", Some(Phase::Ready(Language::Same)), true);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.update_idle_cancel(cx);
            assert!(!ws.update.later, "a cancel with nothing waiting holds nothing back");
            ws.update.when_idle = Some(cx.spawn(async move |_, _| {}));
            ws.update_idle_cancel(cx);
            assert!(ws.update.later, "the start is held back for this launch, as `Later` holds it");
            assert!(ws.update.when_idle.is_none(), "and the wait is over");
            assert!(!ws.update_goes_by_itself());
        })
    });
}
