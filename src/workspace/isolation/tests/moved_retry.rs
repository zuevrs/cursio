//! A Retry that found the Worktree that git left not as it was left, and made the next one, which went well (`isolation.rs`, `worktree::halt::forget_moved`): the record that kept the old making on
//! the disk is let go of, as it is where the Retry goes on in the Worktree that was left, so that no window after this one is offered a making that was made good in another. Only that record is: the
//! Worktree that was left, its branch and what a person put in it stay, and so does a record that is another making's. A Retry that is refused before it made a Worktree changes nothing of what was
//! kept, and the card still says where the record is, so that Cancel lets go of it and the next Retry carries it on: it is let go of only where a Retry makes a Worktree that goes well
//! (`worktree::halt::forget_kept`), and not where that Retry is refused or cancelled in its turn. A Cancel that comes while a Retry runs does the same (`isolation_failed`, the handler that the
//! job answers to): the record of the earlier attempt stands, the card is gone, the Worktree that was left and what a person put in it are as they were, and the next window, or the next look of a
//! Thread that holds the words, is offered the making again. A Cancel is pressed after the Retry began and before its job ran, or the scheduler is stepped by hand to the point where the job is over and
//! the window has not been told, and the Cancel is pressed there: no step waits for a time to pass. The repositories are the test's own and so is the hook (a few lines of `sh` that count their runs
//! and fail); git is the real git, and nothing else is started.

use super::git_resume::{branches, failing_project, first_press, runs as hook_runs, stopped, worktrees};
use super::halt::worktree_of;
use super::recover::{begin_again, records, soon, write};
use super::*;
use crate::worktree::halt::held::{Found, Held, Kind, Step, found_in};

/// A person commits in the Worktree that was left, as they would in a terminal of theirs. Their commit.
#[cfg(unix)]
fn commit_in(left: &Path) -> String {
    std::fs::write(left.join("mine.txt"), "mine\n").expect("a file");
    git(left, &["add", "."]);
    git(left, &["commit", "-q", "-m", "mine"]);
    git(left, &["rev-parse", "HEAD"])
}

/// A person works in the Worktree that was left, as they would in a terminal of theirs, and the cause of the stop is mended: the hook is gone. Their commit.
#[cfg(unix)]
fn work_in(app: &Path, left: &Path) -> String {
    let mine = commit_in(left);
    std::fs::remove_file(app.join(".git/hooks/post-checkout")).expect("the hook was there");
    mine
}

/// What the window says in its line from now on, as it is told.
#[cfg(unix)]
fn told_by(cx: &mut TestAppContext, scene: &Scene) -> std::rc::Rc<std::cell::RefCell<Vec<String>>> {
    let told = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = told.clone();
    cx.update(|cx| {
        cx.subscribe(&scene.2, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                sink.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    told
}

/// A press that is told to the window and lets nothing run after it: the job that a Retry began waits where it is.
#[cfg(unix)]
fn press(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, choice: IsolationChoice) {
    let (_, handle, workspace) = scene;
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.isolation_choose(pane, choice, window, cx))).expect("the window is open");
}

/// A Retry and a Cancel in one breath: the Retry has begun its job and the job has not run, so the Cancel is the first thing that it meets. Then what the window had in hand runs.
#[cfg(unix)]
fn retry_then_cancel(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    let (_, handle, workspace) = scene;
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.isolation_choose(pane, IsolationChoice::Retry, window, cx);
                let running = ws.isolation_for(pane).and_then(|said| said.making).expect("the Retry is under way");
                assert!(!running.stopping && running.halt.is_none(), "nothing is held, the job runs: {running:?}");
                ws.isolation_choose(pane, IsolationChoice::Cancel, window, cx);
                let stopping = ws.isolation_for(pane).and_then(|said| said.making).expect("still waiting for the job");
                assert!(stopping.stopping, "the Cancel waits for the job to meet it: {stopping:?}");
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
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

/// The folder that holds the Worktrees of this project cannot be written to, so that git refuses to make the next one in it: it is the folder of the Worktree that was left, which is the next one's place as
/// well (the folder of the tasks holds only that folder, and writes into it are still made). It is made writable again when the guard is dropped, however the test ends. Where a folder that is not
/// writable can be written to all the same (a system that lets it be) there is nothing to refuse: the test is skipped, and the world of the test is removed.
#[cfg(unix)]
fn deny_writes(world: &Path, left: &Path, test: &str) -> Option<Writable> {
    let holder = left.parent().expect("the folder that holds the Worktree").to_path_buf();
    let guard = Writable(holder.clone());
    if crate::os_fs::set_mode(&holder, 0o555).is_err() || std::fs::create_dir(holder.join("probe")).is_ok() {
        println!("SKIPPED: {test}: a folder that is not writable can be written to here");
        drop(guard);
        let _ = std::fs::remove_dir_all(world);
        return None;
    }
    Some(guard)
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_retry_that_is_refused_before_it_makes_a_worktree_keeps_the_record_and_the_next_one_that_goes_well_leaves_none(cx: &mut TestAppContext) {
    let Some((dir, app, _record, tasks)) = failing_project("moved-refused") else { return };
    let before = branches(&app);
    let scene = scene(cx, 133, &app, &tasks);
    let Some(_) = first_press(cx, &scene, 133, "moved-refused") else { return };
    let left = worktree_of(&app);
    let kept = found_in(&app);
    assert_eq!(kept.len(), 1, "the making that git stopped is kept with the Worktree that it left");
    work_in(&app, &left);

    let Some(_writable) = deny_writes(&dir, &left, "moved-refused") else { return };
    let holder = left.parent().expect("the folder that holds the Worktree").to_path_buf();

    ask(cx, &scene, 133, IsolationChoice::Retry);
    let halt = stopped(cx, &scene, 133).expect("the making is still held after the Retry was refused");
    assert!(halt.retry && halt.failed && !halt.busy, "Retry is offered again: {halt:?}");
    assert_eq!(front(cx, &scene), (133, Some(app.clone())), "the Thread did not move");
    assert_eq!(found_in(&app), kept, "nothing was made to carry the making on, so its record stands as it was kept");
    assert_eq!((worktrees(&app), branches(&app).len()), (2, before.len() + 1), "no second Worktree was made, and the branch that was made for it is taken away again: {:?}", branches(&app));
    assert!(!holder.join("fix-the-build-2").exists() && !app.join(".git/worktrees/fix-the-build-2").exists(), "no folder and no registration of a second Worktree is left");
    assert!(left.join("mine.txt").is_file(), "and what a person put in the Worktree that was left is where it was");

    // The folder can be written to again: the Retry that comes makes the next Worktree, and the making is done, so no record of it is left.
    crate::os_fs::set_mode(&holder, 0o755).expect("the folder can be written to again");
    ask(cx, &scene, 133, IsolationChoice::Retry);
    let (pane, folder) = front(cx, &scene);
    assert_ne!(pane, 133, "the Thread went on in a Worktree");
    assert_eq!(folder.as_deref().and_then(|folder| folder.file_name()).and_then(|name| name.to_str()), Some("fix-the-build-2"), "in the next one, not in the one that is theirs now: {folder:?}");
    assert!(soon(|| records(&app) == 0), "the making went well, so nobody holds it and no window after this one is offered it");
    assert_eq!((worktrees(&app), branches(&app).len()), (3, before.len() + 2), "the one that was left stays, and one was made beside it: {:?}", branches(&app));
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
    // The Retry that comes carries a record on only where the card holds nothing but that record: not for a Worktree that it goes on in, and not once something else was chosen.
    let mut carrying = Card::new("git said no", None).keeping(Some(there.clone()));
    assert!(carrying.carried(), "the card holds the record of an earlier attempt and no Worktree");
    carrying.forget_leftover();
    assert!(!carrying.carried(), "what was chosen after it is not carried on from");
    assert!(!Card::new("git said no", None).keeping(None).carried(), "there is no record to carry");
    let left = held.leftover(&there, &project);
    assert!(!Card::new("git said no", Some(left)).carried(), "a card that holds a Worktree goes on in it, and carries no record apart from it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_cancel_pressed_while_a_retry_goes_on_in_the_worktree_that_was_left_keeps_its_record_and_the_next_window_goes_on_in_it(cx: &mut TestAppContext) {
    let Some((dir, app, record, tasks)) = failing_project("cancel-resume") else { return };
    let before = branches(&app);
    let first = scene(cx, 151, &app, &tasks);
    let Some(_) = first_press(cx, &first, 151, "cancel-resume") else { return };
    let (left, room) = (worktree_of(&app), git(&app, &["rev-parse", "feature/room"]));
    let kept = found_in(&app);
    assert_eq!(kept.len(), 1, "the making that git stopped is kept with the Worktree that it left");
    // A person has put a file in the Worktree that was left and has not committed it: the Worktree stands as it was left all the same.
    std::fs::write(left.join("mine.txt"), "mine\n").expect("a file");
    let told = told_by(cx, &first);

    retry_then_cancel(cx, &first, 151);
    assert!(!told.borrow().is_empty(), "the person is told that it stopped, in the line of the window");
    assert!(chip(cx, &first, 151).is_some_and(|said| said.making.is_none()), "the Thread is back in its field, and no card holds the making");
    assert_eq!(front(cx, &first), (151, Some(app.clone())), "the Thread did not move");
    assert_eq!(found_in(&app), kept, "the record of the earlier attempt stands as it was kept");
    assert_eq!((worktrees(&app), branches(&app).len(), hook_runs(&record)), (2, before.len() + 1, 1), "no second Worktree, no second branch and no second run of the hook: {:?}", branches(&app));
    assert_eq!(std::fs::read_to_string(left.join("mine.txt")).ok().as_deref(), Some("mine\n"), "what the person put in the Worktree is where it was");
    assert_eq!(git(&left, &["rev-parse", "HEAD"]), room, "and the Worktree is on the commit that was chosen");

    // A window that is opened after the Cancel, in the same run of the program, has a Thread that holds the words of the first message: the making is held for it again, and finding it makes nothing.
    drop(first);
    let second = scene(cx, 152, &app, &tasks);
    write(cx, &second, 152, "fix the build");
    ask(cx, &second, 152, IsolationChoice::Look);
    let halt = stopped(cx, &second, 152).expect("the making that was kept is held again, for the Thread that holds its words");
    assert!(halt.retry && halt.failed && halt.refused.is_none() && !halt.busy, "{halt:?}");
    assert_eq!((worktrees(&app), hook_runs(&record), front(cx, &second).0), (2, 1, 152), "finding it made nothing, ran no hook and did not move the Thread");

    // Retry goes on in the Worktree that was left, which is the right one: no second Worktree and no second branch, and the hook that failed is not run again.
    ask(cx, &second, 152, IsolationChoice::Retry);
    let (pane, folder) = front(cx, &second);
    assert_ne!(pane, 152, "the Thread went on in a pane of its own");
    assert_eq!(folder.as_deref(), Some(left.as_path()), "in the Worktree that git made");
    assert_eq!((worktrees(&app), branches(&app).len(), hook_runs(&record)), (2, before.len() + 1, 1), "no second Worktree, no second branch and no second run of the hook");
    assert_eq!(std::fs::read_to_string(left.join("mine.txt")).ok().as_deref(), Some("mine\n"), "and what the person put in it is still there");
    assert!(soon(|| records(&app) == 0), "nobody holds the making now, and its record is gone");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_cancel_pressed_while_a_retry_would_make_the_next_worktree_makes_none_and_keeps_the_record_and_the_commit_of_the_person(cx: &mut TestAppContext) {
    let Some((dir, app, record, tasks)) = failing_project("cancel-moved") else { return };
    let before = branches(&app);
    let first = scene(cx, 161, &app, &tasks);
    let Some(_) = first_press(cx, &first, 161, "cancel-moved") else { return };
    let left = worktree_of(&app);
    let kept = found_in(&app);
    assert_eq!(kept.len(), 1, "the making that git stopped is kept with the Worktree that it left");
    let mine = work_in(&app, &left);
    let told = told_by(cx, &first);

    retry_then_cancel(cx, &first, 161);
    assert!(!told.borrow().is_empty(), "the person is told that it stopped, in the line of the window");
    assert!(chip(cx, &first, 161).is_some_and(|said| said.making.is_none()), "the Thread is back in its field, and no card holds the making");
    assert_eq!(front(cx, &first), (161, Some(app.clone())), "the Thread did not move");
    assert_eq!(found_in(&app), kept, "the record of the earlier attempt stands as it was kept");
    assert_eq!((worktrees(&app), branches(&app).len(), hook_runs(&record)), (2, before.len() + 1, 1), "the Retry was stopped before git was asked, so no Worktree and no branch was made: {:?}", branches(&app));
    assert_eq!(git(&app, &["rev-parse", "cursio/fix-the-build"]), mine, "their commit is where it was");
    assert!(left.join("mine.txt").is_file(), "and so is their Worktree");

    // The program is begun again: the earlier attempt is held for the Thread that holds its words, and it is refused, as the Worktree is theirs now. Nothing is made in its place.
    let second = begin_again(cx, first, &app, &tasks, 162, "", "fix the build");
    let halt = stopped(cx, &second, 162).expect("the earlier attempt is held again, for the Thread that holds its words");
    assert!(!halt.retry && halt.refused.is_some(), "Retry is not offered where it would make another Worktree in the place of the one that is theirs: {halt:?}");
    assert_eq!((worktrees(&app), branches(&app).len(), front(cx, &second).0), (2, before.len() + 1, 162), "finding it made nothing");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_cancel_that_comes_after_git_stopped_on_the_next_worktree_lets_go_of_its_record_and_keeps_the_earlier_one(cx: &mut TestAppContext) {
    let Some((dir, app, record, tasks)) = failing_project("cancel-late") else { return };
    let before = branches(&app);
    let first = scene(cx, 171, &app, &tasks);
    let Some(_) = first_press(cx, &first, 171, "cancel-late") else { return };
    let left = worktree_of(&app);
    let kept = found_in(&app);
    assert_eq!(kept.len(), 1, "the making that git stopped is kept with the Worktree that it left");
    // A person commits in the Worktree that was left, and has a file there that is not committed. The cause of the stop is not mended, so git stops on the next Worktree as well.
    let mine = commit_in(&left);
    std::fs::write(left.join("draft.txt"), "draft\n").expect("a file");
    let told = told_by(cx, &first);

    // The Retry begins, and the scheduler is stepped by hand until its job is over: git has made the next Worktree and stopped on the hook there, and the window has not been told. The record that the
    // job kept for it stands beside the earlier one, and the earlier one is still there, which it would not be had the window heard (the Retry replaces it).
    press(cx, &first, 171, IsolationChoice::Retry);
    for _ in 0..200 {
        if hook_runs(&record) > 1 {
            break;
        }
        cx.executor().tick();
    }
    assert_eq!(hook_runs(&record), 2, "git ran the hook of the next Worktree, and stopped on it");
    assert_eq!(found_in(&app).len(), 2, "the job kept a record of its own, beside the earlier one");

    // The Cancel comes now, to a Retry whose job is over.
    press(cx, &first, 171, IsolationChoice::Cancel);
    cx.run_until_parked();
    assert!(!told.borrow().is_empty(), "the person is told that it stopped, in the line of the window");
    assert!(chip(cx, &first, 171).is_some_and(|said| said.making.is_none()), "the Thread is back in its field, and no card holds the making");
    assert_eq!(front(cx, &first), (171, Some(app.clone())), "the Thread did not move");
    assert_eq!(found_in(&app), kept, "the record that the job kept for the Retry is let go of, and the earlier one stands as it was kept");
    assert_eq!((worktrees(&app), branches(&app).len()), (3, before.len() + 2), "what git made is kept, and nothing is removed: {:?}", branches(&app));
    assert_eq!(git(&app, &["rev-parse", "cursio/fix-the-build"]), mine, "their commit is where it was");
    assert_eq!(std::fs::read_to_string(left.join("draft.txt")).ok().as_deref(), Some("draft\n"), "and what they have not committed is where it was");

    // The program is begun again: the earlier attempt is held for the Thread that holds its words, and refused as the Worktree is theirs. The Worktree that git made last has no record to be offered.
    let second = begin_again(cx, first, &app, &tasks, 172, "", "fix the build");
    let halt = stopped(cx, &second, 172).expect("the earlier attempt is held again, for the Thread that holds its words");
    assert!(!halt.retry && halt.refused.is_some(), "Retry is not offered where it would make another Worktree in the place of the one that is theirs: {halt:?}");
    assert_eq!((worktrees(&app), branches(&app).len(), hook_runs(&record), front(cx, &second).0), (3, before.len() + 2, 2, 172), "finding it made nothing and ran no hook");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_retry_pressed_again_after_a_refused_one_is_refused_or_cancelled_in_its_turn_and_keeps_the_record_of_the_earlier_attempt(cx: &mut TestAppContext) {
    let Some((dir, app, _record, tasks)) = failing_project("moved-again") else { return };
    let before = branches(&app);
    let first = scene(cx, 181, &app, &tasks);
    let Some(_) = first_press(cx, &first, 181, "moved-again") else { return };
    let left = worktree_of(&app);
    let kept = found_in(&app);
    assert_eq!(kept.len(), 1, "the making that git stopped is kept with the Worktree that it left");
    let mine = work_in(&app, &left);
    let Some(writable) = deny_writes(&dir, &left, "moved-again") else { return };

    // The Retry is refused, and so is the one that is pressed after it: the card carries the record of the earlier attempt through both, and does not let go of it when Retry is pressed again.
    for _ in 0..2 {
        ask(cx, &first, 181, IsolationChoice::Retry);
        let halt = stopped(cx, &first, 181).expect("the making is still held after the Retry was refused");
        assert!(halt.retry && halt.failed && !halt.busy, "Retry is offered again: {halt:?}");
        assert_eq!(found_in(&app), kept, "nothing was made to carry the making on, so its record stands as it was kept");
    }

    // The next Retry is cancelled before its job ran: nothing is made, and the record is still the one that was kept.
    let told = told_by(cx, &first);
    retry_then_cancel(cx, &first, 181);
    assert!(!told.borrow().is_empty(), "the person is told that it stopped, in the line of the window");
    assert!(chip(cx, &first, 181).is_some_and(|said| said.making.is_none()), "the Thread is back in its field, and no card holds the making");
    assert_eq!(front(cx, &first), (181, Some(app.clone())), "the Thread did not move");
    assert_eq!(found_in(&app), kept, "the record of the earlier attempt stands as it was kept, through the Retry that was pressed again and cancelled");
    assert_eq!((worktrees(&app), branches(&app).len()), (2, before.len() + 1), "no Worktree was made, and the branch that was made for a refused one is taken away again: {:?}", branches(&app));
    assert_eq!(git(&app, &["rev-parse", "cursio/fix-the-build"]), mine, "their commit is where it was");
    assert!(left.join("mine.txt").is_file(), "and so is their Worktree");

    // The program is begun again: the earlier attempt is held for the Thread that holds its words, and refused, as the Worktree is theirs now.
    let second = begin_again(cx, first, &app, &tasks, 182, "", "fix the build");
    let halt = stopped(cx, &second, 182).expect("the earlier attempt is held again, for the Thread that holds its words");
    assert!(!halt.retry && halt.refused.is_some(), "Retry is not offered where it would make another Worktree in the place of the one that is theirs: {halt:?}");
    assert_eq!((worktrees(&app), branches(&app).len(), front(cx, &second).0), (2, before.len() + 1, 182), "finding it made nothing");
    drop(writable);
    let _ = std::fs::remove_dir_all(&dir);
}
