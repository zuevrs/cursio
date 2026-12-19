//! A making that is held keeps a record in git's folder for its Worktree, so that a window that is opened after the one that held it finds the same making and the same folder (`halt::held`): what is
//! kept and how, what is read back and what is not, which records a project gives, what stands of the Worktree and what has moved, and that a Worktree that is not as it was held is never gone on in
//! or made afresh in its place. Real git in repositories of the test's own and a setup that is a line of `sh`; no agent, no network. A test that finds no git, or a git that does not stop on a hook
//! that fails, says SKIPPED.

use super::halt::held::{self, Held, Kind, Message, Step, checked_in, found_in};
use super::halt::{Drift, Seal, Stage, Stand, resume, same_registration, stand_as};
use super::halt_tests::{failed_once, with_setup};
use super::leftover_tests::left_whole;
use super::own_command_tests::{a_task, git_ok, project};
use super::*;
use crate::testkit::scratch::Scratch;
use std::time::Duration;

/// The first message of a Thread that was pressed, as it stood in the field with the blanks the person left in front of it.
fn said() -> Message {
    Message { said: "fix the build".to_string(), raw: "  fix the build".to_string(), files: vec!["notes.md".to_string()] }
}

/// A Worktree called `name` whose setup failed once, and the record that is kept of it in git's folder for it, as the job of the window keeps it.
fn held_once(project: &mut Project, scratch: &Scratch, name: &str, message: &Message) -> (Plan, Made, Seal, Held) {
    let (planned, made, sealed) = failed_once(project, &scratch.path().join(format!("{name}.txt")), name);
    let held = Held::after_steps(&planned, &made, &sealed.head, message, Duration::from_secs(3));
    held.store(&sealed.admin).expect("git's folder for the Worktree takes the record");
    (planned, made, sealed, held)
}

/// A record that names what it has to, kept where a test says.
fn plain() -> Held {
    Held {
        version: 1,
        kind: Kind::Setup,
        name: "fix".to_string(),
        branch: "cursio/fix".to_string(),
        path: "/work/app-worktrees/fix".to_string(),
        main: "/work/app".to_string(),
        top: "/work/app".to_string(),
        head: "abc123".to_string(),
        ..Held::default()
    }
}

#[test]
fn a_held_making_is_kept_privately_in_gits_folder_read_back_whole_and_goes_with_the_worktree() {
    let Some((scratch, mut app)) = project("held-keep") else { return };
    let (_planned, made, sealed, held) = held_once(&mut app, &scratch, "fix", &said());
    assert!(!sealed.admin.as_os_str().is_empty() && sealed.admin.is_dir(), "git has a folder of its own for the Worktree: {}", sealed.admin.display());
    assert_eq!(held.kind, Kind::Setup);
    // Whole: what was kept comes back as it was, the first message and its files with it.
    assert_eq!(Held::read(&sealed.admin), Some(held.clone()));
    assert_eq!((held.said.as_str(), held.raw.as_str(), held.files.as_slice()), ("fix the build", "  fix the build", ["notes.md".to_string()].as_slice()));
    assert_eq!((held.name.as_str(), held.branch.as_str(), held.head.as_str()), ("fix", made.branch.as_str(), sealed.head.as_str()));
    assert_eq!(held.steps.len(), 1);
    assert_eq!((held.steps[0].stage(), held.steps[0].command.as_str()), (Some(Stage::Setup), sealed.command.as_str()));
    assert_eq!(held.steps[0].log(), match &made.setup { Setup::Failed { log, .. } => log.clone(), other => panic!("the setup was to fail: {other:?}") });
    // Private to the person, and no file of the Worktree: git sees nothing new in it.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(held::file_in(&sealed.admin)).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "only the person reads it");
    }
    assert_eq!(git_ok(&made.path, &["status", "--porcelain"]), "", "the record is not among the files of the Worktree");
    // It goes with the Worktree when git takes the Worktree away.
    git_ok(&app.main, &["worktree", "remove", "--force", &made.path.to_string_lossy()]);
    assert_eq!(Held::read(&sealed.admin), None);
}

#[test]
fn a_file_that_is_no_record_this_reads_is_none_and_a_folder_that_is_not_named_holds_none() {
    let scratch = Scratch::new("held-read");
    let admin = scratch.create().to_path_buf();
    let file = held::file_in(&admin);
    let good = plain();
    good.store(&admin).expect("a folder of the test's own takes it");
    assert_eq!(Held::read(&admin), Some(good.clone()), "a record that names what it has to is read");
    let wrong = |text: String| {
        fs::write(&file, text).unwrap();
        assert_eq!(Held::read(&admin), None);
    };
    wrong(String::new());
    wrong("this is { not toml".to_string());
    wrong(toml::to_string(&Held { version: 2, ..good.clone() }).unwrap());
    wrong(toml::to_string(&Held { name: String::new(), ..good.clone() }).unwrap());
    wrong(toml::to_string(&Held { path: String::new(), ..good.clone() }).unwrap());
    wrong(toml::to_string(&Held { head: String::new(), ..good.clone() }).unwrap());
    wrong(toml::to_string(&Held { steps: vec![Step { stage: "git".to_string(), ..Step::default() }], ..good.clone() }).unwrap());
    // A file that is larger than anything written here is not read at all.
    fs::write(&file, vec![b'a'; 9 << 20]).unwrap();
    assert_eq!(Held::read(&admin), None);
    // A folder with no name is the folder that the program is in, and holds no record of git's.
    assert_eq!(Held::read(Path::new("")), None);
    Held::forget(Path::new(""));
}

#[test]
fn a_project_gives_the_records_of_its_own_gits_folders_newest_first_and_a_folder_that_is_gone_keeps_its_record() {
    let Some((scratch, mut app)) = project("held-scan") else { return };
    let (_, one, sealed_one, mut first) = held_once(&mut app, &scratch, "one", &said());
    first.at = 100;
    first.store(&sealed_one.admin).unwrap();
    let (_, _two, sealed_two, mut second) = held_once(&mut app, &scratch, "two", &Message { raw: "other words".to_string(), ..said() });
    second.at = 200;
    second.store(&sealed_two.admin).unwrap();
    // A Worktree that holds nothing has no record to give.
    a_task(&app, "three");
    let found = found_in(&app.main);
    assert_eq!(found.iter().map(|record| record.held.name.as_str()).collect::<Vec<_>>(), ["two", "one"], "the newest first, and not the one that holds nothing");
    assert!(found.iter().all(|record| record.admin.is_dir()));
    // The records of a project are the project's: another project has none of them.
    let Some((_other_scratch, other)) = project("held-scan-other") else { return };
    assert!(found_in(&other.main).is_empty());
    // A folder that was removed by hand leaves git's folder and the record in it: the scan finds it, and what stands of it is told as the folder being gone.
    fs::remove_dir_all(&one.path).unwrap();
    let found = found_in(&app.main);
    assert_eq!(found.len(), 2, "the record of the Worktree whose folder is gone is still there");
    let gone = found.iter().find(|record| record.held.name == "one").expect("its record");
    assert_eq!(gone.held.moved_now(&gone.admin, None), Some(Drift::Folder));
}

#[test]
fn a_record_tells_what_has_moved_since_it_was_kept_and_asks_only_the_disk_and_git() {
    let Some((scratch, mut app)) = project("held-moved") else { return };
    let (_, made, sealed, held) = held_once(&mut app, &scratch, "fix", &said());
    let admin = sealed.admin.clone();
    assert_eq!(held.moved_now(&admin, None), None, "it stands as it was held");

    // The line that is run is another one now, and is the same again once it is put back.
    with_setup(&mut app, "echo another");
    assert_eq!(held.moved_now(&admin, None), Some(Drift::Setup));
    with_setup(&mut app, &sealed.command);
    assert_eq!(held.moved_now(&admin, None), None);

    // Another branch in the folder.
    git_ok(&made.path, &["switch", "-q", "-c", "elsewhere"]);
    assert_eq!(held.moved_now(&admin, None), Some(Drift::Branch));
    git_ok(&made.path, &["switch", "-q", &made.branch]);
    assert_eq!(held.moved_now(&admin, None), None);

    // Another Worktree in the place of this one: git still lists the folder, on the branch of the task and at its commit, so only the folder's own registration tells.
    let (_, other) = a_task(&app, "other");
    let own = fs::read_to_string(made.path.join(".git")).unwrap();
    fs::write(made.path.join(".git"), format!("gitdir: {}\n", git_dir_of(&other.path).unwrap().display())).unwrap();
    assert_eq!(held.moved_now(&admin, None), Some(Drift::Identity));
    fs::write(made.path.join(".git"), own).unwrap();
    assert_eq!(held.moved_now(&admin, None), None, "put back, it stands again");

    // Another commit in the folder.
    git_ok(&made.path, &["-c", "commit.gpgsign=false", "commit", "-q", "--allow-empty", "-m", "moved on"]);
    assert_eq!(held.moved_now(&admin, None), Some(Drift::Revision));
    git_ok(&made.path, &["reset", "-q", "--hard", &sealed.head]);
    assert_eq!(held.moved_now(&admin, None), None);

    // The folder is gone: nothing is made in its place, and git's folder with the record is left as it is.
    fs::remove_dir_all(&made.path).unwrap();
    assert_eq!(held.moved_now(&admin, None), Some(Drift::Folder));
    assert!(Held::read(&admin).is_some(), "asking changed nothing");
}

#[test]
fn a_step_that_ran_again_changes_the_record_to_what_it_came_to_and_a_record_that_was_never_kept_is_not_made() {
    let Some((scratch, mut app)) = project("held-after-retry") else { return };
    let (_, _made, sealed, held) = held_once(&mut app, &scratch, "fix", &said());
    let admin = sealed.admin.clone();
    let (command, log) = (held.steps[0].command.clone(), held.steps[0].log());
    // It failed again, and said something else: the record says that now.
    Held::after_retry(&admin, Stage::Setup, &Setup::Failed { command: command.clone(), why: "exited with code 2".to_string(), log: log.clone() }, Duration::from_secs(9));
    let now = Held::read(&admin).expect("still kept");
    assert_eq!((now.steps.len(), now.steps[0].why.as_str(), now.after_ms), (1, "exited with code 2", 9000));
    // Stopped by the person: the step is as it was.
    Held::after_retry(&admin, Stage::Setup, &Setup::Stopped { command: command.clone(), log: log.clone() }, Duration::from_secs(1));
    assert_eq!(Held::read(&admin), Some(now), "a step that was stopped changes nothing");
    // It ended well: it is not among the steps that did not.
    Held::after_retry(&admin, Stage::Setup, &Setup::Done { command: command.clone(), log: log.clone() }, Duration::from_secs(2));
    assert!(Held::read(&admin).expect("kept for the Thread to go on").steps.is_empty());
    // Where nothing is kept, nothing is written.
    Held::forget(&admin);
    Held::after_retry(&admin, Stage::Setup, &Setup::Done { command, log }, Duration::ZERO);
    assert!(Held::read(&admin).is_none() && !held::file_in(&admin).exists());
}

#[test]
fn only_the_records_of_the_words_that_are_asked_for_are_checked_and_each_says_what_stands() {
    let Some((scratch, mut app)) = project("held-checked") else { return };
    held_once(&mut app, &scratch, "one", &Message { raw: "first words".to_string(), ..said() });
    held_once(&mut app, &scratch, "two", &Message { raw: "second words".to_string(), ..said() });
    // The blanks round the words are no part of them.
    let got = checked_in(&app.main, &["  second words \n".to_string()], None);
    assert_eq!(got.len(), 1);
    assert_eq!((got[0].found.held.name.as_str(), got[0].moved, got[0].said.len()), ("two", None, 1), "one record, standing as it was held, with the end of what its step said");
    // The line of the project is the second Worktree's now, so the first is told as having moved.
    let got = checked_in(&app.main, &["first words".to_string()], None);
    assert_eq!((got.len(), got[0].moved), (1, Some(Drift::Setup)));
    assert!(checked_in(&app.main, &["words that no record holds".to_string()], None).is_empty());
    assert!(checked_in(&app.main, &[], None).is_empty(), "no Thread holds any words: nothing is checked");
}

#[test]
fn a_making_that_git_stopped_on_is_kept_as_the_whole_worktree_it_left_and_is_gone_on_in_where_it_stands() {
    let Some((_scratch, app, _record, planned, unmade)) = left_whole("held-left") else { return };
    let left = unmade.left.expect("git made the Worktree whole before it stopped");
    let held = Held::after_git(&left, &unmade.why, &said(), Duration::from_secs(1));
    assert_eq!(held.kind, Kind::Git);
    held.store(left.admin()).expect("git's folder for the Worktree takes it");
    let again = Held::read(left.admin()).expect("kept");
    assert_eq!((again.problem.as_str(), again.head.as_str(), again.steps.len()), (unmade.why.as_str(), held.head.as_str(), 0));
    assert_eq!(again.moved_now(left.admin(), None), None, "whole, on its branch and its commit, with no mark of a task on it");

    // A Retry for the record goes on in the Worktree where it stands, as a Retry for the Worktree itself does: it is marked as a task, and the record is let go of by whoever holds it.
    let strict = again.leftover(left.admin(), &app);
    let made = resume(&strict, &Stop::default()).expect("the folder stands as it was left").expect("and is gone on in");
    assert_eq!(made.branch, planned.branch);
    assert_eq!(list(&app.main).unwrap().len(), 2, "no second Worktree");
    Held::forget_at(&made.path);
    assert_eq!(Held::read(left.admin()), None);
}

#[test]
fn a_making_that_git_stopped_on_is_not_gone_on_in_where_somebody_marked_it_and_a_record_makes_none_in_its_place() {
    let Some((_scratch, app, _record, _planned, unmade)) = left_whole("held-left-marked") else { return };
    let left = unmade.left.expect("git made the Worktree whole before it stopped");
    let held = Held::after_git(&left, &unmade.why, &said(), Duration::from_secs(1));
    held.store(left.admin()).unwrap();
    // Another making has marked it as its own task since.
    mark(&left.plan).expect("a mark");
    assert_eq!(held.moved_now(left.admin(), None), Some(Drift::Identity), "it is no leftover any more");
    // The Retry that a window makes for a Worktree that it knows from its own making goes on to make another one, as it always did ...
    assert!(resume(&left, &Stop::default()).is_none(), "a Worktree that is marked is no leftover");
    // ... and the one for a record that was found again does not: it says that the Worktree is not as it was left, and makes nothing in its place.
    let strict = held.leftover(left.admin(), &app);
    let Some(Err(refused)) = resume(&strict, &Stop::default()) else { panic!("a record that was found again makes no other Worktree") };
    assert!(refused.left.is_none() && !refused.why.is_empty(), "{refused:?}");
    assert_eq!(list(&app.main).unwrap().len(), 2, "nothing was made, and nothing was removed");
}

#[test]
fn a_folder_stands_whole_as_a_worktree_only_where_gits_folder_for_it_names_it_back() {
    let Some((scratch, app)) = project("held-stand") else { return };
    let (_, one) = a_task(&app, "one");
    let (_, two) = a_task(&app, "two");
    let (admin_one, admin_two) = (git_dir_of(&one.path).unwrap(), git_dir_of(&two.path).unwrap());
    assert!(matches!(stand_as(&app.main, &one.path, &one.branch, &admin_one), Stand::Whole { .. }), "the Worktree that git's folder is for");
    // Git's folder for another Worktree is no folder of this one, though this one is on its branch and at its commit.
    let Stand::Partial { why } = stand_as(&app.main, &one.path, &one.branch, &admin_two) else { panic!("another Worktree's folder is not this one's") };
    assert!(why.contains("not the Worktree that was made"), "{why}");
    // Where no folder of git's is named, nothing is asked of it.
    assert!(matches!(stand_as(&app.main, &one.path, &one.branch, Path::new("")), Stand::Whole { .. }));
    // A copy of the folder names git's folder as the folder does, but git's folder names the folder and not the copy.
    let copy = scratch.path().join("copy");
    let copied = std::process::Command::new("cp").arg("-R").arg(&one.path).arg(&copy).status().expect("cp runs");
    assert!(copied.success() && copy.join(".git").is_file(), "a copy of the folder");
    assert!(same_registration(&admin_one, &one.path) && !same_registration(&admin_one, &copy), "only the folder that git's folder names back is the Worktree");
}
