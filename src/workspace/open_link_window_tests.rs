//! What the window does for a `cursio://` link (`deeplink`, `Workspace::open_link`): a Thread of its own opens, so that what the person was writing in another
//! one is not touched and the words are plainly the link's; and a link that cannot be taken says why in the corner of the pane and opens nothing. Nothing is
//! sent either way: the words go on the line of the Thread when it is up (`put_on_line_when_up`, the way Ask agent puts them).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::AcpAgentConfig;
use crate::deeplink::{Handed, Link, Refusal};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeSet;
use std::time::Duration;

pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A window with one tab of one stand-in pane, in a folder that is there, and an agent that a new Thread may start (the only one there is, the default; it is `sh`
/// under a made-up name and nothing is started: the session is closed).
pub(super) fn open(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.builtin_agents = Some(false);
        ws.config.own_acp = vec![AcpAgentConfig { name: "Stand In".into(), command: crate::testkit::PROGRAM_HERE.into(), ..Default::default() }];
        ws.config.default_chat_agent = Some("Stand In".into());
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        let (terminal, folder) = (ws.panes[&1].terminal.clone(), std::env::temp_dir());
        terminal.update(cx, |terminal, _| terminal.cwd = Some(folder));
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

pub(super) fn give(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, handed: Handed) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_link(handed, window, cx))).expect("the window is open");
    settle(cx, handle);
}

pub(super) fn tabs(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).tabs.len())
}

/// What the corner of a pane says, and whether it is a trouble.
pub(super) fn note_of(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Option<(String, bool)> {
    cx.update(|cx| view.read(cx).panes[&pane].note.as_ref().map(|note| (note.text.clone(), note.bad)))
}

#[gpui_kit::test]
fn a_link_with_words_opens_a_thread_of_its_own_with_the_default_agent_and_leaves_the_tab_it_came_in_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    assert_eq!(tabs(cx, &view), 1);
    give(cx, handle, &view, Ok(Link::Prompt("fix the build".to_string())));
    assert_eq!(tabs(cx, &view), 2, "the link opened a tab");
    let (active, typed) = cx.update(|cx| {
        let ws = view.read(cx);
        (ws.active, ws.focused_pane().and_then(|pane| pane.terminal.read(cx).initial_command().map(str::to_string)))
    });
    assert_eq!(active, 1, "the new Thread is the one in front");
    assert!(typed.as_deref().is_some_and(|line| line.contains("acp") && line.contains("Stand In")), "the Thread is the default agent's: {typed:?}");
    assert_eq!(note_of(cx, &view, 1), None, "the tab the link came in is not spoken in");
}

#[gpui_kit::test]
fn a_link_that_cannot_be_taken_says_why_in_the_corner_of_the_pane_and_opens_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    let all = [
        Refusal::Malformed,
        Refusal::TooLong,
        Refusal::Unknown,
        Refusal::NoText,
        Refusal::TooMuchText,
        Refusal::Hidden,
        Refusal::NotAPullRequest,
        Refusal::NoServer,
        Refusal::BadName,
        Refusal::NotAThread,
        Refusal::NotAFolder,
        Refusal::NotAnAgent,
    ];
    let mut sentences = BTreeSet::new();
    for refusal in all {
        give(cx, handle, &view, Err(refusal));
        assert_eq!(tabs(cx, &view), 1, "{refusal:?} opened nothing");
        let (text, bad) = note_of(cx, &view, 1).unwrap_or_else(|| panic!("{refusal:?} was not told"));
        assert!(bad, "{refusal:?} is a trouble");
        assert!(text.starts_with("That link") && text.ends_with('.'), "{refusal:?} is a sentence about the link: {text:?}");
        sentences.insert(text);
    }
    assert_eq!(sentences.len(), all.len(), "each reason has words of its own: {sentences:?}");
}
