//! The fixtures that the tests of the cards stand on: a long list of sessions, and the scale of a test's thread put back. The window that drew the panel of the sessions on its foot, with
//! the test that the list ends where that panel ends at every height and scale, went with the panel (his A1089a, `pack_retire_left_sessions_panel_1124`; a pin of the panel's look, which
//! rule 8 deletes with it: where the sessions' rows end is now where the list of tabs or the card of the strip ends, `session_scroll_tests`).

use super::*;
use crate::config::{Density, UiScale};

/// A list of `count` sessions in a folder, asked for as a hand asks for them (the card of the strip, or the group of the list, is open).
pub(super) fn seed_panel(ws: &mut Workspace, count: usize) {
    let root = PathBuf::from("/tmp/panel-foot-test");
    ws.files.tree = Some(files::Tree::far(root.clone()));
    ws.ask_for_the_sessions();
    // All that were read are listed (b3722: `more` is how many rows were asked for, so it is as many as can be read).
    ws.files.card.more = session_rows::READ_ALL;
    let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_791_800_000);
    let mut list = Vec::with_capacity(count);
    for ix in 0..count {
        list.push(sessions::Past {
            product: if ix % 2 == 0 { sessions::Product::Claude } else { sessions::Product::Codex },
            id: format!("foot-session-{ix:02}"),
            title: format!("Session {ix:02} of thirty in this folder"),
            cwd: root.clone(),
            at: base - Duration::from_secs(ix as u64 * 120),
            file: None,
            named: false,
            archived: false,
        });
    }
    ws.found.clear();
    ws.files.card.set_test_earlier(root, list);
}

/// The scale of this test's thread goes back to 100 whatever happens in the test (`scale.rs` keeps it for each thread in a test).
pub(super) struct Scaled;

impl Drop for Scaled {
    fn drop(&mut self) {
        crate::scale::set(UiScale(100), Density::Comfortable);
    }
}
