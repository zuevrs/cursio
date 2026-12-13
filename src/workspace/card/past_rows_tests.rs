//! The past sessions as rows of the list of tabs (his A1089a, the form `sessions_way`, way b: Cursor's list has no group of old sessions, they are rows of the project's group, newest
//! first, with their age at the right and dimmer than a live one). The group `Earlier` that these tests were written for (`build130_tab_list_one_list`, `build297_sessions_in_the_list`,
//! `design61_sessions_one_column`) is gone with its word, its fold and its key: the tests of the group's word, its fold and its own filter are DELETED with it (rule 8, the ones that pinned
//! a word or a place of the list), and those of the rows, their keys and their menu are mended to the new fact and say so. The funnel of the foot holds the one switch for the rows (the line
//! `Past sessions` of its menu); a layout that has no list (the strip, a window too narrow for one) has the same rows as a card that hangs from the clock of the strip's bar
//! (`sessions_door.rs`), and that card is where the Sessions have their own filter field and funnel.

use super::session_archive_tests::{described as panel_says, key, past, settle, ROOT};
use super::*;
use crate::config::TabsLayout;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::foot_filter_window_tests::{type_in_the_pill, typed};
use crate::workspace::popover_kit::{click, click_left_end, drawn, spots};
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

/// A window of `tabs` Terminals laid out as `layout` says, whose project has the sessions `list`, with the Sessions flag (a door was asked for) as `open` says and no card asked for by hand.
pub(super) fn window_of(cx: &mut TestAppContext, layout: TabsLayout, open: bool, tabs: u32, list: Vec<sessions::Past>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window_at(cx, 1280.0, layout, open, tabs, list)
}

/// The same in a window `width` points wide, opened at that width (a window that is resized under `sidebar::WINDOW_LEAST` after it is open keeps the least of its platform).
pub(super) fn window_at(cx: &mut TestAppContext, width: f32, layout: TabsLayout, open: bool, tabs: u32, list: Vec<sessions::Past>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window_sized(cx, width, 800.0, layout, open, tabs, list)
}

/// The same in a window `height` points tall as well: a test of what the list builds needs a window that is shorter than its rows.
pub(super) fn window_sized(cx: &mut TestAppContext, width: f32, height: f32, layout: TabsLayout, open: bool, tabs: u32, list: Vec<sessions::Past>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)),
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

/// A window of vertical tabs, three Terminals, whose project has the sessions `list`; `open` is whether a door to the sessions was asked for.
pub(super) fn column(cx: &mut TestAppContext, open: bool, list: Vec<sessions::Past>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window_of(cx, TabsLayout::Vertical, open, 3, list)
}

/// The rows of the past sessions that a frame draws, by their names, the first one first.
pub(super) fn rows(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    let mut seen: Vec<String> = spots(cx, handle, "")
        .into_keys()
        .filter(|name| name.starts_with("session-earlier-") && name["session-earlier-".len()..].chars().all(|letter| letter.is_ascii_digit()))
        .collect();
    seen.sort_by_key(|name| (name.len(), name.clone()));
    seen
}

/// What the rows say of themselves as text (`describe_past`).
pub(super) fn described(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).describe_past(cx))
}

/// The Sessions flag: a door to the sessions was asked for (the key, the palette, the clock of the strip). The rows are in the list whether it is on or not.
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

/// Where the keyboard is: the stop of a row of the list of the tabs, the sessions' list, or none (a pane has it, or a field).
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
/// tabs and the rows together, so what is in sight is measured against this.
fn seen(cx: &mut TestAppContext, view: &Entity<Workspace>) -> [f32; 4] {
    view.read_with(cx, |ws, _| {
        let bounds = ws.sidebar.scroll.bounds();
        [f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height)]
    })
}

/// Whether the keyboard is in the filter of the Sessions card (its field has the focus). The list's own filter is the foot's (`foot_has_the_keyboard`).
pub(super) fn filter_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).files.card.filter_field().is_some_and(|field| field.read(cx).focus.is_focused(window))).expect("the window is open")
}

/// Whether the keyboard is in the filter of the foot of the list, the one field that narrows the tabs and the past rows together.
pub(super) fn foot_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).sidebar.foot.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window))).expect("the window is open")
}

// ---- the rows ---------------------------------------------------------------------------------------------------------------------------

/// The whole of it: the sessions that are over are rows under the tabs, in the column, one under the other, the newest first; no word, no count, no field and no funnel of their own and no
/// panel stand with them, and no door had to be asked for them. (DELETED with the group, rule 8: `shut_the_group_is_one_row_and_a_press_on_the_word_opens_the_sessions_in_place`, which
/// pinned the word, its press and the body under it.) Mended to the new fact (his A1234b, rule 8): a project lists its three newest and `More (N)` for the rest, so the three sessions here
/// are the rows of the whole.
#[gpui_kit::test]
fn past_sessions_are_plain_rows_under_the_tabs_newest_first_and_no_group_or_word_stands_over_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, false, sessions_of("place", 3));
    settle(cx, handle);
    let all = spots(cx, handle, "");
    let side = all["side-list"];
    assert_eq!(rows(cx, handle), (0..3).map(|n| format!("session-earlier-{n}")).collect::<Vec<_>>(), "the three sessions are rows");
    for gone in ["side-earlier-head", "side-earlier-count", "side-earlier-body", "session-filter", "sessions-filter", "sessions-project", "sessions-close", "session-more"] {
        assert!(!all.contains_key(gone), "{gone} is not drawn: {:?}", all.keys().collect::<Vec<_>>());
    }
    // They stand under the last tab, inside the column, each under the one before it.
    let last_tab = all["side-tab-2"];
    let mut under = last_tab[1] + last_tab[3] - 0.5;
    for n in 0..3 {
        let row = all[&format!("session-earlier-{n}")];
        assert!(row[1] >= under, "row {n} stands under the one before it: {under} {row:?}");
        assert!(row[0] >= side[0] - 0.5 && row[0] + row[2] <= side[0] + side[2] + 0.5, "row {n} is in the column: {side:?} {row:?}");
        under = row[1] + row[3] - 0.5;
    }
    // The newest first: the harness numbers the rows in the order that they are drawn.
    let text = panel_says(cx, &view);
    let first = text.lines().find(|line| line.starts_with("session 0:")).unwrap_or_default();
    assert!(first.contains("\"Session place 0\""), "{text}");
    assert!(!sessions_open(cx, &view), "no door was asked for, and the rows are there");
    assert!(described(cx, &view).contains("past: on | 3 rows"), "{}", described(cx, &view));
}

/// A project with no session has no row and says nothing: not a word, not an empty line (the card says that there is none; the list does not draw a place for it).
#[gpui_kit::test]
fn a_project_with_no_session_has_no_row_and_the_list_says_nothing_about_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, false, Vec::new());
    settle(cx, handle);
    let all = spots(cx, handle, "");
    assert!(rows(cx, handle).is_empty() && !all.contains_key("side-past"), "no session, no row: {:?}", all.keys().collect::<Vec<_>>());
    assert!(all.keys().all(|name| !name.starts_with("side-earlier")), "and no word: {:?}", all.keys().collect::<Vec<_>>());
    assert!(described(cx, &view).contains("past: on | none"), "{}", described(cx, &view));
}

/// The rows stand in the group of their own project, after its live rows (`sidebar::past_place` decides it, and its own tests pin the rule): with the first two tabs in the project of the
/// sessions and the third in another, no tab of the other project stands between them and the rows.
#[gpui_kit::test]
fn the_rows_stand_at_the_end_of_the_group_of_the_project_whose_sessions_they_are(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, false, sessions_of("group", 4));
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            for (pane, root) in [(1, ROOT), (2, ROOT), (3, "/tmp/some-other-project")] {
                ws.panes.get_mut(&pane).expect("the pane").project = Some(crate::projects::Found::new(PathBuf::from(root), Some("main".to_string())));
            }
            cx.notify();
        })
    });
    settle(cx, handle);
    let all = spots(cx, handle, "");
    let top = |name: &str| all.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", all.keys().collect::<Vec<_>>()))[1];
    let (first, last) = (top("session-earlier-0"), all["session-earlier-3"]);
    let (own_one, own_two, other) = (top("side-tab-0"), top("side-tab-1"), top("side-tab-2"));
    assert!(first > own_one && first > own_two, "the rows are under the tabs of their project: {own_one} {own_two} {first}");
    assert!(other < own_one.min(own_two) || other >= last[1] + last[3] - 0.5, "the tab of the other project is over the group or under the rows, never between them: {other} {own_one} {own_two} {first}");
}

/// The list is turned to its foot, where the line under the rows is (it is far down the list once more rows are listed than the window shows), and the line `name` is pressed at its left
/// end, where its words are: the middle of `More (N)` is the button `Archive these N` (his A1248g).
fn press_at_the_foot(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, name: &str) {
    cx.update(|cx| view.update(cx, |ws, cx| { ws.sidebar.scroll.scroll_to_bottom(); cx.notify(); }));
    settle(cx, handle);
    click_left_end(cx, handle, "session-", name);
    settle(cx, handle);
}

/// Every project lists its three newest and, under them, one row `More (N)` (his A1234b; the list listed twelve and `Show 8 more` a batch at a time before): a press lists all the rest in place,
/// and then `Show fewer` takes the place of the line and goes back. The list builds only the rows that are in view, so what is listed is read from the list's own words (`describe_past`) and
/// not from the rows that a frame happens to draw, and each press is on a line that the list was turned to. (The test was `twelve_rows_show_and_show_n_more_lists_the_next_batch_and_show_fewer_goes_back`,
/// mended to the new fact, rule 8.)
#[gpui_kit::test]
fn three_rows_show_and_more_lists_all_the_rest_in_place_and_show_fewer_goes_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, false, sessions_of("page", 30));
    settle(cx, handle);
    assert_eq!(rows(cx, handle).len(), 3, "three rows");
    assert!(spots(cx, handle, "session-").contains_key("session-more"), "with `More (27)` under them");
    assert!(described(cx, &view).contains("past: on | 3 rows | 27 more"), "{}", described(cx, &view));
    press_at_the_foot(cx, handle, &view, "session-more");
    assert!(described(cx, &view).contains("past: on | 30 rows | fewer"), "one press lists all the rest in place: {}", described(cx, &view));
    let all = spots(cx, handle, "session-");
    assert!(all.contains_key("session-fewer") && !all.contains_key("session-more"), "the way back takes the place of the line: {:?}", all.keys().collect::<Vec<_>>());
    press_at_the_foot(cx, handle, &view, "session-fewer");
    assert!(described(cx, &view).contains("past: on | 3 rows | 27 more"), "`Show fewer` goes back to the first three: {}", described(cx, &view));
}

// ---- the switch -------------------------------------------------------------------------------------------------------------------------

/// The one switch: the line `Past sessions` of the funnel's menu puts the rows out of the list and brings them back, the live rows stay either way, and the window keeps it (`list_past_off`
/// of the saved state is written only while the rows are out).
#[gpui_kit::test]
fn the_funnels_line_past_sessions_puts_the_rows_out_and_in_the_tabs_stay_and_the_window_keeps_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, false, sessions_of("switch", 4));
    settle(cx, handle);
    assert_eq!(rows(cx, handle).len(), 4, "the rows are there by default");
    assert!(!view.read_with(cx, |ws, cx| ws.state(cx).list_past_off), "and the window has nothing to keep about it");
    crate::workspace::plus_door_tests::right_press(cx, handle, "side-eye");
    assert!(spots(cx, handle, "eye-menu").contains_key("eye-menu-past"), "the funnel's menu has the line");
    click(cx, handle, "eye-menu", "eye-menu-past");
    settle(cx, handle);
    assert!(rows(cx, handle).is_empty(), "the press put the rows out of the list");
    assert!(described(cx, &view).contains("past: off"), "{}", described(cx, &view));
    let all = spots(cx, handle, "side-tab-");
    assert!(["side-tab-0", "side-tab-1", "side-tab-2"].iter().all(|name| all.contains_key(*name)), "the tabs stay: {:?}", all.keys().collect::<Vec<_>>());
    assert!(view.read_with(cx, |ws, cx| ws.state(cx).list_past_off), "the window keeps that the rows are out");
    crate::workspace::plus_door_tests::right_press(cx, handle, "side-eye");
    click(cx, handle, "eye-menu", "eye-menu-past");
    settle(cx, handle);
    assert_eq!(rows(cx, handle).len(), 4, "the same line brings them back");
    assert!(!view.read_with(cx, |ws, cx| ws.state(cx).list_past_off), "and the window keeps nothing again");
}

/// The foot's words narrow the past rows as they narrow the tabs, and with the switch off no word finds one (the list's search is the rows' as it was: ⇧⌘S is the one search, for the sessions
/// of every folder).
#[gpui_kit::test]
fn the_foots_words_narrow_the_past_rows_and_the_switch_off_leaves_nothing_to_find(cx: &mut TestAppContext) {
    // The words are looked for in the folder of a session as well as in its title (`arrange_noted`), and the temporary folder's name is the machine's own: where it holds a 3, the word "3" found all
    // four of these sessions. They stand in the project's own folder, which holds no digit, so the typed 3 is found in one title alone.
    let in_the_project = |mut one: sessions::Past| {
        one.cwd = PathBuf::from(ROOT);
        one
    };
    let list: Vec<_> = sessions_of("words", 4).into_iter().map(in_the_project).collect();
    let (_guard, handle, view) = column(cx, false, list);
    settle(cx, handle);
    assert_eq!(rows(cx, handle).len(), 4);
    type_in_the_pill(cx, handle, "words 3");
    settle(cx, handle);
    assert_eq!(typed(cx, &view), "words 3");
    assert_eq!(rows(cx, handle), ["session-earlier-0"], "one session has the words");
    let text = panel_says(cx, &view);
    assert!(text.contains("\"Session words 3\"") && !text.contains("Session words 2"), "{text}");
    assert!(described(cx, &view).contains("past: on | 1 rows"), "{}", described(cx, &view));
    cx.update(|cx| view.update(cx, |ws, cx| { ws.sidebar.past = false; cx.notify(); }));
    settle(cx, handle);
    assert!(rows(cx, handle).is_empty(), "with the switch off the words find no past session");
}

// ---- a row ------------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_press_on_a_session_goes_back_to_it_in_a_new_tab(cx: &mut TestAppContext) {
    let list = sessions_of("press", 3);
    let (_guard, handle, view) = column(cx, false, list.clone());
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
fn a_right_press_on_a_session_has_the_menu_of_the_sessions_for_that_session(cx: &mut TestAppContext) {
    let list = sessions_of("menu", 3);
    let (_guard, handle, view) = column(cx, false, list.clone());
    settle(cx, handle);
    right_press(cx, handle, "session-earlier-2");
    let menu = spots(cx, handle, "session-menu-");
    for line in ["session-menu-resume", "session-menu-rename", "session-menu-pin", "session-menu-hide"] {
        assert!(menu.contains_key(line), "{line} is in the menu: {:?}", menu.keys().collect::<Vec<_>>());
    }
    // A line of it is done to the session that was pressed: the pin goes to the third and it comes to the top of the rows.
    click(cx, handle, "session-menu-", "session-menu-pin");
    assert!(cx.update(|cx| view.read(cx).files.card.marks.pinned(&key(&list[2]))), "the third session is pinned");
    let report = panel_says(cx, &view);
    let first = report.lines().find(|line| line.starts_with("session 0:")).unwrap_or_default();
    assert!(first.contains("pinned") && first.contains("\"Session menu 2\""), "and it is the first of the rows: {report}");
}

/// A session that a pane of this window is in is a live row and no past one (fix216, A596): the file of a Thread that has been quiet for `sessions::LIVE` is listed as a past session of its
/// own, and a press on that row started a second program on the same file. The rows leave it out while the pane has not ended, and have it again when the pane has.
#[gpui_kit::test]
fn a_session_that_a_pane_is_in_is_no_past_row_until_the_pane_has_ended(cx: &mut TestAppContext) {
    let list = sessions_of("held", 3);
    let (_guard, handle, view) = column(cx, false, list.clone());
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
    assert!(text.contains("sessions listed: 2 ") && !text.contains("Session held 1"), "the rows are the two the pane is not in: {text}");
    assert!(text.contains("Session held 0") && text.contains("Session held 2"), "{text}");
    assert_eq!(rows(cx, handle).len(), 2, "two rows are drawn");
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
    assert_eq!(rows(cx, handle).len(), 3, "and the third row is drawn again");
}

/// What agents said they had the last time they were asked is read from the disk with the sessions that the files tell of, and an agent whose answer is a moment old is not asked: the rows
/// list it among the others before any door is used. (Mended to the new fact: the word of the shut group counted them; and since his A1248f the list asks the agents that are DUE, which
/// `past_ask_tests` pins, so this answer is made fresh and the line still says what it always said.)
#[gpui_kit::test]
fn the_rows_list_what_agents_said_before_any_door_was_used_and_ask_nobody(cx: &mut TestAppContext) {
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
    assert!(text.contains("past: on | 3 rows"), "the two of the files and the one the agent said: {text}");
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.asking.len()), 0, "and no agent was asked for it");
    assert!(panel_says(cx, &view).contains("Said by the agent"), "{}", panel_says(cx, &view));
    assert!(!sessions_open(cx, &view), "with no door used");
}

// ---- the list scrolls as one --------------------------------------------------------------------------------------------------------------

/// The rows are part of the list's own scroll area: with thirty tabs the list scrolls, the rows are far under the tabs and none is built while they are out of sight, and at the foot of
/// the list the rows that are in view are built and no more, with `Show fewer` under them once `More (N)` listed them all. (Mended to the new fact: the word of the group stood between the tabs
/// and the rows, and the window is a short one, 360 points: in a tall window all the rows are in view at the foot of the list, and a window that shows them all builds them all. The project's
/// `More (N)` is pressed first, for the list lists three rows and a list of three is in view whatever it is scrolled to: his A1234b, rule 8.)
#[gpui_kit::test]
fn the_list_scrolls_the_tabs_and_the_rows_as_one_and_builds_only_the_rows_in_view(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_sized(cx, 1280.0, 360.0, TabsLayout::Vertical, false, 30, sessions_of("scroll", 40));
    cx.update(|cx| view.update(cx, |ws, cx| { ws.sidebar.past_open.insert(PathBuf::from(ROOT)); cx.notify(); }));
    settle(cx, handle);
    assert_eq!(scrolled(cx, &view), 0.0, "the list is at its top");
    assert!(rows(cx, handle).is_empty(), "the rows are far under thirty tabs, and the list builds none of them: {:?}", rows(cx, handle));
    cx.update(|cx| view.update(cx, |ws, cx| { ws.sidebar.scroll.scroll_to_bottom(); cx.notify(); }));
    settle(cx, handle);
    assert!(scrolled(cx, &view) > 1.0, "thirty tabs and the rows do not fit: {}", scrolled(cx, &view));
    let all = spots(cx, handle, "");
    let side = seen(cx, &view);
    let built: Vec<&String> = all.keys().filter(|name| name.starts_with("session-earlier-")).collect();
    assert!(!built.is_empty() && built.len() < 30, "only the rows that are in view are built: {built:?}");
    for name in built {
        let row = all[name];
        assert!(row[1] + row[3] >= side[1] - 80.0 && row[1] <= side[1] + side[3] + 80.0, "{name} is in view or within the overscan: {side:?} {row:?}");
    }
    assert!(all.contains_key("session-fewer"), "the line under the rows is reached by scrolling the list: {:?}", all.keys().collect::<Vec<_>>());
}

// ---- the keys ---------------------------------------------------------------------------------------------------------------------------

/// ⌥⌘S is the door: with the rows out of the list it turns the switch on, scrolls the list once to the first of the rows when they were far under the tabs, and puts the keyboard in the foot's
/// filter, from which Down goes into the rows and walks them; Escape in the rows gives the keyboard back to the pane, and the flag stays. (Mended to the new fact: the key opened the group
/// and its own filter.)
#[gpui_kit::test]
fn the_key_turns_the_rows_on_scrolls_to_them_and_reaches_the_foots_filter_and_down_walks_the_rows_and_escape_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of(cx, TabsLayout::Vertical, false, 30, sessions_of("key", 40));
    cx.update(|cx| view.update(cx, |ws, cx| { ws.sidebar.past = false; cx.notify(); }));
    settle(cx, handle);
    keyboard_in_the_pane(cx, handle, &view);
    assert_eq!(scrolled(cx, &view), 0.0, "the list is at its top, and with the switch off there are no rows");
    press(cx, handle, "cmd-alt-s");
    settle(cx, handle);
    assert!(sessions_open(cx, &view), "the key asked for the door");
    assert!(view.read_with(cx, |ws, _| ws.sidebar.past), "and turned the switch on");
    assert!(foot_has_the_keyboard(cx, handle, &view), "and put the keyboard in the foot's filter");
    assert!(scrolled(cx, &view) > 1.0, "the list was scrolled to the rows: {}", scrolled(cx, &view));
    let all = spots(cx, handle, "");
    let side = seen(cx, &view);
    let first = all.get("session-earlier-0").copied().unwrap_or_else(|| panic!("the first row is drawn: {:?}", all.keys().collect::<Vec<_>>()));
    assert!(first[1] >= side[1] - 0.5 && first[1] + first[3] <= side[1] + side[3] + 0.5, "and it is in view: {side:?} {first:?}");
    press(cx, handle, "down");
    assert_eq!(stop(cx, handle).as_deref(), Some("sessions-list"), "Down in the filter goes into the rows");
    assert_eq!(cx.update(|cx| view.read(cx).files.card.session_pick), 0, "at the first");
    press(cx, handle, "down");
    assert_eq!(cx.update(|cx| view.read(cx).files.card.session_pick), 1, "the arrows walk the rows");
    press(cx, handle, "escape");
    assert_ne!(stop(cx, handle).as_deref(), Some("sessions-list"), "Escape in the rows gave the keyboard back to the pane");
    assert!(sessions_open(cx, &view), "and the flag stays");
}

/// The keys of the rows: ⌥⌘S puts the keyboard in the foot's filter, Down goes into the rows (the sessions' own keys are heard there), and Return on a row goes back to its session. (Mended to
/// the new fact: the walk went from the last tab to the word of the group, and Return on the word opened it.)
#[gpui_kit::test]
fn down_from_the_foots_filter_walks_the_rows_and_return_goes_back_to_a_session(cx: &mut TestAppContext) {
    let list = sessions_of("keys", 8);
    let (_guard, handle, view) = column(cx, false, list.clone());
    settle(cx, handle);
    keyboard_in_the_pane(cx, handle, &view);
    press(cx, handle, "cmd-alt-s");
    settle(cx, handle);
    assert!(foot_has_the_keyboard(cx, handle, &view), "the foot's filter has the keyboard");
    press(cx, handle, "down");
    assert_eq!(stop(cx, handle).as_deref(), Some("sessions-list"), "the keyboard is in the rows");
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

/// Down in the foot's filter with no row to go to leaves the keyboard where it is: with the switch off nothing is listed, and the key does nothing that a person can lose their place by.
#[gpui_kit::test]
fn down_in_the_foots_filter_with_no_rows_leaves_the_keyboard_in_the_filter(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, false, sessions_of("none", 3));
    cx.update(|cx| view.update(cx, |ws, cx| { ws.sidebar.past = false; cx.notify(); }));
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.foot_focus(window, cx))).expect("the window is open");
    settle(cx, handle);
    assert!(foot_has_the_keyboard(cx, handle, &view), "the filter has the keyboard");
    press(cx, handle, "down");
    assert_ne!(stop(cx, handle).as_deref(), Some("sessions-list"), "there is no row to go into");
}

/// A window whose tree of files was never made (neither panel was open since it began, so nothing followed the pane's folder) draws the rows from the project that the pane names, and the keys
/// of the list reach them the same: Down in the foot's filter goes into the rows with no door asked, and Return goes back to the one it is on.
/// MENDED in its setup, the code was right (his A1089a, rule 8): a stand-in pane has a folder that no project holds, and the first frame set the window to look at it in the background
/// (`follow_projects`). That look landed at Down's own `run_until_parked`, after the test had named the project, and wrote `None` over it, so the list had no root and its stop went with
/// its rows. The look is let land first, and the panes that name their project have no folder to be looked at again.
#[gpui_kit::test]
fn the_rows_are_walked_in_a_window_whose_tree_of_files_was_never_made(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, false, sessions_of("notree", 3));
    cx.run_until_parked();
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.files.tree = None;
            ws.files.following = None;
            for pane in 1..=3 {
                let pane = ws.panes.get_mut(&pane).expect("the pane");
                pane.project = Some(crate::projects::Found::new(PathBuf::from(ROOT), Some("main".to_string())));
                pane.terminal.update(cx, |terminal, _| terminal.cwd = None);
            }
            cx.notify();
        })
    });
    settle(cx, handle);
    assert!(view.read_with(cx, |ws, _| ws.files.tree.is_none()), "there is no tree of files");
    assert_eq!(rows(cx, handle).len(), 3, "the rows are drawn all the same");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.foot_focus(window, cx))).expect("the window is open");
    settle(cx, handle);
    assert!(foot_has_the_keyboard(cx, handle, &view), "the filter has the keyboard");
    press(cx, handle, "down");
    assert_eq!(stop(cx, handle).as_deref(), Some("sessions-list"), "Down goes into the rows");
    press(cx, handle, "down");
    assert_eq!(cx.update(|cx| view.read(cx).files.card.session_pick), 1, "and the arrows walk them");
    let tabs = cx.update(|cx| view.read(cx).tabs.len());
    press(cx, handle, "enter");
    assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), tabs + 1, "Return goes back to the second session in a tab of its own");
}

/// ⇧⌘S is the one search at its Sessions kind: it lists the sessions and goes back to one with no card and no door needed.
#[gpui_kit::test]
fn the_one_search_has_its_sessions_kind_beside_a_list_with_no_panel(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, false, sessions_of("search", 3));
    settle(cx, handle);
    keyboard_in_the_pane(cx, handle, &view);
    press(cx, handle, "cmd-shift-s");
    assert!(cx.update(|cx| view.read(cx).palette.is_some()), "the one search is open");
    assert!(!sessions_open(cx, &view), "and no door or panel was opened for it");
    let all = spots(cx, handle, "");
    assert!(!all.contains_key("sessions-project") && !all.contains_key("sessions-card"), "no panel and no card: {:?}", all.keys().collect::<Vec<_>>());
}

// ---- the layouts that have no list ---------------------------------------------------------------------------------------------------------

/// The strip has no list to hold the rows, so the clock of the bar hangs the same sessions from itself as a card, with the Sessions' own filter in it, and nothing stands beside the panes.
/// MENDED to the new fact (his A1089a, rule 8): the card was the group's body; the strip has no group.
#[gpui_kit::test]
fn the_horizontal_layout_keeps_its_sessions_button_and_opens_a_card_under_it_and_has_no_list_and_no_rows_in_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of(cx, TabsLayout::Horizontal, false, 3, sessions_of("strip", 8));
    settle(cx, handle);
    let all = spots(cx, handle, "");
    assert!(all.contains_key("sessions"), "the bar has its Sessions button: {:?}", all.keys().collect::<Vec<_>>());
    assert!(!all.contains_key("side-past") && !all.contains_key("side-list"), "no list and no rows of one");
    assert!(!all.contains_key("sessions-card"), "no card until a hand asks for it");
    click(cx, handle, "", "sessions");
    settle(cx, handle);
    let all = spots(cx, handle, "");
    assert!(sessions_open(cx, &view), "the button opens the Sessions");
    assert!(all.contains_key("sessions-card") && all.contains_key("session-earlier-0"), "as a card with the rows: {:?}", all.keys().collect::<Vec<_>>());
    assert!(!all.contains_key("sessions-project") && !all.contains_key("sessions-close") && !all.contains_key("sessions-edge"), "and no panel's head or edge");
    assert!(!all.contains_key("side-past"), "and not as the list's rows");
    let panels = view.read_with(cx, |ws, _| ws.describe_panels());
    assert!(panels.contains("sessions in a card | files closed"), "{panels}");
    assert!(filter_has_the_keyboard(cx, handle, &view), "the filter of the card has the keyboard, as the key gives it");
    press(cx, handle, "escape");
    settle(cx, handle);
    assert!(!sessions_open(cx, &view), "Escape puts the card away");
    assert!(!spots(cx, handle, "").contains_key("sessions-card"), "and it is not drawn");
}

/// A list that is put away has its drawer with the rows and the keyboard in the foot's filter, and a window under 480 points has the strip, so the card. MENDED to the new fact (his A1089a,
/// rule 8): the drawer had the group open.
#[gpui_kit::test]
fn a_list_that_is_put_away_brings_its_drawer_with_the_rows_and_a_window_under_480_points_has_the_card(cx: &mut TestAppContext) {
    for (name, away, width) in [("put away", true, 1280.0), ("narrow", false, 470.0)] {
        let (_guard, handle, view) = window_at(cx, width, TabsLayout::Vertical, false, 3, sessions_of("away", 8));
        cx.update(|cx| view.update(cx, |ws, cx| { ws.sidebar.away = away; cx.notify(); }));
        settle(cx, handle);
        let all = spots(cx, handle, "");
        assert_eq!(all.contains_key("sessions"), !away, "{name}: the clock is the strip's and no corner's: {:?}", all.keys().collect::<Vec<_>>());
        assert!(!all.contains_key("side-past"), "{name}: no rows while the list is not drawn");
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
            assert!(panels.contains("sessions in the drawer"), "{name}: the sessions are the rows of the drawer: {panels}");
            assert!(all.contains_key("side-past") && all.contains_key("session-earlier-0"), "{name}: the drawer has the rows: {:?}", all.keys().collect::<Vec<_>>());
            assert!(!all.contains_key("sessions-card"), "{name}: and no card besides");
            assert!(foot_has_the_keyboard(cx, handle, &view), "{name}: the foot's filter has the keyboard");
        } else {
            assert!(panels.contains("sessions in a card"), "{name}: a window with no list has the card: {panels}");
            assert!(all.contains_key("sessions-card") && all.contains_key("session-earlier-0"), "{name}: the card has the rows: {:?}", all.keys().collect::<Vec<_>>());
        }
    }
}

/// The card keeps the panel's own head: the filter, the funnel that says which folders the list is of, and the rows. The two places are the lines of the funnel: a press on the line of all
/// folders makes the list of every folder, and the line of the project brings it back. (Mended to the new fact: the same head stood in the group's body.)
#[gpui_kit::test]
fn the_card_has_the_filter_the_funnel_and_the_rows_of_the_panel_and_the_places_are_the_funnels(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of(cx, TabsLayout::Horizontal, false, 3, sessions_of("body", 5));
    click(cx, handle, "", "sessions");
    settle(cx, handle);
    let all = spots(cx, handle, "");
    let (body, filter, funnel, first) = (all["side-past-body"], all["session-filter"], all["sessions-filter"], all["session-earlier-0"]);
    assert!(filter[1] < first[1] && funnel[1] < first[1], "the filter and its funnel are over the rows: {filter:?} {funnel:?} {first:?}");
    assert!(filter[1] >= body[1] && funnel[0] + funnel[2] <= body[0] + body[2] + 0.5, "inside the body: {body:?} {filter:?} {funnel:?}");
    assert!(!all.contains_key("session-scope"), "no row of the other place stands under the sessions: {:?}", all.keys().collect::<Vec<_>>());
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
