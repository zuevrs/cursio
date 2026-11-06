//! The quiet `+N` of a tab that holds more agents than its stack has cards (b992; `.par/ref/pack_window_leftovers_g/stack_notes.md`: the strip says `+2` at five agents, the
//! vertical list and the overview said nothing). The list says it at the end of the row's title line and the overview card at its foot, after the stack, in the muted ink of the
//! strip's; a tab of three or fewer says nothing new. A window of GPUI's test platform with stand-in panes whose agents are set as the server tells them, in the raised-tile
//! look (`widgets::set_agent_icons`: a test starts with the plain one).

use super::door_tests::{quiet_workspace, tab_of};
use super::overview::ViewMode;
use super::popover_kit::{spots, window};
use super::*;
use crate::config::{AgentIcons, TabsLayout};
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const FIRST: PaneId = 9850;

/// The agents of the panes of a tab, in the order the panes lie (they are told apart by their marks, and each is a program the tab counts).
const AGENTS: [&str; 6] = ["claude", "codex", "omp", "gemini", "opencode", "cursor"];

/// How many agents each tab holds: one (no stack), three (the most cards), four and five (`+1` and `+2`).
static COUNTS: [usize; 4] = [1, 3, 4, 5];

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn at_work(name: &str) -> PaneStatus {
    PaneStatus {
        state: AgentState::Working,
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

/// A window of 1100 x 700 with a tab for each of `COUNTS` (the first in front) holding that many agents at work, drawn as the vertical list, and with `overview` as the Grid.
fn open(cx: &mut TestAppContext, overview: bool) -> Opened {
    widgets::set_agent_icons(AgentIcons::Tile);
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for (n, panes) in COUNTS.iter().enumerate() {
            let ids: Vec<PaneId> = (0..*panes).map(|k| FIRST + (n * 10 + k) as PaneId).collect();
            tab_of(&mut ws, &ids, &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws.config.tabs = TabsLayout::Vertical;
        ws
    });
    for (n, panes) in COUNTS.iter().enumerate() {
        for (k, name) in AGENTS.iter().enumerate().take(*panes) {
            cx.update(|cx| {
                let terminal = workspace.read(cx).panes[&(FIRST + (n * 10 + k) as PaneId)].terminal.clone();
                terminal.update(cx, |terminal, _| terminal.status = Some(at_work(name)));
                workspace.update(cx, |_, cx| cx.notify());
            });
        }
    }
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1100.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        if overview {
            workspace.update(cx, |ws, cx| ws.open_overview_in(ViewMode::Grid, window, cx));
        }
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, workspace)
}

#[gpui_kit::test]
fn the_list_says_how_many_agents_more_than_three_a_tab_holds_at_the_end_of_its_title_line_and_says_nothing_for_three_or_fewer(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, false);
    let rows = cx.update(|cx| workspace.read(cx).sidebar_rows(cx));
    for _ in 0..2 {
        spots(cx, handle, "side-");
    }
    let all = spots(cx, handle, "side-");
    for (n, panes) in COUNTS.iter().enumerate() {
        // The row counts the agents of its tab (a tab of one pane counts none: it is no pile, `tab_programs_inside`), and the words are the ones for that many
        // (`+1` for four, `+2` for five): the label is drawn from them.
        assert_eq!(rows[n].programs, if *panes < 2 { 0 } else { *panes }, "the row of tab {n} counts the programs of its {panes} panes");
        assert_eq!(mark::stack::more_words(rows[n].programs), (*panes > 3).then(|| format!("+{}", panes - 3)), "the words of {panes} agents");
        let said = all.get(&format!("side-more-{n}")).copied();
        if *panes <= 3 {
            assert_eq!(said, None, "a tab of {panes} agents says no `+N`: its stack has a card for each");
            continue;
        }
        let more = said.unwrap_or_else(|| panic!("a tab of {panes} agents says `+{}`: {:?}", panes - 3, all.keys().collect::<Vec<_>>()));
        let (row, title) = (all[&format!("side-tab-{n}")], all[&format!("side-title-name-{n}")]);
        assert!(more[0] >= title[0] + title[2] - 0.5, "the `+N` of the tab of {panes} agents is after its title: {more:?}, title {title:?}");
        assert!(more[0] + more[2] <= row[0] + row[2] + 0.5, "and inside its row: {more:?}, row {row:?}");
        assert!((more[1] + more[3] / 2.0 - (title[1] + title[3] / 2.0)).abs() <= 2.0, "and on the line of the title: {more:?}, title {title:?}");
        assert!((row[3] - 32.0).abs() < 0.5, "the row keeps the pitch of 32: {}", row[3]);
    }
}

#[gpui_kit::test]
fn the_card_of_the_overview_says_how_many_agents_more_than_three_a_tab_holds_after_its_stack_and_says_nothing_for_three_or_fewer(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, true);
    // The card counts the panes that have a card of their own in its stack (`badges`), and says the words for that many.
    let counted: Vec<usize> = cx.update(|cx| {
        let ws = workspace.read(cx);
        let agents = ws.agents(cx);
        ws.tabs.iter().map(|tab| ws.badges(&ws.float.panes(tab), &agents).len()).collect()
    });
    for _ in 0..2 {
        spots(cx, handle, "overview-");
    }
    let all = spots(cx, handle, "overview-");
    for (n, panes) in COUNTS.iter().enumerate() {
        assert_eq!(counted[n], *panes, "the card of tab {n} stands for {panes} panes");
        let said = all.get(&format!("overview-more-{n}")).copied();
        if *panes <= 3 {
            assert_eq!(said, None, "the card of a tab of {panes} agents says no `+N`: its stack has a card for each");
            continue;
        }
        let more = said.unwrap_or_else(|| panic!("the card of a tab of {panes} agents says `+{}`: {:?}", panes - 3, all.keys().collect::<Vec<_>>()));
        let (title, close) = (all[&format!("overview-title-name-{n}")], all[&format!("overview-close-{n}")]);
        assert!(more[0] + more[2] <= title[0] + 0.5, "the `+N` of the card of {panes} agents is before the title, after the stack: {more:?}, title {title:?}");
        assert!(more[0] + more[2] <= close[0], "and well before the close button: {more:?}, close {close:?}");
        assert!((more[1] + more[3] / 2.0 - (title[1] + title[3] / 2.0)).abs() <= 3.0, "and on the line of the title, at the card's foot: {more:?}, title {title:?}");
    }
}
