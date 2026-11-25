//! F6 and Shift-F6 move the keyboard between the areas of the window with a ring, and the arrow keys walk the list of the tabs when it has the
//! keyboard (t2 and t3 of `build99_back_forward_and_worktree_clean`), through GPUI's test window and the app's own key map. A Terminal keeps F6:
//! its keys are Alt-F6 and Shift-Alt-F6.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click_at, spots, window};
use super::*;
use crate::config::TabsLayout;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, WindowOptions};
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn temp_folder(tag: &str) -> PathBuf {
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("cursio-focus-areas-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("README.md"), "# readme\n").unwrap();
    crate::os_fs::canonical(&path).unwrap_or(path)
}

/// A window of `tabs` tabs (their panes are 1, 2, ...), the first in front, the keyboard in its pane. With `vertical` the tabs are the list at
/// the left; `sessions` and `files` open those panels (with the list at the left the Sessions are its last group, opened in place: `build297_sessions_in_the_list`). The lock of the
/// registry of controls comes with it.
pub(super) fn scene(cx: &mut TestAppContext, tabs: PaneId, vertical: bool, sessions: bool, files: bool) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let guard = crate::probe::lock_window();
    let (handle, view) = scene_in_app(cx, tabs, vertical, sessions, files, true);
    (guard, handle, view)
}

/// The same for a test that holds the lock already and wants another window of the one app (the lock is not one that a thread takes twice, and the
/// app is set up once).
fn scene_in_app(cx: &mut TestAppContext, tabs: PaneId, vertical: bool, sessions: bool, files: bool, first: bool) -> (AnyWindowHandle, Entity<Workspace>) {
    let dir = temp_folder("scene");
    let (handle, view) = cx.update(|cx| {
        if first {
            gpui_kit::init(cx);
        }
        gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
            cx.new(|cx| {
                if first {
                    crate::app::bind_keys(cx);
                }
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = if vertical { TabsLayout::Vertical } else { TabsLayout::Horizontal };
                for id in 1..=tabs {
                    tab_of(&mut ws, &[id], &format!("tab {id}"), window, cx);
                }
                ws.active = 0;
                if let Some(pane) = ws.panes.get(&1) {
                    pane.terminal.update(cx, |t, _| t.cwd = Some(dir.clone()));
                }
                // The folder the panels are of: with no tree they say only `Open a folder`, and none of their stops is drawn.
                ws.files.tree = Some(files::Tree::new(dir.clone()));
                ws.files.following = Some(dir);
                ws.focus_current(window, cx);
                ws
            })
        })
        .expect("a window")
    });
    if sessions {
        press(cx, handle, "alt-cmd-s");
    }
    if files {
        press(cx, handle, "alt-cmd-f");
    }
    // The keyboard goes back to the pane, as a person's Escape does.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    press_none(cx, handle);
    (handle, view)
}

fn press_none(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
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

/// Where the keyboard is, read from the window and not from the code that moves it: the pane that has it, the stop of a list or a panel.
pub(super) fn keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> String {
    cx.update_window(handle, |_, window, cx| {
        let ws = view.read(cx);
        let pane = ws.tabs[ws.active].focused;
        if ws.panes.get(&pane).is_some_and(|pane| pane.view.read(cx).focus.is_focused(window)) {
            return "panes".to_string();
        }
        match controls::stop_here(window).as_deref() {
            Some("sessions-list") => "sessions".to_string(),
            Some("files-tree" | "changes-list") => "files".to_string(),
            Some(name) if name.starts_with("side-tab-") => "rail".to_string(),
            other => format!("elsewhere: {other:?}"),
        }
    })
    .expect("the window is open")
}

fn rings(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    spots(cx, handle, "focus-ring-").keys().cloned().collect()
}

pub(super) fn front_tab(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).active)
}

#[gpui_kit::test]
fn f6_goes_round_the_areas_from_left_to_right_and_shift_f6_goes_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, 3, true, true, true);
    assert_eq!(keyboard(cx, handle, &view), "panes", "the window begins with the keyboard in the pane");
    // A Terminal keeps F6: from the pane the way on is Alt-F6, and every other area is left by F6.
    let mut walked = Vec::new();
    press(cx, handle, "alt-f6");
    walked.push(keyboard(cx, handle, &view));
    for _ in 0..2 {
        press(cx, handle, "f6");
        walked.push(keyboard(cx, handle, &view));
    }
    // Mended to the new fact (`build297_sessions_in_the_list`, his A857, rule 8): the Sessions were an area between the list and the panes; with the list on the screen they are its last
    // group, so the round is the list, the panes and the files.
    assert_eq!(walked, ["files", "rail", "panes"], "from the panes: the files, then round the end to the list of the tabs (the sessions are its last group), and the panes again");
    // And the other way, with Shift: Shift-Alt-F6 out of the pane, Shift-F6 elsewhere.
    let mut back = Vec::new();
    press(cx, handle, "alt-shift-f6");
    back.push(keyboard(cx, handle, &view));
    for _ in 0..2 {
        press(cx, handle, "shift-f6");
        back.push(keyboard(cx, handle, &view));
    }
    assert_eq!(back, ["rail", "files", "panes"], "the same round, backwards");
}

#[gpui_kit::test]
fn a_terminal_keeps_f6_for_its_program_and_alt_f6_is_the_key_that_moves(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, 2, true, true, true);
    assert_eq!(keyboard(cx, handle, &view), "panes");
    press(cx, handle, "f6");
    assert_eq!(keyboard(cx, handle, &view), "panes", "F6 went to the program in the pane and the keyboard stayed");
    assert!(rings(cx, handle).is_empty(), "and no ring was drawn for a key that did not move anything: {:?}", rings(cx, handle));
    press(cx, handle, "shift-f6");
    assert_eq!(keyboard(cx, handle, &view), "panes", "Shift-F6 is the program's too");
    press(cx, handle, "alt-f6");
    assert_ne!(keyboard(cx, handle, &view), "panes", "Alt-F6 moves it");
}

#[gpui_kit::test]
fn the_area_that_got_the_keyboard_has_a_ring_and_a_key_or_the_pointer_takes_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, 3, true, true, true);
    press(cx, handle, "alt-f6");
    assert_eq!(rings(cx, handle), ["focus-ring-files"], "the ring is round the area that has the keyboard");
    let ring = spots(cx, handle, "focus-ring-")["focus-ring-files"];
    assert!(ring[2] > 100.0 && ring[3] > 100.0, "it has the size of the panel: {ring:?}");
    press(cx, handle, "f6");
    assert_eq!(rings(cx, handle), ["focus-ring-rail"], "the next move has the ring, and the one before has none: {:?}", rings(cx, handle));
    // Mended to the new fact (`build297_sessions_in_the_list`, his A857, rule 8): the list holds the Sessions, so the next area after it is the panes at once.
    press(cx, handle, "f6");
    assert_eq!(keyboard(cx, handle, &view), "panes");
    assert_eq!(rings(cx, handle), ["focus-ring-panes"]);
    // A key typed in the area takes the ring away: it said where the keyboard went.
    press(cx, handle, "a");
    assert!(rings(cx, handle).is_empty(), "{:?}", rings(cx, handle));
    // And so does the pointer.
    press(cx, handle, "alt-f6");
    assert_eq!(rings(cx, handle).len(), 1);
    click_at(cx, handle, 500.0, 400.0);
    assert!(rings(cx, handle).is_empty(), "a click is the pointer's: the ring goes");
}

#[gpui_kit::test]
fn an_area_that_is_not_drawn_is_passed_over_and_a_window_with_no_panel_has_two(cx: &mut TestAppContext) {
    // The files shut: from the panes the way on is round the end to the list of the tabs.
    let (_guard, handle, view) = scene(cx, 2, true, true, false);
    press(cx, handle, "alt-f6");
    assert_eq!(keyboard(cx, handle, &view), "rail", "the panel at the right is shut: it is passed over");
    // Mended to the new fact (`build297_sessions_in_the_list`, his A857, rule 8): the Sessions are opened, and they are the list's last group, so after the list the next is the pane.
    press(cx, handle, "f6");
    assert_eq!(keyboard(cx, handle, &view), "panes");
    // Tabs in the strip, no panel at all: the panes are the one area, and F6 has nowhere to go (a second window of the same app).
    let (handle, view) = scene_in_app(cx, 2, false, false, false, false);
    press(cx, handle, "alt-f6");
    assert_eq!(keyboard(cx, handle, &view), "panes");
    assert_eq!(rings(cx, handle), ["focus-ring-panes"], "the ring still says where the keyboard is");
}

#[gpui_kit::test]
fn with_the_tabs_in_the_strip_the_areas_are_the_panels_and_the_panes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, 2, false, true, true);
    let mut walked = Vec::new();
    press(cx, handle, "alt-f6");
    walked.push(keyboard(cx, handle, &view));
    for _ in 0..2 {
        press(cx, handle, "f6");
        walked.push(keyboard(cx, handle, &view));
    }
    // Mended to the new fact (his A1089a, rule 8): no panel of the Sessions stands at the left, so the cycle is the files and the panes, and the panes are where it stays.
    assert_eq!(walked, ["files", "panes", "panes"], "no list of the tabs is there to go to");
}

/// Whether the keyboard is in the filter of the foot of the list, where the key to the sessions puts it.
fn in_the_filter(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).sidebar.foot.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window))).expect("the window is open")
}

/// The past rows are part of the list for F6 (`build297_sessions_in_the_list`, his A857, R3): the Sessions are no area between the list and the panes, so F6 from the foot's filter
/// or the rows goes on as it does from a tab, to the panes, and Shift-F6 goes back to the area before the list. Mended to the new fact (his A1089a, rule 8): the group's word is gone, so
/// Escape in the filter gives the keyboard to the pane, and Down from the filter goes into the rows.
#[gpui_kit::test]
fn the_past_rows_and_the_foots_filter_are_the_list_for_f6(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, 3, true, false, true);
    // One session that is over, in the folder of the panels, for the rows to be there.
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let root = ws.files.following.clone().expect("the folder the panels are of");
            let one = crate::sessions::Past {
                product: crate::sessions::Product::Claude,
                id: "f6-past-1".into(),
                title: "A session to walk into".into(),
                cwd: root.clone(),
                at: std::time::SystemTime::now() - std::time::Duration::from_secs(300),
                file: None,
                named: false,
                archived: false,
            };
            ws.files.card.set_test_earlier(root, vec![one]);
            cx.notify();
        })
    });
    press_none(cx, handle);
    press(cx, handle, "alt-cmd-s");
    assert!(in_the_filter(cx, handle, &view), "the key took the keyboard to the foot's filter");
    press(cx, handle, "f6");
    assert_eq!(keyboard(cx, handle, &view), "panes", "F6 from the filter goes on to the panes, as from a tab");
    assert_eq!(rings(cx, handle), ["focus-ring-panes"]);
    press(cx, handle, "alt-cmd-s");
    assert!(in_the_filter(cx, handle, &view), "and the key brings the keyboard back to the filter");
    press(cx, handle, "escape");
    assert_eq!(keyboard(cx, handle, &view), "panes", "Escape in the filter gives the keyboard back to the pane");
    press(cx, handle, "alt-cmd-s");
    press(cx, handle, "down");
    assert_eq!(keyboard(cx, handle, &view), "sessions", "Down from the filter goes into the rows");
    press(cx, handle, "shift-f6");
    assert_eq!(keyboard(cx, handle, &view), "files", "Shift-F6 from the rows goes back round the end, to the files");
}

#[gpui_kit::test]
fn a_panel_with_no_folder_to_show_is_passed_over_and_the_keyboard_is_never_left_on_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, 2, true, true, true);
    // The folder goes: both panels say only `Open a folder`, and neither has a stop that the keyboard could stand on (a keyboard given to a
    // handle that no element holds hears no key at all, F6 among them).
    view.update(cx, |ws, cx| {
        ws.files.tree = None;
        cx.notify();
    });
    press_none(cx, handle);
    press(cx, handle, "alt-f6");
    assert_eq!(keyboard(cx, handle, &view), "rail", "the files are passed over: the way on from the pane is round the end to the list of the tabs");
    press(cx, handle, "f6");
    assert_eq!(keyboard(cx, handle, &view), "panes", "and the sessions are no area of their own (the list's last group): after the list of the tabs the next is the pane");
    // The changes hold the keyboard by the body of the card, whatever it says, so they are there to go to.
    view.update(cx, |ws, cx| {
        ws.files.card.view = card::View::Changes;
        cx.notify();
    });
    press_none(cx, handle);
    press(cx, handle, "alt-f6");
    assert_eq!(keyboard(cx, handle, &view), "files", "the changes panel is an area with no folder too");
    press(cx, handle, "f6");
    assert_eq!(keyboard(cx, handle, &view), "rail");
}

#[gpui_kit::test]
fn a_window_with_no_tab_has_no_area_and_f6_does_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        quiet_workspace(window, cx)
    });
    press(cx, handle, "f6");
    press(cx, handle, "shift-f6");
    press(cx, handle, "alt-f6");
    assert!(rings(cx, handle).is_empty());
    assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), 0);
}

#[gpui_kit::test]
fn f6_many_times_over_keeps_to_the_round_and_never_loses_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, 3, true, true, true);
    press(cx, handle, "alt-f6");
    for _ in 0..60 {
        press(cx, handle, "f6");
        let at = keyboard(cx, handle, &view);
        assert!(["rail", "files", "panes"].contains(&at.as_str()), "the Sessions are in the list, no stop of theirs: {at}");
        if at == "panes" {
            press(cx, handle, "alt-f6");
        }
    }
}

#[gpui_kit::test]
fn two_windows_have_each_their_own_ring(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = scene(cx, 2, true, true, true);
    let (handle_b, _view_b) = scene_in_app(cx, 2, true, true, true, false);
    press(cx, handle, "alt-f6");
    assert_eq!(rings(cx, handle).len(), 1);
    assert!(rings(cx, handle_b).is_empty(), "the ring of the first window is not the second's");
}

// ---- the list of the tabs ----------------------------------------------------------------------------------------------------------------

/// The list of the tabs has the keyboard (F6 from the pane to it).
pub(super) fn to_the_list(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    for _ in 0..4 {
        if keyboard(cx, handle, view) == "rail" {
            return;
        }
        let key = if keyboard(cx, handle, view) == "panes" { "alt-f6" } else { "f6" };
        press(cx, handle, key);
    }
    panic!("the list of the tabs did not get the keyboard: {}", keyboard(cx, handle, view));
}

pub(super) fn picked(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<usize> {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.areas.pick().and_then(|id| ws.tabs.iter().position(|tab| tab.id == id))
    })
}

#[gpui_kit::test]
fn up_and_down_move_the_pick_between_the_rows_and_return_opens_the_tab_that_is_picked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, 5, true, false, false);
    to_the_list(cx, handle, &view);
    assert_eq!(picked(cx, &view), None, "the list has the keyboard on the tab in front, nothing else is picked yet");
    press(cx, handle, "down");
    assert_eq!(picked(cx, &view), Some(1));
    press(cx, handle, "down");
    press(cx, handle, "down");
    assert_eq!(picked(cx, &view), Some(3));
    press(cx, handle, "up");
    assert_eq!(picked(cx, &view), Some(2), "Up goes one row back");
    assert_eq!(front_tab(cx, &view), 0, "a pick opens nothing: the tab in front is still the first");
    press(cx, handle, "enter");
    assert_eq!(front_tab(cx, &view), 2, "Return opens the tab that is picked");
    assert_eq!(keyboard(cx, handle, &view), "panes", "and the keyboard goes into its pane");
    assert_eq!(picked(cx, &view), None);
}

#[gpui_kit::test]
fn home_and_end_go_to_the_ends_and_escape_gives_the_keyboard_back_without_opening_anything(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, 5, true, false, false);
    to_the_list(cx, handle, &view);
    press(cx, handle, "end");
    assert_eq!(picked(cx, &view), Some(4));
    press(cx, handle, "home");
    assert_eq!(picked(cx, &view), Some(0));
    press(cx, handle, "down");
    press(cx, handle, "escape");
    assert_eq!(keyboard(cx, handle, &view), "panes", "Escape is the way back to the pane");
    assert_eq!(front_tab(cx, &view), 0, "and it opened nothing");
    assert_eq!(picked(cx, &view), None, "and the pick is let go");
}

#[gpui_kit::test]
fn the_row_that_is_picked_is_the_one_that_has_the_ring_and_the_list_holds_the_ring_while_it_has_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, 3, true, false, false);
    to_the_list(cx, handle, &view);
    assert_eq!(rings(cx, handle), ["focus-ring-rail"], "the list has the ring round it when F6 brings the keyboard to it");
    press(cx, handle, "down");
    // The key that picks a row takes the ring of the list away, and the row has its own.
    assert_eq!(picked(cx, &view), Some(1));
    // Away from the list the pick is let go.
    press(cx, handle, "escape");
    assert_eq!(picked(cx, &view), None);
}

#[gpui_kit::test]
fn the_arrow_keys_of_a_pane_are_not_the_lists_when_the_list_has_not_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, 3, true, false, false);
    press(cx, handle, "down");
    assert_eq!(keyboard(cx, handle, &view), "panes");
    assert_eq!(picked(cx, &view), None);
    assert_eq!(front_tab(cx, &view), 0);
}
