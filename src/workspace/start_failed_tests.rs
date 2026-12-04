//! The tab of a first Thread that could not start (`pack_adapter_first_start_offline_1203`, the owner's A1223d: the first Claude Thread began to download its adapter, there was no
//! network, it ended in an error, and the tab was a dead end: «не переключиться никак, только как то удалять»).
//!
//! A window of GPUI's test platform holds a workspace whose pane is a stand-in (a closed session, nothing is spawned). What `cursio acp` writes to a pane when the adapter of the agent
//! could not be put on the computer is written by the test as the program writes it (`direct::stopped_events`: who, the failure in a note of its own, what npm printed, the end), for
//! every reason there is. What a person must be left with is the same for all of them: the switch of the head, its menu and the palette offer the agent's own screen and it opens
//! at once, the band has `Try again`, `Open in Terminal` and `Close tab`, and each of them does what it says. The switch of the head is a button that the calm set of a person's own window
//! hides (`Config::pane_buttons_hidden`), where a driven window and a test draw it: for him the band's own buttons are the ways out, which is why the band has all three. No real agent is run, and the
//! agent's folders are the test's own.

use super::popover_kit;
use super::switch_back_tests::{scene, with};
use super::switch_unwritten_tests::{command_of, folder, homes_in, terminal_command};
use super::*;
use crate::adapters::{self, Reason};
use crate::chat;
use crate::sessions::Product;
use gpui_kit::TestAppContext;

/// What `cursio acp` tells the pane when the adapter of its agent could not be put on this computer (`direct::stopped_events`): the Thread is with the agent but not up, the failure is
/// told in a note of its own (the window says the reason in its own words), what npm printed follows as a quiet note, and the Thread is over.
fn told_failed(ws: &Workspace, pane: PaneId, reason: Reason, cx: &mut Context<Workspace>) {
    ws.panes[&pane].terminal.update(cx, |terminal, cx| {
        terminal.hears(
            &[
                chat::Event::Reset,
                chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: false, session: None },
                chat::Event::Note { text: adapters::not_put_in_place_note(reason), bad: true },
                chat::Event::Note { text: "npm error code ENOTFOUND".into(), bad: false },
                chat::Event::Over,
            ],
            cx,
        );
    });
}

#[gpui_kit::test]
fn a_thread_that_could_not_start_offers_the_agents_screen_in_the_head_the_menu_and_the_palette_and_it_opens_whatever_the_cause(cx: &mut TestAppContext) {
    let dir = folder("start-failed-switch");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let mut wrong = Vec::new();
    for (n, reason) in Reason::ALL.into_iter().enumerate() {
        let pane = 120 + n as PaneId;
        let (_guard, handle, workspace) = scene(cx, pane, Form::Chat, "offline", false);
        with(cx, handle, &workspace, |ws, window, cx| {
            told_failed(ws, pane, reason, cx);
            let ended = ws.panes[&pane].terminal.read(cx).ended();
            if ended.as_ref().map(|ended| ended.why) != Some(crate::chat_states::Why::NotReady(reason)) {
                wrong.push(format!("{reason:?}: the Thread is not told as a start that could not be made ready: {ended:?}"));
            }
            // The one switch that the head, its menu and the palette ask: the other form of the agent, which is its own screen.
            let offer = ws.switch_offer(pane, cx);
            if offer != Some(("Claude Code".to_string(), Form::Terminal)) {
                wrong.push(format!("{reason:?}: the switch offers {offer:?} and not the agent's own screen"));
                return;
            }
            if ws.form_to_switch_to(pane, cx) != Some(Form::Terminal) {
                wrong.push(format!("{reason:?}: the head's button does not go to the agent's own screen"));
            }
            // The press opens it, in the place of the Thread that could not start.
            ws.switch_form_with(pane, Some(Form::Terminal), false, window, cx);
            let screen = ws.tabs[0].focused;
            if screen == pane {
                wrong.push(format!("{reason:?}: the press did nothing"));
            } else if command_of(ws, screen, cx) != terminal_command(Product::Claude, None) {
                wrong.push(format!("{reason:?}: the screen was begun with {:?}", command_of(ws, screen, cx)));
            }
        });
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[gpui_kit::test]
fn the_band_of_a_thread_that_could_not_start_has_try_again_the_agents_screen_and_close_tab_and_the_last_one_closes_the_tab(cx: &mut TestAppContext) {
    let pane = 140;
    let (_guard, handle, workspace) = scene(cx, pane, Form::Chat, "offline", false);
    // The head of a person's own window has no switch between the Thread and the Terminal (the calm set hides it): the band's own buttons are what he has.
    with(cx, handle, &workspace, |ws, _, cx| {
        ws.config.pane_buttons_hidden = Some(vec!["pane-switch".to_string()]);
        told_failed(ws, pane, Reason::Offline, cx);
    });
    let head = popover_kit::spots(cx, handle, "pane-");
    assert!(!head.keys().any(|name| name.starts_with("pane-term-") || name.starts_with("pane-chat-")), "the head draws no switch here: {:?}", head.keys().collect::<Vec<_>>());
    let drawn = popover_kit::spots(cx, handle, "chat-ended-");
    for name in ["chat-ended-resume", "chat-ended-terminal", "chat-ended-close"] {
        assert!(drawn.contains_key(name), "{name} is not drawn; what is: {:?}", drawn.keys().collect::<Vec<_>>());
    }
    // The order is the order of the words, in the order of reading (a row, then the next): the one way to go on first, the agent's own screen, and the way out of the tab last.
    let place = |name: &str| (drawn[name][1], drawn[name][0]);
    let before = |a: &str, b: &str| place(a).partial_cmp(&place(b)) == Some(std::cmp::Ordering::Less);
    assert!(before("chat-ended-resume", "chat-ended-terminal") && before("chat-ended-terminal", "chat-ended-close"), "{drawn:?}");

    popover_kit::click(cx, handle, "chat-ended", "chat-ended-close");
    let still_there = cx.update(|cx| workspace.read(cx).panes.contains_key(&pane));
    assert!(!still_there, "the press on Close tab closes the tab that could not start");
}

#[gpui_kit::test]
fn a_thread_that_is_fetching_its_adapter_already_has_the_switch_for_the_key_the_menu_and_the_palette_and_it_opens(cx: &mut TestAppContext) {
    // The wait has the way out that the failure has. The adapter is fetched before the agent runs, for as long as npm tries, and what the pane hears of it is the size and the seconds
    // (`direct::prepare`); the seconds carry the agent's name, which the log keeps until the first `Hello` (`ChatLog::apply`), so the pane knows the agent from the first count. The head's own
    // button is one that the calm set of a person's own window hides (`Config::pane_buttons_hidden`; a driven window and a test draw it), so the key, the menu and the palette are what he has.
    let dir = folder("start-fetching-switch");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let pane = 150;
    let (_guard, handle, workspace) = scene(cx, pane, Form::Chat, "fetching", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.panes[&pane].terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    chat::Event::Reset,
                    chat::Event::Fetching { mb: 185, whole: true },
                    chat::Event::Preparing { who: "Claude Code".into(), secs: 4 },
                ],
                cx,
            );
        });
        assert_eq!(ws.switch_offer(pane, cx), Some(("Claude Code".to_string(), Form::Terminal)), "the head offers the agent's own screen while the adapter is fetched");
        ws.switch_form_with(pane, Some(Form::Terminal), false, window, cx);
        let screen = ws.tabs[0].focused;
        assert_ne!(screen, pane, "the press opens the agent's own screen in the place of the Thread that waits");
        assert_eq!(command_of(ws, screen, cx), terminal_command(Product::Claude, None));
    });
    let _ = std::fs::remove_dir_all(&dir);
}
