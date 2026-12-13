//! The words of the Review menu where no agent is ready: a sentence that does not end in a full stop (a note's last sentence has none).

use super::menu::NONE_READY;

#[test]
fn the_review_menu_with_no_agent_ready_ends_in_no_full_stop() {
    // The pin of the exact words went when they were recast (the logic that stays: a note's last sentence has no full stop).
    assert!(!NONE_READY.ends_with('.'), "a note's last sentence has no full stop");
}
