//! What the window tells the roster over a Manager's field of the helpers whose agent has gone quiet while at work (`Workspace::quiet_helpers`, read by `chat_family`): a helper is told
//! as quiet when its own Thread was told by its engine that the agent has been silent for longer than it may, and not once the agent speaks again, or, where the Thread says nothing, when
//! the server counts a quarter of an hour of nothing printed; a helper that is not at work is never told as quiet.

use super::*;
use crate::chat::Event as Said;
use crate::workspace::door_tests::{pane_info, quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

/// A helper pane started by the Manager `parent`, running `process` and named `name`.
fn helper_of(parent: PaneId, id: PaneId, process: &str, name: &str) -> PaneInfo {
    PaneInfo { parent: Some(parent), process: process.to_string(), name: Some(name.to_string()), ..pane_info(id) }
}

fn hello() -> Said {
    Said::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: None }
}

/// A window whose tab 0 is the Manager in pane 4, with the helpers `ids` adopted as its own (`LAUNCHED_FROM` and after), each a pane the server does not know.
fn manager_with(cx: &mut TestAppContext, ids: &[PaneId]) -> (crate::probe::WindowGuard, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.orchestration.helpers_open = crate::config::HelpersOpen::Beside;
        tab_of(&mut ws, &[4], "omp", window, cx);
        ws.active = 0;
        ws
    });
    for id in ids {
        cx.update_window(handle, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.adopt(&helper_of(4, *id, "omp", &format!("omp-{id}")), window, cx);
                ws.session.unregister(*id);
            });
            window.render_frame(cx);
        })
        .unwrap();
    }
    (guard, workspace)
}

/// What the pane's Thread hears from its agent's program.
fn tell(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, events: &[Said]) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(events, cx)));
}

/// The helpers that the roster over pane 4's field is told are quiet.
fn quiet(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<(u32, u64)> {
    cx.update(|cx| workspace.read(cx).chat_family(4, cx).quiet)
}

/// Whether `found` is the one helper `pane`, quiet for the `told` seconds that its Thread was told and the moments of the test since (the Thread counts on from the time it was told).
fn is_quiet_for(found: &[(u32, u64)], pane: u32, told: u64) -> bool {
    matches!(found, [(who, secs)] if *who == pane && (told..told + 30).contains(secs))
}

#[gpui_kit::test]
fn a_helper_at_work_whose_thread_was_told_its_agent_is_silent_is_told_as_quiet_until_it_speaks_again(cx: &mut TestAppContext) {
    let helper = crate::wire::LAUNCHED_FROM;
    let (_guard, workspace) = manager_with(cx, &[helper]);
    tell(cx, &workspace, helper, &[Said::Reset, hello(), Said::Started]);
    assert_eq!(cx.update(|cx| workspace.read(cx).chat_family(4, cx).kids.len()), 1);
    assert_eq!(quiet(cx, &workspace), Vec::<(u32, u64)>::new(), "at work, and not told that it is silent");
    tell(cx, &workspace, helper, &[Said::Silent { secs: Some(150) }]);
    let found = quiet(cx, &workspace);
    assert!(is_quiet_for(&found, helper, 150), "the engine says it has been silent for two and a half minutes: {found:?}");
    tell(cx, &workspace, helper, &[Said::Silent { secs: None }]);
    assert_eq!(quiet(cx, &workspace), Vec::<(u32, u64)>::new(), "the engine took the word back");
    tell(cx, &workspace, helper, &[Said::Silent { secs: Some(150) }]);
    tell(cx, &workspace, helper, &[Said::Said { text: "Back at it".into(), fresh: true }]);
    assert_eq!(quiet(cx, &workspace), Vec::<(u32, u64)>::new(), "a word of the agent ends the silence");
}

#[gpui_kit::test]
fn a_helper_that_is_not_at_work_is_never_told_as_quiet(cx: &mut TestAppContext) {
    let helper = crate::wire::LAUNCHED_FROM;
    let (_guard, workspace) = manager_with(cx, &[helper]);
    // The Thread was told of a silence but its turn is not on: nothing is at work to be quiet.
    tell(cx, &workspace, helper, &[Said::Reset, hello(), Said::Silent { secs: Some(300) }]);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.session.set_quiet_for_test(helper, Some(30))));
    assert_eq!(cx.update(|cx| workspace.read(cx).chat_family(4, cx).kids.len()), 1);
    assert_eq!(quiet(cx, &workspace), Vec::<(u32, u64)>::new());
}

#[gpui_kit::test]
fn a_helper_at_work_that_its_thread_says_nothing_of_is_told_as_quiet_by_the_minutes_the_server_counts(cx: &mut TestAppContext) {
    let helper = crate::wire::LAUNCHED_FROM;
    let (_guard, workspace) = manager_with(cx, &[helper]);
    tell(cx, &workspace, helper, &[Said::Reset, hello(), Said::Started]);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.session.set_quiet_for_test(helper, Some(20))));
    assert_eq!(quiet(cx, &workspace), vec![(helper, 20 * 60)], "the server counts twenty minutes of nothing printed");
    tell(cx, &workspace, helper, &[Said::Silent { secs: Some(150) }]);
    let found = quiet(cx, &workspace);
    assert!(is_quiet_for(&found, helper, 150), "what the Thread was told by its engine is what the row says: {found:?}");
    tell(cx, &workspace, helper, &[Said::Silent { secs: None }]);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.session.set_quiet_for_test(helper, None)));
    assert_eq!(quiet(cx, &workspace), Vec::<(u32, u64)>::new(), "the server took the word back");
}
