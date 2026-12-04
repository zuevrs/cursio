//! ⌘L in the change that is looked at (`fix180_thread_quality` t5, b509): the key of the button `Add to prompt` of the bar under the head, pressed through the
//! window's own dispatch with the real keys bound. It does what the button does: the lines that are picked go on the line of the agent and nothing is sent;
//! with none picked, the comments of a review that waits go as one message (the button of the review); while a comment is being written the key is the field's;
//! and with nothing to add it does nothing. A folder of the test's own with real git, a Thread that has heard a conversation for the agent.

use super::*;
use crate::chat::Event;
use crate::disk::Change;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::fs;
use std::process::Command;

/// A folder of the test's own, taken away when the test is over.
pub(super) struct Folder(pub(super) PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
        let dir = base.join(format!("cursio-peek-add-key-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Runs git for a test's own setup, as nobody in particular and with no hooks of whoever runs the tests.
fn git(dir: &Path, args: &[&str]) {
    let said = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(said.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&said.stderr));
}

/// A project with `f.txt` of ten lines committed, then written over at line 5 and not staged.
pub(super) fn project(name: &str) -> Folder {
    let folder = Folder::new(name);
    let dir = folder.0.as_path();
    git(dir, &["init", "-q", "-b", "main"]);
    let text = |at: usize| -> String { (1..=10).map(|n| if n == at { format!("changed {n}\n") } else { format!("line {n}\n") }).collect() };
    fs::write(dir.join("f.txt"), text(0)).unwrap();
    git(dir, &["add", "f.txt"]);
    git(dir, &["commit", "-q", "-m", "Start"]);
    fs::write(dir.join("f.txt"), text(5)).unwrap();
    folder
}

/// What a program that began a conversation would have told.
fn conversation() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: "/tmp/add-key".into(), ready: true, session: Some("add-key-peek".into()) },
        Event::User { text: "change line 5".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "Changed.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

pub(super) struct Scene {
    _guard: crate::probe::WindowGuard,
    pub(super) handle: AnyWindowHandle,
    pub(super) workspace: Entity<Workspace>,
}

/// A window with one tab that is a Thread, the real keys bound, and the project in `folder`. The lines of a change can be picked out only in the kit's
/// viewer (`diff_kit`, a prototype that is off unless the config says so), so `kit` turns it on; the comments are the usual view's too.
pub(super) fn scene(cx: &mut TestAppContext, folder: &Path, kit: bool) -> Scene {
    let folder = folder.to_path_buf();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.tree = Some(files::Tree::far(folder));
        ws.config.diff_view = crate::config::DiffView::Unified;
        ws.config.diff_kit = kit;
        ws.active = 0;
        ws.focus_current(window, cx);
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&conversation(), cx));
    });
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        window.resize(gpui_kit::size(gpui_kit::px(1320.0), gpui_kit::px(836.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    Scene { _guard: guard, handle, workspace }
}

/// One frame of the window, a little time after the last one, and what was asked away from the window comes back.
pub(super) fn frame(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, cx| {
        crate::widgets::advance_clock(Duration::from_millis(300));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The change of `f.txt` over the panes, as a click in the list of changes opens it, and frames until it is read.
pub(super) fn open(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| ws.card_peek(Change { path: "f.txt".to_string(), mark: files::Mark::Modified, from: None }, Some(gitops::Scope::Unstaged), window, cx))
    })
    .expect("the window is open");
    for _ in 0..16 {
        frame(cx, scene);
        if cx.update(|cx| scene.workspace.read(cx).files.card.peek.as_ref().is_some_and(|peek| matches!(peek.state, Looked::Shown(_)))) {
            return;
        }
    }
    panic!("the change was not read");
}

/// A key as a person presses it, through the window's own dispatch, and the frames after it.
pub(super) fn press(cx: &mut TestAppContext, scene: &Scene, keys: &str) {
    cx.update_window(scene.handle, |_, window, cx| window.press(keys, cx)).expect("the window is open");
    cx.run_until_parked();
    frame(cx, scene);
    frame(cx, scene);
}

fn draft(cx: &mut TestAppContext, scene: &Scene) -> String {
    scene.workspace.read_with(cx, |ws, cx| ws.panes[&1].chat.as_ref().expect("a Thread").read(cx).draft(cx))
}

/// Everything that went to the agent's field: the words in it, and the words of each review that stands under a chip there (a file of the
/// window's own whose first line is the review's), so that a test asks what the agent is told, not how the field holds it.
pub(super) fn told(cx: &mut TestAppContext, scene: &Scene) -> String {
    scene.workspace.read_with(cx, |ws, cx| {
        let chat = ws.panes[&1].chat.as_ref().expect("a Thread").read(cx);
        let mut said = chat.draft(cx);
        for path in chat.attached() {
            if let Ok(text) = fs::read_to_string(&path)
                && text.starts_with(diff::REVIEW_HEAD)
            {
                said.push('\n');
                said.push_str(&text);
            }
        }
        said
    })
}

/// The notes of the review that the window keeps, as they stand.
pub(super) fn notes(cx: &mut TestAppContext, scene: &Scene) -> Vec<diff::Comment> {
    scene.workspace.read_with(cx, |ws, _| ws.files.card.review.as_ref().map(|review| review.comments.clone()).unwrap_or_default())
}

/// The lines of the change are picked out as the viewer would hand them over: the line that is put in at 5 (the piece 0, its line 2 after the one that is
/// taken out and the lines of the surroundings; what is picked is a line of the piece that has `changed 5` in it).
fn pick_the_changed_line(cx: &mut TestAppContext, scene: &Scene) {
    scene.workspace.update(cx, |ws, _| {
        let peek = ws.files.card.peek.as_mut().expect("a change is looked at");
        let Looked::Shown(shown) = &peek.state else { panic!("the change is shown") };
        let at = shown.hunks[0].lines.iter().position(|line| line.text.contains("changed 5")).expect("the changed line is in the piece");
        peek.kit.as_mut().expect("the viewer of the kit").keep = vec![(0, at)];
    });
}

#[gpui_kit::test]
fn command_l_adds_the_picked_lines_to_the_line_of_the_agent_as_the_button_does(cx: &mut TestAppContext) {
    let folder = project("lines");
    let scene = scene(cx, &folder.0, true);
    open(cx, &scene);
    pick_the_changed_line(cx, &scene);
    assert!(draft(cx, &scene).is_empty(), "nothing is on the line yet");
    press(cx, &scene, "cmd-l");
    let said = draft(cx, &scene);
    assert!(said.contains("changed 5"), "the picked line is on the line of the agent: {said:?}");
    assert!(said.contains("f.txt"), "with the name of its file: {said:?}");
}

#[gpui_kit::test]
fn command_l_with_nothing_picked_and_no_review_adds_nothing(cx: &mut TestAppContext) {
    let folder = project("nothing");
    let scene = scene(cx, &folder.0, true);
    open(cx, &scene);
    press(cx, &scene, "cmd-l");
    assert!(draft(cx, &scene).is_empty(), "nothing is picked and no comment waits: there is nothing to add");
    assert!(scene.workspace.read_with(cx, |ws, _| ws.files.card.peek.is_some()), "and the change is still looked at");
}

#[gpui_kit::test]
fn command_l_adds_the_comments_that_were_written_as_one_message_as_the_button_of_the_review_does(cx: &mut TestAppContext) {
    let folder = project("comments");
    let scene = scene(cx, &folder.0, false);
    open(cx, &scene);
    scene.workspace.update(cx, |ws, _| {
        let peek = ws.files.card.peek.as_ref().expect("a change is looked at");
        let Looked::Shown(shown) = &peek.state else { panic!("the change is shown") };
        let hunk = &shown.hunks[0];
        let at = hunk.lines.iter().position(|line| line.text.contains("changed 5")).expect("the changed line is in the piece");
        let comment = diff::Comment::on("f.txt", &hunk.lines[at], "why was this changed?").in_hunk(hunk, at);
        let root = peek.root.clone();
        ws.files.card.review = Some(Review { root, comments: vec![comment] });
    });
    frame(cx, &scene);
    assert!(told(cx, &scene).is_empty(), "nothing is on the line yet");
    press(cx, &scene, "cmd-l");
    let said = told(cx, &scene);
    assert!(said.contains("why was this changed?"), "the comment is on the line of the agent: {said:?}");
    assert!(said.contains("f.txt"), "with the name of its file: {said:?}");
    // Mended to the new fact (b2081, N26): the button no longer spends the review. The note stays on its line and says that it went; this line
    // said `the review is spent, as it is by the button` and asked for `review.is_none()`.
    let kept = notes(cx, &scene);
    assert!(kept.len() == 1 && matches!(kept[0].sent, diff::Sent::To { .. }), "the note stays after the button and says that it went: {kept:?}");
}
