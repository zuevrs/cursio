//! Mark as unread on any tab or pane (his b4146; `unread_marks.rs`): the line in the menu of a tab and of a pane's head, the key and the row of the palette, the dot that a mark gives
//! the tab and the ring that it gives an agent's pane, what a look does to a mark, and what a window that comes up finds in the file. Windows of GPUI's test platform with stand-in panes
//! (nothing is spawned). A test here says that a line is there or that a thing is drawn, and never how big it is, what colour or where it stands: how it looks is for the Mac to show.

use super::door_tests::{quiet_workspace, tab_of};
use super::menus::LineDo;
use super::pane_ring::last_frame;
use super::plus_door_tests::{right_press, top_of, two_tabs};
use super::popover_kit::{click, drawn, spots, window};
use super::thread_export_tests::{a_terminal_and_a_thread, conversation, hears, keys_of, show};
use super::unread_marks::{Key, Marks};
use super::*;
use crate::config::{NewTabOpens, TabsLayout};
use crate::mark::Status;
use crate::palette::{Choice, Command};
use crate::reasons::{Reason, Spot};
use crate::workspace::pane_view::HeaderMenuDo;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The panes of the tests. Their numbers are far from the small ones that a new pane is given by the test server, which a stand-in pane must not share.
const A: PaneId = 101;
const B: PaneId = 102;
const C: PaneId = 103;
const D: PaneId = 104;

/// What a script says with `active yes`: the window is in front, so that a pane that has the keyboard is one that is looked at, and what rang in it is seen. It is given back when the test ends.
struct Front;

impl Front {
    fn window() -> Self {
        crate::notify::pretend_active(Some(true));
        Front
    }
}

impl Drop for Front {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The tabs, each a row of the panes `ids`; the first of each has the keyboard. The marks are kept in `file` when the test gives one, and in the window alone when it does not.
fn open(cx: &mut TestAppContext, tabs: &[&[PaneId]], file: Option<PathBuf>) -> Opened {
    let tabs: Vec<Vec<PaneId>> = tabs.iter().map(|ids| ids.to_vec()).collect();
    let opened = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        if let Some(path) = file {
            ws.unread = unread_marks::State::at(path);
        }
        for (ix, ids) in tabs.iter().enumerate() {
            tab_of(&mut ws, ids, &format!("tab {ix}"), window, cx);
        }
        ws
    });
    frames(cx, opened.1);
    opened
}

/// The file of a test, in a folder of its own that is gone when the test ends.
fn file_of(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("unread-marks-window-{name}")).join("unread_marks.json")
}

fn with<R>(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    view: &Entity<Workspace>,
    run: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R,
) -> R {
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| run(ws, window, cx))).expect("the window is open")
}

/// Two frames are drawn, as the window draws them between a press and the next key.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The motion clock is pinned in a test: it moves only by this (and the executor's with it).
fn pass(cx: &mut TestAppContext, millis: u64) {
    let time = std::time::Duration::from_millis(millis);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// Whether the window rings for the pane: the flag that the dot of the tab, the count of the dock and the jump key read.
fn flagged(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| view.read(cx).panes[&pane].attention)
}

/// Whether the window holds a mark that the person put on the pane: what the dot is told from where the pane is no agent's, and what the file keeps.
fn marked(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.unread.has_for(ws.machine.as_deref(), ws.session.server_id(), pane)
    })
}

/// The dot of each row of the list of tabs, as the rows say it.
fn dots(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<Option<Status>> {
    cx.update(|cx| view.read(cx).sidebar_rows(cx).iter().map(crate::sidebar::status_of).collect())
}

fn has(lines: &[String], name: &str) -> bool {
    lines.iter().any(|line| line == name)
}

/// The menu of the pane that the right button opens on its head, and the names of its lines.
fn head_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    let at = gpui_kit::point(gpui_kit::px(120.0), gpui_kit::px(160.0));
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_head_menu(pane, at, window, cx))).expect("the window is open");
    cx.run_until_parked();
    drawn(cx, handle, "pane-menu-")
}

/// Whether the palette lists the row of the command now.
fn offered(cx: &mut TestAppContext, view: &Entity<Workspace>, command: Command) -> bool {
    cx.update(|cx| view.read(cx).palette_entries(cx).into_iter().any(|entry| entry.choice == Choice::Command(command)))
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, command: Command) {
    with(cx, handle, view, |ws, window, cx| ws.run_command(command, window, cx));
    cx.run_until_parked();
    frames(cx, handle);
}

fn go_to_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, ix: usize) {
    with(cx, handle, view, |ws, window, cx| ws.select_tab_at(ix, window, cx));
    cx.run_until_parked();
    frames(cx, handle);
}

/// The keyboard goes to `pane`, and the frame that sees it is drawn at once.
fn focus(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) {
    with(cx, handle, view, |ws, window, cx| ws.focus_pane(pane, window, cx));
    cx.run_until_parked();
    frames(cx, handle);
}

/// The rings that a frame draws, as the names that the scripts know them by.
fn rings(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    spots(cx, handle, "pane-done-ring-")
}

/// The mark that the ring of the pane says, if the pane has one in the frame that was drawn last.
fn ring_of(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> Option<Status> {
    let _ = rings(cx, handle);
    last_frame().iter().find(|shape| shape.pane == pane).map(|shape| shape.status)
}

/// The pane tells a conversation, as a Thread does: an agent that has said nothing, and that is looked at.
fn a_thread(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        let hello = crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: true, session: Some("unread-1".into()) };
        terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Reset, hello], cx));
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_head_menu_of_a_terminal_marks_it_as_unread_and_as_read_again_and_the_file_and_the_dot_follow(cx: &mut TestAppContext) {
    let _front = Front::window();
    let path = file_of("terminal");
    let (_guard, handle, view) = open(cx, &[&[A, B]], Some(path.clone()));
    let server = cx.update(|cx| view.read(cx).session.server_id());
    assert_eq!(dots(cx, &view), [None], "nothing is marked: the tab has no dot");
    let lines = head_menu(cx, handle, &view, B);
    assert!(has(&lines, "pane-menu-mark-unread") && !has(&lines, "pane-menu-mark-read"), "a Terminal that rings for nobody has the line that marks it: {lines:?}");
    click(cx, handle, "pane-menu-", "pane-menu-mark-unread");
    assert!(flagged(cx, &view, B) && marked(cx, &view, B), "the pane rings, by the person's hand");
    assert!(Marks::load(&path).has(&Key::new(None, server, B)), "and the file keeps the mark");
    assert_eq!(dots(cx, &view), [Some(Status::Unseen)], "the tab has the quiet dot of what was not looked at, as it has it for an agent that finished");
    frames(cx, handle);
    assert!(flagged(cx, &view, B), "the pane has the keyboard and was marked there: the frames do not put the mark out");
    let lines = head_menu(cx, handle, &view, B);
    assert!(has(&lines, "pane-menu-mark-read") && !has(&lines, "pane-menu-mark-unread"), "now it rings: {lines:?}");
    click(cx, handle, "pane-menu-", "pane-menu-mark-read");
    assert!(!flagged(cx, &view, B) && !marked(cx, &view, B), "Mark as read puts the ring out");
    assert!(!Marks::load(&path).has(&Key::new(None, server, B)), "and the file lets the mark go");
    assert_eq!(dots(cx, &view), [None], "and the dot");
}

#[gpui_kit::test]
fn an_agent_that_was_looked_at_is_marked_from_its_head_menu_and_wears_a_ring_once_the_keyboard_has_left_it_and_a_look_puts_it_out(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _front = Front::window();
    let (_guard, handle, view) = open(cx, &[&[A, B]], None);
    a_thread(cx, &view, B);
    let lines = head_menu(cx, handle, &view, B);
    assert!(has(&lines, "pane-menu-mark-unread") && !has(&lines, "pane-menu-mark-read"), "an agent that has said nothing was looked at: {lines:?}");
    click(cx, handle, "pane-menu-", "pane-menu-mark-unread");
    assert!(flagged(cx, &view, B), "the pane rings");
    frames(cx, handle);
    assert!(flagged(cx, &view, B), "it has the keyboard, and was marked there: it is not looked at until it has been left");
    focus(cx, handle, &view, A);
    assert!(flagged(cx, &view, B), "the keyboard left it, and the mark stays");
    let begun = rings(cx, handle);
    assert!(begun.contains_key("pane-done-ring-102") && !begun.contains_key("pane-done-ring-101"), "the pane that is marked has the ring, and the one with the keyboard has none: {begun:?}");
    assert_eq!(ring_of(cx, handle, B), Some(Status::Unseen), "the ring of what finished and was not looked at");
    assert_eq!(dots(cx, &view), [Some(Status::Unseen)], "and the dot of the tab says the same");
    focus(cx, handle, &view, B);
    assert!(!flagged(cx, &view, B) && !marked(cx, &view, B), "a look at the pane puts the mark out");
    pass(cx, 900);
    assert!(rings(cx, handle).is_empty(), "and the ring goes");
    assert_eq!(dots(cx, &view), [None]);
}

#[gpui_kit::test]
fn the_head_menu_of_a_browser_pane_has_the_two_lines_and_the_mark_stays_while_the_pane_is_in_front(cx: &mut TestAppContext) {
    let _front = Front::window();
    let (_guard, handle, view) = open(cx, &[&[A]], None);
    // The browser is being reached, as it is in the first moments of a window that wants it: nothing looks for the person's browser or starts one while the tab is opened.
    cx.update(|cx| view.update(cx, |ws, _| ws.browser_being_reached()));
    run(cx, handle, &view, Command::NewBrowserTab);
    let browser = cx.update(|cx| view.read(cx).front_pane_for_test().expect("a pane in front"));
    assert!(browser != A && cx.update(|cx| view.read(cx).is_browser_pane(browser)), "the pane in front is the Browser");
    let lines = head_menu(cx, handle, &view, browser);
    assert!(has(&lines, "pane-menu-mark-unread") && !has(&lines, "pane-menu-mark-read"), "the Browser has the line as every pane has it: {lines:?}");
    click(cx, handle, "pane-menu-", "pane-menu-mark-unread");
    assert!(flagged(cx, &view, browser), "the Browser pane rings");
    frames(cx, handle);
    assert!(flagged(cx, &view, browser), "in front, where it was marked, it stays marked");
    assert_eq!(dots(cx, &view), [None, Some(Status::Unseen)], "the row of its tab has the dot, and the row of the shell has none");
    go_to_tab(cx, handle, &view, 0);
    assert!(flagged(cx, &view, browser) && marked(cx, &view, browser), "the tab was left, and the mark waits");
    go_to_tab(cx, handle, &view, 1);
    assert!(!flagged(cx, &view, browser) && !marked(cx, &view, browser), "a look at the pane puts it out");
    let lines = head_menu(cx, handle, &view, browser);
    assert!(has(&lines, "pane-menu-mark-unread"), "and it can be marked again: {lines:?}");
}

#[gpui_kit::test]
fn the_menu_of_a_tab_in_the_strip_has_mark_as_unread_after_mute_tab_and_the_line_rings_the_tab_and_the_next_menu_says_mark_as_read(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_tabs(cx, TabsLayout::Horizontal, NewTabOpens::Terminal);
    right_press(cx, handle, "tab-1");
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(has(&lines, "tab-menu-mark-unread") && !has(&lines, "tab-menu-mark-read"), "the menu of a tab that rings for nobody has Mark as unread: {lines:?}");
    assert!(top_of("tab-menu-mute") < top_of("tab-menu-mark-unread"), "the line stands after Mute tab");
    assert!(top_of("tab-menu-mark-unread") < top_of("tab-menu-close"), "and before the lines that close");
    click(cx, handle, "tab-menu-", "tab-menu-mark-unread");
    assert!(flagged(cx, &workspace, 12) && !flagged(cx, &workspace, 11), "the pane of the tab that the line was asked on rings, and no other");
    assert_eq!(dots(cx, &workspace), [None, Some(Status::Unseen)], "the tab has the dot");
    right_press(cx, handle, "tab-1");
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(has(&lines, "tab-menu-mark-read") && !has(&lines, "tab-menu-mark-unread"), "the menu of a tab that rings says Mark as read: {lines:?}");
    click(cx, handle, "tab-menu-", "tab-menu-mark-read");
    assert!(!flagged(cx, &workspace, 12) && !marked(cx, &workspace, 12), "the line puts the ring out");
    assert_eq!(dots(cx, &workspace), [None, None], "and the dot goes");
}

#[gpui_kit::test]
fn the_menu_of_a_row_in_the_side_list_has_the_same_two_lines(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_tabs(cx, TabsLayout::Vertical, NewTabOpens::Terminal);
    right_press(cx, handle, "side-tab-1");
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(has(&lines, "tab-menu-mark-unread"), "the menu of a row has Mark as unread: {lines:?}");
    click(cx, handle, "tab-menu-", "tab-menu-mark-unread");
    assert!(flagged(cx, &workspace, 12) && !flagged(cx, &workspace, 11));
    assert_eq!(dots(cx, &workspace), [None, Some(Status::Unseen)]);
    right_press(cx, handle, "side-tab-1");
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(has(&lines, "tab-menu-mark-read") && !has(&lines, "tab-menu-mark-unread"), "{lines:?}");
    click(cx, handle, "tab-menu-", "tab-menu-mark-read");
    assert!(!flagged(cx, &workspace, 12));
    assert_eq!(dots(cx, &workspace), [None, None]);
}

#[gpui_kit::test]
fn the_key_and_the_row_of_the_palette_mark_the_pane_in_front_and_the_mark_waits_until_the_pane_is_left_and_looked_at(cx: &mut TestAppContext) {
    let _front = Front::window();
    let (_guard, handle, view) = open(cx, &[&[A], &[B]], None);
    cx.update(crate::app::bind_keys);
    assert!(offered(cx, &view, Command::MarkAsUnread), "the palette has the row where the pane in front can be marked");
    with(cx, handle, &view, |ws, window, cx| ws.focus_current(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes(handle, "cmd-alt-u");
    cx.run_until_parked();
    frames(cx, handle);
    assert!(flagged(cx, &view, A) && marked(cx, &view, A), "Option-Command-U marks the pane that has the keyboard, and the frames after it do not put the mark out");
    assert!(!offered(cx, &view, Command::MarkAsUnread), "the row is for a pane that can be marked, and this one rings now");
    go_to_tab(cx, handle, &view, 1);
    assert!(flagged(cx, &view, A), "the tab was left, and the mark waits");
    assert_eq!(dots(cx, &view), [Some(Status::Unseen), None], "the row of its tab has the dot");
    go_to_tab(cx, handle, &view, 0);
    assert!(!flagged(cx, &view, A) && !marked(cx, &view, A), "a look at the pane puts the mark out");
    assert!(offered(cx, &view, Command::MarkAsUnread), "and the pane can be marked again");
    run(cx, handle, &view, Command::MarkAsUnread);
    assert!(flagged(cx, &view, A) && marked(cx, &view, A), "the row of the palette does what the key does");
}

/// What the pane says in its corner now, if anything.
fn note_of(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| view.read(cx).panes.get(&pane).and_then(|entry| entry.note.as_ref().map(|note| note.text.clone())))
}

#[gpui_kit::test]
fn the_key_says_why_where_the_pane_cannot_be_marked_as_unread_and_the_palette_lists_no_row_there(cx: &mut TestAppContext) {
    let _front = Front::window();
    let (_guard, handle, view) = open(cx, &[&[A], &[B]], None);
    cx.update(crate::app::bind_keys);
    with(cx, handle, &view, |ws, window, cx| ws.focus_current(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes(handle, "cmd-alt-u");
    cx.run_until_parked();
    frames(cx, handle);
    assert!(flagged(cx, &view, A), "the first press marks the pane");
    // The pane rings now: a second press has nothing to do, and the key says why in the pane's corner.
    cx.simulate_keystrokes(handle, "cmd-alt-u");
    cx.run_until_parked();
    assert_eq!(note_of(cx, &view, A), Some(Reason::UnreadAlready.at(Spot::Notice).to_string()), "the key was heard, and the pane says why it did nothing");
    assert!(!offered(cx, &view, Command::MarkAsUnread), "and the palette has no row for a pane that is marked");
}

#[gpui_kit::test]
fn a_window_that_comes_up_rings_the_pane_that_the_file_says_was_marked_and_no_pane_that_another_server_or_computer_had(cx: &mut TestAppContext) {
    let _front = Front::window();
    let path = file_of("restore");
    let kept = path.clone();
    let (_guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let server = ws.session.server_id();
        // What the window before this one left: a pane of this computer's server, a pane of a server that has gone, and a pane of another computer.
        let mut earlier = Marks::default();
        for key in [Key::new(None, server, B), Key::new(None, server.wrapping_add(1), C), Key::new(Some("box"), server, D)] {
            earlier.put(key);
        }
        earlier.save(&kept);
        ws.unread = unread_marks::State::at(kept);
        for (ix, pane) in [A, B, C, D].into_iter().enumerate() {
            tab_of(&mut ws, &[pane], &format!("tab {ix}"), window, cx);
        }
        ws
    });
    frames(cx, handle);
    assert!(flagged(cx, &view, B) && marked(cx, &view, B), "the pane that the file names rings when the window attaches to it");
    assert!(!flagged(cx, &view, A) && !flagged(cx, &view, C) && !flagged(cx, &view, D), "and no other: a number of a server that has gone, or of another computer, is not one of these panes");
    assert_eq!(dots(cx, &view), [None, Some(Status::Unseen), None, None]);
    go_to_tab(cx, handle, &view, 1);
    assert!(!flagged(cx, &view, B) && !marked(cx, &view, B), "a look at the pane puts the mark out");
    let server = cx.update(|cx| view.read(cx).session.server_id());
    let left = Marks::load(&path);
    assert!(!left.has(&Key::new(None, server, B)), "the file lets it go");
    assert!(left.has(&Key::new(None, server.wrapping_add(1), C)) && left.has(&Key::new(Some("box"), server, D)), "and keeps what is not this window's to say: {:?}", left.keys());
}

#[gpui_kit::test]
fn a_thread_has_one_mark_as_unread_in_its_head_menu_and_it_rings_the_pane_as_the_others_do(cx: &mut TestAppContext) {
    let _front = Front::window();
    let (_guard, handle, workspace, terminal, thread) = a_terminal_and_a_thread(cx);
    hears(cx, &workspace, thread, conversation());
    show(cx, handle, &workspace, 1);
    cx.update(|cx| {
        let chat = workspace.read(cx).panes[&thread].chat.clone().expect("a pane that shows a Thread");
        chat.update(cx, |chat, cx| chat.read_to_the_end_for_test(cx));
    });
    cx.run_until_parked();
    let keys = keys_of(cx, &workspace, thread);
    let unread: Vec<&str> = keys.iter().map(String::as_str).filter(|key| matches!(*key, "mark-unread" | "mark-thread-unread")).collect();
    assert_eq!(unread, ["mark-thread-unread"], "the Thread's own line is the one: two lines with one word would be a menu that stutters: {keys:?}");
    let at = gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0));
    with(cx, handle, &workspace, |ws, window, cx| ws.line_do(LineDo::Head(HeaderMenuDo::MarkThreadUnread), thread, at, window, cx));
    frames(cx, handle);
    assert!(flagged(cx, &workspace, thread) && marked(cx, &workspace, thread), "its line rings the pane, as the line of every other pane does");
    go_to_tab(cx, handle, &workspace, 0);
    assert!(flagged(cx, &workspace, thread), "the tab was left, and the mark waits");
    let shell_keys = keys_of(cx, &workspace, terminal);
    assert!(shell_keys.iter().any(|key| key == "mark-unread") && !shell_keys.iter().any(|key| key == "mark-thread-unread"), "a Terminal has the pane's line and not the Thread's: {shell_keys:?}");
}
