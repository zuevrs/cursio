//! The limits at the foot of the tab list (b2837, `list_limits.rs`): ONE piece for each agent that is switched on and has told its plan, in one row between the rows of the tabs and the foot's buttons: the
//! agent's mark in the thin ring of the window that presses most, and nothing else (`limits::at_hand::listed`); its figure and period come where the piece is pointed at or has the keyboard, and stay beside the
//! ring of a plan that is almost used up. The rows give it their room (the list is as much shorter as the strip is tall, the foot stays where it was), nothing stands there for an agent that has told nothing,
//! whatever state it is in, for one that is off, or where the person turned the line off, a press on a piece opens the card of its plan, where the sign that asks the agent is, and goes nowhere else, and in the
//! narrowest column the row stays one row, nothing reaches out of the column and the agents that have no room in it are behind a chip that opens a menu of them. A real window of GPUI's test platform with stand-in panes; which agents are on is what the test says (`on_in_test`), what an
//! agent told is the stand-in of `limits::told_in_test` or what the agent's own stand-in answers when it is asked (the press that asks is the sign of a card, or of a line of old numbers; a test that has no
//! sign to press asks by `limits::ask_now`, as the sign does), and nothing is read from the agents' files or written. What a screen reader is given is read from the nodes that the test seam keeps.

use super::agent_switch::on_in_test;
use super::list_limits;
use super::popover_kit::{arrived, click, spots};
use super::sidebar_hide_tests::{leave, pass, point_at, settle};
use super::tab_list_rows_tests::open;
use super::*;
use crate::limits::{self, Pace, Part, Said};
use gpui_kit::test::TestWindowExt as _;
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
    Said { pools: Vec::new(), five: Some(part(five)), week: Some(part(week)), month: None, resets: None, old: None }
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

/// The pointer rests on the middle of the control of this name, and time passes (`ms`) for what it lights to come: the words of a lit piece fade in on the window's spring.
fn rest_on(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, name: &str, ms: u64) {
    let [x, y, width, height] = boxes(cx, handle, ws)[name];
    point_at(cx, handle, x + width / 2.0, y + height / 2.0);
    pass(cx, handle, ms);
}

/// Whether `inner` lies inside `outer`, to half a point.
fn inside(inner: [f32; 4], outer: [f32; 4]) -> bool {
    inner[0] >= outer[0] - 0.5 && inner[1] >= outer[1] - 0.5 && inner[0] + inner[2] <= outer[0] + outer[2] + 0.5 && inner[1] + inner[3] <= outer[1] + outer[3] + 0.5
}

/// What of the strip stands still whatever is lit: every box of it but the words that come and go (and the rows and the foot round it), by name.
fn fixed(seen: &BTreeMap<String, [f32; 4]>) -> Vec<(String, [f32; 4])> {
    let comes = |name: &str| ["-words", "-window-0", "-window-1", "-period"].iter().any(|part| name.ends_with(part));
    seen.iter().filter(|(name, _)| (name.starts_with("side-limits") && !comes(name)) || *name == "side-list" || *name == "side-eye").map(|(name, found)| (name.clone(), *found)).collect()
}

/// Whether two readings of `fixed` are the same names at the same places.
fn same_places(a: &[(String, [f32; 4])], b: &[(String, [f32; 4])]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|((one, at), (other, there))| one == other && at.iter().zip(there).all(|(left, right)| near(*left, *right)))
}

/// Tab goes on until the keyboard stands on the stop of this name, in the order that the window has for its stops.
fn tab_to(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    for _ in 0..80 {
        let at = cx
            .update_window(handle, |_, window, cx| {
                window.press("tab", cx);
                window.render_frame(cx);
                window.render_frame(cx);
                crate::controls::stop_here(window)
            })
            .expect("the window is open");
        if at.as_deref() == Some(name) {
            return;
        }
    }
    panic!("Tab does not reach {name}");
}

/// The names of the pieces that show their words now.
fn lit_pieces(seen: &BTreeMap<String, [f32; 4]>) -> Vec<String> {
    seen.keys().filter_map(|name| name.strip_prefix("side-limits-")?.strip_suffix("-words")).map(str::to_string).collect()
}

fn strip_names(seen: &BTreeMap<String, [f32; 4]>) -> Vec<&String> {
    seen.keys().filter(|name| name.starts_with("side-limits")).collect()
}

/// What a reader is given of the control that is named `name`: its role, its name and its value, as the test seam keeps them (the test platform has no reader, so a test that reads this tells the
/// window that one is reading: `screen_reader::hear`).
fn heard(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> Option<(Option<gpui_kit::Role>, String, String)> {
    cx.update_window(handle, |_, window, _| {
        gpui_kit::base::test_support::snapshots(window)
            .iter()
            .find(|node| node.path().last().is_some_and(|id| id.to_string() == name))
            .map(|node| (node.role(), node.label().unwrap_or_default().to_string(), node.value().unwrap_or_default().to_string()))
    })
    .expect("the window is open")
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

    // At rest the piece is the agent's mark in its ring and nothing else: a disc as tall as the line, inside the strip, with no figure beside it and no room kept for one.
    let (piece, ring) = (after["side-limits-claude-code"], after["side-limits-claude-code-ring"]);
    assert!(near(piece[2], piece[3]) && near(piece[3], list_limits::PIECE), "a disc as tall as the line: {piece:?}");
    assert!(inside(ring, piece), "the ring is in the piece: {piece:?} {ring:?}");
    assert!(inside(piece, strip), "and the piece in the strip: {strip:?} {piece:?}");
    assert!(
        !after.contains_key("side-limits-claude-code-words") && !after.contains_key("side-limits-claude-code-window-0") && !after.contains_key("side-limits-claude-code-period"),
        "no figure and no period at rest, for a plan that is far from used up: {:?}",
        strip_names(&after)
    );
    assert!(!after.contains_key("side-limits-claude-code-refresh"), "and no sign: the card is where the agent is asked again: {:?}", strip_names(&after));
}

#[gpui_kit::test]
fn a_piece_is_the_mark_in_the_ring_of_the_window_that_presses_most_and_its_figure_and_period_come_with_the_pointer_and_a_reader_hears_the_window_by_its_period(cx: &mut TestAppContext) {
    let _heard = crate::chat_ui::screen_reader::hear();
    let _on = on_in_test(&[("Codex", false)]);
    // Codex on a plan that has only a week: 8% of it is used, and no 5-hour window is made up for it.
    let _told = crate::testkit::limits::told_in_test("Codex", Said { pools: Vec::new(), five: None, week: Some(part(8)), month: None, resets: None, old: None });
    let (_guard, handle, ws, _clock) = scene(cx);
    let rest = boxes(cx, handle, &ws);
    assert!(rest.contains_key("side-limits-codex-ring"), "the ring is there at rest: {:?}", strip_names(&rest));
    assert!(!rest.contains_key("side-limits-codex-window-0") && !rest.contains_key("side-limits-codex-period"), "and nothing else: the figure comes with the pointer: {:?}", strip_names(&rest));

    rest_on(cx, handle, &ws, "side-limits-codex", 400);
    let lit = boxes(cx, handle, &ws);
    let (piece, words, figure, period) = (lit["side-limits-codex"], lit["side-limits-codex-words"], lit["side-limits-codex-window-0"], lit["side-limits-codex-period"]);
    assert!(piece[0] + piece[2] <= words[0] + 0.5, "the words come after the piece, in the place that the row leaves free: {piece:?} {words:?}");
    assert!(figure[0] + figure[2] <= period[0] + 0.5, "the figure and then the period: {figure:?} {period:?}");
    assert!(period[0] - (figure[0] + figure[2]) < 8.0, "the period is right after its figure, never a line away: {figure:?} {period:?}");
    for each in [figure, period] {
        assert!(inside(each, words), "inside the words of the piece: {words:?} {each:?}");
        assert!((each[1] + each[3] / 2.0 - (piece[1] + piece[3] / 2.0)).abs() <= 3.0, "on the line of the piece: {piece:?} {each:?}");
    }
    let (role, name, _) = heard(cx, handle, "side-limits-codex").expect("a reader finds the piece");
    assert_eq!(role, Some(gpui_kit::Role::Button), "as the thing that is pressed");
    assert!(name.starts_with("Codex.") && name.contains("Weekly limit: 8% used"), "the agent, and the window by its period and the direction of its figure: {name}");
    assert!(!name.contains("5-hour"), "a plan that has only a week has no 5-hour window said for it: {name}");
}

/// His A1569: the figure is for the piece that is pointed at. One piece is lit at a time, the pointer going from one to the next lights the next and not both, and what is round them stands still the
/// whole time: the pieces, the strip, the rows over it and the foot under it. The column is the narrowest and the widest.
#[gpui_kit::test]
fn the_pointer_lights_one_piece_at_a_time_with_its_figure_and_nothing_of_the_row_moves_with_it(cx: &mut TestAppContext) {
    let _on = on_in_test(&[("Codex", false), ("Antigravity", false)]);
    let _agy = crate::testkit::limits::antigravity_present_in_test();
    let _codex = crate::testkit::limits::told_in_test("Codex", Said { pools: Vec::new(), five: None, week: Some(part(48)), month: None, resets: None, old: None });
    let _antigravity = crate::testkit::limits::told_in_test("Antigravity", Said { pools: Vec::new(), five: Some(part(0)), week: None, month: None, resets: None, old: None });
    let (_guard, handle, ws, _clock) = scene(cx);
    for width in [crate::sidebar::LEAST, crate::sidebar::MOST] {
        cx.update(|cx| ws.update(cx, |ws, _| ws.sidebar.width = Some(width)));
        let rest = boxes(cx, handle, &ws);
        assert!(lit_pieces(&rest).is_empty(), "{width}: at rest no piece has words, and no room is kept for them: {:?}", strip_names(&rest));
        let (codex, antigravity) = (rest["side-limits-codex"], rest["side-limits-antigravity"]);
        assert!(codex[0] + codex[2] <= antigravity[0] + 0.5 && antigravity[0] - (codex[0] + codex[2]) < 8.0, "{width}: the pieces stand close together, with a small gap and no hole: {codex:?} {antigravity:?}");
        let standing = fixed(&rest);

        rest_on(cx, handle, &ws, "side-limits-codex", 400);
        let on_codex = boxes(cx, handle, &ws);
        assert_eq!(lit_pieces(&on_codex), vec!["codex".to_string()], "{width}: the piece that is pointed at shows its words, and only it: {:?}", strip_names(&on_codex));
        assert!(same_places(&standing, &fixed(&on_codex)), "{width}: nothing moved for the pointer: {standing:?} {:?}", fixed(&on_codex));
        let words = on_codex["side-limits-codex-words"];
        assert!(words[0] >= antigravity[0] + antigravity[2] - 0.5, "{width}: the words come after the group of the pieces, and cover none of them: {antigravity:?} {words:?}");
        assert!(inside(words, on_codex["side-limits"]), "{width}: and end inside the strip: {words:?}");

        // From one ring to the next: the words of the first go, those of the second come, and nothing moves.
        rest_on(cx, handle, &ws, "side-limits-antigravity", 400);
        let on_next = boxes(cx, handle, &ws);
        assert_eq!(lit_pieces(&on_next), vec!["antigravity".to_string()], "{width}: the next piece is lit and the first is not: {:?}", strip_names(&on_next));
        assert!(same_places(&standing, &fixed(&on_next)), "{width}: nothing moved from one ring to the next: {standing:?} {:?}", fixed(&on_next));

        // The pointer leaves the window: the words go and nothing moved.
        leave(cx, handle, -1.0, -1.0);
        pass(cx, handle, 400);
        let after = boxes(cx, handle, &ws);
        assert!(lit_pieces(&after).is_empty(), "{width}: the pointer left: no words: {:?}", strip_names(&after));
        assert!(same_places(&standing, &fixed(&after)), "{width}: and everything is where it was: {standing:?} {:?}", fixed(&after));
    }
}

/// The keyboard lights the piece it stands on as the pointer does, and one piece is lit at a time: where the last input was a key, the pointer that rests over another piece does not light it.
#[gpui_kit::test]
fn the_keyboard_lights_its_piece_as_the_pointer_does_and_one_piece_is_lit_at_a_time_by_what_the_last_input_was(cx: &mut TestAppContext) {
    let _on = on_in_test(&[("Codex", false), ("Antigravity", false)]);
    let _agy = crate::testkit::limits::antigravity_present_in_test();
    let _codex = crate::testkit::limits::told_in_test("Codex", Said { pools: Vec::new(), five: None, week: Some(part(48)), month: None, resets: None, old: None });
    let _antigravity = crate::testkit::limits::told_in_test("Antigravity", Said { pools: Vec::new(), five: Some(part(0)), week: None, month: None, resets: None, old: None });
    cx.update(crate::app::bind_keys);
    let (_guard, handle, ws, _clock) = scene(cx);
    let rest = boxes(cx, handle, &ws);
    let standing = fixed(&rest);
    assert!(lit_pieces(&rest).is_empty(), "no piece has words at rest: {:?}", strip_names(&rest));

    tab_to(cx, handle, "side-limits-codex");
    pass(cx, handle, 400);
    let keyed = boxes(cx, handle, &ws);
    assert_eq!(lit_pieces(&keyed), vec!["codex".to_string()], "the piece that has the keyboard shows its words: {:?}", strip_names(&keyed));
    assert!(same_places(&standing, &fixed(&keyed)), "nothing moved for the key: {standing:?} {:?}", fixed(&keyed));

    // The pointer comes to the other piece: it is the last input, and that piece is the lit one, and the first is not lit twice.
    rest_on(cx, handle, &ws, "side-limits-antigravity", 400);
    let pointed = boxes(cx, handle, &ws);
    assert_eq!(lit_pieces(&pointed), vec!["antigravity".to_string()], "the pointer is the last input: its piece is lit and the keyboard's is not: {:?}", strip_names(&pointed));

    // A key is the last input again while the pointer rests on the same piece: the keyboard's piece is lit and the pointed one is not.
    tab_to(cx, handle, "side-limits-codex");
    pass(cx, handle, 400);
    let again = boxes(cx, handle, &ws);
    assert_eq!(lit_pieces(&again), vec!["codex".to_string()], "a key is the last input: the piece that has the keyboard is lit and the one under the pointer is not: {:?}", strip_names(&again));
    assert!(same_places(&standing, &fixed(&again)), "and nothing moved: {standing:?} {:?}", fixed(&again));
}

/// A plan that is almost used up keeps its figure beside its ring at rest, as a thing that is not to be missed, and takes the room that it needs for it in the group: nothing else is changed for it.
#[gpui_kit::test]
fn a_plan_that_is_almost_used_up_keeps_its_figure_beside_its_ring_and_the_others_keep_theirs_for_the_pointer(cx: &mut TestAppContext) {
    let _on = on_in_test(&[("Claude Code", false), ("Codex", false)]);
    let _claude = crate::testkit::limits::told_in_test("Claude Code", told(96, 40));
    let _codex = crate::testkit::limits::told_in_test("Codex", told(15, 33));
    let (_guard, handle, ws, _clock) = scene(cx);
    let rest = boxes(cx, handle, &ws);
    assert_eq!(lit_pieces(&rest), vec!["claude-code".to_string()], "the plan that is almost used up has its words at rest, and the other has none: {:?}", strip_names(&rest));
    let (piece, ring, words) = (rest["side-limits-claude-code"], rest["side-limits-claude-code-ring"], rest["side-limits-claude-code-words"]);
    assert!(inside(ring, piece) && inside(words, piece), "the ring and the words are in the piece that is pressed: {piece:?} {ring:?} {words:?}");
    assert!(ring[0] + ring[2] <= words[0] + 0.5, "the words after the ring: {ring:?} {words:?}");
    let standing = fixed(&rest);

    // The pointer on the other piece shows its words in the free place and moves nothing, and the first piece keeps its own.
    rest_on(cx, handle, &ws, "side-limits-codex", 400);
    let on_codex = boxes(cx, handle, &ws);
    assert_eq!(lit_pieces(&on_codex), vec!["claude-code".to_string(), "codex".to_string()], "the figure that is kept stays, and the piece that is pointed at shows its own: {:?}", strip_names(&on_codex));
    assert!(same_places(&standing, &fixed(&on_codex)), "nothing moved: {standing:?} {:?}", fixed(&on_codex));
}

#[gpui_kit::test]
fn a_plan_with_nothing_used_is_a_zero_in_both_periods_and_never_a_missing_reading(cx: &mut TestAppContext) {
    let _heard = crate::chat_ui::screen_reader::hear();
    let _on = on_in_test(&[("Antigravity", false)]);
    let _agy = crate::testkit::limits::antigravity_present_in_test();
    let _told = crate::testkit::limits::told_in_test("Antigravity", told(0, 0));
    let (_guard, handle, ws, _clock) = scene(cx);
    let seen = boxes(cx, handle, &ws);
    for part in ["", "-ring"] {
        assert!(seen.contains_key(&format!("side-limits-antigravity{part}")), "a plan that used nothing has its piece, with its ring: {:?}", strip_names(&seen));
    }
    rest_on(cx, handle, &ws, "side-limits-antigravity", 400);
    let lit = boxes(cx, handle, &ws);
    for part in ["-window-0", "-period"] {
        assert!(lit.contains_key(&format!("side-limits-antigravity{part}")), "and its figure and its period where it is pointed at, a zero and not a gap: {:?}", strip_names(&lit));
    }
    let (_, name, _) = heard(cx, handle, "side-limits-antigravity").expect("a reader finds the piece");
    assert!(name.contains("5-hour limit: 0% used") && name.contains("Weekly limit: 0% used"), "both periods say 0, and they are not said as nothing: {name}");
    assert!(!name.contains("Updated"), "numbers that are fresh have no age: {name}");
}

#[gpui_kit::test]
fn a_high_short_window_is_the_figure_and_is_said_first_and_in_words_and_where_left_is_asked_for_everything_says_left(cx: &mut TestAppContext) {
    let _heard = crate::chat_ui::screen_reader::hear();
    let _on = on_in_test(&[("Claude Code", false)]);
    let _told = crate::testkit::limits::told_in_test("Claude Code", told(78, 8));
    let (_guard, handle, ws, _clock) = scene(cx);
    boxes(cx, handle, &ws);
    let (_, name, _) = heard(cx, handle, "side-limits-claude-code").expect("a reader finds the piece");
    let (five, week) = (name.find("5-hour limit: 78% used"), name.find("Weekly limit: 8% used"));
    assert!(five.is_some() && week.is_some() && five < week, "the window that presses most is said first: {name}");
    assert!(name.contains("Running low"), "a window that is going says so in words, and not in its colour alone: {name}");
    {
        let _left = SayingLeft::on();
        boxes(cx, handle, &ws);
        let (_, name, _) = heard(cx, handle, "side-limits-claude-code").expect("a reader finds the piece");
        assert!(name.contains("5-hour limit: 22% left") && name.contains("Weekly limit: 92% left"), "every figure of the piece is said as left: {name}");
        assert!(!name.contains(" used"), "and none as used: {name}");
        assert!(name.find("5-hour").is_some_and(|five| name.find("Weekly").is_some_and(|week| five < week)), "the window that presses most (by what is used) is still first: {name}");
    }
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
    limits::Limits { pools: Vec::new(), five_hour: Some(limits::Window { used: 42.0, resets_at: now + 3 * 3600 }), week: Some(limits::Window { used: 61.0, resets_at: now + 4 * 86_400 }), month: None, seen_at: now, plan: None }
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

// MENDED to the new fact (and again): the sign stood on a line that had no numbers, then on a line of old numbers; the row has no sign now (a piece is the mark in its ring, and the one way to ask is the
// card's own sign, as the one that a press on the piece opens). Old numbers keep their piece, and a reader hears their age; the card asks the agent and the fresh numbers come to the piece.
#[gpui_kit::test]
fn a_piece_of_old_numbers_has_no_sign_and_the_card_it_opens_asks_the_agent_and_the_fresh_ones_come_to_the_piece(cx: &mut TestAppContext) {
    let _heard = crate::chat_ui::screen_reader::hear();
    let _on = on_in_test(&[("Antigravity", false)]);
    let _agy = crate::testkit::limits::antigravity_present_in_test();
    // Antigravity told ten minutes ago or more: the window asked it then.
    let _first = crate::testkit::limits::answer_antigravity_in_test(Ok(said_a_while_ago()));
    assert!(limits::ask_now("Antigravity"), "the question went out");
    let (_guard, handle, ws, _clock) = scene(cx);
    let before = boxes(cx, handle, &ws);
    assert!(before.contains_key("side-limits-antigravity-ring"), "old numbers keep their piece: {:?}", strip_names(&before));
    assert!(!before.contains_key("side-limits-antigravity-refresh"), "and the row has no sign for them: {:?}", strip_names(&before));
    let (_, aged, _) = heard(cx, handle, "side-limits-antigravity").expect("a reader finds the piece");
    assert!(aged.contains("Updated"), "a reader hears that the numbers are old: {aged}");

    let _answering = crate::testkit::limits::answer_antigravity_in_test(Ok(said_when_asked()));
    click(cx, handle, "side-limits", "side-limits-antigravity");
    click(cx, handle, "limits-menu", "limits-menu-refresh");
    boxes(cx, handle, &ws);
    let (_, fresh, _) = heard(cx, handle, "side-limits-antigravity").expect("a reader finds the piece");
    assert!(!fresh.contains("Updated"), "the numbers are fresh: the piece does not say that they are old: {fresh}");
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
    assert!(after.contains_key("side-limits-cursor-agent"), "what it told has its piece in the row: {:?}", strip_names(&after));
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
    assert!(after.contains_key(&stem(omp)), "omp was pressed and told: {:?}", strip_names(&after));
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
    assert!(before.contains_key("side-limits-antigravity"), "its numbers stay, so its piece does: {:?}", strip_names(&before));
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

// MENDED to the new fact: the agents were pieces that went to rows of their own where the column had no room (the strip was as tall as the rows that were drawn); they are ONE row now, and the ones that
// have no room in it are behind a chip. What stays is that nothing reaches out of the column, and that the strip is as tall as the rule says.
#[gpui_kit::test]
fn in_the_narrowest_column_nothing_reaches_out_of_it_and_the_strip_is_one_row_as_tall_as_it_was_told(cx: &mut TestAppContext) {
    let _on = on_in_test(&[("Claude Code", false), ("Codex", false), ("Antigravity", false)]);
    let _agy = crate::testkit::limits::antigravity_present_in_test();
    // Three plans that are almost used up: each keeps its figure beside its ring, so the row has no room for all three in the narrowest column.
    let _claude = crate::testkit::limits::told_in_test("Claude Code", told(100, 100));
    let _codex = crate::testkit::limits::told_in_test("Codex", told(95, 60));
    let _antigravity = crate::testkit::limits::told_in_test("Antigravity", told(91, 20));
    let _left = SayingLeft::on();
    let (_guard, handle, ws, _clock) = scene(cx);
    for width in [crate::sidebar::LEAST, crate::sidebar::MOST] {
        cx.update(|cx| ws.update(cx, |ws, _| ws.sidebar.width = Some(width)));
        let seen = boxes(cx, handle, &ws);
        let (side, strip) = (seen["sidebar"], seen["side-limits"]);
        let drawn: Vec<(&str, [f32; 4])> = ["claude-code", "codex", "antigravity", "more"]
            .into_iter()
            .filter_map(|who| seen.get(&format!("side-limits-{who}")).map(|found| (who, *found)))
            .collect();
        assert!(drawn.iter().any(|(who, _)| *who == "claude-code"), "{width}: the agent that presses most is always in the row: {:?}", strip_names(&seen));
        for (who, found) in &drawn {
            assert!(found[0] >= side[0] - 0.5 && found[0] + found[2] <= side[0] + side[2] + 0.5, "{width}: {who} is inside the column: {side:?} {found:?}");
        }
        let mut tops: Vec<i32> = drawn.iter().map(|(_, found)| (found[1] * 2.0).round() as i32).collect();
        tops.dedup();
        assert_eq!(tops.len(), 1, "{width}: one row, however many agents there are: {drawn:?}");
        assert!(near(strip[3], list_limits::height(1)), "{width}: the strip is as tall as the rule says for one row: {strip:?}");
    }
}

#[gpui_kit::test]
fn where_the_row_has_no_room_for_every_agent_a_chip_stands_for_the_rest_and_a_press_on_it_opens_a_menu_of_them_that_opens_their_cards(cx: &mut TestAppContext) {
    let _heard = crate::chat_ui::screen_reader::hear();
    let _on = on_in_test(&[("Claude Code", false), ("Codex", false), ("Antigravity", false)]);
    let _agy = crate::testkit::limits::antigravity_present_in_test();
    let _claude = crate::testkit::limits::told_in_test("Claude Code", told(100, 100));
    let _codex = crate::testkit::limits::told_in_test("Codex", told(95, 60));
    let _antigravity = crate::testkit::limits::told_in_test("Antigravity", told(91, 20));
    let (_guard, handle, ws, _clock) = scene(cx);
    cx.update(|cx| ws.update(cx, |ws, _| ws.sidebar.width = Some(crate::sidebar::LEAST)));
    let narrow = boxes(cx, handle, &ws);
    assert!(narrow.contains_key("side-limits-more"), "the column has no room for three: a chip stands for the rest: {:?}", strip_names(&narrow));
    let shown: Vec<&str> = ["claude-code", "codex", "antigravity"].into_iter().filter(|who| narrow.contains_key(&format!("side-limits-{who}"))).collect();
    assert!(shown.first() == Some(&"claude-code") && shown.len() < 3, "the agent that presses most stays, and not every agent is in the row: {shown:?}");
    let (strip, chip) = (narrow["side-limits"], narrow["side-limits-more"]);
    assert!(near(strip[3], list_limits::height(1)), "the row is as tall with the chip as without it: {strip:?}");
    assert!(shown.iter().all(|who| narrow[&format!("side-limits-{who}")][0] + narrow[&format!("side-limits-{who}")][2] <= chip[0] + 0.5), "the chip is after the pieces: {chip:?}");
    // A reader finds the chip as a button that is named by what it stands for.
    let (role, name, _) = heard(cx, handle, "side-limits-more").expect("a reader finds the chip");
    assert_eq!(role, Some(gpui_kit::Role::Button));
    let hidden: Vec<&str> = ["Claude Code", "Codex", "Antigravity"].into_iter().filter(|who| !shown.iter().any(|shown| who.to_lowercase().replace(' ', "-") == *shown)).collect();
    assert!(hidden.iter().all(|who| name.contains(who)) && !name.contains("Claude Code"), "named by the agents that it stands for: {name}");

    click(cx, handle, "side-limits", "side-limits-more");
    let menu = boxes(cx, handle, &ws);
    let rows: Vec<&String> = menu.keys().filter(|name| name.starts_with("limits-more-")).collect();
    assert_eq!(rows.len(), hidden.len(), "a line for each agent that has no piece, and for no other: {rows:?}");
    click(cx, handle, "limits-more", "limits-more-0");
    let card = boxes(cx, handle, &ws);
    assert!(card.keys().any(|name| name.starts_with("limits-menu-head")), "a press on a line opens the card of that plan: {:?}", card.keys().filter(|name| name.starts_with("limits-")).collect::<Vec<_>>());
    assert!(!card.keys().any(|name| name.starts_with("limits-more-")), "and the menu of the rest is gone, so that two menus are never open");

    // With the column as wide as it goes every agent has its piece and no chip stands in the row.
    cx.update(|cx| ws.update(cx, |ws, _| ws.sidebar.menu = None));
    cx.update(|cx| ws.update(cx, |ws, _| ws.sidebar.width = Some(crate::sidebar::MOST)));
    let wide = boxes(cx, handle, &ws);
    assert!(!wide.contains_key("side-limits-more"), "room for all: no chip: {:?}", strip_names(&wide));
}

#[gpui_kit::test]
fn the_card_has_one_figure_for_each_window_the_one_that_presses_most_first_and_a_reader_hears_each_by_its_period_in_the_direction_of_the_figure(cx: &mut TestAppContext) {
    let _heard = crate::chat_ui::screen_reader::hear();
    let _on = on_in_test(&[("Codex", false)]);
    let _told = crate::testkit::limits::told_in_test("Codex", told(15, 33));
    let (_guard, handle, ws, _clock) = scene(cx);
    boxes(cx, handle, &ws);
    click(cx, handle, "side-limits", "side-limits-codex");
    arrived(cx, handle, "limits-menu");
    let open = boxes(cx, handle, &ws);
    // The week presses more, so it is the first section, and each section is a meter that a reader finds by the window's name.
    let (first, second) = (heard(cx, handle, "limits-menu-0").expect("the first section"), heard(cx, handle, "limits-menu-1").expect("the second section"));
    assert_eq!((first.0, first.1.as_str()), (Some(gpui_kit::Role::Meter), "Weekly limit"));
    assert!(first.2.starts_with("33% used"), "its value is its one figure, in the direction that the figure is said: {}", first.2);
    assert_eq!((second.0, second.1.as_str()), (Some(gpui_kit::Role::Meter), "5-hour limit"));
    assert!(second.2.starts_with("15% used"), "{}", second.2);
    for at in 0..2 {
        let name = |part: &str| format!("limits-menu-{at}-{part}");
        for part in ["title", "resets", "used", "bar"] {
            assert!(open.contains_key(&name(part)), "{} is drawn: {:?}", name(part), open.keys().filter(|name| name.starts_with("limits-menu")).collect::<Vec<_>>());
        }
        assert!(!open.contains_key(&name("left")), "a window is one figure: what is left is not said beside what is used");
        // MENDED to the new fact: the figure is at the left of the first line and when it resets at its right, the bar is under that line, and the period is under the bar.
        let (title, used, resets, bar) = (open[&name("title")], open[&name("used")], open[&name("resets")], open[&name("bar")]);
        assert!(used[0] + used[2] <= resets[0] + 0.5, "the figure at the left of when it resets, on one line: {used:?} {resets:?}");
        assert!(bar[1] >= used[1] + used[3] - 0.5 && bar[1] >= resets[1] + resets[3] - 0.5, "the bar is under the line of the figure and when it resets: {used:?} {resets:?} {bar:?}");
        assert!(bar[0] <= used[0] + 0.5 && bar[0] + bar[2] >= resets[0] + resets[2] - 0.5, "and as wide as that line: {used:?} {resets:?} {bar:?}");
        assert!(title[1] >= bar[1] + bar[3] - 0.5, "the period is under the bar: {title:?} {bar:?}");
    }
}

#[gpui_kit::test]
fn where_left_is_asked_for_the_card_says_each_window_as_left_in_its_figure_its_value_and_its_bar(cx: &mut TestAppContext) {
    let _heard = crate::chat_ui::screen_reader::hear();
    let _left = SayingLeft::on();
    let _on = on_in_test(&[("Codex", false)]);
    let _told = crate::testkit::limits::told_in_test("Codex", told(15, 33));
    let (_guard, handle, ws, _clock) = scene(cx);
    boxes(cx, handle, &ws);
    click(cx, handle, "side-limits", "side-limits-codex");
    arrived(cx, handle, "limits-menu");
    boxes(cx, handle, &ws);
    let first = heard(cx, handle, "limits-menu-0").expect("the first section");
    assert!(first.2.starts_with("67% left") && !first.2.contains("used"), "the week, 33% used, is 67% left: {}", first.2);
    let (_, name, _) = heard(cx, handle, "side-limits-codex").expect("a reader finds the piece under the card");
    assert!(name.contains("Weekly limit: 67% left") && name.contains("5-hour limit: 85% left"), "the piece says the same direction as the card: {name}");
}

#[gpui_kit::test]
fn a_card_that_is_open_over_a_piece_follows_the_answer_that_comes_while_it_is_open(cx: &mut TestAppContext) {
    let _heard = crate::chat_ui::screen_reader::hear();
    let _on = on_in_test(&[("Antigravity", false)]);
    let _agy = crate::testkit::limits::antigravity_present_in_test();
    // It told a while ago: its numbers are old, and the card of its plan opens over the piece.
    let _first = crate::testkit::limits::answer_antigravity_in_test(Ok(said_a_while_ago()));
    assert!(limits::ask_now("Antigravity"), "the first question went out");
    let (_guard, handle, ws, _clock) = scene(cx);
    boxes(cx, handle, &ws);
    let (_, piece, _) = heard(cx, handle, "side-limits-antigravity").expect("a reader finds the piece");
    assert!(piece.contains("Updated"), "numbers that are old say how old they are: {piece}");
    click(cx, handle, "side-limits", "side-limits-antigravity");
    let open = boxes(cx, handle, &ws);
    assert!(open.contains_key("limits-menu-0-used"), "the card has the numbers it was told: {:?}", open.keys().filter(|name| name.starts_with("limits-menu")).collect::<Vec<_>>());
    assert!(heard(cx, handle, "limits-menu-0").is_some_and(|node| node.2.starts_with("61% used")), "the week is 61% used");
    // A question that went out from elsewhere (its Thread's line, or the card's own sign) comes back with other numbers while the card is open.
    let now = limits::now();
    let fresh = limits::Limits { week: Some(limits::Window { used: 70.0, resets_at: now + 4 * 86_400 }), seen_at: now, ..said_when_asked() };
    let _second = crate::testkit::limits::answer_antigravity_in_test(Ok(fresh));
    assert!(limits::ask_now("Antigravity"), "the second question went out");
    let after = boxes(cx, handle, &ws);
    assert!(after.contains_key("limits-menu-0-used"), "the card is still open: {:?}", after.keys().filter(|name| name.starts_with("limits-menu")).collect::<Vec<_>>());
    assert!(heard(cx, handle, "limits-menu-0").is_some_and(|node| node.2.starts_with("70% used")), "and says what came, not what it had");
    let (_, piece, _) = heard(cx, handle, "side-limits-antigravity").expect("a reader finds the piece");
    assert!(!piece.contains("Updated"), "the numbers are fresh: the piece does not say that they are old: {piece}");
}

#[gpui_kit::test]
fn numbers_that_went_while_the_card_was_open_leave_no_zero_in_their_place(cx: &mut TestAppContext) {
    let _on = on_in_test(&[("Antigravity", false)]);
    let _agy = crate::testkit::limits::antigravity_present_in_test();
    let numbers = crate::testkit::limits::told_in_test("Antigravity", told(40, 10));
    let (_guard, handle, ws, _clock) = scene(cx);
    boxes(cx, handle, &ws);
    click(cx, handle, "side-limits", "side-limits-antigravity");
    let open = boxes(cx, handle, &ws);
    assert!(open.contains_key("limits-menu-0-used"), "the card has the numbers: {:?}", open.keys().filter(|name| name.starts_with("limits-menu")).collect::<Vec<_>>());
    // Every window it told is over: what the agent said is void, and nothing is drawn in its place that says that it is 0.
    drop(numbers);
    let after = boxes(cx, handle, &ws);
    assert!(!after.keys().any(|name| name.starts_with("limits-menu-0")), "no section is left for a window that nothing told: {:?}", after.keys().filter(|name| name.starts_with("limits-menu")).collect::<Vec<_>>());
    assert!(!after.keys().any(|name| name.starts_with("side-limits-antigravity")), "and no piece: {:?}", strip_names(&after));
}
