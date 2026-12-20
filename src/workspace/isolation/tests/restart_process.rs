//! A making that was held when the program that held it was killed, and the programs that are started after it (`isolation/halt.rs`, `worktree/halt/held.rs`). The tests of `recover.rs` begin a
//! window again inside one process; here every program is this test binary started again, one after the other, with the same home, on the same project, and the first is killed the moment that it
//! holds the making, with no word, as a crash ends it. What the later programs know of the making is what the first left on the disk: the record that the making kept in git's folder, and the draft
//! that its Thread kept in the state folder (a test has no state folder that outlives its program, so what the first program left in its own is given to the next as its state folder, file for
//! file). The words are typed once, into the field of the first program's Thread; every Thread after it gets them back from that draft. The step is a line of `sh` that writes where it ran to a
//! file outside the Worktree, so that how often it ran, and in which folder, is told by the disk and not by a program that ran it, and it ends well only where `ready.txt` is in the folder. Git is
//! the real git in a repository of the test's own; no agent, no network and nothing outside the test's own folder is started or read.

use super::git_resume::{branches, worktrees};
use super::halt::{held, make, worktree_of};
use super::recover::{records, soon};
use super::*;
use crate::chat_ui::IsolationHalt;
use crate::scrollsave;
use crate::testkit::child_runs::{child_command, child_folder, run_child_with};
use crate::testkit::scrollsave::use_test_draft_dir;
use crate::testkit::slack_for;
use crate::worktree::halt::held::found_in;
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

/// The first message, as the person types it into the field of the Thread of the first program.
const WORDS: &str = "fix the build";
/// The pane of the Thread, in the window of every program.
const PANE: PaneId = 81;
/// The file that the first program writes in the story's folder when its making is held.
const HELD: &str = "held.marker";
/// The folder of the story that holds what the first program left in its state folder.
const STATE: &str = "state";
/// The file that a person works on in the Worktree between two programs, and what is in it.
const MINE: &str = "mine.txt";
const WORK: &str = "what a person did in the Worktree and has not saved anywhere else";

/// The whole path of the test `name` of this file, as the test binary is asked for it.
fn path_of(name: &str) -> String {
    let (_, inside) = module_path!().split_once("::").expect("a crate's name before the path");
    format!("{inside}::{name}")
}

/// Whether the folder that the step wrote (`told`) is `folder`, as the system tells places (the temp folder of a Mac is a link).
fn same_place(told: &str, folder: &Path) -> bool {
    std::fs::canonicalize(told).ok().is_some_and(|told| Some(told) == std::fs::canonicalize(folder).ok())
}

/// Every file and folder of `from` is put in `to` as it is.
fn copy_all(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for entry in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if source.is_dir() {
            copy_all(&source, &target);
        } else {
            std::fs::copy(&source, &target).expect("a file of the state");
        }
    }
}

/// A program that is started and not waited for: it is ended when it is let go of, whatever came of the test.
struct Program(Child);

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// One project, one home and one step that fails, for the programs of a story. Each program is given the folder of the story as its own (`child_folder`), and every place is told from it.
struct Story {
    dir: PathBuf,
    app: PathBuf,
    home: PathBuf,
    record: PathBuf,
}

impl Story {
    /// The project (a repository with a commit and a setup of its own that fails until `ready.txt` is in the Worktree), the place of its tasks and a home that nothing else uses.
    fn begin(name: &str) -> Story {
        let dir = world(name);
        let app = repo(&dir.join("app"));
        let (home, record) = (dir.join("home"), dir.join("setup-runs.txt"));
        std::fs::create_dir_all(&home).expect("a home");
        std::fs::create_dir_all(app.join(".cursio")).expect("the project's folder of settings");
        let line = format!("pwd >> \"{}\"; test -f ready.txt", record.display());
        std::fs::write(app.join(crate::worktree::SETTINGS), format!("setup = '{line}'\n")).expect("the project's setup");
        Story { dir, app, home, record }
    }

    /// A program of the story, run to its end: this test binary started again for the test `role`.
    fn run(&self, role: &str) {
        run_child_with(&path_of(role), &self.dir, &self.home, &[]);
    }

    /// The first program: it makes the Worktree, its step fails, and it is killed as soon as it says that the making is held. What it left is the folder of the Worktree, which is returned.
    fn killed_holding_the_making(&self) -> PathBuf {
        let log = self.dir.join("first-program.log");
        let out = std::fs::File::create(&log).expect("a file for what the program says");
        let err = out.try_clone().expect("the same file again");
        let mut command = child_command(&path_of("program_holds_the_making_and_waits_to_be_killed"), &self.dir, &self.home, &[]);
        let mut first = Program(command.stdin(Stdio::null()).stdout(out).stderr(err).spawn().expect("the program starts"));
        let said = || std::fs::read_to_string(&log).unwrap_or_default();
        let (marker, until) = (self.dir.join(HELD), Instant::now() + slack_for(Duration::from_secs(120)));
        while !marker.exists() {
            if let Some(status) = first.0.try_wait().expect("the program can be asked") {
                panic!("the program ended ({status}) before it held the making:\n{}", said());
            }
            assert!(Instant::now() < until, "the program did not hold the making in time:\n{}", said());
            std::thread::sleep(Duration::from_millis(25));
        }
        first.0.kill().expect("the program is killed");
        let status = first.0.wait().expect("the program is waited for");
        assert_eq!(status.signal(), Some(9), "the program was killed and did not end by itself: {status}");
        let saved = std::fs::read_dir(scrollsave::drafts_folder(&self.dir.join(STATE))).map_or(0, Iterator::count);
        println!("the first program was killed (signal 9) with its making held, and left {saved} draft file(s) in its state folder");
        assert!(saved >= 1, "the first program saved the draft of its Thread before it was killed");
        worktree_of(&self.app)
    }

    /// What the disk says after `step`, from outside every program: the step ran `runs` times, each time in the folder of the Worktree that was made and nowhere else; git lists the project and that
    /// one Worktree only, and the place of the tasks holds that one folder; `kept` held makings are on the disk; and what a person works on in the Worktree is there as it was.
    fn says(&self, step: &str, folder: &Path, runs: usize, kept: usize) {
        let ran: Vec<String> = std::fs::read_to_string(&self.record).map(|text| text.lines().map(str::to_string).collect()).unwrap_or_default();
        let (listed, on_disk) = (worktrees(&self.app), records(&self.app));
        let holder = crate::worktree::holder(&self.app, Some(&self.dir.join("tasks"))).expect("a folder for the tasks of the project");
        let folders = std::fs::read_dir(holder).map_or(0, Iterator::count);
        println!("{step}: the step ran {} time(s), git lists {listed} worktrees, {folders} folder(s) in the place of the tasks, {on_disk} held making(s) on the disk", ran.len());
        assert_eq!(ran.len(), runs, "{step}: how often the step ran: {ran:?}");
        assert!(ran.iter().all(|line| same_place(line, folder)), "{step}: the step ran in the Worktree that was made and nowhere else: {ran:?} for {}", folder.display());
        assert_eq!((listed, folders, on_disk), (2, 1, kept), "{step}: Worktrees git lists, folders of tasks, held makings kept");
        assert_eq!(std::fs::read_to_string(folder.join(MINE)).ok().as_deref(), Some(WORK), "{step}: what a person did in the Worktree is there as it was");
    }

    /// What the programs left in the home that they were given, by the names of what is there: said at the end of a story so that a run says where its programs wrote.
    fn home_says(&self) {
        let mut names: Vec<String> = std::fs::read_dir(&self.home).into_iter().flatten().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        println!("the home that every program was given holds: {names:?}");
    }
}

/// The window of a program: the project at `dir/app` and the place of the tasks at `dir/tasks`.
fn window_of(cx: &mut TestAppContext, dir: &Path) -> Scene {
    scene(cx, PANE, &dir.join("app"), &dir.join("tasks"))
}

/// The words that the field of the Thread in `pane` holds.
fn field_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> String {
    cx.update(|cx| {
        let chat = scene.2.read(cx).panes[&pane].chat.clone().expect("a Thread");
        chat.read(cx).field_words(cx)
    })
}

/// The words are typed into the field of the Thread in `pane` as a person types them: the pause in the typing runs out, and the draft is on the disk of the program when this returns.
fn type_words(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, words: &str) {
    let (_, handle, workspace) = scene;
    handle
        .update(cx, |_, window, cx| {
            let chat = workspace.read(cx).panes[&pane].chat.clone().expect("a Thread");
            chat.update(cx, |chat, cx| chat.typed_apart(words, window, cx));
        })
        .expect("the window is open");
    cx.executor().advance_clock(Duration::from_secs(5));
    cx.run_until_parked();
    scrollsave::settle_drafts();
}

/// The state folder of a program that is begun after the first one was killed: what the first left in its own. It is the program's until the value is let go of.
fn state_after_the_first(dir: &Path) -> impl Sized {
    let state = use_test_draft_dir("restart-after");
    copy_all(&dir.join(STATE), state.path());
    state
}

/// The window of a program that is begun after the first one held a making, and what it tells its Thread of the making once git has looked at the folder. The Thread comes up holding
/// the words that the draft of the first program kept, and nobody types them again.
fn found(cx: &mut TestAppContext, dir: &Path) -> (Scene, Option<IsolationHalt>) {
    let scene = window_of(cx, dir);
    cx.run_until_parked();
    assert_eq!(field_of(cx, &scene, PANE), WORDS, "the Thread comes up holding the words that the draft of the first program kept");
    ask(cx, &scene, PANE, IsolationChoice::Look);
    let halt = held(cx, &scene, PANE);
    (scene, halt)
}

#[test]
fn a_making_held_by_a_killed_program_is_found_by_the_programs_after_it_and_its_step_is_run_again_once_in_the_same_folder() {
    let story = Story::begin("restart-recover");
    let folder = story.killed_holding_the_making();
    std::fs::write(folder.join(MINE), WORK).expect("a file of a person's own in the Worktree");
    let before = branches(&story.app);
    story.says("after the first program was killed", &folder, 1, 1);

    // The folder names the project's own folder of git's, as a person leaves it who has put another checkout in its place: the program that finds the making is told so and refuses every press.
    let own = std::fs::read_to_string(folder.join(".git")).expect("the file that names git's folder for the Worktree");
    std::fs::write(folder.join(".git"), format!("gitdir: {}\n", story.app.join(".git").display())).expect("a file");
    story.run("program_finds_a_folder_that_is_not_its_worktree_and_refuses_every_press");
    story.says("after a program that found another folder", &folder, 1, 1);
    std::fs::write(folder.join(".git"), own).expect("put back");

    // The person mends what failed. A program that finds the making runs nothing until Retry is pressed, and that press runs the step once; the program after it goes on.
    std::fs::write(folder.join("ready.txt"), "yes").expect("a file in the Worktree");
    story.run("program_finds_the_making_and_retries_once");
    story.says("after Retry", &folder, 2, 1);
    story.run("program_finds_nothing_left_to_run_and_goes_on_in_the_worktree");
    story.says("after Continue", &folder, 2, 0);
    assert_eq!(branches(&story.app), before, "no branch was made or taken away");
    story.home_says();
    let _ = std::fs::remove_dir_all(&story.dir);
}

#[test]
fn a_making_of_a_folder_that_is_not_its_worktree_is_let_go_of_by_a_program_after_the_kill_and_nothing_is_taken_away() {
    let story = Story::begin("restart-let-go");
    let folder = story.killed_holding_the_making();
    std::fs::write(folder.join(MINE), WORK).expect("a file of a person's own in the Worktree");
    let before = branches(&story.app);
    let named = format!("gitdir: {}\n", story.app.join(".git").display());
    std::fs::write(folder.join(".git"), &named).expect("a file");
    story.run("program_lets_go_of_a_making_whose_folder_is_not_its_worktree");
    story.says("after Cancel", &folder, 1, 0);
    assert_eq!(std::fs::read_to_string(folder.join(".git")).ok().as_deref(), Some(named.as_str()), "the folder is as the person left it: nothing was put right in it");
    // The program after it finds no making that anybody holds.
    story.run("program_finds_no_making");
    story.says("after a program that found none", &folder, 1, 0);
    assert_eq!(branches(&story.app), before, "no branch was made or taken away");
    story.home_says();
    let _ = std::fs::remove_dir_all(&story.dir);
}

/// The first program. It is not run by the test of the story but started by it, and it never ends by itself: the story kills it.
#[gpui_kit::test]
fn program_holds_the_making_and_waits_to_be_killed(cx: &mut TestAppContext) {
    let Some(dir) = child_folder() else { return };
    let state = use_test_draft_dir("restart-first");
    let scene = window_of(cx, &dir);
    type_words(cx, &scene, PANE, WORDS);
    make(cx, &scene, PANE);
    assert!(held(cx, &scene, PANE).is_some_and(|halt| halt.failed && halt.retry), "the making is held");
    // What the program leaves of its state folder is what is on the disk now; nothing is written after it. The folder is the story's from here, and the program, which is never let end, takes
    // its own away so that the kill leaves nothing behind in the temp folder.
    copy_all(state.path(), &dir.join(STATE));
    let _ = std::fs::remove_dir_all(state.path());
    std::fs::write(dir.join(HELD), "held").expect("the word that the making is held");
    std::thread::sleep(slack_for(Duration::from_secs(120)));
    panic!("nobody ended the program that holds the making");
}

#[gpui_kit::test]
fn program_finds_a_folder_that_is_not_its_worktree_and_refuses_every_press(cx: &mut TestAppContext) {
    let Some(dir) = child_folder() else { return };
    let (app, record) = (dir.join("app"), dir.join("setup-runs.txt"));
    let _state = state_after_the_first(&dir);
    let (scene, halt) = found(cx, &dir);
    let halt = halt.expect("the making is held again for the Thread that holds its words");
    assert!(halt.refused.is_some(), "the card says what has moved, before any press: {halt:?}");
    ask(cx, &scene, PANE, IsolationChoice::Retry);
    ask(cx, &scene, PANE, IsolationChoice::GoOn);
    let ran = std::fs::read_to_string(&record).map_or(0, |text| text.lines().count());
    assert_eq!((ran, worktrees(&app), records(&app), front(cx, &scene).0), (1, 2, 1, PANE), "nothing ran, nothing was made or taken away, and the Thread did not move");
    assert!(held(cx, &scene, PANE).is_some_and(|halt| halt.refused.is_some()), "and the making is still held");
}

#[gpui_kit::test]
fn program_finds_the_making_and_retries_once(cx: &mut TestAppContext) {
    let Some(dir) = child_folder() else { return };
    let (app, record) = (dir.join("app"), dir.join("setup-runs.txt"));
    let ran = || std::fs::read_to_string(&record).map_or(0, |text| text.lines().count());
    let _state = state_after_the_first(&dir);
    let (scene, halt) = found(cx, &dir);
    let halt = halt.expect("the making is held again for the Thread that holds its words");
    assert!(halt.failed && halt.retry && !halt.busy && halt.refused.is_none(), "{halt:?}");
    assert_eq!((ran(), worktrees(&app), front(cx, &scene).0), (1, 2, PANE), "finding the making ran nothing and made nothing, and the Thread waits");
    ask(cx, &scene, PANE, IsolationChoice::Retry);
    assert_eq!(ran(), 2, "the step ran once more, because Retry was pressed");
    let halt = held(cx, &scene, PANE).expect("held until the Thread is told to go on");
    assert!(!halt.failed && halt.refused.is_none(), "{halt:?}");
    assert_eq!(found_in(&app).iter().map(|record| record.held.steps.len()).collect::<Vec<_>>(), [0], "the record says that nothing is left that failed");
}

#[gpui_kit::test]
fn program_finds_nothing_left_to_run_and_goes_on_in_the_worktree(cx: &mut TestAppContext) {
    let Some(dir) = child_folder() else { return };
    let (app, record) = (dir.join("app"), dir.join("setup-runs.txt"));
    let _state = state_after_the_first(&dir);
    let (scene, halt) = found(cx, &dir);
    let halt = halt.expect("the making is held again, with nothing left that failed");
    assert!(!halt.failed && !halt.retry && halt.refused.is_none(), "nothing is left to run, and Continue is the way on: {halt:?}");
    let folder = worktree_of(&app);
    ask(cx, &scene, PANE, IsolationChoice::GoOn);
    let (pane, there) = front(cx, &scene);
    assert!(pane != PANE && there.as_deref() == Some(folder.as_path()), "the Thread went on in the Worktree that was held: {pane} {there:?}");
    assert!(soon(|| records(&app) == 0), "the record of the making is gone");
    let ran = std::fs::read_to_string(&record).map_or(0, |text| text.lines().count());
    assert_eq!((ran, worktrees(&app)), (2, 2), "nothing ran and no second Worktree was made");
    cx.update(|cx| {
        let chat = scene.2.read(cx).panes[&pane].chat.clone().expect("a Thread");
        assert_eq!(chat.read(cx).held_words(), [WORDS], "the first message is the words that were kept");
    });
}

#[gpui_kit::test]
fn program_lets_go_of_a_making_whose_folder_is_not_its_worktree(cx: &mut TestAppContext) {
    let Some(dir) = child_folder() else { return };
    let app = dir.join("app");
    let _state = state_after_the_first(&dir);
    let (scene, halt) = found(cx, &dir);
    assert!(halt.is_some_and(|halt| halt.refused.is_some()), "the making is held again, with what has moved told on it");
    ask(cx, &scene, PANE, IsolationChoice::Cancel);
    assert!(held(cx, &scene, PANE).is_none() && soon(|| records(&app) == 0), "nobody holds the making, and its record is gone");
}

#[gpui_kit::test]
fn program_finds_no_making(cx: &mut TestAppContext) {
    let Some(dir) = child_folder() else { return };
    let _state = state_after_the_first(&dir);
    let (scene, halt) = found(cx, &dir);
    assert!(halt.is_none(), "nothing is held for the Thread: {halt:?}");
    assert!(chip(cx, &scene, PANE).is_some_and(|said| said.making.is_none()), "the Thread has its choice and no making");
}
