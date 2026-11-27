//! A file as it was at a revision, in the viewer (`build100_g3`, t5, `at_revision.rs`): the line `View at HEAD` in the menu of a changed file and the
//! palette's `Open file at revision...` each show the file as the commit has it, read only, with the revision in the head and a quiet line under it and
//! with none of the buttons that act on the file in the folder; a file that was not there then, a folder, a revision that git does not know and an option
//! given for a revision are each said in a line. Every move through the window goes through the real input path: a click on a row of a menu, the keys of the
//! palette. The files are those of a repository made for the test, in a folder of its own; nothing here reaches a network.

use super::tests::a_preview;
use super::*;
use crate::testkit::scratch::Scratch;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, drawn, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::process::Command;
use std::time::Duration;

/// What a person's own git says, with an identity and with nothing of their settings.
fn git(dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new(crate::disk::git().expect("git is here"));
    command
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"])
        .args(["-c", "core.hooksPath=/dev/null", "-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    let output = crate::testkit::git::hermetic(&mut command).output().unwrap();
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

fn commit_all(dir: &Path, message: &str) -> String {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", message]);
    git(dir, &["rev-parse", "HEAD"])
}

/// A project of two commits and a third state that is not committed: `a.txt` has three lines, then four, then five; `src/b.txt` and `logo.bin` come
/// with the second commit.
struct Project {
    _scratch: Scratch,
    root: PathBuf,
    first: String,
    second: String,
}

/// None where there is no git to make it with.
fn project(name: &str) -> Option<Project> {
    crate::disk::git()?;
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    git(&root, &["init", "-q"]);
    git(&root, &["symbolic-ref", "HEAD", "refs/heads/main"]);
    std::fs::write(root.join("a.txt"), "one\ntwo\nthree\n").unwrap();
    let first = commit_all(&root, "first");
    std::fs::write(root.join("a.txt"), "one\nTWO\nthree\nfour\n").unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/b.txt"), "bee\n").unwrap();
    std::fs::write(root.join("logo.bin"), [0u8, 1, 2, 255]).unwrap();
    let second = commit_all(&root, "second");
    std::fs::write(root.join("a.txt"), "one\nTWO\nthree\nfour\nnot committed\n").unwrap();
    Some(Project { _scratch: scratch, root, first, second })
}

pub(super) type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with one tab, whose pane is in `root`, and the tree of `root`, `changed` being what git is said to have found changed in it. The key map is the app's own. A file that is
/// read opens the panel, and the tree of a panel that is open follows the folder of the pane in front, so the pane is in the project that the test made.
pub(super) fn open(cx: &mut TestAppContext, root: &Path, changed: &[&str]) -> Opened {
    let (root, changed) = (root.to_path_buf(), changed.iter().map(|path| path.to_string()).collect::<Vec<_>>());
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "one", window, cx);
        ws.active = 0;
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |terminal, _| terminal.cwd = Some(root.clone()));
        }
        let mut tree = crate::files::Tree::new(root);
        tree.set_changes(changed.iter().map(|path| crate::disk::Change { path: path.clone(), mark: crate::files::Mark::Modified }).collect());
        ws.files.tree = Some(tree);
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

/// Time goes by a little, what was asked for out of the way of the window is done, and a frame is drawn.
pub(super) fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

pub(super) fn with(cx: &mut TestAppContext, opened: &Opened, act: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
    let (_, handle, view) = opened;
    cx.update_window(*handle, |_, window, cx| view.update(cx, |ws, cx| act(ws, window, cx))).expect("the window is open");
    settle(cx, *handle);
}

/// What the viewer shows, as words: the lines of the file, or what is said in their place.
pub(super) fn said(cx: &mut TestAppContext, opened: &Opened) -> String {
    opened.2.read_with(cx, |ws, _| match ws.files.card.preview.as_ref().map(Preview::file) {
        Some(Shown::Text { rows, .. }) => rows.iter().map(|row| row.text.to_string()).collect::<Vec<_>>().join("\n"),
        Some(Shown::Said(why)) => format!("said: {why}"),
        Some(Shown::Reading) => "reading".to_string(),
        Some(Shown::Binary) => "binary".to_string(),
        Some(_) => "something else".to_string(),
        None => "nothing is open".to_string(),
    })
}

pub(super) fn described(cx: &mut TestAppContext, opened: &Opened) -> String {
    cx.update(|cx| opened.2.read(cx).describe(cx))
}

fn the_viewer_has_a_file(cx: &mut TestAppContext, opened: &Opened) -> bool {
    opened.2.read_with(cx, |ws, _| ws.previewing())
}

#[test]
fn a_revision_is_called_by_the_name_a_person_knows_it_by_and_the_head_and_the_note_say_it() {
    let hash = "0123456789abcdef0123456789abcdef01234567";
    assert_eq!(at_revision::label_of(hash), "0123456");
    assert_eq!(at_revision::label_of(&"A".repeat(64)), "AAAAAAA");
    assert_eq!(at_revision::label_of("HEAD"), "HEAD");
    assert_eq!(at_revision::label_of("HEAD~2"), "HEAD~2");
    assert_eq!(at_revision::label_of("refs/heads/main"), "main");
    assert_eq!(at_revision::label_of("refs/remotes/origin/dev"), "origin/dev");
    assert_eq!(at_revision::label_of(&"x".repeat(100)).len(), 40, "a name is cut to what a head can hold");

    let mut preview = a_preview(Shown::Reading);
    assert_eq!(preview.at_name("data.sqlite"), "data.sqlite", "a file of the folder has its own name");
    assert_eq!(preview.at_note(), None);
    preview.at = Some(At::new("HEAD"));
    assert_eq!(preview.at_name("data.sqlite"), "data.sqlite @ HEAD");
    // The commit's own name is in the line under the head once it is known, unless the name is the commit's own.
    assert_eq!(preview.at_note().as_deref(), Some("data.sqlite @ HEAD \u{b7} read only, not what is in the folder now"));
    preview.at.as_mut().unwrap().short = Some("abc1234".to_string());
    assert_eq!(preview.at_note().as_deref(), Some("data.sqlite @ HEAD (abc1234) \u{b7} read only, not what is in the folder now"));
    preview.at = Some(At::new(hash));
    preview.at.as_mut().unwrap().short = Some("0123456".to_string());
    assert_eq!(preview.at_note().as_deref(), Some("data.sqlite @ 0123456 \u{b7} read only, not what is in the folder now"));
}

#[test]
fn what_the_viewer_reads_of_a_file_at_a_revision_is_the_file_of_that_commit_and_a_line_where_there_is_none() {
    let Some(project) = project("at-read") else { return };
    let read = |rev: &str, rel: &str| at_revision::read_revision(&project.root, rel, rev, &project.root.join(rel));
    let lines = |shown: &Shown| match shown {
        Shown::Text { rows, count, cut, .. } => (rows.iter().map(|row| row.text.to_string()).collect::<Vec<_>>(), *count, *cut),
        _ => panic!("not text"),
    };

    let (short, read_now) = read("HEAD", "a.txt");
    assert_eq!(short.as_deref(), Some(&project.second[..7]));
    let (size, shown) = read_now.expect("the file is there");
    assert_eq!(size, "one\nTWO\nthree\nfour\n".len() as u64, "the commit's size and not the folder's");
    assert_eq!(lines(&shown), (vec!["one".to_string(), "TWO".into(), "three".into(), "four".into()], 4, false));
    let (_, earlier) = read(&project.first, "a.txt");
    assert_eq!(lines(&earlier.expect("the first").1).0, ["one", "two", "three"]);
    assert!(matches!(read("HEAD", "logo.bin").1, Ok((4, Shown::Binary))), "a file that is not text is the card that says so");

    // What is not a file there is a line, each in its own words.
    let said_of = |rev: &str, rel: &str| read(rev, rel).1.err().unwrap_or_else(|| panic!("{rel} at {rev} was read"));
    assert_eq!(said_of("HEAD", "nope.txt"), "This file did not exist at HEAD.");
    assert_eq!(said_of(&project.first, "src/b.txt"), format!("This file did not exist at {}.", &project.first[..7]));
    assert_eq!(said_of("HEAD", "src"), "At HEAD this is a folder, not a file.");
    assert_eq!(said_of("nonesuch", "a.txt"), "There is no revision nonesuch in this project.");
    assert!(said_of("HEAD", "../outside.txt").starts_with("It cannot be read: "), "a path out of the project is refused, not read");
    let plain = Scratch::new("at-plain");
    let folder = plain.create();
    let (short, outside) = at_revision::read_revision(folder, "a.txt", "HEAD", &folder.join("a.txt"));
    assert_eq!(short, None);
    assert!(outside.err().unwrap().starts_with("It cannot be read: "), "a folder that is no repository says so");
}

#[gpui_kit::test]
fn the_menu_of_a_changed_file_has_a_line_that_shows_it_as_the_last_commit_has_it_read_only(cx: &mut TestAppContext) {
    let Some(project) = project("at-menu") else { return };
    let opened = open(cx, &project.root, &["a.txt"]);
    let (_, handle, _) = &opened;
    let path = project.root.join("a.txt");
    // What a right click on a row of the Changes list opens: the menu of the file.
    with(cx, &opened, |ws, window, cx| ws.open_files_menu(path.clone(), false, gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0)), window, cx));
    assert!(drawn(cx, *handle, "files-menu-").contains(&"files-menu-view-head".to_string()), "{:?}", drawn(cx, *handle, "files-menu-"));

    click(cx, *handle, "files-menu-", "files-menu-view-head");
    settle(cx, *handle);

    assert_eq!(said(cx, &opened), "one\nTWO\nthree\nfour", "the file of the last commit, and not what is in the folder");
    let text = described(cx, &opened);
    assert!(text.contains("preview at: HEAD ("), "{text}");
    assert!(text.contains("preview: a.txt (19 B) text, 4 lines, 4 drawn"), "the size is the commit's: {text}");
    // The line under the head says where it is from and that it is read only; the buttons that act on the file of the folder are not there.
    let names = drawn(cx, *handle, "file-preview-");
    assert!(names.contains(&"file-preview-at-note".to_string()), "{names:?}");
    assert!(!names.contains(&"file-preview-send".to_string()), "no adding to a prompt: it is not that file: {names:?}");
    assert!(drawn(cx, *handle, "preview-").contains(&"preview-close".to_string()));
    assert!(!drawn(cx, *handle, "preview-").contains(&"preview-more".to_string()), "no menu of the file of the folder");
    opened.2.read_with(cx, |ws, _| {
        let preview = ws.files.card.preview.as_ref().expect("open");
        assert_eq!(preview.at_name("a.txt"), "a.txt @ HEAD");
        assert!(preview.follow.is_none() && !preview.tabular, "the disk is not looked at again");
    });

    // The folder is written to: what is shown is the commit's still, and a look at the disk finds nothing to read.
    std::fs::write(&path, "written after\n").unwrap();
    with(cx, &opened, |ws, _, cx| ws.preview_follow(true, cx));
    assert_eq!(said(cx, &opened), "one\nTWO\nthree\nfour");
    // Esc puts it away, as it does any file.
    cx.update_window(*handle, |_, window, cx| window.press("escape", cx)).unwrap();
    settle(cx, *handle);
    assert!(!the_viewer_has_a_file(cx, &opened));
}

#[test]
fn a_file_of_the_folder_that_is_not_changed_has_no_line_for_the_last_commit_and_one_of_another_computer_has_none_either() {
    let keys = |dir: bool, far: bool, changed: bool| -> Vec<String> {
        Workspace::files_menu_items(dir, far, changed, &Who::Nobody, None).into_iter().map(|(_, key, _)| key).collect()
    };
    assert!(keys(false, false, true).contains(&"view-head".to_string()));
    assert!(!keys(false, false, false).contains(&"view-head".to_string()), "a file git has not found changed is what the commit has");
    assert!(!keys(false, true, true).contains(&"view-head".to_string()), "the git of another computer is not asked from here");
    assert!(!keys(true, false, true).contains(&"view-head".to_string()), "a folder is not shown at a revision");
    let items = Workspace::files_menu_items(false, false, true, &Who::Nobody, None);
    let line = items.iter().find(|(_, key, _)| key == "view-head").expect("the line");
    assert_eq!((line.0.as_str(), line.2), ("View at HEAD", FilesDo::ViewAtHead));
}

#[gpui_kit::test]
fn the_palette_command_is_offered_while_a_file_is_open_and_lists_head_and_the_commits_that_touched_it_and_the_one_picked_is_shown(cx: &mut TestAppContext) {
    let Some(project) = project("at-palette") else { return };
    let opened = open(cx, &project.root, &[]);
    let (_, handle, view) = &opened;
    let listed = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            view.read(cx).palette_entries(cx).iter().any(|entry| matches!(entry.choice, crate::palette::Choice::Command(crate::palette::Command::OpenFileAtRevision)))
        })
    };
    assert!(!listed(cx), "with no file open there is no file to show at a revision");

    let path = project.root.join("a.txt");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&path, window, cx));
    assert_eq!(said(cx, &opened), "one\nTWO\nthree\nfour\nnot committed", "the file of the folder, as it always was");
    assert!(listed(cx));

    // The keys of the palette: its words, then Enter on the command; what git says of the file comes out of the way of the window.
    cx.simulate_keystrokes(*handle, "cmd-shift-p");
    settle(cx, *handle);
    cx.simulate_keystrokes(*handle, "o p e n space f i l e space a t space r e v");
    settle(cx, *handle);
    cx.simulate_keystrokes(*handle, "enter");
    settle(cx, *handle);
    settle(cx, *handle);
    let rows = drawn(cx, *handle, "palette-revision-");
    assert_eq!(rows, ["palette-revision-0", "palette-revision-1", "palette-revision-2"], "HEAD, and the two commits that touched the file");
    let text = described(cx, &opened);
    assert!(text.contains("Show the file at") || text.contains("HEAD"), "{text}");
    for name in ["HEAD", &project.second[..7], &project.first[..7]] {
        assert!(text.contains(&format!(" {name}\n")), "the row {name} is in the list: {text}");
    }

    // The second row is the commit before HEAD, which has the file as it was: the first commit's.
    click(cx, *handle, "palette-revision-", "palette-revision-2");
    settle(cx, *handle);
    assert_eq!(said(cx, &opened), "one\ntwo\nthree", "the file as the first commit has it");
    let text = described(cx, &opened);
    assert!(text.contains(&format!("preview at: {} (a.txt)", &project.first[..7])), "{text}");
    assert!(cx.update(|cx| view.read(cx).palette.is_none()), "the list went away with the choice");
}

#[gpui_kit::test]
fn a_file_that_was_not_there_yet_a_folder_and_a_revision_that_is_not_there_are_each_a_line_and_an_option_is_no_revision(cx: &mut TestAppContext) {
    let Some(project) = project("at-lines") else { return };
    let opened = open(cx, &project.root, &["a.txt"]);
    let made = project.root.join("made-by-an-option");
    let b = project.root.join("src/b.txt");

    with(cx, &opened, |ws, window, cx| ws.preview_open_at(&b, &project.first, window, cx));
    assert_eq!(said(cx, &opened), format!("said: This file did not exist at {}.", &project.first[..7]));
    assert!(described(cx, &opened).contains("preview at: "), "it is still the viewer at a revision, with the quiet line and no buttons for the folder");

    with(cx, &opened, |ws, window, cx| ws.preview_open_at(&project.root.join("a.txt"), "nonesuch", window, cx));
    assert_eq!(said(cx, &opened), "said: There is no revision nonesuch in this project.");

    // An option, a path and a range are not revisions, and git is not run with them.
    for rev in [format!("--output={}", made.display()), "HEAD:a.txt".to_string(), "HEAD..HEAD".to_string(), "-p".to_string(), String::new()] {
        with(cx, &opened, |ws, window, cx| ws.preview_open_at(&project.root.join("a.txt"), &rev, window, cx));
        assert!(said(cx, &opened).starts_with("said: There is no revision "), "{rev:?}: {}", said(cx, &opened));
    }
    assert!(!made.exists(), "an option was handed to git");

    // A folder at a place that is a file now, and a binary file as the commit has it.
    with(cx, &opened, |ws, window, cx| ws.preview_open_at(&project.root.join("src"), "HEAD", window, cx));
    assert_eq!(said(cx, &opened), "said: At HEAD this is a folder, not a file.");
    with(cx, &opened, |ws, window, cx| ws.preview_open_at(&project.root.join("logo.bin"), "HEAD", window, cx));
    assert_eq!(said(cx, &opened), "binary");
}

#[gpui_kit::test]
fn a_folder_that_is_no_repository_says_so_where_the_file_would_be(cx: &mut TestAppContext) {
    let plain = Scratch::new("at-norepo");
    let root = plain.create().to_path_buf();
    std::fs::write(root.join("a.txt"), "text\n").unwrap();
    let opened = open(cx, &root, &["a.txt"]);
    let path = root.join("a.txt");
    with(cx, &opened, |ws, window, cx| ws.preview_open_at(&path, "HEAD", window, cx));
    assert!(said(cx, &opened).starts_with("said: It cannot be read: "), "{}", said(cx, &opened));
}
