//! A project or a folder that was too large to be read whole is said once, in a quiet line (`say_large_folders`): the files, the search and the offers of the Threads work with a part of it, and a person should
//! know that it is not the whole. What makes a folder large (the time and the number of files that a walk may take) is in `disk_large_tests`.

use super::*;
use crate::testkit::steps::with;
use crate::workspace::asleep_watch_tests::thread_window;
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

#[gpui_kit::test]
fn a_folder_that_was_found_large_is_said_once_and_a_second_one_is_said_beside_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = thread_window(cx, &[7400]);
    let told: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                log.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    // What the window said of its own accord before the test began is not the test's.
    with(cx, handle, &workspace, |ws, _, cx| ws.say_large_folders(cx));
    told.borrow_mut().clear();

    crate::disk::note_large(Path::new("/work/spool"));
    with(cx, handle, &workspace, |ws, _, cx| ws.say_large_folders(cx));
    assert_eq!(told.borrow().len(), 1, "a folder that was found large is said to be: {:?}", told.borrow());
    assert!(told.borrow()[0].contains("spool") && told.borrow()[0].ends_with("is large: only part of it is listed."), "{:?}", told.borrow());

    // The same folder found large again (the walk is made at every look) is not said again; another one is.
    crate::disk::note_large(Path::new("/work/spool"));
    crate::disk::note_large(Path::new("/work/archive"));
    with(cx, handle, &workspace, |ws, _, cx| ws.say_large_folders(cx));
    assert_eq!(told.borrow().len(), 2, "one more, for the other folder: {:?}", told.borrow());
    assert!(told.borrow()[1].contains("archive"), "{:?}", told.borrow());

    // The home is not walked at all (`disk::too_wide_to_index`), so what is said of it is not that a part of it is listed.
    crate::disk::note_large(&crate::os_paths::home_dir());
    with(cx, handle, &workspace, |ws, _, cx| ws.say_large_folders(cx));
    assert_eq!(told.borrow().len(), 3, "the home is said too: {:?}", told.borrow());
    assert!(!told.borrow()[2].contains("only part of it is listed"), "no part of the home is listed: {:?}", told.borrow());

    // And nothing is said when nothing was found.
    with(cx, handle, &workspace, |ws, _, cx| ws.say_large_folders(cx));
    assert_eq!(told.borrow().len(), 3);
}
