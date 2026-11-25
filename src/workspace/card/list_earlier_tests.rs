//! The last group of the list of tabs, `Earlier` (`build130_tab_list_one_list`, group 4; `build297_sessions_in_the_list`, his A857, the study `research95`, R3): the list is ONE
//! list, and its last group is where the Sessions open. Closed it is one row (the word and how many sessions there are); open it is the BODY of the sessions in place, the
//! filter and its funnel (the two places and the switch `Show archived` are the funnel's, `design61_sessions_one_column`, his A904, way C: no row `All folders` and no
//! `Archived (N)`), the rows and `Show N more`, and the list scrolls as one. No panel stands at the left of the panes in any layout (his A1089a, `pack_retire_left_sessions_panel_1124`):
//! a list that is put away has its drawer with the group open, and a layout that has no list (the strip, a window too narrow for one) has the same body as a card that hangs from the
//! clock of the strip's bar (`sessions_door.rs`). What way C adds is pinned in `session_group_tests`.

use super::session_archive_tests::{described as panel_says, key, past, settle, ROOT};
use super::*;
use crate::config::TabsLayout;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, drawn, spots};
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

/// A window of `tabs` Terminals laid out as `layout` says, whose project has the sessions `list`, with the Sessions flag as `open` says and no panel asked for by hand.
pub(super) fn window_of(cx: &mut TestAppContext, layout: TabsLayout, open: bool, tabs: u32, list: Vec<sessions::Past>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window_at(cx, 1280.0, layout, open, tabs, list)
}

/// The same in a window `width` points wide, opened at that width (a window that is resized under `sidebar::WINDOW_LEAST` after it is open keeps the least of its platform).
pub(super) fn window_at(cx: &mut TestAppContext, width: f32, layout: TabsLayout, open: bool, tabs: u32, list: Vec<sessions::Past>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(800.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                crate::app::bind_keys(cx);
                let mut ws = quiet_workspace(window, cx);
                for pane in 1..=tabs {
                    tab_of(&mut ws, &[pane], &format!("shell {pane}"), window, cx);
                }
                ws.config.tabs = layout;
                ws.sidebar.width = Some(240.0);
                ws.files.sessions.open = open;
                ws.files.following = ws.current_directory(cx);
                let root = PathBuf::from(ROOT);
                ws.files.tree = Some(files::Tree::far(root.clone()));
                ws.files.card.set_test_earlier(root, list);
                ws
            })
        })
        .expect("a window")
    });
    (guard, handle, view)
}

/// A window of vertical tabs, three Terminals, whose project has the sessions `list`; the group is open or shut as `open` says.
pub(super) fn column(cx: &mut TestAppContext, open: bool, list: Vec<sessions::Past>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window_of(cx, TabsLayout::Vertical, open, 3, list)
}

/// The rows of the group that a frame draws, by their names: the word and the sessions of its body.
pub(super) fn rows(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    let mut seen: Vec<String> = spots(cx, handle, "")
        .into_keys()
        .filter(|name| name == "side-earlier-head" || (name.starts_with("session-earlier-") && name["session-earlier-".len()..].chars().all(|letter| letter.is_ascii_digit())))
        .collect();
    seen.sort_by_key(|name| (name != "side-earlier-head", name.len(), name.clone()));
    seen
}

/// What the group says of itself as text (`describe_earlier`).
pub(super) fn described(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).describe_earlier(cx))
}

/// The Sessions flag, the one that the word, the key and the panel's button turn.
pub(super) fn sessions_open(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).files.sessions.open)
}

fn right_press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    spots(cx, handle, "session-");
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

/// A key pressed where the keyboard is, and the frames after it.
pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keystroke: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keystroke, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Where the keyboard is: the stop of a row of the list of the tabs, the sessions' list, or none (a pane has it, or the filter's field).
pub(super) fn stop(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<String> {
    cx.update_window(handle, |_, window, _| controls::stop_here(window)).expect("the window is open")
}

/// The keyboard is in the pane in front, where a person's hands are while they work.
pub(super) fn keyboard_in_the_pane(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// How far the list of the tabs is scrolled, in points down (0 at the top).
pub(super) fn scrolled(cx: &mut TestAppContext, view: &Entity<Workspace>) -> f32 {
    view.read_with(cx, |ws, _| -f32::from(ws.sidebar.scroll.offset().y))
}

/// The window of the list that the eye sees, as the box of its scroll area `[x, y, w, h]`: the `side-list` probe is the CONTENT, which moves with the scroll and is as tall as the
/// tabs and the group together, so what is in sight is measured against this.
fn seen(cx: &mut TestAppContext, view: &Entity<Workspace>) -> [f32; 4] {
    view.read_with(cx, |ws, _| {
        let bounds = ws.sidebar.scroll.bounds();
        [f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height)]
    })
}

/// The box of what a frame drew by this name.
pub(super) fn at(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> [f32; 4] {
    *spots(cx, handle, "").get(name).unwrap_or_else(|| panic!("{name} is not drawn"))
}

#[gpui_kit::test]
fn shut_the_group_is_one_row_and_a_press_on_the_word_opens_the_sessions_in_place(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, false, sessions_of("place", 8));
    settle(cx, handle);
    // Shut: the word, and nothing under it.
    assert_eq!(rows(cx, handle), ["side-earlier-head"], "shut, the group is one row");
    assert!(described(cx, &view).contains("earlier: closed | 8 sessions | 0 archived | 1 rows"), "{}", described(cx, &view));
    // A press on the word opens the body of the Sessions panel under it, in the column of the list.
    click(cx, handle, "side-earlier-", "side-earlier-head");
    settle(cx, handle);
    assert!(sessions_open(cx, &view), "the one flag of the Sessions is on");
    let all = spots(cx, handle, "");
    let (side, head, body) = (all["side-list"], all["side-earlier-head"], all["side-earlier-body"]);
    assert!(body[1] >= head[1] + head[3] - 0.5, "the body is under the word: {head:?} {body:?}");
    assert!(body[0] >= side[0] - 0.5 && body[0] + body[2] <= side[0] + side[2] + 0.5, "and inside the column of the list: {side:?} {body:?}");
    let drawn = rows(cx, handle);
    assert_eq!(drawn.len(), 1 + 8, "the word and the eight sessions: {drawn:?}");
    let (first, last) = (all["session-earlier-0"], all["session-earlier-7"]);
    assert!(first[1] >= body[1] && last[1] + last[3] <= body[1] + body[3] + 0.5, "the rows are in the body: {body:?} {first:?} {last:?}");
    assert!(first[0] >= side[0] && last[0] + last[2] <= side[0] + side[2] + 0.5, "and in the column, not at the left of it: {side:?} {first:?}");
    // The panel's own head (the project and its cross) is not drawn: no card stands beside the panes for the sessions. MENDED to the new fact (his A1028, rule 8): the head ends in `sessions-close`
    // where the plus (`session-new`) stood.
    assert!(!all.contains_key("sessions-project") && !all.contains_key("sessions-close"), "no panel at the left: {:?}", all.keys().collect::<Vec<_>>());
    let panels = view.read_with(cx, |ws, _| ws.describe_panels());
    assert!(panels.contains("sessions in the list"), "{panels}");
    assert!(described(cx, &view).contains("earlier: open | 8 sessions"), "{}", described(cx, &view));
    // And a press on the word shuts it again, and the Sessions flag with it.
    click(cx, handle, "side-earlier-", "side-earlier-head");
    settle(cx, handle);
    assert_eq!(rows(cx, handle), ["side-earlier-head"]);
    assert!(!sessions_open(cx, &view));
}

/// The body is the panel's own (`earlier_section` and `sessions_head`, not a copy): the filter, the funnel that says which folders the list is of, and the rows with their
/// age. Mended to the new fact of `design61_sessions_one_column` (his A904, way C): the row `All folders` that stood under the last session is gone, and the two places are
/// the lines of the funnel, as they are in the panel: a press on the line of all folders makes the list of every folder, and the line of the project brings it back.
#[gpui_kit::test]
fn the_body_has_the_filter_the_funnel_and_the_rows_of_the_panel_and_the_places_are_the_funnels(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, true, sessions_of("body", 5));
    settle(cx, handle);
    let all = spots(cx, handle, "");
    let (body, filter, funnel, first) = (all["side-earlier-body"], all["session-filter"], all["sessions-filter"], all["session-earlier-0"]);
    assert!(filter[1] < first[1] && funnel[1] < first[1], "the filter and its funnel are over the rows: {filter:?} {funnel:?} {first:?}");
    assert!(filter[1] >= body[1] && funnel[0] + funnel[2] <= body[0] + body[2] + 0.5, "inside the body: {body:?} {filter:?} {funnel:?}");
    assert!(!all.contains_key("session-scope"), "no row of the other place stands under the sessions any more: {:?}", all.keys().collect::<Vec<_>>());
    assert!(!view.read_with(cx, |ws, _| ws.session_all()), "the list is of this project");
    click(cx, handle, "session", "sessions-filter");
    let names = drawn(cx, handle, "session-scope-");
    assert_eq!(names, ["session-scope-all", "session-scope-project"], "the funnel holds the two places");
    click(cx, handle, "session", "session-scope-all");
    settle(cx, handle);
    assert!(view.read_with(cx, |ws, _| ws.session_all()), "the line of all folders makes the list of every folder");
    click(cx, handle, "session", "sessions-filter");
    click(cx, handle, "session", "session-scope-project");
    settle(cx, handle);
    assert!(!view.read_with(cx, |ws, _| ws.session_all()), "and the line of the project brings it back");
}

#[gpui_kit::test]
fn a_project_with_two_sessions_lists_both_in_the_body(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = column(cx, true, sessions_of("few", 2));
    settle(cx, handle);
    assert_eq!(rows(cx, handle), ["side-earlier-head", "session-earlier-0", "session-earlier-1"], "the word and the two");
}

#[gpui_kit::test]
fn the_earlier_group_counts_what_agents_said_before_the_sessions_were_opened(cx: &mut TestAppContext) {
    // An agent that keeps no file of its own said of a session the last time it was asked (the answer is kept on disk), and nothing was open since: the shut group counts it
    // with the sessions that the files tell of, and asks nobody.
    let told = asked::Said { agent: String::new(), id: "told-1".to_string(), cwd: ROOT.to_string(), title: Some("Said by the agent".to_string()), at: Some(asked::unix_now() - 120) };
    let kept = asked::Cache { agent: "Kept agent".to_string(), root: ROOT.to_string(), machine: None, when: asked::unix_now(), sessions: vec![told] };
    asked::save(&crate::config::data_dir(), &kept).expect("the answer is kept");
    let (_guard, handle, view) = column(cx, false, sessions_of("kept", 2));
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.candidates = vec![crate::agents::Agent {
                name: "Kept agent".to_string(),
                command: "\"$CURSIO_BIN\" acp --name \"Kept agent\" -- kept-agent".to_string(),
                listed: true,
                twin: None,
            }];
            ws.found = ["kept-agent".to_string()].into_iter().collect();
            // What an open panel heard is not here: nothing was open.
            ws.files.card.heard = None;
            cx.notify();
        })
    });
    // The first frame starts the read (`earlier_follow`, in the background), and what it finds is drawn in the frames after it.
    settle(cx, handle);
    cx.run_until_parked();
    settle(cx, handle);
    let text = described(cx, &view);
    assert!(text.contains("earlier: closed | 3 sessions |"), "the two of the files and the one the agent said: {text}");
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.asking.len()), 0, "and no agent was asked for it");
    // Open, the body lists the one that was said among the others.
    click(cx, handle, "side-earlier-", "side-earlier-head");
    settle(cx, handle);
    assert!(panel_says(cx, &view).contains("Said by the agent"), "{}", panel_says(cx, &view));
}

#[gpui_kit::test]
fn a_project_with_no_session_has_no_group_while_shut_and_an_open_group_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, false, Vec::new());
    settle(cx, handle);
    assert!(spots(cx, handle, "side-earlier").is_empty(), "no session, no group: not even the word");
    // A key opens it all the same (the Sessions flag is one for every layout), and the body says there is none.
    cx.update(|cx| view.update(cx, |ws, cx| { ws.files.sessions.open = true; cx.notify(); }));
    settle(cx, handle);
    let all = spots(cx, handle, "");
    assert!(all.contains_key("side-earlier-head") && all.contains_key("side-earlier-body"), "open, the group is there to say it: {:?}", all.keys().collect::<Vec<_>>());
    assert!(all.contains_key("state-sessions-empty"), "and it says that there is none: {:?}", all.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_group_is_the_last_thing_in_the_list_and_the_section_that_was_under_the_tabs_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = column(cx, true, sessions_of("last", 3));
    settle(cx, handle);
    let all = spots(cx, handle, "side-");
    let last_tab = (0..3).map(|n| all[&format!("side-tab-{n}")]).next_back().unwrap();
    assert!(all["side-earlier-head"][1] >= last_tab[1] + last_tab[3] - 0.5, "the word is under the last tab: {last_tab:?} {:?}", all["side-earlier-head"]);
    for gone in ["side-sessions-head", "side-sessions-fold", "side-sessions-split"] {
        assert!(!all.contains_key(gone), "{gone} is not in the column any more: {:?}", all.keys().collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn a_press_on_a_session_goes_back_to_it_in_a_new_tab(cx: &mut TestAppContext) {
    let list = sessions_of("press", 3);
    let (_guard, handle, view) = column(cx, true, list.clone());
    settle(cx, handle);
    let tabs = cx.update(|cx| view.read(cx).tabs.len());
    click(cx, handle, "session-earlier-", "session-earlier-1");
    // The row waits for a second click that would name it, and goes back when none comes (`session_go_soon`).
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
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
    let (_guard, handle, view) = column(cx, true, list.clone());
    settle(cx, handle);
    right_press(cx, handle, "session-earlier-2");
    let menu = spots(cx, handle, "session-menu-");
    for line in ["session-menu-resume", "session-menu-rename", "session-menu-pin", "session-menu-hide"] {
        assert!(menu.contains_key(line), "{line} is in the menu: {:?}", menu.keys().collect::<Vec<_>>());
    }
    // A line of it is done to the session that was pressed: the pin goes to the third and it comes to the top of the body.
    click(cx, handle, "session-menu-", "session-menu-pin");
    assert!(cx.update(|cx| view.read(cx).files.card.marks.pinned(&key(&list[2]))), "the third session is pinned");
    let report = panel_says(cx, &view);
    let first = report.lines().find(|line| line.starts_with("session 0:")).unwrap_or_default();
    assert!(first.contains("pinned") && first.contains("\"Session menu 2\""), "and it is the first of the body: {report}");
}

/// A session that a pane of this window is in is the Running list's row and no earlier one (fix216, A596): the file of a Thread that has been quiet for `sessions::LIVE` is listed
/// as an earlier session of its own, and a press on that row started a second program on the same file. The body leaves it out while the pane has not ended, and has it again when
/// the pane has. (The Running group itself is not drawn beside the tabs: the tabs are the running ones.)
#[gpui_kit::test]
fn a_session_that_a_pane_is_in_is_no_earlier_row_until_the_pane_has_ended(cx: &mut TestAppContext) {
    let list = sessions_of("held", 3);
    let (_guard, handle, view) = column(cx, true, list.clone());
    settle(cx, handle);
    let body = |cx: &mut TestAppContext| panel_says(cx, &view);
    let text = body(cx);
    assert!(text.contains("Session held 0") && text.contains("Session held 1") && text.contains("Session held 2"), "{text}");
    // A Thread that was begun in this window and has been quiet since: the pane says which session it is in.
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&2].terminal.clone();
        let hello = crate::chat::Event::Hello { who: "Claude Code".into(), cwd: ROOT.into(), ready: true, session: Some(list[1].id.clone()) };
        terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Reset, hello], cx));
    });
    cx.run_until_parked();
    settle(cx, handle);
    let text = body(cx);
    assert!(text.contains("sessions listed: 2 ") && !text.contains("Session held 1"), "the body lists the two the pane is not in: {text}");
    assert!(text.contains("Session held 0") && text.contains("Session held 2"), "{text}");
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
    let text = body(cx);
    assert!(text.contains("sessions listed: 3 ") && text.contains("Session held 1"), "{text}");
}

// ---- the list scrolls as one --------------------------------------------------------------------------------------------------------------

/// A press on the word opens the group where it stands and the list KEEPS its scroll (a press never scrolls: the pointer is where the person looks); the body is part of the list's
/// own scroll area, so the list goes on to scroll through the rows to the foot of the body, and builds only the rows that are in view.
#[gpui_kit::test]
fn the_word_opens_in_place_and_keeps_the_scroll_and_the_list_scrolls_as_one(cx: &mut TestAppContext) {
    // Thirty tabs, so that the list scrolls, and forty sessions under them.
    let (_guard, handle, view) = window_of(cx, TabsLayout::Vertical, false, 30, sessions_of("scroll", 40));
    settle(cx, handle);
    cx.update(|cx| view.update(cx, |ws, cx| { ws.sidebar.scroll.scroll_to_bottom(); cx.notify(); }));
    settle(cx, handle);
    let before = scrolled(cx, &view);
    assert!(before > 1.0, "thirty tabs do not fit, and the list was taken to its end: {before}");
    assert_eq!(rows(cx, handle), ["side-earlier-head"], "the word is the last row of the list");
    click(cx, handle, "side-earlier-", "side-earlier-head");
    settle(cx, handle);
    assert!(sessions_open(cx, &view));
    assert!((scrolled(cx, &view) - before).abs() < 0.5, "the press opened the group where it stood and the list kept its scroll: {before} {}", scrolled(cx, &view));
    // The rows are under the word, out of sight: the list builds none of them.
    let side = seen(cx, &view);
    let head = at(cx, handle, "side-earlier-head");
    assert!(head[1] >= side[1] - 0.5 && head[1] + head[3] <= side[1] + side[3] + 0.5, "the word is where it was, in view: {side:?} {head:?}");
    // The list scrolls on, through the body, to its foot, as one list.
    cx.update(|cx| view.update(cx, |ws, cx| { ws.sidebar.scroll.scroll_to_bottom(); cx.notify(); }));
    settle(cx, handle);
    assert!(scrolled(cx, &view) > before + 50.0, "the body made the list longer: {before} {}", scrolled(cx, &view));
    let all = spots(cx, handle, "");
    let side = seen(cx, &view);
    let built: Vec<&String> = all.keys().filter(|name| name.starts_with("session-earlier-")).collect();
    assert!(!built.is_empty() && built.len() < 40, "only the rows that are in view are built: {built:?}");
    for name in built {
        let row = all[name];
        assert!(row[1] + row[3] >= side[1] - 80.0 && row[1] <= side[1] + side[3] + 80.0, "{name} is in view or within the overscan: {side:?} {row:?}");
    }
    // Mended to the new fact of `design61_sessions_one_column`: the foot of the body is `Show N more` (no row `All folders` stands under it any more).
    assert!(all.contains_key("session-more"), "the foot of the body is reached by scrolling the list: {:?}", all.keys().collect::<Vec<_>>());
}

// ---- the keys -------------------------------------------------------------------------------------------------------------------------------

/// ⌥⌘S opens the group and the list is scrolled once to it when it was far under the tabs. Mended to the new fact of `design61_sessions_one_column` (his A904, way C, s3): the
/// key puts the keyboard in the FILTER, the first thing of the body (it took it to the rows before); Escape there gives it back to the word, Down on the open word goes into the
/// rows and walks them, and Escape in the rows gives the keyboard back to the pane with the group still open.
#[gpui_kit::test]
fn the_key_opens_the_group_and_reaches_its_filter_and_the_rows_are_one_step_on_and_escape_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of(cx, TabsLayout::Vertical, false, 30, sessions_of("key", 40));
    settle(cx, handle);
    keyboard_in_the_pane(cx, handle, &view);
    assert_eq!(scrolled(cx, &view), 0.0, "the list is at its top, and the group is far under it");
    let (side, head) = (seen(cx, &view), at(cx, handle, "side-earlier-head"));
    assert!(head[1] >= side[1] + side[3] - 0.5, "the word is out of sight, under the window of the list: {side:?} {head:?}");
    press(cx, handle, "cmd-alt-s");
    settle(cx, handle);
    assert!(sessions_open(cx, &view), "the key opened the group");
    assert!(filter_has_the_keyboard(cx, handle, &view), "and put the keyboard in its filter");
    assert!(scrolled(cx, &view) > 1.0, "the list was scrolled to the word: {}", scrolled(cx, &view));
    let all = spots(cx, handle, "");
    let (side, head) = (seen(cx, &view), all["side-earlier-head"]);
    assert!(head[1] >= side[1] - 0.5 && head[1] + head[3] <= side[1] + side[3] + 0.5, "the word is in view: {side:?} {head:?}");
    assert!(all.contains_key("session-earlier-0"), "and so is the first row: {:?}", all.keys().collect::<Vec<_>>());
    press(cx, handle, "escape");
    assert!(!filter_has_the_keyboard(cx, handle, &view), "Escape took the keyboard out of the filter");
    assert_eq!(cx.update(|cx| view.read(cx).areas.earlier()), Some(0), "to the word of the group");
    press(cx, handle, "down");
    assert_eq!(stop(cx, handle).as_deref(), Some("sessions-list"), "Down on the open word goes into the rows");
    press(cx, handle, "down");
    assert_eq!(cx.update(|cx| view.read(cx).files.card.session_pick), 1, "the arrows walk the rows");
    press(cx, handle, "escape");
    assert_ne!(stop(cx, handle).as_deref(), Some("sessions-list"), "Escape in the rows gave the keyboard back to the pane");
    assert!(sessions_open(cx, &view), "and the group stays open");
}

/// Whether the keyboard is in the filter of the Sessions list (its field has the focus).
pub(super) fn filter_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).files.card.filter_field().is_some_and(|field| field.read(cx).focus.is_focused(window))).expect("the window is open")
}

/// ⇧⌘S is the one search at its Sessions kind: it lists the sessions and goes back to one with no card at the left and no group needed.
#[gpui_kit::test]
fn the_one_search_has_its_sessions_kind_beside_a_list_with_no_panel(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, false, sessions_of("search", 3));
    settle(cx, handle);
    keyboard_in_the_pane(cx, handle, &view);
    press(cx, handle, "cmd-shift-s");
    assert!(cx.update(|cx| view.read(cx).palette.is_some()), "the one search is open");
    assert!(!sessions_open(cx, &view), "and no group or panel was opened for it");
    let all = spots(cx, handle, "");
    assert!(!all.contains_key("sessions-project") && !all.contains_key("session-earlier-0"), "no card at the left: {:?}", all.keys().collect::<Vec<_>>());
}

/// The keys of the list: from the last tab the walk goes on to the word, Return on it opens the group, Down on the open word goes into the rows (the sessions' own keys are
/// heard there), and Return on a row goes back to its session. The one rule of the arrows is `controls::walk`.
#[gpui_kit::test]
fn the_keys_walk_from_the_last_tab_to_the_word_and_down_into_the_body_and_return_goes_back_to_a_session(cx: &mut TestAppContext) {
    let list = sessions_of("keys", 8);
    let (_guard, handle, view) = column(cx, false, list.clone());
    settle(cx, handle);
    let picked = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).areas.earlier());
    // The keyboard goes from the pane to the list of the tabs (a Terminal keeps F6: its key is Alt-F6).
    keyboard_in_the_pane(cx, handle, &view);
    for _ in 0..4 {
        if stop(cx, handle).is_some_and(|name| name.starts_with("side-tab-")) {
            break;
        }
        press(cx, handle, "alt-f6");
    }
    assert!(stop(cx, handle).is_some_and(|name| name.starts_with("side-tab-")), "the list of the tabs has the keyboard: {:?}", stop(cx, handle));
    assert_eq!(picked(cx), None, "a tab has the keyboard, nothing of the group is picked yet");
    // End is the last stop of the whole walk: the word of the shut group, under the last tab.
    press(cx, handle, "end");
    assert_eq!(picked(cx), Some(0));
    press(cx, handle, "up");
    assert_eq!(picked(cx), None, "Up goes back to the last tab");
    press(cx, handle, "down");
    assert_eq!(picked(cx), Some(0), "and Down to the word");
    press(cx, handle, "down");
    assert_eq!(picked(cx), None, "a shut group has nothing under its word: Down comes round to the first tab");
    press(cx, handle, "end");
    assert_eq!(picked(cx), Some(0), "End is the word again");
    // Return on the word opens the group; the word is still picked.
    press(cx, handle, "enter");
    assert!(sessions_open(cx, &view), "Return opened the group");
    assert_eq!(picked(cx), Some(0), "the word is still picked");
    // Down on the open word goes into the rows, at the first.
    press(cx, handle, "down");
    assert_eq!(stop(cx, handle).as_deref(), Some("sessions-list"), "the keyboard is in the body's rows");
    assert_eq!(picked(cx), None, "and the word is no longer the pick");
    assert_eq!(cx.update(|cx| view.read(cx).files.card.session_pick), 0, "at the first session");
    press(cx, handle, "down");
    press(cx, handle, "down");
    assert_eq!(cx.update(|cx| view.read(cx).files.card.session_pick), 2, "the third session");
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
}

// ---- the layouts that have no list ---------------------------------------------------------------------------------------------------------

/// The strip has no list to hold the group, so the clock of the bar hangs the same body from itself as a card, and nothing stands beside the panes. MENDED to the new fact (his A1089a,
/// `pack_retire_left_sessions_panel_1124`, rule 8): the clock opened the panel at the left of the panes (`build_horizontal_sessions_door`, his A983c); it opens the card now, which Escape puts
/// away as a second press of the clock does.
#[gpui_kit::test]
fn the_horizontal_layout_keeps_its_sessions_button_and_opens_a_card_under_it_and_has_no_panel_and_no_group(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of(cx, TabsLayout::Horizontal, false, 3, sessions_of("strip", 8));
    settle(cx, handle);
    let all = spots(cx, handle, "");
    assert!(all.contains_key("sessions"), "the bar has its Sessions button: {:?}", all.keys().collect::<Vec<_>>());
    assert!(!all.contains_key("side-earlier-head") && !all.contains_key("side-list"), "no list and no group");
    assert!(!all.contains_key("sessions-card"), "no card until a hand asks for it");
    click(cx, handle, "", "sessions");
    settle(cx, handle);
    let all = spots(cx, handle, "");
    assert!(sessions_open(cx, &view), "the button opens the Sessions");
    assert!(all.contains_key("sessions-card") && all.contains_key("session-earlier-0"), "as a card with the rows: {:?}", all.keys().collect::<Vec<_>>());
    assert!(!all.contains_key("sessions-project") && !all.contains_key("sessions-close") && !all.contains_key("sessions-edge"), "and no panel's head or edge");
    assert!(!all.contains_key("side-earlier-head"), "and not as a group");
    let panels = view.read_with(cx, |ws, _| ws.describe_panels());
    assert!(panels.contains("sessions in a card | files closed"), "{panels}");
    assert!(filter_has_the_keyboard(cx, handle, &view), "the filter has the keyboard, as the key gives it");
    press(cx, handle, "escape");
    settle(cx, handle);
    assert!(!sessions_open(cx, &view), "Escape puts the card away");
    assert!(!spots(cx, handle, "").contains_key("sessions-card"), "and it is not drawn");
}

/// A list that is put away has its drawer for the sessions, with the group open and the keyboard in its filter, and a window under 480 points has the strip, so the card. MENDED to the new
/// fact (his A1089a, rule 8): both opened the panel beside the panes.
#[gpui_kit::test]
fn a_list_that_is_put_away_brings_its_drawer_with_the_group_open_and_a_window_under_480_points_has_the_card(cx: &mut TestAppContext) {
    for (name, away, width) in [("put away", true, 1280.0), ("narrow", false, 470.0)] {
        let (_guard, handle, view) = window_at(cx, width, TabsLayout::Vertical, false, 3, sessions_of("away", 8));
        cx.update(|cx| view.update(cx, |ws, cx| { ws.sidebar.away = away; cx.notify(); }));
        settle(cx, handle);
        let all = spots(cx, handle, "");
        assert_eq!(all.contains_key("sessions"), !away, "{name}: the clock is the strip's and no corner's: {:?}", all.keys().collect::<Vec<_>>());
        assert!(!all.contains_key("side-earlier-head"), "{name}: no group while the list is not drawn");
        if away {
            // The corner of a list that is put away draws the list's way back and the plus and no `...`: the door there is the key (⌥⌘S, the command), the palette and the list itself.
            cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(crate::palette::Command::Sessions, window, cx))).expect("the window is open");
            settle(cx, handle);
        } else {
            click(cx, handle, "", "sessions");
            settle(cx, handle);
        }
        let all = spots(cx, handle, "");
        let panels = view.read_with(cx, |ws, _| ws.describe_panels());
        assert!(sessions_open(cx, &view), "{name}: the door opened the sessions: {panels}");
        assert!(!all.contains_key("sessions-project") && !all.contains_key("sessions-close"), "{name}: no panel's head: {:?}", all.keys().collect::<Vec<_>>());
        if away {
            assert!(panels.contains("sessions in the drawer"), "{name}: the sessions are the group of the drawer: {panels}");
            assert!(all.contains_key("side-earlier-head") && all.contains_key("session-earlier-0"), "{name}: the drawer has the group, open: {:?}", all.keys().collect::<Vec<_>>());
            assert!(!all.contains_key("sessions-card"), "{name}: and no card besides");
            assert!(filter_has_the_keyboard(cx, handle, &view), "{name}: the filter of the group has the keyboard");
        } else {
            assert!(panels.contains("sessions in a card"), "{name}: a window with no list has the card: {panels}");
            assert!(all.contains_key("sessions-card") && all.contains_key("session-earlier-0"), "{name}: the card has the rows: {:?}", all.keys().collect::<Vec<_>>());
        }
    }
}
