//! The list of agents shows the agents that are here and ONE folded row, `More agents (N)`, for the ones that are not (`build126_menus_and_cards_plain`, t2:
//! the owner asked why the list had "a million agents, even those that are not there"), says in one quiet line at its foot what a choice carries (t4: the
//! block `What goes along` with its switch is gone from the list; the level is the hand-off door's and Settings') and fits its own width at 300, 410 and 700
//! points (t4). No agent runs and nothing real is started: the panes are stand-ins whose session is closed, and the catalogue is the config's own
//! (`own_catalogue`: Alpha and Beta, whose program is `sh`, and Delta, whose program is nowhere).

use super::super::agent_door_tests::{begins_a_thread, window_of};
use super::super::agent_switch_tests::own_catalogue;
use super::super::popover_kit::{click, spots};
use super::*;
use crate::agent_sheet::test_home::TestHome;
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
fn the_list_has_the_agents_that_are_here_and_one_folded_row_for_the_one_that_is_not(cx: &mut TestAppContext) {
    let home = TestHome::new("fold-rows");
    let (_guard, handle, ws) = a_thread(cx, &home, "Alpha");
    open_list(cx, handle, &ws);
    let seen = spots(cx, handle, "");
    for name in ["agent-list", "agent-list-alpha", "agent-list-beta", "chat-agent-more"] {
        assert!(seen.contains_key(name), "{name} is drawn: {:?}", seen.keys().collect::<Vec<_>>());
    }
    assert!(!seen.contains_key("agent-list-delta"), "Delta is not here: it is no row of the list at rest");
    let said = cx.update(|cx| {
        let ws = ws.read(cx);
        ws.door_describe(ws.pane_menu.as_ref().and_then(|menu| menu.door.as_ref()).expect("a door"), cx)
    });
    assert!(said.contains("; More agents (1): Delta [not installed]"), "the fold says how many and what each is: {said}");
    // Since build159 item 9 the one that is open in a pane of this window says `(1 open)` after its brackets; the one that is not open says nothing more.
    assert!(said.contains("Alpha (in use) [Found] (1 open); Beta [Found]"), "the ones that are here say one word each: {said}");
    let (more, beta) = (seen["chat-agent-more"], seen["agent-list-beta"]);
    assert!(more[1] >= beta[1] + beta[3] - 0.5, "the fold is below the rows that are here: {more:?} {beta:?}");

    // A press opens it: Delta is a row now, below the fold's row, and the list is still open.
    click(cx, handle, "chat-agent-more", "chat-agent-more");
    let open = spots(cx, handle, "");
    let (more, delta) = (open.get("chat-agent-more").copied().expect("the fold's row stays"), open.get("agent-list-delta").copied().expect("Delta is a row once the fold is open"));
    assert!(delta[1] >= more[1] + more[3] - 0.5, "below the fold's row: {delta:?} {more:?}");
    assert!(open.contains_key("agent-list-alpha"), "and the list is still there: it was not put away by the press on the fold");
    cx.update(|cx| assert!(ws.read(cx).pane_menu.is_some(), "the menu of the pane is still open"));

    // A second press shuts it again.
    click(cx, handle, "chat-agent-more", "chat-agent-more");
    let shut = spots(cx, handle, "");
    assert!(!shut.contains_key("agent-list-delta") && shut.contains_key("chat-agent-more"), "{:?}", shut.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_press_on_a_row_of_the_fold_says_what_it_did_and_never_starts_the_agent(cx: &mut TestAppContext) {
    let home = TestHome::new("fold-press");
    let (_guard, handle, ws) = a_thread(cx, &home, "Alpha");
    open_list(cx, handle, &ws);
    click(cx, handle, "chat-agent-more", "chat-agent-more");
    let panes_before = cx.update(|cx| ws.read(cx).panes.keys().copied().collect::<Vec<_>>());
    click(cx, handle, "agent-list-delta", "agent-list-delta");
    // Delta has no install line that Cursio knows, so the pane says so in a plain line, and nothing else happened.
    let note = cx.update(|cx| ws.read(cx).panes[&THREAD].note.as_ref().map(|note| (note.text.clone(), note.bad)));
    let (text, bad) = note.expect("a row of the fold that is pressed says what it did");
    assert!(text.starts_with("Delta is not installed"), "{text}");
    assert!(bad, "an agent with no install line known says it as a trouble: {text}");
    assert_eq!(cx.update(|cx| ws.read(cx).panes.keys().copied().collect::<Vec<_>>()), panes_before, "no pane was opened or closed by it");
    cx.update(|cx| assert!(ws.read(cx).pane_menu.is_none(), "a choice puts the list away, as it always did"));
}

#[gpui_kit::test]
fn a_list_in_which_no_agent_is_here_has_all_of_them_open_and_says_so_in_one_line(cx: &mut TestAppContext) {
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
    assert!(!seen.contains_key("chat-agent-more"), "there is nothing to fold away where nothing is here: {:?}", seen.keys().collect::<Vec<_>>());
    let (words, delta) = (seen["agent-list-none"], seen.get("agent-list-delta").copied().expect("the agents that could be installed stand there at once"));
    assert!(words[1] + words[3] <= delta[1] + 0.5, "the words are over the rows: {words:?} {delta:?}");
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
    // A name that is longer than a row has room for: it ends in an ellipsis and does not make the row, or the list, wider.
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.config.own_acp.push(crate::config::AcpAgentConfig { name: "An agent whose name is much longer than a row has room for".to_string(), command: "sh".to_string(), ..Default::default() });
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
        click(cx, handle, "chat-agent-more", "chat-agent-more");
        let seen = spots(cx, handle, "");
        let card = seen.get("pane-menu").copied().unwrap_or_else(|| panic!("the list is drawn at {width}: {:?}", seen.keys().collect::<Vec<_>>()));
        let inner = card[2] - 12.0;
        let mut checked = 0;
        for (name, child) in seen.iter().filter(|(name, _)| name.starts_with("agent-list") || name.starts_with("chat-agent-")) {
            checked += 1;
            assert!(child[2] <= inner + 0.5, "{name} is {} wide at {width}: wider than the list's inside, {inner}", child[2]);
            assert!(child[0] >= card[0] - 0.5 && child[0] + child[2] <= card[0] + card[2] + 0.5, "{name} stands out of the list at {width}: {child:?} in {card:?}");
        }
        assert!(checked >= 6, "the head, the rows, the fold and the foot were looked at: {checked}");
        cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.close_pane_menu(window, cx))).unwrap();
    }
}
