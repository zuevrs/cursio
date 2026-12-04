//! A pane whose program is in the folder that was made for a Thread with no project is called by the two words of that folder, as its folder is said everywhere (`thread_scratch::display_name`): the name of its tab, the line
//! of its row and the card of its head. The path keeps the name that the folder has on the disk, and any other folder is called by its last part, as it always was.

use super::*;
use crate::config::TabTitle;
use crate::theme::{Appearance, Theme};
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::{AppContext as _, Entity, TestAppContext};

fn attached_pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let info = PaneInfo { scrollback: 100, ..pane_info_for_test(id) };
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

/// The pane's shell is in `cwd`: the folder it says, what it is called, and the path with the home written as `~`.
fn in_folder(terminal: &Entity<Terminal>, cwd: &std::path::Path, cx: &mut TestAppContext) -> (Option<String>, String, Option<String>) {
    cx.update(|cx| {
        terminal.update(cx, |t, _| {
            t.cwd = Some(cwd.to_path_buf());
            t.process = Some("zsh".to_string());
            t.tab_title = TabTitle::Generated;
            (t.folder(), t.heading(), t.short_dir())
        })
    })
}

#[gpui_kit::test]
fn a_pane_in_the_folder_of_a_thread_with_no_project_is_called_by_its_two_words(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(7164, cx);
    let dir = crate::thread_scratch::root().join("2026-11-26-1922-38f27d");
    let words = crate::thread_scratch::display_name(&dir).expect("a folder of a Thread has two words");
    let (folder, heading, path) = in_folder(&terminal, &dir, cx);
    assert_eq!(folder.as_deref(), Some(words.as_str()), "the folder that a row and the card of a tab say");
    assert_eq!(heading, words, "a shell is called by the folder it is in: the tab says the two words");
    assert!(path.as_deref().is_some_and(|path| path.ends_with("2026-11-26-1922-38f27d")), "the path keeps the name that the folder has on the disk: {path:?}");
    let (folder, heading, _) = in_folder(&terminal, std::path::Path::new("/tmp/billing-service"), cx);
    assert_eq!((folder.as_deref(), heading.as_str()), (Some("billing-service"), "billing-service"), "any other folder is its last part, as it was");
    let (folder, _, _) = in_folder(&terminal, &dir.join("src"), cx);
    assert_eq!(folder.as_deref(), Some("src"), "a folder inside the Thread's own is said by its own name");
}

/// A pane whose shell is at the root of a disk has no last part of a folder to be called by: it is called by the root, as the path of its row says it. On Windows that is the disk (`C:\`), which
/// the word of a Unix root (`/`) is not; where there is one root only, it is `/`, as it always was.
#[gpui_kit::test]
fn a_pane_at_the_root_of_a_disk_is_called_by_that_root_and_not_by_the_slash_of_another_system(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(7165, cx);
    let root = if cfg!(windows) { r"C:\" } else { "/" };
    let (folder, heading, path) = in_folder(&terminal, std::path::Path::new(root), cx);
    assert_eq!(folder.as_deref(), Some(root), "the folder that a row and the card of a tab say");
    assert_eq!(heading, root, "a shell is called by the folder it is in: the tab says the root");
    assert_eq!(path.as_deref(), Some(root), "and the path is the same root");
}
