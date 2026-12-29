//! A new task fills the submodules of its project (`b216`). `git worktree add` leaves the folder of each submodule empty, so a task of a
//! project that has some began with nothing in them, and a build or a test that read one failed for a reason that was none of the task's.
//! The library in these tests is a folder of the test's own, which git clones over its `file` transport; git refuses that for a submodule
//! unless it is told (`protocol.file.allow`), and production must never loosen what git decides there, so the code under test is told by
//! `TEST_FILE_TRANSPORT` and by nothing else.

use super::*;
use crate::testkit::scratch::Scratch;

/// A git of the test's own: none of the settings of whoever runs the tests, an identity and no hooks. `local` lets the `file` transport
/// through, for the test's own commands that clone a submodule from a folder.
fn git(dir: &Path, args: &[&str], local: bool) -> String {
    let mut command = Command::new(disk::git().expect("git"));
    crate::testkit::git::hermetic(&mut command).arg("-C").arg(dir).args([
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.com",
        "-c",
        "init.defaultBranch=main",
        "-c",
        "core.hooksPath=/dev/null",
    ]);
    if local {
        command.args(["-c", "protocol.file.allow=always"]);
    }
    let said = command.args(args).output().expect("git runs");
    assert!(said.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

/// A library, a repository of one file, and a project, `app`, that has it as its submodule `vendor/lib`; both are committed. Gives the project.
fn project_with_submodule(base: &Path) -> PathBuf {
    let (lib, app) = (base.join("lib"), base.join("app"));
    for folder in [&lib, &app] {
        fs::create_dir_all(folder).unwrap();
        git(folder, &["init", "-q"], false);
    }
    fs::write(lib.join("lib.txt"), "the library\n").unwrap();
    git(&lib, &["add", "."], false);
    git(&lib, &["commit", "-q", "-m", "the library"], false);
    fs::write(app.join("app.txt"), "the app\n").unwrap();
    git(&app, &["add", "."], false);
    git(&app, &["commit", "-q", "-m", "the app"], false);
    git(&app, &["submodule", "add", "-q", &lib.display().to_string(), "vendor/lib"], true);
    git(&app, &["commit", "-q", "-m", "add the submodule"], false);
    crate::os_fs::canonical(&app).unwrap()
}

/// Lets the code under test use the `file` transport until it is dropped.
struct LocalTransport;

impl LocalTransport {
    fn allow() -> LocalTransport {
        TEST_FILE_TRANSPORT.with(|on| on.set(true));
        LocalTransport
    }
}

impl Drop for LocalTransport {
    fn drop(&mut self) {
        TEST_FILE_TRANSPORT.with(|on| on.set(false));
    }
}

/// A task, as the window's New Task makes it: the worktree and the files that go to it (the setup is none).
fn made_in(app: &Path, name: &str) -> Result<Made, String> {
    let project = look(app)?;
    make_files(&plan(&project, name, None, &Options::default())?)
}

#[test]
fn a_new_task_has_the_files_of_the_submodules_of_its_project_and_none_of_it_is_a_change() {
    let base = Scratch::new("submodule-fill");
    let app = project_with_submodule(base.create());
    let _local = LocalTransport::allow();
    let made = made_in(&app, "fix").expect("the task is made");
    // A machine whose git has `core.autocrlf` writes the file with the line end that the person's own files have: it is the file that is looked at.
    assert_eq!(
        fs::read_to_string(made.path.join("vendor/lib/lib.txt")).ok().map(|text| text.replace("\r\n", "\n")).as_deref(),
        Some("the library\n"),
        "the folder of the submodule is not empty: `git worktree add` leaves it so, and the task has to fill it"
    );
    assert!(made.notes.is_empty(), "nothing went wrong, so nothing is said: {:?}", made.notes);
    let looked = archive(&app, &made.path, Mode::Check).expect("the task is looked at");
    assert_eq!(looked.state.changed, 0, "filling the submodules is no change of the task's: {:?}", looked.state.files);
}

#[test]
fn a_submodule_that_cannot_be_fetched_never_stops_the_task_and_a_note_says_why_in_one_line() {
    let base = Scratch::new("submodule-gone");
    let app = project_with_submodule(base.create());
    // The library is gone from where the project says it is (git's default would refuse its folder as a transport as well).
    fs::remove_dir_all(base.path().join("lib")).unwrap();
    let made = made_in(&app, "fix").expect("a submodule that is not there does not stop the task");
    assert!(made.path.join("app.txt").is_file(), "the task is made, with the project's own files");
    assert!(fs::read_dir(made.path.join("vendor/lib")).expect("the folder is there").next().is_none(), "and the submodule's folder stays empty");
    let [note] = &made.notes[..] else { panic!("one note for the submodules: {:?}", made.notes) };
    assert!(note.starts_with("the submodules are left empty: "), "the note says what became of them and then why: {note}");
    assert!(!note.contains('\n') && !note.contains("Cloning into"), "in one line, with the cause and not the line of a clone that began: {note}");
}

#[test]
fn a_task_with_filled_submodules_is_archived_by_the_plain_button_unless_something_in_one_of_them_changed() {
    let base = Scratch::new("submodule-archive");
    let app = project_with_submodule(base.create());
    let _local = LocalTransport::allow();
    let made = made_in(&app, "fix").expect("the task is made");
    let library = made.path.join("vendor/lib");
    // A file that is not committed in a submodule is a change of the task's, and is not taken away for nothing.
    fs::write(library.join("notes.txt"), "mine\n").unwrap();
    let kept = archive(&app, &made.path, Mode::Remove).expect("the task is looked at");
    assert!(!kept.removed && kept.kept.as_deref().is_some_and(|why| why.contains("1 file with changes")), "{kept:?}");
    assert!(made.path.exists(), "nothing was taken away");
    fs::remove_file(library.join("notes.txt")).unwrap();
    // Nothing is its own now. Git refuses a worktree that has submodules whether it is clean or not, and that is not the answer of the question.
    let done = archive(&app, &made.path, Mode::Remove).expect("the task is archived");
    assert!(done.removed && done.kept.is_none(), "{done:?}");
    assert!(!made.path.exists(), "the folder is gone");
}

#[test]
fn a_folder_with_no_gitmodules_costs_no_call_of_git_and_a_stop_that_was_asked_leaves_the_submodules_alone() {
    let base = Scratch::new("submodule-nothing");
    // Not a repository at all: a git that was asked would say so, and the answer would be a note.
    let folder = base.create().to_path_buf();
    assert_eq!(fill_submodules(&folder, &Stop::default()), None, "no .gitmodules, no call of git");
    fs::write(folder.join(".gitmodules"), "[submodule \"x\"]\n\tpath = x\n\turl = ../x\n").unwrap();
    let stop = Stop::default();
    stop.ask();
    assert_eq!(fill_submodules(&folder, &stop), None, "a stop that was asked is not waited past: nothing is begun");
    let asked = fill_submodules(&folder, &Stop::default());
    assert!(
        asked.is_some_and(|note| note.starts_with("the submodules are left empty: ")),
        "the same folder with nobody stopping it is given to git, which says that it is no repository: so the two answers before were no call"
    );
}

#[test]
fn a_task_with_submodules_is_not_forced_on_a_look_older_than_the_command_that_runs_before_it_goes() {
    let base = Scratch::new("submodule-late");
    let app = project_with_submodule(base.create());
    let _local = LocalTransport::allow();
    // A shell that reads nothing of whoever runs the tests.
    #[cfg(unix)]
    TEST_SHELL.with(|shell| *shell.borrow_mut() = Some(PathBuf::from("/bin/sh")));
    // Git refuses a worktree that has submodules whatever it holds, so `--force` is how it is asked there, and that is no leave to take what the command wrote after the look.
    for (name, mode) in [("plain", Mode::Remove), ("merged", Mode::Merged)] {
        let made = made_in(&app, name).expect("the task is made");
        let done = archive_with(&app, &made.path, mode, Some("echo x > work.txt")).expect("the task is looked at");
        assert!(!done.removed && done.kept.is_some(), "{name}: a file that came after the look is work that would be lost: {done:?}");
        assert!(made.path.join("work.txt").is_file(), "{name}: what the command wrote is still there");
    }
    // The command wrote nothing in the folder: the look made again right before git is asked finds nothing, and the task goes as it did.
    let calm = made_in(&app, "calm").expect("the task is made");
    let done = archive_with(&app, &calm.path, Mode::Remove, Some("echo told")).expect("the task is archived");
    assert!(done.removed && done.kept.is_none() && !calm.path.exists(), "{done:?}");
}
