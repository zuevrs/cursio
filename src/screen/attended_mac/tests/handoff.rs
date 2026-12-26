//! The person's press that brings the app of the window that is lent in front (`bring_forward_in`), which is the way from talking to the agent in Cursio to watching it work the window: the window is
//! worked only while its app has the keyboard, so the person has to hand it over, and only the person can. What is held here: only the app of the approved window is asked for, nothing is pressed
//! or gone on with, the lease stands as it was (a pause is left only by the person's go on, and that still needs the keyboard), every check of who has the keyboard stays, and a lease that is
//! over, not of a window, not the one approved or taken back while it is asked for brings nothing in front. Every window, app and person in these tests is made up: nothing here reads a real
//! window, asks the system for anything, starts an agent or touches the network.

use super::*;

/// The made-up app that the person is in when they talk to the agent in Cursio: another app has the keyboard, and its window covers the made-up one.
const ELSEWHERE_PID: i32 = 8060;

fn the_person_is_elsewhere(rig: &mut Rig) {
    rig.fixture.put_in_front(60, (0.0, 0.0, 1440.0, 900.0), 1.0);
    rig.fixture.front = Some(Front { name: "Cover App".into(), bundle: None, pid: Some(ELSEWHERE_PID) });
}

/// The lent window, as the made-up screen has it now.
fn lent(rig: &Rig) -> Window {
    rig.fixture.windows.iter().find(|window| window.id == FIXTURE_WINDOW).cloned().expect("the lent window is on the screen")
}

/// The agent's step finds the window without the keyboard, and the lease is held back for it, as the adapter does.
fn held_back_for_focus(rig: &mut Rig) {
    let reply = rig.act(json!({ "ref": 5 }));
    assert_eq!(code(&reply), "paused", "{reply}");
    assert_eq!(state_of(rig), State::Paused(Why::Focus));
    assert!(rig.fixture.pressed.is_empty(), "nothing was pressed while another app had the keyboard");
}

/// The person says go on, as the host does it: one resume is let through, and then it is asked.
fn go_on(rig: &mut Rig) -> Value {
    rig.session.interlock.allow_resume();
    let request = rig.request("resume", json!({}));
    rig.ask(request)
}

#[test]
fn a_preview_does_not_hand_over_focus_and_a_refused_press_reports_only_the_kind_of_focus() {
    for (pid, reason) in [
        (None, "attended: focus: Cursio"),
        (Some(ELSEWHERE_PID), "attended: focus: another app"),
        (Some(FIXTURE_PID), "attended: focus: shared app, window focus unconfirmed"),
    ] {
        let mut rig = Rig::armed(true);
        rig.fixture.front = in_front(pid.unwrap_or(rig.fixture.own_pid));
        rig.fixture.sibling_focused = pid == Some(FIXTURE_PID);
        held_back_for_focus(&mut rig);
        assert!(rig.fixture.forwarded.is_empty());
        assert!(rig.fixture.log.iter().any(|line| line == reason), "{:?}", rig.fixture.log);
        assert!(!rig.fixture.log.iter().any(|line| line.contains("Made-up App")));
    }
}

#[test]
fn the_person_brings_only_the_lent_app_in_front_and_nothing_is_pressed_or_gone_on_with() {
    let mut rig = Rig::armed(true);
    the_person_is_elsewhere(&mut rig);
    held_back_for_focus(&mut rig);

    bring_forward_in(&mut rig.session, &mut rig.fixture).expect("the person's press brings the app in front");

    assert_eq!(rig.fixture.forwarded, vec![FIXTURE_WINDOW], "the app of the approved window was asked, and no other");
    assert!(has_the_keyboard(&rig.fixture, &rig.fixture.front, &lent(&rig)).expect("the keyboard can be told"), "the lent app has the keyboard now");
    assert_eq!(state_of(&rig), State::Paused(Why::Focus), "it went on for nothing: a pause is left only by the person's go on");
    assert!(rig.fixture.pressed.is_empty(), "and nothing was pressed or typed for it");
    assert!(rig.fixture.log.last().is_some_and(|line| line.starts_with("attended: brought")), "the person's log says that it was done: {:?}", rig.fixture.log);
}

#[test]
fn going_on_is_still_the_persons_and_still_needs_the_keyboard() {
    let mut rig = Rig::armed(true);
    the_person_is_elsewhere(&mut rig);
    held_back_for_focus(&mut rig);

    // The handoff is no go on: a resume that the person did not let through is refused, with the app in front or not.
    bring_forward_in(&mut rig.session, &mut rig.fixture).expect("brought");
    let request = rig.request("resume", json!({}));
    let unasked = rig.ask(request);
    assert_eq!(code(&unasked), "paused", "{unasked}");
    assert!(!rig.session.interlock.may_resume(), "nothing was let through by the handoff");
    assert_eq!(state_of(&rig), State::Paused(Why::Focus));

    // The person says go on from another app: refused, and the lease stays held back, as it did before the handoff existed.
    rig.fixture.front = Some(Front { name: "Cover App".into(), bundle: None, pid: Some(ELSEWHERE_PID) });
    let refused = go_on(&mut rig);
    assert_eq!(code(&refused), "paused", "{refused}");
    assert_eq!(state_of(&rig), State::Paused(Why::Focus));

    // The person hands the app the keyboard again and says go on: it goes on, and only now.
    bring_forward_in(&mut rig.session, &mut rig.fixture).expect("brought again");
    assert_eq!(state_of(&rig), State::Paused(Why::Focus));
    let said = go_on(&mut rig);
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(state_of(&rig), State::Running);
}

#[test]
fn a_window_that_loses_the_keyboard_after_the_handoff_is_held_back_again_and_not_worked() {
    let mut rig = Rig::armed(true);
    the_person_is_elsewhere(&mut rig);
    bring_forward_in(&mut rig.session, &mut rig.fixture).expect("brought");
    let worked = rig.act(json!({ "ref": 5 }));
    assert_eq!(worked["ok"], true, "with the keyboard the step is taken: {worked}");
    assert_eq!(rig.fixture.pressed.len(), 1);

    rig.fixture.front = Some(Front { name: "Cover App".into(), bundle: None, pid: Some(ELSEWHERE_PID) });
    let held = rig.act(json!({ "ref": 5 }));
    assert_eq!(code(&held), "paused", "{held}");
    assert_eq!(state_of(&rig), State::Paused(Why::Focus), "the check of who has the keyboard is what it was");
    assert_eq!(rig.fixture.pressed.len(), 1, "and nothing was pressed in the window that had lost it");
}

#[test]
fn nothing_is_brought_in_front_without_a_live_lease_of_the_window_that_was_approved() {
    // No lease at all.
    let mut session = Session::new(Arc::new(Interlock::new()));
    let mut fixture = Fixture::new();
    assert!(matches!(bring_forward_in(&mut session, &mut fixture), Err(Refusal::NotArmed)));
    assert!(fixture.forwarded.is_empty());

    // The person took the control back, or stopped it: it is a new yes that begins a lease, not this.
    let mut rig = Rig::armed(true);
    rig.session.interlock.revoke();
    assert!(matches!(bring_forward_in(&mut rig.session, &mut rig.fixture), Err(Refusal::Revoked)));
    let mut rig = Rig::armed(true);
    rig.session.interlock.stop();
    assert!(matches!(bring_forward_in(&mut rig.session, &mut rig.fixture), Err(Refusal::NotArmed)));
    assert!(rig.fixture.forwarded.is_empty());

    // A lease whose time is over.
    let mut rig = Rig::armed(true);
    rig.fixture.clock += LONGEST_LEASE * 1000;
    assert!(matches!(bring_forward_in(&mut rig.session, &mut rig.fixture), Err(Refusal::Expired)));
    assert!(rig.fixture.forwarded.is_empty());

    // A screen has no app to bring in front.
    let mut rig = Rig::on_screen();
    assert!(matches!(bring_forward_in(&mut rig.session, &mut rig.fixture), Err(Refusal::Scope)));
    assert!(rig.fixture.forwarded.is_empty());

    // macOS has not let Cursio work the windows of other apps.
    let mut rig = Rig::armed(true);
    rig.fixture.control = false;
    assert!(matches!(bring_forward_in(&mut rig.session, &mut rig.fixture), Err(Refusal::NoAccess)));
    assert!(rig.fixture.forwarded.is_empty());

    // The window is another process's by now, or is not on the screen, or has a twin that could be taken for it: the one that was approved is not found, and no other is asked for.
    let mut rig = Rig::armed(true);
    rig.fixture.windows[0].pid = 7002;
    assert!(matches!(bring_forward_in(&mut rig.session, &mut rig.fixture), Err(Refusal::NoWindow)));
    let mut rig = Rig::armed(true);
    rig.fixture.windows.clear();
    assert!(matches!(bring_forward_in(&mut rig.session, &mut rig.fixture), Err(Refusal::NoWindow)));
    let mut rig = Rig::armed(true);
    rig.fixture.add_window_of_the_app(77, "Fixture Window", 0.0);
    assert!(matches!(bring_forward_in(&mut rig.session, &mut rig.fixture), Err(Refusal::TwinWindow)));
    assert!(rig.fixture.forwarded.is_empty(), "no app was asked for in any of these");
}

#[test]
fn a_refusal_of_the_system_is_told_in_words_and_leaves_the_lease_as_it_was() {
    let mut rig = Rig::armed(true);
    the_person_is_elsewhere(&mut rig);

    rig.fixture.forward_fails = Some("Fixture App would not come to the front (AXError -25204)".into());
    let refusal = bring_forward_in(&mut rig.session, &mut rig.fixture).expect_err("the system said no");
    assert_eq!(refusal.code(), "platform");
    assert!(refusal.words().contains("would not come to the front"), "{}", refusal.words());
    assert_eq!(state_of(&rig), State::Running, "the lease was not touched");

    // An app that was asked, said yes and stayed behind has not the keyboard, and the person is told so and not that it was done.
    rig.fixture.forward_fails = None;
    rig.fixture.forward_gives_the_keyboard = false;
    let refusal = bring_forward_in(&mut rig.session, &mut rig.fixture).expect_err("it stayed behind");
    assert!(refusal.words().contains("did not come to the front"), "{}", refusal.words());
    assert_eq!(state_of(&rig), State::Running);
    assert!(rig.fixture.pressed.is_empty());
    assert!(!rig.fixture.log.iter().any(|line| line.starts_with("attended: brought")), "nothing is written down as done that was not: {:?}", rig.fixture.log);
}

#[test]
fn a_person_who_takes_everything_back_while_the_app_is_asked_for_ends_it_and_the_lease_with_them() {
    let mut rig = Rig::armed(true);
    the_person_is_elsewhere(&mut rig);
    rig.fixture.takes_back_at_forward = Some(rig.session.interlock.clone());

    let refusal = bring_forward_in(&mut rig.session, &mut rig.fixture).expect_err("the person took the control back");
    assert_eq!(refusal.code(), "revoked");
    assert_eq!(state_of(&rig), State::Revoked, "the take-back stands");
    assert!(!rig.fixture.front.as_ref().is_some_and(|front| front.pid == Some(FIXTURE_PID)), "the app was not given the keyboard once the lease was over");
}

#[test]
fn the_host_can_tell_when_the_lent_app_does_not_have_the_keyboard_any_more() {
    let mut rig = Rig::armed(true);
    the_person_is_elsewhere(&mut rig);
    assert_eq!(lent_app_in_front_in(&rig.session, &rig.fixture), Some(false), "another app has the keyboard");

    bring_forward_in(&mut rig.session, &mut rig.fixture).expect("brought");
    assert_eq!(lent_app_in_front_in(&rig.session, &rig.fixture), Some(true), "the lent app has it, and it is the one that was approved");

    // A third app, or Cursio itself, came in front: the lent app is not the one that has it, whichever it is.
    rig.fixture.front = Some(Front { name: "Third App".into(), bundle: None, pid: Some(ELSEWHERE_PID + 1) });
    assert_eq!(lent_app_in_front_in(&rig.session, &rig.fixture), Some(false));
    rig.fixture.front = Some(Front { name: "Cursio".into(), bundle: None, pid: Some(rig.fixture.own_pid) });
    assert_eq!(lent_app_in_front_in(&rig.session, &rig.fixture), Some(false));

    // The system cannot say which app has it: that is no answer, and nothing is ended for it.
    rig.fixture.front = None;
    assert_eq!(lent_app_in_front_in(&rig.session, &rig.fixture), None);
    rig.fixture.front = Some(Front { name: "Unknown".into(), bundle: None, pid: None });
    assert_eq!(lent_app_in_front_in(&rig.session, &rig.fixture), None);
}

#[test]
fn there_is_no_app_to_ask_about_without_a_lease_of_a_window() {
    let session = Session::new(Arc::new(Interlock::new()));
    let fixture = Fixture::new();
    assert_eq!(lent_app_in_front_in(&session, &fixture), None, "no lease");

    let rig = Rig::on_screen();
    assert_eq!(lent_app_in_front_in(&rig.session, &rig.fixture), None, "a screen has no app");
}

#[test]
fn handoff_tracks_the_selected_window_through_focus_loss_and_replacement() {
    let mut rig = Rig::armed(true);
    let focused = |rig: &Rig| lent_app_in_front_in(&rig.session, &rig.fixture);
    assert_eq!(focused(&rig), Some(true));
    rig.fixture.sibling_focused = true;
    assert_eq!(focused(&rig), Some(false));
    rig.fixture.sibling_focused = false;
    assert_eq!(focused(&rig), Some(true));
    rig.fixture.started.insert(FIXTURE_PID, FIXTURE_STARTED + 1);
    assert_eq!(focused(&rig), Some(false));
    assert!(rig.fixture.forwarded.is_empty() && rig.fixture.pressed.is_empty());
}
