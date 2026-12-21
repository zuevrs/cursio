//! The line that a plugin put under the field of every Thread (`composer.line`) and the item it put in the menu of every pane's head (`pane.menu`), in a window (b2607). The window is GPUI's
//! test platform with stand-in panes, and the plugins are stand-ins too: what a plugin sets reaches the window as the server tells it (`plugin_place`), a Thread is what its pane hears, and a press
//! is read from the commands that the window asked of plugins (`asked_lately`). Nothing is started, and no program of a plugin runs. A window that shows another Computer draws neither.

use super::chrome_window_tests::{a_thread, hear, scene};
use super::menus::{LineDo, PaneMenuKind, pane_menu_lines};
use super::pane_view::HeaderMenuDo;
use super::popover_kit::{click, drawn, spots};
use super::*;
use crate::plugin_proto::{PLACE_COMPOSER_LINE, PLACE_PANE_MENU, PlaceChip, PluginStatus, PluginSummary, Tone};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn plugin(id: &str, status: PluginStatus) -> PluginSummary {
    PluginSummary { id: id.into(), name: format!("Chips {id}"), status, ..PluginSummary::default() }
}

fn chip(text: &str) -> PlaceChip {
    PlaceChip { text: text.into(), ..PlaceChip::default() }
}

/// Frames are drawn, so that what changed is what the next read sees.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The server says which plugins there are.
fn list(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, plugins: Vec<PluginSummary>) {
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.set_plugins(plugins, cx)));
    frames(cx, handle);
}

/// The server says what `plugin` put in `place`, or that it took it away.
fn put(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, plugin: &str, place: &str, chip: Option<PlaceChip>) {
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.plugin_place(plugin.into(), place.into(), chip, cx)));
    frames(cx, handle);
}

/// The lines of plugins that the window draws under the fields of its Threads, by name.
fn lines_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    spots(cx, handle, "chat-plugin-line-").into_keys().collect()
}

/// The lines of the menu of the head of `pane`, as the menu is made: the key, the words and what a press does.
fn menu_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<(String, String, bool, Option<HeaderMenuDo>)> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(pane, PaneMenuKind::Head, cx))
            .groups
            .into_iter()
            .flatten()
            .map(|line| (line.key, line.label, line.enabled, if let LineDo::Head(what) = line.what { Some(what) } else { None }))
            .collect()
    })
}

fn item_of(menu: &[(String, String, bool, Option<HeaderMenuDo>)], key: &str) -> Option<(String, bool, Option<HeaderMenuDo>)> {
    menu.iter().find(|line| line.0 == key).map(|line| (line.1.clone(), line.2, line.3.clone()))
}

#[gpui_kit::test]
fn a_line_that_a_running_plugin_put_is_under_the_field_of_a_thread_and_a_press_runs_its_command(cx: &mut TestAppContext) {
    // The first pane is a Thread, the second a plain shell: a line is the Thread's, and the shell has no field to put it under.
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    hear(cx, handle, &workspace, 91, &a_thread(91, "src/main.rs calls it twice."));
    list(cx, handle, &workspace, vec![plugin("chips", PluginStatus::Running)]);
    assert!(lines_drawn(cx, handle).is_empty(), "no line until a plugin puts one");
    let said = PlaceChip { icon: "check".into(), tone: Some(Tone::Warn), command: Some("sync".into()), tip: "Push the branch".into(), ..chip("3 ahead") };
    put(cx, handle, &workspace, "chips", PLACE_COMPOSER_LINE, Some(said));
    assert_eq!(lines_drawn(cx, handle), ["chat-plugin-line-chips"], "the line is under the field of the Thread");
    let (line, field) = (spots(cx, handle, "chat-plugin-line-")["chat-plugin-line-chips"], spots(cx, handle, "chat-field")["chat-field"]);
    assert!(line[1] >= field[1] + field[3] && line[0] >= field[0] - 0.5 && line[0] + line[2] <= 750.0, "under the card, in the pane of the Thread: {line:?} under {field:?}");
    // The report that scripts read says what the Threads draw.
    let report = cx.update(|cx| workspace.read(cx).plugins_report());
    assert!(report.contains("plugin place composer.line: chips \"3 ahead\"") && report.contains("command=sync"), "{report}");
    // A press runs the plugin's command, and sends nothing for the person.
    assert!(cx.update(|cx| workspace.read(cx).plugin_state.asked_lately().is_empty()));
    click(cx, handle, "chat-plugin-line-", "chat-plugin-line-chips");
    assert_eq!(cx.update(|cx| workspace.read(cx).plugin_state.asked_lately()), [("chips".to_string(), "sync".to_string())]);
    // It goes when the plugin takes it away, and a plugin that puts the line again has it again.
    put(cx, handle, &workspace, "chips", PLACE_COMPOSER_LINE, None);
    assert!(lines_drawn(cx, handle).is_empty(), "the plugin took it away");
    put(cx, handle, &workspace, "chips", PLACE_COMPOSER_LINE, Some(chip("again")));
    assert_eq!(lines_drawn(cx, handle), ["chat-plugin-line-chips"]);
}

#[gpui_kit::test]
fn a_thread_that_opens_after_the_line_was_put_has_it_and_a_plugin_that_does_not_run_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    list(cx, handle, &workspace, vec![plugin("chips", PluginStatus::Running)]);
    put(cx, handle, &workspace, "chips", PLACE_COMPOSER_LINE, Some(chip("3 ahead")));
    assert!(lines_drawn(cx, handle).is_empty(), "no Thread yet: nothing to put it under");
    // The pane becomes a Thread after the plugin spoke: the window tells the new Thread what stands.
    hear(cx, handle, &workspace, 91, &a_thread(91, "src/main.rs calls it twice."));
    assert_eq!(lines_drawn(cx, handle), ["chat-plugin-line-chips"], "a Thread that was made later has the line");
    // A plugin that is not running shows nothing, whatever it said before; it shows it again when it runs.
    for status in [PluginStatus::Off, PluginStatus::Failed("exited".into()), PluginStatus::SafeMode, PluginStatus::NeedsApproval] {
        list(cx, handle, &workspace, vec![plugin("chips", status.clone())]);
        assert!(lines_drawn(cx, handle).is_empty(), "{status:?}: no line");
    }
    list(cx, handle, &workspace, vec![plugin("chips", PluginStatus::Running)]);
    assert_eq!(lines_drawn(cx, handle), ["chat-plugin-line-chips"], "it runs again: its line is there");
    // A plugin that is gone from the list has no line when it comes back.
    list(cx, handle, &workspace, Vec::new());
    list(cx, handle, &workspace, vec![plugin("chips", PluginStatus::Running)]);
    assert!(lines_drawn(cx, handle).is_empty(), "what a plugin that left had put is forgotten");
}

#[gpui_kit::test]
fn a_window_that_shows_another_computer_draws_no_line_and_has_no_item_in_its_menus(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    hear(cx, handle, &workspace, 91, &a_thread(91, "src/main.rs calls it twice."));
    list(cx, handle, &workspace, vec![plugin("chips", PluginStatus::Running)]);
    put(cx, handle, &workspace, "chips", PLACE_COMPOSER_LINE, Some(chip("here")));
    put(cx, handle, &workspace, "chips", PLACE_PANE_MENU, Some(PlaceChip { command: Some("board".into()), ..chip("Open the board") }));
    assert_eq!(lines_drawn(cx, handle), ["chat-plugin-line-chips"]);
    assert!(item_of(&menu_of(cx, &workspace, 91), "item-chips").is_some());
    // The window shows a computer that is not this one: the plugins it hears are that machine's, so nothing of them is drawn here.
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.machine = Some("devbox".into());
            ws.plugin_composers_follow(cx);
            cx.notify();
        })
    });
    frames(cx, handle);
    assert!(lines_drawn(cx, handle).is_empty(), "no line in a window that shows another Computer");
    assert!(item_of(&menu_of(cx, &workspace, 91), "item-chips").is_none(), "and no item in its menus");
    let report = cx.update(|cx| workspace.read(cx).plugins_report());
    assert!(!report.contains("plugin place"), "{report}");
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.machine = None;
            ws.plugin_composers_follow(cx);
            cx.notify();
        })
    });
    frames(cx, handle);
    assert_eq!(lines_drawn(cx, handle), ["chat-plugin-line-chips"], "and they are there again where the window is this computer's");
    assert!(item_of(&menu_of(cx, &workspace, 91), "item-chips").is_some());
}

#[gpui_kit::test]
fn an_item_that_a_running_plugin_put_is_a_line_of_the_menu_of_every_head_and_a_press_runs_its_command(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    hear(cx, handle, &workspace, 91, &a_thread(91, "src/main.rs calls it twice."));
    list(cx, handle, &workspace, vec![plugin("chips", PluginStatus::Running)]);
    assert!(item_of(&menu_of(cx, &workspace, 91), "item-chips").is_none(), "no item until a plugin puts one");
    put(cx, handle, &workspace, "chips", PLACE_PANE_MENU, Some(PlaceChip { command: Some("board".into()), ..chip("Open the board") }));
    // The menu of the head of the Thread and of the plain shell both have it, with the words and the plugin's name beside them.
    for pane in [91, 92] {
        let menu = menu_of(cx, &workspace, pane);
        let (label, enabled, what) = item_of(&menu, "item-chips").unwrap_or_else(|| panic!("pane {pane}: no item in the menu: {:?}", menu.iter().map(|line| line.0.as_str()).collect::<Vec<_>>()));
        assert_eq!(label, "Open the board \u{b7} Chips chips", "pane {pane}");
        assert!(enabled, "pane {pane}: it can be pressed");
        assert_eq!(what, Some(HeaderMenuDo::Plugin { plugin: "chips".into(), action: "board".into() }), "pane {pane}");
    }
    let report = cx.update(|cx| workspace.read(cx).plugins_report());
    assert!(report.contains("plugin place pane.menu: chips \"Open the board\" command=board"), "{report}");
    // The menu is opened as a hand opens it, and the row is pressed.
    let at = gpui_kit::point(gpui_kit::px(100.0), gpui_kit::px(120.0));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_head_menu(92, at, window, cx))).expect("the window is open");
    let rows = drawn(cx, handle, "pane-menu-");
    assert!(rows.contains(&"pane-menu-item-chips".to_string()), "the row is drawn: {rows:?}");
    assert!(cx.update(|cx| workspace.read(cx).plugin_state.asked_lately().is_empty()));
    click(cx, handle, "pane-menu-", "pane-menu-item-chips");
    assert_eq!(cx.update(|cx| workspace.read(cx).plugin_state.asked_lately()), [("chips".to_string(), "board".to_string())]);
    cx.update(|cx| assert!(workspace.read(cx).pane_menu.is_none(), "the menu is put away by the press"));
    // It goes when the plugin takes it away, and when it stops running.
    put(cx, handle, &workspace, "chips", PLACE_PANE_MENU, None);
    assert!(item_of(&menu_of(cx, &workspace, 91), "item-chips").is_none(), "the plugin took it away");
    put(cx, handle, &workspace, "chips", PLACE_PANE_MENU, Some(PlaceChip { command: Some("board".into()), ..chip("Open the board") }));
    list(cx, handle, &workspace, vec![plugin("chips", PluginStatus::Failed("exited".into()))]);
    assert!(item_of(&menu_of(cx, &workspace, 91), "item-chips").is_none(), "a plugin that does not run has no item");
}

#[gpui_kit::test]
fn an_item_with_no_command_or_no_words_is_no_line_and_each_plugin_has_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91], None, None);
    list(cx, handle, &workspace, vec![plugin("one", PluginStatus::Running), plugin("two", PluginStatus::Running)]);
    put(cx, handle, &workspace, "one", PLACE_PANE_MENU, Some(chip("words and nothing to run")));
    put(cx, handle, &workspace, "two", PLACE_PANE_MENU, Some(PlaceChip { command: Some("go".into()), ..chip("") }));
    assert!(menu_of(cx, &workspace, 91).iter().all(|line| !line.0.starts_with("item-")), "nothing to press, or nothing to say: no row");
    put(cx, handle, &workspace, "one", PLACE_PANE_MENU, Some(PlaceChip { command: Some("go".into()), ..chip("First") }));
    put(cx, handle, &workspace, "two", PLACE_PANE_MENU, Some(PlaceChip { command: Some("go".into()), ..chip("Second") }));
    let keys: Vec<String> = menu_of(cx, &workspace, 91).into_iter().map(|line| line.0).filter(|key| key.starts_with("item-")).collect();
    assert_eq!(keys, ["item-one", "item-two"], "one line for each plugin, in the order of the plugins");
}

#[path = "plugin_lines_same_item_window_tests.rs"]
mod same_item;
