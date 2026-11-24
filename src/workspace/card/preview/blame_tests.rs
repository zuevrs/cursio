//! `Show git blame` in the viewer of a file (`blame.rs`): the palette's row turns on a column beside the lines that says who wrote each of them, and turns it off again; a file that git has
//! no history of says so and leaves the column off; the column is asked for again when the file is read again. The window is GPUI's test platform over a repository that the test makes,
//! with two people to commit as; the commands go through the palette's own `run_command`.

use super::at_revision_tests::{Opened, described, open, settle, with};
use super::*;
use crate::palette::{Choice, Command};
use crate::testkit::scratch::Scratch;
use crate::workspace::popover_kit::drawn;
use gpui_kit::TestAppContext;

/// What a person's own git says, as `who` on `date`, with nothing of their settings.
fn git(dir: &Path, who: (&str, &str), args: &[&str]) {
    let mut command = std::process::Command::new(crate::disk::git().expect("git is here"));
    command
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"])
        .args(["-c", "core.hooksPath=/dev/null", "-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", who.0)
        .env("GIT_AUTHOR_EMAIL", "person@example.invalid")
        .env("GIT_AUTHOR_DATE", who.1)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    let output = crate::testkit::git::hermetic(&mut command).output().unwrap();
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
}

/// A project where `story.txt` was written by Ann (three lines), changed in its second line and given a fourth by Bo, and has a fifth that is not committed; `loose.txt` and `page.md` are
/// there too, `page.md` committed and `loose.txt` not. None where there is no git to make it with.
fn project(name: &str) -> Option<(Scratch, PathBuf)> {
    crate::disk::git()?;
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    let (ann, bo) = (("Ann Lee", "2024-01-02T10:00:00+0000"), ("Bo Chen", "2024-03-04T12:00:00+0000"));
    git(&root, ann, &["init", "-q"]);
    git(&root, ann, &["symbolic-ref", "HEAD", "refs/heads/main"]);
    std::fs::write(root.join("story.txt"), "one\ntwo\nthree\n").unwrap();
    std::fs::write(root.join("page.md"), "# Title\n\nSome words.\n").unwrap();
    git(&root, ann, &["add", "-A"]);
    git(&root, ann, &["commit", "-q", "-m", "Start the story"]);
    std::fs::write(root.join("story.txt"), "one\nTWO\nthree\nfour\n").unwrap();
    git(&root, bo, &["add", "-A"]);
    git(&root, bo, &["commit", "-q", "-m", "Shout the second line"]);
    std::fs::write(root.join("story.txt"), "one\nTWO\nthree\nfour\nfive\n").unwrap();
    std::fs::write(root.join("loose.txt"), "never committed\n").unwrap();
    Some((scratch, root))
}

fn toggle(cx: &mut TestAppContext, opened: &Opened) {
    with(cx, opened, |ws, window, cx| ws.run_command(Command::ToggleGitBlame, window, cx));
    // What git said comes back out of the way of the window, and a frame is drawn with it.
    settle(cx, opened.1);
}

/// The line that the harness says of the column, if it is there.
fn column(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    described(cx, opened).lines().find_map(|line| line.strip_prefix("preview blame: ").map(str::to_string))
}

/// The title of the palette's row while the file is read, none where the row is not listed.
fn row(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    opened.2.read_with(cx, |ws, cx| ws.palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(Command::ToggleGitBlame)).map(|entry| entry.title))
}

fn listed(cx: &mut TestAppContext, opened: &Opened) -> bool {
    row(cx, opened).is_some()
}

#[gpui_kit::test]
fn the_palette_turns_on_a_column_that_says_who_wrote_each_line_and_turns_it_off_again(cx: &mut TestAppContext) {
    let Some((_keep, root)) = project("blame-on-off") else { return };
    let opened = open(cx, &root, &[]);
    let path = root.join("story.txt");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&path, window, cx));
    assert_eq!(column(cx, &opened), None, "nothing is beside the lines until it is asked for");
    assert!(drawn(cx, opened.1, "file-preview-blame-").is_empty());
    let off = Command::ToggleGitBlame.title().to_string();
    assert_eq!(row(cx, &opened), Some(off.clone()), "the row says what a press does while the column is off");

    toggle(cx, &opened);
    let on = Command::ToggleGitBlame.title_while_on().expect("a switch has the title of its other state").to_string();
    assert_ne!(on, off);
    assert_eq!(row(cx, &opened), Some(on), "and the other while it is on");
    assert_eq!(column(cx, &opened).as_deref(), Some("5 lines by Ann Lee, Bo Chen, uncommitted"), "{}", described(cx, &opened));
    let cells = drawn(cx, opened.1, "file-preview-blame-");
    assert_eq!(cells.len(), 5, "one cell for each line: {cells:?}");
    assert!(cells.contains(&"file-preview-blame-1".to_string()) && cells.contains(&"file-preview-blame-5".to_string()));

    toggle(cx, &opened);
    assert_eq!(column(cx, &opened), None, "the second time puts it away");
    assert!(drawn(cx, opened.1, "file-preview-blame-").is_empty());
}

#[gpui_kit::test]
fn a_file_that_git_has_no_history_of_leaves_the_column_off(cx: &mut TestAppContext) {
    let Some((_keep, root)) = project("blame-loose") else { return };
    let opened = open(cx, &root, &[]);
    let path = root.join("loose.txt");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&path, window, cx));
    toggle(cx, &opened);
    assert_eq!(column(cx, &opened), None, "git says it has no such file in the last commit, and the column stays off: {}", described(cx, &opened));
    assert!(drawn(cx, opened.1, "file-preview-blame-").is_empty());
    let on = opened.2.read_with(cx, |ws, _| ws.files.card.preview.as_ref().is_some_and(|preview| preview.aids.blame.is_some()));
    assert!(!on, "and it is not left asking");
}

#[gpui_kit::test]
fn the_row_is_listed_only_while_a_file_that_shows_its_lines_is_open(cx: &mut TestAppContext) {
    let Some((_keep, root)) = project("blame-listed") else { return };
    let opened = open(cx, &root, &[]);
    assert!(Command::ALL.contains(&Command::ToggleGitBlame), "the palette has a row for it");
    assert!(!listed(cx, &opened), "no file is open");
    assert_eq!(Command::ToggleGitBlame.key_id(), None);
    assert_eq!(Command::ToggleGitBlame.shortcut(), None, "it has no key of its own");

    let story = root.join("story.txt");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&story, window, cx));
    assert!(listed(cx, &opened), "a text with its numbers");

    // A Markdown file is its text first, and as the page it makes there are no lines to put a column beside.
    let page = root.join("page.md");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&page, window, cx));
    assert!(listed(cx, &opened));
    with(cx, &opened, |ws, _, cx| ws.preview_flip(cx));
    assert!(!listed(cx, &opened), "the page has no lines");
    with(cx, &opened, |ws, _, cx| ws.preview_flip(cx));
    assert!(listed(cx, &opened));
}

#[gpui_kit::test]
fn a_file_that_is_read_again_is_asked_about_again(cx: &mut TestAppContext) {
    let Some((_keep, root)) = project("blame-again") else { return };
    let opened = open(cx, &root, &[]);
    let path = root.join("story.txt");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&path, window, cx));
    toggle(cx, &opened);
    assert_eq!(column(cx, &opened).as_deref(), Some("5 lines by Ann Lee, Bo Chen, uncommitted"));

    // Someone writes a sixth line: the viewer reads the file again, and the column is for six lines, not five.
    std::fs::write(&path, "one\nTWO\nthree\nfour\nfive\nsix\n").unwrap();
    with(cx, &opened, |ws, _, cx| ws.preview_follow(true, cx));
    settle(cx, opened.1);
    assert_eq!(column(cx, &opened).as_deref(), Some("6 lines by Ann Lee, Bo Chen, uncommitted"), "{}", described(cx, &opened));
    assert_eq!(drawn(cx, opened.1, "file-preview-blame-").len(), 6);
}
