//! The door of the sheet `Clean up branches` in the one line under the Branch view: it lies beside the robot's menu over the end of the
//! words when the line is pointed at, and takes no room from them; a press on it opens the sheet for the folder that the panel shows.

#[cfg(unix)]
use super::*;

#[cfg(unix)]
#[gpui_kit::test]
fn the_line_under_the_branch_view_has_a_door_to_the_sheet_beside_the_robots_and_a_press_opens_the_sheet(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("line-cleanup"), project("line-cleanup", false));
    gh.view(&view_of(13, "feature", "MERGEABLE", &[run_of("build", "COMPLETED", "SUCCESS"), run_of("test", "IN_PROGRESS", "")]));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);
    until(cx, &scene, "what the branch changed never came", |ws| ws.branch_line_of().is_some());

    let names = show(cx, &scene, "", "branch-line");
    let line = names["branch-line"];
    let door = names.get("branch-cleanup").copied().or_else(|| show(cx, &scene, "branch-", "branch-cleanup").get("branch-cleanup").copied()).expect("the door is in the line");
    let ask = names.get("changes-ask").copied().or_else(|| show(cx, &scene, "changes-", "changes-ask").get("changes-ask").copied()).expect("the robot's menu is still in the line");
    assert!(door[0] + door[2] <= ask[0] + 0.5, "the door is left of the robot's menu, which keeps the end of the line: {door:?} {ask:?}");
    assert!(door[0] > line[0] + line[2] / 2.0 && door[1] >= line[1] - 0.5 && door[1] + door[3] <= line[1] + line[3] + 0.5, "at the right end of the line, in its height: {door:?} in {line:?}");
    assert!((line[3] - 32.0).abs() < 0.05, "the line is still one row of 32 points: {line:?}");
    assert!(cx.update(|cx| scene.workspace.read(cx).task.is_none()), "nothing is open before the press");

    click(cx, scene.handle, "branch-", "branch-cleanup");
    cx.run_until_parked();
    let opened = cx.update(|cx| scene.workspace.read(cx).task_report(cx));
    assert!(opened.starts_with("task cleanup: "), "the press opens the sheet: {opened}");
    let _ = fs::remove_dir_all(&repo);
}
