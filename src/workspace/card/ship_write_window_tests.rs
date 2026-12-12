//! The quiet `Write` button beside the commit box of the Changes panel, as a person meets it: where it is and where it is not, what a press
//! does, what the box and the buttons say while the agent writes and after, and what a press of Cancel and a change of project leave behind
//! (`build52_pr_text_by_agent`; the question and the answer are `ship_text`, the one-off conversation is `acp::write`, the glue is
//! `ship_write`).
//!
//! The agent is a program of `sh` that talks the protocol by lines (no real agent, no network), and the project is a real folder with git in it,
//! so that what is read, asked and written is the whole of what a press does. GPUI's test platform draws no pixels that a test can read: the
//! pictures are the scenes', from the Mac mini.

use super::*;
use crate::gitops::{Branch, File, Status};
use crate::testkit::scratch::Scratch;
use crate::workspace::card::scene_tests::settle;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use crate::workspace::popover_kit::{click, spots};
use crate::workspace::popover_kit::window;
#[cfg(unix)]
use gpui_kit::component::input::TextareaState;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn git(dir: &Path, args: &[&str]) {
    let mut command = std::process::Command::new(crate::disk::git().expect("git is here"));
    crate::testkit::git::hermetic(&mut command);
    let ran = command
        .current_dir(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "init.defaultBranch=main"])
        .args(args)
        .output()
        .unwrap();
    assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
}

/// A project with two commits behind it and a file that is staged.
fn project(name: &str) -> Scratch {
    let scratch = Scratch::new(name);
    let dir = scratch.create();
    git(dir, &["init", "-q"]);
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    git(dir, &["add", "a.txt"]);
    git(dir, &["commit", "-q", "-m", "Add a"]);
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    git(dir, &["add", "b.txt"]);
    git(dir, &["commit", "-q", "-m", "Add b"]);
    std::fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
    git(dir, &["add", "a.txt"]);
    scratch
}

/// A program that answers the one question with `words`, and logs the question to `log`.
fn answering(dir: &Path, words: &str, log: &Path) -> Vec<String> {
    stand_in(
        dir,
        &format!(
            r#"read -r init
printf '%s\n' '{{"jsonrpc":"2.0","id":1,"result":{{"protocolVersion":1,"agentCapabilities":{{}}}}}}'
read -r new
printf '%s\n' '{{"jsonrpc":"2.0","id":2,"result":{{"sessionId":"s1"}}}}'
read -r prompt
printf '%s\n' "$prompt" > '{log}'
printf '%s\n' '{{"jsonrpc":"2.0","method":"session/update","params":{{"sessionId":"s1","update":{{"sessionUpdate":"agent_message_chunk","content":{{"type":"text","text":{words}}}}}}}}}'
printf '%s\n' '{{"jsonrpc":"2.0","id":3,"result":{{"stopReason":"end_turn"}}}}'
read -r rest
"#,
            log = log.display(),
            words = serde_json::to_string(words).unwrap()
        ),
    )
}

/// A program that cannot go on.
#[cfg(unix)]
fn failing(dir: &Path) -> Vec<String> {
    stand_in(dir, "echo 'quota is over' >&2\nexit 2\n")
}

fn stand_in(dir: &Path, body: &str) -> Vec<String> {
    let path = dir.join("agent.sh");
    let staged = dir.join("agent.sh.part");
    std::fs::write(&staged, body).unwrap();
    std::fs::rename(&staged, &path).unwrap();
    vec!["sh".to_string(), path.to_string_lossy().into_owned()]
}

#[cfg(unix)]
const WORDS: &str = "Add the second line to a\n\nThe file had one.";

/// The window of the test platform: one pane that is a Thread of the agent `line` runs, and the panel of the changes at the right over `root`,
/// where git has said that `a.txt` is staged. Nothing here asks git or GitHub (what the panel was told is fresh), and the agent is asked only by
/// a press.
fn thread_with_changes(cx: &mut TestAppContext, root: &Path, line: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (root, line) = (root.to_path_buf(), line.to_string());
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        let terminal = ws.panes[&1].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Stand-in".into(), cwd: root.display().to_string(), ready: true, session: None },
                ],
                cx,
            );
            terminal.remember_chat_command(Some(line));
        });
        ws.files.following = ws.current_directory(cx);
        ws.files.tree = Some(files::Tree::far(root.clone()));
        ws.files.open = true;
        ws.files.card.view = View::Changes;
        ws.files.card.ship.read = Some(ship::Read {
            root: root.clone(),
            status: Status {
                branch: Branch { name: Some("main".to_string()), oid: Some("0123456789abcdef".to_string()), upstream: None, ahead: 0, behind: 0 },
                files: vec![File {
                    path: "a.txt".to_string(),
                    from: None,
                    index: Some(crate::gitops::Kind::Modified),
                    worktree: None,
                    conflict: None,
                    untracked: false,
                }],
                more: 0,
            },
            branch_changes: None,
            at: Instant::now(),
            of: Vec::new(),
            settled: Vec::new(),
        });
        ws.files.card.ship.reading = None;
        ws.files.card.ship.author = Some((root, Ok("Test <test@example.invalid>".to_string())));
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1320.0), gpui_kit::px(836.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

fn command_of(agent: &[String]) -> String {
    format!("\"$CURSIO_BIN\" acp -- {}", agent.join(" "))
}

#[cfg(unix)]
fn text(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    view.read_with(cx, |ws, cx| ws.ship_text(cx))
}

#[cfg(unix)]
fn box_of(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Entity<TextareaState> {
    view.read_with(cx, |ws, _| ws.files.card.ship.message.clone().expect("the commit box is made"))
}

#[cfg(unix)]
fn put(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, words: &str) {
    let message = box_of(cx, view);
    cx.update_window(handle, |_, window, cx| message.update(cx, |message, cx| message.set_value(words.to_string(), window, cx))).expect("the window is open");
}

/// A press that is made by the window's own way in, with nothing run after it: what the panel says while the agent is at work is seen before
/// the answer is read.
#[cfg(unix)]
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.ship_write(Aim::Commit, window, cx))).expect("the window is open");
}

#[cfg(unix)]
fn names(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    spots(cx, handle, "ship-").into_keys().collect()
}

/// The panel in a low window: it scrolls as one column (`ship_view::ONE_COLUMN_UNDER`).
#[cfg(unix)]
#[path = "ship_low_window_tests.rs"]
mod ship_low_window_tests;

/// The line that says git does not know who the person is, and the two lines that set a name and an email.
#[cfg(unix)]
#[path = "ship_who_window_tests.rs"]
mod ship_who_window_tests;

#[cfg(unix)]
#[gpui_kit::test]
fn a_thread_that_can_be_asked_has_the_write_button_in_the_well_of_the_commit_box(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("write-window-where");
    let place = Scratch::new("write-window-where-agent");
    let agent = answering(place.create(), WORDS, &place.join("asked.json"));
    let (_guard, handle, view) = thread_with_changes(cx, &project, &command_of(&agent));
    let drawn = spots(cx, handle, "ship-");
    let (message, write, commit) = (drawn["ship-message"], drawn.get("ship-write").copied(), drawn["ship-commit"]);
    let write = write.unwrap_or_else(|| panic!("the button is drawn; what is: {:?}", drawn.keys().collect::<Vec<_>>()));
    // Inside the well, at its right, and not the one button with a fill of the place: it is the small one, and it is over Commit.
    assert!(write[0] > message[0] + message[2] / 2.0 && write[0] + write[2] <= message[0] + message[2] + 0.5, "{write:?} is at the right of the well {message:?}");
    assert!(write[1] >= message[1] && write[1] + write[3] <= message[1] + message[3], "{write:?} is in the well {message:?}");
    assert!(write[3] < commit[3], "{write:?} is smaller than Commit {commit:?}");
    assert!(!drawn.contains_key("ship-write-cancel") && !drawn.contains_key("ship-write-line") && !drawn.contains_key("ship-write-failed"));
    let _ = view;
}

#[cfg(unix)]
#[gpui_kit::test]
fn there_is_no_button_where_it_would_only_fail(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("write-window-hidden");
    let place = Scratch::new("write-window-hidden-agent");
    let agent = answering(place.create(), WORDS, &place.join("asked.json"));
    let (_guard, handle, view) = thread_with_changes(cx, &project, &command_of(&agent));
    assert!(names(cx, handle).contains(&"ship-write".to_string()), "the button is there to begin with");
    let hidden = |cx: &mut TestAppContext, why: &str| {
        let drawn = names(cx, handle);
        assert!(!drawn.contains(&"ship-write".to_string()), "{why}: {drawn:?}");
        assert!(drawn.contains(&"ship-commit".to_string()), "{why}: the rest of the box is drawn: {drawn:?}");
    };

    // A pane that shows the screen of the agent and not the conversation: there is no Thread to ask beside it.
    view.update(cx, |ws, _| ws.panes.get_mut(&1).unwrap().chat_shown = false);
    hidden(cx, "a Terminal pane");
    view.update(cx, |ws, _| ws.panes.get_mut(&1).unwrap().chat_shown = true);
    assert!(names(cx, handle).contains(&"ship-write".to_string()), "the Thread is shown again, and the button with it");

    // Nothing staged: nothing to word.
    let staged = view.update(cx, |ws, _| ws.files.card.ship.read.as_mut().map(|read| std::mem::take(&mut read.status.files)));
    hidden(cx, "nothing staged");
    view.update(cx, |ws, _| ws.files.card.ship.read.as_mut().unwrap().status.files = staged.unwrap());
    assert!(names(cx, handle).contains(&"ship-write".to_string()));

    // A message that is being amended already has its words.
    view.update(cx, |ws, _| ws.files.card.ship.amend = true);
    hidden(cx, "amending");
    view.update(cx, |ws, _| ws.files.card.ship.amend = false);

    // Something else is being done to the project.
    view.update(cx, |ws, _| ws.files.card.ship.busy = Some("Pushing"));
    hidden(cx, "busy");
    view.update(cx, |ws, _| ws.files.card.ship.busy = None);
    assert!(names(cx, handle).contains(&"ship-write".to_string()));

    // The project is on another computer: what is read is read here.
    view.update(cx, |ws, _| ws.machine = Some("far".to_string()));
    hidden(cx, "another computer");
    view.update(cx, |ws, _| ws.machine = None);
    assert!(names(cx, handle).contains(&"ship-write".to_string()));
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_whose_line_needs_a_shell_to_be_run_is_not_asked(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("write-window-shell");
    for line in ["\"$CURSIO_BIN\" acp -- sh -c 'echo hi' && rm -rf /tmp/x", "\"$CURSIO_BIN\" acp -- agent $HOME", "\"$CURSIO_BIN\" acp -- agent | tee log", "\"$CURSIO_BIN\" acp --"] {
        let (_guard, handle, view) = thread_with_changes(cx, &project, line);
        let drawn = names(cx, handle);
        assert!(!drawn.contains(&"ship-write".to_string()), "{line}: {drawn:?}");
        assert!(drawn.contains(&"ship-commit".to_string()), "{line}: {drawn:?}");
        press(cx, handle, &view);
        assert_eq!(view.read_with(cx, |ws, _| ws.files.card.ship.write.running()), None, "{line}: a press that has no button asks no one");
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_asks_the_agent_of_the_thread_and_the_words_come_in_whole_and_one_undo_brings_the_old_text_back(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("write-window-press");
    let place = Scratch::new("write-window-press-agent");
    let log = place.join("asked.json");
    let agent = answering(place.create(), &format!("```\n{WORDS}\n```"), &log);
    let (_guard, handle, view) = thread_with_changes(cx, &project, &command_of(&agent));
    put(cx, handle, &view, "my own words");

    // The press (the same click that a person makes) asks the agent, and the words arrive in the box.
    click(cx, handle, "ship-", "ship-write");
    cx.run_until_parked();
    settle(cx, handle);
    assert_eq!(text(cx, &view), WORDS, "the words are in the box, whole, as the agent said them and without its fence");
    let drawn = names(cx, handle);
    assert!(drawn.contains(&"ship-write".to_string()), "the button is `Write` again: {drawn:?}");
    assert!(!drawn.contains(&"ship-write-cancel".to_string()) && !drawn.contains(&"ship-write-line".to_string()) && !drawn.contains(&"ship-write-failed".to_string()), "{drawn:?}");
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.ship.write.running()), None);

    // What the agent was asked is the staged change, worded as the project words its commits, and carries no folder of the person.
    let asked: serde_json::Value = serde_json::from_str(std::fs::read_to_string(&log).expect("the agent was asked").trim()).unwrap();
    let ask = asked["params"]["prompt"][0]["text"].as_str().expect("the question").to_string();
    assert!(ask.starts_with("[Cursio one-off]") && ask.contains("+two\n") && ask.contains("- Add b\n"), "{ask}");
    assert!(!ask.contains(&project.to_string_lossy().into_owned()), "{ask}");

    // Nothing was committed, staged or pushed: the person looks at the words, and commits when they like them.
    let (staged, commits) = (crate::gitops::status(&project).unwrap().staged().count(), crate::gitops::log(&project, 10).unwrap().len());
    assert_eq!((staged, commits), (1, 2));

    // The field's own undo brings the earlier text back.
    let message = box_of(cx, &view);
    cx.update_window(handle, |_, window, cx| message.update(cx, |message, cx| message.focus(window, cx))).expect("the window is open");
    cx.simulate_keystrokes(handle, "cmd-z");
    assert_eq!(text(cx, &view), "my own words", "one undo, and the text that was there is there");
}

#[cfg(unix)]
#[gpui_kit::test]
fn while_the_agent_writes_the_button_says_cancel_and_the_field_says_so_in_a_quiet_line_and_keeps_its_words(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("write-window-writing");
    let place = Scratch::new("write-window-writing-agent");
    let agent = answering(place.create(), WORDS, &place.join("asked.json"));
    let (_guard, handle, view) = thread_with_changes(cx, &project, &command_of(&agent));
    put(cx, handle, &view, "my own words");

    press(cx, handle, &view);
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.ship.write.running()), Some(Aim::Commit));
    let drawn = spots(cx, handle, "ship-");
    let (message, cancel, line) = (drawn["ship-message"], drawn.get("ship-write-cancel").copied(), drawn.get("ship-write-line").copied());
    let (cancel, line) = (cancel.expect("the button says Cancel"), line.expect("the field says that it is writing"));
    assert!(!drawn.contains_key("ship-write"), "it is one button: it is Write or Cancel");
    assert!(line[1] >= message[1] && line[1] + line[3] <= message[1] + message[3], "the line {line:?} is in the well {message:?}");
    assert!(cancel[1] >= message[1] && cancel[1] + cancel[3] <= message[1] + message[3], "the button {cancel:?} is in the well {message:?}");
    assert_eq!(text(cx, &view), "my own words", "what was there stays until the new words come");
    assert!(drawn.contains_key("ship-commit"), "Commit is where it was");

    // The agent has not begun (nothing was read yet): a press of Cancel ends the try and nothing comes after.
    click(cx, handle, "ship-", "ship-write-cancel");
    let drawn = names(cx, handle);
    assert!(drawn.contains(&"ship-write".to_string()) && !drawn.contains(&"ship-write-cancel".to_string()) && !drawn.contains(&"ship-write-line".to_string()), "{drawn:?}");
    assert!(!drawn.contains(&"ship-write-failed".to_string()), "ending it is not a failure: {drawn:?}");
    cx.run_until_parked();
    settle(cx, handle);
    assert_eq!(text(cx, &view), "my own words", "words that were not wanted any more do not come");
    assert!(!names(cx, handle).contains(&"ship-write-failed".to_string()));
    assert!(!place.join("asked.json").exists(), "the agent that was cancelled before it began was not asked");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_failure_is_one_line_the_field_is_as_it_was_and_the_button_is_write_again(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("write-window-failure");
    let place = Scratch::new("write-window-failure-agent");
    let agent = failing(place.create());
    let (_guard, handle, view) = thread_with_changes(cx, &project, &command_of(&agent));
    put(cx, handle, &view, "my own words");

    click(cx, handle, "ship-", "ship-write");
    cx.run_until_parked();
    settle(cx, handle);
    let drawn = names(cx, handle);
    assert!(drawn.contains(&"ship-write-failed".to_string()), "one line says it: {drawn:?}");
    assert!(drawn.contains(&"ship-write".to_string()) && !drawn.contains(&"ship-write-cancel".to_string()) && !drawn.contains(&"ship-write-line".to_string()), "{drawn:?}");
    assert_eq!(text(cx, &view), "my own words", "the field is as it was");
    let said = view.read_with(cx, |ws, _| ws.files.card.ship.write.failed.clone()).expect("the failure is kept");
    assert_eq!(said.0, Aim::Commit);
    assert!(said.1.starts_with("The message was not written: the agent ended (exit code 2) before it answered"), "{}", said.1);
    assert!(!said.1.contains('\n') && !said.1.ends_with('.'), "{}", said.1);

    // Typing in the box is the person going on: the line is gone.
    put(cx, handle, &view, "my own words, and more");
    let message = box_of(cx, &view);
    cx.update_window(handle, |_, window, cx| message.update(cx, |message, cx| message.replace_all("my own words, and more!", window, cx))).expect("the window is open");
    assert!(!names(cx, handle).contains(&"ship-write-failed".to_string()), "a change of the text takes the line away");

    // And so is a second press: it begins again and the old line does not stay.
    view.update(cx, |ws, _| ws.files.card.ship.write.failed = Some((Aim::Commit, "The message was not written: it was stopped".to_string())));
    press(cx, handle, &view);
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.ship.write.failed.clone()), None, "a press clears what the last try said");
    click(cx, handle, "ship-", "ship-write-cancel");
}

#[cfg(unix)]
#[gpui_kit::test]
fn words_that_were_asked_for_one_project_are_not_put_in_the_box_of_another(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("write-window-other");
    let place = Scratch::new("write-window-other-agent");
    let agent = answering(place.create(), WORDS, &place.join("asked.json"));
    let (_guard, handle, view) = thread_with_changes(cx, &project, &command_of(&agent));
    press(cx, handle, &view);
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.ship.write.running()), Some(Aim::Commit));
    // Another project is shown (the window does this when the panel follows another folder): the box is that project's.
    view.update(cx, |ws, _| {
        let other = PathBuf::from("/tmp/another-project");
        assert!(ws.files.card.ship.show(&other, "").is_some());
    });
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.ship.write.running()), None, "the try for the box that was shown is ended");
    cx.run_until_parked();
    settle(cx, handle);
    assert_eq!(text(cx, &view), "", "nothing came into the box of the other project");
    assert!(!names(cx, handle).contains(&"ship-write-failed".to_string()));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_commit_that_is_made_while_the_agent_writes_ends_the_try(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("write-window-commit");
    git(&project, &["config", "user.name", "Test"]);
    git(&project, &["config", "user.email", "test@example.invalid"]);
    let place = Scratch::new("write-window-commit-agent");
    let agent = answering(place.create(), WORDS, &place.join("asked.json"));
    let (_guard, handle, view) = thread_with_changes(cx, &project, &command_of(&agent));
    put(cx, handle, &view, "my own words");
    press(cx, handle, &view);
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.ship.write.running()), Some(Aim::Commit));
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.ship_commit(window, cx))).expect("the window is open");
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.ship.write.running()), None, "what is written is what is committed: the words that came after would land in an empty box");
    cx.run_until_parked();
    assert!(!text(cx, &view).contains("second line"), "the words that were asked for before the commit did not come into the box after it");
}

// ---- the sheet of a pull request ----------------------------------------------------------------

/// A project whose branch is ahead of `main`: three commits that a pull request into the remote's `main` would hold (the remote is one commit
/// behind the local `main`), and a file that is staged besides, as the commit box is shown with.
fn feature(name: &str) -> Scratch {
    let scratch = project(name);
    let dir = scratch.create();
    git(dir, &["commit", "-q", "-m", "Give a a second line"]);
    git(dir, &["update-ref", "refs/remotes/origin/main", "HEAD~2"]);
    git(dir, &["checkout", "-q", "-b", "feature/second-line"]);
    std::fs::write(dir.join("c.txt"), "c\n").unwrap();
    git(dir, &["add", "c.txt"]);
    git(dir, &["commit", "-q", "-m", "Add c"]);
    std::fs::write(dir.join("a.txt"), "one\ntwo\nthree\n").unwrap();
    git(dir, &["add", "a.txt"]);
    scratch
}

const PR_WORDS: &str = "Give a more lines and add c\n\n- a.txt has more lines\n- c.txt is new";

/// The panel with the sheet of a pull request open over it and read: GitHub is there (it has said that the branch has no pull request), so
/// the sheet takes the branches that the remote has and the last commit's subject for its title, as it does for a person.
fn thread_with_sheet(cx: &mut TestAppContext, root: &Path, line: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = thread_with_changes(cx, root, line);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.files.card.ship.prs.last = Some(Ok(None));
            ws.files.card.ship.read.as_mut().expect("the panel has read the project").status.branch.name = Some("feature/second-line".to_string());
            ws.ship_open_sheet(window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
    settle(cx, handle);
    (guard, handle, view)
}

#[cfg(unix)]
fn sheet_words(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (String, String) {
    view.read_with(cx, |ws, cx| {
        let sheet = ws.files.card.ship.sheet.as_ref().expect("the sheet is open");
        (sheet.title.read(cx).text().to_string(), sheet.body.read(cx).value().to_string())
    })
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_sheet_of_a_pull_request_has_its_own_write_button_at_the_right_of_the_title_and_the_commit_box_gives_way(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = feature("write-window-sheet-where");
    let place = Scratch::new("write-window-sheet-where-agent");
    let agent = answering(place.create(), PR_WORDS, &place.join("asked.json"));
    let (_guard, handle, view) = thread_with_sheet(cx, &project, &command_of(&agent));
    let drawn = spots(cx, handle, "ship-");
    let keys = || drawn.keys().collect::<Vec<_>>();
    let (sheet, title) = (drawn["ship-sheet"], drawn["ship-sheet-title"]);
    let write = drawn.get("ship-sheet-write").copied().unwrap_or_else(|| panic!("the button is drawn; what is: {:?}", keys()));
    assert!(write[0] > sheet[0] + sheet[2] / 2.0 && write[0] + write[2] <= sheet[0] + sheet[2] + 0.5, "{write:?} is at the right of the sheet {sheet:?}");
    assert!(write[1] + write[3] <= title[1] + 0.5, "{write:?} is on the row over the well of the title {title:?}");
    assert!(!drawn.contains_key("ship-write"), "the box behind the sheet has no button of its own while the sheet is up: {:?}", keys());
    assert!(!drawn.contains_key("ship-sheet-write-cancel") && !drawn.contains_key("ship-sheet-write-failed"), "{:?}", keys());
    // The sheet that cannot be used (GitHub is not there) writes nothing either: there is nothing to make.
    view.update(cx, |ws, _| ws.files.card.ship.sheet.as_mut().unwrap().state = SheetState::Unusable(crate::gitops::Error::GhMissing));
    settle(cx, handle);
    assert!(!names(cx, handle).contains(&"ship-sheet-write".to_string()), "{:?}", names(cx, handle));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_in_the_sheet_fills_the_title_and_the_description_and_one_undo_each_brings_the_old_ones_back(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = feature("write-window-sheet-press");
    let place = Scratch::new("write-window-sheet-press-agent");
    let log = place.join("asked.json");
    let agent = answering(place.create(), PR_WORDS, &log);
    let (_guard, handle, view) = thread_with_sheet(cx, &project, &command_of(&agent));
    let before = sheet_words(cx, &view);
    assert_eq!(before.0, "Add c", "the title is the last commit's, as the sheet makes it");
    let (title, body) = view.read_with(cx, |ws, _| {
        let sheet = ws.files.card.ship.sheet.as_ref().unwrap();
        (sheet.title.clone(), sheet.body.clone())
    });
    cx.update_window(handle, |_, window, cx| body.update(cx, |body, cx| body.set_value("what I had said".to_string(), window, cx))).expect("the window is open");

    click(cx, handle, "ship-sheet", "ship-sheet-write");
    cx.run_until_parked();
    settle(cx, handle);
    let (now_title, now_body) = sheet_words(cx, &view);
    assert_eq!((now_title.as_str(), now_body.as_str()), ("Give a more lines and add c", "- a.txt has more lines\n- c.txt is new"), "title and description, whole");
    let drawn = names(cx, handle);
    assert!(drawn.contains(&"ship-sheet-write".to_string()), "the button is `Write` again: {drawn:?}");
    assert!(!drawn.contains(&"ship-sheet-write-cancel".to_string()) && !drawn.contains(&"ship-sheet-write-failed".to_string()), "{drawn:?}");
    assert!(view.read_with(cx, |ws, _| matches!(ws.files.card.ship.sheet.as_ref().unwrap().state, SheetState::Ready)), "nothing was made: the sheet waits for Create");

    // What was asked: the branch against the base that the sheet says, the commits of the branch, and no folder of the person.
    let asked: serde_json::Value = serde_json::from_str(std::fs::read_to_string(&log).expect("the agent was asked").trim()).unwrap();
    let ask = asked["params"]["prompt"][0]["text"].as_str().expect("the question").to_string();
    assert!(ask.contains("Base branch: main\n") && ask.contains("Branch: feature/second-line\n"), "{ask}");
    assert!(ask.contains("The 3 commits of this branch, newest first:\n- Add c\n- Give a a second line\n- Add b\n"), "{ask}");
    assert!(!ask.contains(&project.to_string_lossy().into_owned()), "{ask}");
    // Nothing was committed, pushed or opened: the branch has the commits it had, and what was staged still is.
    assert_eq!(crate::gitops::log(&project, 10).unwrap().len(), 4);
    assert_eq!(crate::gitops::status(&project).unwrap().staged().count(), 1);

    // Each field's own undo brings back what it had.
    let title_focus = title.read_with(cx, |field, _| field.focus.clone());
    cx.update_window(handle, |_, window, cx| window.focus(&title_focus, cx)).expect("the window is open");
    cx.simulate_keystrokes(handle, "cmd-z");
    assert_eq!(sheet_words(cx, &view).0, before.0, "one undo in the title, and the old title is there");
    cx.update_window(handle, |_, window, cx| body.update(cx, |body, cx| body.focus(window, cx))).expect("the window is open");
    cx.simulate_keystrokes(handle, "cmd-z");
    assert_eq!(sheet_words(cx, &view).1, "what I had said", "one undo in the description, and the old words are there");
}

#[cfg(unix)]
#[gpui_kit::test]
fn while_the_sheet_waits_for_the_agent_it_says_so_and_closing_the_sheet_ends_the_try(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = feature("write-window-sheet-writing");
    let place = Scratch::new("write-window-sheet-writing-agent");
    let agent = answering(place.create(), PR_WORDS, &place.join("asked.json"));
    let (_guard, handle, view) = thread_with_sheet(cx, &project, &command_of(&agent));
    let before = sheet_words(cx, &view);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.ship_write(Aim::PullRequest, window, cx))).expect("the window is open");
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.ship.write.running()), Some(Aim::PullRequest));
    let drawn = spots(cx, handle, "ship-");
    assert!(drawn.contains_key("ship-sheet-write-cancel") && drawn.contains_key("ship-write-line"), "Cancel and the quiet line: {:?}", drawn.keys().collect::<Vec<_>>());
    assert!(!drawn.contains_key("ship-sheet-write"), "it is one button");
    let (body, line) = (drawn["ship-sheet-body"], drawn["ship-write-line"]);
    assert!(line[1] >= body[1] && line[1] + line[3] <= body[1] + body[3], "the line {line:?} is in the description {body:?}");
    assert_eq!(sheet_words(cx, &view), before, "what was there stays until the words come");
    // The commit box has no button to press meanwhile, and a second press of the same button is a Cancel, not a second try.
    view.update(cx, |ws, cx| {
        assert_eq!(ws.ship_write_offer(Aim::Commit, cx), Offer::Hidden);
        assert_eq!(ws.ship_write_offer(Aim::PullRequest, cx), Offer::Cancel);
    });

    // The sheet is put away while the agent writes: the try ends and the words do not come into a sheet that is not there.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.ship_close_sheet(window, cx))).expect("the window is open");
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.ship.write.running()), None);
    cx.run_until_parked();
    settle(cx, handle);
    assert!(view.read_with(cx, |ws, _| ws.files.card.ship.sheet.is_none() && ws.files.card.ship.write.failed.is_none()));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_failure_in_the_sheet_is_one_line_the_title_and_the_description_are_as_they_were(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = feature("write-window-sheet-failure");
    let place = Scratch::new("write-window-sheet-failure-agent");
    let agent = failing(place.create());
    let (_guard, handle, view) = thread_with_sheet(cx, &project, &command_of(&agent));
    let before = sheet_words(cx, &view);
    click(cx, handle, "ship-sheet", "ship-sheet-write");
    cx.run_until_parked();
    settle(cx, handle);
    let drawn = names(cx, handle);
    assert!(drawn.contains(&"ship-sheet-write-failed".to_string()), "one line says it: {drawn:?}");
    assert!(drawn.contains(&"ship-sheet-write".to_string()) && !drawn.contains(&"ship-sheet-write-cancel".to_string()) && !drawn.contains(&"ship-write-line".to_string()), "{drawn:?}");
    assert_eq!(sheet_words(cx, &view), before);
    let said = view.read_with(cx, |ws, _| ws.files.card.ship.write.failed.clone()).expect("the failure is kept");
    assert_eq!(said.0, Aim::PullRequest);
    assert!(said.1.starts_with("The title and text were not written: the agent ended (exit code 2) before it answered"), "{}", said.1);
    // Putting the sheet away takes the line with it: the next sheet does not begin with it.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.ship_close_sheet(window, cx))).expect("the window is open");
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.ship.write.failed.clone()), None);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_branch_that_adds_nothing_says_so_in_one_line_and_the_agent_is_not_asked(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = feature("write-window-sheet-nothing");
    // The remote's main has caught up with the branch: the pull request would hold nothing.
    git(&project, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let place = Scratch::new("write-window-sheet-nothing-agent");
    let log = place.join("asked.json");
    let agent = answering(place.create(), PR_WORDS, &log);
    let (_guard, handle, view) = thread_with_sheet(cx, &project, &command_of(&agent));
    click(cx, handle, "ship-sheet", "ship-sheet-write");
    cx.run_until_parked();
    settle(cx, handle);
    let said = view.read_with(cx, |ws, _| ws.files.card.ship.write.failed.clone()).expect("the failure is kept");
    assert_eq!(said.1, "The title and text were not written: this branch adds nothing to main");
    assert!(!log.exists(), "there was nothing to write from, so the agent was not asked");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_scripted_run_reads_what_is_being_written_and_what_was_written(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = feature("write-window-describe");
    let place = Scratch::new("write-window-describe-agent");
    let agent = answering(place.create(), PR_WORDS, &place.join("asked.json"));
    let (_guard, handle, view) = thread_with_sheet(cx, &project, &command_of(&agent));
    let describe = |cx: &mut TestAppContext| view.read_with(cx, |ws, cx| {
        let mut out = String::new();
        ws.ship_describe(&mut out, cx);
        out
    });
    let out = describe(cx);
    assert!(out.contains("ship write: idle\n"), "{out}");
    assert!(!out.contains("ship sheet body:"), "{out}");
    click(cx, handle, "ship-sheet", "ship-sheet-write");
    cx.run_until_parked();
    settle(cx, handle);
    let out = describe(cx);
    assert!(out.contains("ship write: idle\n"), "{out}");
    assert!(out.contains("ship sheet: ready, title \"Give a more lines and add c\""), "{out}");
    assert!(out.contains("ship sheet body: - a.txt has more lines\\n- c.txt is new\n"), "{out}");
}

#[gpui_kit::test]
fn a_change_of_scheme_reaches_the_title_of_the_sheet_and_the_find_field_of_the_branch_picker(cx: &mut TestAppContext) {
    use crate::theme::{Appearance, schemes};
    if crate::disk::git().is_none() {
        return;
    }
    let project = feature("write-window-scheme");
    let place = Scratch::new("write-window-scheme-agent");
    let agent = answering(place.create(), PR_WORDS, &place.join("asked.json"));
    let (_guard, handle, view) = thread_with_sheet(cx, &project, &command_of(&agent));
    let title_text = |cx: &mut TestAppContext| view.read_with(cx, |ws, cx| ws.files.card.ship.sheet.as_ref().expect("the sheet is open").title.read(cx).theme().text);
    let query_text = |cx: &mut TestAppContext| view.read_with(cx, |ws, cx| ws.files.card.ship.branch_menu.as_ref().expect("the picker is open").query.read(cx).theme().text);
    let dark = view.read_with(cx, |ws, _| ws.theme.text);
    assert_eq!(title_text(cx), dark, "the title was made in the scheme of the window");

    // The person's light and dark change by themselves, or the picker of schemes is used, while the sheet is up: the title is drawn in the new text colour.
    let wear = |cx: &mut TestAppContext, family: Appearance| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.set_scheme(schemes::default_for(family), window, cx))).expect("the window is open");
        cx.run_until_parked();
        view.read_with(cx, |ws, _| ws.theme.text)
    };
    let light = wear(cx, Appearance::Light);
    assert_ne!(light, dark, "the two schemes do not write in one colour");
    assert_eq!(title_text(cx), light, "the title took the light scheme's text");

    // The picker of branches has a field of its own, made the same way.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.ship_close_sheet(window, cx))).expect("the window is open");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.ship_toggle_branches(window, cx))).expect("the window is open");
    assert_eq!(query_text(cx), light, "the picker was made in the scheme of the window");
    let back = wear(cx, Appearance::Dark);
    assert_eq!(back, dark);
    assert_eq!(query_text(cx), dark, "the picker's field took the dark scheme's text");
}
