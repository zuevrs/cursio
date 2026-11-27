//! A tab of every kind torn out into a window of its own (`tab_tear.rs`, b4148), in windows of GPUI's test platform through the real input path (a press, moves with the button down, a release): a
//! shell, a Thread, a Browser, a tab of two panes and the last tab of a window. The pane in front goes with its program, which is the same one in the new window and is not started again; what
//! a chip, a row or the offer of the panes takes is still theirs; and closing the new window gives the tab back where it stood. How far a tab must be carried is `tabs::tear::AT`. How the drag
//! and the picture FEEL, and where the new window stands on a screen, are not read here.

use super::agent_window_move_tests::{seat_of, tab_panes};
use super::agent_window_tests::a_conversation;
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::config::{BrowserView, TabsHide, TabsLayout};
use crate::tabs::tear;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext, point};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What the pane of a tab is.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Shell,
    Thread,
    Browser,
}

/// How far below its chip a tab is let go of when it is to be far from the bar: past the distance that tears, with room to spare.
const FAR: f32 = tear::AT + 120.0;

/// A window with a tab for each of `kinds`, the panes `base`, `base + 1` and so on, the tab at `front` in front, the tabs in the strip or in the list as `layout` says, drawn once.
fn open(cx: &mut TestAppContext, base: PaneId, kinds: &[Kind], front: usize, layout: TabsLayout) -> Scene {
    let made = kinds.to_vec();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = layout;
        ws.config.tabs_hide = TabsHide::Never;
        // The pictures of the agent's browser, whatever the system can show: no window of these tests makes a native page.
        ws.config.browser_view = Some(BrowserView::Mirror);
        for (n, kind) in made.iter().enumerate() {
            let id = base + n as PaneId;
            match kind {
                Kind::Thread => ws.thread_for_test(id, &a_conversation(), window, cx),
                Kind::Shell | Kind::Browser => tab_of(&mut ws, &[id], &format!("tab {n}"), window, cx),
            }
        }
        ws.active = front;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            for (n, kind) in kinds.iter().enumerate() {
                if *kind == Kind::Browser {
                    // The browser is being reached: the window does not look for the person's own browser, nor start one.
                    ws.browser_being_reached();
                    ws.make_browser(base + n as PaneId, window, cx);
                }
            }
        });
    })
    .expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseDownEvent { button: MouseButton::Left, position: point(gpui_kit::px(x), gpui_kit::px(y)), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn glide(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseMoveEvent { position: point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: Some(MouseButton::Left), modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The button is let go, and the frames after it are drawn.
fn release(cx: &mut TestAppContext, handle: AnyWindowHandle, at: (f32, f32)) {
    let_go(cx, handle, at);
    settle(cx, handle);
}

/// The button is let go and nothing is drawn after it: the window of a test that was left with no tab has nothing to draw until the shell has decided what it shows.
fn let_go(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseUpEvent { button: MouseButton::Left, position: point(gpui_kit::px(x), gpui_kit::px(y)), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(event.to_platform_input(), cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The controls of the window that are drawn with a name that starts with `prefix`, with their boxes.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> BTreeMap<String, [f32; 4]> {
    spots(cx, handle, prefix)
}

/// The middle of the control `name` among `boxes`.
fn middle(boxes: &BTreeMap<String, [f32; 4]>, name: &str) -> (f32, f32) {
    let [x, y, w, h] = *boxes.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", boxes.keys().collect::<Vec<_>>()));
    (x + w / 2.0, y + h / 2.0)
}

/// The control at `start` is taken up and carried a little way.
fn pick_up(cx: &mut TestAppContext, handle: AnyWindowHandle, start: (f32, f32)) {
    press(cx, handle, start);
    glide(cx, handle, (start.0 + 6.0, start.1));
    glide(cx, handle, (start.0 + 10.0, start.1));
}

/// The chip `name` is taken up and carried far below the strip, over the panes: where it is, the pointer is.
fn carry_far_below(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32) {
    let start = middle(&boxes(cx, handle, "tab-"), name);
    pick_up(cx, handle, start);
    let far = (start.0 + 10.0, start.1 + FAR);
    glide(cx, handle, far);
    far
}

fn windows_open(cx: &mut TestAppContext) -> usize {
    cx.update(|cx| cx.windows().len())
}

/// The program of the pane `id` of a window: the one entity that is the program wherever the pane is shown.
fn terminal_in(cx: &mut TestAppContext, ws: &Entity<Workspace>, id: PaneId) -> Entity<Terminal> {
    cx.update(|cx| ws.read(cx).panes[&id].terminal.clone())
}

/// How many of these windows hold the pane `id`.
fn holders(cx: &mut TestAppContext, id: PaneId, workspaces: &[&Entity<Workspace>]) -> usize {
    cx.update(|cx| workspaces.iter().filter(|workspace| workspace.read(cx).panes.contains_key(&id)).count())
}

/// The pane that has the keyboard in the tab in front.
fn in_front(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = ws.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// Closes the window as the red button does, and as the system then removes it.
fn press_the_red_button(cx: &mut TestAppContext, window: AnyWindowHandle) {
    assert!(gpui_kit::VisualTestContext::from_window(window, cx).simulate_close(), "the window is let close");
    let _ = cx.update_window(window, |_, window, _| window.remove_window());
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_tab_of_a_screen_let_go_far_below_the_strip_is_a_window_of_its_own_and_the_program_is_the_same(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, 9810, &[Kind::Shell; 3], 0, TabsLayout::Horizontal);
    let terminal = terminal_in(cx, &view, 9810);
    let windows = windows_open(cx);
    let far = carry_far_below(cx, handle, "tab-0");
    release(cx, handle, far);
    let (_, torn) = seat_of(cx, &view, 9810);
    assert_eq!(windows_open(cx), windows + 1, "one window was made");
    assert_eq!(tab_panes(cx, &view), vec![vec![9811], vec![9812]], "the tab left the strip and the others stayed");
    assert_eq!(tab_panes(cx, &torn), vec![vec![9810]], "the new window has the one pane");
    for id in [9810, 9811, 9812] {
        assert_eq!(holders(cx, id, &[&view, &torn]), 1, "pane {id} is held by one window and by none other");
    }
    assert_eq!(in_front(cx, &view), 9811, "the tab that stood after it comes to the front, as when the tab is closed");
    let there = terminal_in(cx, &torn, 9810);
    assert_eq!(there.entity_id(), terminal.entity_id(), "it is the same program, not another one that was started");
    cx.update(|cx| assert!(there.read(cx).exited.is_none() && there.read(cx).ended().is_none(), "the move did not end the program"));
}

#[gpui_kit::test]
fn a_thread_goes_with_its_words_and_is_a_thread_in_the_new_window(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, 9880, &[Kind::Shell, Kind::Thread, Kind::Shell], 1, TabsLayout::Horizontal);
    let terminal = terminal_in(cx, &view, 9881);
    let said = cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len()));
    assert!(said > 0, "the Thread has words");
    let far = carry_far_below(cx, handle, "tab-1");
    release(cx, handle, far);
    let (_, torn) = seat_of(cx, &view, 9881);
    assert_eq!(tab_panes(cx, &view), vec![vec![9880], vec![9882]]);
    let there = terminal_in(cx, &torn, 9881);
    assert_eq!(there.entity_id(), terminal.entity_id(), "the same program");
    cx.update(|cx| {
        assert!(torn.read(cx).panes[&9881].chat.is_some(), "the Thread is shown in the new window");
        assert_eq!(there.read(cx).chat().map_or(0, |log| log.items.len()), said, "with every word it had: the log is the program's, and it was not started again");
        assert!(there.read(cx).exited.is_none() && there.read(cx).ended().is_none());
    });
}

#[gpui_kit::test]
fn a_browser_goes_as_the_browser_and_is_saved_and_given_back_as_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, 9890, &[Kind::Shell, Kind::Browser, Kind::Shell], 1, TabsLayout::Horizontal);
    cx.update(|cx| assert!(view.read(cx).panes[&9891].browser.is_some(), "the middle tab is the Browser"));
    let far = carry_far_below(cx, handle, "tab-1");
    release(cx, handle, far);
    let (torn_handle, torn) = seat_of(cx, &view, 9891);
    cx.update(|cx| {
        assert!(torn.read(cx).panes[&9891].browser.is_some(), "it is the Browser in the new window");
        assert!(!view.read(cx).panes.contains_key(&9891), "and it is not in the window it left");
        assert_eq!(view.read(cx).browsers_saved(), vec![9891], "the layout that is saved still says that the tab that is out is the Browser");
    });
    assert_eq!(tab_panes(cx, &view), vec![vec![9890], vec![9892]]);
    press_the_red_button(cx, torn_handle);
    assert_eq!(tab_panes(cx, &view), vec![vec![9890], vec![9891], vec![9892]], "it is back between the two it stood between");
    cx.update(|cx| {
        assert!(view.read(cx).panes[&9891].browser.is_some(), "and it is the Browser again");
        assert!(view.read(cx).moved.is_empty());
    });
}

#[gpui_kit::test]
fn a_tab_of_two_panes_sends_the_pane_in_front_and_the_others_stay_as_the_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs_hide = TabsHide::Never;
        tab_of(&mut ws, &[9960, 9961], "two", window, cx);
        tab_of(&mut ws, &[9962], "one", window, cx);
        ws.active = 0;
        ws
    });
    settle(cx, handle);
    assert_eq!(in_front(cx, &view), 9960, "the first of the two panes has the keyboard");
    let far = carry_far_below(cx, handle, "tab-0");
    release(cx, handle, far);
    let (torn_handle, torn) = seat_of(cx, &view, 9960);
    assert_eq!(tab_panes(cx, &torn), vec![vec![9960]], "the pane in front is the new window");
    assert_eq!(tab_panes(cx, &view), vec![vec![9961], vec![9962]], "the pane beside it stays as the tab, and no other tab was touched");
    assert_eq!(in_front(cx, &view), 9961, "the tab is in front still, with the pane that is left");
    press_the_red_button(cx, torn_handle);
    assert_eq!(tab_panes(cx, &view), vec![vec![9960], vec![9961], vec![9962]], "closing the new window gives the pane back as a tab at the place its tab stood");
}

#[gpui_kit::test]
fn the_only_tab_of_a_window_can_be_torn_out_and_the_window_is_left_for_the_shell_to_decide(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, 9900, &[Kind::Shell], 0, TabsLayout::Horizontal);
    let told = Rc::new(Cell::new(0));
    let heard = told.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &WorkspaceEvent, _| {
            if matches!(event, WorkspaceEvent::Emptied) {
                heard.set(heard.get() + 1);
            }
        })
        .detach();
    });
    let far = carry_far_below(cx, handle, "tab-0");
    let_go(cx, handle, far);
    assert_eq!(told.get(), 1, "the window has no tab left, and says it once: the shell decides what it shows");
    cx.update(|cx| assert!(view.read(cx).tabs.is_empty()));
    let (_, torn) = seat_of(cx, &view, 9900);
    assert_eq!(tab_panes(cx, &torn), vec![vec![9900]], "the tab is in its own window");
}

#[gpui_kit::test]
fn a_tab_let_go_near_the_strip_is_not_torn_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, 9820, &[Kind::Shell; 3], 0, TabsLayout::Horizontal);
    let windows = windows_open(cx);
    let [x, y, w, h] = boxes(cx, handle, "tab-")["tab-0"];
    pick_up(cx, handle, (x + w / 2.0, y + h / 2.0));
    let near = (x + w / 2.0 + 10.0, y + h + 8.0);
    glide(cx, handle, near);
    release(cx, handle, near);
    assert_eq!(windows_open(cx), windows, "no window was made");
    assert_eq!(tab_panes(cx, &view), vec![vec![9820], vec![9821], vec![9822]], "and the tabs are where they were");
    cx.update(|cx| assert!(view.read(cx).moved.is_empty()));
}

#[gpui_kit::test]
fn a_tab_that_is_not_in_front_and_is_let_go_over_the_panes_still_goes_into_the_tab_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, 9830, &[Kind::Shell; 3], 0, TabsLayout::Horizontal);
    let windows = windows_open(cx);
    let start = middle(&boxes(cx, handle, "tab-"), "tab-2");
    pick_up(cx, handle, start);
    let over = middle(&boxes(cx, handle, "tab-offer"), "tab-offer");
    glide(cx, handle, over);
    release(cx, handle, over);
    assert_eq!(windows_open(cx), windows, "no window was made: the offer of the panes took the tab first");
    assert_eq!(tab_panes(cx, &view), vec![vec![9830, 9832], vec![9831]], "the tab went into the tab in front, as before");
    cx.update(|cx| assert!(view.read(cx).moved.is_empty()));
}

#[gpui_kit::test]
fn a_tab_let_go_outside_the_window_is_torn_out_even_when_it_is_not_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, 9840, &[Kind::Shell; 3], 0, TabsLayout::Horizontal);
    let windows = windows_open(cx);
    let start = middle(&boxes(cx, handle, "tab-"), "tab-2");
    pick_up(cx, handle, start);
    // Above the window, which no bar and no offer reaches.
    let outside = (start.0, -FAR);
    glide(cx, handle, outside);
    release(cx, handle, outside);
    let (_, torn) = seat_of(cx, &view, 9842);
    assert_eq!(windows_open(cx), windows + 1);
    assert_eq!(tab_panes(cx, &view), vec![vec![9840], vec![9841]], "the tab that was behind left, and the others stayed");
    assert_eq!(tab_panes(cx, &torn), vec![vec![9842]]);
    assert_eq!(in_front(cx, &view), 9840, "the tab in front is still the tab in front");
}

#[gpui_kit::test]
fn a_tab_taken_far_and_brought_back_into_the_strip_is_put_where_the_strip_puts_it_and_not_torn_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, 9850, &[Kind::Shell; 3], 0, TabsLayout::Horizontal);
    let windows = windows_open(cx);
    carry_far_below(cx, handle, "tab-0");
    let back = middle(&boxes(cx, handle, "tab-"), "tab-2");
    glide(cx, handle, back);
    release(cx, handle, back);
    assert_eq!(windows_open(cx), windows, "a chip took the tab: it was far from the strip a moment ago, and is not any more");
    let mut held: Vec<PaneId> = tab_panes(cx, &view).into_iter().flatten().collect();
    held.sort_unstable();
    assert_eq!(held, vec![9850, 9851, 9852], "every tab is still in the window");
    cx.update(|cx| assert!(view.read(cx).moved.is_empty()));
}

#[gpui_kit::test]
fn a_drag_that_was_given_up_tears_nothing_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, 9860, &[Kind::Shell; 3], 0, TabsLayout::Horizontal);
    let windows = windows_open(cx);
    let far = carry_far_below(cx, handle, "tab-0");
    // Escape lets the carry go (`panes.rs`): no tab is carried when the button comes up.
    assert!(cx.update_window(handle, |_, window, cx| cx.stop_active_drag(window)).expect("the window is open"), "a drag was on");
    release(cx, handle, far);
    assert_eq!(windows_open(cx), windows, "nothing was made");
    assert_eq!(tab_panes(cx, &view), vec![vec![9860], vec![9861], vec![9862]]);
}

#[gpui_kit::test]
fn a_row_of_the_list_let_go_beyond_the_column_is_torn_out_and_one_let_go_in_it_is_not(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, 9870, &[Kind::Shell, Kind::Browser, Kind::Shell], 0, TabsLayout::Vertical);
    let windows = windows_open(cx);
    let rows = boxes(cx, handle, "side-tab-");
    let start = middle(&rows, "side-tab-0");
    // In the column, on its own row: the drop is the row's, and nothing changes.
    pick_up(cx, handle, start);
    release(cx, handle, (start.0 + 10.0, start.1));
    assert_eq!(windows_open(cx), windows, "no window was made");
    assert_eq!(tab_panes(cx, &view), vec![vec![9870], vec![9871], vec![9872]]);
    // Far from the column, to its side, over the panes: the tab in front has no offer there. The pill is the picture of the window while it is carried.
    let [x, y, w, h] = boxes(cx, handle, "side-tab-")["side-tab-0"];
    let start = (x + w / 2.0, y + h / 2.0);
    pick_up(cx, handle, start);
    let far = (x + w + tear::AT + 120.0, start.1);
    glide(cx, handle, far);
    assert!(!boxes(cx, handle, "tab-tear").is_empty(), "the pill of a row far from the list is the window it would become");
    release(cx, handle, far);
    let (_, torn) = seat_of(cx, &view, 9870);
    assert_eq!(windows_open(cx), windows + 1, "one window was made");
    assert_eq!(tab_panes(cx, &view), vec![vec![9871], vec![9872]]);
    assert_eq!(tab_panes(cx, &torn), vec![vec![9870]]);
}

#[gpui_kit::test]
fn the_picture_of_a_window_follows_the_tab_of_a_screen(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _) = open(cx, 9700, &[Kind::Shell; 2], 0, TabsLayout::Horizontal);
    let start = middle(&boxes(cx, handle, "tab-"), "tab-0");
    pick_up(cx, handle, start);
    assert!(!boxes(cx, handle, "tab-ghost").is_empty() && boxes(cx, handle, "tab-tear").is_empty(), "carried along the strip it is a chip");
    glide(cx, handle, (start.0 + 10.0, start.1 + FAR));
    assert!(boxes(cx, handle, "tab-ghost").is_empty() && !boxes(cx, handle, "tab-tear").is_empty(), "carried far it is the window it would become");
}

#[gpui_kit::test]
fn the_picture_of_a_window_follows_the_tab_of_a_browser(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _) = open(cx, 9710, &[Kind::Browser, Kind::Shell], 0, TabsLayout::Horizontal);
    let start = middle(&boxes(cx, handle, "tab-"), "tab-0");
    pick_up(cx, handle, start);
    assert!(!boxes(cx, handle, "tab-ghost").is_empty() && boxes(cx, handle, "tab-tear").is_empty(), "carried along the strip it is a chip");
    glide(cx, handle, (start.0 + 10.0, start.1 + FAR));
    assert!(boxes(cx, handle, "tab-ghost").is_empty() && !boxes(cx, handle, "tab-tear").is_empty(), "carried far it is the window it would become");
}

#[gpui_kit::test]
fn the_window_of_a_torn_tab_gives_it_back_where_it_stood_when_it_is_closed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, 9920, &[Kind::Shell; 3], 1, TabsLayout::Horizontal);
    let far = carry_far_below(cx, handle, "tab-1");
    release(cx, handle, far);
    let (torn_handle, _) = seat_of(cx, &view, 9921);
    assert_eq!(tab_panes(cx, &view), vec![vec![9920], vec![9922]]);
    press_the_red_button(cx, torn_handle);
    assert!(torn_handle.update(cx, |_, _, _| ()).is_err(), "the window is gone");
    assert_eq!(tab_panes(cx, &view), vec![vec![9920], vec![9921], vec![9922]], "the tab is back between the two it stood between");
    assert_eq!(in_front(cx, &view), 9921, "and it is the tab in front");
    cx.update(|cx| assert!(view.read(cx).moved.is_empty(), "nothing is out any more"));
}

#[gpui_kit::test]
fn the_window_of_a_torn_tab_goes_when_its_program_ends(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, 9930, &[Kind::Shell; 3], 1, TabsLayout::Horizontal);
    let far = carry_far_below(cx, handle, "tab-1");
    release(cx, handle, far);
    let (torn_handle, _) = seat_of(cx, &view, 9931);
    let _ = handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.on_news(News::Gone(9931), window, cx)));
    cx.run_until_parked();
    assert!(torn_handle.update(cx, |_, _, _| ()).is_err(), "the window that held the last tab of a program that is gone is gone");
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.moved.is_empty(), "and the place of its tab is let go of");
        assert_eq!(ws.tabs.len(), 2);
    });
}

#[gpui_kit::test]
fn a_tab_is_torn_out_whatever_it_holds_except_a_start_page_and_a_window_that_holds_one_does_not_pass_it_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, 9940, &[Kind::Shell, Kind::Thread, Kind::Browser], 1, TabsLayout::Horizontal);
    let tabs: Vec<u64> = cx.update(|cx| view.read(cx).tabs.iter().map(|tab| tab.id).collect());
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(tabs.iter().all(|tab| ws.can_tear(*tab)), "a screen, a Thread and a Browser are all torn out");
        assert!(!ws.can_tear(u64::MAX), "a tab that is not here cannot be");
    });
    let at = point(gpui_kit::px(300.0), gpui_kit::px(300.0));
    let torn = handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.tear_off(u64::MAX, at, window, cx))).expect("the window is open");
    assert!(!torn, "a tab that is not here is not torn out");
    // The window that holds a torn tab gives it back when it is closed, and does not pass it on.
    let far = carry_far_below(cx, handle, "tab-1");
    release(cx, handle, far);
    let (_, torn) = seat_of(cx, &view, 9941);
    cx.update(|cx| {
        let ws = torn.read(cx);
        let tab = ws.tabs[0].id;
        assert!(!ws.can_tear(tab), "the window of a torn tab holds it");
    });
    // The page of a new tab has no program to move (nothing is drawn after it is made one).
    cx.update(|cx| {
        view.update(cx, |ws, _| {
            if let Some(pane) = ws.panes.get_mut(&9940) {
                pane.page = true;
            }
        })
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        let page = ws.tabs.iter().find(|tab| tab.focused == 9940).map(|tab| tab.id).expect("the tab of the page");
        assert!(!ws.can_tear(page), "the page of a new tab cannot be torn out");
    });
}
