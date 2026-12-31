//! The plan is said in ONE place (`limits_strip`, `Workspace::list_says_limits`): where the tab list beside the panes says it at its own foot, in the same words of the same agent, the line under
//! the field of a Thread is not drawn; where the list does not say it (it is away, the window is too narrow for it, the tabs lie along the top or the foot's line is turned off) the line is the one
//! place. The window answers by a closure (asked with the agent's name), so here the answer is a switch of the test's own; no agent runs, the Thread is told by hand, and what the agent told of its plan is what the test says.

use super::message_time::{boxes, pass, size_to};
use super::*;
use crate::testkit::chat_options::fixtures;
use std::cell::Cell;
use std::rc::Rc;

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// A plan with plenty left, so that the chip of the bar does not say it and the line under the field would.
fn plenty() -> crate::limits::Said {
    let part = |percent: u32| crate::limits::Part { percent, fill: percent as f32 / 100.0, pace: crate::limits::Pace::On, resets_in: "3h 30m".into(), at: "17:00".into() };
    crate::limits::Said { pools: Vec::new(), five: Some(part(46)), week: Some(part(71)), month: None, resets: Some("17:00".into()), old: None }
}

#[gpui_kit::test]
fn the_line_under_the_field_stands_down_while_the_list_says_the_plan_and_is_there_again_when_it_does_not(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _told = crate::testkit::limits::told_in_test("Claude Code", plenty());
    let said = Event::User { text: "hello".into(), queued: false, files: Vec::new() };
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }, said]);
    size_to(cx, handle, 860.0, 760.0);
    let list_says = Rc::new(Cell::new(false));
    let asked = list_says.clone();
    cx.update(|cx| view.update(cx, |view, _| view.set_list_limits_source(Rc::new(move |_: &str, _: &gpui_kit::App| crate::limits::at_hand::Here { in_list: asked.get(), ..Default::default() }))));

    pass(cx, handle, &view, 500);
    assert!(boxes(cx, handle).contains_key("chat-limits"), "no list says the plan: the line under the field is the one place");

    list_says.set(true);
    pass(cx, handle, &view, 500);
    let found = boxes(cx, handle);
    assert!(!found.contains_key("chat-limits"), "the list says it: no second line under the field: {:?}", found.keys().filter(|name| name.starts_with("chat-limit")).collect::<Vec<_>>());
    assert!(!found.contains_key("chat-plan-left"), "and no chip of the bar stands in its place, the plan has plenty left: {:?}", found.keys().filter(|name| name.starts_with("chat-plan")).collect::<Vec<_>>());

    list_says.set(false);
    pass(cx, handle, &view, 500);
    assert!(boxes(cx, handle).contains_key("chat-limits"), "the list went away: the line is back");
}

/// The tab list draws numbers and nothing else, so how an agent stands where it has told nothing is said under the field of its own Thread where the state holds: where it asks for a sign-in. Where it is
/// simply not read yet nothing is said, for the first answer may be that it has no plan. An agent that is off has no state said. (`Here::thread_says`)
// MENDED to the new fact: `Not read yet` was said under the field and went again when the answer was no plan; it is the moment before the first answer, and nothing is said for it.
#[gpui_kit::test]
fn an_agent_that_told_nothing_has_a_state_that_holds_under_the_field_of_its_thread_and_one_that_is_off_has_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let said = Event::User { text: "hello".into(), queued: false, files: Vec::new() };
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex"), Event::Settings { items: fixtures::learned(&fixtures::codex()) }, said]);
    size_to(cx, handle, 860.0, 760.0);
    let here = Rc::new(Cell::new(crate::limits::at_hand::Here { in_list: false, signed_out: true, on: true }));
    let asked = here.clone();
    cx.update(|cx| view.update(cx, |view, _| view.set_list_limits_source(Rc::new(move |_: &str, _: &gpui_kit::App| asked.get()))));

    pass(cx, handle, &view, 500);
    let found = boxes(cx, handle);
    assert!(found.contains_key("chat-limits"), "it asks for a sign-in and the list has no line for it: the Thread says so: {:?}", names_with(&found, "chat-limit"));

    here.set(crate::limits::at_hand::Here { signed_out: false, ..here.get() });
    pass(cx, handle, &view, 500);
    let found = boxes(cx, handle);
    assert!(!found.contains_key("chat-limits"), "not read yet is the moment before the first answer, which may be no plan: nothing is said: {:?}", names_with(&found, "chat-limit"));

    here.set(crate::limits::at_hand::Here { signed_out: true, ..here.get() });
    pass(cx, handle, &view, 500);
    assert!(boxes(cx, handle).contains_key("chat-limits"), "it asks for a sign-in again: said again");

    here.set(crate::limits::at_hand::Here { on: false, ..here.get() });
    pass(cx, handle, &view, 500);
    let found = boxes(cx, handle);
    assert!(!found.contains_key("chat-limits"), "an agent that is off has no state said, and told no numbers: {:?}", names_with(&found, "chat-limit"));
}

#[gpui_kit::test]
fn a_plan_that_is_nearly_gone_still_has_its_chip_in_the_bar_when_the_list_says_the_plan(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let part = |percent: u32| crate::limits::Part { percent, fill: percent as f32 / 100.0, pace: crate::limits::Pace::On, resets_in: "3h 30m".into(), at: "17:00".into() };
    let _told = crate::testkit::limits::told_in_test("Claude Code", crate::limits::Said { pools: Vec::new(), five: Some(part(95)), week: Some(part(45)), month: None, resets: Some("17:00".into()), old: None });
    let said = Event::User { text: "hello".into(), queued: false, files: Vec::new() };
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }, said]);
    size_to(cx, handle, 860.0, 760.0);
    cx.update(|cx| view.update(cx, |view, _| view.set_list_limits_source(Rc::new(|_: &str, _: &gpui_kit::App| crate::limits::at_hand::Here { in_list: true, ..Default::default() }))));
    pass(cx, handle, &view, 500);
    let found = boxes(cx, handle);
    assert!(found.contains_key("chat-plan-left"), "a plan that is nearly gone is a warning in the bar, and the list's line does not take it away: {:?}", found.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
}
