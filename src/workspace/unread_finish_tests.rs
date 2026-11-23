//! A finish that nobody has looked at is told to the system once (b2989): while a pane carries a finish that was told and not looked at, the next
//! finish of that pane makes no banner and no tone, and its dot and its count are as they were. An ask, a failure and a limit that has reset
//! tell every time, and a look at the pane gives the next finish its banner again. What an agent does in a tab that nobody visits (a Manager's
//! helper that ends turn after turn) was one banner and one sound for each turn. Window tests, listened to as `away_status_tests` does.

use super::away_status_tests::{THREAD, Told, marked, prints, says, scene, up};
use super::*;
use crate::chat::{Event, How};
use crate::notify::Kind;
use crate::wire::AgentState;
use gpui_kit::TestAppContext;
use std::rc::Rc;

/// What the window says to the system as a tone, written down as `scene` writes down the banners; the Done sound is turned on, since
/// it is off until a person turns it on.
fn tones(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Told {
    workspace.update(cx, |ws, _| {
        ws.config.notifications.done_sound = true;
        ws.config.notifications.error_sound = true;
        ws.config.notifications.needs_sound = true;
    });
    let toned: Told = Rc::default();
    let log = toned.clone();
    cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tone(note) = event {
                log.borrow_mut().push((note.pane, note.kind));
            }
        })
        .detach();
    });
    toned
}

/// The agent of the Thread takes a turn and ends it, as the server tells a window: it works, and then it is done.
fn a_turn_ends(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    says(cx, workspace, AgentState::Working, "");
    prints(cx, workspace, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 5 }]);
    says(cx, workspace, AgentState::Done, "all the tests pass");
}

#[gpui_kit::test]
fn a_finish_after_a_finish_that_nobody_looked_at_makes_no_banner_and_no_tone_and_the_dot_stays(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, told, _away) = scene(cx, true);
    let toned = tones(cx, &workspace);
    prints(cx, &workspace, up());
    a_turn_ends(cx, &workspace);
    assert_eq!(*told.borrow(), [(THREAD, Kind::Finished)], "the first finish is told");
    assert_eq!(*toned.borrow(), [(THREAD, Kind::Finished)], "and has its tone");
    a_turn_ends(cx, &workspace);
    a_turn_ends(cx, &workspace);
    assert_eq!(*told.borrow(), [(THREAD, Kind::Finished)], "the next two make no banner: {:?}", told.borrow());
    assert_eq!(*toned.borrow(), [(THREAD, Kind::Finished)], "and no tone: {:?}", toned.borrow());
    assert!(marked(cx, &workspace), "the pane is marked for the last finish as it was for the first: the dot and the count stay");
}

#[gpui_kit::test]
fn an_ask_or_a_failure_is_told_every_time_and_the_finish_after_one_is_told_again(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, told, _away) = scene(cx, true);
    let toned = tones(cx, &workspace);
    prints(cx, &workspace, up());
    a_turn_ends(cx, &workspace);
    says(cx, &workspace, AgentState::Working, "");
    says(cx, &workspace, AgentState::Waiting, "Permission: cargo test");
    says(cx, &workspace, AgentState::Working, "");
    says(cx, &workspace, AgentState::Waiting, "Permission: cargo build");
    assert_eq!(
        *told.borrow(),
        [(THREAD, Kind::Finished), (THREAD, Kind::Waiting), (THREAD, Kind::Waiting)],
        "an ask is told each time it comes, whatever was told before it"
    );
    a_turn_ends(cx, &workspace);
    assert_eq!(
        told.borrow().last().copied(),
        Some((THREAD, Kind::Finished)),
        "the finish after an ask is told again: the person was told of the pane since the finish before it: {:?}",
        told.borrow()
    );
    says(cx, &workspace, AgentState::Working, "");
    says(cx, &workspace, AgentState::Error, "it failed: out of money");
    a_turn_ends(cx, &workspace);
    assert_eq!(
        told.borrow().iter().map(|(_, kind)| *kind).collect::<Vec<_>>(),
        [Kind::Finished, Kind::Waiting, Kind::Waiting, Kind::Finished, Kind::Failed, Kind::Finished],
        "a failure is told, and the finish after it is told again"
    );
    assert_eq!(toned.borrow().len(), told.borrow().len(), "each banner has its tone, and nothing has a tone without a banner");
}

#[gpui_kit::test]
fn a_look_at_the_pane_gives_the_next_finish_its_banner_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx, true);
    prints(cx, &workspace, up());
    a_turn_ends(cx, &workspace);
    a_turn_ends(cx, &workspace);
    assert_eq!(told.borrow().len(), 1, "the second finish is silent: {:?}", told.borrow());
    // The person goes to the pane, as a click on its row or on its banner does.
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.reveal(THREAD, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(!marked(cx, &workspace), "the look took the dot away");
    a_turn_ends(cx, &workspace);
    assert_eq!(told.borrow().len(), 2, "and the next finish is a new one to tell: {:?}", told.borrow());
}

#[gpui_kit::test]
fn a_finish_that_was_not_told_does_not_silence_the_next_one(cx: &mut TestAppContext) {
    // A window that is in front tells the system nothing, and marks the pane: that finish was never a banner, so it does not stand in the way of the one that is told
    // when the window has gone away.
    let (_guard, _handle, workspace, told, _away) = scene(cx, false);
    prints(cx, &workspace, up());
    a_turn_ends(cx, &workspace);
    assert!(told.borrow().is_empty(), "a window in front tells nothing: {:?}", told.borrow());
    assert!(marked(cx, &workspace));
    crate::notify::pretend_active(Some(false));
    a_turn_ends(cx, &workspace);
    assert_eq!(*told.borrow(), [(THREAD, Kind::Finished)], "the finish that is the first to be told is told");
}

#[gpui_kit::test]
fn a_person_who_is_back_at_the_pane_has_looked_at_it_and_the_next_finish_is_told_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx, true);
    prints(cx, &workspace, up());
    a_turn_ends(cx, &workspace);
    assert_eq!(told.borrow().len(), 1, "the first finish is told");
    // The person comes back to the window with the Thread's tab in front and the keyboard in its pane, with no click on a row: what each frame says of the pane that has the keyboard
    // (`finish_seen`), asked here where the frame would ask it.
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, _| {
                let at = ws.tabs.iter().position(|tab| ws.float.holds(tab, THREAD)).expect("the Thread has a tab");
                ws.active = at;
                ws.tabs[at].focused = THREAD;
                crate::notify::pretend_active(Some(true));
                ws.finish_seen(window);
                crate::notify::pretend_active(Some(false));
            })
        })
        .expect("the window is open");
    a_turn_ends(cx, &workspace);
    assert_eq!(told.borrow().len(), 2, "the finish after a look that no click made is news again: {:?}", told.borrow());
}

#[gpui_kit::test]
fn a_finish_whose_dot_was_put_out_before_the_next_turn_is_dealt_with_and_the_next_is_told(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, told, _away) = scene(cx, true);
    prints(cx, &workspace, up());
    a_turn_ends(cx, &workspace);
    a_turn_ends(cx, &workspace);
    assert_eq!(told.borrow().len(), 1, "the second finish is silent while the first stands: {:?}", told.borrow());
    // The rail's clear puts the dot out, and the agent begins its next turn: the finish that was told is dealt with, so the one that ends this turn is new.
    workspace.update(cx, |ws, cx| ws.clear_status(THREAD, cx));
    assert!(!marked(cx, &workspace));
    a_turn_ends(cx, &workspace);
    assert_eq!(told.borrow().len(), 2, "the finish after a clear is told: {:?}", told.borrow());
}
