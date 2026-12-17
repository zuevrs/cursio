//! The mark of a spoken conversation that stands still in a Thread that is out of sight (`tab_call.rs`): where it is drawn, where a press on it goes, and that it follows the Thread when its pane is
//! moved or goes when it is closed. The conversation is a stand-in: only what the window is told of it (`Held`, which `voice_set_bar` makes from the strip) is real, so nothing is heard, said or sent. What
//! the engine does with the pause and with the return is held in `shell/call/tests/paused.rs`, with the real engine and stand-ins for the devices.

use super::door_tests::{quiet_workspace, tab_of};
use super::float_window_tests::run;
use super::popover_kit::{click, drawn, window};
use super::tab_call::Held;
use super::*;
use crate::chat::Event;
use crate::config::{TabsHide, TabsLayout};
use crate::testkit::steps::settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The Thread that the conversation is held in, the one in front when the window opens, and the one in the second tab beside it.
const FRONT: PaneId = 1;
const HELD: PaneId = 2;
const BESIDE: PaneId = 3;
const THIRD: PaneId = 4;

type View = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What the program of a pane tells, as the pump of the pane does: the events, and the one `notify` that ends a batch of them.
fn tell(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, events: &[Event]) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(events, cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// Three tabs: the first of the Thread `FRONT`, the second of `HELD` and `BESIDE`, the third of `THIRD`, every pane a Thread, the first tab in front, and the tabs where `layout` puts them. The conversation
/// stands still in `HELD`.
fn scene(cx: &mut TestAppContext, layout: TabsLayout) -> View {
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = layout;
        ws.config.tabs_hide = TabsHide::Never;
        tab_of(&mut ws, &[FRONT], "front", window, cx);
        tab_of(&mut ws, &[HELD, BESIDE], "held", window, cx);
        tab_of(&mut ws, &[THIRD], "third", window, cx);
        ws.active = 0;
        ws.call_held = Some(Held { pane: HELD, agent: "Claude Code".into() });
        ws.focus_current(window, cx);
        ws
    });
    for pane in [FRONT, HELD, BESIDE, THIRD] {
        let hello = Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("tab-call-{pane}")) };
        tell(cx, &workspace, pane, &[Event::Reset, hello]);
    }
    settle(cx, handle);
    (guard, handle, workspace)
}

/// The prefix of the names that a mark has in a list of tabs of this layout.
fn prefix_of(layout: TabsLayout) -> &'static str {
    match layout {
        TabsLayout::Vertical => "side-call-",
        _ => "tab-call-",
    }
}

fn read<R>(cx: &mut TestAppContext, view: &Entity<Workspace>, look: impl FnOnce(&Workspace) -> R) -> R {
    cx.update(|cx| look(view.read(cx)))
}

fn go_to(cx: &mut TestAppContext, (_, handle, view): &View, ix: usize) {
    run(cx, *handle, view, |ws, window, cx| ws.select_tab_at(ix, window, cx));
}

fn marks(cx: &mut TestAppContext, (_, handle, _): &View, layout: TabsLayout) -> Vec<String> {
    drawn(cx, *handle, prefix_of(layout))
}

fn wears_the_mark(cx: &mut TestAppContext, layout: TabsLayout) {
    let view = scene(cx, layout);
    let prefix = prefix_of(layout);
    assert_eq!(marks(cx, &view, layout), [format!("{prefix}1")], "the tab of the Thread says it, and no other tab does");
    go_to(cx, &view, 1);
    assert!(marks(cx, &view, layout).is_empty(), "the Thread is in front, and its strip says what there is to say");
    go_to(cx, &view, 2);
    assert_eq!(marks(cx, &view, layout), [format!("{prefix}1")], "it is out of sight again");
}

#[gpui_kit::test]
fn the_tab_of_a_thread_that_is_out_of_sight_wears_the_mark_along_the_strip(cx: &mut TestAppContext) {
    wears_the_mark(cx, TabsLayout::Horizontal);
}

#[gpui_kit::test]
fn the_row_of_a_thread_that_is_out_of_sight_wears_the_mark_in_the_list(cx: &mut TestAppContext) {
    wears_the_mark(cx, TabsLayout::Vertical);
}

fn press_goes_back(cx: &mut TestAppContext, layout: TabsLayout) {
    let view = scene(cx, layout);
    let (_, handle, workspace) = &view;
    // Another pane of the Thread's tab is zoomed over it, and the person is in another tab.
    run(cx, *handle, workspace, |ws, _, _| ws.tabs[1].zoomed = Some(BESIDE));
    let before = read(cx, workspace, |ws| ws.call_held.clone());
    assert!(!read(cx, workspace, |ws| ws.voice_pane_in_front(HELD)));
    click(cx, *handle, prefix_of(layout), &format!("{}1", prefix_of(layout)));
    read(cx, workspace, |ws| {
        assert_eq!(ws.active, 1, "its tab is in front");
        assert_eq!(ws.tabs[1].zoomed, None, "the pane that was zoomed over it is let go of");
        assert_eq!(ws.tabs[1].focused, HELD, "the Thread has the keyboard");
        assert!(ws.voice_pane_in_front(HELD));
        assert_eq!(ws.call_held, before, "the conversation was not asked anything: it is as paused as it was");
    });
    assert!(marks(cx, &view, layout).is_empty(), "the Thread is in sight, so the mark has nothing to say");
}

#[gpui_kit::test]
fn a_press_on_the_mark_brings_the_thread_to_the_front_and_leaves_the_conversation_as_it_was_along_the_strip(cx: &mut TestAppContext) {
    press_goes_back(cx, TabsLayout::Horizontal);
}

#[gpui_kit::test]
fn a_press_on_the_mark_brings_the_thread_to_the_front_and_leaves_the_conversation_as_it_was_in_the_list(cx: &mut TestAppContext) {
    press_goes_back(cx, TabsLayout::Vertical);
}

fn follows_the_pane(cx: &mut TestAppContext, layout: TabsLayout) {
    let view = scene(cx, layout);
    let (_, handle, workspace) = &view;
    let third = read(cx, workspace, |ws| ws.tabs[2].id);
    run(cx, *handle, workspace, move |ws, window, cx| ws.move_pane_to_tab(HELD, third, false, window, cx));
    // The move goes to the tab with the pane, where the Thread is in sight: the person goes back to the first tab.
    go_to(cx, &view, 0);
    let prefix = prefix_of(layout);
    assert_eq!(marks(cx, &view, layout), [format!("{prefix}2")], "the mark stands on the tab that holds the Thread now, and the tab that it left has none");
    click(cx, *handle, prefix, &format!("{prefix}2"));
    read(cx, workspace, |ws| {
        assert_eq!(ws.tab_of_pane(HELD), Some(ws.active), "the press goes where the Thread is now");
        assert!(ws.voice_pane_in_front(HELD));
    });
}

#[gpui_kit::test]
fn the_mark_goes_with_the_pane_to_another_tab_and_none_is_left_behind_along_the_strip(cx: &mut TestAppContext) {
    follows_the_pane(cx, TabsLayout::Horizontal);
}

#[gpui_kit::test]
fn the_mark_goes_with_the_pane_to_another_tab_and_none_is_left_behind_in_the_list(cx: &mut TestAppContext) {
    follows_the_pane(cx, TabsLayout::Vertical);
}

fn closed(cx: &mut TestAppContext, layout: TabsLayout) {
    let view = scene(cx, layout);
    let (_, handle, workspace) = &view;
    run(cx, *handle, workspace, |ws, window, cx| ws.close_pane_of_test(HELD, window, cx));
    assert!(marks(cx, &view, layout).is_empty(), "nothing says that a conversation waits in a Thread that is gone");
    let (moved, answer) = run(cx, *handle, workspace, |ws, window, cx| (ws.active, ws.voice_return(window, cx)));
    assert!(!answer, "there is no Thread to go to");
    assert_eq!(read(cx, workspace, |ws| ws.active), moved, "and no tab was taken for it");
}

#[gpui_kit::test]
fn a_thread_that_was_closed_leaves_no_mark_and_a_press_has_nowhere_to_go_along_the_strip(cx: &mut TestAppContext) {
    closed(cx, TabsLayout::Horizontal);
}

#[gpui_kit::test]
fn a_thread_that_was_closed_leaves_no_mark_and_a_press_has_nowhere_to_go_in_the_list(cx: &mut TestAppContext) {
    closed(cx, TabsLayout::Vertical);
}

#[gpui_kit::test]
fn a_pinned_chip_wears_the_mark_at_the_foot_of_its_tile_and_a_press_on_it_is_the_marks_and_not_the_tiles(cx: &mut TestAppContext) {
    let view = scene(cx, TabsLayout::Horizontal);
    let (_, handle, workspace) = &view;
    // The pane that has the keyboard in the tab is the one the tile stands for: a press on the tile would bring that one, and the mark is for the Thread of the conversation.
    run(cx, *handle, workspace, |ws, _, _| {
        ws.tabs[1].pinned = true;
        ws.tabs[1].focused = BESIDE;
    });
    assert_eq!(marks(cx, &view, TabsLayout::Horizontal), ["tab-call-1"], "a chip that is only a tile has the mark too");
    click(cx, *handle, "tab-call-", "tab-call-1");
    read(cx, workspace, |ws| {
        assert_eq!(ws.active, 1);
        assert_eq!(ws.tabs[1].focused, HELD, "the press went to the Thread of the conversation, and the tile did not take it for the pane it stands for");
        assert!(ws.voice_pane_in_front(HELD));
    });
}

#[gpui_kit::test]
fn a_thread_that_shows_the_screen_of_its_agent_is_out_of_sight_though_its_tab_is_in_front(cx: &mut TestAppContext) {
    let view = scene(cx, TabsLayout::Horizontal);
    let (_, handle, workspace) = &view;
    go_to(cx, &view, 1);
    assert!(read(cx, workspace, |ws| ws.call_away_at(1).is_none()));
    run(cx, *handle, workspace, |ws, _, _| ws.panes.get_mut(&HELD).expect("the pane is there").chat_shown = false);
    assert!(read(cx, workspace, |ws| ws.call_away_at(1).is_some()), "the Thread is not what the pane shows: the strip is not in sight");
    run(cx, *handle, workspace, |ws, _, _| ws.panes.get_mut(&HELD).expect("the pane is there").chat_shown = true);
    assert!(read(cx, workspace, |ws| ws.call_away_at(1).is_none()));
}

#[gpui_kit::test]
fn a_float_that_is_put_away_is_out_of_sight_and_the_press_brings_it_back(cx: &mut TestAppContext) {
    let view = scene(cx, TabsLayout::Horizontal);
    let (_, handle, workspace) = &view;
    go_to(cx, &view, 1);
    run(cx, *handle, workspace, |ws, window, cx| {
        ws.tabs[1].focused = HELD;
        assert!(ws.pop_out(HELD, window, cx), "the Thread floats over its tab");
    });
    assert!(read(cx, workspace, |ws| ws.voice_pane_in_front(HELD)), "a float that is up is in sight");
    run(cx, *handle, workspace, |ws, window, cx| assert!(ws.minimize_float(HELD, window, cx)));
    assert!(read(cx, workspace, |ws| ws.call_away_at(1).is_some()), "a float that is put away shows no strip");
    go_to(cx, &view, 0);
    run(cx, *handle, workspace, |ws, window, cx| assert!(ws.voice_return(window, cx)));
    read(cx, workspace, |ws| {
        assert_eq!(ws.active, 1);
        assert!(!ws.float.is_minimized(ws.tabs[1].id, HELD), "the float is back where it was");
        assert!(ws.voice_pane_in_front(HELD));
    });
}

/// The project folder that a tab is kept with.
fn root(name: &str) -> PathBuf {
    PathBuf::from("/tmp").join(format!("tab-call-{name}"))
}

#[gpui_kit::test]
fn the_chip_of_a_folded_project_says_it_and_a_press_opens_the_project_and_goes_to_the_thread(cx: &mut TestAppContext) {
    let view = scene(cx, TabsLayout::Horizontal);
    let (_, handle, workspace) = &view;
    run(cx, *handle, workspace, |ws, _, _| {
        ws.tabs[0].kept_with = Some(root("front"));
        ws.tabs[1].kept_with = Some(root("held"));
        let held = ws.tab_root_at(1).expect("the tab is in a project");
        ws.folded.insert(held);
    });
    assert_eq!(marks(cx, &view, TabsLayout::Horizontal), Vec::<String>::new(), "the tab is folded away: it has no pill to wear the mark");
    assert_eq!(drawn(cx, *handle, "tab-folded-call-"), ["tab-folded-call-1"], "the chip that stands for it does");
    click(cx, *handle, "tab-folded-call-", "tab-folded-call-1");
    read(cx, workspace, |ws| {
        assert!(ws.folded.is_empty(), "the project is open");
        assert_eq!(ws.active, 1);
        assert!(ws.voice_pane_in_front(HELD));
    });
}

#[gpui_kit::test]
fn a_fold_of_the_list_keeps_the_row_of_the_tab_whose_thread_waits_and_puts_away_the_others(cx: &mut TestAppContext) {
    let view = scene(cx, TabsLayout::Vertical);
    let (_, handle, workspace) = &view;
    run(cx, *handle, workspace, |ws, _, _| {
        ws.tabs[0].kept_with = Some(root("front"));
        for ix in [1, 2] {
            ws.tabs[ix].kept_with = Some(root("held"));
        }
        let held = ws.tab_root_at(1).expect("the tab is in a project");
        ws.folded.insert(held);
    });
    assert_eq!(drawn(cx, *handle, "side-call-"), ["side-call-1"], "the row stays, with its mark");
    let rows = drawn(cx, *handle, "side-tab-");
    assert!(rows.contains(&"side-tab-1".to_string()) && !rows.contains(&"side-tab-2".to_string()), "the tab that is quiet is put away: {rows:?}");
    run(cx, *handle, workspace, |ws, _, cx| {
        ws.call_held = None;
        cx.notify();
    });
    settle(cx, *handle);
    let rows = drawn(cx, *handle, "side-tab-");
    assert!(!rows.contains(&"side-tab-1".to_string()), "with no conversation that waits there, it is put away as a quiet tab is: {rows:?}");
}
