//! The card of the Board of a Thread that has a plan at work says how far the plan has come at its foot (`Working for 2s · Plan 3/7`), the number that the chip
//! over the Thread's field says. A card whose agent runs in a terminal has no Thread and no plan, and says what it said. The words themselves are
//! `steps::foot_with_plan`; here the Thread's plan reaches the agent (`rail::Agent::plan`) and the agent reaches the card. No program starts.

use super::names_tests::{Opened, attach_tab, open, pane_info, quiet_workspace, status_of};
use crate::acp::{Step, StepStatus};
use crate::chat::Event;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;

/// Seven steps of a plan, `done` of them done and the next one at work.
fn plan_of_seven(done: usize) -> Event {
    let status = |at: usize| match at {
        at if at < done => StepStatus::Done,
        at if at == done => StepStatus::Doing,
        _ => StepStatus::Pending,
    };
    Event::Plan { steps: (0..7).map(|at| Step { what: format!("Step {at}"), status: status(at) }).collect() }
}

/// What a Thread has heard when its agent is at work on a plan: who it is, what it was asked, and the plan.
fn at_work_on_a_plan(done: usize) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: true, session: Some("plan-session".into()) },
        Event::User { text: "Do the work.".into(), queued: false, files: Vec::new() },
        Event::Started,
        plan_of_seven(done),
        Event::Working { doing: None, secs: 4 },
    ]
}

/// Tab 0 is a Thread at work on a plan; tab 1 an agent in a terminal that is at work too; tab 2 a Thread at work with no plan.
fn a_window_with_three_agents(cx: &mut TestAppContext, done: usize) -> Opened {
    popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let thread = attach_tab(&mut ws, &pane_info(1, "claude", None), None, window, cx);
        attach_tab(&mut ws, &pane_info(2, "claude", Some(status_of(AgentState::Working, "Working", "In a terminal", 1))), None, window, cx);
        let bare = attach_tab(&mut ws, &pane_info(3, "claude", None), None, window, cx);
        for (id, told) in [(thread, at_work_on_a_plan(done)), (bare, {
            let mut told = at_work_on_a_plan(done);
            told.retain(|event| !matches!(event, Event::Plan { .. }));
            told
        })] {
            let terminal = ws.panes[&id].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        }
        ws.active = 0;
        ws
    })
}

/// A `key: value` line under the card of tab `ix` in a dump.
fn line_of(dump: &str, ix: usize, key: &str) -> Option<String> {
    let at = dump.lines().position(|line| line.contains(&format!("card {ix}:"))).unwrap_or_else(|| panic!("no card {ix} in:\n{dump}"));
    dump.lines().skip(at + 1).take_while(|line| line.starts_with("      ")).find_map(|line| line.trim().strip_prefix(&format!("{key}: "))).map(str::to_string)
}

#[gpui_kit::test]
fn the_card_of_a_thread_with_a_plan_at_work_says_how_far_it_has_come_and_the_others_say_what_they_said(cx: &mut TestAppContext) {
    let opened = a_window_with_three_agents(cx, 3);
    open(cx, &opened);
    let (plans, dump) = opened.2.update(cx, |ws, cx| {
        let plans: Vec<Option<(usize, usize)>> = ws.agents(cx).iter().map(|agent| agent.plan).collect();
        let mut dump = String::new();
        ws.overview_describe(&mut dump, cx);
        (plans, dump)
    });
    assert_eq!(plans, [Some((3, 7)), None, None], "the Thread's plan is the agent's; a terminal and a Thread with no plan have none");
    let foot = |ix| line_of(&dump, ix, "foot").unwrap_or_else(|| panic!("a foot for card {ix}:\n{dump}"));
    // The words before the plan are what the same Thread says with no plan, whatever the seconds: `Working for 4m` and then ` \u{b7} Plan 3/7`.
    assert!(foot(2).starts_with("work | Working for ") && !foot(2).contains("Plan"), "the Thread with no plan says what it said: {}\n{dump}", foot(2));
    assert_eq!(foot(0), format!("{} \u{b7} Plan 3/7", foot(2)), "the Thread with a plan says how far it has come after how long it has been at it\n{dump}");
    assert!(foot(1).starts_with("work | Working for ") && !foot(1).contains("Plan"), "the agent in a terminal has no plan to count: {}\n{dump}", foot(1));
}

#[gpui_kit::test]
fn a_plan_that_is_all_done_is_no_news_for_the_card_as_it_is_none_for_the_chip(cx: &mut TestAppContext) {
    // Seven of seven done: the chip over the field has nothing to say, and the card says nothing of a plan either.
    let opened = a_window_with_three_agents(cx, 7);
    open(cx, &opened);
    let plans: Vec<Option<(usize, usize)>> = opened.2.update(cx, |ws, cx| ws.agents(cx).iter().map(|agent| agent.plan).collect());
    assert_eq!(plans, [None, None, None]);
}
