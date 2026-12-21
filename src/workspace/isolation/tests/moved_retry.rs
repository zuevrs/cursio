//! A Retry that found the Worktree that git left not as it was left, and made the next one, which went well (`isolation.rs`, `worktree::halt::forget_moved`): the record that kept the old making on
//! the disk is let go of, as it is where the Retry goes on in the Worktree that was left, so that no window after this one is offered a making that was made good in another. Only that record is: the
//! Worktree that was left, its branch and what a person put in it stay, and so does a record that is another making's. A Retry that is refused before it made a Worktree changes nothing of what was
//! kept, and the card still says where the record is, so that the next Retry, or Cancel, lets go of it. The repositories are the test's own and so is the hook (a few lines of `sh` that count their
//! runs and fail); git is the real git, and nothing else is started.

use super::git_resume::{branches, failing_project, first_press, runs as hook_runs, stopped, worktrees};
use super::halt::worktree_of;
use super::recover::{records, soon};
use super::*;
use crate::worktree::halt::held::{Found, Held, Kind, Step, found_in};

/// A person works in the Worktree that was left, as they would in a terminal of theirs, and the cause of the stop is mended: the hook is gone. Their commit.
#[cfg(unix)]
fn work_in(app: &Path, left: &Path) -> String {
    std::fs::write(left.join("mine.txt"), "mine\n").expect("a file");
    git(left, &["add", "."]);
    git(left, &["commit", "-q", "-m", "mine"]);
    std::fs::remove_file(app.join(".git/hooks/post-checkout")).expect("the hook was there");
    git(left, &["rev-parse", "HEAD"])
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_retry_that_makes_the_next_worktree_lets_go_of_the_record_of_the_one_that_was_left_and_touches_nothing_of_it(cx: &mut TestAppContext) {
    let Some((dir, app, record, tasks)) = failing_project("moved-record") else { return };
    let before = branches(&app);
    let scene = scene(cx, 131, &app, &tasks);
    let Some(_) = first_press(cx, &scene, 131, "moved-record") else { return };
    let left = worktree_of(&app);
    assert_eq!(records(&app), 1, "the making that git stopped is kept with the Worktree that it left");
    let mine = work_in(&app, &left);

    ask(cx, &scene, 131, IsolationChoice::Retry);
    let (pane, folder) = front(cx, &scene);
    assert_ne!(pane, 131, "the Thread went on in a Worktree");
    assert_eq!(folder.as_deref().and_then(|folder| folder.file_name()).and_then(|name| name.to_str()), Some("fix-the-build-2"), "in the next one, not in the one that is theirs now");
    assert!(soon(|| records(&app) == 0), "the making went well in another Worktree, so nobody holds it and no window after this one is offered it");
    // What is theirs is as they left it: nothing was removed, written over or made again in its place.
    assert_eq!((worktrees(&app), branches(&app).len()), (3, before.len() + 2), "the one that was left stays, and one was made beside it: {:?}", branches(&app));
    assert_eq!(git(&app, &["rev-parse", "cursio/fix-the-build"]), mine, "their commit is where it was");
    assert!(left.join("mine.txt").is_file() && git(&left, &["symbolic-ref", "--short", "HEAD"]) == "cursio/fix-the-build", "and their Worktree is as they left it");
    assert_eq!(hook_runs(&record), 1, "the hook was mended, and was not run in the one that was left");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_record_that_is_another_makings_stays_where_a_retry_makes_the_next_worktree(cx: &mut TestAppContext) {
    let Some((dir, app, _record, tasks)) = failing_project("moved-other") else { return };
    let scene = scene(cx, 132, &app, &tasks);
    let Some(_) = first_press(cx, &scene, 132, "moved-other") else { return };
    let left = worktree_of(&app);
    // Another making has written its own record in git's folder for the Worktree that was left, after a step of its setup failed there.
    let found = found_in(&app).into_iter().next().expect("the record of the making that git stopped");
    let step = Step { stage: "setup".to_string(), command: "true".to_string(), why: "exited with code 1".to_string(), log: String::new() };
    let other = Held { kind: Kind::Setup, steps: vec![step], ..found.held.clone() };
    other.store(&found.admin).expect("git's folder takes the record");
    let theirs = vec![Found { admin: found.admin.clone(), held: other }];
    assert_eq!(found_in(&app), theirs, "the premise: it is kept as it was written");
    work_in(&app, &left);

    ask(cx, &scene, 132, IsolationChoice::Retry);
    let (pane, folder) = front(cx, &scene);
    assert!(pane != 132 && folder.is_some(), "the Thread went on in the next Worktree: {pane} {folder:?}");
    assert_eq!(found_in(&app), theirs, "the record of the other making is where it was, and as it was written");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Makes the folder writable again when the test ends, however it ends, so that what is under it can be removed.
#[cfg(unix)]
struct Writable(PathBuf);

#[cfg(unix)]
impl Drop for Writable {
    fn drop(&mut self) {
        let _ = crate::os_fs::set_mode(&self.0, 0o755);
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_retry_that_is_refused_before_it_makes_a_worktree_keeps_the_record_and_the_next_one_that_goes_well_leaves_none(cx: &mut TestAppContext) {
    let Some((dir, app, _record, tasks)) = failing_project("moved-refused") else { return };
    let scene = scene(cx, 133, &app, &tasks);
    let Some(_) = first_press(cx, &scene, 133, "moved-refused") else { return };
    let left = worktree_of(&app);
    let kept = found_in(&app);
    assert_eq!(kept.len(), 1, "the making that git stopped is kept with the Worktree that it left");
    work_in(&app, &left);

    // The folder for the next Worktree cannot be written to, so that git refuses to make it. Where that is not so (a system that lets a folder be written to all the same) there is nothing to refuse.
    let _writable = Writable(tasks.clone());
    if crate::os_fs::set_mode(&tasks, 0o555).is_err() || std::fs::create_dir(tasks.join("probe")).is_ok() {
        println!("SKIPPED: moved-refused: a folder that is not writable can be written to here");
        let _ = crate::os_fs::set_mode(&tasks, 0o755);
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }

    ask(cx, &scene, 133, IsolationChoice::Retry);
    let halt = stopped(cx, &scene, 133).expect("the making is still held after the Retry was refused");
    assert!(halt.retry && halt.failed && !halt.busy, "Retry is offered again: {halt:?}");
    assert_eq!(front(cx, &scene), (133, Some(app.clone())), "the Thread did not move");
    assert_eq!(found_in(&app), kept, "nothing was made to carry the making on, so its record stands as it was kept");

    // The folder can be written to again: the Retry that comes makes the next Worktree, and the making is done, so no record of it is left.
    crate::os_fs::set_mode(&tasks, 0o755).expect("the folder can be written to again");
    ask(cx, &scene, 133, IsolationChoice::Retry);
    let (pane, folder) = front(cx, &scene);
    assert_ne!(pane, 133, "the Thread went on in a Worktree");
    assert!(folder.as_deref().is_some_and(|folder| folder != left.as_path()), "in another one than the one that is theirs now: {folder:?}");
    assert!(soon(|| records(&app) == 0), "the making went well, so nobody holds it and no window after this one is offered it");
    assert!(left.join("mine.txt").is_file(), "and what a person put in the Worktree that was left is where it was");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_card_that_holds_no_worktree_says_where_the_record_stands_and_one_that_holds_one_keeps_its_own_place() {
    let dir = world("moved-card");
    let app = repo(&dir.join("app"));
    let project = crate::worktree::look(&app).expect("git looks at the repository");
    let main = app.display().to_string();
    let held = Held {
        version: 1,
        kind: Kind::Git,
        head: "2222222".to_string(),
        name: "fix".to_string(),
        branch: "cursio/fix".to_string(),
        path: dir.join("tasks/fix").display().to_string(),
        top: main.clone(),
        main,
        problem: "the post-checkout hook exited with code 1".to_string(),
        ..Held::default()
    };
    let (there, elsewhere) = (dir.join("admin"), dir.join("other"));
    type Card = crate::workspace::isolation::halt::Stopped;
    assert_eq!(Card::new("git said no", None).keeping(Some(there.clone())).admin(), Some(there.as_path()), "a Retry that was refused made no Worktree, and the card says where the record stands");
    assert_eq!(Card::new("git said no", None).keeping(None).admin(), None, "a making that was never kept has no place for a record");
    let left = held.leftover(&there, &project);
    assert_eq!(Card::new("git said no", Some(left)).keeping(Some(elsewhere)).admin(), Some(there.as_path()), "a card that holds a Worktree keeps the place of that Worktree's record");
    let _ = std::fs::remove_dir_all(&dir);
}
