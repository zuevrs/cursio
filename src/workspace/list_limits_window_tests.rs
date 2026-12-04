//! The limits at the foot of the tab list (b2837, `list_limits.rs`): ONE line for each agent whose plan Cursio reads and that has told it, between the rows of the tabs and the foot's buttons. The rows
//! give it their room (the list is as much shorter as the strip is tall, the foot stays where it was), nothing stands there while no agent has told or where the person turned the line off, a press
//! on a line asks for the page of the plans, and in the narrowest column a line never reaches out of the column. A real window of GPUI's test platform with stand-in panes; what an agent told is the
//! stand-in of `limits::told_in_test`, and nothing is read from the agents' files or written.

use super::list_limits;
use super::popover_kit::{click, spots};
use super::sidebar_hide_tests::settle;
use super::tab_list_rows_tests::open;
use super::*;
use crate::limits::{self, Pace, Part, Said};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

// Numbers that no other test gives a pane.
const TAB: PaneId = 9731;
const OTHER: PaneId = 9732;

fn part(percent: u32) -> Part {
    Part { percent, fill: percent as f32 / 100.0, pace: Pace::On, resets_in: "3h 30m".to_string(), at: "17:00".to_string() }
}

/// What an agent told: the 5 hours and the week.
fn told(five: u32, week: u32) -> Said {
    Said { five: Some(part(five)), week: Some(part(week)), month: None, resets: None, old: None }
}

/// A window of 1000 x 700 with the vertical list and two tabs in it.
fn scene(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard) {
    open(cx, &[(TAB, "one"), (OTHER, "two")], false)
}

/// The window is drawn again (what an agent told, or a key, has changed since the last frame), and every control that it drew is read: its left and top edge, its width and its height.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> BTreeMap<String, [f32; 4]> {
    cx.update(|cx| ws.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    spots(cx, handle, "")
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

fn strip_names(seen: &BTreeMap<String, [f32; 4]>) -> Vec<&String> {
    seen.keys().filter(|name| name.starts_with("side-limits")).collect()
}

/// The bars say what is left while this lives and what is used again after it: the choice is the thread's own in a test, and the next test on the thread must not meet it.
struct SayingLeft;

impl SayingLeft {
    fn on() -> SayingLeft {
        limits::set_showing_left(true);
        SayingLeft
    }
}

impl Drop for SayingLeft {
    fn drop(&mut self) {
        limits::set_showing_left(false);
    }
}

#[gpui_kit::test]
fn a_line_stands_between_the_rows_and_the_foot_for_an_agent_that_told_and_the_rows_give_it_their_room(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _clock) = scene(cx);
    let before = boxes(cx, handle, &ws);
    assert!(strip_names(&before).is_empty(), "no agent has told: no strip, and no name of one is left behind: {:?}", strip_names(&before));

    let _told = crate::testkit::limits::told_in_test("Claude Code", told(62, 38));
    let after = boxes(cx, handle, &ws);
    let names = strip_names(&after);
    assert!(after.contains_key("side-limits") && after.contains_key("side-limits-claude-code"), "one line for the agent that told: {names:?}");
    assert!(!after.contains_key("side-limits-codex"), "and none for the agent that did not: {names:?}");

    // The strip lies between the rows of the tabs and the foot, and the rows have given it their room: the list is as much shorter as the strip is tall, and the foot has not moved.
    let (strip, list_before, list, foot_before, foot) = (after["side-limits"], before["side-list"], after["side-list"], before["side-eye"], after["side-eye"]);
    assert!(near(list_before[3] - list[3], list_limits::height(1)), "the list gave back what the strip is tall: {list_before:?} {list:?}");
    assert!(near(strip[3], list_limits::height(1)), "the strip is as tall as the rule says: {strip:?}");
    assert!(strip[1] >= list[1] + list[3] - 0.5, "under the rows: {list:?} {strip:?}");
    assert!(strip[1] + strip[3] <= foot[1] + 0.5, "over the foot's buttons: {strip:?} {foot:?}");
    assert!(near(foot_before[1], foot[1]) && near(foot_before[0], foot[0]), "the foot stays where it was: {foot_before:?} {foot:?}");

    // In the line: the mark, the meter, then the words, in that order and each inside the line; the window that presses most first.
    let (line, meter, words) = (after["side-limits-claude-code"], after["side-limits-claude-code-meter"], after["side-limits-claude-code-words"]);
    assert!(meter[0] >= line[0] - 0.5 && meter[0] + meter[2] <= words[0] + 0.5, "the meter before the words, no overlap: {line:?} {meter:?} {words:?}");
    assert!(words[0] + words[2] <= line[0] + line[2] + 0.5, "the words end inside the line: {line:?} {words:?}");
    let (first, second) = (after["side-limits-claude-code-window-0"], after["side-limits-claude-code-window-1"]);
    assert!(first[0] < second[0] && near(first[1], second[1]), "the two windows that press, side by side, the most used first: {first:?} {second:?}");
}

#[gpui_kit::test]
fn the_line_goes_where_the_person_turned_it_off_and_comes_back_with_the_key(cx: &mut TestAppContext) {
    let _told = crate::testkit::limits::told_in_test("Claude Code", told(62, 38));
    let (_guard, handle, ws, _clock) = scene(cx);
    let on = boxes(cx, handle, &ws);
    assert!(on.contains_key("side-limits-claude-code"), "{:?}", strip_names(&on));

    cx.update(|cx| ws.update(cx, |ws, _| ws.config.limits_in_list = false));
    let off = boxes(cx, handle, &ws);
    assert!(strip_names(&off).is_empty(), "the key is off: no strip, and nothing of the list moved for it: {:?}", strip_names(&off));
    assert!(near(off["side-list"][3], on["side-list"][3] + list_limits::height(1)), "the rows have their room back: {:?} {:?}", on["side-list"], off["side-list"]);

    cx.update(|cx| ws.update(cx, |ws, _| ws.config.limits_in_list = true));
    let again = boxes(cx, handle, &ws);
    assert!(again.contains_key("side-limits-claude-code") && near(again["side-list"][3], on["side-list"][3]), "{:?}", strip_names(&again));

    // With the tabs along the top there is no list, and so no foot for a line to stand in.
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            let config = crate::config::Config { tabs: crate::config::TabsLayout::Horizontal, ..ws.config.clone() };
            ws.apply_config(&config, cx);
        })
    });
    // The column that goes eases away: time passes for it before it is looked at.
    settle(cx);
    let top = boxes(cx, handle, &ws);
    assert!(strip_names(&top).is_empty(), "no list, no strip: {:?}", strip_names(&top));
}

/// What the window tells every Thread (`list_says_limits`): the plan is said in one place, so the Thread's own line stands down only where this line stands.
#[gpui_kit::test]
fn the_list_says_the_plans_for_the_threads_only_while_it_stands_beside_the_panes_with_its_line_on(cx: &mut TestAppContext) {
    let _told = crate::testkit::limits::told_in_test("Claude Code", told(62, 38));
    let (_guard, handle, ws, _clock) = scene(cx);
    let says = |cx: &mut TestAppContext| cx.update(|cx| ws.read(cx).list_says_limits());
    let seen = boxes(cx, handle, &ws);
    assert!(says(cx) && seen.contains_key("side-limits-claude-code"), "the list stands and has the line: it says the plan, the Thread need not: {:?}", strip_names(&seen));

    cx.update(|cx| ws.update(cx, |ws, _| ws.config.limits_in_list = false));
    let seen = boxes(cx, handle, &ws);
    assert!(!says(cx) && strip_names(&seen).is_empty(), "the line of the list is off: the Thread's line is the one place");
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.limits_in_list = true));
    boxes(cx, handle, &ws);
    assert!(says(cx), "and on again, the list says it again");

    // A window under 480 points has no column of the list, whatever the setting says.
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(460.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(cx);
    let seen = boxes(cx, handle, &ws);
    assert!(!says(cx) && strip_names(&seen).is_empty(), "no column in a window this narrow: the Thread says the plan: {:?}", strip_names(&seen));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(cx);
    boxes(cx, handle, &ws);
    assert!(says(cx), "the window is wide again");

    // With the tabs along the top there is no list.
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            let config = crate::config::Config { tabs: crate::config::TabsLayout::Horizontal, ..ws.config.clone() };
            ws.apply_config(&config, cx);
        })
    });
    settle(cx);
    boxes(cx, handle, &ws);
    assert!(!says(cx), "the tabs lie along the top: no list, the Thread says the plan");
}

#[gpui_kit::test]
fn a_press_on_a_line_asks_for_the_page_of_the_plans(cx: &mut TestAppContext) {
    let _told = crate::testkit::limits::told_in_test("Codex", told(15, 33));
    let (_guard, handle, ws, _clock) = scene(cx);
    let asked = Rc::new(RefCell::new(0_usize));
    let ears = asked.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&ws, move |_, event: &WorkspaceEvent, _| {
            if matches!(event, WorkspaceEvent::Subscriptions) {
                *ears.borrow_mut() += 1;
            }
        })
    });
    boxes(cx, handle, &ws);
    click(cx, handle, "side-limits", "side-limits-codex");
    assert_eq!(*asked.borrow(), 1, "one press, one ask for the page of the plans");
}

#[gpui_kit::test]
fn in_the_narrowest_column_a_line_never_reaches_out_of_the_column_and_the_first_window_is_always_seen(cx: &mut TestAppContext) {
    let _told = crate::testkit::limits::told_in_test("Claude Code", told(100, 100));
    let _left = SayingLeft::on();
    let (_guard, handle, ws, _clock) = scene(cx);
    for width in [crate::sidebar::LEAST, crate::sidebar::MOST] {
        cx.update(|cx| ws.update(cx, |ws, _| ws.sidebar.width = Some(width)));
        let seen = boxes(cx, handle, &ws);
        let (side, line, words) = (seen["sidebar"], seen["side-limits-claude-code"], seen["side-limits-claude-code-words"]);
        let first = seen["side-limits-claude-code-window-0"];
        assert!(line[0] >= side[0] - 0.5 && line[0] + line[2] <= side[0] + side[2] + 0.5, "{width}: the line is inside the column: {side:?} {line:?}");
        assert!(words[0] + words[2] <= line[0] + line[2] + 0.5, "{width}: the words end inside the line: {line:?} {words:?}");
        assert!(first[0] >= words[0] - 0.5 && first[0] + first[2] <= words[0] + words[2] + 0.5, "{width}: the first window is whole inside the words: {words:?} {first:?}");
    }
}
