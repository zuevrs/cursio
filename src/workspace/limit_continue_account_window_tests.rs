//! The limit line of a Thread that was begun on one account, while another is in use: retry or `Continue with` (`Workspace::continue_choice_for`, `chat_states::continue_with`). A turn that is begun in a Thread
//! whose account is no longer the one its folder works on runs on that account, in a new session (`Engine::begin_turn` asks for the agent to be begun again, `acp/tests/account_restart.rs`), so where the
//! limit lifts is where that account's plan says it has room, and the line goes by that plan and not by the account that the Thread's run was begun on, whose numbers the feed no longer holds. The account
//! that a folder works on is the one in use, or the project's own where the project that holds the folder has been given one (`accounts::use_for_project_in`): a Thread of such a project goes on there
//! whatever account is in use, and the plan of the account in use is not its plan. Where no account is ready (`Switch account` is no way on) and that account is full, the line offers another agent as it does
//! for any Thread.
//!
//! Two accounts of Claude Code that are made up, in a store of the test's own, both out until a time of their reset; what the agent told is what the test says (`told_in_test`), of the account in use. Nothing
//! starts and no agent is asked: the Thread is told by hand what its program tells, with the account that it was begun on.

use super::limit_continue_window_tests::{PANE, THREE, at_its_limit, controls, errors};
use super::limit_near_window_tests::declared_on;
use super::*;
use crate::limits;
use crate::sessions::Product;
use gpui_kit::TestAppContext;

/// What Claude Code told: `five` per cent of its 5 hours used, told just now, so that a plan with room is one that says it has.
fn said_of(five: u32) -> limits::Said {
    let part = limits::Part { percent: five, fill: five as f32 / 100.0, pace: limits::Pace::On, resets_in: "2h".to_string(), at: "17:00".to_string() };
    limits::Said { pools: Vec::new(), five: Some(part), week: None, month: None, resets: Some("17:00".to_string()), old: None }
}

#[gpui_kit::test]
fn the_limit_line_of_a_thread_of_the_first_account_goes_by_the_plan_of_the_account_in_use_where_its_next_turn_runs(cx: &mut TestAppContext) {
    let store = crate::testkit::scratch::fresh("limit-continue-old");
    let _in_use = crate::testkit::accounts::accounts_dir_for_test(&store);
    let now = limits::now();
    for name in ["first", "second"] {
        crate::accounts::add_in(&store, Product::Claude, name, now).unwrap();
        // Neither account is ready (each is out until its window resets), so the line has no `Switch account`: the way on is the retry, or another agent.
        crate::accounts::set_status_in(&store, Product::Claude, name, crate::accounts::QuotaStatus::Exhausted { reset_at: Some(now + 7200) }, now).unwrap();
    }
    crate::accounts::use_profile_in(&store, Product::Claude, "first", now).unwrap();
    let scene = at_its_limit(cx, "limit-continue-old", "Claude Code", &THREE, false, true);
    // The Thread was begun on the first account.
    cx.update(|cx| scene.ws.read(cx).panes[&PANE].terminal.clone().update(cx, |terminal, cx| terminal.hears(&[declared_on("first")], cx)));
    let lifted = |cx: &mut TestAppContext| cx.update(|cx| scene.ws.read(cx).continue_choice_for(PANE, cx)).expect("a Thread of this computer can be switched").lifted;

    // The first account is in use and its plan is full: the limit has not lifted, and another agent is the way on.
    {
        let _told = crate::testkit::limits::told_in_test("Claude Code", said_of(100));
        let seen = controls(cx, &scene);
        assert!(!lifted(cx), "the plan in use is full");
        assert!(seen.contains("chat-limit-continue:") && !seen.contains("chat-retry:"), "Continue with stands in the place of the retry:\n{seen}");
        assert!(!seen.contains("chat-error-switch-account:"), "and no account is ready:\n{seen}");
        assert!(errors(cx, &scene).iter().any(|line| line.contains("| Continue with Codex")), "{:?}", errors(cx, &scene));
    }

    // The person turns to the second account, whose plan has room: the old Thread's next turn is begun on that account, so the retry is the way on, and nothing else is offered.
    crate::accounts::use_profile_in(&store, Product::Claude, "second", now).unwrap();
    {
        let _told = crate::testkit::limits::told_in_test("Claude Code", said_of(40));
        let seen = controls(cx, &scene);
        assert!(lifted(cx), "the plan in use has room, and that is where the retry runs");
        assert!(seen.contains("chat-retry:") && !seen.contains("chat-limit-continue:"), "Try again is the button:\n{seen}");
        assert!(errors(cx, &scene).iter().any(|line| line.contains("| Try again")), "{:?}", errors(cx, &scene));
    }

    // The second account is full as well: the retry would run into the limit again, and another agent is offered, for the old Thread as for any.
    {
        let _told = crate::testkit::limits::told_in_test("Claude Code", said_of(100));
        let seen = controls(cx, &scene);
        assert!(!lifted(cx), "the plan in use is full");
        assert!(seen.contains("chat-limit-continue:") && !seen.contains("chat-retry:"), "Continue with stands in the place of the retry:\n{seen}");
    }

    // And back to the first account, whose plan is full: the Thread's own account is in use again, with the same line as before.
    crate::accounts::use_profile_in(&store, Product::Claude, "first", now).unwrap();
    {
        let _told = crate::testkit::limits::told_in_test("Claude Code", said_of(100));
        let seen = controls(cx, &scene);
        assert!(!lifted(cx));
        assert!(seen.contains("chat-limit-continue:") && !seen.contains("chat-retry:"), "Continue with:\n{seen}");
    }
}

#[gpui_kit::test]
fn the_limit_line_of_a_thread_in_a_project_with_an_account_of_its_own_goes_by_the_plan_of_that_account_and_not_of_the_one_in_use(cx: &mut TestAppContext) {
    let store = crate::testkit::scratch::fresh("limit-continue-project");
    let _in_use = crate::testkit::accounts::accounts_dir_for_test(&store);
    let now = limits::now();
    for name in ["first", "second"] {
        crate::accounts::add_in(&store, Product::Claude, name, now).unwrap();
        // Neither account is ready (each is out until its window resets), so the line has no `Switch account`: the way on is the retry, or another agent.
        crate::accounts::set_status_in(&store, Product::Claude, name, crate::accounts::QuotaStatus::Exhausted { reset_at: Some(now + 7200) }, now).unwrap();
    }
    crate::accounts::use_profile_in(&store, Product::Claude, "first", now).unwrap();
    let scene = at_its_limit(cx, "limit-continue-project", "Claude Code", &THREE, false, true);
    // The project of the Thread's folder works on the second account, which is where the Thread was begun; the first is the one in use for every other folder.
    let project = scene._home.project();
    crate::accounts::use_for_project_in(&store, Product::Claude, &project, Some("second")).unwrap();
    assert_eq!(
        super::limit_go_on::account_of("Claude Code", Some(&project)),
        Some(crate::accounts::profile_dir_in(&store, Product::Claude, "second")),
        "the folder of the Thread works on the project's account, and not on the one in use"
    );
    cx.update(|cx| scene.ws.read(cx).panes[&PANE].terminal.clone().update(cx, |terminal, cx| terminal.hears(&[declared_on("second")], cx)));
    let moved = |cx: &mut TestAppContext| cx.update(|cx| scene.ws.read(cx).account_moved(PANE, cx));
    let lifted = |cx: &mut TestAppContext| cx.update(|cx| scene.ws.read(cx).continue_choice_for(PANE, cx)).expect("a Thread of this computer can be switched").lifted;

    // The first account is in use and its plan has room. The Thread is on the second, and its next turn goes on there, in the session it has (no new one is begun for the account in use): the plan that
    // has room is not the plan that the retry would run into, which is not known, so the limit has not lifted and another agent is the way on.
    {
        let _told = crate::testkit::limits::told_in_test("Claude Code", said_of(40));
        let seen = controls(cx, &scene);
        assert!(!moved(cx), "the Thread is on the account that its folder works on, so its next turn begins no new session");
        assert!(!lifted(cx), "the plan with room is the account in use's, and the Thread does not run on it");
        assert!(seen.contains("chat-limit-continue:") && !seen.contains("chat-retry:"), "Continue with stands in the place of the retry:\n{seen}");
    }

    // The project's account comes into use: it is the Thread's own plan that has room, and the retry is the way on.
    crate::accounts::use_profile_in(&store, Product::Claude, "second", now).unwrap();
    {
        let _told = crate::testkit::limits::told_in_test("Claude Code", said_of(40));
        let seen = controls(cx, &scene);
        assert!(!moved(cx));
        assert!(lifted(cx), "the plan in use is the project's, and it has room");
        assert!(seen.contains("chat-retry:") && !seen.contains("chat-limit-continue:"), "Try again is the button:\n{seen}");
    }

    // The first is in use again: the same as at the start.
    crate::accounts::use_profile_in(&store, Product::Claude, "first", now).unwrap();
    {
        let _told = crate::testkit::limits::told_in_test("Claude Code", said_of(40));
        let seen = controls(cx, &scene);
        assert!(!lifted(cx));
        assert!(seen.contains("chat-limit-continue:") && !seen.contains("chat-retry:"), "Continue with:\n{seen}");
    }

    // A control: the project is given no account of its own, and the folder follows the account in use again, whose plan has room.
    crate::accounts::use_for_project_in(&store, Product::Claude, &project, None).unwrap();
    {
        let _told = crate::testkit::limits::told_in_test("Claude Code", said_of(40));
        let seen = controls(cx, &scene);
        assert!(lifted(cx), "a folder that is in no project with an account of its own goes on under the one in use");
        assert!(seen.contains("chat-retry:") && !seen.contains("chat-limit-continue:"), "Try again is the button:\n{seen}");
    }
}
