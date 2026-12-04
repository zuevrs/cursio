//! The list of agents shows ONLY the agents that are here and ends in one quiet line, `Add an agent…` (`build162_agent_list_plain`, the owner's A610: "зачем все 22
//! агента еще если мы под них ничего не настраивали и не тестили"; before it, since `build126_menus_and_cards_plain`, the ones that were not here stood behind ONE folded
//! row, `More agents (N)`, which this file pinned: it is gone). It says in one quiet line at its foot what a choice carries (t4: the block `What goes along` with its switch
//! is gone from the list; the level is the hand-off door's and Settings') and fits its own width at 300, 410 and 700 points (t4). No agent runs and nothing real is
//! started: the panes are stand-ins whose session is closed, and the catalogue is the config's own (`own_catalogue`: Alpha and Beta, whose program is `sh`, and Delta,
//! whose program is nowhere).

use super::super::agent_door_tests::{begins_a_thread, window_of};
use super::super::agent_switch_tests::own_catalogue;
use super::super::popover_kit::{click, spots};
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use std::cell::RefCell;
use std::rc::Rc;
use crate::chat::{Event as Said, How};
use crate::chat_ui::agent_list::foot_words;
use crate::handoff::HandoffMode;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const THREAD: PaneId = 84;

/// A window with one Thread of the agent `who`, that has said nothing, in the project of `home`, over the config's own catalogue.
fn a_thread(cx: &mut TestAppContext, home: &TestHome, who: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, ws) = window_of(cx, home, &[(THREAD, "claude")], false);
    cx.update(|cx| ws.update(cx, |ws, _| own_catalogue(ws)));
    begins_a_thread(&ws, THREAD, who, home, cx);
    (guard, handle, ws)
}

/// The list of agents, opened from the name in the head of the Thread as the pane's head opens it.
fn open_list(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            let at = ws.head_door_at(THREAD);
            ws.open_head_door(THREAD, at, window, cx)
        })
    })
    .unwrap();
    cx.run_until_parked();
}

/// The Thread said something and is at rest: a message of the person's, the agent's answer, and the end of the turn.
fn says_something(cx: &mut TestAppContext, ws: &Entity<Workspace>) {
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Said::User { text: "Refactor the parser".to_string(), queued: false, files: Vec::new() },
                    Said::Said { text: "Done.".to_string(), fresh: true },
                    Said::Done { how: How::Fine, words: "Done".to_string(), secs: 3 },
                ],
                cx,
            );
        });
    });
    cx.run_until_parked();
}

fn level(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> HandoffMode {
    cx.update(|cx| ws.read(cx).agent_list_for(THREAD, cx).expect("the Thread has the list").level)
}

#[gpui_kit::test]
fn the_list_has_only_the_agents_that_are_here_and_its_last_line_is_add_an_agent(cx: &mut TestAppContext) {
    let home = TestHome::new("fold-rows");
    let (_guard, handle, ws) = a_thread(cx, &home, "Alpha");
    open_list(cx, handle, &ws);
    let seen = spots(cx, handle, "");
    for name in ["agent-list", "agent-list-alpha", "agent-list-beta", "chat-agent-add"] {
        assert!(seen.contains_key(name), "{name} is drawn: {:?}", seen.keys().collect::<Vec<_>>());
    }
    assert!(!seen.contains_key("agent-list-delta"), "Delta is not here: it is no row of the list");
    assert!(!seen.contains_key("chat-agent-more"), "and there is no folded row for it any more: {:?}", seen.keys().collect::<Vec<_>>());
    let said = cx.update(|cx| {
        let ws = ws.read(cx);
        ws.door_describe(ws.pane_menu.as_ref().and_then(|menu| menu.door.as_ref()).expect("a door"), cx)
    });
    assert!(!said.contains("More agents") && !said.contains("Delta") && !said.contains("not installed"), "a script is told of the agents that are here and nothing else: {said}");
    // Since build159 item 9 the one that is open in a pane of this window says `(1 open)`; since build162 an agent that is only found has no word and no brackets.
    assert!(said.contains("Alpha (in use) (1 open); Beta"), "the ones that are here are told by their names: {said}");
    let (add, beta) = (seen["chat-agent-add"], seen["agent-list-beta"]);
    assert!(add[1] >= beta[1] + beta[3] - 0.5, "`Add an agent…` is under the rows that are here: {add:?} {beta:?}");
    assert!((add[3] - beta[3]).abs() < 0.5, "and is one line tall, as they are: {add:?} {beta:?}");
}

#[gpui_kit::test]
fn a_press_on_add_an_agent_goes_to_the_agents_page_and_starts_and_changes_nothing(cx: &mut TestAppContext) {
    let home = TestHome::new("fold-press");
    let (_guard, handle, ws) = a_thread(cx, &home, "Alpha");
    let heard: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let _listening = cx.update(|cx| {
        let heard = heard.clone();
        cx.subscribe(&ws, move |_, event: &WorkspaceEvent, _| {
            if matches!(event, WorkspaceEvent::AgentCatalogue) {
                heard.borrow_mut().push("the Agents page");
            }
        })
    });
    open_list(cx, handle, &ws);
    let panes_before = cx.update(|cx| ws.read(cx).panes.keys().copied().collect::<Vec<_>>());
    click(cx, handle, "chat-agent-add", "chat-agent-add");
    assert_eq!(*heard.borrow(), ["the Agents page"], "the window is asked for the Agents page of Settings, once");
    assert_eq!(cx.update(|cx| ws.read(cx).panes.keys().copied().collect::<Vec<_>>()), panes_before, "no pane was opened or closed by it");
    assert!(cx.update(|cx| ws.read(cx).panes[&THREAD].note.is_none()), "nothing was said in the pane: this is no choice of an agent and no refusal");
    cx.update(|cx| assert!(ws.read(cx).pane_menu.is_none(), "a choice puts the list away, as it always did"));
    let list = cx.update(|cx| ws.read(cx).agent_list_for(THREAD, cx)).expect("the Thread has the list");
    assert_eq!(list.current, "Alpha", "the Thread is with the agent it was with");
}

#[gpui_kit::test]
fn a_list_in_which_no_agent_is_here_says_so_in_one_line_and_has_add_an_agent_under_it(cx: &mut TestAppContext) {
    let home = TestHome::new("fold-none");
    // The Thread's agent names nobody, so no row is the one in use, and the catalogue's own agents are: Delta only, which is nowhere.
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "claude")], false);
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.config.builtin_agents = Some(false);
            ws.config.own_acp = vec![crate::config::AcpAgentConfig { name: "Delta".to_string(), command: "no-such-agent-anywhere-1f3a".to_string(), ..Default::default() }];
        })
    });
    begins_a_thread(&ws, THREAD, "", &home, cx);
    open_list(cx, handle, &ws);
    let seen = spots(cx, handle, "");
    assert!(seen.contains_key("agent-list-none"), "the words that say that no agent is here are drawn: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(!seen.contains_key("agent-list-delta") && !seen.contains_key("chat-agent-more"), "Delta is not here and is no row, nothing is folded: {:?}", seen.keys().collect::<Vec<_>>());
    let (words, add) = (seen["agent-list-none"], seen.get("chat-agent-add").copied().expect("the line that goes to the agents that could be installed stands there"));
    assert!(words[1] + words[3] <= add[1] + 0.5, "the words are over `Add an agent…`: {words:?} {add:?}");
}

#[gpui_kit::test]
fn a_thread_that_has_said_something_has_one_quiet_line_at_the_foot_and_no_switch_of_the_level(cx: &mut TestAppContext) {
    let home = TestHome::new("fold-foot");
    let (_guard, handle, ws) = a_thread(cx, &home, "Alpha");
    open_list(cx, handle, &ws);
    assert!(!spots(cx, handle, "agent-list-foot").contains_key("agent-list-foot"), "a Thread that has said nothing has nothing to carry, and no foot");
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.close_pane_menu(window, cx))).unwrap();
    says_something(cx, &ws);
    open_list(cx, handle, &ws);
    let seen = spots(cx, handle, "");
    let foot = seen.get("agent-list-foot").copied().expect("the foot is drawn");
    let beta = seen["agent-list-beta"];
    assert!(foot[1] >= beta[1] + beta[3] - 0.5, "the foot is under the rows: {foot:?} {beta:?}");
    assert!(
        seen.keys().all(|name| !name.starts_with("handoff-door-mode-")),
        "the three-part switch, its note and its heading are gone from the list: {:?}",
        seen.keys().collect::<Vec<_>>()
    );
    assert_eq!(foot_words(level(cx, &ws)), "Carries this Thread. Hold \u{2325} for a new tab.", "all of it goes along unless somebody said less");
}

#[gpui_kit::test]
fn what_a_choice_carries_is_the_thread_s_own_level_and_else_the_one_in_settings(cx: &mut TestAppContext) {
    let home = TestHome::new("fold-level");
    let (_guard, _handle, ws) = a_thread(cx, &home, "Alpha");
    says_something(cx, &ws);
    assert_eq!(level(cx, &ws), HandoffMode::Full, "nobody said: everything, as a hand-off always did");
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.switch_carries = Some(crate::config::SwitchCarries::Summary)));
    assert_eq!(level(cx, &ws), HandoffMode::SummaryAndDiff, "Settings say a summary: a Thread that nobody chose for carries it");
    assert_eq!(foot_words(level(cx, &ws)), "Carries a summary and the changes. Hold \u{2325} for a new tab.");
    // What was chosen at the hand-off door of this Thread wins over Settings, for this Thread alone.
    let chat = cx.update(|cx| ws.read(cx).panes[&THREAD].chat.clone()).expect("the Thread has a view");
    cx.update(|cx| chat.update(cx, |chat, cx| chat.set_handoff_mode(HandoffMode::PlanOnly, cx)));
    assert_eq!(level(cx, &ws), HandoffMode::PlanOnly);
    assert_eq!(foot_words(level(cx, &ws)), "Carries the plan and the to-dos. Hold \u{2325} for a new tab.");
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.switch_carries = Some(crate::config::SwitchCarries::Plan)));
    cx.update(|cx| chat.update(cx, |chat, cx| chat.set_handoff_mode(HandoffMode::Full, cx)));
    assert_eq!(level(cx, &ws), HandoffMode::Full, "a Thread that was set to everything stays so, whatever Settings say");
}

#[gpui_kit::test]
fn the_list_and_what_stands_in_it_fit_the_list_at_three_widths_of_the_window(cx: &mut TestAppContext) {
    let home = TestHome::new("fold-fit");
    let (_guard, handle, ws) = a_thread(cx, &home, "Alpha");
    // A name that is longer than a row has room for (the longest the catalogue takes, 40 characters, `catalogue::MOST_NAME`: a longer one is a problem of the config and
    // no agent, so the name that stood here before, of 57, was never a row): it ends in an ellipsis and does not make the row, or the list, wider.
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.config.own_acp.push(crate::config::AcpAgentConfig { name: "An agent whose name is much too long for".to_string(), command: crate::testkit::PROGRAM_HERE.to_string(), ..Default::default() });
        })
    });
    says_something(cx, &ws);
    for width in [300.0_f32, 410.0, 700.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        open_list(cx, handle, &ws);
        let seen = spots(cx, handle, "");
        let card = seen.get("pane-menu").copied().unwrap_or_else(|| panic!("the list is drawn at {width}: {:?}", seen.keys().collect::<Vec<_>>()));
        let inner = card[2] - 12.0;
        let mut checked = 0;
        for (name, child) in seen.iter().filter(|(name, _)| name.starts_with("agent-list") || name.starts_with("chat-agent-")) {
            checked += 1;
            assert!(child[2] <= inner + 0.5, "{name} is {} wide at {width}: wider than the list's inside, {inner}", child[2]);
            assert!(child[0] >= card[0] - 0.5 && child[0] + child[2] <= card[0] + card[2] + 0.5, "{name} stands out of the list at {width}: {child:?} in {card:?}");
        }
        assert!(checked >= 6, "the head, the rows, `Add an agent…` and the foot were looked at: {checked}");
        cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.close_pane_menu(window, cx))).unwrap();
    }
}
