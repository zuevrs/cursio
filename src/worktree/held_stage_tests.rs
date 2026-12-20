//! A failed setup that was held, found again after a restart in the second of two projects of one name, and run again by a Retry, with the git of the test told by a stand-in (`TEST_GIT`: the
//! questions that a restart and a Retry ask of git are answered from what the test says of its repositories, and no git is ever started). The setup is a line of the computer's own shell
//! (PowerShell on Windows, `sh` elsewhere) that fails in the folder of one Worktree and leaves a line in `ran.txt` each time it runs, so that every run is counted and none can be missed. What is
//! asked is that the failed stage and what it said are shown from the record alone, that nothing runs until a Retry is pressed, that a Retry runs the stage that failed, in its own folder and with
//! its own line, and no other, that a run that is told late and a Cancel change no record but their own, that the making stays the one that was held, and that nothing of the other project is
//! made, run, written or taken away. What is refused (git says another branch, another commit, or lists only the folder of a namesake on another root; the folder was replaced) runs nothing.

use super::halt::held::{self, Held, Message, Step};
use super::halt::{Drift, OUTPUT_LINES, OUTPUT_WIDTH, Stage, drift, output_of, retry, same_place};
use super::held_roots_tests::{Tree, as_git_writes, failed_setup, project_at, ran_anywhere, root_of, snapshot, spelled, text, trees};
use super::*;
use crate::testkit::odd::Odd;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

const BRANCH: &str = "cursio/fix";
const HEAD: &str = "2222222222222222222222222222222222222222";

/// The setup of the projects: a line that leaves a line in `ran.txt` where it runs, ends well where `fixed.txt` is, and else says what is wrong and ends with 3.
fn stage() -> &'static str {
    if cfg!(windows) {
        "Add-Content -LiteralPath ran.txt -Value ran; if (Test-Path -LiteralPath fixed.txt) { exit 0 }; Write-Output install-failed; exit 3"
    } else {
        "echo ran >> ran.txt; if [ -f fixed.txt ]; then exit 0; fi; echo install-failed; exit 3"
    }
}

/// How often the setup ran in `folder`: a line of `ran.txt` for each run.
fn ran(folder: &Path) -> usize {
    fs::read_to_string(folder.join("ran.txt")).map_or(0, |said| said.lines().count())
}

/// The project says its setup in its file of settings, as a project does: a Retry runs the line that failed only where the file still says it.
fn says_setup(main: &Path, line: &str) {
    fs::create_dir_all(main.join(".cursio")).unwrap();
    fs::write(main.join(SETTINGS), format!("setup = \"{line}\"\n")).unwrap();
}

/// What the plan of the making of the task `fix` was in `tree`.
fn plan_of(tree: &Tree) -> Plan {
    Plan {
        project: project_at(&tree.main),
        name: "fix".to_string(),
        branch: BRANCH.to_string(),
        start: Start::New,
        base: "main".to_string(),
        base_commit: "1111111111111111111111111111111111111111".to_string(),
        path: tree.folder.clone(),
        cow: false,
    }
}

/// The making that the window held when the setup of `tree` ended as `first` says, as it keeps it.
fn held_after(tree: &Tree, first: &Setup) -> Held {
    let plan = plan_of(tree);
    let made = Made { path: tree.folder.clone(), branch: plan.branch.clone(), carried: Carried::default(), setup: first.clone(), own: Setup::Nothing, notes: Vec::new() };
    let message = Message { said: "fix the build".to_string(), raw: "fix the build".to_string(), files: vec!["notes.md".to_string()] };
    Held::after_steps(&plan, &made, HEAD, &message, Duration::from_secs(3))
}

/// A repository as git says it: where its first worktree is, and the Worktree of the task in it (the folder as git prints it, the branch and the commit that it is on).
struct Repo {
    main: PathBuf,
    folder: PathBuf,
    printed: String,
    branch: String,
    head: String,
}

impl Repo {
    /// The repository of `tree`, with git printing its Worktree as git does on every system: with `/` between the names.
    fn of(tree: &Tree) -> Repo {
        Repo { main: tree.main.clone(), folder: tree.folder.clone(), printed: as_git_writes(&tree.folder), branch: BRANCH.to_string(), head: HEAD.to_string() }
    }
}

/// What git says to the questions that a restart and a Retry ask: where its folder is (`rev-parse --git-common-dir`, `.git` in the first worktree), the worktrees that it lists (`worktree list
/// --porcelain -z`, the first worktree and then the Worktree of the task, each as git writes a block) and the commit that a folder is on (`rev-parse HEAD`). Every other question is refused, so that
/// a place that asks git something that the test did not think of fails here, and is not answered by a git that was started.
fn git_says(repos: &Rc<RefCell<Vec<Repo>>>) -> impl Fn(&Path, &[&str]) -> Said + 'static {
    let repos = repos.clone();
    move |dir, args| {
        let said = |out: String| Said { ok: true, out, err: String::new() };
        let refused = || Said { ok: false, out: String::new(), err: format!("fatal: the git of this test was not asked {args:?}") };
        let all = repos.borrow();
        let Some(repo) = all.iter().find(|repo| same_place(dir, &repo.main) || same_place(dir, &repo.folder)) else { return refused() };
        let in_main = same_place(dir, &repo.main);
        match args {
            ["rev-parse", "--git-common-dir"] if in_main => said(".git".to_string()),
            ["rev-parse", "HEAD"] if !in_main => said(repo.head.clone()),
            ["worktree", "list", "--porcelain", "-z"] if in_main => said(format!(
                "worktree {}\0HEAD {}\0branch refs/heads/main\0\0worktree {}\0HEAD {}\0branch refs/heads/{}\0\0",
                as_git_writes(&repo.main),
                repo.head,
                repo.printed,
                repo.head,
                repo.branch
            )),
            _ => refused(),
        }
    }
}

/// Git, as the test says it, for as long as this lives: nothing asked on this thread starts a git.
struct NoGit;

impl NoGit {
    fn says(repos: &Rc<RefCell<Vec<Repo>>>) -> NoGit {
        TEST_GIT.with(|fake| *fake.borrow_mut() = Some(Rc::new(git_says(repos))));
        NoGit
    }
}

impl Drop for NoGit {
    fn drop(&mut self) {
        TEST_GIT.with(|fake| *fake.borrow_mut() = None);
    }
}

#[test]
fn a_failed_setup_found_again_after_a_restart_in_the_second_project_runs_again_only_when_asked_and_only_in_its_own_folder() {
    // A shell that reads nothing of whoever runs the tests (a Windows one is the one the computer has).
    #[cfg(unix)]
    TEST_SHELL.with(|shell| *shell.borrow_mut() = Some(PathBuf::from("/bin/sh")));
    let odd = Odd::new("held-restart");
    let root = root_of(&odd);
    let (one, two) = trees(&root);
    let (line, stop) = (stage(), Stop::default());
    let repos = Rc::new(RefCell::new(vec![Repo::of(&one), Repo::of(&two)]));
    let _git = NoGit::says(&repos);
    for tree in [&one, &two] {
        says_setup(&tree.main, line);
    }

    // The first window: the setup of each project ran in the Worktree of its task and failed there, and the making was held, with the record in git's folder for that Worktree.
    let patience = crate::testkit::slack_for(Duration::from_secs(60));
    let mut firsts = Vec::new();
    for tree in [&one, &two] {
        let first = setup(&tree.folder, &tree.main, "fix", line, patience, &stop);
        let Setup::Failed { why, log, .. } = &first else { panic!("the setup was to fail: {first:?}") };
        assert_eq!(why, "exited with code 3");
        assert!(same_place(log, &tree.admin.join("cursio-setup.log")), "what it said is kept in git's folder for that Worktree: {}", log.display());
        held_after(tree, &first).store(&tree.admin).expect("git's folder takes the record");
        firsts.push(first);
    }
    assert_eq!((ran(&one.folder), ran(&two.folder)), (1, 1));
    let first_project = snapshot(&root.join("one"));

    // The window is closed and opened again, now on the second project: nothing is in memory, and the Thread that holds the words is asked for the record that was kept for them.
    let words = vec!["fix the build".to_string()];
    let found = held::checked_in(&two.main, &words, None);
    assert_eq!(found.len(), 1, "the record of the project that the Thread is in is the only one that is offered: {found:?}");
    let checked = &found[0];
    assert!(same_place(&checked.found.admin, &two.admin), "{}", checked.found.admin.display());
    assert_eq!(checked.moved, None, "nothing has moved: the folder, the project, the registration, the branch, the commit and the line are as they were");
    assert_eq!(checked.said, [vec!["install-failed".to_string()]], "what the stage said is shown from its log");
    let held = &checked.found.held;
    assert_eq!((held.steps.len(), held.steps[0].stage(), held.steps[0].why.as_str()), (1, Some(Stage::Setup), "exited with code 3"), "the stage that failed, and how");
    assert_eq!(held.steps[0].command, line);
    assert_eq!(held.plan_on(&project_at(&two.main)), plan_of(&two), "the making is the one that was asked for: its task, branch, base, folder and project");
    assert_eq!(held.made().setup, firsts[1], "the step that failed is told from the record as the run told it: its line, its reason and where its words are");
    assert_eq!((ran(&one.folder), ran(&two.folder)), (1, 1), "finding the record and asking git and the disk what stands ran nothing");

    // Git prints the folder with `/` between the names, and where the system does not tell a capital letter from a small one it may be spelt in either: it is the same Worktree in each.
    let seal = held.seal_of(&checked.found.admin, &held.steps[0].command);
    for (how, printed) in spelled(&two.folder) {
        repos.borrow_mut()[1].printed = as_git_writes(&printed);
        assert_eq!(drift(&seal, Stage::Setup, None), None, "git prints the folder {how}");
    }
    repos.borrow_mut()[1].printed = as_git_writes(&two.folder);
    assert_eq!((ran(&one.folder), ran(&two.folder)), (1, 1), "a look runs nothing");

    // Retry: the stage runs once more, in the folder it failed in and with the line it failed with, and fails again, for nothing was put right. The other project's folder is not run in.
    let again = retry(&seal, Stage::Setup, None, &stop).expect("nothing has moved");
    assert!(matches!(&again, Setup::Failed { command, why, .. } if command == line && why == "exited with code 3"), "{again:?}");
    Held::after_retry(&seal.admin, Stage::Setup, &again, Duration::from_secs(4));
    assert_eq!((ran(&one.folder), ran(&two.folder)), (1, 2));
    let still = Held::read(&two.admin).expect("held still");
    assert_eq!((still.steps.len(), still.after_ms), (1, 4000));
    assert_eq!(still.steps[0], held.steps[0], "the same stage, the same line, the same words");

    // The person puts it right in the folder and presses Retry again: the stage ends well, and is no more among those that failed.
    fs::write(two.folder.join("fixed.txt"), "yes\n").unwrap();
    let done = retry(&seal, Stage::Setup, None, &stop).expect("nothing has moved");
    assert!(matches!(&done, Setup::Done { command, .. } if command == line), "{done:?}");
    Held::after_retry(&seal.admin, Stage::Setup, &done, Duration::from_secs(2));
    assert_eq!((ran(&one.folder), ran(&two.folder)), (1, 3));
    let mended = Held::read(&two.admin).expect("held until the Thread goes on in the Worktree");
    assert!(mended.steps.is_empty());
    assert_eq!(Held { steps: held.steps.clone(), after_ms: held.after_ms, ..mended }, *held, "the first message, its files, the task, the branch, the base, the folders and the commit are as they were held");
    assert_eq!(output_of(&held.steps[0].log(), OUTPUT_LINES, OUTPUT_WIDTH), Vec::<String>::new(), "the stage that ended well said nothing");

    // The exit of the first run of this stage, told late (the run was slow to be heard), comes now that the stage was mended: there is no stage left to say it of, and the record stays as it is.
    let record = || fs::read(held::file_in(&two.admin)).unwrap();
    let kept = record();
    let late = Setup::Failed { command: line.to_string(), why: "exited with code 3".to_string(), log: two.admin.join("cursio-setup.log") };
    Held::after_retry(&two.admin, Stage::Setup, &late, Duration::from_secs(9));
    assert_eq!(record(), kept, "a late exit does not bring back a step that was mended");
    assert_eq!(snapshot(&root.join("one")), first_project, "nothing of the first project was made, run, written or taken away while the second was gone on with");

    // Cancel, in the second project: its record is let go of and no other, and no folder is taken away.
    let one_record = fs::read(held::file_in(&one.admin)).unwrap();
    Held::forget_at(&two.folder);
    assert_eq!(Held::read(&two.admin), None);
    assert!(held::checked_in(&two.main, &words, None).is_empty(), "a window that is opened after it finds no making to offer");
    assert_eq!(fs::read(held::file_in(&one.admin)).unwrap(), one_record, "the record of the first project is as it was");
    assert_eq!(held::checked_in(&one.main, &words, None).len(), 1, "and it is still offered to a Thread of that project");
    assert!(two.folder.join("fixed.txt").is_file() && two.folder.join("ran.txt").is_file() && two.main.is_dir(), "the Worktree and the project are kept as they were");
    assert_eq!((ran(&one.folder), ran(&two.folder)), (1, 3), "nothing ran after the Cancel");

    // The late exit of the first run of the first project is heard at last: it changes the record of that project, and only that one.
    let first_run = Setup::Failed { command: line.to_string(), why: "exited with code 3".to_string(), log: one.admin.join("cursio-setup.log") };
    let before = Held::read(&one.admin).expect("held");
    Held::after_retry(&one.admin, Stage::Setup, &first_run, Duration::from_secs(9));
    let after = Held::read(&one.admin).expect("held");
    assert_eq!(Held { after_ms: before.after_ms, ..after }, before, "what that run said is what was kept already");
    assert_eq!(Held::read(&two.admin), None, "the record that was let go of is not made again by an exit that comes after");
    assert_eq!(ran(&one.folder), 1, "the first project's setup ran once, in the first window, and no more");
}

#[test]
fn a_retry_runs_nothing_where_git_says_another_branch_or_commit_or_lists_only_a_namesake_or_the_folder_was_replaced() {
    #[cfg(unix)]
    TEST_SHELL.with(|shell| *shell.borrow_mut() = Some(PathBuf::from("/bin/sh")));
    let odd = Odd::new("held-restart-refused");
    let root = root_of(&odd);
    let (one, two) = trees(&root);
    let (line, stop) = (stage(), Stop::default());
    let repos = Rc::new(RefCell::new(vec![Repo::of(&one), Repo::of(&two)]));
    let _git = NoGit::says(&repos);
    for tree in [&one, &two] {
        says_setup(&tree.main, line);
    }
    let step = Step { stage: "setup".to_string(), command: line.to_string(), why: "exited with code 3".to_string(), log: text(&two.admin.join("cursio-setup.log")) };
    let kept = Held { head: HEAD.to_string(), steps: vec![step], ..failed_setup(&two) };
    kept.store(&two.admin).unwrap();
    let seal = kept.seal_of(&two.admin, line);
    assert_eq!(drift(&seal, Stage::Setup, None), None, "as it was, nothing is in the way");
    let before = snapshot(&root);
    let refused = |why: Drift, what: &str| {
        assert_eq!(drift(&seal, Stage::Setup, None), Some(why), "{what}");
        assert_eq!(retry(&seal, Stage::Setup, None, &stop).err(), Some(why), "{what}");
        assert!(!ran_anywhere(&root), "{what}: a step that is refused is not run, in any folder");
    };

    // Git says the Worktree is on another branch, or on another commit.
    repos.borrow_mut()[1].branch = "elsewhere".to_string();
    refused(Drift::Branch, "the branch is another");
    repos.borrow_mut()[1].branch = BRANCH.to_string();
    repos.borrow_mut()[1].head = "3333333333333333333333333333333333333333".to_string();
    refused(Drift::Revision, "the commit is another");
    repos.borrow_mut()[1].head = HEAD.to_string();

    // Git lists, for this project, only the folder of the same task of the project of the same name on another root, in whatever spelling: that is no Worktree of this project.
    for (how, printed) in spelled(&one.folder) {
        repos.borrow_mut()[1].printed = as_git_writes(&printed);
        refused(Drift::Project, &format!("git lists only the namesake, spelt {how}"));
    }
    repos.borrow_mut()[1].printed = as_git_writes(&two.folder);

    // The folder was replaced by the Worktree of the namesake: its `.git` file names the other's folder, though git still lists its place.
    let own = fs::read_to_string(two.folder.join(".git")).unwrap();
    fs::write(two.folder.join(".git"), format!("gitdir: {}\n", as_git_writes(&one.admin))).unwrap();
    refused(Drift::Identity, "the folder is another Worktree");
    fs::write(two.folder.join(".git"), own).unwrap();

    assert_eq!(drift(&seal, Stage::Setup, None), None, "put back, it may be run again");
    assert_eq!(snapshot(&root), before, "a Retry that was refused made, wrote and took away nothing");
}
