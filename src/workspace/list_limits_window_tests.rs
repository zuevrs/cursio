//! The limits at the foot of the tab list (b2837, `list_limits.rs`): ONE piece for each agent that is switched on and has told its plan, in one row between the rows of the tabs and the foot's buttons: the
//! figure of the window that presses most, and nothing else (`limits::at_hand::listed`), with the sign that asks again where the numbers are old. The rows give it their room (the list is as much shorter as the strip is tall, the foot stays
//! where it was), nothing stands there for an agent that has told nothing, whatever state it is in, for one that is off, or where the person turned the line off, a press on a line opens the card of its plan
//! and goes nowhere else, a press on its sign asks the agent, and in the narrowest column a line never reaches out of the column. A real window of GPUI's test platform with stand-in panes; which agents are on is
//! what the test says (`on_in_test`), what an agent told is the stand-in of `limits::told_in_test` or what the agent's own stand-in answers when it is asked (the press that asks is the sign of a card, or of
//! a line of old numbers; a test that has no sign to press asks by `limits::ask_now`, as the sign does), and nothing is read from the agents' files or written.

use super::agent_switch::on_in_test;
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
    let _on = on_in_test(&[("Claude Code", false)]);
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

    // In the piece: the figure of the window that presses most, inside the piece and inside the strip.
    let (piece, words, figure) = (after["side-limits-claude-code"], after["side-limits-claude-code-words"], after["side-limits-claude-code-window-0"]);
    assert!(words[0] >= piece[0] - 0.5 && words[0] + words[2] <= piece[0] + piece[2] + 0.5, "the words end inside the piece: {piece:?} {words:?}");
    assert!(figure[0] >= words[0] - 0.5 && figure[0] + figure[2] <= words[0] + words[2] + 0.5, "and the figure inside the words: {words:?} {figure:?}");
    assert!(piece[0] >= strip[0] - 0.5 && piece[0] + piece[2] <= strip[0] + strip[2] + 0.5, "and the piece inside the strip: {strip:?} {piece:?}");
}

#[gpui_kit::test]
fn the_line_goes_where_the_person_turned_it_off_and_comes_back_with_the_key(cx: &mut TestAppContext) {
    let _on = on_in_test(&[("Claude Code", false)]);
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
    let _on = on_in_test(&[("Claude Code", false)]);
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

/// MENDED to the NEW fact (the plans left Settings): a press on a line opened Settings at the page of the plans and now opens the card of the plan over the line, where the sign and the door are.
#[gpui_kit::test]
fn a_press_on_a_line_opens_the_card_of_its_plan_and_leaves_settings_alone(cx: &mut TestAppContext) {
    let _on = on_in_test(&[("Codex", false)]);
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
    let before = boxes(cx, handle, &ws);
    assert!(!before.keys().any(|name| name.starts_with("limits-menu")), "no card before the press");
    click(cx, handle, "side-limits", "side-limits-codex");
    let after = boxes(cx, handle, &ws);
    assert!(after.keys().any(|name| name.starts_with("limits-menu-head")), "the card of the plan is open: {:?}", after.keys().filter(|name| name.starts_with("limits-menu")).collect::<Vec<_>>());
    assert!(after.keys().any(|name| name == "limits-menu-0"), "with a block for the first window");
    assert_eq!(*asked.borrow(), 0, "Settings was not asked for");
}

/// What Antigravity says when it is asked: the 5 hours and the week.
fn said_when_asked() -> limits::Limits {
    let now = limits::now();
    limits::Limits { five_hour: Some(limits::Window { used: 42.0, resets_at: now + 3 * 3600 }), week: Some(limits::Window { used: 61.0, resets_at: now + 4 * 86_400 }), month: None, seen_at: now, plan: None }
}

/// What Antigravity said a while ago, more than ten minutes: the numbers of its line are old, and the sign that gets them afresh stands beside them.
fn said_a_while_ago() -> limits::Limits {
    limits::Limits { seen_at: limits::now() - 700, ..said_when_asked() }
}

// MENDED to the new fact: the list draws numbers and nothing else. An agent that is on and can be asked had a line before it told (the words of how it stood, with the sign on it); it has none now, in
// whatever state it stands, and the strip takes no room for it. Its state is said under the field of its Thread and on its card in Settings.
#[gpui_kit::test]
fn an_agent_that_is_on_and_has_told_nothing_has_no_line_however_it_can_be_asked(cx: &mut TestAppContext) {
    let _on = on_in_test(&[("Claude Code", false), ("Codex", false), ("Antigravity", false), ("Cursor Agent", false)]);
    let _agy = crate::testkit::limits::antigravity_present_in_test();
    let _cursor = crate::testkit::limits::cursor_present_in_test();
    let (_guard, handle, ws, _clock) = scene(cx);
    let seen = boxes(cx, handle, &ws);
    assert!(strip_names(&seen).is_empty(), "nothing was told: no strip, and no name of a line, for any of the four: {:?}", strip_names(&seen));
    for who in ["Codex", "Antigravity", "Cursor Agent"] {
        assert!(limits::at_hand::kind_of(who, false).is_some_and(|kind| kind != limits::at_hand::Kind::Told), "{who} is on, here and has a state to say, which is not the list's to say");
    }
}

#[gpui_kit::test]
fn an_agent_that_is_off_has_no_line_whatever_it_told_and_one_that_is_not_here_has_none_either(cx: &mut TestAppContext) {
    let _told = crate::testkit::limits::told_in_test("Claude Code", told(62, 38));
    // Nothing is on: the window's list has no agent.
    let (_guard, handle, ws, _clock) = scene(cx);
    let seen = boxes(cx, handle, &ws);
    assert!(strip_names(&seen).is_empty(), "no agent is on: {:?}", strip_names(&seen));
    // Antigravity is on in the list, and its program is not on this computer.
    let _on = on_in_test(&[("Antigravity", false)]);
    let seen = boxes(cx, handle, &ws);
    assert!(!seen.contains_key("side-limits-antigravity"), "its program is not here: no line, and nothing to press: {:?}", strip_names(&seen));
}

// MENDED to the new fact: the sign stood on a line that had no numbers (not read yet); the list has no such line now, so the sign is on a line of old numbers, which is where a read brings something.
#[gpui_kit::test]
fn a_press_on_the_sign_of_a_line_of_old_numbers_asks_the_agent_and_the_fresh_ones_come_to_the_line_in_place_of_the_sign(cx: &mut TestAppContext) {
    let _on = on_in_test(&[("Antigravity", false)]);
    let _agy = crate::testkit::limits::antigravity_present_in_test();
    // Antigravity told ten minutes ago or more: the window asked it then.
    let _first = crate::testkit::limits::answer_antigravity_in_test(Ok(said_a_while_ago()));
    assert!(limits::ask_now("Antigravity"), "the question went out");
    let (_guard, handle, ws, _clock) = scene(cx);
    let before = boxes(cx, handle, &ws);
    assert!(before.contains_key("side-limits-antigravity-window-0") && before.contains_key("side-limits-antigravity-refresh"), "old numbers, and the sign that gets them afresh: {:?}", strip_names(&before));

    let _answering = crate::testkit::limits::answer_antigravity_in_test(Ok(said_when_asked()));
    click(cx, handle, "side-limits", "side-limits-antigravity-refresh");
    let after = boxes(cx, handle, &ws);
    assert!(after.contains_key("side-limits-antigravity-window-0"), "the figure of what it told is on the line: {:?}", strip_names(&after));
    assert!(!after.contains_key("side-limits-antigravity-refresh"), "the numbers are fresh: the sign is gone: {:?}", strip_names(&after));
}

// MENDED to the new fact: an agent that asked for a sign-in when it was asked had a line that was a door to its own sign-in, with no sign. The list has no door and no line for it: nothing came to the list
// for the answer, so nothing is there to go when another answer comes. The door is the card's own button (`the_card_of_a_line_has_its_own_sign_in_where_the_agent_asks_for_one_and_no_numbers_are_left`).
#[gpui_kit::test]
fn an_agent_that_asks_for_a_sign_in_when_asked_has_no_line_on_the_list_and_no_door(cx: &mut TestAppContext) {
    let _on = on_in_test(&[("Antigravity", false)]);
    let _agy = crate::testkit::limits::antigravity_present_in_test();
    let _answering = crate::testkit::limits::answer_antigravity_in_test(Err(crate::testkit::limits::AntigravityFailure::SignIn));
    let (_guard, handle, ws, _clock) = scene(cx);
    let before = boxes(cx, handle, &ws);
    assert!(strip_names(&before).is_empty(), "nothing was told: no line before the question: {:?}", strip_names(&before));
    assert!(limits::ask_now("Antigravity"), "the question goes out, from the card of the agent or from its Thread");
    let seen = boxes(cx, handle, &ws);
    assert_eq!(limits::at_hand::kind_of("Antigravity", false), Some(limits::at_hand::Kind::SignIn), "it asks for a sign-in");
    assert!(strip_names(&seen).is_empty(), "and no line comes to the list for it, a door or any other: {:?}", strip_names(&seen));
}

// MENDED to the new fact: the press-only agent had a line before any press, with the sign that was its one way to be read; the list has no line until a read has told numbers, and the press is made on
// the line under its Thread's field or on its card in Settings (a test asks as the sign does, by `limits::ask_now`). A press that fails leaves the list as it was; the one that tells brings the line.
#[gpui_kit::test]
fn cursor_agent_has_a_line_only_when_a_press_has_read_its_plan_and_a_failed_press_leaves_the_list_as_it_was(cx: &mut TestAppContext) {
    let _on = on_in_test(&[("Cursor Agent", false)]);
    let _here = crate::testkit::limits::cursor_present_in_test();
    let (_guard, handle, ws, _clock) = scene(cx);
    let before = boxes(cx, handle, &ws);
    assert!(strip_names(&before).is_empty(), "pressed only and not pressed yet: no line, and no sign on the list to press: {:?}", strip_names(&before));
    {
        let _answering = crate::testkit::limits::answer_cursor_in_test(Err(crate::testkit::limits::CursorFailure::Silent));
        assert!(limits::ask_now("Cursor Agent"), "a press elsewhere");
        let failed = boxes(cx, handle, &ws);
        assert_eq!(limits::at_hand::kind_of("Cursor Agent", false), Some(limits::at_hand::Kind::CouldNot), "it did not answer");
        assert!(strip_names(&failed).is_empty(), "nothing is made up, and no line comes for a failure: {:?}", strip_names(&failed));
    }
    let _answering = crate::testkit::limits::answer_cursor_in_test(Ok(said_when_asked()));
    assert!(limits::ask_now("Cursor Agent"), "pressed again");
    let after = boxes(cx, handle, &ws);
    assert!(after.contains_key("side-limits-cursor-agent-window-0"), "the figure of what it told is on the line: {:?}", strip_names(&after));
}

// MENDED to the new fact: Grok and omp had a line, with a sign, where their programs are here; they have a line where they told. A press that asks one (a test asks as the sign does) brings that one's
// line and no other's.
#[gpui_kit::test]
fn grok_and_omp_have_a_line_where_they_told_and_a_press_asks_the_one_that_was_pressed(cx: &mut TestAppContext) {
    let (grok, omp) = (crate::sessions::Product::Grok.name(), crate::sessions::Product::Omp.name());
    let stem = |who: &str| format!("side-limits-{}", crate::probe::slug(who, || "agent".to_string()));
    let _on = on_in_test(&[(grok, false), (omp, false)]);
    let (_guard, handle, ws, _clock) = scene(cx);
    let absent = boxes(cx, handle, &ws);
    assert!(strip_names(&absent).is_empty(), "their programs are not here: no line for either: {:?}", strip_names(&absent));

    let _grok = crate::testkit::limits::usage_present_in_test(crate::testkit::limits::UsageWhich::Grok);
    let _omp = crate::testkit::limits::usage_present_in_test(crate::testkit::limits::UsageWhich::Omp);
    let _answering = crate::testkit::limits::answer_usage_in_test(crate::testkit::limits::UsageWhich::Omp, Ok(said_when_asked()));
    let here = boxes(cx, handle, &ws);
    assert!(strip_names(&here).is_empty(), "the programs are here and have said nothing: no line for either, whatever state they stand in: {:?}", strip_names(&here));

    assert!(limits::ask_now(omp), "omp was pressed");
    let after = boxes(cx, handle, &ws);
    assert!(after.contains_key(&format!("{}-window-0", stem(omp))), "omp was pressed and told: {:?}", strip_names(&after));
    assert!(!after.contains_key(&stem(grok)), "Grok was not asked, and has no line: {:?}", strip_names(&after));
}

/// A press on a line opens the card of its plan and goes nowhere else: the line of an agent that asks for a sign-in was a door to its own sign-in in a new tab, and is a line like the others now.
#[gpui_kit::test]
fn a_press_on_the_line_of_an_agent_that_asks_for_a_sign_in_opens_its_card_and_goes_to_no_other_tab(cx: &mut TestAppContext) {
    let _on = on_in_test(&[("Antigravity", false)]);
    let _agy = crate::testkit::limits::antigravity_present_in_test();
    // It told a while ago, and when it was asked again it said that it asks for a sign-in: the numbers stay, with their age.
    let _first = crate::testkit::limits::answer_antigravity_in_test(Ok(said_a_while_ago()));
    assert!(limits::ask_now("Antigravity"), "the first question went out");
    let _then = crate::testkit::limits::answer_antigravity_in_test(Err(crate::testkit::limits::AntigravityFailure::SignIn));
    assert!(limits::ask_now("Antigravity"), "the second question went out");
    let (_guard, handle, ws, _clock) = scene(cx);
    let before = boxes(cx, handle, &ws);
    assert_eq!(limits::at_hand::outcome_of("Antigravity"), Some(limits::at_hand::Outcome::SignIn), "its last answer was a sign-in");
    assert!(before.contains_key("side-limits-antigravity-window-0"), "its numbers stay, so its line does: {:?}", strip_names(&before));
    let tabs = |cx: &mut TestAppContext| cx.update(|cx| (ws.read(cx).tabs.len(), ws.read(cx).active));
    let (count, front) = tabs(cx);

    click(cx, handle, "side-limits", "side-limits-antigravity");
    let after = boxes(cx, handle, &ws);
    assert!(after.keys().any(|name| name.starts_with("limits-menu-head")), "the card of the plan is open: {:?}", after.keys().filter(|name| name.starts_with("limits-menu")).collect::<Vec<_>>());
    assert_eq!(tabs(cx), (count, front), "no tab was opened, and the person stays where he was");
}

/// The one way from the list to an agent's own sign-in is the button of the card that a line opens. It shows where the agent asks for a sign-in and no numbers are left to show.
#[gpui_kit::test]
fn the_card_of_a_line_has_its_own_sign_in_where_the_agent_asks_for_one_and_no_numbers_are_left(cx: &mut TestAppContext) {
    let _on = on_in_test(&[("Antigravity", false)]);
    let _agy = crate::testkit::limits::antigravity_present_in_test();
    let numbers = crate::testkit::limits::told_in_test("Antigravity", told(40, 10));
    let (_guard, handle, ws, _clock) = scene(cx);
    boxes(cx, handle, &ws);
    click(cx, handle, "side-limits", "side-limits-antigravity");
    let open = boxes(cx, handle, &ws);
    assert!(open.contains_key("limits-menu-refresh"), "the card has the sign that asks again: {:?}", open.keys().filter(|name| name.starts_with("limits-menu")).collect::<Vec<_>>());
    assert!(!open.contains_key("limits-menu-sign-in"), "it has numbers and says nothing of a sign-in, so no door");

    // The numbers are gone now (every window they told is over), and the card's own sign finds that the agent asks for a sign-in.
    drop(numbers);
    let _answering = crate::testkit::limits::answer_antigravity_in_test(Err(crate::testkit::limits::AntigravityFailure::SignIn));
    click(cx, handle, "limits-menu", "limits-menu-refresh");
    let after = boxes(cx, handle, &ws);
    assert!(after.contains_key("limits-menu-sign-in"), "the answer was a sign-in and nothing is told: the card has the door to it: {:?}", after.keys().filter(|name| name.starts_with("limits-menu")).collect::<Vec<_>>());
}

// MENDED to the new fact: a line was a mark, a meter and the words of two windows, and a window that did not fit was clipped; the agents are ONE row of pieces now, and a piece goes to a row of its own where
// the column has no room for it. What stays is that nothing reaches out of the column and that the strip is as tall as the rows that were drawn.
#[gpui_kit::test]
fn in_the_narrowest_column_no_piece_reaches_out_of_it_and_the_strip_is_as_tall_as_the_rows_that_were_drawn(cx: &mut TestAppContext) {
    let _on = on_in_test(&[("Claude Code", false), ("Codex", false), ("Antigravity", false)]);
    let _agy = crate::testkit::limits::antigravity_present_in_test();
    let _claude = crate::testkit::limits::told_in_test("Claude Code", told(100, 100));
    let _codex = crate::testkit::limits::told_in_test("Codex", told(62, 38));
    let _antigravity = crate::testkit::limits::told_in_test("Antigravity", told(5, 5));
    let _left = SayingLeft::on();
    let (_guard, handle, ws, _clock) = scene(cx);
    for width in [crate::sidebar::LEAST, crate::sidebar::MOST] {
        cx.update(|cx| ws.update(cx, |ws, _| ws.sidebar.width = Some(width)));
        let seen = boxes(cx, handle, &ws);
        let (side, strip) = (seen["sidebar"], seen["side-limits"]);
        let pieces: Vec<[f32; 4]> = ["claude-code", "codex", "antigravity"].iter().map(|who| seen[&format!("side-limits-{who}")]).collect();
        for piece in &pieces {
            assert!(piece[0] >= side[0] - 0.5 && piece[0] + piece[2] <= side[0] + side[2] + 0.5, "{width}: the piece is inside the column: {side:?} {piece:?}");
        }
        let mut tops: Vec<i32> = pieces.iter().map(|piece| (piece[1] * 2.0).round() as i32).collect();
        tops.sort_unstable();
        tops.dedup();
        assert!(near(strip[3], list_limits::height(tops.len())), "{width}: the strip is as tall as the {} row(s) that were drawn: {strip:?}", tops.len());
        assert!(tops.len() <= pieces.len(), "{width}: no more rows than pieces");
    }
}
