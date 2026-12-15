//! The card of what a turn did in git (`b2072`, N17; `chat::GitCard`, `workspace/git_bar/turn_card.rs`, `chat_ui/git_turn_card.rs`), in windows of GPUI's test
//! platform: a Thread in a folder of the test's own (real git, a throwaway repository, and for a push a bare repository of the test's own as its remote; a stand-in
//! `gh` that answers from files, so GitHub is never reached and the real `gh` is never run). What is pinned: a turn that commits has ONE card under its end, whoever
//! made the commit (it is read from git's own log, no word of the agent is read), with the hash, the subject and what changed; a turn that commits nothing has none, and
//! a checkout is no commit; the two words of the card are doors that exist (the hash goes to the clipboard, the Branch view opens); the pull request of the branch is a row
//! of the card while its head is a commit of it, follows it when it is merged and goes when the branch moves on; a push of the line's own that the remote refuses is
//! said in the card (`Push rejected`) and is not said a second time in a red note.
//!
//! This file is a child of `branch_window_tests` and uses its stand-ins (`scene`, `StandIn`, `until`, `show`) and the helpers of `git_bar_window_tests`.

#[cfg(unix)]
use super::git_bar_window_tests::{beat, commit_a, dirty, hear, note_of, on_remote, press_git, published, until_step};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::chat::{Detail, Event, GitCard, How, Item, PullState};
#[cfg(unix)]
use crate::chat_ui::GitStep;

/// The turn begins: his words, and the agent at work.
#[cfg(unix)]
pub(super) fn begin() -> [Event; 3] {
    [Event::User { text: "commit it".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }]
}

/// The turn ends: it edited `a.txt` (the line over the field offers the next step of git for what a Thread changed), said so, and is done.
#[cfg(unix)]
pub(super) fn end(repo: &Path) -> Vec<Event> {
    let path = repo.join("a.txt").to_string_lossy().into_owned();
    vec![
        Event::ToolBegan { id: "edit-0".into(), title: "Editing a.txt".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "edit-0".into(), title: "Edited a.txt".into(), ok: true, details: vec![Detail::File(path), Detail::Removed("old".into()), Detail::Added("new".into())], stopped: false },
        Event::Said { text: "Committed.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The cards of what turns did in git that the Thread of the pane has, with the place of each among its rows.
#[cfg(unix)]
pub(super) fn cards_of(cx: &mut TestAppContext, scene: &Scene) -> Vec<(usize, GitCard)> {
    cx.update(|cx| {
        let log = scene.workspace.read(cx).panes[&PANE].terminal.read(cx);
        let items = log.chat().map(|log| log.items.clone()).unwrap_or_default();
        items
            .into_iter()
            .enumerate()
            .filter_map(|(at, item)| match item {
                Item::Git(row) => match *row {
                    crate::chat::GitRow::Turn(card) => Some((at, card)),
                    crate::chat::GitRow::Ci(_) | crate::chat::GitRow::Company(_) => None,
                },
                _ => None,
            })
            .collect()
    })
}

/// Frames until the commit that the turn began at was read (the card is made from it: a commit made before that is not a commit of the turn).
#[cfg(unix)]
fn until_based(cx: &mut TestAppContext, scene: &Scene) {
    for _ in 0..80 {
        beat(cx, scene);
        if cx.update(|cx| scene.workspace.read(cx).git_card_has_base(PANE)) {
            return;
        }
    }
    panic!("the commit that the turn began at was never read");
}

/// Frames until the Thread has `count` cards of what turns did in git.
#[cfg(unix)]
pub(super) fn until_cards(cx: &mut TestAppContext, scene: &Scene, count: usize) -> Vec<(usize, GitCard)> {
    for _ in 0..80 {
        beat(cx, scene);
        let cards = cards_of(cx, scene);
        if cards.len() == count {
            return cards;
        }
    }
    panic!("the Thread has {} cards and not {count}", cards_of(cx, scene).len());
}

/// A few frames more, for what must NOT come.
#[cfg(unix)]
pub(super) fn settled(cx: &mut TestAppContext, scene: &Scene) {
    for _ in 0..12 {
        beat(cx, scene);
    }
}

/// What the poll of the folder's pull request would put there next: the pull request as the window knows it, changed by `change`.
#[cfg(unix)]
pub(super) fn set_pull(cx: &mut TestAppContext, scene: &Scene, change: impl FnOnce(&mut crate::gitops::Pr)) {
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, cx| {
            let root = ws.branch_folder_of(PANE).expect("the folder");
            let folder = ws.files.card.ship.folders.get_mut(&root).expect("the folder is known");
            let mut told = folder.pr.as_ref().and_then(|told| told.as_ref().ok()).and_then(|told| told.clone()).expect("the window knows the pull request");
            change(&mut told);
            folder.pr = Some(Ok(Some(told)));
            cx.notify();
        })
    });
}

/// A turn that commits `a.txt` as the agent would (real git), seen begin and end by the window.
#[cfg(unix)]
pub(super) fn a_turn_that_commits(cx: &mut TestAppContext, scene: &Scene, repo: &Path, text: &str, subject: &str) {
    hear(cx, scene, PANE, &begin());
    until_based(cx, scene);
    commit_a(repo, text, subject);
    hear(cx, scene, PANE, &end(repo));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_turn_that_committed_has_one_card_under_its_end_and_a_turn_that_did_not_has_none(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("n17-card"), dirty("n17-card"));
    git(&repo, &["checkout", "-q", "--", "a.txt"]);
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    settled(cx, &scene);

    // A turn that commits nothing: no card (and a checkout in the folder that moves HEAD is no commit either).
    hear(cx, &scene, PANE, &begin());
    until_based(cx, &scene);
    git(&repo, &["checkout", "-q", "-b", "side"]);
    git(&repo, &["checkout", "-q", "main"]);
    hear(cx, &scene, PANE, &end(&repo));
    settled(cx, &scene);
    assert!(cards_of(cx, &scene).is_empty(), "no commit was made: {:?}", cards_of(cx, &scene));

    // A turn that commits: ONE card, right under its footer.
    a_turn_that_commits(cx, &scene, &repo, "two\nthree\n", "Change a.txt");
    let cards = until_cards(cx, &scene, 1);
    let (at, card) = &cards[0];
    let full = git(&repo, &["rev-parse", "HEAD"]);
    let short = git(&repo, &["rev-parse", "--short", "HEAD"]);
    assert_eq!(card.turn.commits.len(), 1);
    let made = &card.turn.commits[0];
    assert_eq!((made.oid.as_str(), made.short.as_str(), made.subject.as_str()), (full.as_str(), short.as_str(), "Change a.txt"));
    assert_eq!((card.turn.files, card.turn.added, card.turn.removed), (1, 2, 1), "a.txt: `two` and `three` in, `one` out");
    assert_eq!(card.branch.as_deref(), Some("main"));
    assert_eq!(card.pull, None, "no pull request is known of the branch");
    let kinds: Vec<&str> = cx.update(|cx| {
        scene.workspace.read(cx).panes[&PANE].terminal.read(cx).chat().unwrap().items[at - 1..=*at].iter().map(|item| if matches!(item, Item::Footer { .. }) { "footer" } else { "other" }).collect()
    });
    assert_eq!(kinds, ["footer", "other"], "the card is the row right under the footer of the turn that made the commit");

    // It is drawn: the head with its two words, and the subject.
    let names = show(cx, &scene, "chat-turn-git-", &format!("chat-turn-git-head-{at}"));
    for name in [format!("chat-turn-git-copy-{at}"), format!("chat-turn-git-view-{at}"), format!("chat-turn-git-counts-{at}"), format!("chat-turn-git-commit-{at}-0")] {
        assert!(names.contains_key(&name), "{name} is drawn: {:?}", names.keys().collect::<Vec<_>>());
    }
    assert!(!names.keys().any(|name| name.starts_with("chat-turn-git-pr-")), "no pull request: no row for it");

    // A second turn that commits nothing leaves the one card as it is.
    hear(cx, &scene, PANE, &begin());
    until_based(cx, &scene);
    hear(cx, &scene, PANE, &end(&repo));
    settled(cx, &scene);
    assert_eq!(cards_of(cx, &scene).len(), 1, "a turn that made no commit adds no card");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_buttons_of_the_card_put_the_hash_on_the_clipboard_and_open_the_branch_view(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("n17-buttons"), dirty("n17-buttons"));
    git(&repo, &["checkout", "-q", "--", "a.txt"]);
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    settled(cx, &scene);
    a_turn_that_commits(cx, &scene, &repo, "two\n", "Change a.txt");
    let cards = until_cards(cx, &scene, 1);
    let at = cards[0].0;
    let full = git(&repo, &["rev-parse", "HEAD"]);
    show(cx, &scene, "chat-turn-git-", &format!("chat-turn-git-copy-{at}"));

    click(cx, scene.handle, "chat-turn-git-", &format!("chat-turn-git-copy-{at}"));
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())), Some(full), "the whole hash, not the short one");

    assert!(!cx.update(|cx| scene.workspace.read(cx).files.open), "the panel is shut until the button is pressed");
    click(cx, scene.handle, "chat-turn-git-", &format!("chat-turn-git-view-{at}"));
    cx.run_until_parked();
    let (open, view, scope) = cx.update(|cx| {
        let ws = scene.workspace.read(cx);
        (ws.files.open, ws.files.card.view, ws.files.card.changes_scope)
    });
    assert!(open && view == card::View::Changes && scope == card::ReviewScope::BranchVsBase, "the Branch view, where the commits of the branch are: {open} {view:?} {scope:?}");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_pull_request_of_the_branch_is_a_row_of_the_card_while_its_head_is_a_commit_of_it(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("n17-pull"), dirty("n17-pull"));
    git(&repo, &["checkout", "-q", "--", "a.txt"]);
    gh.view(&view_of(37, "main", "MERGEABLE", &passed()));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    settled(cx, &scene);
    a_turn_that_commits(cx, &scene, &repo, "two\n", "Change a.txt");
    let at = until_cards(cx, &scene, 1)[0].0;

    // The card is brought up to what the window knows of the branch's pull request: a row, with its number, its title and its state.
    for _ in 0..80 {
        beat(cx, &scene);
        if cards_of(cx, &scene)[0].1.pull.is_some() {
            break;
        }
    }
    let pull = cards_of(cx, &scene)[0].1.pull.clone().expect("the pull request of the branch is on the card");
    assert_eq!((pull.number, pull.state, pull.title.as_str()), (37, PullState::Open, "Rename parse to read"));
    let names = show(cx, &scene, "chat-turn-git-", &format!("chat-turn-git-pr-{at}"));
    assert!(names.contains_key(&format!("chat-turn-git-pr-{at}")), "{:?}", names.keys().collect::<Vec<_>>());

    // Merged, as the poll of the folder says it next (its own pace is 15 seconds at the least, so what it would hear is put where it puts it, as the tests of the
    // loop do): the same row, in the word that says so.
    set_pull(cx, &scene, |pr| pr.state = crate::gitops::PrState::Merged);
    for _ in 0..80 {
        beat(cx, &scene);
        if cards_of(cx, &scene)[0].1.pull.as_ref().is_some_and(|pull| pull.state == PullState::Merged) {
            break;
        }
    }
    assert_eq!(cards_of(cx, &scene)[0].1.pull.as_ref().map(|pull| pull.state), Some(PullState::Merged));

    // A head that is none of the card's commits is another push: the card has no row for a pull request that is of what came after it.
    set_pull(cx, &scene, |pr| {
        pr.state = crate::gitops::PrState::Open;
        pr.head_sha = "f".repeat(40);
    });
    for _ in 0..80 {
        beat(cx, &scene);
        if cards_of(cx, &scene)[0].1.pull.is_none() {
            break;
        }
    }
    assert_eq!(cards_of(cx, &scene)[0].1.pull, None, "its head is not a commit of this card");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_push_the_remote_refuses_reads_push_rejected_in_the_card_and_is_not_said_again_in_a_red_note(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt;
    let (_gh, (repo, remote)) = (StandIn::new("n17-refused"), published("n17-refused"));
    let hook = remote.join("hooks").join("pre-receive");
    fs::write(&hook, "#!/bin/sh\necho 'no pushes today' >&2\nexit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    settled(cx, &scene);
    a_turn_that_commits(cx, &scene, &repo, "two\n", "Change a");
    let at = until_cards(cx, &scene, 1)[0].0;
    until_step(cx, &scene, PANE, Some(GitStep::Push));

    press_git(cx, &scene, "chat-git-push");
    for _ in 0..80 {
        beat(cx, &scene);
        if cards_of(cx, &scene)[0].1.rejected.is_some() {
            break;
        }
    }
    let why = cards_of(cx, &scene)[0].1.rejected.clone().expect("the card says the push was refused");
    assert!(!why.is_empty() && !why.contains('\n') && !why.contains("os error"), "one line, in words: {why:?}");
    assert_eq!(note_of(cx, &scene, PANE), None, "the red note that said it before the card is not put: it would say it twice");
    let names = show(cx, &scene, "chat-turn-git-", &format!("chat-turn-git-rejected-{at}"));
    assert!(names.contains_key(&format!("chat-turn-git-rejected-{at}")), "{:?}", names.keys().collect::<Vec<_>>());
    assert_eq!(on_remote(&remote, "main"), ["Start"], "nothing reached the remote");
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}
