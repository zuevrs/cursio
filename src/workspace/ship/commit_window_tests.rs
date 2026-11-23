//! The page of a commit in the Branch view and the base that the view is compared with (`b2766`). The repositories are real and git answers; the stand-in `gh` says there is no pull
//! request unless a test makes it say one. What is looked at is what the window knows and which controls it draws: no size, colour or word of the window is pinned.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::gitops::Kind;
#[cfg(unix)]
use crate::workspace::card::commit_page::{self, Body};
#[cfg(unix)]
use crate::workspace::peek::Looked;

/// `project`, and one more commit on `feature` that adds two files: the graph has two commits of its own and the newest changed two files.
#[cfg(unix)]
fn two_commits(name: &str) -> PathBuf {
    let repo = project(name, false);
    fs::write(repo.join("b.txt"), "b\n").unwrap();
    fs::write(repo.join("c.txt"), "c\n").unwrap();
    git(&repo, &["add", "b.txt", "c.txt"]);
    git(&repo, &["commit", "-q", "-m", "Add two files"]);
    repo
}

/// The window with the Branch view open (in the panel where the window has room, else as a popover) and the first row of the graph drawn, and the folder it is of.
#[cfg(unix)]
fn opened(cx: &mut TestAppContext, repo: &Path, window: (f32, f32)) -> (Scene, PathBuf) {
    let scene = scene(cx, window, repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);
    show(cx, &scene, "branch-", "branch-row-0");
    let root = folder_of(cx, &scene);
    (scene, root)
}

/// Frames until git has said what the commit that is open changed.
#[cfg(unix)]
fn read_page(cx: &mut TestAppContext, scene: &Scene, root: &Path) {
    let root = root.to_path_buf();
    until(cx, scene, "git never said what the commit changed", move |ws| {
        ws.files.card.ship.folders.get(&root).and_then(|folder| folder.commit.as_ref()).is_some_and(|viewing| viewing.got.is_some())
    });
}

/// The page that the window draws for the commit that is open, as its plan: all the files (the panel) or the first ones (the card of the popover).
#[cfg(unix)]
fn page_of(cx: &mut TestAppContext, scene: &Scene, root: &Path, most: Option<usize>) -> commit_page::Page {
    cx.update(|cx| {
        let ws = scene.workspace.read(cx);
        let plan = ws.branch_plan_of(root, cx).expect("the plan of the view");
        ws.commit_page_of(root, &plan, most).expect("a commit is open")
    })
}

#[cfg(unix)]
fn peeking(cx: &mut TestAppContext, scene: &Scene) -> Option<(Option<String>, Option<u32>, String)> {
    cx.update(|cx| scene.workspace.read(cx).files.card.peek.as_ref().map(|peek| (peek.commit.clone(), peek.turn, peek.path.clone())))
}

#[cfg(unix)]
fn escape(cx: &mut TestAppContext, scene: &Scene) {
    let key = gpui_kit::KeyDownEvent { keystroke: gpui_kit::Keystroke::parse("escape").expect("a key"), is_held: false, prefer_character_input: false };
    scene.handle.update(cx, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.ship_key(&key, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_on_a_commit_of_the_graph_opens_its_page_in_place_of_the_view_and_the_way_back_shows_the_view_again(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("page"), project("page", false));
    let (scene, root) = opened(cx, &repo, (1280.0, 800.0));
    assert!(!cx.update(|cx| scene.workspace.read(cx).branch_commit_shown(&root)), "no page is open to begin with");

    press(cx, &scene, "branch-row-0");
    read_page(cx, &scene, &root);

    let names = show(cx, &scene, "commit-", "commit-file-0");
    for part in ["commit-page", "commit-head", "commit-meta", "commit-back", "commit-foot"] {
        assert!(names.contains_key(part), "{part} is drawn; what is: {:?}", names.keys().collect::<Vec<_>>());
    }
    assert!(!drawn(cx, scene.handle, "branch-").contains(&"branch-view".to_string()), "the page stands in place of the view");
    // What the page lists is what git said: the one file that the commit changed, and what that came to.
    let page = page_of(cx, &scene, &root, None);
    assert_eq!(page.subject, "Change the line", "the head is the commit that was pressed");
    let Body::Files { rows, left } = &page.body else { panic!("git has said, so the files are listed: {:?}", page.body) };
    assert_eq!((rows.iter().map(|file| (file.path.as_str(), file.kind)).collect::<Vec<_>>(), *left), (vec![("a.txt", Kind::Modified)], 0));
    assert_eq!(page.foot.map(|foot| (foot.files, foot.lines)), Some((1, Some((1, 1)))), "one file, a line put in and a line taken out");
    // The list under the page is laid out by the height that its plan says, so the page must be that tall.
    let told = commit_page::height(&page);
    let at = names["commit-page"];
    assert!((at[3] - told).abs() < 1.0, "the page is as tall as its plan says ({told}): {at:?}");

    click(cx, scene.handle, "commit-", "commit-back");
    show(cx, &scene, "branch-", "branch-view");
    assert!(!cx.update(|cx| scene.workspace.read(cx).branch_commit_shown(&root)), "the way back puts the page away");
    assert!(drawn(cx, scene.handle, "commit-").is_empty(), "and the view is where it was: {:?}", drawn(cx, scene.handle, "commit-"));
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_on_a_file_of_the_page_looks_at_what_that_commit_did_to_it_and_the_arrows_walk_the_files_of_that_commit(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("peek"), two_commits("peek"));
    let newest = git(&repo, &["rev-parse", "HEAD"]);
    let (scene, root) = opened(cx, &repo, (1280.0, 800.0));
    press(cx, &scene, "branch-row-0");
    read_page(cx, &scene, &root);
    let files = show(cx, &scene, "commit-", "commit-file-1");
    assert!(files.contains_key("commit-file-0"), "the two files of the commit are rows: {:?}", files.keys().collect::<Vec<_>>());

    click(cx, scene.handle, "commit-", "commit-file-0");
    until(cx, &scene, "what the commit did to the file was never read", |ws| ws.files.card.peek.as_ref().is_some_and(|peek| matches!(peek.state, Looked::Shown(_))));

    assert_eq!(peeking(cx, &scene), Some((Some(newest.clone()), None, "b.txt".to_string())), "the first file of the commit, which is of no turn");
    let said = cx.update(|cx| {
        let mut said = String::new();
        scene.workspace.read(cx).peek_describe(&mut said, cx);
        said
    });
    assert!(said.contains(&format!(", commit {}, read only\n", &newest[..7])), "the dump of the window says it is a commit and read only: {said}");
    let lines = cx.update(|cx| match &scene.workspace.read(cx).files.card.peek.as_ref().expect("a file is open").state {
        Looked::Shown(shown) => shown.hunks.iter().flat_map(|hunk| hunk.lines.iter().map(|line| line.text.clone())).collect::<Vec<_>>(),
        _ => Vec::new(),
    });
    assert!(lines.iter().any(|line| line.trim() == "b"), "the line that the commit put in the file: {lines:?}");
    let peeked = drawn(cx, scene.handle, "peek-");
    assert!(
        !peeked.iter().any(|name| name.contains("stage") || name.contains("discard") || name.starts_with("peek-send")),
        "a commit that is over takes no change of the index and hands no piece to the agent: {peeked:?}"
    );
    assert!(peeked.contains(&"peek-prev-file".to_string()) && peeked.contains(&"peek-next-file".to_string()), "the two arrows of a diff: {peeked:?}");

    // Nothing is before the first file of the commit; the next is its second; nothing is after the last.
    click(cx, scene.handle, "peek-", "peek-prev-file");
    assert_eq!(peeking(cx, &scene).map(|(_, _, path)| path), Some("b.txt".to_string()), "Previous at the first file does nothing");
    click(cx, scene.handle, "peek-", "peek-next-file");
    assert_eq!(peeking(cx, &scene), Some((Some(newest.clone()), None, "c.txt".to_string())), "Next goes to the next file of THAT commit");
    click(cx, scene.handle, "peek-", "peek-next-file");
    assert_eq!(peeking(cx, &scene).map(|(_, _, path)| path), Some("c.txt".to_string()), "Next at the last file does nothing");
    click(cx, scene.handle, "peek-", "peek-prev-file");
    assert_eq!(peeking(cx, &scene).map(|(_, _, path)| path), Some("b.txt".to_string()));
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn in_the_popover_the_page_lists_the_first_files_as_lines_and_goes_with_the_popover(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("pagecard"), two_commits("pagecard"));
    let (scene, root) = opened(cx, &repo, (480.0, 700.0));
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.popover.is_some()), "the Branch view is a popover where the panel has no room");

    press(cx, &scene, "branch-row-0");
    read_page(cx, &scene, &root);
    let names = show(cx, &scene, "commit-", "commit-file-1");
    assert!(names.contains_key("commit-page") && names.contains_key("commit-back"), "the same page: {:?}", names.keys().collect::<Vec<_>>());
    let page = page_of(cx, &scene, &root, Some(commit_page::MOST_IN_CARD));
    let card = show(cx, &scene, "branch-", "branch-card")["branch-card"];
    let told = commit_page::card_height(&page);
    assert!((card[3] - told).abs() < 1.0, "the card is as tall as the page says ({told}): {card:?}");

    // There is no panel to look from: a row of the card is a line.
    click(cx, scene.handle, "commit-", "commit-file-0");
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.peek.is_none()), "a press on a row of the card opens nothing");

    click(cx, scene.handle, "commit-", "commit-back");
    show(cx, &scene, "branch-", "branch-view");

    // The page goes with the popover: Escape puts both away, and the card opens as the view the next time.
    press(cx, &scene, "branch-row-0");
    read_page(cx, &scene, &root);
    escape(cx, &scene);
    assert!(!cx.update(|cx| scene.workspace.read(cx).files.card.ship.popover.is_some()), "Escape puts the popover away");
    assert!(!cx.update(|cx| scene.workspace.read(cx).branch_commit_shown(&root)), "and the page with it");
    press_chip(cx, &scene);
    show(cx, &scene, "branch-", "branch-view");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_branch_with_no_pull_request_can_be_compared_with_another_base_and_the_view_is_read_again_against_it(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("base"), project("base", false));
    // `develop` is a branch of the project besides `main`, with a commit of its own.
    git(&repo, &["switch", "-q", "-c", "develop", "main"]);
    fs::write(repo.join("d.txt"), "d\n").unwrap();
    git(&repo, &["add", "d.txt"]);
    git(&repo, &["commit", "-q", "-m", "On develop"]);
    git(&repo, &["switch", "-q", "feature"]);
    let (scene, root) = opened(cx, &repo, (1280.0, 800.0));
    let base_of = |cx: &mut TestAppContext| cx.update(|cx| scene.workspace.read(cx).branch_plan_of(&root, cx)).expect("the plan of the view").base;
    let graph_base = |ws: &Workspace, base: &str| {
        ws.files.card.ship.folders.get(&root).and_then(|folder| folder.graph.as_ref()).and_then(|graph| graph.as_ref().ok()).is_some_and(|graph| graph.base == base)
    };
    assert_eq!(base_of(cx), "main");
    assert!(show(cx, &scene, "branch-", "branch-base").contains_key("branch-base"), "where the branch has no pull request the base is a door");

    click(cx, scene.handle, "branch-", "branch-base");
    show(cx, &scene, "branch-base-", "branch-base-0");
    assert_eq!(drawn(cx, scene.handle, "branch-base-"), ["branch-base-0", "branch-base-1"], "develop, and main: the base that the view is read against now is a line that is not to be chosen");

    // Develop is chosen: the graph is asked for again and is read against it.
    click(cx, scene.handle, "branch-base-", "branch-base-0");
    until(cx, &scene, "the view was never read against develop", |ws| graph_base(ws, "develop"));
    assert_eq!(base_of(cx), "develop");
    assert_eq!(cx.update(|cx| scene.workspace.read(cx).branch_base_picked(&root)), Some("develop".to_string()), "the files of the Branch scope are read against it too");
    frame(cx, &scene);
    assert!(drawn(cx, scene.handle, "branch-base-").is_empty(), "the choice puts the menu away");

    // The way back to the usual base is the first line of the menu now.
    click(cx, scene.handle, "branch-", "branch-base");
    show(cx, &scene, "branch-base-", "branch-base-0");
    assert_eq!(drawn(cx, scene.handle, "branch-base-").len(), 3, "the way back, develop which is not to be chosen, and main");
    click(cx, scene.handle, "branch-base-", "branch-base-0");
    until(cx, &scene, "the view was never read against the usual base again", |ws| graph_base(ws, "main"));
    assert_eq!(cx.update(|cx| scene.workspace.read(cx).branch_base_picked(&root)), None);
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_branch_that_has_a_pull_request_goes_into_the_base_of_that_pull_request_and_has_no_menu_of_bases(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("basepr"), project("basepr", false));
    gh.view(&view_of(13, "feature", "MERGEABLE", &passed()));
    let (scene, root) = opened(cx, &repo, (1280.0, 800.0));
    until(cx, &scene, "the pull request was never read", |ws| matches!(ws.files.card.ship.folders.get(&root).and_then(|folder| folder.pr.as_ref()), Some(Ok(Some(_)))));
    let names = show(cx, &scene, "branch-", "branch-verdict");
    assert!(!names.contains_key("branch-base"), "GitHub says what a pull request goes into: {:?}", names.keys().collect::<Vec<_>>());
    assert_eq!(cx.update(|cx| scene.workspace.read(cx).branch_base_picked(&root)), None);
    let _ = fs::remove_dir_all(&repo);
}
