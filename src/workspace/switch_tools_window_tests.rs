//! What a Thread of Droid that had Cursio's tools says when it goes to Droid's own screen (`switch_tools`): the press adds one line to the quiet ones that a switch holds for the moment its screen
//! is up, and only where the Thread had tools and Cursio is not on Droid's own list. The words are asked of the function that makes them, so that the test says whether the line is there and
//! never what it says.
//!
//! One window of GPUI's test platform at a time, with a stand-in pane and the throwaway home that the window pins for the test: nothing is spawned, no agent is started, and no list of a person who
//! runs the test is read (a test run that names Droid's folder in its environment does nothing, as the pill's tests do).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat;
use crate::config::AgentConfig;
use crate::sessions::Product;
use crate::testkit::steps::with;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The session that the Thread is in: made up, in the shape that Droid writes.
const SESSION: &str = "f2a81c34-5d6e-4f70-9a8b-1c2d3e4f5a6b";

/// The line that began the Thread, as the window records it: with the tools of the settings, and with none. The agent's own words are a stand-in, never Droid's adapter.
const WITH_TOOLS: &str = "\"$CURSIO_BIN\" acp --name \"Droid\" --tools panes -- /tmp/standin-droid-acp";
const WITHOUT_TOOLS: &str = "\"$CURSIO_BIN\" acp --name \"Droid\" -- /tmp/standin-droid-acp";

/// Whether the environment of this test run names a home for Droid, which the list that is read would then be the person's own.
fn droid_home_is_named() -> bool {
    std::env::var_os("FACTORY_HOME_OVERRIDE").is_some()
}

/// A window with one tab and one pane in it, `pane`: a Thread of Droid that was begun with `line`, at its session. Nothing of it is started.
fn scene(cx: &mut TestAppContext, pane: PaneId, line: &'static str) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(AgentConfig { name: "Droid".to_string(), command: line.to_string() });
        tab_of(&mut ws, &[pane], "tools", window, cx);
        ws.active = 0;
        ws.panes[&pane].terminal.update(cx, |terminal, cx| {
            terminal.started_as(line);
            let told = [chat::Event::Reset, chat::Event::Hello { who: "Droid".into(), cwd: "/tmp/project".into(), ready: true, session: Some(SESSION.to_string()) }];
            terminal.hears(&told, cx);
        });
        ws
    })
}

/// What the line says, as the function makes it for a Thread that had tools: the words that a press adds.
fn expected() -> String {
    super::switch_tools::left_behind(Product::Droid, Some(WITH_TOOLS), || true).expect("Droid says it when its Thread had tools")
}

/// What the screen that took the place of the Thread will say once it is up, after the press.
fn pressed(cx: &mut TestAppContext, line: &'static str, pane: PaneId, before: impl FnOnce() + 'static) -> Option<String> {
    let (_guard, handle, workspace) = scene(cx, pane, line);
    before();
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        assert_ne!(opening, pane, "the screen took the place of the Thread");
        ws.panes[&opening].switching.as_ref().and_then(|held| held.then_says.clone())
    })
}

#[gpui_kit::test]
fn a_droid_thread_with_tools_says_what_its_screen_lacks_when_cursio_is_not_on_droids_list(cx: &mut TestAppContext) {
    if droid_home_is_named() {
        return;
    }
    let said = pressed(cx, WITH_TOOLS, 71, || {});
    assert!(said.as_deref().is_some_and(|words| words.contains(&expected())), "the press says it: {said:?}");
}

#[gpui_kit::test]
fn a_droid_thread_with_no_tools_has_nothing_to_lose_and_says_nothing_of_them(cx: &mut TestAppContext) {
    if droid_home_is_named() {
        return;
    }
    let said = pressed(cx, WITHOUT_TOOLS, 72, || {});
    assert!(said.as_deref().is_none_or(|words| !words.contains(&expected())), "{said:?}");
}

#[gpui_kit::test]
fn a_droid_thread_says_nothing_when_cursio_is_on_droids_own_list_already(cx: &mut TestAppContext) {
    if droid_home_is_named() {
        return;
    }
    let said = pressed(cx, WITH_TOOLS, 73, || {
        // The list that the Tools page reads, in the throwaway home: Cursio's entry as Droid's own command writes it.
        let list = crate::mcp_setup::list_of(crate::mcp_setup::Agent::try_from(crate::vendors::VendorId::Droid).expect("Droid has a list"));
        std::fs::create_dir_all(list.parent().expect("a folder")).unwrap();
        std::fs::write(&list, r#"{"mcpServers": {"cursio": {"type": "stdio", "command": "/opt/cursio/cursio", "args": ["mcp"], "disabled": false}}}"#).unwrap();
    });
    assert!(said.as_deref().is_none_or(|words| !words.contains(&expected())), "{said:?}");
}
