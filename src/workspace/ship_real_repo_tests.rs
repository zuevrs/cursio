//! The three verbs of the Changes panel (Stage all, Commit, Push) on a real folder with git in it, in the two ways they are reached: asked of `cursio git` (what
//! `ship::ask` runs for every button, `gitops::answer`), and pressed as buttons of the window, by the names that the scripts know them by (`ship-stage-all`,
//! `ship-commit`, and `ship-push` in the menu behind `ship-more`), the panel reading the folder itself. The files are the ones that Windows makes hard for a program that
//! was written for a Unix: one with CRLF line ends (edited, and a new one), one with a blank and Cyrillic letters in its name, one that was deleted, one that was renamed;
//! and both ways git has of reading line ends (`core.autocrlf` off, which is the person's here, and on, which Git for Windows sets for everybody else).
//!
//! The project and the remote it is pushed to are folders of the test's own, under its scratch folder: the remote is a bare repository beside the project, and no
//! network is asked. Git reads nothing of the person who runs the tests where the test sets the folder up and where it looks at the folder (`hermetic`); the
//! panel and `cursio git` run the git of the person, so what they depend on (who commits, line ends, hooks, signing) is told in the config of the project itself, which
//! the person's own settings do not override. No agent, no `gh`.

use super::*;
use crate::gitops::{Kind, Status};
use crate::testkit::scratch::Scratch;
#[cfg(feature = "offscreen")]
use crate::workspace::door_tests::{quiet_workspace, tab_of};
#[cfg(feature = "offscreen")]
use crate::workspace::popover_kit::{arrived, click, spots, window};
#[cfg(feature = "offscreen")]
use gpui_kit::test::TestWindowExt as _;
#[cfg(feature = "offscreen")]
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
#[cfg(feature = "offscreen")]
use std::time::Duration;

/// The files of the project: one with CRLF line ends, one that is deleted, one that is renamed (`FROM` becomes `TO`), a new one with CRLF line ends, and a new one that has
/// a blank and Cyrillic letters in its name (none of the letters has a composed and a decomposed spelling, so that a Mac says the same of it as Windows does).
const CRLF: &str = "crlf.txt";
const GONE: &str = "doomed.txt";
const FROM: &str = "old-name.txt";
const TO: &str = "new-name.txt";
const NEW_CRLF: &str = "new-crlf.txt";
const SPACED: &str = "это жук.txt";

/// What the folders of the project and of the remote beside it are called: plain letters, and what a person's own folders may be called (a blank, an ampersand, Cyrillic
/// letters, none of which has a composed and a decomposed spelling).
const PLAIN_NAMES: (&str, &str) = ("work", "remote.git");
const ODD_NAMES: (&str, &str) = ("проект & two words", "удалённый & репо.git");

/// The words of the commit: a quote, an ampersand, a percent sign and Cyrillic letters, each of which a command line of Windows treats in a way of its own.
const MESSAGE: &str = "Move the file & add \"это жук\" at 100%";

/// Runs git for the setup of a test and for its looks at the folder, reading none of the settings of whoever runs it, and says what it printed.
fn git_bytes(dir: &Path, args: &[&str]) -> Vec<u8> {
    let mut command = std::process::Command::new(crate::disk::git().expect("git is here"));
    crate::testkit::git::hermetic(&mut command);
    let ran = command
        .current_dir(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "core.quotepath=off", "--no-optional-locks"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
    ran.stdout
}

fn git(dir: &Path, args: &[&str]) -> String {
    String::from_utf8_lossy(&git_bytes(dir, args)).trim_end().to_string()
}

/// What the hook of a project that refuses every commit says why in (`Repo::refuse_commits`), in Cyrillic letters: none of them has a composed and a decomposed spelling.
const REFUSAL: &str = "коммиты сегодня закрыты: сначала почините проверку";

/// A project on `main` with a remote beside it (a bare repository, not pushed to yet), and the config of the project itself says who commits, that no hook runs and that
/// nothing is signed, and how line ends are read: `autocrlf` is the value of `core.autocrlf`.
struct Repo {
    _scratch: Scratch,
    work: PathBuf,
    remote: PathBuf,
    /// The folder that `core.hooksPath` of the project names: nothing is in it, so that no hook runs, until a test puts one there.
    hooks: PathBuf,
}

impl Repo {
    /// A project with its first commit made, the names of the two folders said: what a person's folders are called is not always plain letters.
    /// The project with its first commit, the folders of the project and of the remote beside it called `work_name` and `remote_name`: what a person's folders are called is
    /// not always plain letters.
    fn named(name: &str, autocrlf: &str, work_name: &str, remote_name: &str) -> Repo {
        let repo = Repo::empty(name, autocrlf, work_name, remote_name, Some("main"));
        let work = &repo.work;
        std::fs::write(work.join(CRLF), "one\r\ntwo\r\n").expect("a file is written");
        std::fs::write(work.join(GONE), "to be deleted\n").expect("a file is written");
        std::fs::write(work.join(FROM), "to be renamed\nit has lines enough for git to know it again\n").expect("a file is written");
        git(work, &["add", "-A"]);
        git(work, &["commit", "-q", "-m", "first"]);
        repo
    }

    /// A project that is new: `git init` and nothing more, the branch named as git names it where nothing says otherwise, with the remote beside it as above.
    fn new_project(name: &str, autocrlf: &str) -> Repo {
        Repo::empty(name, autocrlf, "work", "remote.git", None)
    }

    /// The folders of the project and of the remote with `git init` run in them, and the config of the project; the branch is `branch` where one is said.
    fn empty(name: &str, autocrlf: &str, work_name: &str, remote_name: &str, branch: Option<&str>) -> Repo {
        let scratch = Scratch::new(name);
        let root = scratch.create().to_path_buf();
        let (work, remote, hooks) = (root.join(work_name), root.join(remote_name), root.join("no hooks"));
        for folder in [&work, &remote, &hooks] {
            std::fs::create_dir_all(folder).expect("a folder is made in the scratch folder");
        }
        git(&remote, &["init", "-q", "--bare"]);
        git(&work, &["init", "-q"]);
        if let Some(branch) = branch {
            git(&remote, &["symbolic-ref", "HEAD", &format!("refs/heads/{branch}")]);
            git(&work, &["symbolic-ref", "HEAD", &format!("refs/heads/{branch}")]);
        }
        // A config file reads a backslash as the start of an escape, and git on Windows reads a path with slashes as well.
        let hooks_path = hooks.to_string_lossy().replace('\\', "/");
        for (key, value) in [("user.name", "Test"), ("user.email", "test@example.invalid"), ("commit.gpgsign", "false"), ("core.hooksPath", hooks_path.as_str()), ("core.autocrlf", autocrlf)] {
            git(&work, &["config", "--local", key, value]);
        }
        git(&work, &["remote", "add", "origin", &remote.to_string_lossy()]);
        Repo { _scratch: scratch, work, remote, hooks }
    }

    /// A hook of the project that refuses every commit and says why (`REFUSAL`): a script for the `sh` that git runs its hooks with on every system, which on Windows
    /// reads the first line of a file that has no mode to run by.
    fn refuse_commits(&self) {
        let hook = self.hooks.join("pre-commit");
        let script = format!("#!/bin/sh\necho '{REFUSAL}' >&2\nexit 1\n");
        #[cfg(unix)]
        crate::testkit::stage::executable(&hook, script);
        #[cfg(not(unix))]
        std::fs::write(&hook, script).expect("a hook is written");
    }

    /// The branch that the project is on, which is how git named it where it was not named.
    fn branch(&self) -> String {
        git(&self.work, &["symbolic-ref", "--short", "HEAD"])
    }

    /// What the person did since the first commit: edited the CRLF file, made two new files, deleted one and renamed one.
    fn change_the_files(&self) {
        std::fs::write(self.work.join(CRLF), "one\r\ntwo\r\nthree\r\n").expect("a file is written");
        std::fs::write(self.work.join(NEW_CRLF), "a\r\nb\r\n").expect("a file is written");
        std::fs::write(self.work.join(SPACED), "a beetle\n").expect("a file is written");
        std::fs::remove_file(self.work.join(GONE)).expect("a file is deleted");
        std::fs::rename(self.work.join(FROM), self.work.join(TO)).expect("a file is renamed");
    }

    /// What is staged, as git says it of the index (`git diff --cached --name-status -M`), one line for each file, in order.
    fn staged(&self) -> Vec<String> {
        let mut lines: Vec<String> = git(&self.work, &["diff", "--cached", "--name-status", "-M"]).lines().map(str::to_string).collect();
        lines.sort();
        lines
    }

    /// What the last commit changed, as git says it, in order.
    fn last_commit(&self) -> Vec<String> {
        let mut lines: Vec<String> = git(&self.work, &["diff-tree", "--no-commit-id", "--name-status", "-r", "-M", "HEAD"]).lines().map(str::to_string).collect();
        lines.sort();
        lines
    }

    /// Whether git says that nothing has changed and nothing is staged: the folder and the last commit agree, also about line ends.
    fn is_clean(&self) -> bool {
        git(&self.work, &["status", "--porcelain"]).is_empty()
    }

    fn head(&self) -> String {
        git(&self.work, &["rev-parse", "HEAD"])
    }

    /// Where the remote's `main` is, which is none before the first push.
    fn remote_main(&self) -> Option<String> {
        self.remote_tip("main")
    }

    /// Where the remote's `branch` is, which is none before the first push.
    fn remote_tip(&self, branch: &str) -> Option<String> {
        let said = git(&self.remote, &["for-each-ref", "--format=%(objectname)", &format!("refs/heads/{branch}")]);
        Some(said).filter(|said| !said.is_empty())
    }
}

/// The lines that git is expected to say of the index after Stage all: one for each file, the rename found, in order.
fn staged_lines() -> Vec<String> {
    let mut lines = vec![
        format!("M\t{CRLF}"),
        format!("D\t{GONE}"),
        format!("A\t{NEW_CRLF}"),
        format!("A\t{SPACED}"),
        format!("R100\t{FROM}\t{TO}"),
    ];
    lines.sort();
    lines
}

fn letter(kind: Option<Kind>) -> char {
    match kind {
        Some(Kind::Modified) => 'M',
        Some(Kind::Added) => 'A',
        Some(Kind::Deleted) => 'D',
        Some(Kind::Renamed) => 'R',
        Some(Kind::Copied) => 'C',
        Some(Kind::TypeChanged) => 'T',
        None => '.',
    }
}

/// What the panel (or `cursio git status`) says of each file, in a line: how the index differs, how the folder does, `?` for a new file, the name, and where a renamed
/// file was from. In the order the status gives them, which is by name.
fn shape(status: &Status) -> Vec<String> {
    status
        .files
        .iter()
        .map(|file| {
            let from = file.from.as_ref().map(|from| format!(" <- {from}")).unwrap_or_default();
            format!("{}{}{} {}{from}", letter(file.index), letter(file.worktree), if file.untracked { '?' } else { '.' }, file.path)
        })
        .collect()
}

/// What the panel says before anything is staged.
fn before() -> Vec<String> {
    [
        format!(".M. {CRLF}"),
        format!(".D. {GONE}"),
        format!("..? {NEW_CRLF}"),
        format!("..? {TO}"),
        format!(".D. {FROM}"),
        format!("..? {SPACED}"),
    ]
    .to_vec()
}

/// What it says once everything is staged.
fn after_staging() -> Vec<String> {
    [format!("M.. {CRLF}"), format!("D.. {GONE}"), format!("A.. {NEW_CRLF}"), format!("R.. {TO} <- {FROM}"), format!("A.. {SPACED}")].to_vec()
}

/// What the person's git is asked, as the panel asks it, and said back as the struct.
fn status_of(value: &serde_json::Value) -> Status {
    field::<Status>(value, "status").expect("the answer holds the status")
}

/// The line ends of the CRLF file, in the folder and in the commit: where git reads them as they are, both are CRLF; where it normalises them, the commit has LF and the
/// folder is as the person left it.
fn line_ends_are_kept_as_the_setting_says(repo: &Repo, autocrlf: &str) {
    let folder = std::fs::read(repo.work.join(CRLF)).expect("the file is there");
    assert_eq!(folder, b"one\r\ntwo\r\nthree\r\n", "the file in the folder is as the person left it, whatever git did");
    let blob = git_bytes(&repo.work, &["cat-file", "blob", &format!("HEAD:{CRLF}")]);
    let wanted: &[u8] = if autocrlf == "true" { b"one\ntwo\nthree\n" } else { b"one\r\ntwo\r\nthree\r\n" };
    assert_eq!(blob, wanted, "core.autocrlf={autocrlf}: what the commit holds of the file");
}

#[test]
fn the_buttons_name_the_verbs_of_cursio_git_that_these_tests_ask() {
    assert_eq!(Do::StageAll.words(), ["stage", "--all"]);
    assert_eq!(Do::Commit { message: MESSAGE.into(), amend: false }.words(), ["commit", "-m", MESSAGE]);
    assert_eq!(Do::Push { first: true }.words(), ["push", "--set-upstream"]);
    assert_eq!(Do::Push { first: false }.words(), ["push"]);
}

/// The three verbs asked of `cursio git` for the project, one after another, as the buttons ask them; what each said and what git says of the folder after it.
fn the_verbs_through_cursio_git(autocrlf: &str, (work_name, remote_name): (&str, &str)) {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let repo = Repo::named(&format!("real-repo-cli-{autocrlf}"), autocrlf, work_name, remote_name);
    repo.change_the_files();
    let root = repo.work.clone();
    let ask = |what: &Do| ask(&Place::Here, &root, what).unwrap_or_else(|error| panic!("`cursio git {:?}` came back with an error: {error:?}", what.words()));

    // The first look: the files as git says them.
    assert_eq!(shape(&status_of(&ask(&Do::Status))), before(), "core.autocrlf={autocrlf}: what changed");

    // Stage all.
    let staged = ask(&Do::StageAll);
    assert_eq!(shape(&status_of(&staged)), after_staging(), "core.autocrlf={autocrlf}: what Stage all says is staged");
    assert_eq!(repo.staged(), staged_lines(), "core.autocrlf={autocrlf}: what git says is in the index after Stage all");

    // Commit, with the words that a command line has trouble with.
    let committed = ask(&Do::Commit { message: MESSAGE.to_string(), amend: false });
    assert_eq!(field::<String>(&committed, "oid"), Some(repo.head()), "the answer names the commit that HEAD is at");
    assert_eq!(git(&repo.work, &["log", "-1", "--format=%B"]), MESSAGE, "the message came whole");
    assert_eq!(repo.last_commit(), staged_lines(), "core.autocrlf={autocrlf}: the commit holds what was staged");
    assert!(repo.is_clean(), "core.autocrlf={autocrlf}: nothing is left to commit, and the line ends make no change that git sees");
    assert_eq!(shape(&status_of(&ask(&Do::Status))), Vec::<String>::new(), "core.autocrlf={autocrlf}: what `cursio git status` says of the folder after the commit: nothing changed");
    line_ends_are_kept_as_the_setting_says(&repo, autocrlf);

    // The first Push sets what the branch follows, in the bare repository beside the project.
    assert_eq!(repo.remote_main(), None, "nothing was pushed yet");
    let pushed = ask(&Do::Push { first: true });
    let said = field::<gitops::Pushed>(&pushed, "pushed").expect("the answer says what was pushed");
    assert_eq!((said.remote.as_str(), said.branch.as_str(), said.up_to_date), ("origin", "main", false), "{said:?}");
    assert_eq!(repo.remote_main(), Some(repo.head()), "the remote has the commit");
    assert_eq!(git(&repo.work, &["rev-parse", "--abbrev-ref", "main@{upstream}"]), "origin/main", "the first push made the branch follow it");

    // Another change, and the same three verbs again, with Push as it is once the branch follows something.
    std::fs::write(repo.work.join(SPACED), "a beetle\nand another\n").expect("a file is written");
    let staged = ask(&Do::StageAll);
    assert_eq!(shape(&status_of(&staged)), [format!("M.. {SPACED}")]);
    ask(&Do::Commit { message: "Say more of the beetle".to_string(), amend: false });
    let pushed = ask(&Do::Push { first: false });
    assert!(!field::<gitops::Pushed>(&pushed, "pushed").expect("it says what was pushed").up_to_date);
    assert_eq!(repo.remote_main(), Some(repo.head()));
    let again = ask(&Do::Push { first: false });
    assert!(field::<gitops::Pushed>(&again, "pushed").expect("it says what was pushed").up_to_date, "a push of nothing new says so");
}

#[test]
fn stage_all_commit_and_push_asked_of_cursio_git_on_crlf_a_blank_and_cyrillic_a_deleted_and_a_renamed_file_where_git_keeps_line_ends() {
    the_verbs_through_cursio_git("false", PLAIN_NAMES);
}

#[test]
fn stage_all_commit_and_push_asked_of_cursio_git_on_the_same_files_where_git_makes_line_ends_lf_in_the_commit() {
    the_verbs_through_cursio_git("true", PLAIN_NAMES);
}

#[test]
fn stage_all_commit_and_push_asked_of_cursio_git_in_a_project_and_a_remote_named_with_a_blank_an_ampersand_and_cyrillic_letters() {
    the_verbs_through_cursio_git("false", ODD_NAMES);
}

/// A window with the Changes panel open on `root`, which it reads itself: a pane that is a Thread in the folder, and the panel at the right over it. Nothing of what git
/// says is put there.
#[cfg(feature = "offscreen")]
fn panel_on(cx: &mut TestAppContext, root: &Path) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let root = root.to_path_buf();
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        let terminal = ws.panes[&1].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[crate::chat::Event::Reset, crate::chat::Event::Hello { who: "Stand-in".into(), cwd: root.display().to_string(), ready: true, session: None }],
                cx,
            );
        });
        ws.files.following = ws.current_directory(cx);
        ws.files.tree = Some(files::Tree::far(root.clone()));
        ws.files.open = true;
        ws.files.card.view = card::View::Changes;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1320.0), gpui_kit::px(836.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, view)
}

#[cfg(feature = "offscreen")]
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::widgets::advance_clock(Duration::from_millis(600));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// What the panel says in words (`ship_describe`), which is what a script reads of it.
#[cfg(feature = "offscreen")]
fn described(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    view.read_with(cx, |ws, cx| {
        let mut out = String::new();
        ws.ship_describe(&mut out, cx);
        out
    })
}

/// Frames are drawn, and what was asked of git between them comes back, until the panel is as `done` says. The failure says what the panel says.
#[cfg(feature = "offscreen")]
fn until(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, what: &str, done: impl Fn(&Workspace, &gpui_kit::App) -> bool) {
    for _ in 0..40 {
        if view.read_with(cx, |ws, cx| done(ws, cx)) {
            return;
        }
        settle(cx, handle);
    }
    panic!("the panel did not come to {what}; it says:\n{}", described(cx, view));
}

#[cfg(feature = "offscreen")]
fn shown(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<String> {
    view.read_with(cx, |ws, _| ws.files.card.ship.read.as_ref().map(|read| shape(&read.status)).unwrap_or_default())
}

/// The panel's three buttons pressed in turn, as a person does, on the project; what each did to the folder is what git says.
#[cfg(feature = "offscreen")]
fn the_verbs_through_the_buttons(cx: &mut TestAppContext, autocrlf: &str, (work_name, remote_name): (&str, &str)) {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let repo = Repo::named(&format!("real-repo-buttons-{autocrlf}"), autocrlf, work_name, remote_name);
    repo.change_the_files();
    let (_guard, handle, view) = panel_on(cx, &repo.work);
    until(cx, handle, &view, "the files that git says have changed", |ws, _| ws.files.card.ship.read.as_ref().is_some_and(|read| read.status.files.len() == 6));
    assert_eq!(shown(cx, &view), before(), "core.autocrlf={autocrlf}: what the panel reads of the folder");
    println!("AFTER THE READ core.autocrlf={autocrlf}:\n{}", described(cx, &view));
    let drawn = spots(cx, handle, "ship-");
    assert!(drawn.contains_key("ship-stage-all"), "the button is drawn: {:?}", drawn.keys().collect::<Vec<_>>());

    // Stage all.
    click(cx, handle, "ship-", "ship-stage-all");
    until(cx, handle, &view, "everything staged", |ws, _| ws.files.card.ship.busy.is_none() && ws.files.card.ship.staged() == 5);
    assert_eq!(repo.staged(), staged_lines(), "core.autocrlf={autocrlf}: what git says is in the index after the button");
    assert_eq!(shown(cx, &view), after_staging(), "core.autocrlf={autocrlf}: what the panel says after it");
    view.read_with(cx, |ws, _| assert!(ws.files.card.ship.problem.is_none(), "no problem is told"));
    println!("AFTER STAGE ALL core.autocrlf={autocrlf}:\n{}", described(cx, &view));

    // Commit: the words go in the box, and the button is on.
    let message = view.read_with(cx, |ws, _| ws.files.card.ship.message.clone().expect("the commit box is made"));
    cx.update_window(handle, |_, window, cx| message.update(cx, |message, cx| message.set_value(MESSAGE.to_string(), window, cx))).expect("the window is open");
    until(cx, handle, &view, "a commit that is ready", |ws, cx| ws.ship_blocked(cx).is_none());
    click(cx, handle, "ship-", "ship-commit");
    until(cx, handle, &view, "the commit done", |ws, _| ws.files.card.ship.busy.is_none() && ws.files.card.ship.read.as_ref().is_some_and(|read| read.status.files.is_empty()));
    assert_eq!(git(&repo.work, &["log", "-1", "--format=%B"]), MESSAGE, "the message came whole from the box");
    assert_eq!(repo.last_commit(), staged_lines(), "core.autocrlf={autocrlf}: the commit holds what was staged");
    assert!(repo.is_clean(), "core.autocrlf={autocrlf}: nothing is left to commit");
    line_ends_are_kept_as_the_setting_says(&repo, autocrlf);
    view.read_with(cx, |ws, cx| {
        assert!(ws.files.card.ship.problem.is_none(), "no problem is told");
        assert_eq!(ws.ship_text(cx), "", "the box is empty again");
    });
    println!("AFTER COMMIT core.autocrlf={autocrlf}:\n{}", described(cx, &view));

    // Push is in the menu behind the three dots.
    assert_eq!(repo.remote_main(), None, "nothing was pushed yet");
    click(cx, handle, "ship-more", "ship-more");
    arrived(cx, handle, "ship-");
    let names = spots(cx, handle, "ship-");
    assert!(names.contains_key("ship-push"), "the menu has Push: {:?}", names.keys().collect::<Vec<_>>());
    click(cx, handle, "ship-push", "ship-push");
    until(cx, handle, &view, "the push done", |ws, _| {
        ws.files.card.ship.busy.is_none() && ws.files.card.ship.read.as_ref().is_some_and(|read| read.status.branch.upstream.as_deref() == Some("origin/main"))
    });
    assert_eq!(repo.remote_main(), Some(repo.head()), "the remote has the commit");
    assert_eq!(git(&repo.work, &["rev-parse", "--abbrev-ref", "main@{upstream}"]), "origin/main", "the first push made the branch follow it");
    let said = described(cx, &view);
    println!("AFTER PUSH core.autocrlf={autocrlf}:\n{said}");
    assert!(said.contains("ship note: Pushed main to origin, and it follows it now"), "the panel says what the push did:\n{said}");
    assert!(!said.contains("ship problem:"), "{said}");
    view.read_with(cx, |ws, _| {
        let row = push_row(&ws.files.card.ship.read.as_ref().expect("the panel has read the folder").status.branch);
        assert_eq!(row.block, Some("Nothing new to push: it is up to date"), "a second push has nothing to send, and Push says so");
    });
}

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn the_buttons_stage_commit_and_push_a_real_project_on_crlf_a_blank_and_cyrillic_a_deleted_and_a_renamed_file_where_git_keeps_line_ends(cx: &mut TestAppContext) {
    the_verbs_through_the_buttons(cx, "false", PLAIN_NAMES);
}

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn the_buttons_do_the_same_where_git_makes_line_ends_lf_in_the_commit(cx: &mut TestAppContext) {
    the_verbs_through_the_buttons(cx, "true", PLAIN_NAMES);
}

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn the_buttons_do_the_same_in_a_project_and_a_remote_named_with_a_blank_an_ampersand_and_cyrillic_letters(cx: &mut TestAppContext) {
    the_verbs_through_the_buttons(cx, "false", ODD_NAMES);
}

/// What a person who has just run `git init` has in the folder: a file with CRLF line ends and one with a blank and Cyrillic letters in its name. Nothing is committed.
fn write_the_new_files(repo: &Repo) {
    std::fs::write(repo.work.join(CRLF), "one\r\ntwo\r\n").expect("a file is written");
    std::fs::write(repo.work.join(SPACED), "a beetle\n").expect("a file is written");
}

#[test]
fn the_verbs_asked_of_cursio_git_in_a_project_that_has_no_commit_yet_make_its_first_commit_and_push_it_where_git_named_the_branch() {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let repo = Repo::new_project("real-repo-cli-new", "true");
    write_the_new_files(&repo);
    let (root, branch) = (repo.work.clone(), repo.branch());
    let ask = |what: &Do| ask(&Place::Here, &root, what).unwrap_or_else(|error| panic!("`cursio git {:?}` came back with an error: {error:?}", what.words()));
    let first = status_of(&ask(&Do::Status));
    assert!(first.branch.oid.is_none(), "there is no commit yet: {first:?}");
    assert_eq!(first.branch.name.as_deref(), Some(branch.as_str()), "the branch is the one git made");
    assert_eq!(shape(&first), [format!("..? {CRLF}"), format!("..? {SPACED}")]);
    assert_eq!(shape(&status_of(&ask(&Do::StageAll))), [format!("A.. {CRLF}"), format!("A.. {SPACED}")]);
    let committed = ask(&Do::Commit { message: MESSAGE.to_string(), amend: false });
    assert_eq!(field::<String>(&committed, "oid"), Some(repo.head()), "the answer names the commit that HEAD is at");
    assert_eq!(git(&repo.work, &["log", "-1", "--format=%B"]), MESSAGE, "the message came whole");
    assert_eq!(git(&repo.work, &["rev-list", "--parents", "-n", "1", "HEAD"]), repo.head(), "the first commit has no parent");
    assert!(repo.is_clean(), "nothing is left to commit");
    assert_eq!(repo.remote_tip(&branch), None, "nothing was pushed yet");
    let pushed = field::<gitops::Pushed>(&ask(&Do::Push { first: true }), "pushed").expect("the answer says what was pushed");
    assert_eq!((pushed.remote.as_str(), pushed.branch.as_str(), pushed.up_to_date), ("origin", branch.as_str(), false), "{pushed:?}");
    assert_eq!(repo.remote_tip(&branch), Some(repo.head()), "the remote has the commit");
    assert_eq!(git(&repo.work, &["rev-parse", "--abbrev-ref", &format!("{branch}@{{upstream}}")]), format!("origin/{branch}"));
}

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn the_buttons_give_a_project_that_has_no_commit_yet_its_first_commit_and_its_first_push(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let repo = Repo::new_project("real-repo-buttons-new", "true");
    write_the_new_files(&repo);
    let branch = repo.branch();
    let (_guard, handle, view) = panel_on(cx, &repo.work);
    until(cx, handle, &view, "the two files that git says are new", |ws, _| ws.files.card.ship.read.as_ref().is_some_and(|read| read.status.files.len() == 2));
    assert_eq!(shown(cx, &view), [format!("..? {CRLF}"), format!("..? {SPACED}")], "what the panel reads of the folder");
    view.read_with(cx, |ws, _| {
        let read = ws.files.card.ship.read.as_ref().expect("the panel has read the folder");
        assert!(read.status.branch.oid.is_none(), "there is no commit yet: {:?}", read.status.branch);
    });
    println!("AFTER THE READ of a project with no commit:\n{}", described(cx, &view));

    click(cx, handle, "ship-", "ship-stage-all");
    until(cx, handle, &view, "everything staged", |ws, _| ws.files.card.ship.busy.is_none() && ws.files.card.ship.staged() == 2);
    assert_eq!(shown(cx, &view), [format!("A.. {CRLF}"), format!("A.. {SPACED}")], "what the panel says after Stage all");
    view.read_with(cx, |ws, _| assert!(ws.files.card.ship.problem.is_none(), "no problem is told"));

    let message = view.read_with(cx, |ws, _| ws.files.card.ship.message.clone().expect("the commit box is made"));
    cx.update_window(handle, |_, window, cx| message.update(cx, |message, cx| message.set_value(MESSAGE.to_string(), window, cx))).expect("the window is open");
    until(cx, handle, &view, "a commit that is ready", |ws, cx| ws.ship_blocked(cx).is_none());
    click(cx, handle, "ship-", "ship-commit");
    until(cx, handle, &view, "the first commit done", |ws, _| {
        ws.files.card.ship.busy.is_none() && ws.files.card.ship.read.as_ref().is_some_and(|read| read.status.files.is_empty() && read.status.branch.oid.is_some())
    });
    assert_eq!(git(&repo.work, &["log", "-1", "--format=%B"]), MESSAGE, "the message came whole from the box");
    assert_eq!(git(&repo.work, &["rev-list", "--parents", "-n", "1", "HEAD"]), repo.head(), "the first commit has no parent");
    assert!(repo.is_clean(), "nothing is left to commit");
    view.read_with(cx, |ws, _| assert!(ws.files.card.ship.problem.is_none(), "no problem is told"));
    println!("AFTER THE FIRST COMMIT:\n{}", described(cx, &view));

    assert_eq!(repo.remote_tip(&branch), None, "nothing was pushed yet");
    click(cx, handle, "ship-more", "ship-more");
    arrived(cx, handle, "ship-");
    let names = spots(cx, handle, "ship-");
    assert!(names.contains_key("ship-push"), "the menu has Push: {:?}", names.keys().collect::<Vec<_>>());
    click(cx, handle, "ship-push", "ship-push");
    let follows = format!("origin/{branch}");
    until(cx, handle, &view, "the first push done", |ws, _| {
        ws.files.card.ship.busy.is_none() && ws.files.card.ship.read.as_ref().is_some_and(|read| read.status.branch.upstream.as_deref() == Some(follows.as_str()))
    });
    assert_eq!(repo.remote_tip(&branch), Some(repo.head()), "the remote has the commit");
    let said = described(cx, &view);
    println!("AFTER THE FIRST PUSH:\n{said}");
    assert!(said.contains(&format!("ship note: Pushed {branch} to origin, and it follows it now")), "the panel says what the push did:\n{said}");
    assert!(!said.contains("ship problem:"), "{said}");
}

/// Stage all, and then the commit, asked of `cursio git` in a project whose hook refuses every commit and says why in Cyrillic letters (`Repo::refuse_commits`): the answer is
/// the hook's, its words come whole, nothing is committed, and what was staged is staged still.
#[test]
fn a_commit_asked_of_cursio_git_in_a_project_whose_hook_refuses_every_commit_comes_back_with_the_hooks_words_in_cyrillic_whole_and_commits_nothing() {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let repo = Repo::named("real-repo-cli-refused", "false", PLAIN_NAMES.0, PLAIN_NAMES.1);
    repo.change_the_files();
    let root = repo.work.clone();
    ask(&Place::Here, &root, &Do::StageAll).expect("Stage all is done");
    repo.refuse_commits();
    let head = repo.head();
    let refused = ask(&Place::Here, &root, &Do::Commit { message: MESSAGE.to_string(), amend: false }).expect_err("the hook refuses the commit");
    let gitops::Error::Hook { output } = &refused else { panic!("the answer is the hook's, and it is {refused:?}") };
    assert!(output.contains(REFUSAL), "the hook's words come whole: {output:?}");
    assert_eq!(repo.head(), head, "nothing was committed");
    assert_eq!(repo.staged(), staged_lines(), "what was staged is staged still");
}

/// The Commit button pressed in a project whose hook refuses every commit and says why in Cyrillic letters: the panel tells that a hook stopped the commit, in the hook's
/// words and whole; nothing is committed, what was staged is staged still, and what was written in the box stays there for the next try.
#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn the_commit_button_tells_the_words_in_cyrillic_of_a_hook_that_refuses_every_commit_and_commits_nothing(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let repo = Repo::named("real-repo-buttons-refused", "false", PLAIN_NAMES.0, PLAIN_NAMES.1);
    repo.change_the_files();
    repo.refuse_commits();
    let head = repo.head();
    let (_guard, handle, view) = panel_on(cx, &repo.work);
    until(cx, handle, &view, "the files that git says have changed", |ws, _| ws.files.card.ship.read.as_ref().is_some_and(|read| read.status.files.len() == 6));
    click(cx, handle, "ship-", "ship-stage-all");
    until(cx, handle, &view, "everything staged", |ws, _| ws.files.card.ship.busy.is_none() && ws.files.card.ship.staged() == 5);
    let message = view.read_with(cx, |ws, _| ws.files.card.ship.message.clone().expect("the commit box is made"));
    cx.update_window(handle, |_, window, cx| message.update(cx, |message, cx| message.set_value(MESSAGE.to_string(), window, cx))).expect("the window is open");
    until(cx, handle, &view, "a commit that is ready", |ws, cx| ws.ship_blocked(cx).is_none());
    click(cx, handle, "ship-", "ship-commit");
    until(cx, handle, &view, "the hook's words told", |ws, _| ws.files.card.ship.busy.is_none() && ws.files.card.ship.problem.is_some());
    let said = described(cx, &view);
    println!("AFTER THE REFUSED COMMIT:\n{said}");
    assert!(said.contains(&format!("ship problem: a git hook stopped it: {REFUSAL}")), "the panel tells that a hook stopped the commit, in the hook's words:\n{said}");
    assert!(said.contains(&format!("[output: {REFUSAL}]")), "and what the hook printed is there, whole:\n{said}");
    assert_eq!(repo.head(), head, "nothing was committed");
    assert_eq!(repo.staged(), staged_lines(), "what was staged is staged still");
    view.read_with(cx, |ws, cx| assert_eq!(ws.ship_text(cx), MESSAGE, "what was written stays in the box for the next try"));
}
