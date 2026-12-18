//! The quiet `+N` of a tab that holds more agents than its stack has cards (b992: the strip says `+2` at five agents, the
//! vertical list and the overview said nothing). The list says it at the end of the row's title line and the overview card at its foot, after the stack, in the muted ink of the
//! strip's; a tab of three or fewer says nothing new. A window of GPUI's test platform with stand-in panes whose agents are set as the server tells them, in the plain look
//! (`widgets::set_agent_icons`; a test starts in it, and the stack is every look's since A681) or in the colour look where a test says so.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::config::{AgentIcons, TabsLayout};
use crate::mark::stack;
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

/// A window of 1100 x 700 with a tab for each of `COUNTS` (the first in front) holding that many agents at work, drawn as the vertical list, and with `overview` as the Board.
pub(super) fn open(cx: &mut TestAppContext, overview: bool) -> Opened {
    widgets::set_agent_icons(AgentIcons::Plain);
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
            workspace.update(cx, |ws, cx| ws.open_overview(window, cx));
        }
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, workspace)
}

#[gpui_kit::test]
fn the_list_says_how_many_panes_a_stack_holds_at_the_end_of_its_title_line_and_says_nothing_for_a_tab_of_one(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, false);
    let rows = cx.update(|cx| workspace.read(cx).sidebar_rows(cx));
    for _ in 0..2 {
        spots(cx, handle, "side-");
    }
    let all = spots(cx, handle, "side-");
    for (n, panes) in COUNTS.iter().enumerate() {
        // The row counts the panes of its tab as the strip does (a tab of one pane counts one: it is no pile, `is_pile`; mended in `build201_tabs_calm` t1 from the programs
        // among the panes to the panes), and the words are the ones for that many (`+1` for four, `+2` for five): the label is drawn from them.
        assert_eq!(rows[n].panes, *panes, "the row of tab {n} counts its {panes} panes");
        // MENDED to the new fact (A1572): the list says the number of the panes a stack holds (`sidebar::count_words`), whatever the cards of its pile are, where it said `+N` for the panes
        // that the pile had no card for and nothing for three or fewer. The `+N` of the strip and of the Board stays (`mark::stack::more_words`, asked of the place that says it, b3483).
        assert_eq!(crate::sidebar::count_words(rows[n].panes), (*panes >= 2).then(|| panes.to_string()), "the words of {panes} agents");
        assert_eq!(mark::stack::more_words(mark::stack::LIST, rows[n].panes), (*panes > 3).then(|| format!("+{}", panes - 3)), "the words of the strip for {panes} agents");
        let said = all.get(&format!("side-more-{n}")).copied();
        if *panes <= 1 {
            assert_eq!(said, None, "a tab of {panes} agent is no stack and says no number");
            continue;
        }
        let more = said.unwrap_or_else(|| panic!("a tab of {panes} agents says its number: {:?}", all.keys().collect::<Vec<_>>()));
        let (row, title) = (all[&format!("side-tab-{n}")], all[&format!("side-title-name-{n}")]);
        assert!(more[0] >= title[0] + title[2] - 0.5, "the number of the tab of {panes} agents is after its title: {more:?}, title {title:?}");
        assert!(more[0] + more[2] <= row[0] + row[2] + 0.5, "and inside its row: {more:?}, row {row:?}");
        assert!((more[1] + more[3] / 2.0 - (title[1] + title[3] / 2.0)).abs() <= 2.0, "and on the line of the title: {more:?}, title {title:?}");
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
        let (card, stack) = (all[&format!("overview-card-{n}")], all[&format!("overview-stack-{n}")]);
        assert!(more[0] >= stack[0] + stack[2] - 0.5, "the `+N` of the card of {panes} agents is after its stack: {more:?}, stack {stack:?}");
        assert!(more[0] + more[2] <= card[0] + card[2] + 0.5, "and inside the card: {more:?}, card {card:?}");
        assert!((more[1] + more[3] / 2.0 - (stack[1] + stack[3] / 2.0)).abs() <= 3.0, "and on the line of the stack: {more:?}, stack {stack:?}");
    }
}

// ---- A621: a tab of two idle Threads and a program is ONE pile in every place that draws one ------------------------------------------------------------

/// The tab of his r200 window of 2026-11-07 (A621, «по стопкам не вижу изменений»): a Claude Code Thread, a Terminal pane with a program that is no shell
/// (his was omp's screen) and an OpenCode Thread. The two Threads said hello and were never spoken to, and each keeps the command that began it, as his
/// `state.json` keeps it (`chat: true` and a `command`). Numbers that no other test gives a pane.
const THREADS: [PaneId; 3] = [9900, 9901, 9902];

/// A window of 1100 x 700 with that one tab in front, in the look `icons` says (both looks draw the same stack).
fn open_threads(cx: &mut TestAppContext, icons: AgentIcons) -> Opened {
    widgets::set_agent_icons(icons);
    let (guard, handle, workspace) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &THREADS, "threads", window, cx);
        ws.active = 0;
        ws
    });
    cx.update(|cx| {
        for (pane, who) in [(THREADS[0], "Claude Code"), (THREADS[2], "OpenCode")] {
            let terminal = workspace.read(cx).panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, cx| {
                terminal.started_as(&format!("\"$CURSIO_BIN\" acp --name \"{who}\" -- /bin/sh"));
                let told = [
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: who.into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("pile-{pane}")) },
                ];
                terminal.hears(&told, cx);
            });
        }
        let terminal = workspace.read(cx).panes[&THREADS[1]].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.process = Some("vim".to_string()));
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1100.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, workspace)
}

/// How many cards a stack of this `shape` holds that is `width` wide (`mark::stack::width` the other way round), and none for a stack that was not drawn.
fn cards_of(shape: stack::Shape, drawn: Option<&[f32; 4]>) -> usize {
    let Some(drawn) = drawn else { return 0 };
    (1..=stack::MOST)
        .find(|cards| (stack::width(shape, *cards) - drawn[2]).abs() < 0.5)
        .unwrap_or_else(|| panic!("no stack of {} points is {} wide", shape.w, drawn[2]))
}

/// How many cards the fan of a list row holds at rest that is `drawn` wide (`sidebar::fan::width` the other way round), and none for a mark that was not drawn. MENDED to the new fact: the mark of
/// the list is the fan of the row, whose box is as wide as its cards lie at rest, and no longer the old pile of `stack::LIST`.
fn fan_cards_of(drawn: Option<&[f32; 4]>) -> usize {
    let Some(drawn) = drawn else { return 0 };
    (1..=stack::MOST)
        .find(|cards| (crate::sidebar::fan::width(*cards, 0.0) - drawn[2]).abs() < 0.5)
        .unwrap_or_else(|| panic!("no fan of cards is {} wide at rest", drawn[2]))
}

/// What the window has changed for the next frame: the layout of the tabs, whether the tab is pinned.
pub(super) fn set(cx: &mut TestAppContext, workspace: &Entity<Workspace>, change: impl FnOnce(&mut Workspace)) {
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        change(ws);
        cx.notify();
    }));
}

/// The cards that the four places draw for the tab, as boxes that were measured and not as a number that a place was asked for: the pile in the vertical list
/// (`side-pile-0`), the strip's stack (a door for each card, `tab-disc-0-N`), the stack in the pinned tab's compact chip (its width, `tabs::pinned_width`) and the
/// stack at the corner of the overview's card (`overview-stack-0`).
fn cards_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> [usize; 4] {
    set(cx, workspace, |ws| ws.config.tabs = TabsLayout::Vertical);
    let list = fan_cards_of(spots(cx, handle, "side-pile-").get("side-pile-0"));
    set(cx, workspace, |ws| ws.config.tabs = TabsLayout::Horizontal);
    let strip = spots(cx, handle, "tab-disc-").keys().filter(|name| name.starts_with("tab-disc-0-")).count();
    set(cx, workspace, |ws| ws.tabs[0].pinned = true);
    let chip_width = spots(cx, handle, "tab-").get("tab-0").map_or(0.0, |chip| chip[2]);
    let chip = (1..=stack::MOST).find(|cards| (tabs::pinned_width(stack::width(stack::STRIP, *cards)) - chip_width).abs() < 0.5).unwrap_or(0);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_overview(window, cx))).expect("the window is open");
    // MENDED to the new fact: the card of the Board has its own square stack (`stack::BOARD`), no longer the strip's 24 x 20.
    let overview = cards_of(stack::BOARD, spots(cx, handle, "overview-stack-").get("overview-stack-0"));
    [list, strip, chip, overview]
}

#[gpui_kit::test]
fn a_tab_of_two_idle_threads_and_a_program_is_a_pile_of_three_in_the_list_the_strip_the_pinned_chip_and_the_overview(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_threads(cx, AgentIcons::Colour);
    let rows = cx.update(|cx| workspace.read(cx).sidebar_rows(cx));
    // The row of the list counts the panes of its tab: the two Threads, which have said nothing of how they are, are two of them.
    assert_eq!(rows[0].panes, 3, "the row counts a Thread that has had no turn, and the program beside them");
    let drawn = cards_drawn(cx, handle, &workspace);
    eprintln!("cards drawn: list {} strip {} pinned chip {} overview {}", drawn[0], drawn[1], drawn[2], drawn[3]);
    assert_eq!(drawn, [3, 3, 3, 3], "the cards of the list, the strip, the pinned chip and the overview, for two idle Threads and a program");
}

/// His own file says `agent_icons = "plain"` (and the trial window copies it), the look that a file saying nothing has since A681: it used to draw ONE tile for a tab, and in the list
/// the two bands of build133's pile above it, which is why a stack of cards did not show in his window. It draws the stack as the other look does, and the tab counts the same three panes.
#[gpui_kit::test]
fn in_the_plain_look_the_same_tab_counts_three_panes_and_draws_the_same_stack(cx: &mut TestAppContext) {
    // m2 of A681 (mended to the NEW fact: this test said that Plain drew the old bands and one tile with a `+2`): the stack is every look's.
    let (_guard, handle, workspace) = open_threads(cx, AgentIcons::Plain);
    set(cx, &workspace, |ws| ws.config.tabs = TabsLayout::Vertical);
    let rows = cx.update(|cx| workspace.read(cx).sidebar_rows(cx));
    assert_eq!(rows[0].panes, 3, "the same count as in the colour look");
    assert_eq!(crate::sidebar::fan::cards(rows[0].panes), 3, "a card for each of the three panes");
    let list = spots(cx, handle, "side-");
    assert!(list.contains_key("side-tab-0"), "the row of the tab is drawn: {:?}", list.keys().collect::<Vec<_>>());
    assert!(list.contains_key("side-pile-0"), "the stack of cards is drawn in the plain look too: {:?}", list.keys().collect::<Vec<_>>());
    set(cx, &workspace, |ws| ws.config.tabs = TabsLayout::Horizontal);
    let strip = spots(cx, handle, "tab-");
    for card in 0..3 {
        assert!(strip.contains_key(&format!("tab-disc-0-{card}")), "the strip draws a card for each of the three panes: {:?}", strip.keys().collect::<Vec<_>>());
    }
    assert!(!strip.contains_key("tab-more-0"), "and three panes have no `+N`: {:?}", strip.keys().collect::<Vec<_>>());
}

// ---- A667: a Thread and a shell at its prompt are a pile of two: ONE count of the panes in every place -----------------------------------------------------

/// The tab of his r215 window of 2026-11-08 21:54 (A667, «сейчас ничего не отображается»): a Thread over a Terminal pane that stands at its shell's prompt. The strip drew two
/// cards for it and the list none, because the row counted the programs among its panes and a shell at its prompt is none. Numbers that no other test gives a pane.
const PAIR: [PaneId; 2] = [9910, 9911];

/// A window of 1100 x 700 with that one tab in front, in the look `icons` says: the first pane is a Claude Code Thread that said hello, the second a plain shell.
pub(super) fn open_pair(cx: &mut TestAppContext, icons: AgentIcons) -> Opened {
    widgets::set_agent_icons(icons);
    let (guard, handle, workspace) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &PAIR, "pair", window, cx);
        ws.active = 0;
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&PAIR[0]].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.started_as("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /bin/sh");
            let told = [
                crate::chat::Event::Reset,
                crate::chat::Event::Hello { who: "Claude Code".into(), cwd: format!("/w/{}", PAIR[0]), ready: true, session: Some("pair-a".into()) },
            ];
            terminal.hears(&told, cx);
        });
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1100.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, workspace)
}

#[gpui_kit::test]
fn a_thread_and_a_shell_at_its_prompt_are_a_pile_of_two_in_the_list_as_in_the_strip_the_pinned_chip_and_the_overview(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_pair(cx, AgentIcons::Colour);
    let rows = cx.update(|cx| workspace.read(cx).sidebar_rows(cx));
    assert_eq!(rows[0].panes, 2, "the row counts the PANES of its tab, as the strip does: the Thread and the shell at its prompt");
    let drawn = cards_drawn(cx, handle, &workspace);
    eprintln!("cards drawn: list {} strip {} pinned chip {} overview {}", drawn[0], drawn[1], drawn[2], drawn[3]);
    assert_eq!(drawn, [2, 2, 2, 2], "the cards of the list, the strip, the pinned chip and the overview, for a Thread and a shell at its prompt");
}
