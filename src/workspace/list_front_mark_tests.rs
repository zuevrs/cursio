//! The mark of a row of the vertical list when its tab holds several agents (b991; the pictures of 3 and 5 agents in one tab).
//! The card in front of the stack is the pane that the row's title names, the one that has the keyboard, as the strip's card in front is, while the dot at its corner is
//! still the pane that needs the person; and the cards behind it stand clear of the title instead of touching its first letter. A window of GPUI's test platform with
//! stand-in panes whose agents are set as the server tells them, in the plain look (`widgets::set_agent_icons`; a test starts in it, and the stack is every look's since A681).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::config::{AgentIcons, TabsLayout};
use crate::sidebar as model;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const FIRST: PaneId = 9810;

/// The agents of the panes of a tab, in the order the panes lie (they are told apart by their marks).
const AGENTS: [&str; 5] = ["claude", "codex", "omp", "gemini", "opencode"];

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What the server says of a pane: the agent `name` is at this.
fn status(name: &str, state: AgentState) -> PaneStatus {
    PaneStatus {
        state,
        message: None,
        serial: 1,
        task: None,
        activity: None,
        agent: Some(name.to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// A window of 1000 x 700 with the vertical list, a tab for each of `counts` (the first in front) holding that many agents, each at work.
fn open(cx: &mut TestAppContext, counts: &'static [usize]) -> Opened {
    widgets::set_agent_icons(AgentIcons::Plain);
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (n, panes) in counts.iter().enumerate() {
            let ids: Vec<PaneId> = (0..*panes).map(|k| FIRST + (n * 10 + k) as PaneId).collect();
            tab_of(&mut ws, &ids, &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws.config.tabs = TabsLayout::Vertical;
        ws
    });
    for (n, panes) in counts.iter().enumerate() {
        for (k, name) in AGENTS.iter().enumerate().take(*panes) {
            say(cx, &workspace, FIRST + (n * 10 + k) as PaneId, name, AgentState::Working);
        }
    }
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, workspace)
}

/// The agent `name` in the pane is at `state`.
fn say(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, name: &str, state: AgentState) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.status = Some(status(name, state)));
        workspace.update(cx, |_, cx| cx.notify());
    });
}

fn picture(face: &widgets::Face) -> String {
    match face {
        widgets::Face::Glyph(path) | widgets::Face::Logo(path) => path.to_string(),
        widgets::Face::Initials(letters) => format!("initials {letters}"),
    }
}

/// The picture of each pane of the first tab as the strip asks for it, by pane.
fn strip_pictures(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<(PaneId, String)> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let leaves = ws.float.panes(&ws.tabs[0]);
        ws.badges_told_by_program(&leaves, &ws.agents(cx), cx).iter().map(|badge| (badge.pane, picture(&badge.face))).collect()
    })
}

#[gpui_kit::test]
fn the_front_mark_of_a_pile_is_the_pane_that_has_the_keyboard_and_its_dot_is_the_pane_that_needs_the_person(cx: &mut TestAppContext) {
    static THREE: [usize; 1] = [3];
    let (_guard, _handle, workspace) = open(cx, &THREE);
    let (first, second, third) = (FIRST, FIRST + 1, FIRST + 2);
    // The second pane (codex) asks the person; the third (omp) has the keyboard; the first (claude) works.
    say(cx, &workspace, second, "codex", AgentState::Waiting);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.tabs[0].focused = third));
    let pictures = strip_pictures(cx, &workspace);
    let of = |pane: PaneId| pictures.iter().find(|(id, _)| *id == pane).map(|(_, picture)| picture.clone()).expect("a picture for the pane");
    assert_ne!(of(second), of(third), "the scene is of two different agents: {pictures:?}");
    let row = cx.update(|cx| workspace.read(cx).sidebar_rows(cx).remove(0));
    assert!(model::is_pile(row.panes) && row.panes == 3, "the tab is a pile of three: {} panes", row.panes);
    assert_eq!(picture(&row.face), of(third), "the card in front is the pane that has the keyboard, whose name the title is (the strip's card in front is the same)");
    assert_eq!(row.look, rail::Look::Waiting, "and the dot at its corner is still the pane that needs the person");
    assert_eq!(model::status_of(&row), Some(mark::Status::Needs));
    // The keyboard goes to the first pane: the card in front follows it, and the dot stays where the person is wanted.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.tabs[0].focused = first));
    let row = cx.update(|cx| workspace.read(cx).sidebar_rows(cx).remove(0));
    assert_eq!(picture(&row.face), of(first), "the card in front follows the keyboard");
    assert_eq!(row.look, rail::Look::Waiting, "and the dot does not");
}

// MENDED to the new fact (the list's mark is the fan of the row, `sidebar/fan.rs`): the cards stand in a column of their own, as wide as they lie at rest, and the title begins after that
// column, so the titles of rows that hold different numbers of panes no longer stand on one line (the check that they did is gone with the look it held). What stays is that a row of cards is
// no taller than the list's own row, that the box is as wide as the fan says, and that no card stands under the title.
#[gpui_kit::test]
fn the_cards_of_a_row_stand_in_a_column_of_their_own_before_its_title_at_one_two_three_and_five_agents(cx: &mut TestAppContext) {
    static COUNTS: [usize; 4] = [1, 2, 3, 5];
    let (_guard, handle, _workspace) = open(cx, &COUNTS);
    for _ in 0..2 {
        spots(cx, handle, "side-");
    }
    let all = spots(cx, handle, "side-");
    for (n, panes) in COUNTS.iter().enumerate() {
        let row = all[&format!("side-tab-{n}")];
        let pitch = crate::scale::row_height(crate::scale::Row::Tab);
        assert!((row[3] - pitch).abs() < 0.5, "the row of {panes} agents is {} high: a row of cards does not make a row taller than the list's own {pitch}", row[3]);
        let pile = all[&format!("side-pile-{n}")];
        let wide = crate::sidebar::fan::width(crate::sidebar::fan::cards(*panes), 0.0);
        assert!((pile[2] - wide).abs() < 0.5, "the cards of {panes} agents lie {} wide at rest, and the fan says {wide}", pile[2]);
        let name = all[&format!("side-title-name-{n}")];
        let clear = name[0] - (pile[0] + pile[2]);
        assert!(clear >= 0.0, "{panes} agents: the last card ends {} points after the title begins (cards {pile:?}, title {name:?})", -clear);
    }
}
