//! What a copy of a pane's selection says in the corner of the pane (`attention::note_copy`): `Copied` once, and a second copy inside the
//! time of the first begins the note again, with a time of its own: the timer of the first never takes the second's note away, and there
//! is never a pile of notes. Nothing selected is nothing copied, and nothing said. The window is GPUI's test platform with a stand-in pane
//! whose screen has words on it.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::TestAppContext;

const PANE: PaneId = 31;

/// What the pane's corner says and which note it is.
fn said(ws: &Workspace) -> Option<(u64, String)> {
    ws.panes[&PANE].note.as_ref().map(|note| (note.id, note.text.clone()))
}

/// The selection of the pane is copied, as the key of a copy does it: whether it copied anything.
fn copy(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| {
        let view = workspace.read(cx).panes[&PANE].view.clone();
        view.update(cx, |view, cx| view.copy_selection(cx))
    })
}

#[gpui_kit::test]
fn a_copy_says_copied_once_and_a_second_copy_inside_its_time_begins_the_note_again_and_never_stacks(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[PANE], "copy", window, cx);
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, _| {
            Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), b"copied-words\r\n");
        });
    });

    // Nothing is selected: nothing is copied, and the corner says nothing.
    assert!(!copy(cx, &workspace));
    cx.update(|cx| assert_eq!(said(workspace.read(cx)), None, "a copy of nothing is not told"));

    // The words are selected, and a copy says so once.
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.select_all());
    });
    assert!(copy(cx, &workspace));
    let (first, words) = cx.update(|cx| said(workspace.read(cx))).expect("a copy is told in the corner of its pane");
    assert!(words.starts_with("Copied"), "the word of the Thread's own copy: {words:?}");

    // Most of its time later a second copy begins the note again: another note, of the same words.
    cx.executor().advance_clock(NOTED - Duration::from_millis(300));
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(said(workspace.read(cx)).map(|(id, _)| id), Some(first), "the first note is still up"));
    assert!(copy(cx, &workspace));
    let (second, again) = cx.update(|cx| said(workspace.read(cx))).expect("the second copy is told");
    assert_ne!(second, first, "a note of its own, with a time of its own");
    assert_eq!(again, words);

    // The time at which the first note would have gone has passed: the second is not taken with it.
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(said(workspace.read(cx)).map(|(id, _)| id), Some(second), "the first one's timer does not take the second note"));

    // And its own time ends it: there is no note left and none that came back.
    cx.executor().advance_clock(NOTED);
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(said(workspace.read(cx)), None, "the note went when its own time did"));
}
