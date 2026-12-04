//! Where the program on this computer is the unified `cursor-agent`, the bridge between Cursor's two stores steps aside (`cursor_live::one_store`): its Thread and its screen keep ONE store of their own, so a
//! computer that Cursor's own program once filed `acp-sessions/` and `chats/` on must not look in them for a session of the unified program (it holds none) and begin the screen anew over a whole conversation.

use super::Product;
use super::cursor_live::{Job, bases_for_test, can_bridge, thread_written};
use crate::cursor_store::{Bases, Way};
use crate::testkit::scratch::fresh;
use crate::vendors::cursor::kind::{ProgramKind, forced};
use std::fs;

/// The id that the unified program gave a Thread's session (a plain uuid, the name of its folder in `~/.grok/agent-host/sessions`).
const ID: &str = "54119ee1-4428-49dd-95fc-3d5e610933d1";

#[test]
fn where_the_unified_program_is_on_the_computer_the_stores_of_the_earlier_one_are_not_asked_about_its_sessions() {
    let root = fresh("cursor-live-unified");
    let folder = crate::os_fs::canonical(&root).unwrap();
    let base = root.join(".cursor");
    fs::create_dir_all(base.join("acp-sessions")).unwrap();
    fs::create_dir_all(base.join("chats")).unwrap();
    let _places = bases_for_test(Bases::one(&base));
    // Cursor's own program, and one that is not known yet: the folders are there and the session is not in them, which says something of the session.
    for kind in [ProgramKind::Legacy, ProgramKind::Unknown] {
        let _kind = forced(kind);
        assert!(!thread_written(Product::Cursor, ID), "{kind:?}: a session that its own store does not hold has nothing to go back to");
        for way in [Way::ToScreen, Way::ToThread] {
            assert!(can_bridge(way), "{kind:?} {way:?}");
            assert!(Job::new(way, Some(folder.clone()), ID.into(), None).is_some(), "{kind:?} {way:?}");
        }
    }
    let _kind = forced(ProgramKind::Unified);
    assert!(thread_written(Product::Cursor, ID), "the screen goes on from the session that the program itself keeps");
    for way in [Way::ToScreen, Way::ToThread] {
        assert!(!can_bridge(way), "{way:?}: nothing is brought from one store to the other");
        assert!(Job::new(way, Some(folder.clone()), ID.into(), None).is_none(), "{way:?}: no job, so the pane is not held and its screen is not begun anew");
    }
}
