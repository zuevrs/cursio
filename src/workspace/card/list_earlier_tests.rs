//! The last group of the list of tabs, `Earlier` (`build130_tab_list_one_list`, group 4): the Sessions section that shared the column with the
//! tabs is gone and the list is ONE list, which ends with the project's earlier sessions. Closed it is one row (the word); open it adds the five
//! newest sessions and `All sessions`, six rows more. A press on a session goes back to it as the panel's row does, a right press has the panel's
//! menu, and the keys walk on from the last tab into the rows. The panel at the left is not touched and stands beside the column.

use super::session_archive_tests::{described as panel_says, key, past, settle, ROOT};
use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext};

/// A session in a folder that is there: a press goes back to a session in the folder it was in, and one whose folder is gone is not opened.
fn session(id: &str, title: &str, minutes: u64) -> sessions::Past {
    let mut one = past(id, title, minutes);
    one.cwd = std::env::temp_dir();
    one
}

/// `count` sessions, the newest first as a read gives them. Each test says its own `tag`: the marks of a run are one file for the whole process.
pub(super) fn sessions_of(tag: &str, count: usize) -> Vec<sessions::Past> {
    (0..count).map(|n| session(&format!("{tag}-{n}"), &format!("Session {tag} {n}"), 5 * (n as u64 + 1))).collect()
}

/// A window of vertical tabs, three Terminals, whose project has the sessions `list`; no panel is open. The group is open or closed as it was
/// kept (`State::earlier_open`).
pub(super) fn column(cx: &mut TestAppContext, width: f32, open: bool, list: Vec<sessions::Past>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    column_and_panel(cx, width, open, false, list)
}

/// The same, with the Sessions panel open at the left of the panes as well when `panel` says so.
fn column_and_panel(cx: &mut TestAppContext, width: f32, open: bool, panel: bool, list: Vec<sessions::Past>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for pane in 1..=3u32 {
            tab_of(&mut ws, &[pane], &format!("shell {pane}"), window, cx);
        }
        ws.config.tabs = crate::config::TabsLayout::Vertical;
        ws.sidebar.width = Some(width);
        ws.sidebar.earlier_open = open;
        ws.files.sessions.open = panel;
        ws.files.following = ws.current_directory(cx);
        let root = PathBuf::from(ROOT);
        ws.files.tree = Some(files::Tree::far(root.clone()));
        ws.files.card.set_test_earlier(root, list);
        ws
    });
    cx.update_window(handle, |_, window, _| window.resize(gpui_kit::size(gpui_kit::px(1280.0), gpui_kit::px(800.0)))).expect("the window is open");
    (guard, handle, view)
}

/// The rows of the group that a frame draws, by their names: the word, the sessions, `All sessions`.
pub(super) fn rows(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    spots(cx, handle, "side-earlier-")
        .into_keys()
        .filter(|name| name == "side-earlier-head" || name.starts_with("side-earlier-row-") || name == "side-earlier-all")
        .collect()
}

pub(super) fn described(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).describe_earlier(cx))
}

fn right_press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    spots(cx, handle, "side-earlier-");
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Right, position, modifiers: Modifiers::default(), click_count: 1, first_mouse: false }),
            cx,
        );
        let _ = window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Right, position, modifiers: Modifiers::default(), click_count: 1 }),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn closed_the_group_is_one_row_and_open_it_adds_six_more(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, 240.0, false, sessions_of("six", 8));
    settle(cx, handle);
    // Closed: the word, and nothing under it.
    assert_eq!(rows(cx, handle), ["side-earlier-head"], "closed, the group is one row");
    assert!(described(cx, &view).contains("earlier: closed | 8 sessions | 1 rows"), "{}", described(cx, &view));
    // A press on the word opens it: the five newest sessions and `All sessions`, six rows more.
    click(cx, handle, "side-earlier-", "side-earlier-head");
    let open = rows(cx, handle);
    assert_eq!(open.len(), 1 + 6, "open, the group is the word and six rows: {open:?}");
    for name in ["side-earlier-head", "side-earlier-row-0", "side-earlier-row-1", "side-earlier-row-2", "side-earlier-row-3", "side-earlier-row-4", "side-earlier-all"] {
        assert!(open.iter().any(|row| row == name), "{name} is drawn: {open:?}");
    }
    assert!(!open.iter().any(|row| row == "side-earlier-row-5"), "five sessions and not a sixth: {open:?}");
    // They are in the order of the list, the newest first, and the last row stands under them.
    let text = described(cx, &view);
    assert!(text.contains("earlier: open | 8 sessions | 7 rows"), "{text}");
    assert!(text.find("Session six 0").unwrap() < text.find("Session six 4").unwrap(), "{text}");
    assert!(!text.contains("Session six 5"), "{text}");
    let at = spots(cx, handle, "side-earlier-");
    let (head, first, last, all) = (at["side-earlier-head"], at["side-earlier-row-0"], at["side-earlier-row-4"], at["side-earlier-all"]);
    assert!(first[1] >= head[1] + head[3] - 0.5, "the sessions are under the word: {head:?} {first:?}");
    assert!(all[1] >= last[1] + last[3] - 0.5, "`All sessions` is under the last session: {last:?} {all:?}");
    assert!((first[3] - crate::scale::row_height(crate::scale::Row::Tab)).abs() < 0.5, "a session is a row of a tab: {first:?}");
    // And a press on the word shuts it again.
    click(cx, handle, "side-earlier-", "side-earlier-head");
    assert_eq!(rows(cx, handle), ["side-earlier-head"]);
}

#[gpui_kit::test]
fn a_project_with_two_sessions_lists_both_and_the_last_row(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = column(cx, 240.0, true, sessions_of("few", 2));
    settle(cx, handle);
    assert_eq!(rows(cx, handle), ["side-earlier-all", "side-earlier-head", "side-earlier-row-0", "side-earlier-row-1"], "the two, and the last row");
}

#[gpui_kit::test]
fn the_earlier_group_lists_what_agents_said_before_the_panel_was_opened(cx: &mut TestAppContext) {
    // An agent that keeps no file of its own said of a session the last time it was asked (the answer is kept on disk), and no panel has been
    // open since: the group of the tab list shows it with the sessions that the files tell of, and asks nobody.
    let told = asked::Said { agent: String::new(), id: "told-1".to_string(), cwd: ROOT.to_string(), title: Some("Said by the agent".to_string()), at: Some(asked::unix_now() - 120) };
    let kept = asked::Cache { agent: "Kept agent".to_string(), root: ROOT.to_string(), machine: None, when: asked::unix_now(), sessions: vec![told] };
    asked::save(&crate::config::data_dir(), &kept).expect("the answer is kept");
    let (_guard, handle, view) = column(cx, 240.0, true, sessions_of("kept", 2));
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.candidates = vec![crate::agents::Agent {
                name: "Kept agent".to_string(),
                command: "\"$CURSIO_BIN\" acp --name \"Kept agent\" -- kept-agent".to_string(),
                listed: true,
                twin: None,
            }];
            ws.found = ["kept-agent".to_string()].into_iter().collect();
            // What an open panel heard is not here: no panel was open.
            ws.files.card.heard = None;
            cx.notify();
        })
    });
    // The first frame starts the read (`earlier_follow`, in the background), and what it finds is drawn in the frames after it.
    settle(cx, handle);
    cx.run_until_parked();
    settle(cx, handle);
    let text = described(cx, &view);
    assert!(text.contains("earlier: open | 3 sessions |"), "the two of the files and the one the agent said: {text}");
    assert!(text.contains("Said by the agent"), "{text}");
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.asking.len()), 0, "and no agent was asked for it");
}

#[gpui_kit::test]
fn a_project_with_no_session_has_no_group_not_even_the_word(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = column(cx, 240.0, true, Vec::new());
    settle(cx, handle);
    assert!(spots(cx, handle, "side-earlier").is_empty(), "no session, no group: not even the word");
}

#[gpui_kit::test]
fn the_group_is_the_last_thing_in_the_list_and_the_section_that_was_under_the_tabs_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = column(cx, 240.0, true, sessions_of("last", 3));
    settle(cx, handle);
    let at = spots(cx, handle, "side-");
    let last_tab = (0..3).map(|n| at[&format!("side-tab-{n}")]).next_back().unwrap();
    assert!(at["side-earlier-head"][1] >= last_tab[1] + last_tab[3] - 0.5, "the word is under the last tab: {last_tab:?} {:?}", at["side-earlier-head"]);
    for gone in ["side-sessions-head", "side-sessions-fold", "side-sessions-split", "session-filter"] {
        assert!(!at.contains_key(gone), "{gone} is not in the column any more: {:?}", at.keys().collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn a_press_on_a_session_goes_back_to_it_in_a_new_tab(cx: &mut TestAppContext) {
    let list = sessions_of("press", 3);
    let (_guard, handle, view) = column(cx, 240.0, true, list.clone());
    settle(cx, handle);
    let tabs = cx.update(|cx| view.read(cx).tabs.len());
    click(cx, handle, "side-earlier-", "side-earlier-row-1");
    let (now, typed) = cx.update(|cx| {
        let ws = view.read(cx);
        let pane = ws.tabs[ws.active].focused;
        (ws.tabs.len(), ws.panes[&pane].terminal.read(cx).initial_command().unwrap_or_default().to_string())
    });
    assert_eq!(now, tabs + 1, "a tab was opened for the session");
    // Mended to the new fact of fix419: a click on a session row opens the Thread (the screen is the menu's other line), so what the pane is given is the Thread's line, with the tools
    // that the settings give any Thread the window starts (`--tools panes`, `agents::with_chat_tools`) as the window puts them in.
    let thread = crate::agents::with_chat_tools(&sessions::Product::Claude.resume_as_chat(&list[1].id).unwrap(), crate::config::ChatTools::Panes);
    assert!(typed.contains(&thread), "it goes back to the second session, as a Thread: {typed}");
}

#[gpui_kit::test]
fn a_right_press_on_a_session_has_the_panels_menu_for_that_session(cx: &mut TestAppContext) {
    let list = sessions_of("menu", 3);
    let (_guard, handle, view) = column(cx, 240.0, true, list.clone());
    settle(cx, handle);
    right_press(cx, handle, "side-earlier-row-2");
    let menu = spots(cx, handle, "session-menu-");
    for line in ["session-menu-resume", "session-menu-rename", "session-menu-pin", "session-menu-hide"] {
        assert!(menu.contains_key(line), "{line} is in the menu: {:?}", menu.keys().collect::<Vec<_>>());
    }
    // A line of it is done to the session that was pressed: the pin goes to the third and it comes to the top of the group.
    click(cx, handle, "session-menu-", "session-menu-pin");
    assert!(cx.update(|cx| view.read(cx).files.card.marks.pinned(&key(&list[2]))), "the third session is pinned");
    assert!(described(cx, &view).contains("earlier 0: Claude Code | Session menu 2"), "and it is the first of the group: {}", described(cx, &view));
}

/// Mended to the new fact by `design26_sessions_door` s1 (A682; it was `all_sessions_opens_the_one_search_in_its_sessions_mode`): `All sessions` is the door to the
/// Sessions panel, it no longer opens the one search (⇧⌘S is that), and a press on it again, with the panel open, puts the keyboard in the panel's filter.
#[gpui_kit::test]
fn all_sessions_opens_the_sessions_panel_and_a_press_on_it_again_puts_the_keyboard_in_its_filter(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, 240.0, true, sessions_of("all", 8));
    settle(cx, handle);
    assert!(cx.update(|cx| view.read(cx).palette.is_none() && !view.read(cx).files.sessions.open));
    click(cx, handle, "side-earlier-", "side-earlier-all");
    settle(cx, handle);
    let first = cx.update(|cx| (view.read(cx).palette.is_some(), view.read(cx).files.sessions.open));
    assert_eq!(first, (false, true), "the door opens the Sessions panel and not the one search");
    let in_filter = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| view.read(cx).files.card.filter.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window))).expect("the window is open")
    };
    assert!(!in_filter(cx), "one press opens the panel and leaves the keyboard where it was");
    click(cx, handle, "side-earlier-", "side-earlier-all");
    settle(cx, handle);
    assert!(in_filter(cx), "a press on it again, with the panel open, puts the keyboard in the panel's filter");
}

#[gpui_kit::test]
fn the_group_is_kept_open_for_the_next_window_and_a_state_that_never_had_it_begins_closed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, 240.0, false, sessions_of("kept", 4));
    settle(cx, handle);
    let state = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).state(cx));
    assert!(!state(cx).earlier_open);
    assert!(!serde_json::to_string(&state(cx)).unwrap().contains("earlier_open"), "a closed group writes no key");
    click(cx, handle, "side-earlier-", "side-earlier-head");
    let kept = state(cx);
    assert!(kept.earlier_open, "the open group is in the state");
    let json = serde_json::to_string(&kept).unwrap();
    assert!(json.contains("\"earlier_open\":true"), "{json}");
    let back: crate::config::State = serde_json::from_str(&json).unwrap();
    assert!(back.earlier_open, "and it is read back");
    let old: crate::config::State = serde_json::from_str("{\"sidebar_split\":0.4,\"sessions_folded\":true}").unwrap();
    assert!(!old.earlier_open, "a state of the old section reads, and the group begins closed");
}

/// A key pressed where the keyboard is, and the frames after it.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keystroke: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keystroke, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The place in the group that the keys have picked (0 is the word), none while a tab is.
fn picked(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<usize> {
    cx.update(|cx| view.read(cx).areas.earlier())
}

/// Where the keyboard is: the stop of a row of the list of the tabs, or none (a pane has it).
fn stop(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<String> {
    cx.update_window(handle, |_, window, _| controls::stop_here(window)).expect("the window is open")
}

/// The keyboard goes from the pane to the list of the tabs (a Terminal keeps F6: its key is Alt-F6).
fn to_the_list(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    for _ in 0..4 {
        if stop(cx, handle).is_some_and(|name| name.starts_with("side-tab-")) {
            return;
        }
        press(cx, handle, "alt-f6");
    }
    panic!("the list of the tabs did not get the keyboard: {:?}", stop(cx, handle));
}

#[gpui_kit::test]
fn the_keys_walk_from_the_last_tab_into_the_group_and_return_opens_it_and_goes_back_to_a_session(cx: &mut TestAppContext) {
    let list = sessions_of("keys", 8);
    let (_guard, handle, view) = column(cx, 240.0, false, list.clone());
    settle(cx, handle);
    to_the_list(cx, handle, &view);
    assert_eq!(picked(cx, &view), None, "a tab has the keyboard, nothing of the group is picked yet");
    // End is the last stop of the whole walk: the word of the closed group, under the last tab.
    press(cx, handle, "end");
    assert_eq!(picked(cx, &view), Some(0));
    press(cx, handle, "up");
    assert_eq!(picked(cx, &view), None, "Up goes back to the last tab");
    press(cx, handle, "down");
    assert_eq!(picked(cx, &view), Some(0), "and Down to the word");
    // The one rule of the arrows (`controls::walk`): from the last place Down comes round to the first, which is a tab.
    press(cx, handle, "down");
    assert_eq!(picked(cx, &view), None, "a closed group has nothing under its word: Down comes round to the first tab");
    assert!(cx.update(|cx| view.read(cx).areas.pick().is_some()), "and that tab is the one picked");
    press(cx, handle, "end");
    assert_eq!(picked(cx, &view), Some(0), "End is the word again");
    // Return on the word opens the group, and the walk goes on into its rows.
    press(cx, handle, "enter");
    assert!(cx.update(|cx| view.read(cx).sidebar.earlier_open), "Return opened the group");
    assert_eq!(picked(cx, &view), Some(0), "the word is still picked");
    press(cx, handle, "down");
    press(cx, handle, "down");
    assert_eq!(picked(cx, &view), Some(2), "the second session");
    press(cx, handle, "end");
    assert_eq!(picked(cx, &view), Some(6), "End is `All sessions`");
    press(cx, handle, "up");
    press(cx, handle, "up");
    press(cx, handle, "up");
    assert_eq!(picked(cx, &view), Some(3));
    // Return on a session goes back to it.
    let tabs = cx.update(|cx| view.read(cx).tabs.len());
    press(cx, handle, "enter");
    let (now, typed) = cx.update(|cx| {
        let ws = view.read(cx);
        let pane = ws.tabs[ws.active].focused;
        (ws.tabs.len(), ws.panes[&pane].terminal.read(cx).initial_command().unwrap_or_default().to_string())
    });
    assert_eq!(now, tabs + 1, "a tab was opened");
    // Mended to the new fact of fix419: Return on a session row opens the Thread, as a click does (with the tools of a Thread that the window starts, as the click's test says).
    let thread = crate::agents::with_chat_tools(&sessions::Product::Claude.resume_as_chat(&list[2].id).unwrap(), crate::config::ChatTools::Panes);
    assert!(typed.contains(&thread), "for the third session, as a Thread: {typed}");
    assert_eq!(picked(cx, &view), None, "and the pick is let go");
}

#[gpui_kit::test]
fn return_on_all_sessions_opens_the_panel_and_escape_gives_the_keyboard_back_without_doing_anything(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, 240.0, true, sessions_of("esc", 8));
    settle(cx, handle);
    to_the_list(cx, handle, &view);
    press(cx, handle, "end");
    assert_eq!(picked(cx, &view), Some(6));
    let tabs = cx.update(|cx| view.read(cx).tabs.len());
    press(cx, handle, "escape");
    assert_eq!(picked(cx, &view), None, "Escape lets the pick go");
    assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), tabs, "and opened nothing");
    to_the_list(cx, handle, &view);
    press(cx, handle, "end");
    press(cx, handle, "enter");
    // Mended to the new fact by `design26_sessions_door` s1: `All sessions` opens the Sessions panel, no longer the one search.
    assert!(cx.update(|cx| view.read(cx).palette.is_none() && view.read(cx).files.sessions.open), "Return on `All sessions` opens the Sessions panel");
}

#[gpui_kit::test]
fn the_panel_at_the_left_stands_beside_the_column_and_lists_all_the_sessions(cx: &mut TestAppContext) {
    let list = sessions_of("panel", 8);
    let (_guard, handle, _view) = column_and_panel(cx, 240.0, true, true, list);
    settle(cx, handle);
    let at = spots(cx, handle, "");
    assert!(at.contains_key("side-earlier-head"), "the column keeps its group");
    let rows: Vec<&String> = at.keys().filter(|name| name.starts_with("session-earlier-")).collect();
    assert_eq!(rows.len(), 8, "the panel lists all eight: {rows:?}");
    let (column_box, panel_row) = (at["side-earlier-head"], at["session-earlier-0"]);
    assert!(panel_row[0] >= column_box[0] + column_box[2] - 0.5, "the panel stands to the right of the column: {column_box:?} {panel_row:?}");
}

/// A session that a pane of this window is in is the Running list's row and no earlier one (fix216, A596): the file of a Thread that has been quiet for
/// `sessions::LIVE` is listed as an earlier session of its own, and a press on that row started a second program on the same file. The group in the column
/// and the Sessions panel at the left both leave it out while the pane has not ended, and have it again when the pane has.
#[gpui_kit::test]
fn a_session_that_a_pane_is_in_is_no_earlier_row_until_the_pane_has_ended(cx: &mut TestAppContext) {
    let list = sessions_of("held", 3);
    let (_guard, handle, view) = column_and_panel(cx, 240.0, true, true, list.clone());
    settle(cx, handle);
    // Mended by `design26_sessions_door` s1 (A682): the group lists its sessions only while the panel is shut, so it is read with the panel put away and the panel with
    // it open (the two used to be read together, side by side).
    let panel_open = |cx: &mut TestAppContext, open: bool| {
        cx.update(|cx| view.update(cx, |ws, cx| { ws.files.sessions.open = open; cx.notify(); }));
        settle(cx, handle);
    };
    let says = |cx: &mut TestAppContext| {
        panel_open(cx, false);
        let column = described(cx, &view);
        panel_open(cx, true);
        (column, panel_says(cx, &view))
    };
    let (column, panel) = says(cx);
    assert!(column.contains("earlier: open | 3 sessions"), "{column}");
    assert!(column.contains("Session held 1") && panel.contains("Session held 1"), "{column}{panel}");

    // A Thread that was begun in this window and has been quiet since: the pane says which session it is in.
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&2].terminal.clone();
        let hello = crate::chat::Event::Hello { who: "Claude Code".into(), cwd: ROOT.into(), ready: true, session: Some(list[1].id.clone()) };
        terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Reset, hello], cx));
    });
    cx.run_until_parked();
    settle(cx, handle);
    let (column, panel) = says(cx);
    assert!(column.contains("earlier: open | 2 sessions"), "the group lists the two the pane is not in: {column}");
    assert!(!column.contains("Session held 1"), "{column}");
    assert!(panel.contains("sessions listed: 2 ") && !panel.contains("Session held 1"), "the panel's list is the same: {panel}");
    assert!(column.contains("Session held 0") && column.contains("Session held 2") && panel.contains("Session held 0") && panel.contains("Session held 2"));

    // The program of the pane is over: nothing is in the session, and its row is back.
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&2].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.exited = Some(0);
            cx.notify();
        });
    });
    cx.run_until_parked();
    settle(cx, handle);
    let (column, panel) = says(cx);
    assert!(column.contains("earlier: open | 3 sessions") && column.contains("Session held 1"), "{column}");
    assert!(panel.contains("sessions listed: 3 ") && panel.contains("Session held 1"), "{panel}");
}

/// `design26_sessions_door` s1 (his A668 and A682, shot10: the group and the Sessions panel listed the same five sessions side by side): the group is the
/// panel's DOOR, not a copy of it. With the panel open the sessions are in the panel and a session is never drawn twice on the screen, so the open group keeps
/// its word (with how many there are), `All sessions` and `Archived (N)`, and no session row.
#[gpui_kit::test]
fn with_the_panel_open_the_open_group_lists_no_session_and_its_word_says_how_many_there_are(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column_and_panel(cx, 240.0, true, true, sessions_of("door", 8));
    settle(cx, handle);
    assert_eq!(rows(cx, handle), ["side-earlier-all", "side-earlier-head"], "no session row in the group while the panel lists them");
    let at = spots(cx, handle, "");
    assert_eq!(at.keys().filter(|name| name.starts_with("session-earlier-")).count(), 8, "the panel lists all eight, once");
    assert!(at.contains_key("side-earlier-count"), "the word says how many there are: {:?}", at.keys().filter(|name| name.starts_with("side-earlier")).collect::<Vec<_>>());
    let text = described(cx, &view);
    assert!(text.contains("earlier: open | 8 sessions | 2 rows"), "the word and `All sessions`: {text}");
    assert!(!text.contains("earlier 0:"), "and the report lists no session of the group: {text}");

    // The panel is put away: the group lists its five again, and the count is not drawn (the rows say it).
    cx.update(|cx| view.update(cx, |ws, cx| { ws.files.sessions.open = false; cx.notify(); }));
    settle(cx, handle);
    assert_eq!(rows(cx, handle).len(), 1 + 5 + 1, "the word, five sessions and `All sessions`: {:?}", rows(cx, handle));
    assert!(!spots(cx, handle, "side-earlier-").contains_key("side-earlier-count"), "no count while the sessions are listed under the word");
}

/// The age that a session of the group says is read on the clock that the Sessions panel's rows read (`sessions::wall_now`), which a scripted run freezes, and
/// not on the real one: with the real clock the picture of a session pointed at (`golden_tabs_vertical_earlier_pointed`) said `2w` on the day it was drawn and
/// another age a week later, and the golden check failed on a picture that nobody had changed. A session three hours before the frozen noon says `3h`.
#[gpui_kit::test]
fn the_age_of_a_session_is_read_on_the_clock_of_the_sessions_panel(cx: &mut TestAppContext) {
    let noon = sessions::test_noon();
    let _wall = sessions::pin_wall_in_test(noon);
    let mut one = session("clock-0", "Session clock", 0);
    one.at = noon - Duration::from_secs(3 * 3600);
    let (_guard, handle, view) = column(cx, 240.0, true, vec![one]);
    settle(cx, handle);
    let text = described(cx, &view);
    assert!(text.contains("| Session clock | 3h\n"), "{text}");
}
