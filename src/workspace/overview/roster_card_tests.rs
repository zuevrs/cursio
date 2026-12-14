//! The roster of a Terminal Manager's helpers in the head of its pane (`roster_card.rs`, b1692), and the doors and `Close done` that go with it, in windows of GPUI's test platform with plain
//! panes that say how they stand (no program starts, no server is asked): the chip that counts the helpers and those that ask, the card that a press opens with the helpers in the order
//! of need, `Beside` and `To tab` in it and in the Thread's roster, `Close done` for the tabs of the helpers that are done, and the line that the pane's menu has where the head has no
//! room for the chip. Only the first Manager of a test that says so is a Thread.

use super::answer_tests::told;
use super::trays::names_tests::{attach_seen_tab, pane_info, quiet_workspace, status_of};
use super::*;
use crate::chat_ui::ChatView;
use crate::config::PaneHeadShows;
use crate::wire::AgentState;
use crate::workspace::pane_view::HeaderMenuDo;
use crate::workspace::panes::{PaneHudPopover, pane_hud_popover, set_pane_hud_popover};
use crate::workspace::popover_kit::{self, arrived, click, spots};
use crate::workspace::roster_card::HelperCount;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The animations of the window are over, and two frames are drawn: what changed is what the next read sees.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = std::time::Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A window of 1440 by 900 with a Manager in tab 0, in front, and a tab behind it for each of `states`, in the panes after the Manager's, each a helper of it that stands as its state says.
/// With `thread` the Manager shows a Thread, and without it its own screen. What a Thread has written is kept by the whole test process under its pane, so each test has panes of its own.
fn window_with(cx: &mut TestAppContext, manager: PaneId, states: &[AgentState], shows: PaneHeadShows, thread: bool) -> Opened {
    set_pane_hud_popover(None);
    let states: Vec<AgentState> = states.to_vec();
    let opened = popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.pane_head = shows;
        let lead = pane_info(manager, "claude", Some(status_of(AgentState::Working, "Working", "lead the family", manager as u64)));
        attach_seen_tab(&mut ws, &lead, Some("manager"), window, cx);
        ws.session.set_manager(manager, true);
        for (at, state) in states.iter().enumerate() {
            let pane = manager + 1 + at as PaneId;
            let words = match state {
                AgentState::Waiting => "Needs approval: Run cargo test",
                AgentState::Error => "Build failed",
                _ => "Finished",
            };
            let helper = pane_info(pane, "claude", Some(status_of(*state, words, "Run the tests", pane as u64)));
            attach_seen_tab(&mut ws, &helper, Some(&format!("helper {at}")), window, cx);
            ws.session.set_parent_pane(pane, manager);
        }
        ws.active = 0;
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(opened.1, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1440.0), gpui_kit::px(900.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    if thread {
        let terminal = cx.update(|cx| opened.2.read(cx).panes[&manager].terminal.clone());
        cx.update(|cx| {
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&told(manager), cx);
                cx.notify();
            })
        });
        cx.run_until_parked();
        ChatView::forget_told();
    }
    settle(cx, opened.1);
    opened
}

fn panes_of(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> Vec<PaneId> {
    let mut panes: Vec<PaneId> = cx.update(|cx| workspace.read(cx).panes.keys().copied().collect());
    panes.sort_unstable();
    panes
}

/// Whether the card of the roster of `manager` is up.
fn card_is_up(cx: &mut TestAppContext, opened: &Opened, manager: PaneId) -> bool {
    spots(cx, opened.1, "pane-roster-popover-").contains_key(&format!("pane-roster-popover-{manager}"))
}

/// The card is opened as a hand opens it, by a press on the chip, where it is not up already; and it has arrived.
fn open_card(cx: &mut TestAppContext, opened: &Opened, manager: PaneId) {
    if !card_is_up(cx, opened, manager) {
        click(cx, opened.1, "pane-roster-", &format!("pane-roster-{manager}"));
        settle(cx, opened.1);
    }
    assert!(card_is_up(cx, opened, manager), "a press on the chip opens the list");
    arrived(cx, opened.1, "pane-roster-");
}

/// The panes of the rows of the card, from the top.
fn rows_from_the_top(cx: &mut TestAppContext, opened: &Opened) -> Vec<PaneId> {
    let mut rows: Vec<(f32, PaneId)> = spots(cx, opened.1, "pane-roster-row-")
        .iter()
        .map(|(name, at)| (at[1], name.rsplit('-').next().and_then(|pane| pane.parse().ok()).expect("a row is named for its pane")))
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, pane)| pane).collect()
}

/// Whether GPUI draws the chip of the head of `pane`: it is in the window, and not hidden (the part that the head's pointer decides). None where the head has no chip, or is not drawn at all.
fn chip_is_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> Option<bool> {
    cx.update_window(handle, |_, window, _| window.try_find(("pane-roster", pane)).map(|part| part.visible())).expect("the window is open")
}

#[gpui_kit::test]
fn a_terminal_manager_says_how_many_helpers_it_has_and_how_many_ask_and_a_helper_says_nothing(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 61100;
    let opened = window_with(cx, manager, &[Waiting, Working, Done, Waiting], PaneHeadShows::Always, false);
    let (count, of_helper, shows_thread) = cx.update(|cx| {
        let ws = opened.2.read(cx);
        (ws.head_roster(manager, cx), ws.head_roster(manager + 1, cx), ws.panes[&manager].shows_chat())
    });
    assert!(!shows_thread, "the Manager shows its own screen");
    assert_eq!(count, Some(HelperCount { helpers: 4, asking: 2 }), "four helpers, two of them ask");
    assert_eq!(of_helper, None, "a helper that began nothing has no roster");
    let chips = spots(cx, opened.1, "pane-roster-");
    assert!(chips.contains_key(&format!("pane-roster-{manager}")), "the Manager's head has the chip: {:?}", chips.keys().collect::<Vec<_>>());
    assert!(!chips.contains_key(&format!("pane-roster-{}", manager + 1)), "and the head of a helper has none");
}

#[gpui_kit::test]
fn a_helper_that_was_answered_from_another_place_is_at_work_in_the_roster_and_not_counted_as_asking(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 61105;
    let opened = window_with(cx, manager, &[Waiting, Waiting], PaneHeadShows::Always, false);
    // The queue of asks says that the first helper was answered a moment ago, while its program still says that it waits: the Board and the tabs take it as at work, and so does the roster.
    cx.update(|cx| {
        opened.2.update(cx, |ws, _| {
            ws.queue_view.insert(manager + 1, crate::waiting::Standing::Answered);
        })
    });
    let (count, looks) = cx.update(|cx| {
        let ws = opened.2.read(cx);
        (ws.head_roster(manager, cx), ws.chat_family(manager, cx).kids.iter().map(|kin| (kin.pane, kin.look)).collect::<Vec<_>>())
    });
    assert_eq!(count, Some(HelperCount { helpers: 2, asking: 1 }), "only the helper that was not answered asks");
    // The roster lists what asks before what works (`family::Bar::new` sorts by urgency), so the helper that waits is first although it began second.
    assert_eq!(looks, [(manager + 2, rail::Look::Waiting), (manager + 1, rail::Look::Working)]);
}

#[gpui_kit::test]
fn a_manager_that_began_nothing_and_a_manager_that_shows_a_thread_have_no_chip(cx: &mut TestAppContext) {
    use AgentState::*;
    {
        let alone = window_with(cx, 61110, &[], PaneHeadShows::Always, false);
        assert_eq!(cx.update(|cx| alone.2.read(cx).head_roster(61110, cx)), None, "no helper in this window: nothing to count");
        assert!(spots(cx, alone.1, "pane-roster-").is_empty(), "and no chip");
    }
    {
        let thread = window_with(cx, 61120, &[Working, Done], PaneHeadShows::Always, true);
        assert!(cx.update(|cx| thread.2.read(cx).panes[&61120].shows_chat()), "the Manager shows its Thread");
        assert_eq!(cx.update(|cx| thread.2.read(cx).head_roster(61120, cx)), None, "its roster is the card over the Thread's field, not the head's");
        assert!(spots(cx, thread.1, "pane-roster-").is_empty(), "so the head has no chip");
    }
}

#[gpui_kit::test]
fn the_chip_is_drawn_at_rest_only_while_a_helper_asks(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 61130;
    {
        let quiet = window_with(cx, manager, &[Working, Done], PaneHeadShows::Hover, false);
        assert_ne!(chip_is_drawn(cx, quiet.1, manager), Some(true), "no helper asks: the chip comes with the pointer, as the rest of the head");
    }
    {
        let asking = window_with(cx, manager + 10, &[Working, Waiting], PaneHeadShows::Hover, false);
        assert_eq!(chip_is_drawn(cx, asking.1, manager + 10), Some(true), "a helper asks: the head says it at rest, as it does for a pane that asks itself");
    }
    {
        // With the head hidden altogether a Manager whose helper asks is still not a pane that asks nothing: the chip is there.
        let hidden = window_with(cx, manager + 20, &[Working, Waiting], PaneHeadShows::Hidden, false);
        assert_eq!(chip_is_drawn(cx, hidden.1, manager + 20), Some(true), "the head that is hidden is drawn for a helper that asks");
    }
    {
        let hidden = window_with(cx, manager + 30, &[Working, Done], PaneHeadShows::Hidden, false);
        assert_ne!(chip_is_drawn(cx, hidden.1, manager + 30), Some(true), "and not drawn while none asks");
    }
}

#[gpui_kit::test]
fn a_press_on_the_chip_opens_the_list_of_the_helpers_in_the_order_of_need_and_a_second_press_puts_it_away(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 61200;
    let opened = window_with(cx, manager, &[Working, Done, Waiting, Error], PaneHeadShows::Always, false);
    assert!(!card_is_up(cx, &opened, manager), "the list is not there until it is asked for");
    open_card(cx, &opened, manager);
    assert_eq!(pane_hud_popover().map(|card| matches!(card, PaneHudPopover::Roster(_))), Some(true), "it is the card of the roster");
    let order = rows_from_the_top(cx, &opened);
    let roster: Vec<PaneId> = cx.update(|cx| opened.2.read(cx).chat_family(manager, cx).kids.iter().map(|kin| kin.pane).collect());
    assert_eq!(order, roster, "the rows stand as the Thread's roster has them");
    assert_eq!((order[0], order[3]), (manager + 3, manager + 1), "what asks stands first and what carries on last");
    // A second press on the chip puts the list away.
    click(cx, opened.1, "pane-roster-", &format!("pane-roster-{manager}"));
    settle(cx, opened.1);
    assert!(!card_is_up(cx, &opened, manager), "the second press put it away");
    assert_eq!(pane_hud_popover(), None);
}

#[gpui_kit::test]
fn escape_puts_the_list_away_and_a_list_with_no_helper_left_goes_by_itself(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 61210;
    let opened = window_with(cx, manager, &[Waiting], PaneHeadShows::Always, false);
    open_card(cx, &opened, manager);
    cx.update_window(opened.1, |_, window, cx| opened.2.update(cx, |ws, cx| ws.escape_card(window, cx))).expect("the window is open");
    settle(cx, opened.1);
    assert!(!card_is_up(cx, &opened, manager), "Escape put it away");
    // The only helper goes while the list is up: there is nothing to list, and the card goes with it.
    open_card(cx, &opened, manager);
    cx.update_window(opened.1, |_, window, cx| opened.2.update(cx, |ws, cx| ws.close_pane_by_id(manager + 1, window, cx))).expect("the window is open");
    settle(cx, opened.1);
    assert!(!card_is_up(cx, &opened, manager), "no helper is left: no list");
    assert_eq!(pane_hud_popover(), None, "and nothing waits to open again");
}

#[gpui_kit::test]
fn the_card_has_beside_for_a_helper_in_a_tab_of_its_own_and_to_tab_for_one_that_stands_beside_its_manager_and_each_moves_the_pane(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 61300;
    let helper = manager + 1;
    let opened = window_with(cx, manager, &[Working], PaneHeadShows::Always, false);
    open_card(cx, &opened, manager);
    let doors = spots(cx, opened.1, "pane-roster-");
    assert!(doors.contains_key(&format!("pane-roster-beside-{manager}-{helper}")), "a helper with a tab of its own can be brought beside: {:?}", doors.keys().collect::<Vec<_>>());
    assert!(!doors.contains_key(&format!("pane-roster-to-tab-{manager}-{helper}")), "and has no way back to a tab: it is in one");
    click(cx, opened.1, "pane-roster-", &format!("pane-roster-beside-{manager}-{helper}"));
    settle(cx, opened.1);
    let (tabs, together) = cx.update(|cx| {
        let ws = opened.2.read(cx);
        (ws.tabs.len(), ws.tab_of_pane(helper).is_some() && ws.tab_of_pane(helper) == ws.tab_of_pane(manager))
    });
    assert_eq!((tabs, together), (1, true), "the helper stands beside its Manager and the tab it had ended");
    // The list offers the way back now, and no longer the way in.
    open_card(cx, &opened, manager);
    let doors = spots(cx, opened.1, "pane-roster-");
    assert!(doors.contains_key(&format!("pane-roster-to-tab-{manager}-{helper}")), "beside its Manager the helper has the way to a tab of its own: {:?}", doors.keys().collect::<Vec<_>>());
    assert!(!doors.contains_key(&format!("pane-roster-beside-{manager}-{helper}")), "and not the way in");
    click(cx, opened.1, "pane-roster-", &format!("pane-roster-to-tab-{manager}-{helper}"));
    settle(cx, opened.1);
    let (tabs, apart) = cx.update(|cx| {
        let ws = opened.2.read(cx);
        (ws.tabs.len(), ws.tab_of_pane(helper) != ws.tab_of_pane(manager))
    });
    assert_eq!((tabs, apart), (2, true), "the helper has a tab of its own again");
}

#[gpui_kit::test]
fn close_done_in_the_list_closes_the_tabs_of_the_helpers_that_are_done_and_leaves_what_asks_or_works(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 61400;
    let opened = window_with(cx, manager, &[Done, Waiting, Done, Working], PaneHeadShows::Always, false);
    open_card(cx, &opened, manager);
    let head = spots(cx, opened.1, "pane-roster-close-done-");
    assert!(head.contains_key(&format!("pane-roster-close-done-{manager}")), "two are done: the list has the button");
    click(cx, opened.1, "pane-roster-close-done-", &format!("pane-roster-close-done-{manager}"));
    settle(cx, opened.1);
    assert_eq!(panes_of(cx, &opened), [manager, manager + 2, manager + 4], "the two that are done are closed; the one that asks, the one at work and the Manager stay");
    let (tabs, note) = cx.update(|cx| {
        let ws = opened.2.read(cx);
        (ws.tabs.len(), ws.panes[&manager].note.as_ref().map(|note| note.text.clone()))
    });
    assert_eq!(tabs, 3, "a helper in a tab of its own closes the tab, as its x does");
    assert_eq!(note.as_deref(), Some("Closed 2 workers. Bring them back on the Board."), "and the window says where to find them");
}

#[gpui_kit::test]
fn the_list_has_no_close_done_for_one_helper_that_is_done(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 61410;
    let opened = window_with(cx, manager, &[Done, Waiting], PaneHeadShows::Always, false);
    open_card(cx, &opened, manager);
    assert!(spots(cx, opened.1, "pane-roster-close-done-").is_empty(), "one done is closed with its own x: no button for it");
}

#[gpui_kit::test]
fn the_menu_of_a_managers_tab_closes_the_helpers_that_are_done_and_only_while_one_is(cx: &mut TestAppContext) {
    use AgentState::*;
    let menu_of = |cx: &mut TestAppContext, opened: &Opened, ix: usize| {
        cx.update_window(opened.1, |_, window, cx| {
            opened.2.update(cx, |ws, cx| {
                let tab = ws.tabs[ix].id;
                ws.open_tab_menu(tab, gpui_kit::point(gpui_kit::px(200.0), gpui_kit::px(120.0)), window, cx);
            });
            window.render_frame(cx);
        })
        .expect("the window is open");
        cx.run_until_parked();
        spots(cx, opened.1, "tab-menu-")
    };
    let manager = 61420;
    let opened = window_with(cx, manager, &[Done, Waiting, Done], PaneHeadShows::Always, false);
    assert!(menu_of(cx, &opened, 0).contains_key("tab-menu-close-done"), "two helpers are done: the Manager's tab has the line");
    assert!(!menu_of(cx, &opened, 1).contains_key("tab-menu-close-done"), "the tab of a worker is not a Manager's");
    assert!(!menu_of(cx, &opened, 2).contains_key("tab-menu-close-done"), "a helper that is done is not a Manager either");
    assert!(menu_of(cx, &opened, 0).contains_key("tab-menu-close-done"));
    click(cx, opened.1, "tab-menu-", "tab-menu-close-done");
    settle(cx, opened.1);
    assert_eq!(panes_of(cx, &opened), [manager, manager + 2], "the helpers that are done are closed; the one that asks stays");
    assert!(!menu_of(cx, &opened, 0).contains_key("tab-menu-close-done"), "none is done now: no line");
}

#[gpui_kit::test]
fn a_head_with_no_room_for_the_chip_has_a_line_in_the_menu_of_the_pane_that_opens_the_list(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 61500;
    let opened = window_with(cx, manager, &[Working, Waiting, Done], PaneHeadShows::Always, false);
    let lines = |cx: &mut TestAppContext| cx.update(|cx| opened.2.read(cx).header_menu_rows(manager, cx).into_iter().filter(|row| row.2 == HeaderMenuDo::Roster).map(|row| row.0).collect::<Vec<_>>());
    // Wherever the head draws the chip its menu has no second line for it; wherever it does not, the menu has one that says the same words.
    let mut seen = (false, false);
    for width in [1500.0_f32, 900.0, 640.0, 520.0, 440.0, 380.0, 320.0, 260.0, 220.0] {
        cx.update_window(opened.1, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        settle(cx, opened.1);
        let drawn = spots(cx, opened.1, "pane-roster-").contains_key(&format!("pane-roster-{manager}"));
        let rows = lines(cx);
        assert_ne!(drawn, !rows.is_empty(), "width {width}: the chip is in the head or its list is a line of the menu, never both and never neither");
        if let Some(words) = rows.first() {
            assert!(words.starts_with("3 workers"), "the line says how many: {words:?}");
        }
        seen = (seen.0 || drawn, seen.1 || !rows.is_empty());
    }
    assert_eq!(seen, (true, true), "the widths of this test have a head that has the chip and one that has not");
    // The line opens the list.
    cx.update_window(opened.1, |_, window, cx| {
        opened.2.update(cx, |ws, cx| ws.header_menu_do(HeaderMenuDo::Roster, manager, window, cx));
    })
    .expect("the window is open");
    settle(cx, opened.1);
    assert!(card_is_up(cx, &opened, manager), "the line of the menu opens the list");
}

#[gpui_kit::test]
fn the_threads_roster_has_the_same_doors_beside_its_open_and_a_press_brings_the_helper_in(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 61600;
    let helper = manager + 1;
    let opened = window_with(cx, manager, &[Working], PaneHeadShows::Always, true);
    popover_kit::open_chip(cx, opened.1, "chat-foot-chip-agents", "chat-family-card");
    let rows = spots(cx, opened.1, "chat-family-");
    assert!(rows.contains_key(&format!("chat-family-beside-{helper}")), "a helper with a tab of its own has `Beside` in the Thread's roster: {:?}", rows.keys().collect::<Vec<_>>());
    assert!(!rows.contains_key(&format!("chat-family-to-tab-{helper}")));
    click(cx, opened.1, "chat-family-", &format!("chat-family-beside-{helper}"));
    settle(cx, opened.1);
    let together = cx.update(|cx| {
        let ws = opened.2.read(cx);
        ws.tab_of_pane(helper).is_some() && ws.tab_of_pane(helper) == ws.tab_of_pane(manager)
    });
    assert!(together, "the helper stands in the Thread's tab");
    popover_kit::open_chip(cx, opened.1, "chat-foot-chip-agents", "chat-family-card");
    let rows = spots(cx, opened.1, "chat-family-");
    assert!(rows.contains_key(&format!("chat-family-to-tab-{helper}")), "and the roster offers the way back: {:?}", rows.keys().collect::<Vec<_>>());
    click(cx, opened.1, "chat-family-", &format!("chat-family-to-tab-{helper}"));
    settle(cx, opened.1);
    let apart = cx.update(|cx| {
        let ws = opened.2.read(cx);
        ws.tab_of_pane(helper) != ws.tab_of_pane(manager)
    });
    assert!(apart, "the helper has a tab of its own again");
}
