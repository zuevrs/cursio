//! The way to a new assistant that is on the page of a new tab: a plain press on the `+` (in the strip, at the foot of the side list) opens the page of tiles, and the tile `New assistant…` is on
//! that page for anyone to see, with no menu, no search and no right press asked for. A press on it opens the sheet of the assistants over the page, which stays as it is; leaving the sheet changes
//! nothing; saving it opens the assistant's Thread with the model that was chosen, in the place of the page's tab. Where a new tab is a Terminal the plus is still a Terminal. A window test of GPUI's
//! test platform: the presses go through the real input path, the agent is a stand-in that the test says is on the path (`found_agents`), and no program is started.

use super::assistants_tests::{counts, found_agents, project_folder, with};
use super::door_tests::{quiet_workspace, tab_of};
use super::plus_door_tests::{right_press, two_tabs};
use super::popover_kit::{arrived, click, drawn, spots, window};
use super::profile_tab::NoProgramsOnPath;
use super::*;
use crate::assistants::store::Store;
use crate::config::{NewTabOpens, TabsLayout};
use crate::projects::Recents;
use crate::testkit::assistants::{place, store_at};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Keystroke, TestAppContext};
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Store);

const TILE: &str = "chat-start-tile-assistant";

/// What the window knows once its agent and its Project are: Claude is the one agent that is here (as the shell of the window told, so nothing is run to find out), the assistants are kept in a
/// file of the test's own and the one Project that the window knows is a folder of its own.
fn settle_in(cx: &mut TestAppContext, ws: &Entity<Workspace>, tag: &str) -> Store {
    found_agents(cx, ws, &["claude"]);
    let store = store_at(&place(&format!("{tag}-kept")));
    let root = project_folder(&format!("{tag}-project"));
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.assistants.store = store.clone();
            ws.projects.recents = Recents::new(std::slice::from_ref(&root));
        })
    });
    store
}

/// Two stand-in tabs, the tabs along the top or at the side, and `opens` as what a new tab is.
fn here(cx: &mut TestAppContext, layout: TabsLayout, opens: NewTabOpens, tag: &str) -> Scene {
    let (guard, handle, ws) = two_tabs(cx, layout, opens);
    let store = settle_in(cx, &ws, tag);
    (guard, handle, ws, store)
}

fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// A window with one stand-in tab whose last tab is then closed as the window closes it: the window with no tab, which shows the page of tiles in place of its card.
fn emptied(cx: &mut TestAppContext, tag: &str) -> Scene {
    let (guard, handle, ws) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.new_tab = Some(NewTabOpens::Thread);
        tab_of(&mut ws, &[15], "only", window, cx);
        ws.active = 0;
        ws
    });
    let store = settle_in(cx, &ws, tag);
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
    (guard, handle, ws, store)
}

/// The pane that has the keyboard in the tab in front.
fn front(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> PaneId {
    ws.read_with(cx, |ws, _| ws.tabs[ws.active].focused)
}

/// What the pane in front is, as far as a new tab can tell: whether it shows a Thread and whether it is a page nobody has answered.
fn front_kind(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (bool, bool) {
    ws.read_with(cx, |ws, _| {
        let held = ws.panes.get(&ws.tabs[ws.active].focused).expect("the pane in front");
        (held.chat.is_some(), held.page)
    })
}

/// The line that starts the program of the pane `pane`.
fn line_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| ws.read(cx).panes[&pane].terminal.read(cx).initial_command().map(str::to_string).unwrap_or_default())
}

/// Whether the window has nothing open over its panes that a press on the plus could have opened: no menu, no search and no sheet.
fn nothing_open(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    ws.read_with(cx, |ws, _| ws.sidebar.menu.is_none() && ws.palette.is_none() && ws.assistants.sheet.is_none())
}

fn sheet_is_open(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    ws.read_with(cx, |ws, _| ws.assistants.sheet.is_some())
}

fn press_key(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &'static str) {
    handle.update(cx, |_, window, cx| window.dispatch_keystroke(Keystroke::parse(key).expect("a key"), cx)).expect("the window is open");
    cx.run_until_parked();
}

/// Words typed where the keyboard is in the sheet (what the `type` step of a script does).
fn type_in_sheet(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, text: &str) {
    let text = text.to_string();
    let heard = with(cx, handle, ws, |ws, window, cx| ws.assistant_sheet_type(&text, window, cx));
    assert!(heard, "the keyboard is in a field of the sheet");
    cx.run_until_parked();
}

/// A press on the tile that makes an assistant, and the sheet that it opens, drawn.
fn press_the_tile(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    click(cx, handle, "chat-start-", TILE);
    cx.run_until_parked();
    arrived(cx, handle, "assistant-sheet");
}

#[gpui_kit::test]
fn a_plain_press_on_the_plus_shows_the_tile_that_makes_an_assistant_on_the_page_with_nothing_else_asked(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        let (_guard, handle, ws, store) = here(cx, layout, NewTabOpens::Thread, &format!("tile-shown-{layout:?}"));
        let before = counts(cx, &ws);
        click(cx, handle, "", "new-tab");
        cx.run_until_parked();
        assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "the press made one tab ({layout:?})");
        assert_eq!(front_kind(cx, &ws), (true, true), "and it is the page of a new tab ({layout:?})");
        // The standard tiles are on it: the agent that is here, the Browser and the Terminal, and the tile that makes an assistant with them.
        let tiles = spots(cx, handle, "chat-start-tile-");
        let standard = ["chat-start-tile-browser", "chat-start-tile-terminal", TILE];
        for name in standard {
            assert!(tiles.contains_key(name), "{name} is drawn on the page ({layout:?}): {:?}", tiles.keys().collect::<Vec<_>>());
        }
        assert!(tiles.keys().any(|name| !standard.contains(&name.as_str())), "an agent's tile is drawn too ({layout:?}): {:?}", tiles.keys().collect::<Vec<_>>());
        // Nothing but the press on the plus was asked: no menu, no search and no sheet is open, and looking at the tile made nothing.
        assert!(nothing_open(cx, &ws), "no menu, no search and no sheet is what put the tile there ({layout:?})");
        assert_eq!(store.read().all().len(), 0, "nothing is made by looking ({layout:?})");
    }
}

#[gpui_kit::test]
fn a_press_on_the_tile_opens_the_sheet_over_the_page_and_leaving_it_changes_nothing(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        let (_guard, handle, ws, store) = here(cx, layout, NewTabOpens::Thread, &format!("tile-leave-{layout:?}"));
        click(cx, handle, "", "new-tab");
        cx.run_until_parked();
        let made = counts(cx, &ws);
        let page = front(cx, &ws);

        // The sheet is the one that the palette's command opens, and nothing is made by opening it: the page is the tab in front still.
        press_the_tile(cx, handle);
        assert!(sheet_is_open(cx, &ws), "the press opened the sheet ({layout:?})");
        assert!(!drawn(cx, handle, "assistant-sheet").is_empty(), "and it is drawn ({layout:?})");
        assert_eq!((counts(cx, &ws), front(cx, &ws), front_kind(cx, &ws)), (made, page, (true, true)), "no tab was made and the page is still in front ({layout:?})");

        // Cancel, and Esc: the sheet goes, and the tabs, the page and the assistants are as they were.
        click(cx, handle, "assistant-sheet", "assistant-sheet-cancel");
        cx.run_until_parked();
        assert!(!sheet_is_open(cx, &ws), "Cancel leaves the sheet ({layout:?})");
        assert_eq!((counts(cx, &ws), front(cx, &ws), front_kind(cx, &ws)), (made, page, (true, true)), "the tabs and the page are as they were ({layout:?})");
        assert_eq!(store.read().all().len(), 0, "and nothing was made ({layout:?})");
        assert!(spots(cx, handle, "chat-start-tile-").contains_key(TILE), "the tile is there to be pressed again ({layout:?})");

        press_the_tile(cx, handle);
        assert!(sheet_is_open(cx, &ws), "the page still opens it ({layout:?})");
        press_key(cx, handle, "escape");
        assert!(!sheet_is_open(cx, &ws), "Esc leaves the sheet ({layout:?})");
        assert_eq!((counts(cx, &ws), front(cx, &ws), front_kind(cx, &ws)), (made, page, (true, true)), "the tabs and the page are as they were ({layout:?})");
        assert_eq!(store.read().all().len(), 0, "and nothing was made ({layout:?})");
        assert!(nothing_open(cx, &ws), "nothing is left open ({layout:?})");
    }
}

#[gpui_kit::test]
fn a_saved_assistant_opens_its_thread_with_the_chosen_model_in_the_place_of_the_page(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        let (_guard, handle, ws, store) = here(cx, layout, NewTabOpens::Thread, &format!("tile-save-{layout:?}"));
        click(cx, handle, "", "new-tab");
        cx.run_until_parked();
        let made = counts(cx, &ws);

        press_the_tile(cx, handle);
        type_in_sheet(cx, handle, &ws, "Ada");
        // A model that no list has, typed as an id and taken as it was written: no agent is asked for a list (`NoProgramsOnPath`).
        click(cx, handle, "assistant-sheet", "assistant-sheet-more");
        click(cx, handle, "assistant-sheet", "assistant-sheet-model");
        type_in_sheet(cx, handle, &ws, "stand-in-model");
        press_key(cx, handle, "enter");
        let held = ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().map(|sheet| (sheet.fields.name.clone(), sheet.fields.agent.clone(), sheet.fields.model.clone())));
        assert_eq!(held, Some(("Ada".to_string(), "claude".to_string(), "stand-in-model".to_string())), "the sheet holds the name, the agent and the model that were chosen ({layout:?})");
        click(cx, handle, "assistant-sheet", "assistant-sheet-save");
        cx.run_until_parked();
        frames(cx, handle);

        let kept = store.read();
        let ada = kept.active().find(|one| one.name == "Ada").expect("Ada is kept");
        assert_eq!((ada.talks.agent.as_str(), ada.talks.model.as_deref()), ("claude", Some("stand-in-model")), "kept with the agent and the model that were chosen ({layout:?})");
        assert!(!sheet_is_open(cx, &ws), "the sheet is gone ({layout:?})");
        // The Thread of the assistant took the place of the page's tab: one tab and one pane where the page was, and no page left behind.
        assert_eq!(counts(cx, &ws), made, "its Thread opened in the place of the page: no empty tab is left beside it ({layout:?})");
        assert!(ws.read_with(cx, |ws, _| ws.panes.values().all(|held| !held.page)), "no page is left in the window ({layout:?})");
        assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(ada.id.clone()), "and the Thread in front is the assistant's own ({layout:?})");
        let thread = front(cx, &ws);
        let line = line_of(cx, &ws, thread);
        assert!(line.contains("--model stand-in-model"), "the Thread was started with the model that was chosen ({layout:?}): {line}");
        assert!(nothing_open(cx, &ws), "nothing is left open ({layout:?})");
    }
}

#[gpui_kit::test]
fn where_a_new_tab_is_a_terminal_the_plain_press_is_a_terminal_and_the_right_press_keeps_its_line(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        let (_guard, handle, ws, _store) = here(cx, layout, NewTabOpens::Terminal, &format!("tile-terminal-{layout:?}"));
        let before = counts(cx, &ws);
        click(cx, handle, "", "new-tab");
        cx.run_until_parked();
        assert_eq!(counts(cx, &ws).0, before.0 + 1, "the press made one tab ({layout:?})");
        assert_eq!(front_kind(cx, &ws), (false, false), "a shell, as the setting says: no Thread and no page ({layout:?})");
        assert!(spots(cx, handle, "chat-start-").is_empty(), "so there is no page, and no tile on it ({layout:?})");
        assert!(nothing_open(cx, &ws), "and nothing else was opened ({layout:?})");

        // The right press is the menu it was, and its line that makes an assistant is the way that stays for a person who asks for it.
        right_press(cx, handle, "new-tab");
        assert!(drawn(cx, handle, "closed-menu").iter().any(|name| name == "closed-menu-assistant"), "the line is in the menu of the plus ({layout:?})");
    }
}

#[gpui_kit::test]
fn the_window_with_no_tab_has_the_tile_and_the_sheet_comes_down_over_its_page(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("start-tile-empty");
    let (_guard, handle, ws, store) = emptied(cx, "tile-empty");
    assert!(cx.update(|cx| ws.read(cx).is_empty_window()), "the window has no tab");
    assert!(spots(cx, handle, "chat-start-tile-").contains_key(TILE), "its page has the tile");

    // The sheet is drawn over the page of a window with no tab as it is over the panes of one with tabs, and leaving it leaves the page.
    press_the_tile(cx, handle);
    assert!(sheet_is_open(cx, &ws) && !drawn(cx, handle, "assistant-sheet").is_empty(), "the sheet is open and drawn");
    assert!(cx.update(|cx| ws.read(cx).is_empty_window()), "and no tab was made by the press");
    click(cx, handle, "assistant-sheet", "assistant-sheet-cancel");
    cx.run_until_parked();
    assert!(!sheet_is_open(cx, &ws) && cx.update(|cx| ws.read(cx).is_empty_window()), "Cancel leaves the window as it was");
    assert_eq!(store.read().all().len(), 0, "and nothing was made");

    // Saved, the assistant's Thread is the one tab of the window.
    press_the_tile(cx, handle);
    type_in_sheet(cx, handle, &ws, "Ada");
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    cx.run_until_parked();
    frames(cx, handle);
    let kept = store.read();
    let ada = kept.active().find(|one| one.name == "Ada").expect("Ada is kept");
    assert!(!cx.update(|cx| ws.read(cx).is_empty_window()), "the window has a tab again");
    assert_eq!(counts(cx, &ws), (1, 1), "the Thread of the assistant is its one tab");
    assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(ada.id.clone()), "and the Thread in front is the assistant's own");
}
