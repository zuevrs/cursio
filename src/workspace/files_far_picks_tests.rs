//! The files that are picked to be added to a prompt, when the folders of a project on another computer are read again: one is let go of only when the folder that holds it said what it has, to its end, and does not name it, and the
//! computer, asked in the same breath as the folders, says that it looked for the file on its disk and nothing is there (`Question::Gone`). What a folder says is no proof alone: it leaves out what the ignore files leave out, and a
//! folder that cannot be opened looks empty. What git says is none either: it calls a file deleted that was only taken out of the index, and knows nothing of one that was new and was deleted, or of the old name of a rename; and what the
//! tree holds of an asking before is none, as it may be older than the folders. What a computer says is handed to the window the way the window is told it (`far_read`); no connection is made and no other computer is reached.

use super::*;
use crate::disk::{Change, Mark};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::files_choice::{FRESH_FOR, far_questions, gone_from_far, names_to_look_for};
use crate::workspace::popover_kit::window;
use gpui_kit::{Entity, TestAppContext};

fn at(path: &str) -> PathBuf {
    PathBuf::from(path)
}

/// How long an asking takes that is as quick as one over a good connection: well within the time that its answers are of use (`FRESH_FOR`).
const QUICK: Duration = Duration::from_millis(40);

/// What the other computer says a folder has: files of these names, and `more` that are past the last of them.
fn said(names: &[&str], more: usize) -> far::Told {
    let items = names.iter().map(|name| far::Item { name: name.to_string(), dir: false, link: false, target: None }).collect();
    far::Told { items, more, ..far::Told::default() }
}

/// What git says of these files, by their paths from the root of the project: each is deleted. It is what the tree keeps its marks by, and is no word of this reading.
fn deleted(paths: &[&str]) -> Vec<Change> {
    paths.iter().map(|path| Change { path: path.to_string(), mark: Mark::Deleted, from: None }).collect()
}

/// What the other computer answers to the question of which of the files that were picked are not on its disk: it looked for each and found nothing at `names`, by their paths from the root.
fn gone_says(names: &[&str]) -> Result<far::Told, String> {
    Ok(far::Told { gone: names.iter().map(|name| name.to_string()).collect(), ..far::Told::default() })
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
        "b.rs is not in its folder's list and is not on the disk; a.rs and d1.md are named by theirs (a file that is back is named), hidden.log is on the disk, and the other two sit in folders that were not asked about"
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

// This pin was of the asking of what has changed, which went with the folders when git was quick (`git_with_folders`), and is mended to the new fact: the computer is asked which of the picked files are gone (`Question::Gone`) in the
// same breath as the folders, for a pick in one of them and whatever git has been doing, as it asks no git.
#[test]
fn the_computer_is_asked_which_files_are_gone_only_for_picks_in_the_folders_that_are_asked_and_no_more_than_it_looks_at() {
    let (root, dirs) = (at("/srv/app"), vec![at("/srv/app"), at("/srv/app/src")]);
    let picked = vec![
        at("/srv/app/src/b.rs"),
        at("/srv/app/src/deep/c.rs"),
        at("/srv/app/README.md"),
        at("/srv/other/z.rs"),
        at("/srv/app/src/a.rs"),
    ];
    assert_eq!(
        names_to_look_for(&root, &picked, &dirs),
        ["src/b.rs", "README.md", "src/a.rs"],
        "by their paths from the root as git spells them, in the order they were picked in: c.rs is in a folder that is not asked and z.rs is of another project"
    );
    assert!(names_to_look_for(&root, &[], &dirs).is_empty(), "nothing is picked");
    assert!(names_to_look_for(&root, &[at("/srv/app/src/deep/c.rs")], &dirs).is_empty(), "a pick in a folder that is not asked is not judged by what they say");
    // The reading asks the folders, then the branch, and last the files when there are any to ask about.
    let asked = far_questions(&root, &dirs, &picked);
    assert_eq!(asked.len(), 4);
    assert_eq!(asked[0], Question::List { dir: "/srv/app".to_string() });
    assert_eq!(asked[1], Question::List { dir: "/srv/app/src".to_string() });
    assert_eq!(asked[2], Question::Branch { root: "/srv/app".to_string() });
    assert_eq!(asked[3], Question::Gone { root: "/srv/app".to_string(), names: vec!["src/b.rs".to_string(), "README.md".to_string(), "src/a.rs".to_string()] });
    assert_eq!(far_questions(&root, &dirs, &[at("/srv/app/src/deep/c.rs")]).len(), 3, "the files are not asked about when none of them sits in a folder that is asked");
    // No more than the computer looks at, and the first of them: what is past them stays picked.
    let many: Vec<PathBuf> = (0..far::MOST_GONE + 7).map(|number| at(&format!("/srv/app/src/f{number}.rs"))).collect();
    let names = names_to_look_for(&root, &many, &dirs);
    assert_eq!((names.len(), names.first().map(String::as_str), names.last().map(String::as_str)), (far::MOST_GONE, Some("src/f0.rs"), Some("src/f999.rs")));
}

/// A window whose Files panel shows the project at `root` of another computer, with the folders `open` open and `picked` picked in it. The guard of the window is the caller's to hold.
fn project_at(cx: &mut TestAppContext, root: &Path, open: &[PathBuf], picked: &[PathBuf]) -> (crate::probe::WindowGuard, Entity<Workspace>) {
    let (root, open, picked) = (root.to_path_buf(), open.to_vec(), picked.to_vec());
    let (guard, _handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        let mut tree = files::Tree::far(root);
        for dir in &open {
            tree.toggle(dir);
        }
        ws.files.tree = Some(tree);
        ws.files.card.chosen = picked;
        ws
    });
    cx.run_until_parked();
    (guard, view)
}

/// A window whose Files panel shows `/srv/app` of another computer, with `src` and `docs` open and `old` shut, and `picked` picked in it. The guard of the window is the caller's to hold.
fn project_on_another_computer(cx: &mut TestAppContext, picked: &[&str]) -> (crate::probe::WindowGuard, Entity<Workspace>) {
    let picked: Vec<PathBuf> = picked.iter().map(|path| at(path)).collect();
    project_at(cx, &at("/srv/app"), &[at("/srv/app/src"), at("/srv/app/docs")], &picked)
}

/// What is picked in the project as the folders are asked: what the window keeps for the reading to hold the answers against.
fn picked_now(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<PathBuf> {
    view.read_with(cx, |ws, _| ws.files_chosen())
}

/// What is picked now, as the paths say it.
fn picks(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<String> {
    view.read_with(cx, |ws, _| ws.files.card.chosen.iter().map(|path| path.to_string_lossy().into_owned()).collect())
}

/// The other computer answers the reading of these folders of `/srv/app` (with no news of the branch), and the question of which files are gone that went with them when there was one (`gone`: how it answered, or `None` when there is no
/// answer of it), `took` after they were asked: `then` is what was picked when they were asked.
fn answered_in(cx: &mut TestAppContext, view: &Entity<Workspace>, then: &[PathBuf], folders: Vec<(&str, Result<far::Told, String>)>, gone: Option<Result<far::Told, String>>, took: Duration) {
    let dirs: Vec<PathBuf> = folders.iter().map(|(dir, _)| at(dir)).collect();
    let mut told: Vec<Result<far::Told, String>> = folders.into_iter().map(|(_, told)| told).collect();
    told.push(Ok(far::Told::default()));
    told.extend(gone);
    view.update(cx, |ws, cx| ws.far_read(&at("/srv/app"), &dirs, then, told, took, cx));
}

/// `answered_in`, as quick as one over a good connection.
fn answered(cx: &mut TestAppContext, view: &Entity<Workspace>, then: &[PathBuf], folders: Vec<(&str, Result<far::Told, String>)>, gone: Option<Result<far::Told, String>>) {
    answered_in(cx, view, then, folders, gone, QUICK);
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

    // The computer did not find any file on its disk, and the folders still name every file: a list that names a file says that it is there. (It says too that x.rs is not there, which sits in a folder that is not asked about.)
    answered(
        cx,
        &view,
        &then,
        vec![
            ("/srv/app", Ok(said(&["README.md", "LICENSE"], 0))),
            ("/srv/app/docs", Ok(said(&["d1.md"], 0))),
            ("/srv/app/src", Ok(said(&["a.rs", "b.rs", "hidden.log"], 0))),
        ],
        Some(gone_says(&["src/a.rs", "src/b.rs", "README.md", "docs/d1.md", "old/x.rs", "src/hidden.log"])),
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
        Some(gone_says(&["src/b.rs", "README.md", "docs/d1.md", "old/x.rs"])),
    );
    assert_eq!(
        picks(cx, &view),
        ["/srv/app/src/a.rs", "/srv/app/docs/d1.md", "/srv/app/old/x.rs", "/srv/app/src/hidden.log", "/srv/other/z.rs"],
        "b.rs and README.md are let go; d1.md is in a folder that did not answer, x.rs in one that is not asked, hidden.log is only left out of its list and z.rs is of another project: they stay, in the order they were picked in"
    );
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.anchor.clone()), Some(at("/srv/app/src/b.rs")), "the place a range begins from is not moved by it");

    // The next reading, in which `docs` answers whole, lets d1.md go: a pick is not kept for good by a reading that failed.
    let then = picked_now(cx, &view);
    answered(cx, &view, &then, vec![("/srv/app/docs", Ok(said(&["d2.md"], 0)))], Some(gone_says(&["docs/d1.md"])));
    assert_eq!(
        picks(cx, &view),
        ["/srv/app/src/a.rs", "/srv/app/old/x.rs", "/srv/app/src/hidden.log", "/srv/other/z.rs"],
        "d1.md is let go when its folder says what it has and the computer says it is not on its disk"
    );
}

// This pin was of a file that git says is deleted and the computer says is still on its disk, and is mended to the new fact: git is not asked, and a file that git never knew (new, then deleted) or knew by its old name (renamed away)
// is let go as the ones that git called deleted were.
#[gpui_kit::test]
fn a_file_that_is_still_on_the_far_disk_stays_picked_whatever_git_says_and_one_that_git_never_knew_or_renamed_away_goes(cx: &mut TestAppContext) {
    // kept.log was taken out of the index only (`git rm --cached`) and a line of an ignore file hides it: git says it is deleted, its folder does not name it, and it is on the disk. real.rs is deleted for real. notes.md was new and
    // never known to git, and was deleted. old_name.rs is the name that a file was renamed away from: new_name.rs, which its folder names, is the file. other.rs is named.
    let (_guard, view) = project_on_another_computer(
        cx,
        &["/srv/app/src/kept.log", "/srv/app/src/real.rs", "/srv/app/src/notes.md", "/srv/app/src/old_name.rs", "/srv/app/src/new_name.rs", "/srv/app/src/other.rs"],
    );
    let then = picked_now(cx, &view);
    answered(
        cx,
        &view,
        &then,
        vec![("/srv/app/src", Ok(said(&["new_name.rs", "other.rs"], 0)))],
        Some(gone_says(&["src/real.rs", "src/notes.md", "src/old_name.rs"])),
    );
    assert_eq!(
        picks(cx, &view),
        ["/srv/app/src/kept.log", "/srv/app/src/new_name.rs", "/srv/app/src/other.rs"],
        "kept.log is on the disk of the other computer and stays picked, whatever git says; real.rs, notes.md and old_name.rs are not and go; new_name.rs and other.rs are named by their folder"
    );
}

// This pin was of an older computer, a failed asking and a fresh word of git's, and is mended to the new fact: the word is the computer's that it looked and nothing is there, and only for a file that was asked about.
#[gpui_kit::test]
fn nothing_but_the_word_of_the_computer_that_a_file_is_not_on_its_disk_lets_a_pick_go(cx: &mut TestAppContext) {
    let (_guard, view) = project_on_another_computer(cx, &["/srv/app/src/a.rs", "/srv/app/src/hidden.log", "/srv/app/docs/d1.md"]);
    let then = picked_now(cx, &view);
    // An asking of git before, the one that the tree keeps its marks by, said that all three are deleted: it may be older than the folders are, and is no word of this reading.
    view.update(cx, |ws, _| {
        ws.files.tree.as_mut().unwrap().set_changes(deleted(&["src/a.rs", "src/hidden.log", "docs/d1.md"]));
    });
    // Neither `src` nor `docs` names a pick.
    let folders = || vec![("/srv/app/src", Ok(said(&["m.rs"], 0))), ("/srv/app/docs", Ok(said(&["d2.md"], 0)))];

    answered(cx, &view, &then, folders(), None);
    assert_eq!(picks(cx, &view).len(), 3, "there is no word of the files: the marks that the tree holds let nothing go");
    answered(cx, &view, &then, folders(), Some(Err("this program does not know that question".to_string())));
    assert_eq!(picks(cx, &view).len(), 3, "a computer that is older does not know the question: nothing is known of what is gone");
    answered(cx, &view, &then, folders(), Some(Err("That folder is not answering.".to_string())));
    assert_eq!(picks(cx, &view).len(), 3, "a disk that did not answer says nothing");
    answered(cx, &view, &then, folders(), Some(Ok(far::Told::default())));
    assert_eq!(picks(cx, &view).len(), 3, "the computer says none is gone (they are there, or it could not look): silence is no word of a file, whatever the tree holds of before");
    answered(cx, &view, &then, folders(), Some(gone_says(&["src/other.rs", "docs/d9.md", "../src/a.rs", "/srv/app/src/a.rs", "a.rs", ""])));
    assert_eq!(picks(cx, &view).len(), 3, "what is said of files that were not asked about, or that are not paths down from the root, lets no pick go");

    answered(cx, &view, &then, folders(), Some(gone_says(&["src/a.rs", "docs/d1.md"])));
    assert_eq!(picks(cx, &view), ["/srv/app/src/hidden.log"], "a.rs and d1.md are let go; hidden.log is only left out of its list, and the computer has no word of it");
}

#[gpui_kit::test]
fn a_pick_past_the_most_that_the_computer_is_asked_about_stays_picked_whatever_is_said_of_it(cx: &mut TestAppContext) {
    // A computer that says that every file is gone, as one that is not the program that was asked would.
    let count = far::MOST_GONE + 3;
    let picked: Vec<PathBuf> = (0..count).map(|number| at(&format!("/srv/app/src/f{number}.rs"))).collect();
    let (_guard, view) = project_at(cx, &at("/srv/app"), &[at("/srv/app/src")], &picked);
    let then = picked_now(cx, &view);
    let every: Vec<String> = (0..count).map(|number| format!("src/f{number}.rs")).collect();
    let every: Vec<&str> = every.iter().map(String::as_str).collect();
    answered(cx, &view, &then, vec![("/srv/app/src", Ok(said(&[], 0)))], Some(gone_says(&every)));
    let past: Vec<String> = (far::MOST_GONE..count).map(|number| format!("/srv/app/src/f{number}.rs")).collect();
    assert_eq!(picks(cx, &view), past, "the first files that were picked are asked about and let go, and what is past them was not asked about and stays picked, whatever the computer says of it");
}

// This pin was of a folder that stops short, one that is shut and a pick made later; it holds, and a slow asking is added to it: what the computer said is of some moment in it, so it lets nothing go.
#[gpui_kit::test]
fn a_slow_asking_a_folder_that_stops_short_one_that_is_shut_and_a_pick_made_later_are_none_of_a_reading(cx: &mut TestAppContext) {
    let (_guard, view) = project_on_another_computer(cx, &["/srv/app/src/a.rs", "/srv/app/docs/d1.md", "/srv/app/docs/d2.md", "/srv/app/old/x.rs"]);
    let then = picked_now(cx, &view);
    // A file is picked in `docs` after the folders were asked.
    view.update(cx, |ws, _| ws.files.card.chosen.push(at("/srv/app/docs/late.md")));

    // The computer did not find any of them on its disk but d2.md. `src` stops short of its end, `docs` says it has nothing, and `old` is not open.
    let folders = || vec![("/srv/app/src", Ok(said(&["m.rs"], 40))), ("/srv/app/docs", Ok(said(&[], 0))), ("/srv/app/old", Ok(said(&[], 0)))];
    let word = || Some(gone_says(&["src/a.rs", "docs/d1.md", "old/x.rs", "docs/late.md"]));

    // The asking was slow: the computer looked at some moment in it, and a file may have been made again since, so nothing goes; the next reading asks again.
    answered_in(cx, &view, &then, folders(), word(), FRESH_FOR + Duration::from_millis(1));
    assert_eq!(picks(cx, &view).len(), 5, "an asking that took longer than its answers are of use lets nothing go");

    answered_in(cx, &view, &then, folders(), word(), FRESH_FOR);
    assert_eq!(
        picks(cx, &view),
        ["/srv/app/src/a.rs", "/srv/app/docs/d2.md", "/srv/app/old/x.rs", "/srv/app/docs/late.md"],
        "a.rs may be one of the forty past the names that came; d1.md is let go, as `docs` said to its end that it has none and it is not on the disk; d2.md has no word of the computer's; x.rs is in a folder that is not open; late.md was not picked when the folders were asked"
    );

    // `docs` is shut after it was asked: what it says then is for no one.
    let then = picked_now(cx, &view);
    view.update(cx, |ws, _| ws.files.tree.as_mut().unwrap().toggle(&at("/srv/app/docs")));
    answered(cx, &view, &then, vec![("/srv/app/docs", Ok(said(&[], 0)))], Some(gone_says(&["docs/d2.md", "docs/late.md"])));
    assert_eq!(picks(cx, &view).len(), 4, "a folder that is shut says nothing of what is picked in it");

    // A reading of a project that is not the one shown any more changes nothing, whatever it says.
    view.update(cx, |ws, cx| ws.far_read(&at("/srv/elsewhere"), &[at("/srv/app/src")], &then, vec![Ok(said(&[], 0))], QUICK, cx));
    assert_eq!(picks(cx, &view).len(), 4, "the picks are those of the project that is shown");
}

#[gpui_kit::test]
fn what_the_real_far_end_says_to_the_questions_of_a_reading_lets_go_of_the_picks_that_are_gone_and_no_other(cx: &mut TestAppContext) {
    // A project on this machine's own disk, read by the far end's own code over pipes in this process (`serving_here`): no connection is made and no other computer is reached. The questions are those that the window asks
    // (`far_questions`) and the answers those that it is given, as they come over the line.
    let root = crate::testkit::scratch::fresh("far-picks-real");
    let src = root.join("src");
    std::fs::create_dir_all(&src).unwrap();
    for name in ["src/there.rs", "src/kept.log", "notes.md"] {
        std::fs::write(root.join(name), "").unwrap();
    }
    // A line of an ignore file may hide kept.log from the list of its folder: it is on the disk and stays picked, named or not.
    std::fs::write(root.join(".gitignore"), "*.log\n").unwrap();
    let names = ["src/there.rs", "src/kept.log", "src/scratch.rs", "src/old_name.rs", "notes.md", "gone_top.md"];
    let picked: Vec<PathBuf> = names.iter().map(|name| root.join(name)).collect();
    let dirs = vec![root.clone(), src.clone()];
    let (_guard, view) = project_at(cx, &root, std::slice::from_ref(&src), &picked);
    let answers = crate::testkit::far_computer::serving_here().ask_all(far_questions(&root, &dirs, &picked));
    assert_eq!(answers.len(), dirs.len() + 2, "the folders, the branch and the files");
    assert!(answers.iter().all(Result::is_ok), "the far end answers each of them: {answers:?}");
    view.update(cx, |ws, cx| ws.far_read(&root, &dirs, &picked, answers, QUICK, cx));
    let stay: Vec<String> = ["src/there.rs", "src/kept.log", "notes.md"].iter().map(|name| root.join(name).to_string_lossy().into_owned()).collect();
    assert_eq!(
        picks(cx, &view),
        stay,
        "what the far end looked for and found is not let go of, named by its folder or not; scratch.rs, old_name.rs and gone_top.md, which git may never have known, are not there and go, in the order they were picked in"
    );
    let _ = std::fs::remove_dir_all(&root);
}
