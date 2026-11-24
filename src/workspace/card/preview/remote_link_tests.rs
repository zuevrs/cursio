//! `Copy remote URL` in a window (`remote_link.rs`): the palette's row and the line of the menu of a file put the link to the file on the clipboard, with the lines that were picked in it, and a file that
//! the remote does not have copies nothing and says what stopped it. The window is GPUI's test platform over a repository that the test makes, whose remote is on GitHub and has the commit on `main`
//! (the remote-tracking ref made by hand: nothing here reaches a network).

use super::at_revision_tests::{Opened, open, settle, with};
use super::*;
use crate::gitops::NoLink;
use crate::palette::{Choice, Command};
use crate::testkit::scratch::Scratch;
use crate::workspace::popover_kit::{click, drawn};
use gpui_kit::TestAppContext;

/// What a person's own git says, with an identity and with nothing of their settings.
fn git(dir: &Path, args: &[&str]) -> String {
    let mut command = std::process::Command::new(crate::disk::git().expect("git is here"));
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

/// A project of one commit (`a.txt`, four lines) that the remote has on `main`, and a file that is not committed. None where there is no git to make it with.
fn project(name: &str) -> Option<(Scratch, PathBuf, String)> {
    crate::disk::git()?;
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    git(&root, &["init", "-q"]);
    git(&root, &["symbolic-ref", "HEAD", "refs/heads/main"]);
    std::fs::write(root.join("a.txt"), "one\ntwo\nthree\nfour\n").unwrap();
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "first"]);
    let oid = git(&root, &["rev-parse", "HEAD"]);
    git(&root, &["remote", "add", "origin", "git@github.com:zuevrs/cursio.git"]);
    git(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(root.join("loose.txt"), "never committed\n").unwrap();
    Some((scratch, root, oid))
}

fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

/// The command, and what is asked out of the way of the window comes back.
fn run(cx: &mut TestAppContext, opened: &Opened) {
    with(cx, opened, |ws, window, cx| ws.run_command(Command::CopyRemoteLink, window, cx));
    settle(cx, opened.1);
}

fn listed(cx: &mut TestAppContext, opened: &Opened) -> bool {
    opened.2.read_with(cx, |ws, cx| ws.palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Command::CopyRemoteLink)))
}

#[gpui_kit::test]
fn the_palette_row_copies_the_link_to_the_file_that_is_read_and_to_the_lines_that_are_picked_in_it(cx: &mut TestAppContext) {
    let Some((_keep, root, oid)) = project("remote-link-palette") else { return };
    let opened = open(cx, &root, &[]);
    assert!(Command::ALL.contains(&Command::CopyRemoteLink), "the palette has a row for it");
    assert_eq!(Command::CopyRemoteLink.key_id(), None);
    assert_eq!(Command::CopyRemoteLink.shortcut(), None, "it has no key of its own");
    assert!(!listed(cx, &opened), "no file is read");

    let path = root.join("a.txt");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&path, window, cx));
    assert!(listed(cx, &opened), "a file of this computer is read");
    run(cx, &opened);
    let whole = format!("https://github.com/zuevrs/cursio/blob/{oid}/a.txt");
    assert_eq!(clipboard(cx).as_deref(), Some(whole.as_str()));

    // The lines that were picked in the viewer are in the link.
    with(cx, &opened, |ws, _, cx| {
        ws.preview_pick(2, false, cx);
        ws.preview_pick(3, true, cx);
    });
    run(cx, &opened);
    let lines = format!("{whole}#L2-L3");
    assert_eq!(clipboard(cx).as_deref(), Some(lines.as_str()));
}

#[gpui_kit::test]
fn a_file_the_remote_has_not_got_copies_nothing_and_the_pane_says_what_stopped_it(cx: &mut TestAppContext) {
    let Some((_keep, root, _)) = project("remote-link-stopped") else { return };
    let opened = open(cx, &root, &[]);
    let path = root.join("loose.txt");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&path, window, cx));
    run(cx, &opened);
    assert_eq!(clipboard(cx), None, "no link to a page that is not found");
    let note = opened.2.read_with(cx, |ws, _| ws.panes[&1].note.as_ref().map(|note| (note.bad, note.text.clone())));
    assert_eq!(note, Some((true, NoLink::NotThere.words())), "what stopped it is said as trouble");
}
