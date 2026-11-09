//! A plain shell has no card on the Board and no row in the List (S3-12 of the third audit; the owner chose agents only there, 2026-10-20):
//! a tab that never ran an agent stood in the Done tray as an empty card, and a shell that rang counted as a tab that needs the person.
//! The tab stays in the strip, in the sidebar and in the Grid, and a Terminal that runs an agent keeps its card. The windows are of GPUI's
//! test platform with plain panes that say how they stand (no program starts).

use super::names_tests::{Opened, attach_seen_tab, attach_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::activity::Stand;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;

/// A tab as the window lays it: where it would stand, how it stands in the one order of agents, the tab that began it, and whether it is
/// plain shells.
fn tab(column: Column, stand: Stand, head: Option<usize>, shell: bool) -> Placed {
    Placed { column, plain: column, stand, head, shell }
}

#[test]
fn a_tab_of_plain_shells_is_on_no_tray_under_no_head_and_calls_for_nobody() {
    // 0 an agent that asks. 1 a plain shell that rang while nobody looked: it stood in the first tray and counted as a tab that needs the
    // person. 2 a Manager at work. 3 a plain shell that the Manager began: it stood under the Manager's card. 4 an agent that finished and
    // that the shell 1 began (what a shell began is alone: a card does not stand under a card that is not there).
    let tabs = [
        tab(Column::NeedsInput, Stand::NeedsYou, None, false),
        tab(Column::NeedsInput, Stand::Unread, None, true),
        tab(Column::Working, Stand::Running, None, false),
        tab(Column::IdleDone, Stand::Draft, Some(2), true),
        tab(Column::IdleDone, Stand::Done, Some(1), false),
    ];
    let laid = lay_out(&tabs);
    assert_eq!(laid.by_col, [vec![0], vec![2], vec![], vec![4]], "the shells are on no tray");
    assert_eq!(laid.by_state, [vec![0], vec![2], vec![], vec![4]], "and in no row of the List");
    assert_eq!((0..5).map(|ix| laid.shows(ix)).collect::<Vec<_>>(), [true, false, true, false, true]);
    assert_eq!(laid.cards(), 3);
    assert!(laid.kids[2].is_empty() && laid.under[3].is_none(), "the shell the Manager began is not a card under it");
    assert_eq!(laid.under[4], None, "what a shell began is alone");
    assert_eq!(laid.calls, [true, false, false, false, false], "a shell that rang calls for nobody");
    assert_eq!(laid.head(0), 1, "the first tray's number is the one card that asks");
    let alerts = Alerts::of(&laid);
    assert_eq!(alerts, Alerts { asking: 1, review: 0 }, "one tab needs the person, not two");
    assert_eq!(alerts.badge().as_deref(), Some("1"));
}

#[test]
fn a_window_of_plain_shells_alone_has_no_card_and_nothing_waits() {
    let laid = lay_out(&[tab(Column::IdleDone, Stand::Draft, None, true), tab(Column::NeedsInput, Stand::Unread, None, true)]);
    assert_eq!(laid.cards(), 0);
    assert!(laid.by_col.iter().chain(&laid.by_state).all(Vec::is_empty), "no tray holds a card and no section a row");
    assert_eq!(Alerts::of(&laid), Alerts { asking: 0, review: 0 });
    assert_eq!(Alerts::of(&laid).badge(), None, "the button of the Board has no number");
}

#[test]
fn keys_that_are_on_no_card_land_on_the_first_card_whichever_way_they_go() {
    // Tab 0 is a plain shell: the Board was opened over it, and it has no card for the keys to be on.
    let by_col = [vec![4, 7], vec![2], Vec::new(), vec![1, 3]];
    for (at, way) in [Way::Up, Way::Down, Way::Left, Way::Right].into_iter().enumerate() {
        assert_eq!(step_board(&by_col, 0, way), 4, "arrow {at} from a tab that has no card goes to the first card of the first tray");
    }
    // The first tray having none, it is the first card of the next.
    assert_eq!(step_board(&[Vec::new(), vec![5, 6], Vec::new(), Vec::new()], 0, Way::Down), 5);
    // The List does the same with its rows (it always did).
    assert_eq!(step_list(&[Vec::new(), vec![5, 6], Vec::new(), vec![1]], 0, Way::Down), 5);
}

/// Five tabs, the shell in front: 0 an agent that asks, 1 an agent that finished and was seen, 2 a plain shell, 3 a plain shell that rang, 4 an
/// agent that has said nothing (the process poll names it).
fn mixed(cx: &mut TestAppContext) -> Opened {
    popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let asks = pane_info(1, "claude", Some(status_of(AgentState::Waiting, "Needs approval: Run cargo test", "Draft the migration", 1)));
        attach_tab(&mut ws, &asks, Some("asker"), window, cx);
        attach_seen_tab(&mut ws, &pane_info(2, "claude", Some(status_of(AgentState::Done, "Done", "Fix the build", 2))), Some("finished"), window, cx);
        attach_tab(&mut ws, &pane_info(3, "zsh", None), Some("shell"), window, cx);
        let rang = attach_tab(&mut ws, &pane_info(4, "zsh", None), Some("rang"), window, cx);
        if let Some(pane) = ws.panes.get_mut(&rang) {
            pane.attention = true;
        }
        attach_tab(&mut ws, &pane_info(5, "claude", None), Some("quiet"), window, cx);
        ws.active = 2;
        ws
    })
}

/// What `describe` says in a view.
fn described(cx: &mut TestAppContext, opened: &Opened, mode: ViewMode) -> String {
    open(cx, opened, mode);
    opened.2.update(cx, |ws, cx| {
        let mut out = String::new();
        ws.overview_describe(&mut out, cx);
        out
    })
}

/// The line of a dump that begins `name: `, as a script reads it.
fn line_of<'a>(dump: &'a str, name: &str) -> &'a str {
    dump.lines().find_map(|line| line.strip_prefix(&format!("{name}: "))).unwrap_or_else(|| panic!("no `{name}` line in:\n{dump}"))
}

/// The names of the cards (and rows) that a frame drew, `overview-card-N`, in order.
fn cards_drawn(cx: &mut TestAppContext, (_, handle, _): &Opened) -> Vec<String> {
    let mut names: Vec<String> = popover_kit::drawn(cx, *handle, "overview-card-")
        .into_iter()
        .filter(|name| name.trim_start_matches("overview-card-").parse::<usize>().is_ok())
        .collect();
    names.sort();
    names
}

/// Whether the dump has a card line for tab `ix`.
fn has_card(dump: &str, ix: usize) -> bool {
    dump.lines().any(|line| line.contains(&format!("card {ix}:")))
}

#[gpui_kit::test]
fn the_board_and_the_list_tell_of_agents_only_and_the_grid_of_every_tab(cx: &mut TestAppContext) {
    let opened = mixed(cx);
    for mode in [ViewMode::Board, ViewMode::List] {
        let dump = described(cx, &opened, mode);
        // three lanes (build6_board_lanes): the Board has three lanes (Review is no lane).
        // the List in wide rows (build6_board_decide): and so has the List, its rows in the lanes' order under the lanes' three words.
        let (trays, heads) = ("Needs you [0] | Working [] | Done [1, 4]", "Needs you 1 | Working 0 | Done 2");
        assert_eq!(line_of(&dump, "overview trays"), trays, "{mode:?}: the agents, in their trays\n{dump}");
        assert_eq!(line_of(&dump, "overview heads"), heads, "{mode:?}");
        assert!(line_of(&dump, "overview hint").ends_with("(badge 1)"), "{mode:?}: the shell that rang does not count: {dump}");
        for agent in [0, 1, 4] {
            assert!(has_card(&dump, agent), "{mode:?}: the agent in tab {agent} has its card or row:\n{dump}");
        }
        for shell in [2, 3] {
            assert!(!has_card(&dump, shell), "{mode:?}: the shell in tab {shell} has none:\n{dump}");
        }
        assert!(!dump.contains("overview empty"), "{mode:?}: a window with agents has no empty words:\n{dump}");
        assert_eq!(cards_drawn(cx, &opened), ["overview-card-0", "overview-card-1", "overview-card-4"], "{mode:?}: what is drawn is what is said");
    }
    // The number on the Board's button in the bar is the same count.
    let badge = opened.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        ws.board_alerts(&agents, cx).badge()
    });
    assert_eq!(badge.as_deref(), Some("1"));
    // The Grid, and the strip, still have every tab: the shells are tabs.
    let grid = described(cx, &opened, ViewMode::Grid);
    for tab in 0..5 {
        assert!(has_card(&grid, tab), "the Grid has a miniature of tab {tab}:\n{grid}");
    }
    assert_eq!(opened.2.update(cx, |ws, _| ws.tabs.len()), 5);
}

#[gpui_kit::test]
fn a_window_with_no_agent_says_so_in_every_tray_of_the_board_and_the_list(cx: &mut TestAppContext) {
    let opened = popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        attach_tab(&mut ws, &pane_info(1, "zsh", None), Some("one"), window, cx);
        let rang = attach_tab(&mut ws, &pane_info(2, "zsh", None), Some("two"), window, cx);
        if let Some(pane) = ws.panes.get_mut(&rang) {
            pane.attention = true;
        }
        ws.active = 0;
        ws
    });
    for mode in [ViewMode::Board, ViewMode::List] {
        let dump = described(cx, &opened, mode);
        // three lanes (build6_board_lanes): the Board's three lanes say their words.
        // the List in wide rows (build6_board_decide): the List's three sections say the same words (it had a fourth, Review, with its own).
        // MENDED to the new fact (`design23`, o2): the Board's lanes are folded into their heads, and each says `nothing` after its word.
        let board_empty = "Needs you \u{b7} nothing | Working \u{b7} nothing | Done \u{b7} nothing";
        let (trays, heads) = ("Needs you [] | Working [] | Done []", "Needs you 0 | Working 0 | Done 0");
        let empty = if mode == ViewMode::Board { board_empty } else { "Nothing needs you | No agent is working | Nothing is done yet" };
        assert_eq!(line_of(&dump, "overview trays"), trays, "{mode:?}\n{dump}");
        assert_eq!(line_of(&dump, "overview heads"), heads, "{mode:?}");
        assert_eq!(line_of(&dump, "overview hint"), "Nothing waits for you (badge none)", "{mode:?}: the shell that rang asks for nobody");
        // The words of an empty tray, which the List always said, the Board says them in each tray when it has no card at all.
        assert_eq!(line_of(&dump, "overview empty"), empty, "{mode:?}");
        assert!(!has_card(&dump, 0) && !has_card(&dump, 1), "{mode:?}: the shells have no card:\n{dump}");
        assert!(cards_drawn(cx, &opened).is_empty(), "{mode:?}: and nothing is drawn for them");
    }
}

/// A tab for a pane that is already attached.
fn push_tab(ws: &mut Workspace, id: PaneId, name: &str) {
    ws.session.unregister(id);
    let tab = ws.next_tab;
    ws.next_tab += 1;
    ws.tabs.push(Tab { id: tab, root: Node::Leaf(id), focused: id, name: Some(name.to_string()), kept_with: None, pinned: false, zoomed: None });
}

#[gpui_kit::test]
fn a_terminal_that_runs_an_agent_keeps_its_card_and_one_that_never_did_has_none(cx: &mut TestAppContext) {
    // Panes that are attached have ids far from those that `spawn_pane` hands out, which count up from the first.
    let opened = popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        // 0: a plain shell. 1: a shell whose agent says how it stands by hooks. 2: a shell whose program the process poll found to be an agent.
        attach_tab(&mut ws, &pane_info(1001, "zsh", None), Some("shell"), window, cx);
        attach_tab(&mut ws, &pane_info(1002, "zsh", Some(status_of(AgentState::Working, "Working", "Write the docs", 1))), Some("hooks"), window, cx);
        attach_tab(&mut ws, &pane_info(1003, "claude", None), Some("poll"), window, cx);
        // 3: a shell that ended. 4: an agent that ended after it said how it stood (its card stays, the one to review).
        let ended_shell = attach_tab(&mut ws, &pane_info(1004, "zsh", None), Some("ended shell"), window, cx);
        let ended_agent = attach_tab(&mut ws, &pane_info(1005, "claude", Some(status_of(AgentState::Done, "Done", "Ship it", 2))), Some("ended agent"), window, cx);
        for id in [ended_shell, ended_agent] {
            if let Some(pane) = ws.panes.get(&id) {
                pane.terminal.update(cx, |terminal, _| terminal.exited = Some(0));
            }
        }
        // 5: a pane that was started with an agent and that the poll has not found yet (a task that was just started: its card is there at
        // once). 6: one that was started with a command that is no agent's.
        let started = ws.spawn_pane(None, Some("claude".to_string()), window, cx);
        push_tab(&mut ws, started, "started");
        let other = ws.spawn_pane(None, Some("ls".to_string()), window, cx);
        push_tab(&mut ws, other, "other");
        ws.active = 0;
        ws
    });
    let (cards, listed) = opened.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let laid = ws.board_layout(&agents, cx);
        let cards: Vec<bool> = (0..ws.tabs.len()).map(|ix| laid.shows(ix)).collect();
        let listed: Vec<bool> = ws.tabs.iter().map(|tab| agents.iter().any(|agent| tab.root.contains(agent.key.1))).collect();
        (cards, listed)
    });
    assert_eq!(cards, [false, true, true, false, true, true, false], "the tabs that have a card");
    // `agents()` is the rule for a live pane: a card that is not a listed agent's is one of the three that it leaves out for a moment.
    assert_eq!(listed, [false, true, true, false, false, false, false], "the tabs `agents()` lists");
}

#[gpui_kit::test]
fn the_keys_of_a_board_opened_over_a_shell_go_to_cards_and_never_to_a_tab_that_has_none(cx: &mut TestAppContext) {
    let opened = mixed(cx);
    let cursor = |cx: &mut TestAppContext| opened.2.update(cx, |ws, _| ws.overview.as_ref().map(|overview| overview.cursor));
    let press = |cx: &mut TestAppContext, key: &str| {
        let event = gpui_kit::KeyDownEvent { keystroke: gpui_kit::Keystroke::parse(key).expect("a key"), is_held: false, prefer_character_input: false };
        opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.overview_key(&event, window, cx))).expect("the window is open");
    };
    // The Board is opened over the shell in tab 2, which is where the keys begin: on no card.
    open(cx, &opened, ViewMode::Board);
    assert_eq!(cursor(cx), Some(2));
    press(cx, "down");
    assert_eq!(cursor(cx), Some(0), "the first arrow lands on the first card of the first tray");
    press(cx, "right");
    assert_eq!(cursor(cx), Some(1), "right goes to the Done tray");
    press(cx, "down");
    assert_eq!(cursor(cx), Some(4), "down goes to the next card of it");
    press(cx, "down");
    assert_eq!(cursor(cx), Some(1), "and round, over no shell");
    // The List, the same way: its rows are the agents'.
    open(cx, &opened, ViewMode::List);
    opened.2.update(cx, |ws, _| {
        if let Some(overview) = ws.overview.as_mut() {
            overview.cursor = 3;
        }
    });
    press(cx, "down");
    assert_eq!(cursor(cx), Some(0), "the first row of the List");
    press(cx, "up");
    assert_eq!(cursor(cx), Some(4), "and the last, over no shell");
}
