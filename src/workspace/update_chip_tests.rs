//! The chip of the update mark (build285, his A836 and A837: «сделано прикольнее иконками, а не просто 3 апдейтс»): the marks of the things that have a newer version,
//! up to three, each lying a third over the one before, `+N` after the third, a download arrow and no words. Windows of GPUI's test platform with the rows given by hand
//! (`update_rows_tests::open`), so no program is started and nothing is asked of a network: no agent with an update, one, three and five, and the width rules of the bar.

use super::popover_kit::click;
use super::update_notice::{self, CHIP_PAD, MARK_SIZE, MARK_STEP};
use super::update_rows_tests::{boxes, drawn, look, open, record, three};
use crate::design::rhythm::CONTROL;
use crate::update_check::agents::AgentLook;
use gpui_kit::TestAppContext;

const NEWEST: &str = "0.1.0-alpha.2";
/// The hairline of a card of a stack is inside its box, one point on each side, and what a probe says of a mark is the box within it: 18 across for a mark of 20.
const RIM: f32 = 1.0;

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.51
}

/// The five agents of a Mac that is behind with all of them, in the order of the Agents page (Cursor Agent is told by the day of its build).
fn five() -> Vec<AgentLook> {
    vec![
        look("claude", "2.1.2", "2.1.9"),
        look("codex", "0.162.0", "0.164.0"),
        look("gemini", "0.63.1", "0.65.0"),
        look("cursor", "2026.11.05-86047df", "2026.11.13-eacade1"),
        look("pi", "1.0.0", "1.1.0"),
    ]
}

/// The names of the parts of the chip that are drawn, left to right.
fn parts(all: &std::collections::BTreeMap<String, [f32; 4]>) -> Vec<String> {
    let mut named: Vec<(&String, &[f32; 4])> = all.iter().filter(|(name, _)| name.starts_with("update-mark-")).collect();
    named.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    named.into_iter().map(|(name, _)| name.trim_start_matches("update-mark-").to_string()).collect()
}

#[gpui_kit::test]
fn no_agent_with_an_update_has_no_chip_and_no_part_of_one(cx: &mut TestAppContext) {
    let (_guard, handle, _, _) = open(cx, 1000.0, "chip-none", record("", Vec::new()), true);
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-mark"), "nothing is newer: no mark");
    assert!(parts(&all).is_empty(), "{:?}", all.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn one_agent_is_its_mark_and_the_arrow_and_the_chip_is_as_wide_as_they_are_and_no_wider(cx: &mut TestAppContext) {
    let (_guard, handle, _, _) = open(cx, 1000.0, "chip-one", record("", vec![look("claude", "2.1.2", "2.1.9")]), true);
    let all = boxes(cx, handle);
    let (chip, claude, arrow) = (all["update-mark"], all["update-mark-claude"], all["update-mark-arrow"]);
    assert_eq!(parts(&all), ["claude", "arrow"], "the mark and the arrow, and no `+N`, no word: {:?}", all.keys().collect::<Vec<_>>());
    // The chip is a button of the bar's own height, and as wide as its padding, the mark, the step to the arrow and the arrow: no word takes any room.
    assert!(near(chip[3], CONTROL), "{chip:?}");
    assert!(near(chip[2], update_notice::chip_width(1)), "{chip:?} against {}", update_notice::chip_width(1));
    assert!(near(claude[2] + 2.0 * RIM, MARK_SIZE) && near(claude[3] + 2.0 * RIM, MARK_SIZE), "a mark is 20 across, its rim with it: {claude:?}");
    assert!(near(claude[0] - RIM, chip[0] + CHIP_PAD), "the mark stands after the padding: {claude:?} {chip:?}");
    assert!(near(claude[1] + claude[3] / 2.0, chip[1] + chip[3] / 2.0), "and in the middle of the chip's height: {claude:?} {chip:?}");
    assert!(arrow[0] >= claude[0] + claude[2] && near(arrow[0] + arrow[2], chip[0] + chip[2] - CHIP_PAD), "the arrow is the last thing, before the padding: {arrow:?} {chip:?}");
    assert!(near(arrow[1] + arrow[3] / 2.0, chip[1] + chip[3] / 2.0), "{arrow:?}");
    // A press opens what it opens today: the list.
    click(cx, handle, "", "update-mark");
    let all = boxes(cx, handle);
    assert!(drawn(&all, "update-list") && drawn(&all, "update-list-row-claude"), "{:?}", all.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn three_agents_are_three_marks_that_lie_a_third_over_one_another_in_the_order_of_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, _, _) = open(cx, 1000.0, "chip-three", record("", three()), true);
    let all = boxes(cx, handle);
    let (chip, claude, codex, gemini) = (all["update-mark"], all["update-mark-claude"], all["update-mark-codex"], all["update-mark-gemini"]);
    assert_eq!(parts(&all), ["claude", "codex", "gemini", "arrow"], "the order of the list, no `+N` for three: {:?}", all.keys().collect::<Vec<_>>());
    for mark in [claude, codex, gemini] {
        assert!(near(mark[2] + 2.0 * RIM, MARK_SIZE) && near(mark[3] + 2.0 * RIM, MARK_SIZE), "{mark:?}");
        assert!(near(mark[1], claude[1]), "on one line: {mark:?} {claude:?}");
    }
    // Each lies over the one before: the next begins one step on, which is less than a mark, by a third of it (6.5 of 20; the layout lands on whole points, so 6 or 7 is what is measured).
    assert!(near(codex[0] - claude[0], MARK_STEP) && near(gemini[0] - codex[0], MARK_STEP), "{claude:?} {codex:?} {gemini:?}");
    for (before, after) in [(claude, codex), (codex, gemini)] {
        let over = (before[0] + before[2] + RIM) - (after[0] - RIM);
        assert!((5.0..=8.0).contains(&over), "they overlap by about a third of a mark: {over}");
    }
    assert!(near(chip[2], update_notice::chip_width(3)), "{chip:?}");
    // A sum of boxes that were each put on a whole point is told to the whole point.
    let end = gemini[0] + gemini[2] + RIM + crate::controls::SM + crate::controls::ICON + CHIP_PAD;
    assert!((end - (chip[0] + chip[2])).abs() <= 1.0, "the last mark, a step, the arrow and the padding end the chip: {gemini:?} {chip:?}");
}

#[gpui_kit::test]
fn five_agents_are_three_marks_and_plus_two_and_the_marks_after_the_third_are_not_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, _, _) = open(cx, 1000.0, "chip-five", record("", five()), true);
    let all = boxes(cx, handle);
    assert_eq!(parts(&all), ["claude", "codex", "gemini", "more", "arrow"], "{:?}", all.keys().collect::<Vec<_>>());
    assert!(!drawn(&all, "update-mark-cursor") && !drawn(&all, "update-mark-pi"), "the fourth and the fifth are in the `+2`, not drawn");
    let (chip, gemini, more, arrow) = (all["update-mark"], all["update-mark-gemini"], all["update-mark-more"], all["update-mark-arrow"]);
    assert!(more[0] >= gemini[0] + gemini[2] && more[0] + more[2] <= arrow[0], "`+2` stands between the third mark and the arrow: {gemini:?} {more:?} {arrow:?}");
    assert!(near(chip[2], update_notice::chip_width(5)) && near(chip[3], CONTROL), "{chip:?}");
    // The list that it opens has the five rows, which the chip does not draw.
    click(cx, handle, "", "update-mark");
    let all = boxes(cx, handle);
    for key in ["claude", "codex", "gemini", "cursor", "pi"] {
        assert!(drawn(&all, &format!("update-list-row-{key}")), "{key}");
    }
}

#[gpui_kit::test]
fn cursios_own_mark_is_the_first_of_the_chip_when_the_app_is_newer_too(cx: &mut TestAppContext) {
    let (_guard, handle, _, _) = open(cx, 1000.0, "chip-app", record(NEWEST, three()), true);
    let all = boxes(cx, handle);
    assert_eq!(parts(&all), ["app", "claude", "codex", "more", "arrow"], "Cursio first, then the agents, and `+1` for Gemini CLI: {:?}", all.keys().collect::<Vec<_>>());
    assert!(near(all["update-mark"][2], update_notice::chip_width(4)));
}

#[gpui_kit::test]
fn the_chip_has_the_width_that_the_bar_was_told(cx: &mut TestAppContext) {
    for (count, looks) in [(1, five()[..1].to_vec()), (2, five()[..2].to_vec()), (3, three()), (5, five())] {
        let (_guard, handle, _, _) = open(cx, 1000.0, &format!("chip-width-{count}"), record("", looks), true);
        let all = boxes(cx, handle);
        assert!(near(all["update-mark"][2], update_notice::mark_room_of(count, false) - crate::controls::SM), "{count}: the room the bar keeps is the chip and the step after it");
    }
}

#[gpui_kit::test]
fn the_geometry_of_the_chip_does_not_depend_on_the_look_of_the_agents_icons(cx: &mut TestAppContext) {
    let plain = {
        let (_guard, handle, _, _) = open(cx, 1000.0, "chip-plain", record("", five()), true);
        boxes(cx, handle)
    };
    crate::widgets::set_agent_icons(crate::config::AgentIcons::Colour);
    let colour = {
        let (_guard, handle, _, _) = open(cx, 1000.0, "chip-colour", record("", five()), true);
        boxes(cx, handle)
    };
    crate::widgets::set_agent_icons(crate::config::AgentIcons::Plain);
    for name in ["update-mark", "update-mark-claude", "update-mark-codex", "update-mark-gemini", "update-mark-more", "update-mark-arrow"] {
        assert!(plain[name].iter().zip(colour[name]).all(|(a, b)| near(*a, b)), "{name}: {:?} against {:?}", plain[name], colour[name]);
    }
}

#[gpui_kit::test]
fn under_480_points_the_chip_is_the_green_dot_alone_and_has_no_marks_in_it(cx: &mut TestAppContext) {
    {
        let (_guard, handle, _, _) = open(cx, 479.0, "chip-narrow", record(NEWEST, five()), true);
        let all = boxes(cx, handle);
        let chip = all["update-mark"];
        assert!(near(chip[2], CONTROL) && near(chip[3], CONTROL), "a button of the bar and nothing more: {chip:?}");
        assert!(parts(&all).is_empty(), "no mark, no `+N`, no arrow in a button that is a dot: {:?}", all.keys().collect::<Vec<_>>());
        assert!(near(update_notice::mark_room_of(6, true), CONTROL + crate::controls::SM), "and it takes the room it always took");
    }
    // A window of 480 points has the chip, in the room that the bar gives it. (The room is there because the strip's chip, at the left of the tabs, is the folder and its dot alone under
    // 576 points, `strip_scope::COMPACT_UNDER`, which was 540 before the clock stood at the left of the strip again: with its words the chip took 85 points more and `bar-more` stood 25 points
    // over the edge of a window of 480.)
    let (_guard, handle, _, _) = open(cx, 480.0, "chip-480", record(NEWEST, five()), true);
    let all = boxes(cx, handle);
    assert!(near(all["update-mark"][2], update_notice::chip_width(6)) && drawn(&all, "update-mark-app"), "{:?}", all.keys().collect::<Vec<_>>());
    let (chip, search, more) = (all["update-mark"], all["palette"], all["bar-more"]);
    assert!(chip[0] + chip[2] <= search[0] && search[0] + search[2] <= more[0] && more[0] + more[2] <= 480.0, "{chip:?} {search:?} {more:?}");
}

/// The chip of Cursio and five agents stands inside every window from 480 points up, beside the clock, the strip's chip, the search and the menu, and no part of the bar's row lies over
/// another (`build_horizontal_sessions_door`, his A983c: the clock takes 36 points at the left of the strip again, and `strip_scope::COMPACT_UNDER` was set when it was not there: at 540
/// the right group stood a point past the edge, so the width is 576 now). The widths are where the room of the row runs out: the edge of the compact chip (575 and 576, 539 and 540
/// where it was before the clock) and the rest.
#[gpui_kit::test]
fn the_chip_of_five_agents_stands_inside_a_window_from_480_points_with_the_clock_and_the_strips_chip(cx: &mut TestAppContext) {
    let mut over = Vec::new();
    for width in [480.0_f32, 500.0, 520.0, 539.0, 540.0, 541.0, 560.0, 575.0, 576.0, 577.0, 600.0, 700.0, 1000.0] {
        let (_guard, handle, _, _) = open(cx, width, &format!("chip-at-{width}"), record(NEWEST, five()), true);
        let all = boxes(cx, handle);
        let row: Vec<(&str, [f32; 4])> = ["sessions", "strip-scope-chip", "update-mark", "palette", "bar-more"]
            .into_iter()
            .map(|name| (name, all.get(name).copied().unwrap_or_else(|| panic!("{width}: the bar draws {name}: {:?}", all.keys().collect::<Vec<_>>()))))
            .collect();
        let end = row.iter().map(|(_, spot)| spot[0] + spot[2]).fold(0.0_f32, f32::max);
        let lies_over: Vec<String> = row.windows(2).filter(|pair| pair[0].1[0] + pair[0].1[2] > pair[1].1[0] + 0.5).map(|pair| format!("{} over {}", pair[0].0, pair[1].0)).collect();
        if end > width + 0.5 || !lies_over.is_empty() {
            over.push(format!("{width}: the row ends at {end:.1}, {lies_over:?}, {row:?}"));
        }
    }
    assert!(over.is_empty(), "{over:#?}");
}
