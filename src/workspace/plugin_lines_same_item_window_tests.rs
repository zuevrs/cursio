//! Plugins of one name that put one and the same item in the menu of the heads (`pane.menu`), while a menu stands open and one of them goes, is replaced or stops putting it. The menu is
//! made when it opens and the plugins go on, so a line of it can outlive what it asked for: a line of a plugin that is gone, or that no longer puts the item, asks nobody, neither the
//! plugin that took its place nor the one that says the same words for the same command; the line of the plugin that stands is still its own. The window is GPUI's test platform with
//! stand-in panes and stand-in plugins, as in the file above, and a press is read from the commands that the window asked of plugins.

use super::*;

/// Plugins that run under one name: what a person sees of any two of them is the same.
fn of_one_name(ids: &[&str]) -> Vec<PluginSummary> {
    ids.iter().map(|id| PluginSummary { name: "Same".into(), ..plugin(id, PluginStatus::Running) }).collect()
}

/// The server says that these plugins run and that each put the same item, with the same command, in the menu of the heads.
fn put_the_same_item(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, ids: &[&str]) {
    list(cx, handle, workspace, of_one_name(ids));
    for id in ids {
        put(cx, handle, workspace, id, PLACE_PANE_MENU, Some(PlaceChip { command: Some("board".into()), ..chip("Open the board") }));
    }
}

/// The menu of the head of the second pane is opened as a hand opens it, and the rows that it draws are returned.
fn open_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> Vec<String> {
    let at = gpui_kit::point(gpui_kit::px(100.0), gpui_kit::px(120.0));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_head_menu(92, at, window, cx))).expect("the window is open");
    drawn(cx, handle, "pane-menu-")
}

/// What the window asked of plugins, as (plugin, command), oldest first.
fn asked(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<(String, String)> {
    cx.update(|cx| workspace.read(cx).plugin_state.asked_lately())
}

fn board(plugin: &str) -> (String, String) {
    (plugin.to_string(), "board".to_string())
}

#[gpui_kit::test]
fn a_line_of_a_head_menu_that_stood_open_asks_nobody_after_its_plugin_went_or_was_replaced(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    put_the_same_item(cx, handle, &workspace, &["b", "c"]);
    // b is replaced by b2, of the same name and with the same item, while a menu that has the lines of b and c stands open.
    let rows = open_menu(cx, handle, &workspace);
    assert!(rows.contains(&"pane-menu-item-b".to_string()) && rows.contains(&"pane-menu-item-c".to_string()), "both lines are drawn: {rows:?}");
    put_the_same_item(cx, handle, &workspace, &["b2", "c"]);
    assert!(drawn(cx, handle, "pane-menu-").contains(&"pane-menu-item-b".to_string()), "the menu that stood open still has the line of b");
    click(cx, handle, "pane-menu-", "pane-menu-item-b");
    assert!(asked(cx, &workspace).is_empty(), "b is gone: neither b2, which says the same words for the same command, nor c was asked in its place");
    cx.update(|cx| assert!(workspace.read(cx).pane_menu.is_none(), "the menu is put away by the press all the same"));
    // A menu that is opened now has the lines of b2 and c, and b2 is asked for its own line alone.
    let rows = open_menu(cx, handle, &workspace);
    assert!(rows.contains(&"pane-menu-item-b2".to_string()) && !rows.contains(&"pane-menu-item-b".to_string()), "the menu of now: {rows:?}");
    click(cx, handle, "pane-menu-", "pane-menu-item-b2");
    assert_eq!(asked(cx, &workspace), [board("b2")]);
    // b2 goes too, with nobody in its place, while a menu that has its line stands open: nobody is asked.
    open_menu(cx, handle, &workspace);
    put_the_same_item(cx, handle, &workspace, &["c"]);
    click(cx, handle, "pane-menu-", "pane-menu-item-b2");
    assert_eq!(asked(cx, &workspace), [board("b2")], "the line of a plugin that is gone asked nobody");
    // The line of c, which stands, is still asked from a menu that was opened before another plugin of the same name went.
    put_the_same_item(cx, handle, &workspace, &["b2", "c"]);
    open_menu(cx, handle, &workspace);
    put_the_same_item(cx, handle, &workspace, &["c"]);
    click(cx, handle, "pane-menu-", "pane-menu-item-c");
    assert_eq!(asked(cx, &workspace), [board("b2"), board("c")]);
}

#[gpui_kit::test]
fn a_line_of_a_head_menu_that_stood_open_asks_nobody_after_its_plugin_took_the_item_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    put_the_same_item(cx, handle, &workspace, &["b", "c"]);
    // b goes on running but takes the item away while a menu that has its line stands open: it is asked nothing for a line that it no longer puts.
    open_menu(cx, handle, &workspace);
    put(cx, handle, &workspace, "b", PLACE_PANE_MENU, None);
    click(cx, handle, "pane-menu-", "pane-menu-item-b");
    assert!(asked(cx, &workspace).is_empty(), "b no longer puts the item, and c, which says the same words, is not asked for it");
    // The line of c is its own from a menu that was opened before b took its item away.
    put_the_same_item(cx, handle, &workspace, &["b", "c"]);
    open_menu(cx, handle, &workspace);
    put(cx, handle, &workspace, "b", PLACE_PANE_MENU, None);
    click(cx, handle, "pane-menu-", "pane-menu-item-c");
    assert_eq!(asked(cx, &workspace), [board("c")]);
    // b puts the item again, and a menu that is opened then has its line, which asks b.
    put_the_same_item(cx, handle, &workspace, &["b", "c"]);
    open_menu(cx, handle, &workspace);
    click(cx, handle, "pane-menu-", "pane-menu-item-b");
    assert_eq!(asked(cx, &workspace), [board("c"), board("b")]);
}
