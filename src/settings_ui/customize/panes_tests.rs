//! The list and the open thing beside it: what a press on a row opens, what is wrong is told before anything is pressed, what a change that was asked for does when the person goes on to
//! another thing or another list, and where the form that adds and the buttons of the open thing stand. They run in the sheet, which has the room for both panes (the page of the settings
//! window has one at a time). The home that the view looks at is a folder that the test made (`tests::Stand`).

use super::tests::{the_sheet, Stand};
use super::*;
use crate::settings_ui::window_tests::{click, drawn, said, same, Drawn};
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// Where the open thing is scrolled to, from its top.
fn detail_offset(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> f32 {
    cx.update_window(handle, |_, _, cx| f32::from(view.read(cx).customize.detail_scroll.offset().y)).expect("the window is open")
}

/// Every agent that has a folder of skills on this Mac, so that the open thing has a line for each and is longer than its pane is high.
fn many_agents_here(stand: &Stand) {
    for folder in [".codex/skills", ".cursor/skills", ".config/opencode/skills", ".pi/agent/skills", ".omp/agent/skills", ".factory/skills", ".grok/skills", ".hermes/skills"] {
        std::fs::create_dir_all(stand.home().join(folder)).expect("a folder of skills");
    }
    stand.skill(".claude", "mine", "Claude's own");
    stand.file(".gemini/settings.json", "{}\n");
    stand.file("library/skills/review/SKILL.md", "---\nname: review\ndescription: Reads a change\n---\nThe body.\n");
}

/// Whether a control stands inside the box of another, up to a point.
fn inside(inner: crate::settings_ui::window_tests::Spot, outer: crate::settings_ui::window_tests::Spot) -> bool {
    inner.y >= outer.y - 1.0 && inner.bottom() <= outer.bottom() + 1.0 && inner.x >= outer.x - 1.0 && inner.right() <= outer.right() + 1.0
}

#[gpui_kit::test]
fn a_press_on_a_row_opens_it_beside_the_list_and_the_list_stays(cx: &mut TestAppContext) {
    let stand = Stand::new("panes-open");
    stand.skill(".claude", "review", "Reads a change");
    stand.skill(".claude", "pdf", "Fills in PDF forms");
    let (_guard, handle, _view) = the_sheet(cx);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-guide") && !boxes.has("customize-detail"), "with nothing open the place beside the list holds the guide");
    click(cx, handle, "customize-row-skills-review");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-detail") && !boxes.has("customize-guide"), "a press opens the thing in the place of the guide");
    assert!(boxes.has("customize-row-skills-review") && boxes.has("customize-row-skills-pdf"), "and every row of the list is still there");
    assert!(boxes.at("customize-detail").x >= boxes.at("customize-row-skills-review").right() - 1.0, "the thing is beside the row, not under it");
    click(cx, handle, "customize-row-skills-pdf");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-detail") && boxes.has("customize-line-skills-pdf-claude"), "another row takes the place: one thing is open at a time");
    assert!(!boxes.has("customize-line-skills-review-claude"));
}

#[gpui_kit::test]
fn what_is_wrong_is_listed_in_the_guide_and_a_press_on_it_opens_the_thing(cx: &mut TestAppContext) {
    let stand = Stand::new("panes-fault");
    stand.skill(".claude", "review", "Reads a change");
    let ghost = stand.home().join(".claude/skills/ghost");
    std::fs::create_dir_all(&ghost).expect("a folder");
    std::os::unix::fs::symlink(stand.home().join("gone/SKILL.md"), ghost.join("SKILL.md")).expect("a link to nothing");
    let (_guard, handle, view) = the_sheet(cx);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-fault-skills-ghost"), "a file that cannot be read is told at a glance: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("customize-fault-skills-review"), "and a thing that is fine is not");
    click(cx, handle, "customize-fault-skills-ghost");
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("customize open: skills ghost"));
    assert!(boxes.has("customize-detail") && boxes.has("customize-line-skills-ghost-claude"));
}

#[gpui_kit::test]
fn a_change_that_was_asked_for_goes_when_the_person_goes_on_to_another_thing(cx: &mut TestAppContext) {
    let stand = Stand::new("panes-change");
    stand.skill(".claude", "mine", "Claude's own");
    stand.skill(".codex", "mine-too", "Codex's own");
    stand.file("library/skills/review/SKILL.md", "---\nname: review\ndescription: Reads a change\n---\nThe body.\n");
    stand.file("library/skills/triage/SKILL.md", "---\nname: triage\ndescription: Sorts new issues\n---\nThe body.\n");
    let (_guard, handle, _view) = the_sheet(cx);
    click(cx, handle, "customize-row-skills-review");
    drawn(cx, handle);
    click(cx, handle, "customize-line-skills-review-claude-do");
    cx.background_executor.run_until_parked();
    let boxes = drawn(cx, handle);
    assert!(boxes.has("library-apply") && boxes.has("library-cancel"), "the dry run of the Give is looked at before it is made: {:?}", boxes.0.keys().collect::<Vec<_>>());
    click(cx, handle, "customize-row-skills-triage");
    cx.background_executor.run_until_parked();
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("library-apply"), "a change that was about one thing is not offered over another");
    // The same when the person leaves the list for another kind.
    click(cx, handle, "customize-line-skills-triage-claude-do");
    cx.background_executor.run_until_parked();
    assert!(drawn(cx, handle).has("library-apply"));
    click(cx, handle, "customize-pill-servers");
    cx.background_executor.run_until_parked();
    assert!(!drawn(cx, handle).has("library-apply"));
}

#[gpui_kit::test]
fn a_list_that_is_narrowed_to_something_else_starts_at_its_top(cx: &mut TestAppContext) {
    let stand = Stand::new("panes-top");
    for ix in 0..60 {
        stand.skill(".claude", &format!("skill-{ix:02}"), "A skill of Claude's");
    }
    stand.skill(".codex", "codex-only", "A skill of Codex's");
    let (_guard, handle, view) = the_sheet(cx);
    let offset = |cx: &mut TestAppContext| cx.update_window(handle, |_, _, cx| view.read(cx).customize.list_scroll.offset().y).expect("the window is open");
    cx.update_window(handle, |_, _, cx| view.read(cx).customize.list_scroll.set_offset(point(px(0.0), px(-300.0)))).expect("the window is open");
    drawn(cx, handle);
    assert!(f32::from(offset(cx)) < -100.0, "the list was scrolled down: {:?}", offset(cx));
    click(cx, handle, "customize-agent-codex");
    drawn(cx, handle);
    assert_eq!(f32::from(offset(cx)), 0.0, "the list of another agent is looked at from its first row");
}

#[gpui_kit::test]
fn the_buttons_of_the_open_thing_stand_in_the_pane_when_it_has_more_lines_than_the_pane_is_high(cx: &mut TestAppContext) {
    let stand = Stand::new("panes-foot");
    many_agents_here(&stand);
    let (_guard, handle, _view) = the_sheet(cx);
    click(cx, handle, "customize-row-skills-review");
    let boxes = drawn(cx, handle);
    let pane = boxes.at("customize-detail-scroll");
    let last = boxes.at("customize-detail");
    assert!(last.h > pane.h, "the thing is longer than its pane: {last:?} in {pane:?}");
    // With the pane at its top the buttons are still in it: they do not wait at the end of the lines.
    assert!(boxes.has("customize-open-file") && boxes.has("library-remove-skill-review"), "the library's thing has Open file and Remove: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(inside(boxes.at("customize-open-file"), pane) && inside(boxes.at("library-remove-skill-review"), pane), "the buttons of the thing are in the pane at once");
}

#[gpui_kit::test]
fn a_change_that_is_asked_for_in_a_line_far_down_is_shown_from_the_top_of_the_open_thing(cx: &mut TestAppContext) {
    let stand = Stand::new("panes-from-top");
    many_agents_here(&stand);
    let (_guard, handle, view) = the_sheet(cx);
    click(cx, handle, "customize-row-skills-review");
    let boxes = drawn(cx, handle);
    let pane = boxes.at("customize-detail-scroll");
    let line = boxes.at("customize-line-skills-review-cursor");
    let way = line.y - (pane.y + 60.0);
    assert!(way > 50.0, "the line of Cursor stands under the first screen of the thing: {line:?} in {pane:?}");
    cx.update_window(handle, |_, _, cx| view.read(cx).customize.detail_scroll.set_offset(point(px(0.0), px(-way)))).expect("the window is open");
    drawn(cx, handle);
    assert!(detail_offset(cx, handle, &view) < -40.0, "the thing was scrolled to the line");
    click(cx, handle, "customize-line-skills-review-cursor-do");
    cx.background_executor.run_until_parked();
    let boxes: Drawn = drawn(cx, handle);
    assert_eq!(detail_offset(cx, handle, &view), 0.0, "the thing is shown from its top, where the card of the change stands");
    assert!(boxes.has("library-apply") && inside(boxes.at("library-apply"), boxes.at("customize-detail-scroll")), "and the card is in sight: {:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_form_that_adds_stands_in_the_list_and_the_strip_stays_where_it_was(cx: &mut TestAppContext) {
    let stand = Stand::new("panes-form");
    stand.skill(".claude", "review", "Reads a change");
    let (_guard, handle, _view) = the_sheet(cx);
    let before = drawn(cx, handle);
    assert!(!before.has("customize-form-close"));
    click(cx, handle, "customize-door");
    let after = drawn(cx, handle);
    assert!(after.has("customize-form-close"), "the form is drawn: {:?}", after.0.keys().collect::<Vec<_>>());
    assert!(inside(after.at("customize-form-close"), after.at("customize-list-scroll")), "it stands in the list, which scrolls by itself, and not over the page");
    // The bounds are rounded to a point, so where a thing was is the same to the eye (`same`); the fault that this holds was a form over the strip, which moved the tabs by a hundred points.
    for name in ["customize-pill-skills", "customize-list-scroll"] {
        assert!(same(after.at(name).y, before.at(name).y), "{name} stays where it was: {:?} then {:?}", before.at(name), after.at(name));
    }
    assert!(after.has("customize-row-skills-review"), "and the list is under the form");
    click(cx, handle, "customize-form-close");
    assert!(!drawn(cx, handle).has("customize-form-close"));
}
