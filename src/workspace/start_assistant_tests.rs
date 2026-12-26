//! The way to a new assistant that is on the page of a new tab: a plain press on the `+` (in the strip, at the foot of the side list) opens the page of tiles, and the tile `New assistant…` is on
//! that page for anyone to see, with no menu, no search and no right press asked for. A press on it opens the sheet of the assistants over the page, which stays as it is; leaving the sheet changes
//! nothing; saving it opens the assistant's Thread with the model that was chosen, in the place of the page's tab. Where a new tab is a Terminal the plus is still a Terminal. A window test of GPUI's
//! test platform: the presses go through the real input path, the agent is a stand-in that the test says is on the path (`found_agents`), and no program is started.
//!
//! The second half is what the sheet does with the Project on that way: from the plus to the first reply of the Thread in both stacks of tabs, a Project that goes from the disk while the sheet is
//! open (each save is refused, nothing typed is lost, and the sheet is mended in the sheet or made again), and what the keys and the presses of the Project line and of `Use` leave chosen.

use super::assistants_tests::{counts, found_agents, project_folder, with};
use super::door_tests::{quiet_workspace, tab_of};
use super::plus_door_tests::{right_press, two_tabs};
use super::popover_kit::{arrived, click, drawn, spots, window};
use super::profile_tab::NoProgramsOnPath;
use super::*;
use crate::assistants::agent::Part;
use crate::assistants::record::{Scope, Seat};
use crate::assistants::sheet::{Fields, Reach};
use crate::assistants::store::Store;
use crate::config::{NewTabOpens, TabsLayout};
use crate::projects::Recents;
use crate::testkit::assistants::{place, store_at};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Keystroke, TestAppContext};
use std::path::PathBuf;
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

// What the sheet does with the Project, from the plus to the first reply and when a Project goes.

/// What a program of an agent tells its pane: the Thread shows what it said.
fn hear(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId, events: &[crate::chat::Event]) {
    let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(events, cx)));
    cx.run_until_parked();
}

fn seat_with(agent: &str, model: &str) -> Seat {
    Seat { agent: agent.to_string(), model: Some(model.to_string()) }
}

/// What the sheet holds now, where one is open.
fn sheet_fields(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<Fields> {
    ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().map(|sheet| sheet.fields.clone()))
}

/// What the last refused save said, where the sheet is open and one was.
fn sheet_fault(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<String> {
    ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().and_then(|sheet| sheet.fault.clone()))
}

/// `count` folders of their own that the window lists as its Projects, in the order that it lists them. The window is in none of them.
fn projects_listed(cx: &mut TestAppContext, ws: &Entity<Workspace>, tag: &str, count: usize) -> Vec<PathBuf> {
    // Keep each disk lookup isolated, but give each Project its own name. The shared helper calls every last component "project".
    let made: Vec<PathBuf> = (0..count).map(|n| {
        let folder = crate::testkit::scratch::fresh(tag).join(format!("project-{n}"));
        std::fs::create_dir_all(&folder).unwrap();
        crate::os_fs::canonical(folder).unwrap()
    }).collect();
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&made)));
    let listed = ws.read_with(cx, |ws, _| ws.known_projects());
    assert_eq!(listed.len(), count, "the window lists each of them: {listed:?}");
    listed
}

/// The Project at `at` of the list that the sheet shows, chosen as a hand chooses it: the line is pressed, and then the row.
fn pick_project(cx: &mut TestAppContext, handle: AnyWindowHandle, at: usize) {
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    click(cx, handle, "assistant-sheet", &format!("assistant-sheet-folder-{at}"));
}

/// The role typed, a model picked from the list for what it talks with and an id typed for what does its work: the rest of the sheet as a person fills it in. The name is typed before.
fn fill_in(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) {
    click(cx, handle, "assistant-sheet", "assistant-sheet-role");
    type_in_sheet(cx, handle, ws, "keeps my reviews short");
    click(cx, handle, "assistant-sheet", "assistant-sheet-more");
    click(cx, handle, "assistant-sheet", "assistant-sheet-model");
    click(cx, handle, "assistant-sheet", "assistant-sheet-model-row-1");
    // Another model for its work is a setting that a person switches on: the line is not there before.
    click(cx, handle, "assistant-sheet", "assistant-sheet-executor");
    click(cx, handle, "assistant-sheet", "assistant-sheet-works-model");
    type_in_sheet(cx, handle, ws, "my-gateway/x-1");
    press_key(cx, handle, "enter");
}

/// Seed after taking the window guard, since another window restores its own model list when it closes.
/// Claude lists two models, as a Thread of it said: the sheet asks no agent for a list.
fn claude_lists_two_models() {
    crate::small_jobs::seen("claude", vec![("opus".to_string(), "Opus 4.5".to_string()), ("sonnet".to_string(), "Sonnet 4.5".to_string())]);
}

/// The folders that the assistant `name` is allowed in, as the store keeps them.
fn allowed_in(store: &Store, name: &str) -> Vec<String> {
    let kept = store.read();
    kept.active().find(|one| one.name == name).map(|one| one.allowed.iter().map(|allowed| allowed.root.clone()).collect::<Vec<String>>()).unwrap_or_default()
}

fn text_of(folders: &[&PathBuf]) -> Vec<String> {
    folders.iter().map(|folder| folder.to_string_lossy().to_string()).collect()
}

#[gpui_kit::test]
fn a_new_assistant_from_the_plus_is_one_thread_tied_at_its_first_reply_with_both_models_kept(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        let (_guard, handle, ws, store) = here(cx, layout, NewTabOpens::Thread, &format!("reply-{layout:?}"));
        claude_lists_two_models();
        click(cx, handle, "", "new-tab");
        cx.run_until_parked();
        let made = counts(cx, &ws);

        // From the plus to Create & open: the model it talks with is picked from the list, the one that does its work is an id that no list has.
        press_the_tile(cx, handle);
        type_in_sheet(cx, handle, &ws, "Ada");
        fill_in(cx, handle, &ws);
        pick_project(cx, handle, 0);
        click(cx, handle, "assistant-sheet", "assistant-sheet-save");
        cx.run_until_parked();
        frames(cx, handle);

        let kept = store.read();
        assert_eq!(kept.active().count(), 1, "one assistant is made ({layout:?})");
        let ada = kept.active().find(|one| one.name == "Ada").expect("Ada is kept");
        let (id, root) = (ada.id.clone(), ada.allowed.first().map(|allowed| allowed.root.clone()).expect("allowed in the Project of the window"));
        assert!(matches!(ada.scope, Scope::Personal) && ada.bindings.is_empty(), "a personal one, with no conversation tied before its agent has named one ({layout:?})");
        assert_eq!(ada.talks, seat_with("claude", "opus"), "it talks with the model that was picked ({layout:?})");
        assert_eq!(ada.works, Some(seat_with("claude", "my-gateway/x-1")), "and the model for its work is the id that was typed ({layout:?})");
        assert_eq!(ada.role, "keeps my reviews short", "with the role that was typed ({layout:?})");

        // Its Thread took the place of the page, and the line that starts it names the model it talks with and not the one for its work.
        assert_eq!(counts(cx, &ws), made, "one tab and one pane, as the page had ({layout:?})");
        assert!(ws.read_with(cx, |ws, _| ws.panes.values().all(|held| !held.page)), "no page is left ({layout:?})");
        assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(id.clone()), "the Thread in front is the assistant's own ({layout:?})");
        let thread = front(cx, &ws);
        let line = line_of(cx, &ws, thread);
        assert!(line.contains("--model opus") && !line.contains("my-gateway"), "the Thread starts with the model it talks with ({layout:?}): {line}");

        // The first reply: the agent names its conversation, and the assistant is tied to it once.
        let session = format!("first-reply-{layout:?}");
        hear(cx, &ws, thread, &[crate::chat::Event::Reset, crate::chat::Event::Hello { who: "Claude Code".into(), cwd: root.clone(), ready: true, session: Some(session.clone()) }]);
        let kept = store.read();
        let ada = kept.get(&id).expect("Ada is kept");
        let tied: Vec<_> = ada.bindings.iter().filter(|binding| binding.is_active()).collect();
        assert_eq!(tied.len(), 1, "one tie ({layout:?}): {:?}", ada.bindings);
        assert!(tied[0].part == Part::Talks && tied[0].conversation.as_deref() == Some(session.as_str()), "of what it talks with, to the conversation that the agent named ({layout:?})");
        assert_eq!((ada.talks.clone(), ada.works.clone()), (seat_with("claude", "opus"), Some(seat_with("claude", "my-gateway/x-1"))), "both models are as they were chosen ({layout:?})");
        assert_eq!(kept.active().count(), 1, "still one assistant ({layout:?})");

        // A press on it, twice, goes back and forth: it begins no second Thread.
        for _ in 0..2 {
            with(cx, handle, &ws, |ws, window, cx| ws.talk_to_assistant(id.as_str(), window, cx));
            assert_eq!(counts(cx, &ws), made, "a press on the assistant begins no second Thread ({layout:?})");
        }

        // Changed with nothing changed: the sheet shows both models as they were saved, and saving it keeps them and the tie.
        with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(id.clone()), window, cx));
        let held = sheet_fields(cx, &ws).expect("the sheet of a change is open");
        assert_eq!(
            (held.name.as_str(), held.agent.as_str(), held.model.as_str(), held.works_model.as_str()),
            ("Ada", "claude", "opus", "my-gateway/x-1"),
            "the sheet shows both models as they were saved ({layout:?})"
        );
        assert_eq!((held.reach, held.folders.clone()), (Reach::Personal, vec![PathBuf::from(&root)]), "and whose it is, and where ({layout:?})");
        with(cx, handle, &ws, |ws, window, cx| ws.save_assistant_sheet(window, cx));
        assert!(!sheet_is_open(cx, &ws), "saving with nothing changed goes through ({layout:?})");
        let kept = store.read();
        let ada = kept.get(&id).expect("Ada is kept");
        assert_eq!((ada.talks.clone(), ada.works.clone()), (seat_with("claude", "opus"), Some(seat_with("claude", "my-gateway/x-1"))), "both models are kept ({layout:?})");
        assert_eq!(ada.bindings.iter().filter(|binding| binding.is_active()).count(), 1, "and so is the tie to its conversation ({layout:?})");
        assert_eq!((kept.active().count(), counts(cx, &ws)), (1, made), "with one assistant and one Thread ({layout:?})");
    }
}

/// How a person mends a sheet whose Project is gone.
#[derive(Clone, Copy, Debug)]
enum Mend {
    /// The other Project is chosen in the same sheet.
    ChooseAnother,
    /// The folder is made again and the same sheet is saved.
    FolderBack,
    /// The sheet is left and the tile is pressed again.
    LeaveAndReopen,
}

#[gpui_kit::test]
fn a_project_that_goes_while_the_sheet_is_open_refuses_each_save_and_loses_no_word_until_it_is_mended(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        for mend in [Mend::ChooseAnother, Mend::FolderBack, Mend::LeaveAndReopen] {
            let tag = format!("gone-{layout:?}-{mend:?}");
            let said = format!("({layout:?}, {mend:?})");
            let (_guard, handle, ws, store) = here(cx, layout, NewTabOpens::Thread, &tag);
            claude_lists_two_models();
            let projects = projects_listed(cx, &ws, &tag, 2);
            let (gone, other) = (projects[0].clone(), projects[1].clone());
            click(cx, handle, "", "new-tab");
            cx.run_until_parked();
            let (made, page) = (counts(cx, &ws), front(cx, &ws));

            // Everything is typed and chosen, and the first Project among it.
            press_the_tile(cx, handle);
            assert_eq!(sheet_fields(cx, &ws).map(|fields| fields.folders), Some(Vec::new()), "the window is in neither Project, so none is chosen for the person {said}");
            type_in_sheet(cx, handle, &ws, "Ada");
            fill_in(cx, handle, &ws);
            pick_project(cx, handle, 0);
            let typed = sheet_fields(cx, &ws).expect("the sheet is open");
            assert_eq!(
                (typed.name.as_str(), typed.role.as_str(), typed.model.as_str(), typed.works_model.as_str(), typed.folders.clone()),
                ("Ada", "keeps my reviews short", "opus", "my-gateway/x-1", vec![gone.clone()]),
                "the sheet holds what was typed and chosen {said}"
            );

            // The Project goes from the disk while the sheet is open: each save is refused the same way, and nothing is made, opened or lost.
            std::fs::remove_dir_all(&gone).expect("the folder goes");
            for attempt in 1..=3 {
                click(cx, handle, "assistant-sheet", "assistant-sheet-save");
                assert!(sheet_is_open(cx, &ws), "a refused save leaves the sheet open, try {attempt} {said}");
                assert_eq!(sheet_fields(cx, &ws).as_ref(), Some(&typed), "every word and every choice is kept, try {attempt} {said}");
                assert!(sheet_fault(cx, &ws).is_some(), "the refusal is said, try {attempt} {said}");
                assert_eq!(store.read().all().len(), 0, "a refused save makes nothing, try {attempt} {said}");
                assert_eq!((counts(cx, &ws), front(cx, &ws), front_kind(cx, &ws)), (made, page, (true, true)), "no Thread opens and the page stays in front, try {attempt} {said}");
            }

            let wanted = match mend {
                Mend::ChooseAnother => {
                    pick_project(cx, handle, 1);
                    assert!(sheet_fault(cx, &ws).is_none(), "choosing the other Project takes the refusal away {said}");
                    assert_eq!(sheet_fields(cx, &ws), Some(Fields { folders: vec![other.clone()], ..typed.clone() }), "only the Project changed: every word stayed {said}");
                    &other
                }
                Mend::FolderBack => {
                    std::fs::create_dir_all(&gone).expect("the folder is back");
                    &gone
                }
                Mend::LeaveAndReopen => {
                    press_key(cx, handle, "escape");
                    assert!(!sheet_is_open(cx, &ws), "Esc leaves the sheet {said}");
                    assert_eq!(store.read().all().len(), 0, "and nothing was made {said}");
                    assert_eq!((counts(cx, &ws), front(cx, &ws), front_kind(cx, &ws)), (made, page, (true, true)), "the tabs and the page are as they were {said}");
                    press_the_tile(cx, handle);
                    let fresh = sheet_fields(cx, &ws).expect("a sheet is open");
                    assert!(fresh.name.is_empty() && fresh.role.is_empty() && sheet_fault(cx, &ws).is_none(), "a sheet that was left is given up: the new one starts empty and without a refusal {said}");
                    type_in_sheet(cx, handle, &ws, "Ada");
                    fill_in(cx, handle, &ws);
                    // The Project that is gone may be listed still, or not: the other one is chosen where it is not already.
                    if fresh.folders != vec![other.clone()] {
                        let listed = ws.read_with(cx, |ws, _| ws.known_projects());
                        pick_project(cx, handle, listed.iter().position(|folder| *folder == other).expect("the other Project is listed"));
                    }
                    &other
                }
            };

            // One save that goes through: one assistant, in the Project that was meant and in no other, with every word, and one Thread in the place of the page.
            click(cx, handle, "assistant-sheet", "assistant-sheet-save");
            cx.run_until_parked();
            frames(cx, handle);
            assert!(!sheet_is_open(cx, &ws), "the sheet is gone {said}");
            let kept = store.read();
            assert_eq!(kept.active().count(), 1, "one assistant, however many saves were refused {said}");
            let ada = kept.active().find(|one| one.name == "Ada").expect("Ada is kept");
            assert_eq!(allowed_in(&store, "Ada"), text_of(&[wanted]), "allowed in the Project that was meant and in no other {said}");
            assert!(matches!(ada.scope, Scope::Personal) && ada.role == "keeps my reviews short", "of the kind and with the role that were typed {said}");
            assert_eq!((ada.talks.clone(), ada.works.clone()), (seat_with("claude", "opus"), Some(seat_with("claude", "my-gateway/x-1"))), "with both models {said}");
            assert_eq!(counts(cx, &ws), made, "one Thread, in the place of the page {said}");
            assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(ada.id.clone()), "and it is the assistant's own {said}");
            let thread = front(cx, &ws);
            assert_eq!(cx.update(|cx| ws.read(cx).panes[&thread].terminal.read(cx).cwd.clone()), Some(wanted.clone()), "it opened in the Project that was meant {said}");
        }
    }
}

// A defect that was seen in the window and that this test pins: the first Down on the Project line, with none chosen, went past the first Project and chose the second. Now `No Project` stands at the
// top of the list of a personal assistant, so the arrows walk the rows as they are drawn: Down from none is the first Project, and Up from the first is none again.
#[gpui_kit::test]
fn the_arrows_on_the_project_line_walk_the_rows_as_they_are_listed_with_no_project_at_the_top(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, ws, _store) = here(cx, TabsLayout::Horizontal, NewTabOpens::Thread, "arrow-none");
    let projects = projects_listed(cx, &ws, "arrow-none", 3);
    click(cx, handle, "", "new-tab");
    cx.run_until_parked();
    press_the_tile(cx, handle);
    let chosen = |cx: &mut TestAppContext| sheet_fields(cx, &ws).map(|fields| fields.folders);
    assert_eq!(chosen(cx), Some(Vec::new()), "the window is in none of its Projects, so none is chosen yet");

    // The line is pressed and the keys are on it: Down chooses the first Project, and not the second, and the arrows walk from there.
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    press_key(cx, handle, "down");
    assert_eq!(chosen(cx), Some(vec![projects[0].clone()]), "the first Down chooses the first Project");
    for (key, at) in [("down", 1), ("down", 2), ("down", 2), ("up", 1), ("up", 0)] {
        press_key(cx, handle, key);
        assert_eq!(chosen(cx), Some(vec![projects[at].clone()]), "{key} leaves the Project at {at} chosen");
    }
    // Up from the first Project is no Project, the top of the list; one more Up stays there, and Down comes back to the first.
    for (key, want) in [("up", None), ("up", None), ("down", Some(0))] {
        press_key(cx, handle, key);
        assert_eq!(chosen(cx), Some(want.map(|at: usize| projects[at].clone()).into_iter().collect()), "{key} on the top of the list");
    }

    // Up where none is chosen stays on none: it is the top of the list, and no Project is chosen for the person by a key that went up.
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));
    press_the_tile(cx, handle);
    assert_eq!(chosen(cx), Some(Vec::new()), "a sheet that is opened again has none chosen");
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    press_key(cx, handle, "up");
    assert_eq!(chosen(cx), Some(Vec::new()), "the first Up leaves none chosen");
}

#[gpui_kit::test]
fn the_arrows_on_the_project_line_move_from_the_explicitly_chosen_project(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, ws, _store) = here(cx, TabsLayout::Vertical, NewTabOpens::Thread, "arrow-in");
    let projects = projects_listed(cx, &ws, "arrow-in", 3);
    click(cx, handle, "", "new-tab");
    cx.run_until_parked();
    // The page of the new tab is in the third Project, as a new tab is where the person was.
    let page = front(cx, &ws);
    let terminal = cx.update(|cx| ws.read(cx).panes[&page].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(projects[2].clone())));
    press_the_tile(cx, handle);
    let chosen = |cx: &mut TestAppContext| sheet_fields(cx, &ws).map(|fields| fields.folders);
    assert_eq!(chosen(cx), Some(Vec::new()));
    pick_project(cx, handle, 2);
    assert_eq!(chosen(cx), Some(vec![projects[2].clone()]));

    // The arrows walk from that Project, not from the top of the list.
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    for (key, at) in [("down", 2), ("up", 1), ("up", 0), ("down", 1), ("down", 2)] {
        press_key(cx, handle, key);
        assert_eq!(chosen(cx), Some(vec![projects[at].clone()]), "{key} leaves the Project at {at} chosen");
    }
}

#[gpui_kit::test]
fn a_personal_assistant_and_a_projects_own_keep_the_project_that_was_chosen_through_every_change_of_the_choice(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, ws, store) = here(cx, TabsLayout::Horizontal, NewTabOpens::Thread, "reach");
    let projects = projects_listed(cx, &ws, "reach", 3);

    // A personal assistant is allowed in the Project that was picked last, and in none of the ones that were picked before it.
    click(cx, handle, "", "new-tab");
    cx.run_until_parked();
    press_the_tile(cx, handle);
    type_in_sheet(cx, handle, &ws, "Kit");
    pick_project(cx, handle, 2);
    pick_project(cx, handle, 1);
    let held = sheet_fields(cx, &ws).expect("the sheet is open");
    assert_eq!((held.name.as_str(), held.reach, held.folders.clone()), ("Kit", Reach::Personal, vec![projects[1].clone()]), "the second pick replaces the first and leaves the name and the kind");
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    cx.run_until_parked();
    let kept = store.read();
    assert!(kept.active().find(|one| one.name == "Kit").is_some_and(|one| matches!(one.scope, Scope::Personal)), "a personal assistant");
    assert_eq!(allowed_in(&store, "Kit"), text_of(&[&projects[1]]), "allowed in the Project that was picked last, and in no other");

    // One Project's own: the choice of the kind keeps the Project that was picked, and the Project that is picked after it is the one, whatever stood before.
    click(cx, handle, "", "new-tab");
    cx.run_until_parked();
    press_the_tile(cx, handle);
    type_in_sheet(cx, handle, &ws, "Wren");
    click(cx, handle, "assistant-sheet", "assistant-sheet-more");
    click(cx, handle, "assistant-sheet", "assistant-sheet-project");
    // Opening Kit may have moved its folder to the top of Recents. Click the original Projects by their current positions.
    let now = ws.read_with(cx, |ws, _| ws.known_projects());
    let row = |wanted: usize| now.iter().position(|path| path == &projects[wanted]).expect("the Project is still offered");
    pick_project(cx, handle, row(0));
    let held = sheet_fields(cx, &ws).expect("the sheet is open");
    assert_eq!((held.reach, held.folders.clone()), (Reach::Project, vec![projects[0].clone()]), "one Project is chosen for a Project's own");
    click(cx, handle, "assistant-sheet", "assistant-sheet-personal");
    let held = sheet_fields(cx, &ws).expect("the sheet is open");
    assert_eq!((held.reach, held.folders.clone()), (Reach::Personal, vec![projects[0].clone()]), "the Project stays through the change of the kind");
    click(cx, handle, "assistant-sheet", "assistant-sheet-project");
    pick_project(cx, handle, row(2));
    let held = sheet_fields(cx, &ws).expect("the sheet is open");
    assert_eq!((held.name.as_str(), held.reach, held.folders.clone()), ("Wren", Reach::Project, vec![projects[2].clone()]), "a Project's own has one Project: the pick replaces it");
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    cx.run_until_parked();
    let kept = store.read();
    let wren = kept.active().find(|one| one.name == "Wren").expect("Wren is kept");
    assert!(matches!(&wren.scope, Scope::Project { project } if wren.allowed.len() == 1 && *project == wren.allowed[0].project), "a Project's own, of the one Project that it is allowed in");
    assert_eq!(allowed_in(&store, "Wren"), text_of(&[&projects[2]]), "in the Project that was picked last");
    assert_eq!(kept.active().count(), 2, "two assistants, one of each kind");
}

// What the lines and lists of the sheet do: closing a list of ticks, no Project, a folder from the system dialog and another agent for the work.
mod lists;

#[gpui_kit::test]
fn examples_change_only_the_unedited_parts_of_a_draft_and_escape_discards_it(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, ws, store) = here(cx, TabsLayout::Horizontal, NewTabOpens::Thread, "example-edits");
    click(cx, handle, "", "new-tab");
    cx.run_until_parked();
    press_the_tile(cx, handle);
    type_in_sheet(cx, handle, &ws, "Ada");
    let before = sheet_fields(cx, &ws).unwrap();
    // The compact form puts examples after the role, before the agent.
    press_key(cx, handle, "tab");
    press_key(cx, handle, "tab");
    press_key(cx, handle, "enter");
    let mut expected = before.clone();
    let first = sheet_fields(cx, &ws).unwrap();
    assert!(!first.role.is_empty() && !first.conversation_rules.is_empty());
    assert_eq!(first.name, before.name);
    assert!(!drawn(cx, handle, "assistant-sheet-rules").is_empty());
    type_in_sheet(cx, handle, &ws, " privately");
    expected.role = sheet_fields(cx, &ws).unwrap().role;
    assert_ne!(expected.role, first.role);
    click(cx, handle, "assistant-sheet", "assistant-example-plan");
    cx.run_until_parked();
    let next = sheet_fields(cx, &ws).unwrap();
    assert_ne!(first.conversation_rules, next.conversation_rules);
    click(cx, handle, "assistant-sheet", "assistant-example-clear");
    cx.run_until_parked();
    assert_eq!(sheet_fields(cx, &ws), Some(expected));
    press_key(cx, handle, "escape");
    assert!(!sheet_is_open(cx, &ws));
    assert!(store.read().all().is_empty());
    press_the_tile(cx, handle);
    assert_eq!(sheet_fields(cx, &ws), Some(Fields { name: String::new(), ..before }));
}

#[gpui_kit::test]
fn home_keeps_the_launch_with_its_original_agent_and_folder(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, ws, store) = here(cx, TabsLayout::Horizontal, NewTabOpens::Thread, "home-agent");
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[])));
    click(cx, handle, "", "new-tab");
    cx.run_until_parked();
    press_the_tile(cx, handle);
    type_in_sheet(cx, handle, &ws, "Mira");
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    cx.run_until_parked();
    let pane = front(cx, &ws);
    let id = store.read().active().find(|one| one.name == "Mira").unwrap().id.clone();
    let folder = store.read().get(&id).unwrap().allowed[0].root.clone();
    assert!(crate::assistants::store::is_home(&folder));
    let before = counts(cx, &ws);
    for agent in ["codex", "claude"] {
        let seen = store.read().get(&id).unwrap().revision;
        let edit = crate::assistants::lifecycle::Edit { talks: Some(crate::testkit::assistants::seat(agent)), ..Default::default() };
        store.edit(&id, seen, edit).unwrap();
        ws.read_with(cx, |ws, cx| {
            let owner = ws.assistant_of_pane(pane, &store.read(), cx);
            assert_eq!(owner, (agent == "claude").then(|| id.clone()));
            assert_eq!(ws.panes[&pane].terminal.read(cx).cwd.as_deref(), Some(std::path::Path::new(&folder)));
        });
    }
    assert_eq!(counts(cx, &ws), before);
    assert!(store.read().get(&id).unwrap().bindings.is_empty());
}
