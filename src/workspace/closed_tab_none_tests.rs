//! `No tab was closed lately` is information, not a failure (b1887, his A613): asked for a tab to bring back when none was closed, the window
//! says it in the pane's corner as a plain note, without the red triangle and without the long time of a trouble. The panes are stand-ins
//! (`switch_back_tests`): nothing is started.

use super::SETTLED;
use super::switch_back_tests::{scene, with};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn asked_to_bring_back_a_tab_when_none_was_closed_the_window_says_so_as_a_plain_note(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 71, crate::agents::Form::Terminal, "none-closed", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        assert!(ws.closed.is_empty(), "nothing was closed in this window");

        // The key that brings back the latest one.
        ws.reopen_closed_tab(0, window, cx);
        let note = ws.panes[&71].note.as_ref().expect("the word is said in the pane's corner");
        assert_eq!(note.text, "No tab was closed lately");
        assert!(!note.bad, "it is no failure: no red triangle");
        assert!(note.plain, "and it is no success either: no tick, which would say that a tab came back");
        assert_eq!(note.lasts, SETTLED, "and it is gone in the short time of a note, not the long one of a trouble");

        // The list of the closed tabs, from the palette.
        ws.panes.get_mut(&71).expect("the pane").note = None;
        ws.open_closed_tabs(window, cx);
        let note = ws.panes[&71].note.as_ref().expect("the word is said again");
        assert_eq!(note.text, "No tab was closed lately");
        assert!(!note.bad && note.plain, "the list says it as a plain note too, with no mark");
        assert_eq!(note.lasts, SETTLED);
    });
}
