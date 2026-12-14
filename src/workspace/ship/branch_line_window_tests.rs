//! The Branch scope of the Changes panel under the Branch view, in a window (b123, the second point): one hairline and ONE dim line, with the
//! robot's menu at its right end, and not the panel's list of the files again (no `3 files`, no fold, no `Changes · 3`, no `Stage all`, no
//! rows). The other two scopes keep their lists, and a Branch scope that is not told what the branch changed keeps today's list.

#[cfg(unix)]
use super::*;

/// What the panel draws of its list of files: the rows, the boxes that stage one, the fold of the head, and the buttons over a group.
#[cfg(unix)]
fn list_names(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    drawn(cx, scene.handle, "")
        .into_iter()
        .filter(|name| name.starts_with("change-") || name.starts_with("ship-stage-") || name == "changes-fold" || name == "ship-unstage-all")
        .collect()
}

#[cfg(unix)]
fn line_of_the_scope(cx: &mut TestAppContext, scene: &Scene) -> Option<String> {
    cx.update(|cx| scene.workspace.read(cx).branch_line_of())
}

#[cfg(unix)]
#[gpui_kit::test]
fn under_the_view_the_branch_scope_is_one_hairline_and_one_line_and_not_the_list_of_the_files_again(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("line-panel"), project("line-panel", false));
    gh.view(&view_of(13, "feature", "MERGEABLE", &[run_of("build", "COMPLETED", "SUCCESS"), run_of("test", "IN_PROGRESS", "")]));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);
    until(cx, &scene, "what the branch changed never came", |ws| ws.branch_line_of().is_some());

    let names = show(cx, &scene, "", "branch-line");
    // The line says what the branch changed since its base: the one file of `project` has one line put in and one taken out.
    assert_eq!(line_of_the_scope(cx, &scene).as_deref(), Some("1 file changed since main \u{b7} +1 \u{2212}1"));
    // It stands under the view, below one hairline, and is one row; the robot's menu, the one door of the list that is kept, is at its right end
    // and takes no room from the words (it comes over their end when the line is pointed at).
    let (view, rule, line, words) = (names["branch-view"], names["branch-rule"], names["branch-line"], names["branch-words"]);
    assert!(words[2] >= line[2] - 0.5, "the words have the whole row: {words:?} in {line:?}");
    assert!(rule[1] >= view[1] + view[3] - 0.5, "the hairline is under the view: {rule:?} under {view:?}");
    assert!((rule[3] - 1.0).abs() < 0.05, "a hairline is one point: {rule:?}");
    assert!(line[1] >= rule[1] + rule[3] - 0.5, "the line is under the hairline: {line:?} under {rule:?}");
    assert!((line[3] - 32.0).abs() < 0.05, "one row of 32 points: {line:?}");
    let ask = names.get("changes-ask").copied().or_else(|| show(cx, &scene, "changes-", "changes-ask").get("changes-ask").copied()).expect("the robot's menu is in the line");
    assert!(ask[0] > line[0] + line[2] / 2.0 && ask[0] + ask[2] <= line[0] + line[2] + 0.5, "at the right end of the line: {ask:?} in {line:?}");
    assert!(ask[1] >= line[1] - 0.5 && ask[1] + ask[3] <= line[1] + line[3] + 0.5, "and in its height: {ask:?} in {line:?}");

    // No list under it: no row, no box that stages one, no fold, no group head with its button; and a key finds no row to act on.
    assert_eq!(list_names(cx, &scene), Vec::<String>::new());
    assert!(cx.update(|cx| scene.workspace.read(cx).ship_visual_rows().is_empty()), "the keys have nothing listed to walk");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_other_two_scopes_keep_their_lists_and_the_branch_scope_that_is_not_told_what_changed_keeps_today_s(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("line-scopes"), project("line-scopes", false));
    gh.view(&view_of(13, "feature", "MERGEABLE", &[run_of("build", "COMPLETED", "SUCCESS"), run_of("test", "IN_PROGRESS", "")]));
    // One file that is not committed, so that the Uncommitted scope has a row.
    fs::write(repo.join("loose.txt"), "x\n").unwrap();
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);
    until(cx, &scene, "what the branch changed never came", |ws| ws.branch_line_of().is_some());
    show(cx, &scene, "", "branch-line");

    // Uncommitted: today's list, with its fold and its row, and neither the view nor its line.
    click(cx, scene.handle, "changes-scope", "changes-scope-uncommitted");
    cx.run_until_parked();
    let names = show(cx, &scene, "", "changes-fold");
    assert!(names.contains_key("change-0"), "the row of the file that is not committed: {:?}", names.keys().collect::<Vec<_>>());
    assert!(!names.contains_key("branch-line") && !names.contains_key("branch-view") && !names.contains_key("branch-rule"), "{:?}", names.keys().collect::<Vec<_>>());
    assert_eq!(line_of_the_scope(cx, &scene), None, "only the Branch scope has the line");

    // Staged: the list of the scope, with nothing staged in it: it says so, and has no fold to press (a list with nothing in it has none).
    click(cx, scene.handle, "changes-scope", "changes-scope-staged");
    cx.run_until_parked();
    let names = show(cx, &scene, "", "state-changes-empty");
    assert!(!names.contains_key("branch-line") && !names.contains_key("branch-view"), "{:?}", names.keys().collect::<Vec<_>>());

    // The Branch scope again: the line is back, and the list is not.
    click(cx, scene.handle, "changes-scope", "changes-scope-branch");
    cx.run_until_parked();
    until(cx, &scene, "the line did not come back", |ws| ws.branch_line_of().is_some());
    let names = show(cx, &scene, "", "branch-line");
    assert!(!names.contains_key("changes-fold") && !names.contains_key("change-0"), "{:?}", names.keys().collect::<Vec<_>>());

    // A server that did not say what the branch changed (an older one): no line, and the scope has the list it always had.
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, _| {
            ws.files.card.ship.read.as_mut().expect("the panel has read the folder").branch_changes = None;
        })
    });
    assert_eq!(line_of_the_scope(cx, &scene), None, "nothing is known of the files: no line");
    let _ = fs::remove_dir_all(&repo);
}
