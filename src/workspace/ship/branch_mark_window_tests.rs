//! The mark before `Into main` in a window (b109): the verdict row draws ONE mark, 14 points across, in the column of the lanes and in the
//! middle of the row's height, in the panel and in the popover alike (the block is one), and nothing else of the verdict row moved out of its
//! height (a row is 24 points, and the block is as tall as the plan says).

#[cfg(unix)]
use super::*;

/// What the mark of the verdict row must be, from the boxes that are drawn: one, 14 points across, in the verdict row at the base's lane
/// (`lanes` points in from the row's edge, where the lanes begin, and 5 more to the lane) and in the middle of the height of the row. The
/// lanes begin 12 points in where the block fills the panel, and 4 in where it stands in the popover's card (b123: the card's own 12 points
/// are the room at the sides, and the graph keeps 4 more of its own).
#[cfg(unix)]
fn the_mark_is_where_it_belongs(names: &BTreeMap<String, [f32; 4]>, lanes: f32) {
    let marks: Vec<&String> = names.keys().filter(|name| name.starts_with("branch-mark")).collect();
    assert_eq!(marks, ["branch-mark"], "one mark: {:?}", names.keys().collect::<Vec<_>>());
    let (mark, verdict) = (names["branch-mark"], names["branch-verdict"]);
    assert!((mark[2] - 14.0).abs() < 0.05 && (mark[3] - 14.0).abs() < 0.05, "14 points across: {mark:?}");
    assert!((mark[0] - (verdict[0] + lanes + 5.0 - 7.0)).abs() < 0.6, "centred on the base's lane: {mark:?} in {verdict:?}");
    assert!(((mark[1] + mark[3] / 2.0) - (verdict[1] + verdict[3] / 2.0)).abs() < 0.6, "in the middle of the row: {mark:?} in {verdict:?}");
    assert!((verdict[3] - 24.0).abs() < 0.05, "the verdict row is still 24 points: {verdict:?}");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_verdict_row_of_the_panel_has_one_mark_in_the_column_of_the_lanes(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("mark-panel"), project("mark-panel", false));
    gh.view(&view_of(13, "feature", "MERGEABLE", &[run_of("build", "COMPLETED", "SUCCESS"), run_of("test", "IN_PROGRESS", "")]));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);

    show(cx, &scene, "branch-", "branch-view");
    let names = show(cx, &scene, "branch-", "branch-mark");

    the_mark_is_where_it_belongs(&names, 12.0);
    let root = folder_of(cx, &scene);
    let plan = cx.update(|cx| scene.workspace.read(cx).branch_plan_of(&root, cx)).expect("a plan");
    assert_eq!(crate::workspace::card::branch_view::mark(&plan.verdict, &plan.base), crate::workspace::card::branch_view::Mark::Waiting, "the checks run: a ring");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_verdict_row_of_the_popover_has_the_same_mark_and_conflicts_have_a_disc_with_a_bang(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("mark-popover"), project("mark-popover", true));
    gh.view(&view_of(15, "feature", "CONFLICTING", &passed()));
    let scene = scene(cx, (480.0, 700.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);

    show(cx, &scene, "branch-", "branch-view");
    let names = show(cx, &scene, "branch-", "branch-mark");

    the_mark_is_where_it_belongs(&names, 4.0);
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.popover.is_some()), "this is the popover");
    let root = folder_of(cx, &scene);
    let plan = cx.update(|cx| scene.workspace.read(cx).branch_plan_of(&root, cx)).expect("a plan");
    assert_eq!(crate::workspace::card::branch_view::mark(&plan.verdict, &plan.base), crate::workspace::card::branch_view::Mark::Conflicts, "{:?}", plan.verdict);
    let _ = fs::remove_dir_all(&repo);
}
