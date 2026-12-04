//! The title and the description of the pull request of the branch changed in the window, in windows of GPUI's test platform against the stand-in `gh` of the parent (which keeps every call and
//! what came to it on standard input): the pencil of the Branch view opens the sheet with what GitHub has, `Save` is for what differs from it and asks GitHub through `cursio git pr edit` and
//! nothing else, the sheet goes away when GitHub took the words, and stays with the person's words in it when GitHub refused them. A pull request that is not open has no pencil.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::workspace::ship::SheetState;

/// What `gh pr view` prints for the pull request of `feature`, with the title, the description and the state that it has now.
#[cfg(unix)]
fn view_worded(number: u64, title: &str, body: &str, state: &str) -> String {
    let mut value: serde_json::Value = serde_json::from_str(&view_of(number, "feature", "MERGEABLE", &passed())).unwrap();
    value["title"] = json!(title);
    value["body"] = json!(body);
    value["state"] = json!(state);
    value.to_string()
}

/// What the sheet is in a word, and what stands in its two fields: none while no sheet is open.
#[cfg(unix)]
fn sheet_of(cx: &mut TestAppContext, scene: &Scene) -> Option<(&'static str, String, String)> {
    cx.update(|cx| {
        let sheet = scene.workspace.read(cx).files.card.ship.sheet.as_ref()?;
        let state = match &sheet.state {
            SheetState::Loading => "loading",
            SheetState::Ready => "ready",
            SheetState::Making => "making",
            SheetState::Failed(_) => "failed",
            SheetState::Unusable(_) => "unusable",
            SheetState::Made(_) => "made",
        };
        Some((state, sheet.title.read(cx).text().to_string(), sheet.body.read(cx).value().to_string()))
    })
}

/// The words of the person, put in the two fields.
#[cfg(unix)]
fn write_in_sheet(cx: &mut TestAppContext, scene: &Scene, title: &str, body: &str) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| {
            let sheet = ws.files.card.ship.sheet.as_ref().expect("the sheet is open");
            let (field, area) = (sheet.title.clone(), sheet.body.clone());
            field.update(cx, |field, cx| field.preset(title, window, cx));
            area.update(cx, |area, cx| area.set_value(body.to_string(), window, cx));
        })
    })
    .expect("the window is open");
}

/// The window with the Branch view of a pull request that is open, and the sheet opened by the pencil, with GitHub's words read into it.
#[cfg(unix)]
fn opened(cx: &mut TestAppContext, gh: &StandIn, repo: &Path) -> Scene {
    gh.view(&view_worded(21, "Rename parse to read", "Old words.\r\n\r\nSecond paragraph.", "OPEN"));
    gh.after(&view_worded(21, "Name it read", "New words.", "OPEN"));
    let scene = scene(cx, (1280.0, 800.0), repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);
    show(cx, &scene, "branch-", "branch-edit");
    assert!(sheet_of(cx, &scene).is_none(), "nothing is open before a press");
    press(cx, &scene, "branch-edit");
    until(cx, &scene, "the sheet never read the pull request", |ws| ws.files.card.ship.sheet.as_ref().is_some_and(|sheet| matches!(sheet.state, SheetState::Ready)));
    scene
}

/// A press on `Save`, as the mouse makes it.
#[cfg(unix)]
fn save(cx: &mut TestAppContext, scene: &Scene) {
    show(cx, scene, "ship-sheet", "ship-sheet-save");
    click(cx, scene.handle, "ship-sheet", "ship-sheet-save");
    cx.run_until_parked();
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_pencil_opens_the_sheet_with_what_github_has_and_save_puts_the_new_words_there_and_puts_the_sheet_away(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("edit-saved"), project("edit-saved", false));
    let scene = opened(cx, &gh, &repo);
    assert_eq!(
        sheet_of(cx, &scene),
        Some(("ready", "Rename parse to read".to_string(), "Old words.\n\nSecond paragraph.".to_string())),
        "what GitHub has, with the line ends of the window"
    );
    assert!(gh.edits().is_empty(), "reading it changed nothing: {:?}", gh.calls());

    // Nothing differs from what GitHub has, so a press on Save asks nothing.
    save(cx, &scene);
    assert!(gh.edits().is_empty(), "nothing was changed, so nothing is told to GitHub: {:?}", gh.calls());
    assert_eq!(sheet_of(cx, &scene).map(|sheet| sheet.0), Some("ready"));

    write_in_sheet(cx, &scene, "Name it read", "New words.");
    save(cx, &scene);
    until(cx, &scene, "the sheet never went away", |ws| ws.files.card.ship.sheet.is_none());
    assert_eq!(gh.edits(), ["pr edit 21 --title=Name it read --body-file=-"], "one ask, with the number and the new title: {:?}", gh.calls());
    assert_eq!(gh.edit_input().as_deref(), Some("New words."), "the description went in whole, on standard input");
    let told = cx.update(|cx| scene.workspace.read(cx).panes.get(&PANE).and_then(|pane| pane.note.as_ref().map(|note| (note.text.clone(), note.bad))));
    assert_eq!(told, Some(("The pull request is changed".to_string(), false)), "the pane says that it is done");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_title_that_is_empty_is_refused_in_the_sheet_and_a_refusal_of_github_keeps_the_sheet_with_the_words_of_the_person_in_it(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("edit-refused"), project("edit-refused", false));
    let scene = opened(cx, &gh, &repo);

    write_in_sheet(cx, &scene, "   ", "New words.");
    save(cx, &scene);
    assert_eq!(sheet_of(cx, &scene).map(|sheet| sheet.0), Some("failed"), "a pull request needs a title");
    assert!(gh.edits().is_empty(), "and GitHub was not asked: {:?}", gh.calls());

    gh.refuse_edit("GraphQL: Something went wrong");
    write_in_sheet(cx, &scene, "Name it read", "New words.");
    save(cx, &scene);
    for _ in 0..4 {
        frame(cx, &scene);
    }
    assert_eq!(gh.edits().len(), 1, "{:?}", gh.calls());
    assert_eq!(sheet_of(cx, &scene), Some(("failed", "Name it read".to_string(), "New words.".to_string())), "the sheet stays, and what was written stays in it");

    // The next press asks again, and this time GitHub takes it.
    gh.allow_edit();
    save(cx, &scene);
    until(cx, &scene, "the sheet never went away", |ws| ws.files.card.ship.sheet.is_none());
    assert_eq!(gh.edits().len(), 2, "{:?}", gh.calls());
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_pull_request_that_cannot_be_read_says_so_in_the_sheet_and_the_sheet_can_be_closed(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("edit-unread"), project("edit-unread", false));
    gh.view(&view_worded(21, "Rename parse to read", "Old words.", "OPEN"));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);
    show(cx, &scene, "branch-", "branch-edit");
    // GitHub goes away after the window has seen the pull request.
    fs::remove_file(gh.dir.join("view")).unwrap();
    fs::write(gh.dir.join("view-err"), "HTTP 502: Bad gateway").unwrap();
    press(cx, &scene, "branch-edit");
    until(cx, &scene, "the sheet never gave up", |ws| ws.files.card.ship.sheet.as_ref().is_some_and(|sheet| matches!(sheet.state, SheetState::Unusable(_))));
    show(cx, &scene, "ship-sheet", "ship-sheet-cancel");
    assert!(!drawn(cx, scene.handle, "ship-sheet").contains(&"ship-sheet-save".to_string()), "there is nothing to save: {:?}", drawn(cx, scene.handle, "ship-sheet"));
    click(cx, scene.handle, "ship-sheet", "ship-sheet-cancel");
    cx.run_until_parked();
    assert!(sheet_of(cx, &scene).is_none(), "Close puts the sheet away");
    assert!(gh.edits().is_empty(), "{:?}", gh.calls());
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_pull_request_that_is_merged_has_no_pencil_and_the_sheet_is_not_opened_for_it(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("edit-merged"), project("edit-merged", false));
    gh.view(&view_worded(21, "Rename parse to read", "Old words.", "MERGED"));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);
    show(cx, &scene, "branch-", "branch-head");
    assert!(!drawn(cx, scene.handle, "branch-").contains(&"branch-edit".to_string()), "GitHub changes neither a merged nor a closed one: {:?}", drawn(cx, scene.handle, "branch-"));
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.ship_edit_pr(window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(sheet_of(cx, &scene).is_none(), "nothing opens for a pull request that is over");
    let _ = fs::remove_dir_all(&repo);
}
