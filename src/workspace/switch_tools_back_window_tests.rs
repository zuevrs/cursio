//! What the Thread of Droid says when it comes back from Droid's own screen (`switch_tools::given_back`): the press that goes back adds one line to the quiet ones that a switch holds for the moment the
//! Thread is up, and only where a line was sent into Droid on its screen, the Thread has Cursio's tools and Cursio is not on Droid's own list. The words are asked of the function that makes them,
//! so that the test says whether the line is there and never what it says.
//!
//! The windows are those of `switch_unwritten_tests`: a Thread that is a stand-in, the screen that the test says is up, and the Thread that takes its place. Nothing is spawned, no agent is started,
//! and no list of a person who runs the test is read (a test run that names Droid's folder in its environment does nothing, as the tests of the line that leaves a Thread do).

use super::switch_unwritten_tests::{folder, let_card_in, scene, screen_is_up, session_of, with};
use super::*;
use crate::config::ChatTools;
use crate::sessions::Product;
use gpui_kit::TestAppContext;
use std::time::Duration;

const PANE: PaneId = 76;

/// The line that begins a Thread of Droid that is given the tools of the Tools page: the words that a Thread coming back is asked of.
const WITH_TOOLS: &str = "\"$CURSIO_BIN\" acp --name \"Droid\" --tools panes -- /tmp/standin-droid-acp";

/// Whether the environment of this test run names a home for Droid, which the list that is read would then be the person's own.
fn droid_home_is_named() -> bool {
    std::env::var_os("FACTORY_HOME_OVERRIDE").is_some()
}

/// What the line says, as the function makes it for a Thread that has tools and a screen where a line was sent.
fn expected() -> String {
    super::switch_tools::given_back(Product::Droid, WITH_TOOLS, true, || true).expect("Droid says it when its Thread comes back with tools")
}

/// A Thread of Droid goes to its own screen (`Show Terminal`) and comes back (`Show Thread`): what the Thread that takes the place will say once it is up. `sent` is whether a line was sent into
/// the agent while its screen was up, `level` is what the Tools page gives a Thread, and `before` runs once the window is made (Droid's own list, in the throwaway home of the test).
fn comes_back(cx: &mut TestAppContext, name: &str, sent: bool, level: ChatTools, before: impl FnOnce() + 'static) -> Option<String> {
    let product = Product::Droid;
    let dir = folder(name);
    let (root, session) = (dir.join("project"), session_of(product));
    let (_guard, handle, workspace) = scene(cx, PANE, product, &session, &root);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.chat_tools = Some(level)));
    before();
    // Show Terminal: the Thread leaves, and the screen comes up.
    let screen = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(PANE, None, false, window, cx);
        let screen = ws.tabs[0].focused;
        screen_is_up(ws, screen, product.key(), &root, cx);
        if sent {
            // A line that the person typed on the agent's screen and sent.
            ws.panes[&screen].terminal.read(cx).sent_for_test(Duration::ZERO);
        }
        let_card_in(ws, screen, Duration::from_millis(400));
        ws.watch_switch(screen, cx);
        ws.panes.get_mut(&screen).expect("the pane").switching = None;
        screen
    });
    assert_ne!(screen, PANE, "the pane is replaced by the one that opens the Terminal");
    // Show Thread: the Thread takes the place of the screen, and holds what it says once it is up.
    let said = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(screen, None, false, window, cx);
        let back = ws.tabs[0].focused;
        assert_ne!(back, screen, "the Thread takes the place of the screen");
        ws.panes[&back].switching.as_ref().and_then(|held| held.then_says.clone())
    });
    let _ = std::fs::remove_dir_all(&dir);
    said
}

#[gpui_kit::test]
fn a_droid_thread_that_comes_back_from_a_screen_where_a_line_was_sent_says_its_tools_are_back(cx: &mut TestAppContext) {
    if droid_home_is_named() {
        return;
    }
    let said = comes_back(cx, "back-sent", true, ChatTools::Panes, || {});
    assert!(said.as_deref().is_some_and(|words| words.contains(&expected())), "the press says it: {said:?}");
}

#[gpui_kit::test]
fn a_droid_thread_says_nothing_of_its_tools_when_nothing_was_sent_on_the_screen(cx: &mut TestAppContext) {
    if droid_home_is_named() {
        return;
    }
    let said = comes_back(cx, "back-quiet", false, ChatTools::Panes, || {});
    assert!(said.as_deref().is_none_or(|words| !words.contains(&expected())), "{said:?}");
}

#[gpui_kit::test]
fn a_droid_thread_given_no_tools_has_none_to_say_are_back(cx: &mut TestAppContext) {
    if droid_home_is_named() {
        return;
    }
    let said = comes_back(cx, "back-none", true, ChatTools::None, || {});
    assert!(said.as_deref().is_none_or(|words| !words.contains(&expected())), "{said:?}");
}

#[gpui_kit::test]
fn a_droid_thread_says_nothing_when_cursio_is_on_droids_own_list_already(cx: &mut TestAppContext) {
    if droid_home_is_named() {
        return;
    }
    let said = comes_back(cx, "back-listed", true, ChatTools::Panes, || {
        // The list that the Tools page reads, in the throwaway home: Cursio's entry as Droid's own command writes it.
        let list = crate::mcp_setup::list_of(crate::mcp_setup::Agent::try_from(crate::vendors::VendorId::Droid).expect("Droid has a list"));
        std::fs::create_dir_all(list.parent().expect("a folder")).unwrap();
        std::fs::write(&list, r#"{"mcpServers": {"cursio": {"type": "stdio", "command": "/opt/cursio/cursio", "args": ["mcp"], "disabled": false}}}"#).unwrap();
    });
    assert!(said.as_deref().is_none_or(|words| !words.contains(&expected())), "{said:?}");
}
