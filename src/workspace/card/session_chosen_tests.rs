//! Choosing several rows of the Sessions list at once (b3713). A click with the secondary key (Command on a Mac, Control on a PC) chooses a row or lets it go, a click with Shift
//! chooses the rows from the one clicked last to this one, and the bar over the list does one thing to all the chosen rows: archives them, brings them back from the fold, or marks the
//! agents among them as read. Real clicks and keys, in a window of GPUI's test platform with stand-in panes.

use super::session_archive_tests::{ROOT, described, mark_of, panel, past, settle};
use super::session_flat_tests::panel_at_work;
use super::session_keys_tests::{focus_the_list, press_key};
use super::session_read_tests::say;
use super::*;
use crate::wire::AgentState;
use crate::workspace::popover_kit::{click, drawn, spots};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, InputEvent as _, Modifiers, TestAppContext};

/// The secondary key of the system the window follows, held alone: Command on a Mac, Control on a PC.
fn secondary_key() -> Modifiers {
    let pc = crate::keymap::windows::windows_keys();
    Modifiers { platform: !pc, control: pc, ..Default::default() }
}

fn shift_key() -> Modifiers {
    Modifiers { shift: true, ..Default::default() }
}

/// A click on the middle of the row of this name with `keys` held, through the real input path.
fn click_with(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str, keys: Modifiers) {
    spots(cx, handle, "session-");
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn: {:?}", drawn(cx, handle, "session-")));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: keys, click_count: 1, first_mouse: false }.to_platform_input(),
            cx,
        );
        window.dispatch_event(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: keys, click_count: 1 }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// What the harness tells of the rows that are chosen: the line, or nothing while none is.
fn chosen_line(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    described(cx, view).lines().find(|line| line.starts_with("sessions chosen")).unwrap_or_default().to_string()
}

/// The place that the row of the agent of this pane has among the rows at work: the rows stand in the order of how urgent they are, and a row is told by its place.
fn row_of(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> usize {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let root = ws.sessions_root().expect("the panel is of a folder");
            ws.running_shown(&root, cx).iter().position(|line| line.agent.key.1 == pane).expect("the pane has a row")
        })
    })
}

fn attention(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| view.read(cx).panes[&pane].attention)
}

/// The agent of the pane is a Thread that finished while nobody looked: it has said hello, which keeps its row whatever its word is (a pane that has only a word is no agent once the
/// word is let go of), and the window rings for it.
fn finished_unseen(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        let hello = crate::chat::Event::Hello { who: "Claude Code".into(), cwd: ROOT.into(), ready: true, session: Some(format!("chosen-{pane}")) };
        terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Reset, hello], cx));
    });
    cx.run_until_parked();
    say(cx, view, pane, AgentState::Done);
    cx.update(|cx| view.update(cx, |ws, _| ws.panes.get_mut(&pane).expect("the pane").attention = true));
}

#[gpui_kit::test]
fn a_click_with_the_secondary_key_chooses_a_row_and_one_with_shift_the_rows_between_and_escape_lets_them_go(cx: &mut TestAppContext) {
    let list = vec![
        past("chosen-a1", "Fix the loader", 60),
        past("chosen-a2", "Write the changelog", 120),
        past("chosen-a3", "Tune the build", 180),
        past("chosen-a4", "Add the cache", 240),
        past("chosen-a5", "Move the notes", 300),
    ];
    let (_guard, handle, view) = panel(cx, 244.0, list);
    settle(cx, handle);
    assert_eq!(chosen_line(cx, &view), "", "nothing is chosen to begin with");
    assert!(drawn(cx, handle, "sessions-chosen").is_empty(), "and there is no bar");

    click_with(cx, handle, "session-earlier-1", secondary_key());
    assert_eq!(chosen_line(cx, &view), "sessions chosen: 1: Write the changelog");
    assert_eq!(drawn(cx, handle, "sessions-chosen-count"), ["sessions-chosen-count"], "the bar says how many");

    // Shift: the rows from the one clicked last to this one, both included.
    click_with(cx, handle, "session-earlier-3", shift_key());
    assert_eq!(chosen_line(cx, &view), "sessions chosen: 3: Write the changelog, Tune the build, Add the cache");
    // The key again on a chosen row lets it go, and the others stay.
    click_with(cx, handle, "session-earlier-2", secondary_key());
    assert_eq!(chosen_line(cx, &view), "sessions chosen: 2: Write the changelog, Add the cache");
    // A range turns about the row that was clicked last (the one that was just let go of), and the rows of it are the chosen and no others.
    click_with(cx, handle, "session-earlier-0", shift_key());
    assert_eq!(chosen_line(cx, &view), "sessions chosen: 3: Fix the loader, Write the changelog, Tune the build");

    // Escape, with the keyboard in the list, lets them all go; the list is as it was.
    focus_the_list(cx, handle, &view);
    press_key(cx, handle, "escape");
    assert_eq!(chosen_line(cx, &view), "", "Escape lets them go");
    assert!(drawn(cx, handle, "sessions-chosen").is_empty(), "and the bar goes");
    assert_eq!(drawn(cx, handle, "session-earlier-").len(), 5, "no row went anywhere");
}

#[gpui_kit::test]
fn the_bar_archives_the_rows_that_were_chosen_together_and_unarchives_them_together(cx: &mut TestAppContext) {
    let list = vec![
        past("chosen-b1", "Fix the loader", 60),
        past("chosen-b2", "Write the changelog", 120),
        past("chosen-b3", "Tune the build", 180),
        past("chosen-b4", "Add the cache", 240),
    ];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    click_with(cx, handle, "session-earlier-0", secondary_key());
    click_with(cx, handle, "session-earlier-2", secondary_key());
    assert_eq!(
        drawn(cx, handle, "sessions-chosen"),
        ["sessions-chosen-archive", "sessions-chosen-clear", "sessions-chosen-count"],
        "rows that are in the list can be archived, and none is in the fold to be brought back"
    );
    click(cx, handle, "sessions-chosen", "sessions-chosen-archive");
    for done in [&list[0], &list[2]] {
        assert!(mark_of(cx, &view, done).is_some_and(|mark| mark.hidden && mark.hidden_at > 0), "archived: {}", done.title);
    }
    for kept in [&list[1], &list[3]] {
        assert!(mark_of(cx, &view, kept).is_none(), "left alone: {}", kept.title);
    }
    let out = described(cx, &view);
    assert!(out.contains("sessions listed: 2 (0 pinned, 2 more archived)"), "{out}");
    assert_eq!(chosen_line(cx, &view), "", "what was chosen is let go of once it is done");
    assert!(drawn(cx, handle, "sessions-chosen").is_empty(), "and the bar goes with it");

    // The fold listed, the two that were archived are chosen: the bar offers to bring them back, and nothing else.
    click(cx, handle, "session-hidden", "session-hidden");
    click_with(cx, handle, "session-earlier-0", secondary_key());
    click_with(cx, handle, "session-earlier-2", secondary_key());
    assert_eq!(drawn(cx, handle, "sessions-chosen"), ["sessions-chosen-clear", "sessions-chosen-count", "sessions-chosen-unarchive"]);
    // A row that is in the list joins them: the bar has both lines, and each does its own rows.
    click_with(cx, handle, "session-earlier-1", secondary_key());
    assert_eq!(drawn(cx, handle, "sessions-chosen"), ["sessions-chosen-archive", "sessions-chosen-clear", "sessions-chosen-count", "sessions-chosen-unarchive"]);
    click(cx, handle, "sessions-chosen", "sessions-chosen-unarchive");
    assert!(mark_of(cx, &view, &list[0]).is_none() && mark_of(cx, &view, &list[2]).is_none(), "brought back: unarchiving leaves nothing of the mark");
    assert!(mark_of(cx, &view, &list[1]).is_none(), "the row that was in the list was not archived by it");
    assert_eq!(chosen_line(cx, &view), "");
}

#[gpui_kit::test]
fn the_bar_marks_the_agents_that_finished_and_were_chosen_as_read_and_a_click_with_no_key_lets_the_choice_go(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel_at_work(cx, &[("One", "Claude"), ("Two", "Claude"), ("Three", "Claude")], vec![past("chosen-c1", "An earlier session", 30)]);
    for pane in [2, 3] {
        finished_unseen(cx, &view, pane);
    }
    settle(cx, handle);
    let (two, three) = (row_of(cx, &view, 2), row_of(cx, &view, 3));
    click_with(cx, handle, &format!("session-running-{two}"), secondary_key());
    click_with(cx, handle, &format!("session-running-{three}"), secondary_key());
    assert!(chosen_line(cx, &view).starts_with("sessions chosen: 2: "), "{}", chosen_line(cx, &view));
    assert_eq!(
        drawn(cx, handle, "sessions-chosen"),
        ["sessions-chosen-clear", "sessions-chosen-count", "sessions-chosen-read"],
        "two agents that finished have Mark as read, and no session that is over is chosen to have Archive"
    );
    click(cx, handle, "sessions-chosen", "sessions-chosen-read");
    assert!(!attention(cx, &view, 2) && !attention(cx, &view, 3), "the window does not ring for either any more");
    assert_eq!(chosen_line(cx, &view), "", "and the choice is let go of");

    // A click with no key lets a choice go, as it does for the tabs, and goes to the agent as it always did.
    let (two, three) = (row_of(cx, &view, 2), row_of(cx, &view, 3));
    click_with(cx, handle, &format!("session-running-{two}"), secondary_key());
    assert!(chosen_line(cx, &view).starts_with("sessions chosen: 1: "), "{}", chosen_line(cx, &view));
    click_with(cx, handle, &format!("session-running-{three}"), Modifiers::default());
    assert_eq!(chosen_line(cx, &view), "");
}
