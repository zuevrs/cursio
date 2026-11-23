//! `Mark ready` and `Back to draft` in windows of GPUI's test platform, against the stand-in `gh` of the parent (which keeps every call): the
//! press asks GitHub through `cursio git pr ready` and nothing else, the view says what GitHub answered, a refusal is told in words and the
//! pull request stays as it was, a second press while the first is out is not a second ask, and the popover stays where it is to show the result.

#[cfg(unix)]
use super::*;

/// What `gh pr view` prints for the pull request of `feature`, with the draft flag as given.
#[cfg(unix)]
fn view_draft(number: u64, draft: bool) -> String {
    view_of(number, "feature", "MERGEABLE", &passed()).replace("\"isDraft\":false", &format!("\"isDraft\":{draft}"))
}

#[cfg(unix)]
fn drawn_names(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    drawn(cx, scene.handle, "branch-")
}

#[cfg(unix)]
fn is_draft(cx: &mut TestAppContext, scene: &Scene) -> Option<bool> {
    cx.update(|cx| {
        scene.workspace.read(cx).files.card.ship.folders.values().find_map(|folder| match &folder.pr {
            Some(Ok(Some(pr))) => Some(pr.draft),
            _ => None,
        })
    })
}

#[cfg(unix)]
#[gpui_kit::test]
fn mark_ready_takes_the_draft_out_of_draft_and_back_to_draft_puts_it_back_and_each_press_asks_github_once(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("draft-turns"), project("draft-turns", false));
    gh.view(&view_draft(21, true));
    gh.after(&view_draft(21, false));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);
    show(cx, &scene, "branch-", "branch-ready");
    let names = drawn_names(cx, &scene);
    assert!(names.contains(&"branch-draft-row".to_string()) && !names.contains(&"branch-draft".to_string()), "a draft offers Mark ready only: {names:?}");
    assert_eq!(is_draft(cx, &scene), Some(true));
    assert!(gh.readies().is_empty(), "nothing is told to GitHub before a press: {:?}", gh.calls());

    press(cx, &scene, "branch-ready");

    until(cx, &scene, "the pull request never came out of draft", |ws| ws.files.card.ship.folders.values().any(|folder| matches!(&folder.pr, Some(Ok(Some(pr))) if !pr.draft)));
    assert_eq!(gh.readies(), ["pr ready 21"], "one ask, with the number and no other word: {:?}", gh.calls());
    show(cx, &scene, "branch-", "branch-draft");
    let names = drawn_names(cx, &scene);
    assert!(!names.contains(&"branch-ready".to_string()), "it is ready for review now, so it offers the way back: {names:?}");
    let root = folder_of(cx, &scene);
    let plan = cx.update(|cx| scene.workspace.read(cx).branch_plan_of(&root, cx)).expect("a plan");
    assert_eq!(plan.draft.as_ref().map(|row| (row.words, row.button, row.busy)), Some(("Ready for review", card::branch_view::Button::BackToDraft, false)));
    assert_eq!(plan.head.state, "Open", "the head says the same as the line");

    // And the other way.
    gh.after(&view_draft(21, true));
    press(cx, &scene, "branch-draft");
    until(cx, &scene, "the pull request never went back to draft", |ws| ws.files.card.ship.folders.values().any(|folder| matches!(&folder.pr, Some(Ok(Some(pr))) if pr.draft)));
    assert_eq!(gh.readies(), ["pr ready 21", "pr ready 21 --undo"], "{:?}", gh.calls());
    show(cx, &scene, "branch-", "branch-ready");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_refusal_of_github_is_told_in_words_and_the_view_keeps_what_it_knew_and_a_press_while_one_is_out_asks_nothing_more(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("draft-refused"), project("draft-refused", false));
    gh.view(&view_draft(21, true));
    gh.after(&view_draft(21, false));
    gh.refuse_ready("GraphQL: Pull request is not a draft");
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);
    show(cx, &scene, "branch-", "branch-ready");

    press(cx, &scene, "branch-ready");
    for _ in 0..4 {
        frame(cx, &scene);
    }

    assert_eq!(gh.readies(), ["pr ready 21"], "{:?}", gh.calls());
    assert_eq!(is_draft(cx, &scene), Some(true), "GitHub did not change it, and the view says so");
    let told = cx.update(|cx| {
        let ws = scene.workspace.read(cx);
        let note = ws.panes.get(&PANE).and_then(|pane| pane.note.as_ref());
        note.map(|note| (note.text.clone(), note.bad))
    });
    let (text, bad) = told.expect("the refusal is told in the corner of the pane");
    assert!(bad && text.starts_with("gh said: ") && text.contains("not a draft"), "{text}");
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.folders.values().all(|folder| !folder.changing())), "the button is free to be pressed again");

    // While an ask is out the button says so and a second press is not a second ask.
    let root = folder_of(cx, &scene);
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, cx| {
            ws.branch_draft(&root, false, cx);
            ws.branch_draft(&root, false, cx);
        })
    });
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.folders.values().any(|folder| folder.changing())), "the first press is out");
    let plan = cx.update(|cx| scene.workspace.read(cx).branch_plan_of(&root, cx)).expect("a plan");
    assert_eq!(plan.draft.as_ref().map(|row| row.busy), Some(true), "the line says it is under way");
    cx.run_until_parked();
    assert_eq!(gh.readies().len(), 2, "the two presses made ONE more ask: {:?}", gh.calls());
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_popover_keeps_standing_when_a_draft_button_is_pressed_in_it_and_shows_the_new_state(cx: &mut TestAppContext) {
    // 480 points have no room for the panel, so the Branch view is the popover over the chip.
    let (gh, repo) = (StandIn::new("draft-popover"), project("draft-popover", false));
    gh.view(&view_draft(21, true));
    gh.after(&view_draft(21, false));
    let scene = scene(cx, (480.0, 700.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);
    show(cx, &scene, "branch-", "branch-ready");
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.popover.is_some()), "the Branch view is the popover");

    press(cx, &scene, "branch-ready");

    until(cx, &scene, "the pull request never came out of draft", |ws| ws.files.card.ship.folders.values().any(|folder| matches!(&folder.pr, Some(Ok(Some(pr))) if !pr.draft)));
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.popover.is_some()), "the popover is still there: the press changed the pull request, it opened nothing");
    show(cx, &scene, "branch-", "branch-draft");
    assert_eq!(gh.readies(), ["pr ready 21"]);
    let _ = fs::remove_dir_all(&repo);
}
