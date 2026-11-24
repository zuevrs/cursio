//! The window's own half of the plugins that are Luau code, in a window (b2711): the code of this computer's folder is started by the window, what it draws is drawn as a program's chip is,
//! a command runs the function of the same name, a plugin that fell stands failed in the list with the words, and a window that shows another Computer starts nothing. The window is GPUI's
//! test platform with stand-in panes; a real thread and a real VM run the code, in the folders of the test, and the words that the thread says are waited for with a deadline that only ends a hang.

use super::chrome_window_tests::scene;
use super::*;
use crate::luau_window::world_tests::World;
use crate::plugin_proto::{PluginKind, PluginStatus, PluginSummary};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::{Duration, Instant};

/// A plugin of code that the server counts as running.
fn luau(id: &str) -> PluginSummary {
    PluginSummary { id: id.into(), name: format!("Code {id}"), kind: PluginKind::Luau, status: PluginStatus::Running, enabled: true, approved: true, ..PluginSummary::default() }
}

fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The window is told where this computer's folders are, starts to hear its half, and is told the list.
fn open(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, world: &World, enabled: &[&str], plugins: Vec<PluginSummary>) {
    // The half runs on a thread of its own and wakes the window's task from it, which the test platform's scheduler calls "not deterministic" unless it is told
    // that a real thread is meant to be in this test.
    cx.executor().allow_parking();
    let wanted = world.wanted(enabled);
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            ws.plugin_state.luau.here = Some(wanted);
            ws.luau_listen(window, cx);
            ws.set_plugins(plugins, cx);
        })
    })
    .expect("the window is open");
    frames(cx, handle);
}

/// Waits until `ready` is true, drawing frames as the words of the thread arrive.
fn wait_for(cx: &mut TestAppContext, handle: AnyWindowHandle, what: &str, mut ready: impl FnMut(&mut TestAppContext) -> bool) {
    let by = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    while Instant::now() < by {
        frames(cx, handle);
        if ready(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("{what} did not come in time");
}

fn chip_label(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| workspace.read(cx).place_chip().map(|view| view.label))
}

fn status_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: &str) -> Option<PluginStatus> {
    cx.update(|cx| workspace.read(cx).plugins.iter().find(|plugin| plugin.id == id).map(|plugin| plugin.status.clone()))
}

const HELLO: &str = "cursio.place{ place = 'pane.chip', data = { text = 'hello' } }\nprint('loaded')\nfunction open_board(arg)\n  cursio.place{ place = 'pane.chip', data = { text = 'pane ' .. tostring(arg.pane) } }\nend";

#[gpui_kit::test]
fn the_window_runs_the_code_of_this_computers_folder_draws_what_it_drew_and_runs_a_command_as_the_function_of_its_name(cx: &mut TestAppContext) {
    let world = World::new("window-half-runs");
    world.plugin("hello", HELLO);
    world.approve("hello");
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    open(cx, handle, &workspace, &world, &["hello"], vec![luau("hello")]);

    wait_for(cx, handle, "the chip of the code", |cx| chip_label(cx, &workspace).as_deref() == Some("hello"));
    let report = cx.update(|cx| workspace.read(cx).plugins_report());
    assert!(report.contains("plugin place pane.chip: hello \"hello\""), "drawn as a program's chip is drawn: {report}");
    assert_eq!(status_of(cx, &workspace, "hello"), Some(PluginStatus::Running));
    assert!(world.log("hello").contains("[luau] loaded"), "what the code printed is in its log, in this computer's folder: {}", world.log("hello"));

    // A press that names a command of the plugin runs the function of the same name, for the pane it was pressed in.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.run_plugin_command_in("hello", "open-board", Some(92))));
    wait_for(cx, handle, "the chip that the command drew", |cx| chip_label(cx, &workspace).as_deref() == Some("pane 92"));

    // A command that the code has no function for is told as an error of a program's command is.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.run_plugin_command_in("hello", "nothing-here", Some(92))));
    wait_for(cx, handle, "the message that the command did not run", |cx| cx.update(|cx| workspace.read(cx).plugins_report()).contains("plugin toast: Error"));
    let report = cx.update(|cx| workspace.read(cx).plugins_report());
    assert!(report.contains("did not run"), "{report}");
}

#[gpui_kit::test]
fn a_plugin_whose_code_fell_stands_failed_in_the_list_with_the_words_though_the_server_says_running(cx: &mut TestAppContext) {
    let world = World::new("window-half-fell");
    world.plugin("broken", "cursio.place{ place = 'pane.chip', data = { text = 'drawn before' } }\nerror('boom')");
    world.approve("broken");
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    open(cx, handle, &workspace, &world, &["broken"], vec![luau("broken")]);

    wait_for(cx, handle, "the standing of the code", |cx| matches!(status_of(cx, &workspace, "broken"), Some(PluginStatus::Failed(_))));
    let Some(PluginStatus::Failed(why)) = status_of(cx, &workspace, "broken") else { unreachable!() };
    assert!(why.contains("boom"), "{why}");
    assert_eq!(chip_label(cx, &workspace), None, "what the code drew in a load that failed is not drawn");
    // The server says the same list again: what the window knows of the code is laid over it again, so the card does not flip back to running.
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.set_plugins(vec![luau("broken")], cx)));
    assert!(matches!(status_of(cx, &workspace, "broken"), Some(PluginStatus::Failed(_))));
}

#[gpui_kit::test]
fn a_plugin_that_nobody_approved_on_this_computer_does_not_run_whatever_the_server_says(cx: &mut TestAppContext) {
    let world = World::new("window-half-unapproved");
    world.plugin("hello", HELLO);
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    open(cx, handle, &workspace, &world, &["hello"], vec![luau("hello")]);

    wait_for(cx, handle, "the standing of the code", |cx| matches!(status_of(cx, &workspace, "hello"), Some(PluginStatus::Failed(_))));
    let Some(PluginStatus::Failed(why)) = status_of(cx, &workspace, "hello") else { unreachable!() };
    assert!(why.contains("not what was approved on this computer"), "{why}");
    assert_eq!(chip_label(cx, &workspace), None);
    assert_eq!(world.log("hello"), "", "its code was not loaded, so it printed nothing");
}

#[gpui_kit::test]
fn a_plugin_that_is_turned_off_is_stopped_and_its_chip_goes(cx: &mut TestAppContext) {
    let world = World::new("window-half-off");
    world.plugin("hello", HELLO);
    world.approve("hello");
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    open(cx, handle, &workspace, &world, &["hello"], vec![luau("hello")]);
    wait_for(cx, handle, "the chip of the code", |cx| chip_label(cx, &workspace).as_deref() == Some("hello"));

    // This computer's file no longer turns it on, and the server says it is off.
    let off = PluginSummary { status: PluginStatus::Off, enabled: false, ..luau("hello") };
    let wanted = world.wanted(&[]);
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.plugin_state.luau.here = Some(wanted);
            ws.set_plugins(vec![off], cx);
        })
    });
    // The list says it is off at once, which drops its chip with the plugin; and the half stops the code, which it says when nothing of this computer's runs any more.
    assert_eq!(chip_label(cx, &workspace), None);
    wait_for(cx, handle, "the half to stop the code", |cx| cx.update(|cx| workspace.read(cx).plugin_state.luau.standing.is_empty()));
    assert!(world.log("hello").contains("[window] stopped: it was turned off, taken away or changed"), "{}", world.log("hello"));
    assert_eq!(status_of(cx, &workspace, "hello"), Some(PluginStatus::Off));
}

#[gpui_kit::test]
fn a_window_that_shows_another_computer_starts_no_code_and_says_that_the_code_runs_where_the_window_is(cx: &mut TestAppContext) {
    let world = World::new("window-half-remote");
    world.plugin("hello", HELLO);
    world.approve("hello");
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = Some("devbox".into())));
    open(cx, handle, &workspace, &world, &["hello"], vec![luau("hello")]);

    // The list is that Computer's, and its code does not run here, whatever its server says.
    let Some(PluginStatus::Failed(why)) = status_of(cx, &workspace, "hello") else { panic!("{:?}", status_of(cx, &workspace, "hello")) };
    assert!(why.contains("this window shows another Computer"), "{why}");
    // Nothing was started: a half that was would have loaded the code by now and printed to its log.
    let by = Instant::now() + crate::testkit::slack_for(Duration::from_millis(600));
    while Instant::now() < by {
        frames(cx, handle);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(chip_label(cx, &workspace), None);
    assert_eq!(world.log("hello"), "", "no code of another computer is read or run in this window");
    assert!(!cx.update(|cx| workspace.read(cx).plugin_state.luau.runs()), "no half was made for a window that shows another Computer");
}
