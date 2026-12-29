//! The window at the moment of the doing: a request is made of what was seen, and is done only if it is still so.

use super::rig::*;
use super::*;
use serde_json::json;

#[test]
fn a_window_that_the_host_does_not_see_is_not_looked_at_or_worked_in() {
    for op in [Op::Preview, Op::Show, Op::Act, Op::Replay] {
        let host = Facts { window: None, ..facts() };
        assert_eq!(denied(held().decide(&minimal(op), &host, NOW + 1)), Reason::WindowGone, "{}", op.word());
    }
}

#[test]
fn what_the_host_sees_must_be_the_window_that_the_request_names() {
    for op in [Op::Preview, Op::Show, Op::Act, Op::Replay] {
        let host = host_with(|window| window.id = "window-2".into());
        assert_eq!(denied(held().decide(&minimal(op), &host, NOW + 1)), Reason::WindowGone, "{}", op.word());
    }
}

#[test]
fn a_lease_is_for_its_window_and_no_other() {
    for op in [Op::Act, Op::Replay] {
        let request = with(minimal(op), "window", json!("window-2"));
        let host = host_with(|window| window.id = "window-2".into());
        assert_eq!(denied(held().decide(&request, &host, NOW + 1)), Reason::WrongWindow, "{}", op.word());
        // Nor does it help to say nothing of the window: it is needed.
        let request = without(minimal(op), "window");
        assert_eq!(denied(held().decide(&request, &facts(), NOW + 1)), Reason::Missing(Field::Window));
    }
}

#[test]
fn another_run_of_the_app_is_not_the_one_that_the_person_said_yes_to() {
    for op in [Op::Act, Op::Replay] {
        let host = host_with(|window| window.identity = "run-2".into());
        assert_eq!(denied(held().decide(&minimal(op), &host, NOW + 1)), Reason::AppChanged, "{}", op.word());
    }
    // A look does not need the person's yes, and so does not care which run it is.
    let host = host_with(|window| window.identity = "run-2".into());
    assert!(held().decide(&minimal(Op::Preview), &host, NOW + 1).is_allowed());
}

#[test]
fn work_is_done_in_the_window_in_front_and_a_look_is_not() {
    let host = host_with(|window| window.foreground = false);
    for op in [Op::Act, Op::Replay] {
        assert_eq!(denied(held().decide(&minimal(op), &host, NOW + 1)), Reason::NotForeground, "{}", op.word());
    }
    for op in [Op::Preview, Op::Show] {
        assert!(held().decide(&minimal(op), &host, NOW + 1).is_allowed(), "{}", op.word());
    }
}

#[test]
fn a_request_made_of_an_old_generation_is_not_done() {
    for op in [Op::Show, Op::Act, Op::Replay] {
        for old in ["gen-0", "gen-2", "GEN-1", "gen-", "gen-11"] {
            let request = with(minimal(op), "generation", json!(old));
            let reason = denied(held().decide(&request, &facts(), NOW + 1));
            assert_eq!(reason, Reason::StaleGeneration, "{} {old}", op.word());
        }
        // A word that is not an id is refused for its form, before it is compared with anything.
        let request = with(minimal(op), "generation", json!(" gen-1"));
        assert_eq!(denied(held().decide(&request, &facts(), NOW + 1)), Reason::Bad(Field::Generation));
    }
}

#[test]
fn a_request_made_of_an_old_picture_is_not_done() {
    for op in [Op::Show, Op::Act, Op::Replay] {
        for old in ["frame-0", "frame-2", "FRAME-1", "frame-", "frame-11"] {
            let request = with(minimal(op), "frame", json!(old));
            assert_eq!(denied(held().decide(&request, &facts(), NOW + 1)), Reason::StaleFrame, "{} {old}", op.word());
        }
    }
}

#[test]
fn a_stale_generation_is_told_before_a_stale_frame() {
    let request = with(with(minimal(Op::Act), "generation", json!("gen-0")), "frame", json!("frame-0"));
    assert_eq!(denied(held().decide(&request, &facts(), NOW + 1)), Reason::StaleGeneration);
}

#[test]
fn a_request_that_leaves_out_what_it_saw_is_not_done() {
    for op in [Op::Show, Op::Act, Op::Replay, Op::Resume] {
        for key in ["generation", "frame"] {
            let request = without(minimal(op), key);
            let reason = denied(held().decide(&request, &facts(), NOW + 1));
            let field = if key == "frame" { Field::Frame } else { Field::Generation };
            assert_eq!(reason, Reason::Missing(field), "{} {key}", op.word());
        }
    }
}

#[test]
fn the_window_is_checked_again_when_the_work_is_done() {
    type Change = Box<dyn Fn(&mut WindowFacts)>;
    let changes: [(&str, Reason, Change); 4] = [
        (
            "the elements changed",
            Reason::StaleGeneration,
            Box::new(|w: &mut WindowFacts| w.generation = "gen-2".into()),
        ),
        ("the picture changed", Reason::StaleFrame, Box::new(|w: &mut WindowFacts| w.frame = "frame-2".into())),
        ("another run of the app", Reason::AppChanged, Box::new(|w: &mut WindowFacts| w.identity = "run-2".into())),
        ("another window in front", Reason::NotForeground, Box::new(|w: &mut WindowFacts| w.foreground = false)),
    ];
    for op in [Op::Act, Op::Replay] {
        for (what, reason, change) in &changes {
            let mut guard = held();
            let permit = allowed(&mut guard, op, NOW + 1);
            let host = host_with(|window| change(window));
            assert_eq!(denied_of(guard.execute(permit, &host, NOW + 2)), *reason, "{} {what}", op.word());
        }
        let mut guard = held();
        let permit = allowed(&mut guard, op, NOW + 1);
        let gone = Facts { window: None, ..facts() };
        assert_eq!(denied_of(guard.execute(permit, &gone, NOW + 2)), Reason::WindowGone, "{}", op.word());
    }
}

#[test]
fn a_look_is_checked_again_too() {
    for op in [Op::Preview, Op::Show] {
        let mut guard = held();
        let permit = allowed(&mut guard, op, NOW + 1);
        let gone = Facts { window: None, ..facts() };
        assert_eq!(denied_of(guard.execute(permit, &gone, NOW + 2)), Reason::WindowGone, "{}", op.word());
    }
    let mut guard = held();
    let permit = allowed(&mut guard, Op::Show, NOW + 1);
    let host = host_with(|window| window.frame = "frame-2".into());
    assert_eq!(denied_of(guard.execute(permit, &host, NOW + 2)), Reason::StaleFrame);
}

#[test]
fn what_is_still_so_is_cleared_to_be_done_once() {
    for op in [Op::Act, Op::Replay, Op::Preview, Op::Show] {
        let mut guard = held();
        let permit = allowed(&mut guard, op, NOW + 1);
        let cleared = guard.execute(permit, &facts(), NOW + 2).unwrap_or_else(|reason| panic!("{}", reason.code()));
        assert_eq!(cleared.op(), op);
        assert_eq!(cleared.request().window(), Some(WINDOW));
    }
}

#[test]
fn a_permit_that_waited_too_long_is_not_used() {
    let mut guard = held();
    let permit = allowed(&mut guard, Op::Act, NOW + 1);
    let late = NOW + 1 + MOST_PERMIT_MS + 1;
    assert_eq!(denied_of(guard.execute(permit, &facts(), late)), Reason::PermitOld);
    // The last moment that it is good is not too late.
    let permit = allowed(&mut guard, Op::Act, late);
    assert!(guard.execute(permit, &facts(), late + MOST_PERMIT_MS).is_ok());
}

#[test]
fn a_lease_that_runs_out_between_the_answer_and_the_doing_is_told_as_that() {
    let mut guard = held();
    let permit = allowed(&mut guard, Op::Act, NOW + TTL - 1);
    assert_eq!(denied_of(guard.execute(permit, &facts(), NOW + TTL)), Reason::LeaseExpired);
}

#[test]
fn a_lease_that_is_given_up_between_the_answer_and_the_doing_is_not_worked_under() {
    let mut guard = held();
    let permit = allowed(&mut guard, Op::Act, NOW + 1);
    assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 2).is_allowed());
    assert_eq!(denied_of(guard.execute(permit, &facts(), NOW + 3)), Reason::LeaseEnded);
}

#[test]
fn a_flush_between_the_answer_and_the_doing_voids_the_permit() {
    // A lease that is given up and given again is a different lease, and what was allowed under the first is void.
    let mut guard = held();
    let permit = allowed(&mut guard, Op::Act, NOW + 1);
    assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 2).is_allowed());
    guard.give(Grant { lease: "lease-2".into(), ..grant() }, NOW + 3).expect("the second lease is given");
    let reason = denied_of(guard.execute(permit, &facts(), NOW + 4));
    assert_eq!(reason, Reason::LeaseMismatch, "the word that was asked under is not the word that is held now");
    // And where the word has not changed, the flush count is what voids it.
    let mut guard = held();
    let permit = allowed(&mut guard, Op::Act, NOW + 1);
    guard.epoch += 1;
    assert_eq!(denied_of(guard.execute(permit, &facts(), NOW + 2)), Reason::Flushed);
}

#[test]
fn a_replay_is_for_a_build_that_the_thread_has_not_worked_in() {
    let mut guard = held();
    // Nothing has been done yet, so a replay is of another run than any that was worked in.
    let replay = allowed(&mut guard, Op::Replay, NOW + 1);
    assert!(guard.execute(replay, &facts(), NOW + 2).is_ok());
    // Work in this run of the app, and a replay in the same run is a repeat, which is what `act` is for.
    let act = allowed(&mut guard, Op::Act, NOW + 3);
    assert!(guard.execute(act, &facts(), NOW + 4).is_ok());
    assert_eq!(denied(guard.decide(&minimal(Op::Replay), &facts(), NOW + 5)), Reason::ReplayNotNew);
    // After a fix there is a new build, a new run of the app, and the person says yes to that one.
    assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 6).is_allowed());
    let again = Grant { lease: "lease-2".into(), identity: "run-2".into(), ..grant() };
    guard.give(again, NOW + 7).expect("the lease for the new build is given");
    let host = host_with(|window| window.identity = "run-2".into());
    let request = with(minimal(Op::Replay), "lease", json!("lease-2"));
    let replay = match guard.decide(&request, &host, NOW + 8) {
        Verdict::Allow(permit) => permit,
        other => panic!("a replay in the new build was expected to be allowed, and this is {other:?}"),
    };
    assert!(guard.execute(replay, &host, NOW + 9).is_ok());
    // A replay is many steps, and the next of them is still in the new build.
    assert!(guard.decide(&request, &host, NOW + 10).is_allowed());
}

#[test]
fn a_replay_is_checked_for_the_build_again_when_it_is_done() {
    let mut guard = held();
    let replay = allowed(&mut guard, Op::Replay, NOW + 1);
    let act = allowed(&mut guard, Op::Act, NOW + 1);
    assert!(guard.execute(act, &facts(), NOW + 2).is_ok());
    assert_eq!(denied_of(guard.execute(replay, &facts(), NOW + 3)), Reason::ReplayNotNew);
}

#[test]
fn work_on_a_display_is_refused_and_a_look_at_one_is_not() {
    for op in [Op::Act, Op::Replay] {
        let request = with(minimal(op), "scope", json!("display"));
        assert_eq!(denied(held().decide(&request, &facts(), NOW + 1)), Reason::DisplayIsViewOnly, "{}", op.word());
    }
    // Going on needs a lease that is held still, and the agent can hold its own.
    let mut guard = held();
    assert!(guard.decide(&minimal(Op::Pause), &facts(), NOW + 1).is_allowed());
    let request = with(minimal(Op::Resume), "scope", json!("display"));
    assert_eq!(denied(guard.decide(&request, &facts(), NOW + 1)), Reason::DisplayIsViewOnly);
    // A display has no window, and what the host sees of windows does not come into it.
    for op in [Op::Preview, Op::Show] {
        let request = ["window", "generation", "frame"].iter().fold(minimal(op), |request, key| without(request, key));
        let request = with(request, "scope", json!("display"));
        let host = Facts { window: None, ..facts() };
        assert!(held().decide(&request, &host, NOW + 1).is_allowed(), "{}", op.word());
    }
}
