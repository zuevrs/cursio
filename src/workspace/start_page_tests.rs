//! The new tab's page (`chat_ui::start_page`, `design32_new_tab_start_page`) as the window gives it and acts on it: a new tab is a page of tiles, not a Thread with tiles
//! drawn in it; the plus, the key, the first tab of a window and the tab that is put back open it; a tile, Return on the one that has the ring, a digit, or a first letter
//! with its words makes the tab that agent's EMPTY Thread in the same pane (or a Terminal in it) and the window remembers the agent; ⌥ opens the choice in a new tab and
//! leaves the page; the window with no tab shows the same page. No agent runs: the panes are stand-ins whose session is closed, and the catalogue is the config's own
//! (`own_catalogue`: Alpha and Beta, whose program is `sh`, and Delta, whose program is nowhere).

use super::agent_door_tests::{begins_a_thread, window_of};
use super::agent_switch_tests::own_catalogue;
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, spots, window};
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::palette::{Choice, Command};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};
use std::time::Duration;

const BASE: PaneId = 74;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with one Thread of the agent `Alpha` that has said nothing (the tab that is open already), the catalogue of `own_catalogue` and no memory of an agent used.
fn opened(cx: &mut TestAppContext, home: &TestHome) -> Scene {
    let (guard, handle, ws) = window_of(cx, home, &[(BASE, "claude")], false);
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            own_catalogue(ws);
            // A new tab of a unit test is a Terminal unless the file says Thread (`Config::new_tab`); these tests are about the page that a Thread's new tab is.
            ws.config.new_tab = Some(crate::config::NewTabOpens::Thread);
            ws.projects.agents = Default::default();
        })
    });
    begins_a_thread(&ws, BASE, "Alpha", home, cx);
    (guard, handle, ws)
}

/// What the plus and the New Tab key do, by the command: and the pane that has the keyboard after it.
fn new_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> PaneId {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::NewTab, window, cx))).expect("the window is open");
    cx.run_until_parked();
    front(cx, ws)
}

/// The pane that has the keyboard in the tab in front.
fn front(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| ws.read(cx).front_pane_for_test().expect("a pane in front"))
}

fn tabs(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    cx.update(|cx| ws.read(cx).tabs.len())
}

fn panes(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    cx.update(|cx| ws.read(cx).panes.len())
}

/// What the page of the Thread in `pane` says of itself (`chips 3 hint | alpha lit ring | beta | browser | terminal | assistant`), as a script reads it; none where the pane is no page.
fn page_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| ws.read(cx).panes.get(&pane)?.chat.as_ref().and_then(|chat| chat.read(cx).page_describe(cx)))
}

/// Whether the window counts the pane as the new tab's page (what names its tab, its mark and its head).
fn is_page(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| ws.read(cx).panes.get(&pane).is_some_and(|held| held.page))
}

/// What is in the field of the Thread in `pane`.
fn field_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| ws.read(cx).panes[&pane].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default())
}

/// The line that starts the pane's program.
fn line_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| ws.read(cx).panes[&pane].terminal.read(cx).initial_command().map(str::to_string).unwrap_or_default())
}

/// Whether the keyboard is in the field of the Thread in `pane`.
fn keyboard_in_field(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update_window(handle, |_, window, cx| ws.read(cx).panes[&pane].chat.as_ref().is_some_and(|chat| chat.read(cx).focus.is_focused(window))).unwrap()
}

/// What the tab in `ix` says of itself.
fn label_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, ix: usize) -> String {
    cx.update(|cx| ws.read(cx).tab_label(ix, cx).0)
}

fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// A click with the Option key held, on the middle of the control of this name.
fn click_with_alt(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) {
    spots(cx, handle, prefix);
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    let modifiers = gpui_kit::Modifiers { alt: true, ..Default::default() };
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers, click_count: 1, first_mouse: false }.to_platform_input(), cx);
        window.dispatch_event(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers, click_count: 1 }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The Thread said something and is at rest: a message of the person's, the agent's answer, and the end of the turn. A conversation tells who it is with first (a stream that
/// has not is let go of, as a window that was not there at its start would).
fn says_something(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId, home: &TestHome) {
    use crate::chat::{Event as Said, How};
    begins_a_thread(ws, pane, "Alpha", home, cx);
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&pane].terminal.clone();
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

// ---- what a new tab is ------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_new_tab_is_a_page_of_tiles_and_not_a_thread_with_tiles_drawn_in_it(cx: &mut TestAppContext) {
    let home = TestHome::new("page-new-tab");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = new_tab(cx, handle, &ws);
    assert_eq!((tabs(cx, &ws), is_page(cx, &ws, page)), (2, true), "the plus makes a tab, and the tab is the page");
    // MENDED TO THE NEW FACT: the page has a fifth tile after the Terminal's, `New assistant…`, which makes an assistant. Five tiles stand in two rows (three, then two), as even as they can be
    // (`even_rows`), where the four of the Browser's tile (build294, his A856 `the browser as a tab like the terminal`) stood in one: the page says `chips 3` and ends with `assistant`.
    assert_eq!(
        page_of(cx, &ws, page).as_deref(),
        Some("chips 3 hint | alpha lit ring | beta | browser | terminal | assistant"),
        "the agents that are here in the order of the list, the one a new tab takes lit and ringed, the Browser, the Terminal and the tile that makes an assistant last"
    );
    let drawn = spots(cx, handle, "chat-start-");
    let at = |name: &str| drawn.get(name).copied().unwrap_or_else(|| panic!("{name} is drawn: {:?}", drawn.keys().collect::<Vec<_>>()));
    let (title, hint) = (at("chat-start-title"), at("chat-start-hint"));
    let (alpha, beta, web, shell) = (at("chat-start-tile-alpha"), at("chat-start-tile-beta"), at("chat-start-tile-browser"), at("chat-start-tile-terminal"));
    assert!(drawn.contains_key("chat-start-tile-assistant"), "the tile that makes an assistant is drawn: {:?}", drawn.keys().collect::<Vec<_>>());
    // DELETED with this change, three pins of the look that it breaks: that the Terminal's tile stands in the one line of the others and 12 points from the Browser's, and that the row of the four
    // is centred on the page. Five tiles stand in two rows, and what the Terminal stands beside is what the count makes of it. What still holds of them is kept below.
    assert!(alpha[0] + alpha[2] <= beta[0] + 0.5 && beta[0] + beta[2] <= web[0] + 0.5, "Alpha, Beta, Browser, in order in a line: {alpha:?} {beta:?} {web:?}");
    assert!(alpha[1] == beta[1] && beta[1] == web[1], "{alpha:?} {beta:?} {web:?}");
    // Every cell is 136 by 72 with 12 points between them (`design56_new_tab_modern`): the Terminal's as the others', its key standing at its top right on the line of its mark.
    assert!(
        [alpha, beta, web, shell].iter().all(|tile| (tile[2] - 136.0).abs() <= 0.5 && (tile[3] - 72.0).abs() <= 0.5),
        "cells of 136 by 72, the Terminal's too: {alpha:?} {beta:?} {web:?} {shell:?}"
    );
    assert!(
        (beta[0] - (alpha[0] + alpha[2]) - 12.0).abs() <= 0.5 && (web[0] - (beta[0] + beta[2]) - 12.0).abs() <= 0.5,
        "12 points between the cells: {alpha:?} {beta:?} {web:?}"
    );
    let key = at("chat-start-key");
    assert!(
        key[3] <= 14.5 && (key[0] + key[2] - (shell[0] + shell[2] - 12.0)).abs() <= 0.5 && (key[1] + key[3] / 2.0 - (shell[1] + 12.0 + 14.0)).abs() <= 1.5,
        "the key is one line at the top right of the Terminal's cell, on the line of its mark: {key:?} {shell:?}"
    );
    assert!(title[1] < alpha[1] && alpha[1] + alpha[3] < hint[1], "the title, the tiles, the hint: {title:?} {alpha:?} {hint:?}");
    assert!(!drawn.contains_key("chat-start-tile-delta"), "an agent that is not here has no tile");
    // The one chip that says where it will run, with the name of the row over the field of an empty Thread. A Computer is a place that a person goes to (`New tab on <Computer>`), so
    // the page asks nothing about it and has no chip for it.
    let chips = spots(cx, handle, "chat-new-");
    assert!(chips.contains_key("chat-new-folder") && !chips.contains_key("chat-new-where"), "the folder, and no Computer: {:?}", chips.keys().collect::<Vec<_>>());
    assert!(chips["chat-new-folder"][1] < alpha[1], "the chips stand over the tiles");
    assert!((chips["chat-new-folder"][0] - alpha[0]).abs() <= 0.5, "and at the left edge of the grid, the first column of cells");
    // Nothing of a Thread: no field, no starters, no creature, no keys of a conversation.
    for prefix in ["chat-field", "chat-input", "chat-send", "chat-mascot", "chat-state-", "chat-new-agent"] {
        assert!(spots(cx, handle, prefix).is_empty(), "{prefix}: a page has none of it");
    }
}

#[gpui_kit::test]
fn the_tab_of_a_page_is_called_new_tab_with_no_agents_name_until_a_tile_is_chosen(cx: &mut TestAppContext) {
    let home = TestHome::new("page-name");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = new_tab(cx, handle, &ws);
    assert_eq!(label_of(cx, &ws, 1), "New tab", "the tab says what it is, not the agent that is warm under it");
    assert_ne!(label_of(cx, &ws, 0), "New tab", "a tab that is no page is called as it always was");
    let heading = cx.update(|cx| ws.read(cx).head_name(page, cx));
    assert_eq!(heading, "New tab", "and so does the head of the pane");
    let badge = cx.update(|cx| ws.read(cx).badges(&[page], &[]).into_iter().next().map(|badge| badge.said));
    assert_eq!(badge.as_deref(), Some("New tab"), "the mark is neutral: no agent's look");
    click(cx, handle, "chat-start-", "chat-start-tile-beta");
    cx.run_until_parked();
    assert!(label_of(cx, &ws, 1).contains("Beta"), "once a tile is chosen the tab is the agent's: {}", label_of(cx, &ws, 1));
}

/// What the three places that name a tab call the tab in `ix`: its label (the strip, the title of the window), its row of the Go-to list and its row of the vertical list.
fn called(cx: &mut TestAppContext, ws: &Entity<Workspace>, ix: usize) -> [String; 3] {
    cx.update(|cx| {
        let ws = ws.read(cx);
        let listed = ws.tab_entries(cx).into_iter().find(|entry| matches!(entry.choice, Choice::Tab(at) if at == ix)).expect("the tab is in the Go-to list");
        [ws.tab_label(ix, cx).0, listed.title, ws.sidebar_rows(cx)[ix].title.clone()]
    })
}

/// The page in `pane` is told that tile `tile` was pressed on it, as a press tells the window.
fn picks(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId, tile: &str) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.page_pick(pane, tile, false, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_tab_is_new_tab_while_every_pane_of_it_is_a_page_and_else_the_first_pane_that_is_none_names_it(cx: &mut TestAppContext) {
    let home = TestHome::new("page-names-tab");
    let (_guard, handle, ws) = opened(cx, &home);
    let focus = |cx: &mut TestAppContext, pane: PaneId| cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.focus_pane(pane, window, cx))).unwrap();
    // The first tab of these windows is given a name (`tab_of`), and a name that a person gave is what a tab says: it has none here, as a tab of its own has.
    cx.update(|cx| ws.update(cx, |ws, _| ws.tabs[0].name = None));
    // A page beside a Thread, the keyboard in the page, and a warm agent under the page that says another name: the Thread names the tab, a page names nothing.
    let beside = split(cx, handle, &ws, Command::SplitRight);
    begins_a_thread(&ws, beside, "Beta", &home, cx);
    assert_eq!(called(cx, &ws, 0), ["Alpha", "Alpha", "Alpha"], "named by the Thread, never by the agent that is warm under its page");
    // Three pages in a tab (a split of a page is a page): nothing is chosen in it, so it is a new tab to the label, the list and the row, whichever page has the keyboard,
    // and the row's mark is the page's neutral plus, as it is for one page.
    let first = new_tab(cx, handle, &ws);
    begins_a_thread(&ws, first, "Alpha", &home, cx);
    let second = split(cx, handle, &ws, Command::SplitRight);
    let third = split(cx, handle, &ws, Command::SplitDown);
    assert!([first, second, third].iter().all(|pane| is_page(cx, &ws, *pane)), "the tab has three pages");
    for kept in [third, first] {
        focus(cx, kept);
        assert_eq!(called(cx, &ws, 1), ["New tab", "New tab", "New tab"], "three pages and no tile chosen: a new tab, with pane {kept} in front");
        cx.update(|cx| assert_eq!(ws.read(cx).sidebar_rows(cx)[1].face, widgets::Face::Glyph(assets::PLUS), "the mark of the row is neutral, no agent's"));
    }
    // A Terminal chosen on the third page (the keyboard is in it, so it is in the shell that takes its place): the tab is the Terminal's by name, with a page in front too.
    focus(cx, third);
    picks(cx, handle, &ws, third, crate::chat_ui::agent_list::TERMINAL);
    let shell = front(cx, &ws);
    assert!(![first, second, third].contains(&shell) && !is_page(cx, &ws, shell), "a shell stands where the third page was");
    cx.update(|cx| ws.read(cx).panes[&shell].terminal.clone().update(cx, |terminal, _| terminal.process = Some("htop".to_string())));
    focus(cx, first);
    assert_eq!(called(cx, &ws, 1), ["htop", "htop", "htop"], "a page and a Terminal: named by the Terminal");
    // Another page answered with an agent's tile: the first pane of the layout that is no page, which is that agent's Thread now, names the tab.
    picks(cx, handle, &ws, second, "beta");
    focus(cx, first);
    let named = called(cx, &ws, 1);
    assert!(named.iter().all(|name| name.contains("Beta")), "a tile chosen on one of the pages makes the tab that agent's: {named:?}");
}

// b1373: the title and the folder of a row of the vertical list were the Thread's (`naming_pane`), but its mark was that of the pane that has the keyboard (`float::lead`): the
// page that a split of a Thread makes is in front, so the row said `Alpha` over the neutral plus of a page, which names nothing.
#[gpui_kit::test]
fn the_vertical_row_of_a_thread_and_a_page_wears_the_mark_of_the_thread_with_the_page_in_front(cx: &mut TestAppContext) {
    let home = TestHome::new("page-row-mark");
    let (_guard, handle, ws) = opened(cx, &home);
    cx.update(|cx| ws.update(cx, |ws, _| ws.tabs[0].name = None));
    let page = split(cx, handle, &ws, Command::SplitRight);
    assert!(is_page(cx, &ws, page) && front(cx, &ws) == page, "the page is in front");
    cx.update(|cx| {
        let ws = ws.read(cx);
        let faces = ws.badges_told_by_program(&ws.float.panes(&ws.tabs[0]), &ws.agents(cx), cx);
        let face_of = |pane: PaneId| faces.iter().find(|badge| badge.pane == pane).map(|badge| badge.face.clone()).expect("the pane has a mark");
        assert_ne!(face_of(BASE), face_of(page), "the Thread's mark is not the page's, or this test sees nothing");
        let row = &ws.sidebar_rows(cx)[0];
        assert_eq!(row.title, "Alpha", "the row is named by the Thread");
        assert_eq!(row.face, face_of(BASE), "and wears its mark, not the neutral plus of the page that has the keyboard");
    });
    // The colour that the tab's menu picks goes to the pane whose mark the row wears: the Thread's, or the row would show nothing of the choice.
    let tab = cx.update(|cx| ws.read(cx).tabs[0].id);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.set_tab_color(tab, Some(2), window, cx))).expect("the window is open");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.panes[&BASE].mark.tint, Some(2), "the Thread, which names the tab, is marked");
        assert_eq!(ws.panes[&page].mark.tint, None, "and the page is not");
    });
}

// b1373: the Go-to list's row of a Thread's tab wears its agent's mark (b720); the row of a tab of pages only wore the mark of the agent that is warm under its page, which nobody chose.
#[gpui_kit::test]
fn the_go_to_row_of_a_tab_of_pages_wears_no_agents_mark_and_the_row_of_a_thread_does(cx: &mut TestAppContext) {
    let home = TestHome::new("page-row-logo");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = new_tab(cx, handle, &ws);
    assert!(is_page(cx, &ws, page), "the new tab is a page");
    let logo_of = |cx: &mut TestAppContext, ix: usize| {
        cx.update(|cx| ws.read(cx).tab_entries(cx).into_iter().find(|entry| matches!(entry.choice, Choice::Tab(at) if at == ix)).expect("the tab is in the Go-to list").logo)
    };
    assert!(logo_of(cx, 0).is_some(), "the row of a Thread wears its agent's mark");
    assert_eq!(logo_of(cx, 1), None, "the row of a tab of pages wears none: no agent is chosen in it");
}

/// The panes that the rail lists an agent for, in the order it lists them.
fn rail_panes(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| ws.read(cx).agents(cx).into_iter().map(|agent| agent.key.1).collect())
}

// A787: the rail said `Claude Code is idle` beside a window that had nothing open but the new tab's page, because the agent that the page keeps warm under it is a pane that
// runs one; only the strip knew that a page is nobody's.
#[gpui_kit::test]
fn the_rail_lists_no_agent_for_a_page_nobody_has_answered_and_lists_it_once_a_tile_is_chosen(cx: &mut TestAppContext) {
    let home = TestHome::new("page-rail");
    let (_guard, handle, ws) = opened(cx, &home);
    assert_eq!(rail_panes(cx, &ws), vec![BASE], "the Thread that is open is listed");
    let page = new_tab(cx, handle, &ws);
    assert!(line_of(cx, &ws, page).contains("--name \"Alpha\""), "an agent is warm under the page");
    assert_eq!(rail_panes(cx, &ws), vec![BASE], "the page is nobody's: no second row for the agent under it");
    // The window the person saw: the page, and nothing else open.
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.close_tab_at(0, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!((tabs(cx, &ws), is_page(cx, &ws, page)), (1, true), "one tab, and it is the page");
    assert!(rail_panes(cx, &ws).is_empty(), "a window with one page has no agent to list");
    // The lit tile is chosen: the agent that was warm is the person's now, and the rail says how it is.
    click(cx, handle, "chat-start-", "chat-start-tile-alpha");
    cx.run_until_parked();
    assert!(!is_page(cx, &ws, page), "the page is answered");
    assert_eq!(rail_panes(cx, &ws), vec![page], "and its agent is listed");
}

#[gpui_kit::test]
fn the_page_is_the_tab_of_the_first_window_and_the_tab_that_a_window_puts_back(cx: &mut TestAppContext) {
    let home = TestHome::new("page-first");
    let (_guard, handle, ws) = opened(cx, &home);
    // The first tab of a window with nothing to restore, and the tab that a window puts back when its last tab is closed, are the same door.
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.open_first_tab(None, window, cx))).unwrap();
    cx.run_until_parked();
    let first = front(cx, &ws);
    assert!(is_page(cx, &ws, first) && page_of(cx, &ws, first).is_some(), "open_first_tab: the page");
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.open_fresh_tab(window, cx))).unwrap();
    cx.run_until_parked();
    let back = front(cx, &ws);
    assert!(back != first && is_page(cx, &ws, back), "open_fresh_tab: the page");
    // The menu bar's New Tab, with the window brought forward.
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.open_new_tab_at_start(window, cx))).unwrap();
    cx.run_until_parked();
    let shown = front(cx, &ws);
    assert!(is_page(cx, &ws, shown), "New Tab of the menu bar: the page");
}

// A789a: the agent whose Thread asked to sign in was taken again by the next new tab, and the card with it. The window learns of it from the Thread's own card.
// MENDED to a new fact (his A1273, 2026-12-06): a way chosen on the card is no proof of a sign-in (Gemini's own screen can say that Google refuses the account after the browser said
// it succeeded), so the agent stays aside after a way was chosen and comes back only when it has said something in a Thread; before, the answered card gave it back.
#[gpui_kit::test]
fn a_new_tab_passes_over_the_agent_whose_thread_is_at_the_sign_in_card_and_takes_it_again_once_it_has_said_something(cx: &mut TestAppContext) {
    use crate::chat::{AskKind, Event as Said, Shape};
    let home = TestHome::new("page-signed-out");
    let (_guard, handle, ws) = opened(cx, &home);
    // No agent is named in the settings: a new tab takes the one used last in the folder.
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.default_chat_agent = None));
    let warm = |cx: &mut TestAppContext| {
        let page = new_tab(cx, handle, &ws);
        (page, line_of(cx, &ws, page))
    };
    let hears = |cx: &mut TestAppContext, event: Said| {
        cx.update(|cx| ws.read(cx).panes[&BASE].terminal.clone().update(cx, |terminal, cx| terminal.hears(&[event], cx)));
        cx.run_until_parked();
    };
    // The tab that a new tab opens is noted as the agent used last in the folder: the person's memory is put back on Alpha before each new tab, so that it is the card that decides.
    let alpha_was_last = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            ws.update(cx, |ws, cx| {
                let root = ws.memory_key_of(ws.current_directory(cx).as_deref()).expect("the folder of a project");
                ws.projects.agents.note(&root, "alpha");
            })
        })
    };
    assert!(warm(cx).1.contains("--name \"Alpha\""), "nothing is wrong: the agent that was used last is the one");
    let card = Said::Ask {
        id: 7,
        what: AskKind::Question,
        title: "Alpha is not signed in".into(),
        details: Vec::new(),
        offers: vec!["Sign in in a terminal".into()],
        shape: Shape { sign_in: true, ..Shape::default() },
    };
    hears(cx, card);
    alpha_was_last(cx);
    let (page, line) = warm(cx);
    assert!(line.contains("--name \"Beta\""), "the card stands in Alpha's Thread: a new tab does not meet it again ({line})");
    assert!(page_of(cx, &ws, page).is_some_and(|words| words.contains("beta lit")), "and Beta's tile is the lit one: {:?}", page_of(cx, &ws, page));
    // The card was given up with Escape: no way was chosen, and the next tab still passes it over.
    hears(cx, Said::Answered { id: 7, label: None, ok: false });
    alpha_was_last(cx);
    assert!(warm(cx).1.contains("--name \"Beta\""), "a card that was left is the same card");
    // The card is answered with a way: that is no proof of a sign-in, and the next tab still passes the agent over.
    hears(cx, Said::Answered { id: 7, label: Some("Sign in in a terminal".into()), ok: true });
    alpha_was_last(cx);
    assert!(warm(cx).1.contains("--name \"Beta\""), "a way was chosen: no proof of a sign-in, Alpha still stands aside");
    // The agent says something in its Thread: it is signed in, and Alpha is taken again.
    hears(cx, Said::Said { text: "Hello".into(), fresh: true });
    alpha_was_last(cx);
    assert!(warm(cx).1.contains("--name \"Alpha\""), "signed in: Alpha is taken again");
}

/// The Thread under the page of `pane` meets the card that asks to sign in: the agent's start brought it, and nobody said anything.
fn meets_the_sign_in_card(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId, home: &TestHome) {
    use crate::chat::{AskKind, Event as Said, Shape};
    begins_a_thread(ws, pane, "Alpha", home, cx);
    let card = Said::Ask {
        id: 7,
        what: AskKind::Question,
        title: "Alpha is not signed in".into(),
        details: Vec::new(),
        offers: vec!["Sign in in a terminal".into()],
        shape: Shape { sign_in: true, ..Shape::default() },
    };
    cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone().update(cx, |terminal, cx| terminal.hears(&[card], cx)));
    cx.run_until_parked();
    frames(cx, handle);
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&pane].terminal.read(cx);
        assert!(terminal.chat().is_some_and(|log| log.asked().is_some_and(|ask| ask.shape.sign_in)), "the card is in the Thread");
    });
}

// The page of a new tab is the tab's first screen and stays until a tile is chosen: a sign-in card that the Thread under it meets waits under the page. Something said (a message, an
// answer, a call) is another matter and ends the page, as `a_thread_that_has_said_something_is_no_page_and_nothing_of_it_is_drawn` has it.
#[gpui_kit::test]
fn the_page_of_a_new_tab_stays_over_a_sign_in_card_that_the_thread_under_it_meets_until_something_is_said(cx: &mut TestAppContext) {
    let home = TestHome::new("page-over-sign-in");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = new_tab(cx, handle, &ws);
    meets_the_sign_in_card(cx, handle, &ws, page, &home);
    assert!(is_page(cx, &ws, page) && page_of(cx, &ws, page).is_some(), "the tab is still the page: a card that the start brought is nothing that was said");
    assert!(!spots(cx, handle, "chat-start-").is_empty(), "and the page is drawn over the card");
    cx.update(|cx| ws.read(cx).panes[&page].terminal.clone().update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Said { text: "Hello".into(), fresh: true }], cx)));
    cx.run_until_parked();
    frames(cx, handle);
    assert!(!is_page(cx, &ws, page) && page_of(cx, &ws, page).is_none(), "an answer is something said: the Thread is a Thread again");
}

#[gpui_kit::test]
fn the_tile_of_the_agent_at_a_sign_in_card_under_the_page_ends_the_page_and_leaves_the_card_to_be_answered(cx: &mut TestAppContext) {
    let home = TestHome::new("page-tile-sign-in");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = new_tab(cx, handle, &ws);
    meets_the_sign_in_card(cx, handle, &ws, page, &home);
    click(cx, handle, "chat-start-", "chat-start-tile-alpha");
    cx.run_until_parked();
    frames(cx, handle);
    assert_eq!(front(cx, &ws), page, "the Thread under the page is the one that stays");
    assert!(!is_page(cx, &ws, page) && page_of(cx, &ws, page).is_none(), "the page is answered");
    assert!(spots(cx, handle, "chat-start-").is_empty(), "and nothing of it is drawn");
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&page].terminal.read(cx);
        assert!(terminal.chat().is_some_and(|log| log.asked().is_some_and(|ask| ask.shape.sign_in && ask.answer.is_none())), "the card waits to be answered");
    });
}

#[gpui_kit::test]
fn a_new_tab_where_the_setting_says_terminal_is_a_shell_and_has_no_page(cx: &mut TestAppContext) {
    let home = TestHome::new("page-terminal-setting");
    let (_guard, handle, ws) = opened(cx, &home);
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.new_tab = Some(crate::config::NewTabOpens::Terminal)));
    let shell = new_tab(cx, handle, &ws);
    assert!(!is_page(cx, &ws, shell) && page_of(cx, &ws, shell).is_none(), "no page where `new_tab` says terminal");
    cx.update(|cx| assert!(ws.read(cx).panes[&shell].terminal.read(cx).chat().is_none(), "the tab is a shell"));
    assert!(spots(cx, handle, "chat-start-").is_empty(), "nothing of the page is drawn");
}

#[gpui_kit::test]
fn a_window_of_another_computer_and_a_machine_with_no_agent_have_no_page_for_a_new_tab(cx: &mut TestAppContext) {
    let home = TestHome::new("page-no-agent");
    let (_guard, handle, ws) = opened(cx, &home);
    // No agent is here: the tab is the Thread that has none, which says so and has the list of agents open on the lines that install them (as it always has).
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.own_acp.iter_mut().for_each(|agent| agent.command = "no-such-agent-anywhere-1f3a".to_string())));
    cx.update(|cx| ws.update(cx, |ws, _| ws.start_kept.borrow_mut().age(Duration::from_secs(2))));
    let tab = new_tab(cx, handle, &ws);
    assert!(!is_page(cx, &ws, tab), "nothing to choose from: no page");
    assert!(spots(cx, handle, "chat-start-").is_empty());
}

#[gpui_kit::test]
fn a_new_tab_in_the_window_of_another_computer_is_the_thread_it_was_and_has_no_page(cx: &mut TestAppContext) {
    let home = TestHome::new("page-machine");
    let (_guard, handle, ws) = window_of(cx, &home, &[(BASE, "claude")], true);
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            own_catalogue(ws);
            ws.config.new_tab = Some(crate::config::NewTabOpens::Thread);
        })
    });
    begins_a_thread(&ws, BASE, "Alpha", &home, cx);
    let tab = new_tab(cx, handle, &ws);
    assert!(!is_page(cx, &ws, tab) && page_of(cx, &ws, tab).is_none(), "what a Thread there is made of is not known from here: no page");
    assert!(spots(cx, handle, "chat-start-").is_empty());
}

#[gpui_kit::test]
fn the_window_with_no_tab_keeps_its_card_where_a_new_tab_is_a_terminal(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = emptied(cx);
    assert!(!spots(cx, handle, "chat-start-").is_empty(), "with the Thread setting it is the page");
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.new_tab = Some(crate::config::NewTabOpens::Terminal)));
    assert!(spots(cx, handle, "chat-start-").is_empty(), "where `new_tab` says terminal the page is not drawn");
    assert!(!spots(cx, handle, "empty-new-tab").is_empty(), "the card and its button are what the window has");
}

// ---- what a tile does -------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_press_on_a_tile_makes_this_tab_that_agents_empty_thread_in_the_same_pane_and_the_window_remembers_it(cx: &mut TestAppContext) {
    let home = TestHome::new("page-press");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = new_tab(cx, handle, &ws);
    let before = (tabs(cx, &ws), panes(cx, &ws));
    assert!(line_of(cx, &ws, page).contains("--name \"Alpha\""), "the agent that a new tab takes is up under the page");
    click(cx, handle, "chat-start-", "chat-start-tile-beta");
    cx.run_until_parked();
    let now = front(cx, &ws);
    assert_eq!((tabs(cx, &ws), panes(cx, &ws)), before, "the same tab, and one pane in it: never a second agent for one page");
    assert_ne!(now, page, "the Thread that was warm is gone and one of Beta stands where it stood");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert!(!ws.panes.contains_key(&page), "the old pane is gone");
        assert!(!ws.panes[&now].page, "and the new one is no page");
        assert_eq!(ws.projects.agents.latest(), Some("beta"), "the agent used last anywhere is Beta now");
        assert!(ws.projects.agents.saved().iter().any(|(_, agent)| agent == "beta"), "and it is in what the state file keeps");
    });
    assert!(line_of(cx, &ws, now).contains("--name \"Beta\""), "the pane starts Beta");
    assert_eq!(page_of(cx, &ws, now), None, "the tab is an empty Thread: no page");
    assert!(keyboard_in_field(cx, handle, &ws, now), "the keyboard is in its field");
    let drawn = spots(cx, handle, "chat-field");
    assert!(drawn.contains_key("chat-field"), "an empty Thread has its field");
    assert!(spots(cx, handle, "chat-start-").is_empty(), "and none of the page");
}

#[gpui_kit::test]
fn a_press_on_the_lit_tile_only_takes_the_page_away(cx: &mut TestAppContext) {
    let home = TestHome::new("page-lit");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = new_tab(cx, handle, &ws);
    let agent = line_of(cx, &ws, page);
    click(cx, handle, "chat-start-", "chat-start-tile-alpha");
    cx.run_until_parked();
    assert_eq!(front(cx, &ws), page, "the Thread under the page is the one that stays: nothing was started again");
    assert_eq!(line_of(cx, &ws, page), agent);
    assert!(!is_page(cx, &ws, page) && page_of(cx, &ws, page).is_none(), "the page is gone");
    assert!(keyboard_in_field(cx, handle, &ws, page), "the keyboard is in the field");
    assert!(label_of(cx, &ws, 1).contains("Alpha"), "the tab is Alpha's: {}", label_of(cx, &ws, 1));
    assert_eq!(cx.update(|cx| ws.read(cx).projects.agents.latest().map(str::to_string)), Some("alpha".to_string()), "the agent of the new tab is the one noted for the folder");
}

#[gpui_kit::test]
fn the_terminal_tile_makes_this_tab_a_shell_in_the_same_pane_and_folder(cx: &mut TestAppContext) {
    let home = TestHome::new("page-shell");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = new_tab(cx, handle, &ws);
    let before = (tabs(cx, &ws), panes(cx, &ws));
    click(cx, handle, "chat-start-", "chat-start-tile-terminal");
    cx.run_until_parked();
    let now = front(cx, &ws);
    assert_eq!((tabs(cx, &ws), panes(cx, &ws)), before, "the same tab, the same one pane");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert!(!ws.panes.contains_key(&page), "the old pane is gone");
        let terminal = ws.panes[&now].terminal.read(cx);
        assert!(terminal.chat().is_none(), "a shell has no conversation");
        assert!(!ws.panes[&now].page);
        assert_eq!(terminal.cwd.as_deref(), Some(home.project().as_path()), "the same folder");
    });
}

/// A Terminal is a Terminal whatever is typed into it: the shell that the tile makes takes no part of the Thread that was in the pane, so a command of the person's
/// that ends in it (`devin`, which is not installed, says 127, the next one says 0) is not the end of that Thread and makes no card of it (`omp is not installed`).
#[gpui_kit::test]
fn a_command_that_ends_in_the_shell_of_the_terminal_tile_is_not_the_end_of_a_thread(cx: &mut TestAppContext) {
    let home = TestHome::new("page-shell-ends");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = new_tab(cx, handle, &ws);
    // A pane that the server starts for a Thread keeps the line that started it; a stand-in pane is told it.
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&page].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.started_as("\"$CURSIO_BIN\" acp --name \"Alpha\" -- /bin/sh"));
        assert!(terminal.read(cx).chat_command().is_some(), "the page's own pane holds the line of its Thread");
    });
    click(cx, handle, "chat-start-", "chat-start-tile-terminal");
    cx.run_until_parked();
    let now = front(cx, &ws);
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&now].terminal.clone();
        for exit in [127, 0] {
            terminal.update(cx, |terminal, cx| terminal.command_over(Some(exit), cx));
            let terminal = terminal.read(cx);
            assert!(terminal.chat().is_none(), "a command that ended with {exit} did not turn the shell into a Thread");
            assert!(terminal.ended().is_none(), "and no Thread is told to have ended");
        }
    });
}

#[gpui_kit::test]
fn option_opens_the_choice_in_a_new_tab_and_leaves_the_page_as_it_is(cx: &mut TestAppContext) {
    let home = TestHome::new("page-alt");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = new_tab(cx, handle, &ws);
    let before = tabs(cx, &ws);
    click_with_alt(cx, handle, "chat-start-", "chat-start-tile-beta");
    assert_eq!(tabs(cx, &ws), before + 1, "a tab was made for it");
    let made = front(cx, &ws);
    assert_ne!(made, page);
    assert!(line_of(cx, &ws, made).contains("--name \"Beta\""), "it is Beta's Thread");
    assert!(!is_page(cx, &ws, made), "and no page");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert!(ws.panes.contains_key(&page) && ws.panes[&page].page, "the page stays where it was, still a page");
        assert_eq!(ws.projects.agents.latest(), Some("beta"));
    });
    assert!(page_of(cx, &ws, page).is_some());
    // The Terminal with ⌥ is a new tab with a shell.
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.select_tab_at(before - 1, window, cx))).unwrap();
    cx.run_until_parked();
    click_with_alt(cx, handle, "chat-start-", "chat-start-tile-terminal");
    assert_eq!(tabs(cx, &ws), before + 2);
    let shell = front(cx, &ws);
    cx.update(|cx| assert!(ws.read(cx).panes[&shell].terminal.read(cx).chat().is_none(), "a shell"));
    assert!(is_page(cx, &ws, page), "and the page is still there");
}

// ---- where a tile opens its agent, a Thread or the Terminal ------------------------------------------------------------------------------

/// Alpha has a screen of its own to start (the table of the palette: its program, and the Thread's line beside it), so a tile of it has a second form to offer. The look at the agents that the
/// tiles keep for a second is made again.
fn alpha_has_a_screen(cx: &mut TestAppContext, ws: &Entity<Workspace>) {
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            let program = crate::testkit::PROGRAM_HERE;
            ws.candidates = vec![Agent { name: "Alpha".to_string(), command: program.to_string(), listed: true, twin: Some(format!("\"$CURSIO_BIN\" acp --name \"Alpha\" -- {program}")) }];
            ws.start_kept.borrow_mut().age(Duration::from_secs(2));
        })
    });
}

/// Alpha opens in its own screen by its person's choice: an agent that no card names has the older list only to say it.
fn alpha_opens_in_its_screen(cx: &mut TestAppContext, ws: &Entity<Workspace>) {
    alpha_has_a_screen(cx, ws);
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.own_screen_agents = vec!["Alpha".to_string()]));
}

/// The pane `now` is the agent's own screen: a shell that was told its program, with no Thread in it and no page.
fn is_the_screen(cx: &mut TestAppContext, ws: &Entity<Workspace>, now: PaneId) {
    cx.update(|cx| {
        let held = &ws.read(cx).panes[&now];
        assert!(held.terminal.read(cx).chat().is_none(), "the agent's own screen is no Thread");
        assert!(!held.page && !held.cold_page, "and no page");
    });
    let line = line_of(cx, ws, now);
    assert!(line.contains(crate::testkit::PROGRAM_HERE) && !line.contains("acp"), "its own program is what the shell is told: {line}");
}

#[gpui_kit::test]
fn a_new_tab_whose_agent_opens_in_its_screen_has_no_thread_under_its_page_and_the_tile_makes_the_screen(cx: &mut TestAppContext) {
    let home = TestHome::new("page-screen");
    let (_guard, handle, ws) = opened(cx, &home);
    alpha_opens_in_its_screen(cx, &ws);
    let page = new_tab(cx, handle, &ws);
    assert!(!line_of(cx, &ws, page).contains("acp"), "no Thread of Alpha was started under the page: {}", line_of(cx, &ws, page));
    assert!(is_page(cx, &ws, page) && cx.update(|cx| ws.read(cx).panes[&page].cold_page), "the page is cold");
    let said = page_of(cx, &ws, page).expect("a page");
    assert!(said.contains("alpha lit ring terminal"), "Alpha is the lit tile and opens in its screen: {said}");
    let before = (tabs(cx, &ws), panes(cx, &ws));
    click(cx, handle, "chat-start-", "chat-start-tile-alpha");
    cx.run_until_parked();
    let now = front(cx, &ws);
    assert_eq!((tabs(cx, &ws), panes(cx, &ws)), before, "the same tab and the same one pane");
    assert!(!cx.update(|cx| ws.read(cx).panes.contains_key(&page)), "the pane that held the page is gone");
    is_the_screen(cx, &ws, now);
    assert_eq!(cx.update(|cx| ws.read(cx).projects.agents.latest().map(str::to_string)), Some("alpha".to_string()), "the window remembers it as the agent used last");
}

#[gpui_kit::test]
fn the_tile_of_another_agent_on_a_cold_page_starts_that_agents_thread_in_the_same_pane(cx: &mut TestAppContext) {
    let home = TestHome::new("page-screen-other");
    let (_guard, handle, ws) = opened(cx, &home);
    alpha_opens_in_its_screen(cx, &ws);
    let page = new_tab(cx, handle, &ws);
    let before = (tabs(cx, &ws), panes(cx, &ws));
    click(cx, handle, "chat-start-", "chat-start-tile-beta");
    cx.run_until_parked();
    let now = front(cx, &ws);
    assert_eq!((tabs(cx, &ws), panes(cx, &ws)), before);
    assert_ne!(now, page);
    assert!(line_of(cx, &ws, now).contains("--name \"Beta\""), "Beta's Thread starts where the page was");
    assert!(!is_page(cx, &ws, now) && page_of(cx, &ws, now).is_none());
}

#[gpui_kit::test]
fn words_typed_on_a_page_whose_agent_opens_in_its_screen_begin_a_thread_and_are_not_lost(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("page-screen-words");
    let home = TestHome::new("page-screen-words");
    let (_guard, handle, ws) = opened(cx, &home);
    alpha_opens_in_its_screen(cx, &ws);
    let page = new_tab(cx, handle, &ws);
    frames(cx, handle);
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.type_text("fix the cache", window, cx))).unwrap();
    cx.run_until_parked();
    let now = front(cx, &ws);
    assert_ne!(now, page, "the Thread stands where the page stood");
    assert!(line_of(cx, &ws, now).contains("--name \"Alpha\""), "Alpha's Thread: the words need a Thread's field");
    assert_eq!(field_of(cx, &ws, now), "fix the cache", "and are in it");
}

#[gpui_kit::test]
fn the_second_action_of_a_tile_opens_the_other_form_this_once_and_changes_nothing_that_was_chosen(cx: &mut TestAppContext) {
    let home = TestHome::new("page-other-form");
    let (_guard, handle, ws) = opened(cx, &home);
    alpha_has_a_screen(cx, &ws);
    let page = new_tab(cx, handle, &ws);
    assert!(line_of(cx, &ws, page).contains("--name \"Alpha\""), "a Thread is what Alpha opens as, so one is up under the page");
    assert!(!page_of(cx, &ws, page).expect("a page").contains("alpha lit ring terminal"), "no tile says that it opens in a screen");
    let config = cx.update(|cx| (ws.read(cx).config.own_screen_agents.clone(), ws.read(cx).config.acp_agents.clone()));
    click(cx, handle, "chat-start-", "chat-start-other-alpha");
    cx.run_until_parked();
    let now = front(cx, &ws);
    assert_ne!(now, page, "the Thread that was warm is gone and the screen stands where it stood");
    is_the_screen(cx, &ws, now);
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!((ws.config.own_screen_agents.clone(), ws.config.acp_agents.clone()), config, "nothing was written for it");
        assert_eq!(crate::agents::opens_in(&ws.config, "Alpha"), crate::agents::Form::Chat, "Alpha still opens as a Thread");
    });
}

#[gpui_kit::test]
fn the_second_action_of_a_tile_that_opens_the_screen_is_the_thread_and_there_is_none_for_an_agent_with_one_form(cx: &mut TestAppContext) {
    let home = TestHome::new("page-other-thread");
    let (_guard, handle, ws) = opened(cx, &home);
    alpha_opens_in_its_screen(cx, &ws);
    let page = new_tab(cx, handle, &ws);
    frames(cx, handle);
    let boxes = spots(cx, handle, "chat-start-");
    assert!(boxes.contains_key("chat-start-other-alpha"), "Alpha has the other form to offer: {:?}", boxes.keys().collect::<Vec<_>>());
    assert!(!boxes.contains_key("chat-start-other-beta") && !boxes.contains_key("chat-start-other-terminal"), "Beta has no screen, and the Terminal tile no other form");
    click(cx, handle, "chat-start-", "chat-start-other-alpha");
    cx.run_until_parked();
    let now = front(cx, &ws);
    assert_ne!(now, page);
    assert!(line_of(cx, &ws, now).contains("--name \"Alpha\""), "Alpha's Thread starts in the pane that held the cold page");
    assert!(!is_page(cx, &ws, now));
}

#[gpui_kit::test]
fn option_on_a_tile_that_opens_in_its_screen_makes_a_new_tab_of_the_screen_and_leaves_the_page(cx: &mut TestAppContext) {
    let home = TestHome::new("page-screen-alt");
    let (_guard, handle, ws) = opened(cx, &home);
    alpha_opens_in_its_screen(cx, &ws);
    let page = new_tab(cx, handle, &ws);
    let before = tabs(cx, &ws);
    click_with_alt(cx, handle, "chat-start-", "chat-start-tile-alpha");
    assert_eq!(tabs(cx, &ws), before + 1, "a tab was made for it");
    let made = front(cx, &ws);
    assert_ne!(made, page);
    is_the_screen(cx, &ws, made);
    assert!(is_page(cx, &ws, page), "the page stays where it was");
}

// ---- the keys ---------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_arrows_and_return_choose_with_the_keyboard_the_moment_a_tab_opens(cx: &mut TestAppContext) {
    let home = TestHome::new("page-return");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = new_tab(cx, handle, &ws);
    frames(cx, handle);
    // MENDED TO THE NEW FACT: the page has the Browser's tile between Beta's and the Terminal's (build294) and the tile that makes an assistant after the Terminal's: five tiles, three in a row (`chips 3`).
    assert_eq!(page_of(cx, &ws, page).as_deref(), Some("chips 3 hint | alpha lit ring | beta | browser | terminal | assistant"));
    cx.simulate_keystrokes(handle, "right");
    assert_eq!(page_of(cx, &ws, page).as_deref(), Some("chips 3 hint | alpha lit | beta ring | browser | terminal | assistant"), "an arrow moves the ring");
    assert_eq!(front(cx, &ws), page, "and chooses nothing");
    cx.update(|cx| assert_eq!(ws.read(cx).projects.agents.latest(), Some("alpha"), "moving the ring starts and notes nothing: Alpha is what the tab opened with"));
    cx.simulate_keystrokes(handle, "escape");
    // Mended with it: the same page, with the tile that makes an assistant in it.
    assert_eq!(page_of(cx, &ws, page).as_deref(), Some("chips 3 hint | alpha lit | beta ring | browser | terminal | assistant"), "Escape is nobody's on the page: it stays");
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    let now = front(cx, &ws);
    assert_ne!(now, page, "Return chose the tile that had the ring");
    assert!(line_of(cx, &ws, now).contains("--name \"Beta\""));
    assert_eq!(cx.update(|cx| ws.read(cx).projects.agents.latest().map(str::to_string)), Some("beta".to_string()));
}

#[gpui_kit::test]
fn a_digit_starts_that_tile_and_a_digit_with_no_tile_starts_nothing(cx: &mut TestAppContext) {
    let home = TestHome::new("page-digit");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = new_tab(cx, handle, &ws);
    frames(cx, handle);
    cx.simulate_keystrokes(handle, "7");
    assert_eq!((front(cx, &ws), page_of(cx, &ws, page).is_some()), (page, true), "there is no seventh tile");
    cx.simulate_keystrokes(handle, "2");
    cx.run_until_parked();
    let now = front(cx, &ws);
    assert!(line_of(cx, &ws, now).contains("--name \"Beta\""), "the second tile is Beta");
    // Mended to the new fact (build294): the third tile is the Browser's now (its digit is tried in `browser_view::pane_tests`), so the Terminal, on a page of its own, is the fourth.
    let again = new_tab(cx, handle, &ws);
    frames(cx, handle);
    cx.simulate_keystrokes(handle, "4");
    cx.run_until_parked();
    let shell = front(cx, &ws);
    assert_ne!(shell, again);
    cx.update(|cx| assert!(ws.read(cx).panes[&shell].terminal.read(cx).chat().is_none() && !ws.read(cx).is_browser_pane(shell), "the fourth tile is a Terminal"));
}

#[gpui_kit::test]
fn a_letter_starts_the_thread_with_the_agent_that_has_the_ring_and_the_letters_are_in_its_field(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("page-letter");
    let home = TestHome::new("page-letter");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = new_tab(cx, handle, &ws);
    frames(cx, handle);
    cx.simulate_keystrokes(handle, "right");
    // With the ring on Beta, a typed word starts Beta's Thread: the Thread that stands there now has the word in its field and the keyboard.
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.type_text("fix the cache", window, cx))).unwrap();
    cx.run_until_parked();
    let now = front(cx, &ws);
    assert_ne!(now, page, "the Thread is Beta's now");
    assert!(line_of(cx, &ws, now).contains("--name \"Beta\""));
    assert_eq!(field_of(cx, &ws, now), "fix the cache", "the words that began it are in the field of the new Thread, and are not lost");
    assert!(keyboard_in_field(cx, handle, &ws, now), "and the keyboard is there");
    assert_eq!(cx.update(|cx| ws.read(cx).projects.agents.latest().map(str::to_string)), Some("beta".to_string()), "it is remembered as a press would");
}

#[gpui_kit::test]
fn a_letter_with_the_ring_on_the_lit_tile_takes_the_page_away_and_is_in_the_field_of_the_thread_that_was_warm(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("page-letter-lit");
    let home = TestHome::new("page-letter-lit");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = new_tab(cx, handle, &ws);
    frames(cx, handle);
    cx.simulate_keystrokes(handle, "h");
    cx.run_until_parked();
    assert_eq!(front(cx, &ws), page, "the Thread under the page is the lit agent's: it is the one that goes on");
    assert!(!is_page(cx, &ws, page), "the page is gone");
    assert_eq!(field_of(cx, &ws, page), "h", "and the letter is in its field");
    assert!(keyboard_in_field(cx, handle, &ws, page));
    // The next letter is typed as ever.
    cx.simulate_keystrokes(handle, "i");
    assert_eq!(field_of(cx, &ws, page), "hi");
}

#[gpui_kit::test]
fn a_ring_on_the_terminal_lets_go_for_a_letter_which_goes_to_the_lit_agent(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("page-letter-shell");
    let home = TestHome::new("page-letter-shell");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = new_tab(cx, handle, &ws);
    frames(cx, handle);
    cx.simulate_keystrokes(handle, "left");
    // MENDED TO THE NEW FACT: the tile that makes an assistant is the last, so left from the first goes round to it, and the ring is put on the Terminal, the tile before it, by one more.
    assert_eq!(page_of(cx, &ws, page).as_deref(), Some("chips 3 hint | alpha lit | beta | browser | terminal | assistant ring"), "left from the first goes round to the last");
    cx.simulate_keystrokes(handle, "left");
    assert_eq!(page_of(cx, &ws, page).as_deref(), Some("chips 3 hint | alpha lit | beta | browser | terminal ring | assistant"), "and one more is the Terminal's");
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.type_text("ls", window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(front(cx, &ws), page, "a shell is no agent that a word goes to");
    assert_eq!(field_of(cx, &ws, page), "ls");
}

#[gpui_kit::test]
fn words_that_are_only_space_and_commands_start_nothing(cx: &mut TestAppContext) {
    let home = TestHome::new("page-space");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = new_tab(cx, handle, &ws);
    frames(cx, handle);
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.type_text("   ", window, cx))).unwrap();
    cx.simulate_keystrokes(handle, "cmd-a");
    assert_eq!((front(cx, &ws), is_page(cx, &ws, page), page_of(cx, &ws, page).is_some()), (page, true, true), "the page is as it was");
}

#[gpui_kit::test]
fn the_paste_keys_of_a_pc_start_the_thread_with_the_words_on_the_clipboard_as_command_v_does_on_a_mac(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("page-pc-paste");
    let home = TestHome::new("page-pc-paste");
    let (_guard, handle, ws) = opened(cx, &home);
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("fix the cache".to_string())));
    // The window of a test is a Mac's: Control-V and Shift-Insert are no paste there, and the page is as it was.
    let page = new_tab(cx, handle, &ws);
    frames(cx, handle);
    cx.simulate_keystrokes(handle, "ctrl-v shift-insert");
    assert_eq!((front(cx, &ws), is_page(cx, &ws, page), page_of(cx, &ws, page).is_some()), (page, true, true), "a Mac's page does not paste with a PC's keys");
    // The same keys pressed as a PC's window hears them, each on a page of its own: the Thread under the page is the lit agent's, and the words are in its field.
    for keys in ["ctrl-v", "shift-insert"] {
        let page = new_tab(cx, handle, &ws);
        frames(cx, handle);
        assert!(is_page(cx, &ws, page), "{keys}: the new tab is the page");
        crate::keymap::windows::as_a_pc(|| cx.simulate_keystrokes(handle, keys));
        cx.run_until_parked();
        assert_eq!(front(cx, &ws), page, "{keys}: the Thread under the page goes on");
        assert!(!is_page(cx, &ws, page), "{keys}: the page is gone");
        assert_eq!(field_of(cx, &ws, page), "fix the cache", "{keys}: the words are in the field of the Thread");
        assert!(keyboard_in_field(cx, handle, &ws, page), "{keys}: and the keyboard is there");
    }
}

/// A log as a person copies it: `lines` lines, each of them its own, which is far more than the thousand letters from which a paste is a chip.
fn a_long_text(lines: usize) -> String {
    (1..=lines).map(|n| format!("line {n:05}: the quick brown fox jumps over it\n")).collect()
}

/// The files that go along with the message that the Thread in `pane` is writing, each as its path.
fn attached_to(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    cx.update(|cx| ws.read(cx).panes[&pane].chat.as_ref().map(|chat| chat.read(cx).attached()).unwrap_or_default())
}

#[gpui_kit::test]
fn a_long_text_pasted_on_a_page_is_one_chip_over_the_field_of_the_thread_that_it_starts_and_not_words_in_it(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("page-long-paste");
    let home = TestHome::new("page-long-paste");
    let (_guard, handle, ws) = opened(cx, &home);
    let text = a_long_text(20_000);
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.clone())));
    // The page with the ring on the lit agent (the Thread under it goes on) has the paste as ONE chip over the field of that Thread, as a paste into the field has, and nothing of it
    // as words in the field (a text of this size in the field costs a quarter of a second a frame).
    let page = new_tab(cx, handle, &ws);
    frames(cx, handle);
    crate::keymap::windows::as_a_pc(|| cx.simulate_keystrokes(handle, "ctrl-v"));
    cx.run_until_parked();
    assert_eq!(front(cx, &ws), page, "the Thread under the page goes on");
    assert!(!is_page(cx, &ws, page), "the page is gone");
    assert_eq!(field_of(cx, &ws, page).len(), 0, "none of the words are in the field");
    let kept = attached_to(cx, &ws, page);
    assert_eq!(kept.len(), 1, "one chip over the field: {kept:?}");
    assert!(std::fs::read_to_string(&kept[0]).is_ok_and(|words| words == text), "and its file is the words, all of them");
}

// ---- a page that is not the tab's first screen ------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_thread_that_has_said_something_is_no_page_and_nothing_of_it_is_drawn(cx: &mut TestAppContext) {
    let home = TestHome::new("page-said");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = new_tab(cx, handle, &ws);
    assert!(!spots(cx, handle, "chat-start-").is_empty(), "the page is drawn");
    says_something(cx, &ws, page, &home);
    frames(cx, handle);
    assert!(spots(cx, handle, "chat-start-").is_empty(), "nothing of the page: the Thread is a Thread");
    assert_eq!(page_of(cx, &ws, page), None);
    assert!(!is_page(cx, &ws, page), "and the window knows: the tab is called by the agent again");
    assert!(label_of(cx, &ws, 1).contains("Alpha"), "{}", label_of(cx, &ws, 1));
}

// ---- the window with no tab -------------------------------------------------------------------------------------------------------------

/// A window with one tab, a catalogue of Alpha and Beta, and the key map of the app, whose last tab is then closed as the window closes it.
fn emptied(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, ws) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        own_catalogue(&mut ws);
        ws.config.new_tab = Some(crate::config::NewTabOpens::Thread);
        ws.projects.agents = Default::default();
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            ws.close_tab_at(0, window, cx);
            ws.rest_empty(window, cx);
        })
    })
    .expect("the window is open");
    cx.executor().advance_clock(Duration::from_millis(600));
    crate::widgets::advance_clock(Duration::from_millis(600));
    frames(cx, handle);
    (guard, handle, ws)
}

#[gpui_kit::test]
fn the_window_with_no_tab_shows_the_page_where_an_agent_is_here(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = emptied(cx);
    assert!(cx.update(|cx| ws.read(cx).is_empty_window()));
    let drawn = spots(cx, handle, "chat-start-");
    // Mended to the new fact (build294): the page of a window with no tab has the Browser's tile as every page has.
    for name in ["chat-start-page", "chat-start-title", "chat-start-tile-alpha", "chat-start-tile-beta", "chat-start-tile-browser", "chat-start-tile-terminal", "chat-start-tile-assistant"] {
        assert!(drawn.contains_key(name), "{name} is drawn: {:?}", drawn.keys().collect::<Vec<_>>());
    }
    assert!(!spots(cx, handle, "empty-window").is_empty() && spots(cx, handle, "empty-new-tab").is_empty(), "the page is the window's whole word: the card's buttons are gone");
    let chips = spots(cx, handle, "chat-new-");
    assert!(chips.contains_key("chat-new-folder") && !chips.contains_key("chat-new-where"));
    let described = cx.update(|cx| ws.read(cx).empty_page.as_ref().and_then(|held| held.page.read(cx).describe(cx)));
    // MENDED TO THE NEW FACT: the page of the window with no tab has the tile that makes an assistant after the Terminal's, as every page of a new tab has: five tiles, three in a row.
    assert_eq!(described.as_deref(), Some("chips 3 hint | alpha lit ring | beta | browser | terminal | assistant"));
}

#[gpui_kit::test]
fn a_tile_of_the_window_with_no_tab_opens_the_tab_and_the_usual_window_is_back(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("page-empty-press");
    let (_guard, handle, ws) = emptied(cx);
    click(cx, handle, "chat-start-", "chat-start-tile-beta");
    cx.run_until_parked();
    frames(cx, handle);
    assert_eq!(tabs(cx, &ws), 1);
    let made = front(cx, &ws);
    assert!(line_of(cx, &ws, made).contains("--name \"Beta\""), "the tab is Beta's Thread");
    assert!(!is_page(cx, &ws, made));
    assert!(spots(cx, handle, "chat-start-").is_empty(), "with a tab in front the page of the empty window is gone");
    assert_eq!(cx.update(|cx| ws.read(cx).projects.agents.latest().map(str::to_string)), Some("beta".to_string()));
}

#[gpui_kit::test]
fn the_keys_of_the_window_with_no_tab_start_a_tab_with_the_words(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("page-empty-keys");
    let (_guard, handle, ws) = emptied(cx);
    cx.simulate_keystrokes(handle, "right enter");
    cx.run_until_parked();
    assert_eq!(tabs(cx, &ws), 1, "Return starts the tile that has the ring");
    let made = front(cx, &ws);
    assert!(line_of(cx, &ws, made).contains("--name \"Beta\""));
}

#[gpui_kit::test]
fn typed_words_in_the_window_with_no_tab_start_the_lit_agent_with_them_in_its_field(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("page-empty-type");
    let (_guard, handle, ws) = emptied(cx);
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.type_text("hello", window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(tabs(cx, &ws), 1);
    let made = front(cx, &ws);
    assert!(line_of(cx, &ws, made).contains("--name \"Alpha\""), "the lit one");
    assert_eq!(field_of(cx, &ws, made), "hello");
}

#[gpui_kit::test]
fn letters_that_the_page_of_the_window_with_no_tab_kept_are_in_the_field_of_the_tab_that_the_next_choice_opens_and_backspace_takes_the_last_back(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("page-empty-kept");
    let (_guard, handle, ws) = emptied(cx);
    // The window has no Thread to keep them in, so it holds what the page says it could give to no agent, and they come before the words of the choice.
    let page = cx.update(|cx| ws.read(cx).empty_page.as_ref().map(|held| held.page.clone()).expect("the page is up"));
    cx.update(|cx| {
        page.update(cx, |page, cx| {
            page.keep("fi", false, cx);
            page.keep("x ", false, cx);
            page.keep("z", false, cx);
        });
    });
    cx.run_until_parked();
    // Backspace is a key of the page: it takes back `z`, which the page kept, and nothing that it did not.
    cx.simulate_keystrokes(handle, "backspace");
    cx.run_until_parked();
    cx.simulate_keystrokes(handle, "right enter");
    cx.run_until_parked();
    assert_eq!(tabs(cx, &ws), 1, "Return starts the tile that has the ring");
    let made = front(cx, &ws);
    assert!(line_of(cx, &ws, made).contains("--name \"Beta\""));
    assert_eq!(field_of(cx, &ws, made), "fix ", "what was kept, less what was taken back, is in the field of the tab that was opened");
}

#[gpui_kit::test]
fn a_long_text_pasted_in_the_window_with_no_tab_is_one_chip_over_the_field_of_the_tab_that_it_opens_and_not_words_in_it(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("page-empty-long-paste");
    let (_guard, handle, ws) = emptied(cx);
    let text = a_long_text(20_000);
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.clone())));
    crate::keymap::windows::as_a_pc(|| cx.simulate_keystrokes(handle, "ctrl-v"));
    cx.run_until_parked();
    assert_eq!(tabs(cx, &ws), 1, "the paste starts the tab of the lit agent");
    let made = front(cx, &ws);
    assert_eq!(field_of(cx, &ws, made).len(), 0, "none of the words are in the field");
    let kept = attached_to(cx, &ws, made);
    assert_eq!(kept.len(), 1, "one chip over the field: {kept:?}");
    assert!(std::fs::read_to_string(&kept[0]).is_ok_and(|words| words == text), "and its file is the words, all of them");
}

#[gpui_kit::test]
fn cmd_t_still_opens_a_tab_while_the_page_of_the_empty_window_has_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = emptied(cx);
    cx.simulate_keystrokes(handle, "cmd-t");
    cx.run_until_parked();
    assert_eq!(tabs(cx, &ws), 1, "the keys of the window are heard through the page");
    let shown = front(cx, &ws);
    assert!(is_page(cx, &ws, shown), "and the tab it opens is the page");
}

// ---- a split of a Thread ----------------------------------------------------------------------------------------------------------------

/// A split by the command that the key, the palette and the menu bar run; the pane that has the keyboard after it. A new pane moves in for about 0.2 s (`build74`) and the
/// page in it is drawn at the size it has in each frame of that, so a press on a tile would land where the tile was a frame ago: the motion is let to end first.
fn split(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, command: Command) -> PaneId {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
    cx.run_until_parked();
    super::float_window_tests::settle(cx, handle);
    front(cx, ws)
}

/// `opened`, with a shell beside the Thread in the tab: Alpha's Thread is pane `BASE` and the shell is `BASE + 1`.
fn opened_with_a_shell(cx: &mut TestAppContext, home: &TestHome) -> Scene {
    let (guard, handle, ws) = window_of(cx, home, &[(BASE, "claude"), (BASE + 1, "zsh")], false);
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            own_catalogue(ws);
            ws.config.new_tab = Some(crate::config::NewTabOpens::Thread);
            ws.projects.agents = Default::default();
        })
    });
    begins_a_thread(&ws, BASE, "Alpha", home, cx);
    (guard, handle, ws)
}

/// `opened`, but the one pane is a shell: a Terminal in the tab (pane `BASE`), the catalogue of `own_catalogue` and no memory of an agent used.
fn opened_on_a_shell(cx: &mut TestAppContext, home: &TestHome) -> Scene {
    let (guard, handle, ws) = window_of(cx, home, &[(BASE, "zsh")], false);
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            own_catalogue(ws);
            ws.config.new_tab = Some(crate::config::NewTabOpens::Thread);
            ws.projects.agents = Default::default();
        })
    });
    (guard, handle, ws)
}

/// The shape of the tab's tree, as the axes of its splits from the top: `[columns]` for two panes side by side.
fn axes_of(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<Axis> {
    fn walk(node: &Node, out: &mut Vec<Axis>) {
        if let Node::Split { axis, first, second, .. } = node {
            out.push(*axis);
            walk(first, out);
            walk(second, out);
        }
    }
    let mut out = Vec::new();
    cx.update(|cx| walk(&ws.read(cx).tabs[0].root, &mut out));
    out
}

#[gpui_kit::test]
fn a_split_of_a_thread_opens_the_page_beside_it_with_the_threads_agent_ringed_in_the_threads_folder(cx: &mut TestAppContext) {
    let home = TestHome::new("split-page");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = split(cx, handle, &ws, Command::SplitRight);
    assert_eq!((tabs(cx, &ws), panes(cx, &ws)), (1, 2), "one tab with two panes: the Thread, and the page beside it");
    assert!(page != BASE && is_page(cx, &ws, page) && !is_page(cx, &ws, BASE), "the new pane is the page and the Thread is not");
    // Mended to the new fact (build294): the Browser is a tile between Beta's and the Terminal's, so the Terminal is two tiles away and four stand in a row.
    assert_eq!(page_of(cx, &ws, page).as_deref(), Some("chips 4 hint | alpha lit ring | beta | browser | terminal"), "the Thread's own agent is lit and has the ring; the Terminal is the last tile");
    assert_eq!(page_of(cx, &ws, BASE), None, "the Thread that was split is a Thread still");
    assert!(line_of(cx, &ws, page).contains("--name \"Alpha\""), "a second Thread of the same agent is up under the page");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs[0].root.leaves(), vec![BASE, page], "beside it, at the right");
        assert_eq!(ws.tabs[0].focused, page, "and the keyboard is in it");
        assert_eq!(ws.panes[&page].terminal.read(cx).cwd.as_deref(), Some(home.project().as_path()), "in the folder of the Thread that was split");
        // Mended to the new fact: the page of a split makes no tab, so its head says `New pane`; the one pane of a tab that is a page still says `New tab`.
        assert_eq!(ws.head_name(page, cx), "New pane", "the head of the pane says what it is");
    });
    assert_ne!(label_of(cx, &ws, 0), "New tab", "the tab has a Thread in it: it is not a new tab");
    let drawn = spots(cx, handle, "chat-start-");
    assert!(drawn["chat-start-page"][0] > 400.0, "the page is in the right half of the window: {:?}", drawn["chat-start-page"]);
    // (Mended to the new fact, the owner's A959, P2: with nothing written the round button in Send's place is the microphone.)
    for prefix in ["chat-field", "chat-input", "chat-voice"] {
        assert!(!spots(cx, handle, prefix).is_empty(), "{prefix}: the Thread at the left has its field");
    }
}

#[gpui_kit::test]
fn a_page_beside_other_panes_is_named_for_the_pane_and_a_page_alone_in_its_tab_for_the_tab(cx: &mut TestAppContext) {
    use crate::chat_ui::start_page::{NEW_PANE, NEW_TAB};
    let home = TestHome::new("page-pane-name");
    let (_guard, handle, ws) = opened(cx, &home);
    assert_ne!(tr!(NEW_PANE), tr!(NEW_TAB), "the two are two names");
    // What a page calls itself in the three places that name it: the head of its pane (which is the title of the pane's row in the palette), the badge that the card of the pane in
    // its tab's stack and the search read, and the title of the page itself (`AgentList::split`, which the page reads each frame).
    let says = |cx: &mut TestAppContext, pane: PaneId| {
        cx.update(|cx| {
            let ws = ws.read(cx);
            let badge = ws.badges(&[pane], &[]).into_iter().next().map(|badge| badge.said);
            (ws.head_title(pane, cx), badge, ws.start_list_for(pane, cx).map(|list| list.split))
        })
    };
    // Beside the Thread nothing but the pane is made when a tile is chosen.
    let beside = split(cx, handle, &ws, Command::SplitRight);
    assert_eq!(says(cx, beside), (tr!(NEW_PANE).to_string(), Some(tr!(NEW_PANE).to_string()), Some(true)), "the page of a split is a new pane");
    // A page that is the only pane of its tab is what the tab is: a new tab.
    let alone = new_tab(cx, handle, &ws);
    assert_eq!(says(cx, alone), (tr!(NEW_TAB).to_string(), Some(tr!(NEW_TAB).to_string()), Some(false)), "the page of a new tab is a new tab");
    assert_eq!(label_of(cx, &ws, 1), tr!(NEW_TAB), "and so is the tab, which no split has changed");
    // A split of that page puts two pages in the tab, and each is a new pane now: the position decides, and not where the page came from.
    let second = split(cx, handle, &ws, Command::SplitRight);
    for page in [alone, second] {
        assert_eq!(says(cx, page).0, tr!(NEW_PANE), "pane {page} has company in its tab");
    }
    assert_eq!(label_of(cx, &ws, 1), tr!(NEW_TAB), "while every pane of a tab is a page the tab is still a new tab");
}

#[gpui_kit::test]
fn return_on_the_page_of_a_split_is_a_second_thread_of_the_same_agent_in_the_same_folder(cx: &mut TestAppContext) {
    let home = TestHome::new("split-return");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = split(cx, handle, &ws, Command::SplitRight);
    frames(cx, handle);
    let line = line_of(cx, &ws, page);
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    assert_eq!((front(cx, &ws), panes(cx, &ws), tabs(cx, &ws)), (page, 2, 1), "the Thread that was warm is the one that goes on: nothing is started again");
    assert!(!is_page(cx, &ws, page) && page_of(cx, &ws, page).is_none(), "the page is gone");
    assert_eq!(line_of(cx, &ws, page), line);
    assert!(keyboard_in_field(cx, handle, &ws, page), "the keyboard is in its field");
    cx.update(|cx| assert_eq!(ws.read(cx).panes[&page].terminal.read(cx).cwd.as_deref(), Some(home.project().as_path()), "in the same folder"));
    assert_eq!(cx.update(|cx| ws.read(cx).projects.agents.latest().map(str::to_string)), Some("alpha".to_string()));
}

#[gpui_kit::test]
fn the_terminal_tile_of_a_split_page_is_a_shell_beside_the_thread_in_its_folder(cx: &mut TestAppContext) {
    let home = TestHome::new("split-shell");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = split(cx, handle, &ws, Command::SplitRight);
    click(cx, handle, "chat-start-", "chat-start-tile-terminal");
    cx.run_until_parked();
    let shell = front(cx, &ws);
    assert_eq!((tabs(cx, &ws), panes(cx, &ws)), (1, 2), "the same two panes");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert!(!ws.panes.contains_key(&page), "the Thread that was warm is gone");
        assert_eq!(ws.tabs[0].root.leaves(), vec![BASE, shell], "the shell stands where the page stood");
        let terminal = ws.panes[&shell].terminal.read(cx);
        assert!(terminal.chat().is_none() && !ws.panes[&shell].page, "a shell");
        assert_eq!(terminal.cwd.as_deref(), Some(home.project().as_path()), "in the same folder");
        assert!(ws.panes[&BASE].terminal.read(cx).chat().is_some(), "and the Thread beside it is as it was");
    });
}

#[gpui_kit::test]
fn another_agents_tile_of_a_split_page_puts_its_empty_thread_beside_the_one_that_was_split(cx: &mut TestAppContext) {
    let home = TestHome::new("split-beta");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = split(cx, handle, &ws, Command::SplitRight);
    click(cx, handle, "chat-start-", "chat-start-tile-beta");
    cx.run_until_parked();
    let now = front(cx, &ws);
    assert_eq!((tabs(cx, &ws), panes(cx, &ws)), (1, 2), "never a second agent for one page");
    assert_ne!(now, page);
    assert!(line_of(cx, &ws, now).contains("--name \"Beta\"") && !is_page(cx, &ws, now));
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs[0].root.leaves(), vec![BASE, now]);
        assert_eq!(ws.projects.agents.latest(), Some("beta"));
        assert!(ws.panes.contains_key(&BASE) && !ws.panes.contains_key(&page));
    });
}

#[gpui_kit::test]
fn a_thread_that_has_said_something_gets_the_page_beside_it_all_the_same(cx: &mut TestAppContext) {
    let home = TestHome::new("split-said");
    let (_guard, handle, ws) = opened(cx, &home);
    says_something(cx, &ws, BASE, &home);
    let page = split(cx, handle, &ws, Command::SplitRight);
    assert!(is_page(cx, &ws, page), "what was said in the Thread is no reason for the new pane to be a shell");
    // Mended to the new fact (build294): the page has the Browser's tile, four tiles in a row.
    assert_eq!(page_of(cx, &ws, page).as_deref(), Some("chips 4 hint | alpha lit ring | beta | browser | terminal"));
    assert_eq!(page_of(cx, &ws, BASE), None);
}

// A811: a split of a Thread that stood at the sign-in card (his picture: pi, which has no login here) started the same agent again and the page beside it was the same card. A split
// follows the rule of a new tab (A789a): the agent that asks to sign in stands aside while another can be started, and is the Thread's own only where it is all there is.
#[gpui_kit::test]
fn a_split_of_a_thread_at_the_sign_in_card_is_another_agents_thread_and_the_same_agents_only_where_it_is_all_there_is(cx: &mut TestAppContext) {
    use crate::chat::{AskKind, Event as Said, Shape};
    let home = TestHome::new("split-signed-out");
    let (_guard, handle, ws) = opened(cx, &home);
    // No agent is named in the settings (the agent that the settings name is taken whatever its card), and the folder remembers Alpha as the agent used last, as the saved layout of
    // his picture remembered pi.
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.config.default_chat_agent = None;
            let root = ws.memory_key_of(ws.current_directory(cx).as_deref()).expect("the folder of a project");
            ws.projects.agents.note(&root, "alpha");
        })
    });
    let card = Said::Ask {
        id: 7,
        what: AskKind::Question,
        title: "Alpha is not signed in".into(),
        details: Vec::new(),
        offers: vec!["Sign in in a terminal".into()],
        shape: Shape { sign_in: true, ..Shape::default() },
    };
    cx.update(|cx| ws.read(cx).panes[&BASE].terminal.clone().update(cx, |terminal, cx| terminal.hears(&[card], cx)));
    cx.run_until_parked();
    // Beta can be started with nothing to sign in to: the Thread beside the one at the card is Beta's, and Beta's tile is the lit one.
    let page = split(cx, handle, &ws, Command::SplitRight);
    assert!(is_page(cx, &ws, page), "the new pane is the page");
    let line = line_of(cx, &ws, page);
    assert!(line.contains("--name \"Beta\"") && !line.contains("Alpha"), "Alpha's Thread stands at its sign-in card and Beta is ready: the Thread under the page is Beta's ({line})");
    assert!(page_of(cx, &ws, page).is_some_and(|words| words.contains("beta lit")), "Beta's tile is lit: {:?}", page_of(cx, &ws, page));
    assert_eq!(page_of(cx, &ws, BASE), None, "the Thread that was split is a Thread still, at its card");
    // Beta is gone (its program is nowhere): the agent that asks to sign in is all there is, so it is the Thread of the next split, and the person signs in there as before.
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.own_acp.iter_mut().filter(|agent| agent.name == "Beta").for_each(|agent| agent.command = "no-such-agent-anywhere-1f3a".to_string())));
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.focus_pane(BASE, window, cx))).unwrap();
    let alone = split(cx, handle, &ws, Command::SplitRight);
    assert!(alone != page && alone != BASE, "a pane of its own");
    let line = line_of(cx, &ws, alone);
    assert!(line.contains("--name \"Alpha\""), "no other agent can be started: the split is Alpha's Thread, as it was ({line})");
}

#[gpui_kit::test]
fn each_page_of_a_split_is_cut_for_its_own_pane_and_not_for_the_window(cx: &mut TestAppContext) {
    let home = TestHome::new("split-pages-own-cut");
    let (_guard, handle, ws) = opened(cx, &home);
    // A tall window and the Thread split down three times, each time in the pane that has the keyboard (the page that was made last): the Thread keeps the upper half, the first
    // page a quarter of the window and each of the next two an eighth, so the three pages stand in boxes of different heights in one window and one tab.
    handle
        .update(cx, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(1400.0)));
            window.bounds_changed(cx);
        })
        .expect("the window is open");
    let mut pages = Vec::new();
    for _ in 0..3 {
        pages.push(split(cx, handle, &ws, Command::SplitDown));
        frames(cx, handle);
    }
    frames(cx, handle);
    let said: Vec<String> = pages.iter().map(|pane| page_of(cx, &ws, *pane).expect("each new pane is a page")).collect();
    let measured: Vec<(f32, f32)> = pages
        .iter()
        .map(|pane| {
            let (wide, tall) = cx.update(|cx| ws.read(cx).panes[pane].chat.as_ref().expect("a Thread under the page").read(cx).page_measure(cx).expect("a page"));
            (wide.expect("measured wide"), tall.expect("measured high"))
        })
        .collect();
    // The page's height is its own pane's, never the window's, and the pages are of different heights: the first one over the second one over the third.
    assert!(measured.iter().all(|(_, tall)| *tall < 700.0), "no page is as tall as the window: {measured:?}");
    assert!(measured[0].1 > measured[1].1 + 20.0 && measured[1].1 >= measured[2].1 - 1.0, "each page is lower than the one over it: {measured:?}");
    // What each page does with its height is the rule of the head and the hint (`form_of`): a page of 240 points or more has the head of two lines where it stands whole, and the hint
    // too from 250 (one row of cells with the head and the hint is 234 points and the least of air 16 over it), a lower one has the title and the two chips on one line and no hint,
    // and a page that is too low for even that keeps its title and scrolls: the boxes decide, one page at a time.
    assert!(measured.iter().any(|(_, tall)| *tall >= 250.0) && measured.iter().any(|(_, tall)| *tall < 240.0), "the test has a page of each kind: {measured:?}");
    // Mended to the new fact (build294): four tiles stand in a row of the page (the Browser's is the fourth), where three did; and (design56) the cells are 72 high, so the hint
    // needs 250 points of page where it needed 240.
    for ((_, tall), said) in measured.iter().zip(&said) {
        let want = if *tall >= 250.0 { "chips 4 hint | " } else if *tall >= 240.0 { "chips 4 | " } else { "chips 4 line | " };
        assert!(said.starts_with(want), "a page of {tall} points says `{want}`, not `{said}`");
    }
}

// ---- every road that makes a split ------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn split_down_opens_the_page_below_the_thread(cx: &mut TestAppContext) {
    let home = TestHome::new("split-down");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = split(cx, handle, &ws, Command::SplitDown);
    assert!(is_page(cx, &ws, page), "the page");
    assert_eq!(axes_of(cx, &ws), vec![Axis::Rows], "below");
    cx.update(|cx| assert_eq!(ws.read(cx).tabs[0].root.leaves(), vec![BASE, page]));
}

#[gpui_kit::test]
fn split_best_fit_opens_the_page_on_the_side_that_has_the_room(cx: &mut TestAppContext) {
    let home = TestHome::new("split-fit");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = split(cx, handle, &ws, Command::SplitBestFit);
    assert!(is_page(cx, &ws, page), "the page");
    assert_eq!(axes_of(cx, &ws), vec![Axis::Columns], "a pane that is wider than it is tall is split to the right");
}

#[gpui_kit::test]
fn the_split_buttons_and_the_menu_of_the_head_of_a_thread_open_the_page(cx: &mut TestAppContext) {
    let home = TestHome::new("split-head");
    let (_guard, handle, ws) = opened(cx, &home);
    frames(cx, handle);
    click(cx, handle, "pane-split-", &format!("pane-split-right-{BASE}"));
    cx.run_until_parked();
    let beside = front(cx, &ws);
    assert!(beside != BASE && is_page(cx, &ws, beside), "the head's button for Split right: the page");
    // The keyboard goes back to the Thread, and the button for Split down is pressed there.
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.focus_pane(BASE, window, cx))).unwrap();
    frames(cx, handle);
    click(cx, handle, "pane-split-", &format!("pane-split-down-{BASE}"));
    cx.run_until_parked();
    let below = front(cx, &ws);
    assert!(![BASE, beside].contains(&below) && is_page(cx, &ws, below), "the head's button for Split down: the page");
    // The line of the head's menu.
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.focus_pane(BASE, window, cx))).unwrap();
    let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0));
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.open_head_menu(BASE, at, window, cx))).unwrap();
    click(cx, handle, "pane-menu-", "pane-menu-split-right");
    cx.run_until_parked();
    let third = front(cx, &ws);
    assert!(![BASE, beside, below].contains(&third) && is_page(cx, &ws, third), "the line of the menu: the page");
    assert_eq!(panes(cx, &ws), 4);
}

// A792, his A787/A789 «сплит терминала всегда терминал»: this pin said that a split of a Terminal is a shell and the page is not there. It is mended to the NEW fact: the page is
// the answer of a split for every pane, and the tile that is lit is the KIND of the pane that was split, so that Return gives what the split gave before.
#[gpui_kit::test]
fn a_split_of_a_terminal_is_the_page_with_the_terminal_lit_over_a_shell_and_no_agent_is_started_for_it(cx: &mut TestAppContext) {
    let home = TestHome::new("split-terminal");
    let (_guard, handle, ws) = opened_on_a_shell(cx, &home);
    let page = split(cx, handle, &ws, Command::SplitRight);
    assert_eq!((tabs(cx, &ws), panes(cx, &ws)), (1, 2), "one more pane");
    assert!(page != BASE && is_page(cx, &ws, page), "the new pane is the page, as it is beside a Thread");
    // Mended to the new fact (build294): the Browser's tile stands before the Terminal's, four tiles in a row.
    assert_eq!(page_of(cx, &ws, page).as_deref(), Some("chips 4 hint | alpha | beta | browser | terminal lit ring"), "the Terminal is lit and has the ring: the kind of the pane that was split");
    assert_eq!(line_of(cx, &ws, page), "", "a shell is under the page: no agent's line was typed into it, nothing is warm");
    assert!(rail_panes(cx, &ws).is_empty(), "and the rail has no agent to list");
    assert_eq!(cx.update(|cx| ws.read(cx).projects.agents.latest().map(str::to_string)), None, "no agent was noted as the one used last");
    cx.update(|cx| assert_eq!(ws.read(cx).tabs[0].root.leaves(), vec![BASE, page], "beside it, at the right"));
    // Return gives the shell that the split gave before: a Terminal in the same place, in the same folder, and the page is gone.
    frames(cx, handle);
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    let shell = front(cx, &ws);
    assert_eq!((tabs(cx, &ws), panes(cx, &ws)), (1, 2), "the page was the pane: no pane is added or left");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs[0].root.leaves(), vec![BASE, shell], "the shell stands where the page stood");
        let terminal = ws.panes[&shell].terminal.read(cx);
        assert!(terminal.chat().is_none() && !ws.panes[&shell].page, "a shell, and no page");
        assert_eq!(terminal.cwd.as_deref(), Some(home.project().as_path()), "in the folder of the pane that was split");
    });
    assert!(spots(cx, handle, "chat-start-").is_empty(), "nothing of the page is drawn any more");
}

#[gpui_kit::test]
fn another_tile_of_the_page_of_a_split_terminal_puts_that_agents_empty_thread_in_the_same_pane(cx: &mut TestAppContext) {
    let home = TestHome::new("split-terminal-beta");
    let (_guard, handle, ws) = opened_on_a_shell(cx, &home);
    let page = split(cx, handle, &ws, Command::SplitRight);
    assert!(is_page(cx, &ws, page), "the split of a Terminal is the page");
    click(cx, handle, "chat-start-", "chat-start-tile-beta");
    cx.run_until_parked();
    let now = front(cx, &ws);
    assert_eq!((tabs(cx, &ws), panes(cx, &ws)), (1, 2), "the pane that was the page is the agent's: no pane is added");
    assert!(line_of(cx, &ws, now).contains("--name \"Beta\"") && !is_page(cx, &ws, now), "Beta's Thread, and no page");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs[0].root.leaves(), vec![BASE, now], "where the page stood");
        assert!(!ws.panes.contains_key(&page), "the shell that was under the page is let go of");
        assert!(ws.panes[&BASE].terminal.read(cx).chat().is_none(), "and the Terminal beside it is as it was");
        assert_eq!(ws.projects.agents.latest(), Some("beta"), "the choice is the agent used last");
    });
}

#[gpui_kit::test]
fn a_split_that_carries_a_line_or_a_program_stays_a_shell_beside_a_thread(cx: &mut TestAppContext) {
    let home = TestHome::new("split-input");
    let (_guard, handle, ws) = opened(cx, &home);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.split_with(Axis::Columns, Some("echo hi\r".to_string()), window, cx))).unwrap();
    cx.run_until_parked();
    let typed = front(cx, &ws);
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert!(ws.panes[&typed].terminal.read(cx).chat().is_none() && !ws.panes[&typed].page, "the split that has a line to type is a shell");
    });
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.focus_pane(BASE, window, cx))).unwrap();
    handle
        .update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.split_into_program(Axis::Rows, None, None, Some(vec![crate::testkit::PROGRAM_HERE.to_string()]), window, cx)))
        .unwrap();
    cx.run_until_parked();
    let program = front(cx, &ws);
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert!(ws.panes[&program].terminal.read(cx).chat().is_none() && !ws.panes[&program].page, "and so is the one that runs a program");
    });
    assert_eq!(panes(cx, &ws), 3);
}

#[gpui_kit::test]
fn a_split_beside_a_thread_on_another_computer_is_the_shell_it_was(cx: &mut TestAppContext) {
    let home = TestHome::new("split-machine");
    let (_guard, handle, ws) = window_of(cx, &home, &[(BASE, "claude")], true);
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            own_catalogue(ws);
            ws.config.new_tab = Some(crate::config::NewTabOpens::Thread);
        })
    });
    begins_a_thread(&ws, BASE, "Alpha", &home, cx);
    let beside = split(cx, handle, &ws, Command::SplitRight);
    assert_eq!(panes(cx, &ws), 2);
    assert!(!is_page(cx, &ws, beside) && page_of(cx, &ws, beside).is_none(), "what a Thread there is made of is not known from here: no page");
}

#[gpui_kit::test]
fn where_the_setting_says_terminal_or_no_agent_can_be_started_a_split_of_a_thread_is_a_shell(cx: &mut TestAppContext) {
    let home = TestHome::new("split-setting");
    let (_guard, handle, ws) = opened(cx, &home);
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.new_tab = Some(crate::config::NewTabOpens::Terminal)));
    let shell = split(cx, handle, &ws, Command::SplitRight);
    assert!(!is_page(cx, &ws, shell) && page_of(cx, &ws, shell).is_none(), "`new_tab = \"terminal\"` says that what is new is a shell");
    cx.update(|cx| assert!(ws.read(cx).panes[&shell].terminal.read(cx).chat().is_none()));
    // Back on the Thread, with no agent that can be started: the split is the shell that it always was.
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.new_tab = Some(crate::config::NewTabOpens::Thread)));
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.own_acp.iter_mut().for_each(|agent| agent.command = "no-such-agent-anywhere-1f3a".to_string())));
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.focus_pane(BASE, window, cx))).unwrap();
    let again = split(cx, handle, &ws, Command::SplitRight);
    assert!(!is_page(cx, &ws, again) && page_of(cx, &ws, again).is_none(), "nothing to choose from: no page");
    assert_eq!(panes(cx, &ws), 3);
}

#[gpui_kit::test]
fn a_split_from_a_float_is_the_split_of_the_thread_it_floats_over(cx: &mut TestAppContext) {
    let home = TestHome::new("split-float");
    let (_guard, handle, ws) = opened_with_a_shell(cx, &home);
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                ws.tabs[0].focused = BASE + 1;
                assert!(ws.pop_out(BASE + 1, window, cx), "the shell pops out over the Thread");
            })
        })
        .unwrap();
    cx.run_until_parked();
    let page = split(cx, handle, &ws, Command::SplitRight);
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs[0].root.leaves(), vec![BASE, page], "a float is in no tree: the page stands beside the Thread it floats over");
        assert!(ws.float.get(ws.tabs[0].id, BASE + 1).is_some(), "and the float is still a float");
        assert!(ws.panes[&page].page);
    });
}

#[gpui_kit::test]
fn a_split_of_a_zoomed_tab_shows_all_its_panes_again_with_the_page_among_them(cx: &mut TestAppContext) {
    let home = TestHome::new("split-zoomed");
    let (_guard, handle, ws) = opened_with_a_shell(cx, &home);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.toggle_zoom(BASE, window, cx))).unwrap();
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(ws.read(cx).tabs[0].zoomed, Some(BASE), "the Thread fills the tab"));
    let page = split(cx, handle, &ws, Command::SplitRight);
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs[0].zoomed, None, "a split ends the zoom");
        assert_eq!(ws.tabs[0].root.leaves(), vec![BASE, page, BASE + 1]);
        assert!(ws.panes[&page].page);
    });
}

// ---- a layout that is saved with a page that nobody answered ----------------------------------------------------------------------------

#[gpui_kit::test]
fn the_layout_saves_a_page_that_nobody_answered_as_a_page_and_an_answered_one_as_a_thread(cx: &mut TestAppContext) {
    let home = TestHome::new("split-saved");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = split(cx, handle, &ws, Command::SplitRight);
    let saved = |cx: &mut TestAppContext| cx.update(|cx| ws.read(cx).state(cx).tabs[0].agents.clone());
    let before = saved(cx);
    assert!(before[&page].page && before[&page].chat, "the page is saved as a page over a Thread: {:?}", before[&page]);
    assert!(before[&page].command.as_deref().is_some_and(|line| line.contains("--name \"Alpha\"")), "with the line that began it");
    assert!(!before[&BASE].page, "the Thread beside it is no page");
    frames(cx, handle);
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    let after = saved(cx);
    assert!(!after[&page].page && after[&page].chat, "an answered page is a Thread: {:?}", after[&page]);
}

#[gpui_kit::test]
fn a_layout_saved_with_a_page_comes_back_as_the_page_over_its_thread_and_never_as_a_shell(cx: &mut TestAppContext) {
    use crate::chat::Event as Said;
    use crate::config::{AxisState, NodeState, SavedAgent, TabState};
    use std::collections::BTreeMap;
    let _home = TestHome::new("split-restore");
    let line = "acp-alpha --name \"Alpha\"".to_string();
    let state = State {
        server_id: 999_999,
        active: 0,
        tabs: vec![TabState {
            root: NodeState::Split {
                axis: AxisState::Columns,
                ratio: 0.5,
                first: Box::new(NodeState::Leaf { pane: 10, cwd: Some("/tmp".to_string()) }),
                second: Box::new(NodeState::Leaf { pane: 11, cwd: Some("/tmp".to_string()) }),
            },
            focused: 11,
            name: None,
            kept_with: None,
            pinned: false,
            zoomed: None,
            marks: BTreeMap::new(),
            managers: Vec::new(),
            agents: BTreeMap::from([(11, SavedAgent { agent: "Alpha".into(), command: Some(line.clone()), chat: true, page: true, ..SavedAgent::default() })]),
            floats: Vec::new(),
            panel: None,
        }],
        ..State::default()
    };
    let (_guard, handle, ws) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        own_catalogue(&mut ws);
        ws.config.new_tab = Some(crate::config::NewTabOpens::Thread);
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    });
    let leaves = cx.update(|cx| ws.read(cx).tabs[0].root.leaves());
    assert_eq!(leaves.len(), 2);
    let page = leaves[1];
    assert!(cx.update(|cx| ws.read(cx).pending_pages.contains(&page)), "the page waits for its Thread");
    assert_eq!(line_of(cx, &ws, page), format!("{line}\r"), "the Thread begins again with the line it was begun with, and the pane is no shell with a note");
    // The Thread is up: the page is over it again.
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            ws.panes[&page].terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Said::Reset, Said::Hello { who: "Alpha".into(), cwd: "/tmp".into(), ready: true, session: Some("sess-page-1".into()) }], cx);
            })
        });
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(is_page(cx, &ws, page), "the page is the page again");
    // Mended to the new fact (build294): the page has the Browser's tile, four tiles in a row.
    assert_eq!(page_of(cx, &ws, page).as_deref(), Some("chips 4 hint | alpha lit ring | beta | browser | terminal"));
    assert!(cx.update(|cx| ws.read(cx).pending_pages.is_empty()), "and nothing waits any more");
}

// b1444: the strip's card in front and the tab's project, with a page beside a Thread.
#[path = "start_page_strip_tests.rs"]
mod strip_tests;

// A page that has no Thread of an agent under it, kept by the layout and brought back.
#[path = "start_page_cold_restore_tests.rs"]
mod cold_restore_tests;
