//! The stops of the Tab key that sit in an overlay over the panes (the file that is open, the change that is looked at), and which of the
//! names of the controls say so.

use super::of_overlay;

#[test]
fn the_buttons_of_the_open_file_and_of_the_change_that_is_looked_at_are_of_an_overlay_and_those_of_the_panels_are_not() {
    for name in [
        "file-preview-send",
        "preview-more",
        "preview-close",
        "preview-open-editor",
        "peek-close",
        "peek-prev-file",
        "peek-next-file",
        "peek-unified",
        "peek-split",
        "peek-menu",
        "peek-send-0",
        "peek-stage-3",
        "peek-revert-1",
    ] {
        assert!(of_overlay(name), "{name} is in an overlay: Esc on it puts the overlay away");
    }
    for name in ["card-files", "card-changes", "changes-fold", "changes-list", "files-tree", "files-close", "sessions-list", "ship-stage-all"] {
        assert!(!of_overlay(name), "{name} is a stop of a panel: Esc on it gives the keyboard back to the pane");
    }
}
