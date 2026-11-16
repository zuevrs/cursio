//! The two menus of a head in a window in one row (design59, his A886 of 2026-11-15, «из списка ... надо все что касается таба вынести в меню которое при клике правой кнопки мыши вызывается.
//! иначе дикий перегруз»): the `...` of the first head is the window's menu (the lines of the bar's one menu and the list of notices) and nothing of the pane's, and the right button on the head is the
//! pane's menu and nothing of the window's. No line is in both.
//!
//! A child of the file of the one row's tests: its window, its helpers and its words.

use super::*;

/// The lines of the bar's one menu, by the names they are known by: the window in these tests hides the board's button from the bar, and its list is away, so the funnel is a line too.
const THE_BARS: [&str; 6] = ["side-eye", "bar-board", "bar-browser", "bar-schedules", "bar-subscriptions", "settings"];

/// A window in one row whose first pane is a Thread or a Terminal, and the second one a Terminal.
fn one_row_with(cx: &mut TestAppContext, first_is_a_thread: bool) -> Scene {
    let hidden = Some(vec!["bar-board".to_string()]);
    let (guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, hidden, &[100, 101], |_| {});
    if first_is_a_thread {
        cx.update(|cx| {
            let terminal = workspace.read(cx).panes[&100].terminal.clone();
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[crate::chat::Event::Reset, crate::chat::Event::Hello { who: "OpenCode".into(), cwd: "/w/100".into(), ready: true, session: Some("sess-100".into()) }], cx);
            });
        });
        cx.run_until_parked();
    }
    run(cx, handle, &workspace, Command::HideTabList);
    boxes(cx, handle);
    (guard, handle, workspace)
}

/// The keys of the lines of a pane's whole menu, the one that the right button on its head brings up.
fn pane_keys(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Vec<String> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(id, PaneMenuKind::Head, cx)).keys().into_iter().flatten().map(str::to_string).collect()
    })
}

fn the_menu_of_the_pane_has_none_of_the_windows_lines(cx: &mut TestAppContext, first_is_a_thread: bool) {
    let (_guard, _handle, workspace) = one_row_with(cx, first_is_a_thread);
    let what = if first_is_a_thread { "Thread" } else { "Terminal" };
    let held = |keys: &[String], of: &[&'static str]| -> Vec<&'static str> { of.iter().copied().filter(|key| keys.iter().any(|line| line == key)).collect() };
    let first = pane_keys(cx, &workspace, 100);
    assert!(["paste", "split-right", "zoom", "close"].iter().all(|key| first.iter().any(|line| line == key)), "{what}: it is the pane's menu: {first:?}");
    assert_eq!(held(&first, &THE_BARS), Vec::<&str>::new(), "{what}: the menu of the first pane holds lines of the bar's menu: {first:?}");
    assert_eq!(held(&first, &["notices"]), Vec::<&str>::new(), "{what}: and the list of notices, which is the window's: {first:?}");
    // The head that carries no line of the window keeps what it had: the lines of the bar's menu are not in its menu either, and the list of notices is, for the dot of its `...`
    // says that something is waiting there and that is the one place that head has to open it from.
    let second = pane_keys(cx, &workspace, 101);
    assert_eq!(held(&second, &THE_BARS), Vec::<&str>::new(), "{what}: the menu of the second pane holds lines of the bar's menu: {second:?}");
    assert_eq!(held(&second, &["notices"]), ["notices"], "{what}: the second head keeps the list of notices: {second:?}");
}

#[gpui_kit::test]
fn the_menu_of_a_terminal_pane_has_none_of_the_windows_lines(cx: &mut TestAppContext) {
    the_menu_of_the_pane_has_none_of_the_windows_lines(cx, false);
}

#[gpui_kit::test]
fn the_menu_of_a_thread_pane_has_none_of_the_windows_lines(cx: &mut TestAppContext) {
    the_menu_of_the_pane_has_none_of_the_windows_lines(cx, true);
}
