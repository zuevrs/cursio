//! The two menus of a head in a window in one row (design59, his A886 of 2026-11-15, «из списка ... надо все что касается таба вынести в меню которое при клике правой кнопки мыши вызывается.
//! иначе дикий перегруз»; his A949k of 2026-11-17, «не понял почему при скрытом сайдбаре ... треда превращаются в ... из сайдбара. что за баг»): the `...` of EVERY head is the pane's menu, the
//! first head's too, and so is the right button on the head. The window's lines (the bar's one menu and the list of notices) are the menu of a button of their own, `bar-more`, which only the
//! first head carries, before its own buttons. No line of the bar's is in the pane's menu; the list of notices is in both, for the dot that a `...` wears for a notice.
//!
//! A child of the file of the one row's tests: its window, its helpers and its words.

use super::*;

/// The lines of the bar's one menu, by the names they are known by: the window in these tests hides the board's button from the bar, and its list is away, so the funnel is a line too.
/// Mended to the new facts of main (rule 8): `Browser` is no line of the menu (`build294_browser_is_a_tab`: the browser is a tab) and the clock's line `sessions` always is, and first
/// in the table's order (`build311_horizontal_project_chip`, his A912a: the clock is drawn nowhere).
const THE_BARS: [&str; 6] = ["sessions", "side-eye", "bar-board", "bar-schedules", "bar-subscriptions", "settings"];

/// What the window's menu holds, in the order it shows it: the bar's lines and, before the settings, the list of notices.
const THE_WINDOWS: [&str; 7] = ["sessions", "side-eye", "bar-board", "bar-schedules", "bar-subscriptions", "notices", "settings"];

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

/// The keys of the lines of a pane's whole menu, the one that the right button on its head brings up and the `...` of every head.
fn pane_keys(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Vec<String> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(id, PaneMenuKind::Head, cx)).keys().into_iter().flatten().map(str::to_string).collect()
    })
}

/// The keys of the lines of the menu that the `bar-more` of a head opens where the head carries the window's lines: none where it carries none.
fn window_keys(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Vec<String> {
    cx.update(|cx| workspace.read(cx).window_groups_of(id, cx).into_iter().flatten().map(|line| line.key).collect())
}

/// Which of `of` are among `keys`, in the order of `of`.
fn held(keys: &[String], of: &[&'static str]) -> Vec<&'static str> {
    of.iter().copied().filter(|key| keys.iter().any(|line| line == key)).collect()
}

/// The keys of the lines that the open menu of a pane draws, as the scripts know them (`pane-menu-KEY`) and without the prefix.
fn open_menu_keys(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    spots(cx, handle, "pane-menu-").into_keys().map(|name| name.trim_start_matches("pane-menu-").to_string()).collect()
}

fn close_the_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_pane_menu(window, cx))).expect("the window is open");
    settle(cx);
}

/// A press of the right button on the middle of the control of this name, as the mouse makes it.
fn right_press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    spots(cx, handle, "");
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Right, position, modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input(),
            cx,
        );
        window.dispatch_event(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Right, position, modifiers: Default::default(), click_count: 1 }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
}

fn the_menu_of_the_pane_has_none_of_the_windows_lines(cx: &mut TestAppContext, first_is_a_thread: bool) {
    let (_guard, _handle, workspace) = one_row_with(cx, first_is_a_thread);
    let what = if first_is_a_thread { "Thread" } else { "Terminal" };
    let first = pane_keys(cx, &workspace, 100);
    assert!(["paste", "split-right", "zoom", "close"].iter().all(|key| first.iter().any(|line| line == key)), "{what}: it is the pane's menu: {first:?}");
    assert_eq!(held(&first, &THE_BARS), Vec::<&str>::new(), "{what}: the menu of the first pane holds lines of the bar's menu: {first:?}");
    // Mended to the new fact (his A949k, rule 8): the `...` of the first head opens this menu now, so the list of notices is a line of it as it is of every head's: the dot that the `...`
    // wears for a notice goes to a line of the menu that it opens. (It was the window's alone while the first head's `...` was the window's menu.)
    assert_eq!(held(&first, &["notices"]), ["notices"], "{what}: and the list of notices, which the dot of the `...` goes to: {first:?}");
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

fn the_windows_menu_has_the_windows_lines_and_none_of_the_panes(cx: &mut TestAppContext, first_is_a_thread: bool) {
    let (_guard, _handle, workspace) = one_row_with(cx, first_is_a_thread);
    let what = if first_is_a_thread { "Thread" } else { "Terminal" };
    let window = window_keys(cx, &workspace, 100);
    assert_eq!(window, THE_WINDOWS, "{what}: the first head's `bar-more` is the bar's lines and the list of notices, in the bar's order");
    let pane = pane_keys(cx, &workspace, 100);
    // Mended to the new fact (his A949k, rule 8): the list of notices is in both menus (a dot on the `...` goes to it), and it is the only line that is.
    let shared: Vec<&String> = window.iter().filter(|key| pane.contains(key)).collect();
    assert_eq!(shared, ["notices"], "{what}: the list of notices is the one line in both menus: {shared:?} of {window:?} and {pane:?}");
    assert_eq!(held(&window, &["paste", "split-right", "split-down", "zoom", "move", "break-out", "copy-pane-number", "copy-session-id", "manager-make", "close"]), Vec::<&str>::new(), "{what}: none of the pane's lines is in the window's menu: {window:?}");
    // The head that carries nothing of the window has no such menu and no button for it.
    assert!(window_keys(cx, &workspace, 101).is_empty(), "{what}: the second head carries no line of the window");
}

#[gpui_kit::test]
fn the_windows_menu_of_a_terminal_pane_has_none_of_the_panes_lines(cx: &mut TestAppContext) {
    the_windows_menu_has_the_windows_lines_and_none_of_the_panes(cx, false);
}

#[gpui_kit::test]
fn the_windows_menu_of_a_thread_pane_has_none_of_the_panes_lines(cx: &mut TestAppContext) {
    the_windows_menu_has_the_windows_lines_and_none_of_the_panes(cx, true);
}

/// His A1263a: while the drawer of the list that is put away is drawn, with the past rows in it, the window's menu has no line for the Sessions (their rows are in front of the person) and none for the
/// funnel (the drawer's foot has it); with the switch `Past sessions` off the Sessions are a line again, for the line is what turns the rows on. With the drawer down both lines are there, as the
/// tests above read them. The pane's own menu never had a line of the bar's, so it has none for the Sessions either.
#[gpui_kit::test]
fn the_windows_menu_has_no_line_for_the_sessions_while_the_drawer_shows_their_rows(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = one_row_with(cx, false);
    assert_eq!(window_keys(cx, &workspace, 100), THE_WINDOWS, "with the drawer down the window's menu has every line");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.bring_the_drawer(cx)));
    boxes(cx, handle);
    assert!(cx.update(|cx| workspace.read(cx).drawer_is_drawn()), "the drawer is drawn for this look");
    let without = |left_out: &[&str]| THE_WINDOWS.iter().copied().filter(|key| !left_out.contains(key)).collect::<Vec<_>>();
    assert_eq!(window_keys(cx, &workspace, 100), without(&["sessions", "side-eye"]), "with the rows in the drawer the menu has no line for the Sessions and none for the funnel");
    assert_eq!(held(&pane_keys(cx, &workspace, 100), &["sessions"]), Vec::<&str>::new(), "and the pane's own menu never had one");
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.sidebar.past = false;
            cx.notify();
        })
    });
    boxes(cx, handle);
    assert_eq!(window_keys(cx, &workspace, 100), without(&["side-eye"]), "with the switch off there are no rows to look at, and the Sessions have their line");
}

/// His A949k: one sign, one menu. The `...` of the first head opens the pane's menu as the `...` of the second does, the right button on the head opens the same, and the window's lines
/// have a button of their own in the first head alone.
#[gpui_kit::test]
fn the_dots_of_every_head_open_the_panes_menu_and_the_windows_door_opens_the_windows(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = one_row_with(cx, true);
    // Mended to the new fact (`fix_cut_make_agent_manager_menu_line_1119`): the menu of a pane no longer offers `Make this agent a Manager` (`manager-make`), the palette's row stays.
    let the_pane = ["paste", "split-right", "zoom", "close", "copy-session-id"];
    // The `...` of the first head: the pane's menu, and nothing of the bar's (the list of notices is in both, for the dot).
    press(cx, handle, "pane-move-100");
    let opened = open_menu_keys(cx, handle);
    assert_eq!(held(&opened, &the_pane), the_pane, "the `...` of the first head opens the pane's menu: {opened:?}");
    assert_eq!(held(&opened, &THE_BARS), Vec::<&str>::new(), "and none of the bar's lines: {opened:?}");
    let first = opened;
    close_the_menu(cx, handle, &workspace);
    // The right button on that head: the same menu.
    right_press(cx, handle, "pane-head-100");
    let opened = open_menu_keys(cx, handle);
    assert_eq!(held(&opened, &the_pane), the_pane, "the right button on the head opens the pane's menu: {opened:?}");
    assert_eq!(opened, first, "it is the menu that the `...` opened");
    close_the_menu(cx, handle, &workspace);
    // The `...` of the head that carries nothing of the window: the pane's menu, with the list of notices that its dot is a mark of.
    press(cx, handle, "pane-move-101");
    let opened = open_menu_keys(cx, handle);
    assert!(held(&opened, &["paste", "split-right", "zoom", "close"]).len() == 4 && held(&opened, &["notices"]) == ["notices"], "the other head's `...` opens the pane's menu: {opened:?}");
    assert_eq!(held(&opened, &THE_BARS), Vec::<&str>::new(), "and none of the bar's lines: {opened:?}");
    close_the_menu(cx, handle, &workspace);
    // The window's door, in the first head alone: the bar's lines and the list of notices, and nothing of the pane's.
    let seen = boxes(cx, handle);
    let door = *seen.get("bar-more").unwrap_or_else(|| panic!("the first head has the window's door: {:?}", names(&seen)));
    assert!(door[0] + door[2] <= seen["pane-move-100"][0], "it stands before the head's own buttons: {door:?} {:?}", seen["pane-move-100"]);
    assert!(door[0] + door[2] <= seen["pane-head-101"][0], "and it is in the first head, not in the second: {door:?} {:?}", seen["pane-head-101"]);
    press(cx, handle, "bar-more");
    let opened = open_menu_keys(cx, handle);
    assert_eq!(held(&opened, &THE_WINDOWS), THE_WINDOWS, "the window's door opens the window's menu: {opened:?}");
    assert_eq!(held(&opened, &the_pane), Vec::<&str>::new(), "and none of the pane's: {opened:?}");
    close_the_menu(cx, handle, &workspace);
    // A line of the window's menu does what it did: the list of notices opens, and the menu is gone.
    press(cx, handle, "bar-more");
    press(cx, handle, "pane-menu-notices");
    assert!(cx.update(|cx| workspace.read(cx).notices_list.open), "the list of notices is open");
    assert!(cx.update(|cx| workspace.read(cx).pane_menu.is_none()), "and the menu is closed");
}
