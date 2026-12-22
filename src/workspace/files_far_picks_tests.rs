//! The files that are picked to be added to a prompt, when the folders of a project on another computer are read again: one is let go of only when the folder that holds it said what it has, to its end, and does not
//! name it, and the computer, asked in the same breath as the folders, says that it looked for the file on its disk and it is not there. What a folder says is no proof alone: it leaves out what the ignore files leave out,
//! and a folder that cannot be opened looks empty. What git says is deleted is none either, as a file that was only taken out of the index is still on the disk; and what the tree holds of an asking before is none, as it may
//! be older than the folders. What a computer says is handed to the window the way the window is told it (`far_read`); nothing here asks a computer.

use super::*;
use crate::disk::{Change, Mark};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::files_choice::{git_with_folders, gone_from_far};
use crate::workspace::popover_kit::window;
use gpui_kit::{Entity, TestAppContext};

fn at(path: &str) -> PathBuf {
    PathBuf::from(path)
}

/// What the other computer says a folder has: files of these names, and `more` that are past the last of them.
fn said(names: &[&str], more: usize) -> far::Told {
    let items = names.iter().map(|name| far::Item { name: name.to_string(), dir: false, link: false, target: None }).collect();
    far::Told { items, more, ..far::Told::default() }
}

/// What git says of these files, by their paths from the root of the project: each is deleted.
fn deleted(paths: &[&str]) -> Vec<Change> {
    paths.iter().map(|path| Change { path: path.to_string(), mark: Mark::Deleted, from: None }).collect()
}

/// What the other computer answers to the asking of what has changed that goes with the folders: git says `by_git` are deleted, and the computer looked for the files on its own disk and did not find `gone` of them. A computer
/// that is older says no `gone`.
fn status_says(by_git: &[&str], gone: &[&str]) -> Result<far::Told, String> {
    Ok(far::Told { changes: deleted(by_git), gone: gone.iter().map(|path| path.to_string()).collect(), ..far::Told::default() })
}

/// The same files, which git says are deleted and which the computer did not find on its disk.
fn deleted_and_gone(paths: &[&str]) -> Result<far::Told, String> {
    status_says(paths, paths)
}

#[test]
fn a_pick_is_gone_only_when_its_folder_does_not_name_it_and_the_computer_says_it_is_not_on_its_disk() {
    let (src, docs) = (at("/srv/app/src"), at("/srv/app/docs"));
    let picked = vec![
        at("/srv/app/src/a.rs"),
        at("/srv/app/src/b.rs"),
        at("/srv/app/src/hidden.log"),
        at("/srv/app/docs/d1.md"),
        at("/srv/app/src/deep/c.rs"),
        at("/srv/app/README.md"),
    ];
    let (in_src, in_docs) = (said(&["a.rs"], 0).listing(&src), said(&["d1.md"], 0).listing(&docs));
    // The computer did not find any of them on its disk but hidden.log, which a line of an ignore file leaves out of its folder's list and which is there.
    let off_the_disk: HashSet<PathBuf> = ["/srv/app/src/a.rs", "/srv/app/src/b.rs", "/srv/app/docs/d1.md", "/srv/app/src/deep/c.rs", "/srv/app/README.md"].into_iter().map(at).collect();
    let gone = gone_from_far(&picked, [(src.as_path(), &in_src), (docs.as_path(), &in_docs)], |file| off_the_disk.contains(file));
    assert_eq!(
        gone,
        HashSet::from([at("/srv/app/src/b.rs")]),
        "b.rs is not in its folder's list and is not on the disk; a.rs and d1.md are named by theirs, hidden.log is on the disk, and the other two sit in folders that were not asked about"
    );
}

#[test]
fn a_folder_that_stops_short_that_could_not_be_opened_or_looks_empty_lets_no_pick_go_alone() {
    let src = at("/srv/app/src");
    let picked = vec![at("/srv/app/src/a.rs")];
    let cut = said(&["m.rs"], 3).listing(&src);
    assert!(gone_from_far(&picked, [(src.as_path(), &cut)], |_| true).is_empty(), "a.rs may be one of the names past the last one that came");
    let shut = crate::disk::Listing { entries: Vec::new(), more: 0, shut: Some(std::io::ErrorKind::PermissionDenied) };
    assert!(gone_from_far(&picked, [(src.as_path(), &shut)], |_| true).is_empty(), "a folder that could not be opened says nothing of what is in it");
    let empty = said(&[], 0).listing(&src);
    assert!(gone_from_far(&picked, [(src.as_path(), &empty)], |_| false).is_empty(), "a folder that says it has nothing is no proof without the computer's word: it tells a folder it could not open the same way");
    assert_eq!(gone_from_far(&picked, [(src.as_path(), &empty)], |_| true), HashSet::from([at("/srv/app/src/a.rs")]), "with the computer's word that the file is not on its disk it is let go");
}

#[test]
fn what_has_changed_is_asked_with_the_folders_only_for_a_pick_in_one_of_them_and_when_git_was_quick() {
    let dirs = vec![at("/srv/app"), at("/srv/app/src")];
    let quick = std::time::Duration::from_millis(50);
    assert!(git_with_folders(&[at("/srv/app/src/a.rs")], &dirs, quick), "a pick in a folder that is asked");
    assert!(git_with_folders(&[at("/srv/app/README.md")], &dirs, quick), "a pick in the folder of the project, which is one of them");
    assert!(!git_with_folders(&[at("/srv/app/src/deep/c.rs")], &dirs, quick), "a pick in a folder that is not asked is not judged by what they say");
    assert!(!git_with_folders(&[], &dirs, quick), "nothing is picked");
    assert!(!git_with_folders(&[at("/srv/app/src/a.rs")], &dirs, std::time::Duration::from_secs(600)), "git has been slow in that project: the folders are not made to wait for it");
}

/// A window whose Files panel shows `/srv/app` of another computer, with `src` and `docs` open and `old` shut, and `picked` picked in it. The guard of the window is the caller's to hold.
fn project_on_another_computer(cx: &mut TestAppContext, picked: &[&str]) -> (crate::probe::WindowGuard, Entity<Workspace>) {
    let picked: Vec<PathBuf> = picked.iter().map(|path| at(path)).collect();
    let (guard, _handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        let mut tree = files::Tree::far(at("/srv/app"));
        tree.toggle(&at("/srv/app/src"));
        tree.toggle(&at("/srv/app/docs"));
        ws.files.tree = Some(tree);
        ws.files.card.chosen = picked;
        ws
    });
    cx.run_until_parked();
    (guard, view)
}

/// What is picked in the project as the folders are asked: what the window keeps for the reading to hold the answers against.
fn picked_now(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<PathBuf> {
    view.read_with(cx, |ws, _| ws.files_chosen())
}

/// What is picked now, as the paths say it.
fn picks(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<String> {
    view.read_with(cx, |ws, _| ws.files.card.chosen.iter().map(|path| path.to_string_lossy().into_owned()).collect())
}

/// The other computer answers the reading of these folders of `/srv/app` (with no news of the branch), and the asking of what has changed that went with them when there was one (`status`: how it answered, or `None` when it was
/// not asked): `then` is what was picked when they were asked.
fn answered(cx: &mut TestAppContext, view: &Entity<Workspace>, then: &[PathBuf], folders: Vec<(&str, Result<far::Told, String>)>, status: Option<Result<far::Told, String>>) {
    let dirs: Vec<PathBuf> = folders.iter().map(|(dir, _)| at(dir)).collect();
    let mut told: Vec<Result<far::Told, String>> = folders.into_iter().map(|(_, told)| told).collect();
    told.push(Ok(far::Told::default()));
    told.extend(status);
    view.update(cx, |ws, cx| ws.far_read(&at("/srv/app"), &dirs, then, told, cx));
}

#[gpui_kit::test]
fn a_pick_whose_folder_does_not_name_it_and_that_is_not_on_the_far_disk_is_let_go_and_no_other(cx: &mut TestAppContext) {
    let (_guard, view) = project_on_another_computer(
        cx,
        &[
            "/srv/app/src/a.rs",
            "/srv/app/docs/d1.md",
            "/srv/app/src/b.rs",
            "/srv/app/old/x.rs",
            "/srv/app/README.md",
            "/srv/app/src/hidden.log",
            "/srv/other/z.rs",
        ],
    );
    view.update(cx, |ws, _| ws.files.card.anchor = Some(at("/srv/app/src/b.rs")));
    let then = picked_now(cx, &view);
    assert_eq!(then.len(), 6, "what is picked in another project is not offered here, and is not asked about");

    // The computer did not find any file on its disk, and the folders still name every file: a list that names a file says that it is there.
    answered(
        cx,
        &view,
        &then,
        vec![
            ("/srv/app", Ok(said(&["README.md", "LICENSE"], 0))),
            ("/srv/app/docs", Ok(said(&["d1.md"], 0))),
            ("/srv/app/src", Ok(said(&["a.rs", "b.rs", "hidden.log"], 0))),
        ],
        Some(deleted_and_gone(&["src/a.rs", "src/b.rs", "README.md", "docs/d1.md", "old/x.rs", "src/hidden.log"])),
    );
    assert_eq!(picks(cx, &view).len(), 7, "a list that names a file says that it is there, whatever else is said");

    // b.rs and README.md are not named any more and are not on the disk; hidden.log is not named either, and the computer has no word of it (a line of an ignore file leaves it out); `docs` does not answer.
    answered(
        cx,
        &view,
        &then,
        vec![
            ("/srv/app", Ok(said(&["LICENSE"], 0))),
            ("/srv/app/docs", Err("the computer did not answer".to_string())),
            ("/srv/app/src", Ok(said(&["a.rs"], 0))),
        ],
        Some(deleted_and_gone(&["src/b.rs", "README.md", "docs/d1.md", "old/x.rs"])),
    );
    assert_eq!(
        picks(cx, &view),
        ["/srv/app/src/a.rs", "/srv/app/docs/d1.md", "/srv/app/old/x.rs", "/srv/app/src/hidden.log", "/srv/other/z.rs"],
        "b.rs and README.md are let go; d1.md is in a folder that did not answer, x.rs in one that is not asked, hidden.log is only left out of its list and z.rs is of another project: they stay, in the order they were picked in"
    );
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.anchor.clone()), Some(at("/srv/app/src/b.rs")), "the place a range begins from is not moved by it");

    // The next reading, in which `docs` answers whole, lets d1.md go: a pick is not kept for good by a reading that failed.
    let then = picked_now(cx, &view);
    answered(cx, &view, &then, vec![("/srv/app/docs", Ok(said(&["d2.md"], 0)))], Some(deleted_and_gone(&["docs/d1.md"])));
    assert_eq!(
        picks(cx, &view),
        ["/srv/app/src/a.rs", "/srv/app/old/x.rs", "/srv/app/src/hidden.log", "/srv/other/z.rs"],
        "d1.md is let go when its folder says what it has and the computer says it is not on its disk"
    );
}

#[gpui_kit::test]
fn a_file_that_git_says_is_deleted_but_is_still_on_the_far_disk_stays_picked_and_one_that_is_not_goes(cx: &mut TestAppContext) {
    // kept.log was taken out of the index only (`git rm --cached`) and a line of an ignore file hides it: git says it is deleted, its folder does not name it, and it is on the disk. real.rs is deleted for real, and other.rs is named.
    let (_guard, view) = project_on_another_computer(cx, &["/srv/app/src/kept.log", "/srv/app/src/real.rs", "/srv/app/src/other.rs"]);
    let then = picked_now(cx, &view);
    answered(
        cx,
        &view,
        &then,
        vec![("/srv/app/src", Ok(said(&["other.rs"], 0)))],
        Some(status_says(&["src/kept.log", "src/real.rs"], &["src/real.rs"])),
    );
    assert_eq!(
        picks(cx, &view),
        ["/srv/app/src/kept.log", "/srv/app/src/other.rs"],
        "kept.log is on the disk of the other computer and stays picked, whatever git says; real.rs is not and goes; other.rs is named by its folder"
    );
}

#[gpui_kit::test]
fn what_git_said_before_an_older_computer_or_a_failed_asking_lets_no_pick_go_and_a_fresh_word_does(cx: &mut TestAppContext) {
    let (_guard, view) = project_on_another_computer(cx, &["/srv/app/src/a.rs", "/srv/app/src/hidden.log", "/srv/app/docs/d1.md"]);
    let then = picked_now(cx, &view);
    // An asking of git before, the one that the tree keeps its marks by, said that all three are deleted: it may be older than the folders are, and is no word of this reading.
    view.update(cx, |ws, _| {
        ws.files.tree.as_mut().unwrap().set_changes(deleted(&["src/a.rs", "src/hidden.log", "docs/d1.md"]));
    });
    // Neither `src` nor `docs` names a pick.
    let folders = || vec![("/srv/app/src", Ok(said(&["m.rs"], 0))), ("/srv/app/docs", Ok(said(&["d2.md"], 0)))];

    answered(cx, &view, &then, folders(), None);
    assert_eq!(picks(cx, &view).len(), 3, "what has changed was not asked with the folders (a project in which git is slow): the marks that the tree holds let nothing go");
    answered(cx, &view, &then, folders(), Some(Err("git did not answer".to_string())));
    assert_eq!(picks(cx, &view).len(), 3, "the asking failed: nothing is known of what is deleted");
    answered(cx, &view, &then, folders(), Some(deleted_and_gone(&[])));
    assert_eq!(picks(cx, &view).len(), 3, "nothing is deleted now, whatever the tree holds of before");
    answered(cx, &view, &then, folders(), Some(status_says(&["src/a.rs", "docs/d1.md"], &[])));
    assert_eq!(picks(cx, &view).len(), 3, "git says they are deleted and the computer says nothing of its disk (an older one says none): a deleted mark alone lets nothing go");

    answered(cx, &view, &then, folders(), Some(deleted_and_gone(&["src/a.rs", "docs/d1.md"])));
    assert_eq!(picks(cx, &view), ["/srv/app/src/hidden.log"], "a.rs and d1.md are let go; hidden.log is only left out of its list, and the computer has no word of it");
}

#[gpui_kit::test]
fn a_folder_that_stops_short_one_that_is_shut_and_a_pick_made_later_are_none_of_a_reading(cx: &mut TestAppContext) {
    let (_guard, view) = project_on_another_computer(cx, &["/srv/app/src/a.rs", "/srv/app/docs/d1.md", "/srv/app/docs/d2.md", "/srv/app/old/x.rs"]);
    let then = picked_now(cx, &view);
    // A file is picked in `docs` after the folders were asked.
    view.update(cx, |ws, _| ws.files.card.chosen.push(at("/srv/app/docs/late.md")));

    // The computer did not find any of them on its disk but d2.md. `src` stops short of its end, `docs` says it has nothing, and `old` is not open.
    answered(
        cx,
        &view,
        &then,
        vec![("/srv/app/src", Ok(said(&["m.rs"], 40))), ("/srv/app/docs", Ok(said(&[], 0))), ("/srv/app/old", Ok(said(&[], 0)))],
        Some(deleted_and_gone(&["src/a.rs", "docs/d1.md", "old/x.rs", "docs/late.md"])),
    );
    assert_eq!(
        picks(cx, &view),
        ["/srv/app/src/a.rs", "/srv/app/docs/d2.md", "/srv/app/old/x.rs", "/srv/app/docs/late.md"],
        "a.rs may be one of the forty past the names that came; d1.md is let go, as `docs` said to its end that it has none and it is not on the disk; d2.md has no word of the computer's; x.rs is in a folder that is not open; late.md was not picked when the folders were asked"
    );

    // `docs` is shut after it was asked: what it says then is for no one.
    let then = picked_now(cx, &view);
    view.update(cx, |ws, _| ws.files.tree.as_mut().unwrap().toggle(&at("/srv/app/docs")));
    answered(cx, &view, &then, vec![("/srv/app/docs", Ok(said(&[], 0)))], Some(deleted_and_gone(&["docs/d2.md", "docs/late.md"])));
    assert_eq!(picks(cx, &view).len(), 4, "a folder that is shut says nothing of what is picked in it");

    // A reading of a project that is not the one shown any more changes nothing, whatever it says.
    view.update(cx, |ws, cx| ws.far_read(&at("/srv/elsewhere"), &[at("/srv/app/src")], &then, vec![Ok(said(&[], 0))], cx));
    assert_eq!(picks(cx, &view).len(), 4, "the picks are those of the project that is shown");
}
