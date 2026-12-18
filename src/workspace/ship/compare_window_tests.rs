//! The comparison of two commits in the Branch view, in windows of the same stand-ins as the page of one commit (`commit_window_tests.rs`): real repositories and real git, so what the
//! page lists is what git says separates the two trees. A commit pressed with the secondary key held is marked as what the change is from, and the next such press opens the page;
//! the page keeps the order, swaps it, refuses a commit that is not there, reads nothing from the folder, and a file of it is looked at as what separates the two commits and nothing
//! more. What is looked at is what the window knows and which controls it draws: no size, colour or word of the window is pinned.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::gitops::{Kind, Standing};
#[cfg(unix)]
use crate::workspace::card::commit_page::Body;
#[cfg(unix)]
use crate::workspace::card::compare_page;
#[cfg(unix)]
use crate::workspace::peek::Looked;

/// The modifier that a person holds to pick with others, as the window reads it: Command on a Mac, Control on a PC.
#[cfg(unix)]
fn secondary() -> gpui_kit::Modifiers {
    let pc = crate::keymap::windows::windows_keys();
    gpui_kit::Modifiers { control: pc, platform: !pc, ..Default::default() }
}

/// `project`, and one more commit on `feature` that adds two files: three commits on the branch's side, the oldest of which is where it left `main`.
#[cfg(unix)]
fn two_commits(name: &str) -> PathBuf {
    let repo = project(name, false);
    fs::write(repo.join("b.txt"), "b\n").unwrap();
    fs::write(repo.join("c.txt"), "c\n").unwrap();
    git(&repo, &["add", "b.txt", "c.txt"]);
    git(&repo, &["commit", "-q", "-m", "Add two files"]);
    repo
}

/// The window with the Branch view open and the first row of the graph drawn, and the folder it is of.
#[cfg(unix)]
fn opened(cx: &mut TestAppContext, repo: &Path, window: (f32, f32)) -> (Scene, PathBuf) {
    let scene = scene(cx, window, repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);
    show(cx, &scene, "branch-", "branch-row-0");
    let root = folder_of(cx, &scene);
    (scene, root)
}

/// The place of the row that has this commit in the graph.
#[cfg(unix)]
fn row_of(cx: &mut TestAppContext, scene: &Scene, root: &Path, oid: &str) -> usize {
    let plan = cx.update(|cx| scene.workspace.read(cx).branch_plan_of(root, cx)).expect("the plan of the view");
    plan.rows.iter().position(|line| line.oid == oid).unwrap_or_else(|| panic!("{oid} is a row of the graph: {:?}", plan.rows.iter().map(|line| &line.oid).collect::<Vec<_>>()))
}

/// A press on the row of this commit with the secondary key held, as a hand does it.
#[cfg(unix)]
fn pick(cx: &mut TestAppContext, scene: &Scene, root: &Path, oid: &str) {
    let ix = row_of(cx, scene, root, oid);
    crate::workspace::popover_kit::click_with(cx, scene.handle, "branch-", &format!("branch-row-{ix}"), secondary());
    cx.run_until_parked();
}

/// What the window knows of the comparison that is open in this folder: the two hashes, in order.
#[cfg(unix)]
fn comparing(cx: &mut TestAppContext, scene: &Scene, root: &Path) -> Option<(String, String)> {
    cx.update(|cx| scene.workspace.read(cx).files.card.ship.folders.get(root).and_then(|folder| folder.compare.as_ref()).map(|comparing| (comparing.from.clone(), comparing.to.clone())))
}

/// Frames until git has said how the two commits of the page differ.
#[cfg(unix)]
fn read_compare(cx: &mut TestAppContext, scene: &Scene, root: &Path) {
    let root = root.to_path_buf();
    until(cx, scene, "git never said how the two commits differ", move |ws| {
        ws.files.card.ship.folders.get(&root).and_then(|folder| folder.compare.as_ref()).is_some_and(|comparing| comparing.got.is_some())
    });
}

/// The page that the window draws for the comparison that is open, as its plan: all the files (the panel) or the first ones (the card of the popover).
#[cfg(unix)]
fn page_of(cx: &mut TestAppContext, scene: &Scene, root: &Path, most: Option<usize>) -> compare_page::Page {
    cx.update(|cx| {
        let ws = scene.workspace.read(cx);
        let plan = ws.branch_plan_of(root, cx).expect("the plan of the view");
        ws.compare_page_of(root, &plan, most).expect("a comparison is open")
    })
}

/// What the folder is, as git keeps it: HEAD and the branch it is on, the index, and what is changed in the files. A comparison leaves all four as they were.
#[cfg(unix)]
fn kept(repo: &Path) -> [String; 4] {
    [git(repo, &["rev-parse", "HEAD"]), git(repo, &["symbolic-ref", "HEAD"]), git(repo, &["ls-files", "-s"]), git(repo, &["status", "--porcelain"])]
}

/// The file that the review in the panel looks at: the two hashes it is of (none for a change that is not of a comparison) and its path.
#[cfg(unix)]
fn peeking(cx: &mut TestAppContext, scene: &Scene) -> Option<(Option<(String, String)>, String)> {
    cx.update(|cx| scene.workspace.read(cx).files.card.peek.as_ref().map(|peek| (peek.compare.clone(), peek.path.clone())))
}

/// The lines of the change that the review shows, each with its sign.
#[cfg(unix)]
fn lines_of(cx: &mut TestAppContext, scene: &Scene) -> Vec<(crate::diff::Side, String)> {
    cx.update(|cx| match &scene.workspace.read(cx).files.card.peek.as_ref().expect("a file is open").state {
        Looked::Shown(shown) => shown.hunks.iter().flat_map(|hunk| hunk.lines.iter().map(|line| (line.side, line.text.clone()))).collect(),
        _ => Vec::new(),
    })
}

/// The review is put away, as Escape in it does.
#[cfg(unix)]
fn put_away(cx: &mut TestAppContext, scene: &Scene) {
    scene.handle.update(cx, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.close_peek(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

#[cfg(unix)]
#[gpui_kit::test]
fn two_commits_picked_with_the_secondary_key_open_a_page_that_goes_from_the_first_to_the_second_and_reads_nothing_from_the_folder(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("cmp-pick"), project("cmp-pick", true));
    let (feature, trunk, start) = (git(&repo, &["rev-parse", "feature"]), git(&repo, &["rev-parse", "main"]), git(&repo, &["rev-parse", "main~1"]));
    // The file has a change in the folder that no commit has: a comparison that read the folder would show it, and one that touched the folder would lose it.
    fs::write(repo.join("a.txt"), "dirty\n").unwrap();
    let before = kept(&repo);
    let (scene, root) = opened(cx, &repo, (1280.0, 800.0));

    // The first press marks the commit and opens nothing; the row says it is the one the change is from.
    pick(cx, &scene, &root, &trunk);
    assert_eq!(cx.update(|cx| scene.workspace.read(cx).branch_compare_marked(&root).map(str::to_string)), Some(trunk.clone()));
    assert!(comparing(cx, &scene, &root).is_none() && !cx.update(|cx| scene.workspace.read(cx).branch_commit_shown(&root)), "one commit is marked, and no page is open");
    show(cx, &scene, "branch-", "branch-compare-from");

    // The second opens the page, from the commit that was marked to this one: the order is the order of the presses, not the one of the dates.
    pick(cx, &scene, &root, &feature);
    assert_eq!(comparing(cx, &scene, &root), Some((trunk.clone(), feature.clone())));
    read_compare(cx, &scene, &root);
    let names = show(cx, &scene, "compare-", "compare-foot");
    show(cx, &scene, "commit-", "commit-file-0");
    for part in ["compare-page", "compare-head", "compare-from", "compare-to", "compare-standing", "compare-foot", "compare-back", "compare-swap"] {
        assert!(names.contains_key(part), "{part} is drawn; what is: {:?}", names.keys().collect::<Vec<_>>());
    }
    assert!(!drawn(cx, scene.handle, "branch-").contains(&"branch-view".to_string()), "the page stands in place of the view");
    assert!(drawn(cx, scene.handle, "commit-").iter().all(|name| name != "commit-page"), "and it is not the page of one commit");
    let page = page_of(cx, &scene, &root, None);
    assert_eq!((page.from.oid.as_str(), page.to.oid.as_str()), (trunk.as_str(), feature.as_str()));
    assert_eq!(page.standing, Some(Standing::Parted { base: Some(start.clone()) }), "each has a commit that the other has not");
    let Body::Files { rows, left } = &page.body else { panic!("git has said, so the files are listed: {:?}", page.body) };
    assert_eq!((rows.iter().map(|file| (file.path.as_str(), file.kind)).collect::<Vec<_>>(), *left), (vec![("a.txt", Kind::Modified)], 0));
    assert_eq!(page.foot.map(|foot| (foot.files, foot.lines)), Some((1, Some((1, 1)))), "what the two trees differ in: `three` for `two`, not the `dirty` of the folder");
    let told = compare_page::height(&page);
    assert!((names["compare-page"][3] - told).abs() < 1.0, "the page is as tall as its plan says ({told}): {:?}", names["compare-page"]);

    // The swap asks again, for the other order is another change.
    click(cx, scene.handle, "compare-", "compare-swap");
    assert_eq!(comparing(cx, &scene, &root), Some((feature.clone(), trunk.clone())), "the two changed places");
    read_compare(cx, &scene, &root);
    let swapped = page_of(cx, &scene, &root, None);
    assert_eq!((swapped.from.oid.as_str(), swapped.to.oid.as_str()), (feature.as_str(), trunk.as_str()));
    assert!(matches!(swapped.body, Body::Files { .. }), "git was asked for the new order: {:?}", swapped.body);

    // Nothing of the project was touched, and the way back puts the page away.
    assert_eq!(kept(&repo), before, "the comparison checked nothing out, wrote no index and left the changes of the folder");
    assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "dirty\n");
    click(cx, scene.handle, "compare-", "compare-back");
    show(cx, &scene, "branch-", "branch-view");
    assert!(comparing(cx, &scene, &root).is_none(), "the way back puts the page away");
    assert!(drawn(cx, scene.handle, "compare-").is_empty(), "and the view is where it was: {:?}", drawn(cx, scene.handle, "compare-"));
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_same_commit_pressed_again_takes_its_mark_off_and_a_plain_press_still_opens_the_page_of_one_commit(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("cmp-mark"), project("cmp-mark", false));
    let feature = git(&repo, &["rev-parse", "feature"]);
    let (scene, root) = opened(cx, &repo, (1280.0, 800.0));
    pick(cx, &scene, &root, &feature);
    assert!(cx.update(|cx| scene.workspace.read(cx).branch_compare_marked(&root).is_some()));
    pick(cx, &scene, &root, &feature);
    assert!(cx.update(|cx| scene.workspace.read(cx).branch_compare_marked(&root).is_none()), "the same commit twice is no pair: the mark is off");
    assert!(comparing(cx, &scene, &root).is_none(), "and nothing is compared with itself");
    frame(cx, &scene);
    assert!(drawn(cx, scene.handle, "branch-").iter().all(|name| name != "branch-compare-from"), "the row says no more that it is the first");

    // A press with no key held is what it always was.
    press(cx, &scene, "branch-row-0");
    until(cx, &scene, "the page of the commit never came", |ws| ws.branch_commit_shown(&root));
    assert!(comparing(cx, &scene, &root).is_none());
    show(cx, &scene, "commit-", "commit-page");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_file_of_the_page_is_looked_at_as_what_the_two_commits_differ_in_the_other_way_round_when_swapped_and_the_arrows_walk_the_files_of_that_comparison(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("cmp-peek"), two_commits("cmp-peek"));
    let (newest, start) = (git(&repo, &["rev-parse", "HEAD"]), git(&repo, &["rev-parse", "main"]));
    let (scene, root) = opened(cx, &repo, (1280.0, 800.0));
    pick(cx, &scene, &root, &start);
    pick(cx, &scene, &root, &newest);
    read_compare(cx, &scene, &root);
    let page = page_of(cx, &scene, &root, None);
    assert_eq!(page.standing, Some(Standing::After), "the first is in the history of the second");
    let Body::Files { rows, .. } = &page.body else { panic!("{:?}", page.body) };
    assert_eq!(rows.iter().map(|file| (file.path.as_str(), file.kind)).collect::<Vec<_>>(), [("a.txt", Kind::Modified), ("b.txt", Kind::Added), ("c.txt", Kind::Added)]);
    show(cx, &scene, "commit-", "commit-file-2");

    click(cx, scene.handle, "commit-", "commit-file-1");
    until(cx, &scene, "what separates the two commits in the file was never read", |ws| ws.files.card.peek.as_ref().is_some_and(|peek| matches!(peek.state, Looked::Shown(_))));
    assert_eq!(peeking(cx, &scene), Some((Some((start.clone(), newest.clone())), "b.txt".to_string())), "the file of the comparison, of no commit and no turn");
    assert!(lines_of(cx, &scene).iter().any(|(side, text)| *side == crate::diff::Side::Added && text.trim() == "b"), "the second has the line that the first has not");
    let said = cx.update(|cx| {
        let mut said = String::new();
        scene.workspace.read(cx).peek_describe(&mut said, cx);
        said
    });
    assert!(said.contains(", read only\n") && said.contains(&format!("compare {}..{}", &start[..7], &newest[..7])), "the dump of the window says it is a comparison and read only: {said}");
    let peeked = drawn(cx, scene.handle, "peek-");
    assert!(
        !peeked.iter().any(|name| name.contains("stage") || name.contains("discard") || name.starts_with("peek-send")),
        "what separates two commits takes no change of the index and hands no piece to the agent: {peeked:?}"
    );
    // The arrows walk the files of this comparison, and stop at its ends.
    click(cx, scene.handle, "peek-", "peek-next-file");
    assert_eq!(peeking(cx, &scene).map(|(_, path)| path), Some("c.txt".to_string()));
    click(cx, scene.handle, "peek-", "peek-next-file");
    assert_eq!(peeking(cx, &scene).map(|(_, path)| path), Some("c.txt".to_string()), "Next at the last file does nothing");
    click(cx, scene.handle, "peek-", "peek-prev-file");
    click(cx, scene.handle, "peek-", "peek-prev-file");
    assert_eq!(peeking(cx, &scene).map(|(_, path)| path), Some("a.txt".to_string()));
    click(cx, scene.handle, "peek-", "peek-prev-file");
    assert_eq!(peeking(cx, &scene).map(|(_, path)| path), Some("a.txt".to_string()), "Previous at the first file does nothing");

    // The same two the other way round: the files that were added are deleted, and the lines that were put in are taken out.
    put_away(cx, &scene);
    click(cx, scene.handle, "compare-", "compare-swap");
    read_compare(cx, &scene, &root);
    let back = page_of(cx, &scene, &root, None);
    assert_eq!(back.standing, Some(Standing::Before));
    let Body::Files { rows, .. } = &back.body else { panic!("{:?}", back.body) };
    assert_eq!(rows.iter().map(|file| (file.path.as_str(), file.kind)).collect::<Vec<_>>(), [("a.txt", Kind::Modified), ("b.txt", Kind::Deleted), ("c.txt", Kind::Deleted)]);
    show(cx, &scene, "commit-", "commit-file-1");
    click(cx, scene.handle, "commit-", "commit-file-1");
    until(cx, &scene, "the swapped change was never read", |ws| ws.files.card.peek.as_ref().is_some_and(|peek| matches!(peek.state, Looked::Shown(_))));
    assert_eq!(peeking(cx, &scene), Some((Some((newest.clone(), start.clone())), "b.txt".to_string())));
    assert!(lines_of(cx, &scene).iter().any(|(side, text)| *side == crate::diff::Side::Removed && text.trim() == "b"), "now the line is the one that is taken out");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_commit_that_is_not_there_or_a_name_that_is_not_a_hash_is_told_and_never_read_as_the_folder_or_head(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("cmp-missing"), project("cmp-missing", false));
    let feature = git(&repo, &["rev-parse", "feature"]);
    // The folder has a change of its own and HEAD is a commit: either would answer if the page fell back to the current tree.
    fs::write(repo.join("a.txt"), "dirty\n").unwrap();
    fs::write(repo.join("new.txt"), "new\n").unwrap();
    let before = kept(&repo);
    let (scene, root) = opened(cx, &repo, (1280.0, 800.0));
    for (first, second) in [(feature.clone(), "0".repeat(40)), ("HEAD".to_string(), feature.clone()), (feature.clone(), "feature".to_string())] {
        scene.handle.update(cx, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.branch_compare_open(&root, &first, &second, window, cx))).expect("the window is open");
        read_compare(cx, &scene, &root);
        let page = page_of(cx, &scene, &root, None);
        assert!(matches!(&page.body, Body::Said(words) if !words.is_empty()), "{first} and {second}: git said why it could not tell, and the page says it: {:?}", page.body);
        assert!(page.standing.is_none() && page.foot.is_none(), "nothing of the two is told that git did not say");
        show(cx, &scene, "compare-", "compare-said");
        assert!(drawn(cx, scene.handle, "commit-file").is_empty(), "no file is listed, least of all those of the folder: {:?}", drawn(cx, scene.handle, "commit-file"));
    }
    assert_eq!(kept(&repo), before);
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn in_the_popover_the_page_lists_the_first_files_as_lines_and_goes_with_the_popover_and_with_a_base_that_was_picked(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("cmp-card"), two_commits("cmp-card"));
    let (newest, start) = (git(&repo, &["rev-parse", "HEAD"]), git(&repo, &["rev-parse", "main"]));
    git(&repo, &["branch", "develop", "main"]);
    let (scene, root) = opened(cx, &repo, (480.0, 700.0));
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.popover.is_some()), "the Branch view is a popover where the panel has no room");
    pick(cx, &scene, &root, &start);
    pick(cx, &scene, &root, &newest);
    read_compare(cx, &scene, &root);
    let names = show(cx, &scene, "compare-", "compare-foot");
    show(cx, &scene, "commit-", "commit-file-2");
    assert!(names.contains_key("compare-page") && names.contains_key("compare-swap"), "the same page: {:?}", names.keys().collect::<Vec<_>>());
    let page = page_of(cx, &scene, &root, Some(crate::workspace::card::commit_page::MOST_IN_CARD));
    let card = show(cx, &scene, "branch-", "branch-card")["branch-card"];
    let told = compare_page::card_height(&page);
    assert!((card[3] - told).abs() < 1.0, "the card is as tall as the page says ({told}): {card:?}");
    // There is no panel to look from: a row of the card is a line.
    click(cx, scene.handle, "commit-", "commit-file-0");
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.peek.is_none()), "a press on a row of the card opens nothing");

    // A base that is picked reads the view against another branch: the commits that were marked or compared were the ones of the old view.
    click(cx, scene.handle, "compare-", "compare-back");
    show(cx, &scene, "branch-", "branch-view");
    pick(cx, &scene, &root, &newest);
    assert!(cx.update(|cx| scene.workspace.read(cx).branch_compare_marked(&root).is_some()));
    scene.workspace.update(cx, |ws, cx| ws.branch_base_pick(&root, Some("develop".to_string()), cx));
    assert!(cx.update(|cx| scene.workspace.read(cx).branch_compare_marked(&root).is_none()), "a mark of the old view is let go of");

    // The page goes with the popover: Escape puts both away.
    pick(cx, &scene, &root, &newest);
    pick(cx, &scene, &root, &start);
    read_compare(cx, &scene, &root);
    let key = gpui_kit::KeyDownEvent { keystroke: gpui_kit::Keystroke::parse("escape").expect("a key"), is_held: false, prefer_character_input: false };
    scene.handle.update(cx, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.ship_key(&key, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.popover.is_none()), "Escape puts the popover away");
    assert!(comparing(cx, &scene, &root).is_none() && !cx.update(|cx| scene.workspace.read(cx).branch_commit_shown(&root)), "and the page with it");
    press_chip(cx, &scene);
    show(cx, &scene, "branch-", "branch-view");
    let _ = fs::remove_dir_all(&repo);
}
