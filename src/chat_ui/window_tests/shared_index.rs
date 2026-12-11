//! The files of a folder are read once for all the Threads that work in it (`chat_ui::shared_index`): three panes in one project made three walks of it and held three lists of up to half a million paths. A Thread that
//! wants the files of a folder takes the list that another read lately, or waits for the walk that another has begun, and only a Thread that finds neither walks the folder. No agent runs.

use super::*;
use crate::chat_ui::shared_index::WALKS_HERE;
use std::sync::Arc;

/// Another Thread over the pane of the first, in the same window.
fn another_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>) -> Entity<ChatView> {
    cx.update_window(handle, |_, window, cx| {
        cx.new(|cx| {
            let mut view = ChatView::new(terminal.clone(), Theme::new(Appearance::Dark), "Menlo".into(), true, window, cx);
            view.draft_task = None;
            view.mentions = Default::default();
            view
        })
    })
    .expect("the window is open")
}

fn walks() -> usize {
    WALKS_HERE.with(std::cell::Cell::get)
}

#[gpui_kit::test]
fn two_threads_that_want_the_files_of_one_folder_make_one_walk_and_hold_one_list(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, first) = chat_window(cx, true, Vec::new());
    let second = another_thread(cx, handle, &terminal);
    let dir = crate::testkit::scratch::fresh("shared-walk");
    std::fs::write(dir.join("only_here.rs"), "pub fn one() {}\n").unwrap();
    let before = walks();
    // The second asks while the first is walking: it waits for that walk, and is told when it ends.
    first.update(cx, |view, cx| view.want_index(&dir, cx));
    second.update(cx, |view, cx| view.want_index(&dir, cx));
    cx.run_until_parked();
    assert_eq!(walks() - before, 1, "one walk was made for the two Threads");
    let (one, other) = (first.read_with(cx, |view, _| view.index.clone()), second.read_with(cx, |view, _| view.index.clone()));
    let (one, other) = (one.expect("the first has the files"), other.expect("the second has the files"));
    assert_eq!(*one, vec!["only_here.rs".to_string()]);
    assert!(Arc::ptr_eq(&one, &other), "and they hold the one list, not a copy each");
    assert!(second.read_with(cx, |view, _| view.indexing_for.is_none() && view.indexed_for.as_deref() == Some(dir.as_path())), "the second is not left waiting");
}

#[gpui_kit::test]
fn a_thread_that_comes_after_the_walk_took_its_list_at_once_and_one_that_asks_again_when_it_is_old_walks_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, first) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("shared-late");
    std::fs::write(dir.join("early.rs"), "").unwrap();
    first.update(cx, |view, cx| view.want_index(&dir, cx));
    cx.run_until_parked();
    let before = walks();
    let late = another_thread(cx, handle, &terminal);
    late.update(cx, |view, cx| view.want_index(&dir, cx));
    // No run of the executor between: the list is the one that stands, taken on the spot.
    assert!(late.read_with(cx, |view, _| view.index.is_some() && view.indexing_for.is_none()), "the list that another Thread read lately is taken at once");
    assert_eq!(walks(), before, "and no walk was made for it");
    let (one, other) = (first.read_with(cx, |view, _| view.index.clone()), late.read_with(cx, |view, _| view.index.clone()));
    assert!(Arc::ptr_eq(&one.unwrap(), &other.unwrap()), "it is the same list");
    // The files that the agent made since are in the list that a Thread that finds its own old reads again: it is no news to be given the one that it has.
    std::fs::write(dir.join("later.rs"), "").unwrap();
    let old = std::time::Instant::now().checked_sub(crate::chat_ui::view_offers::INDEX_FRESH + std::time::Duration::from_secs(1));
    first.update(cx, |view, _| view.indexed_at = old);
    first.update(cx, |view, cx| view.want_index(&dir, cx));
    cx.run_until_parked();
    assert_eq!(walks(), before + 1, "a Thread whose list is old walks the folder again");
    assert_eq!(first.read_with(cx, |view, _| view.index.as_ref().map(|files| files.len())), Some(2), "and has the file that was made since");
}
