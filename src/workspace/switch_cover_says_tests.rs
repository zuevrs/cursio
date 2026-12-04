//! What a switch had to say of how its form began, when the form never came up.
//!
//! A switch keeps a few quiet lines for the moment its form has drawn (`Switching::then_says`: the folder that is gone, and what the Thread keeps of the choices made on a
//! screen on another Computer). A form that does not come up never says them, and the card that stood in its place had only its own failure: a person who was told that the
//! screen did not open was not told the reason that the window already knew. Under the card of a pane that ended before the form was up the lines stand in the quiet size,
//! between the failure and the way back; where the card gave the wait up and went out they follow the note that says so. Each is said once. The panes are stand-ins
//! (`switch_unwritten_tests`, `switch_back_tests`): nothing is spawned.

use super::popover_kit;
use super::switch_back_tests::scene as claude_scene;
use super::switch_unwritten_tests::{folder, homes_in, let_card_in, note_of, scene as thread_scene, session_of, stand_in_wrote, with};
use super::*;
use crate::sessions::Product;
use gpui_kit::TestAppContext;

/// What a switch says of a folder that is gone (the words of `Workspace::folder_gone_words`), as they stand in a line.
const FOLDER_GONE: &str = "is not there any more, so this pane started somewhere else";
/// What a switch from a screen on another Computer says of the choices made on it.
const KEPT_CHOICES: &str = "is not read here, so the Thread keeps the choices it had.";

/// How many times `words` stand in `text`.
fn times(text: &str, words: &str) -> usize {
    text.matches(words).count()
}

/// The pane `pane` stood nowhere for `by`: the card waited for a form that moved nothing, counted from the last look that saw a change.
fn quiet_for(ws: &mut Workspace, pane: PaneId, by: Duration) {
    let long_ago = Instant::now().checked_sub(by).expect("the clock is older than that");
    let held = ws.panes.get_mut(&pane).and_then(|pane| pane.switching.as_mut()).expect("the pane is switched");
    held.since = long_ago;
    held.moved = long_ago;
}

/// The pane `pane` ended before its form was up: the card of a start that failed.
fn ends(ws: &mut Workspace, pane: PaneId, cx: &mut Context<Workspace>) {
    ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.exited = Some(3));
    let_card_in(ws, pane, Duration::from_millis(400));
    ws.watch_switch(pane, cx);
}

#[gpui_kit::test]
fn the_card_of_a_form_that_did_not_come_up_says_what_the_switch_knew_under_its_failure_once_each(cx: &mut TestAppContext) {
    // A Thread in a folder that is deleted while it is open goes to the agent's own screen, and the screen ends before it is up.
    let dir = folder("says-under-failure");
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    stand_in_wrote(&homes_in(&dir), &root, Product::Claude, &session, 1);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (guard, handle, workspace) = thread_scene(cx, 170, Product::Claude, &session, &root);
    std::fs::remove_dir_all(&root).unwrap();
    let screen = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(170, None, false, window, cx);
        let screen = ws.tabs[0].focused;
        assert_ne!(screen, 170, "the press switched");
        ends(ws, screen, cx);
        screen
    });
    let seen = popover_kit::spots(cx, handle, "switch-cover");
    with(cx, handle, &workspace, |ws, _, cx| {
        let report = ws.switching_report(screen, cx).expect("the pane is still switched");
        assert!(report.contains(r#"failed "Claude Code did not open in Terminal""#), "{report}");
        assert_eq!(times(&report, FOLDER_GONE), 1, "the folder that is gone is said once, under the failure: {report}");
        assert!(report.find("failed").unwrap() < report.find(FOLDER_GONE).unwrap(), "and after it: {report}");
    });
    // It is drawn, in a place of its own between the failure and the way back, and no wider than a line of the Thread's own states.
    let says = seen.get("switch-cover-says").unwrap_or_else(|| panic!("the line is drawn: {seen:?}"));
    let back = seen.get("switch-cover-back").unwrap_or_else(|| panic!("the way back is drawn: {seen:?}"));
    assert!(says[3] > 0.0 && says[2] <= 420.5, "{says:?}");
    assert!(says[1] + says[3] <= back[1] + 0.5, "the line is above the button: {says:?} {back:?}");
    drop(guard);

    // The screen of an agent on another Computer, which the Thread keeps the choices of, ends the same way. It is told in the pass of the press itself, as the other tests of a start that
    // fails tell it: a Thread that is made at once is drawn from its first frame and has no card of its own to fail.
    let (guard, handle, workspace) = claude_scene(cx, 171, Form::Terminal, "says-remote", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.machine = Some("devbox".to_string());
        ws.switch_form_with(171, None, false, window, cx);
        let thread = ws.tabs[0].focused;
        assert_ne!(thread, 171, "the press switched");
        ends(ws, thread, cx);
        let report = ws.switching_report(thread, cx).expect("the pane is still switched");
        assert!(report.contains(r#"failed "The Thread did not open""#), "{report}");
        assert_eq!(times(&report, KEPT_CHOICES), 1, "what the Thread keeps is said once: {report}");
        assert!(report.contains("devbox"), "with the Computer named: {report}");
    });
    drop(guard);
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_card_that_gives_the_wait_up_says_what_the_switch_knew_in_the_note_that_follows_its_failure_once_each(cx: &mut TestAppContext) {
    // The same Thread, in the same folder that is gone: the screen is typed into a shell, and nothing moves for as long as the card waits.
    let dir = folder("says-gave-up");
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    stand_in_wrote(&homes_in(&dir), &root, Product::Claude, &session, 1);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (guard, handle, workspace) = thread_scene(cx, 172, Product::Claude, &session, &root);
    std::fs::remove_dir_all(&root).unwrap();
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(172, None, false, window, cx);
        let screen = ws.tabs[0].focused;
        assert_ne!(screen, 172, "the press switched");
        // The first look sees what there is, and the second finds that it has not moved for ten seconds.
        ws.watch_switch(screen, cx);
        quiet_for(ws, screen, Duration::from_secs(10));
        let said_before = ws.notes;
        ws.watch_switch(screen, cx);
        let note = note_of(ws, screen).expect("the card gives way and says why");
        assert!(note.starts_with("Claude Code did not open in Terminal after "), "{note}");
        assert_eq!(times(&note, FOLDER_GONE), 1, "the folder that is gone is said once, after the failure: {note}");
        assert!(note.find("This is the pane as it is.").unwrap() < note.find(FOLDER_GONE).unwrap(), "and after the words that give the wait up: {note}");
        assert_eq!(ws.notes, said_before + 1, "in ONE note: a second one would put the first away");
        // The looks that follow let the card go and the switch with it, and say nothing more.
        ws.panes.get_mut(&screen).and_then(|pane| pane.switching.as_mut()).expect("the pane is switched").left = Instant::now().checked_sub(Duration::from_secs(10));
        ws.watch_switch(screen, cx);
        ws.watch_switch(screen, cx);
        assert_eq!(ws.notes, said_before + 1, "once");
        assert_eq!(note_of(ws, screen), Some(note), "the note is the one that was said");
    });
    drop(guard);

    // A Thread that did not open on another Computer says what the screen's picks are, and the note is one note again.
    let (guard, handle, workspace) = claude_scene(cx, 173, Form::Terminal, "says-remote-gave-up", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.machine = Some("devbox".to_string());
        ws.switch_form_with(173, None, false, window, cx);
        let thread = ws.tabs[0].focused;
        assert_ne!(thread, 173, "the press switched");
        ws.watch_switch(thread, cx);
        quiet_for(ws, thread, Duration::from_secs(10));
        ws.watch_switch(thread, cx);
        let note = note_of(ws, thread).expect("the card gives way and says why");
        assert!(note.starts_with("The Thread did not open after "), "{note}");
        assert_eq!(times(&note, KEPT_CHOICES), 1, "what the Thread keeps is said once: {note}");
        assert!(note.find("This is the pane as it is.").unwrap() < note.find(KEPT_CHOICES).unwrap(), "{note}");
    });
    drop(guard);
    let _ = std::fs::remove_dir_all(&dir);
}
