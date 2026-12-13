//! The drawer at the left edge of a list that was put away by hand (his A964b, 2026-11-17): the pointer at the edge brings the list out over the window as it was put away, for as long
//! as the pointer stays, and it goes again 400 ms after the pointer has left, as the list that hides itself does (`tabs_hide = "auto"`, `sidebar_hide_tests.rs`). What put the list away is
//! still the window's own memory (`SidebarState::away`: the head's button, the palette, the View menu or the swipe), so the panes do not move for the drawer, `tabs_hide` is not touched,
//! and the ways back into the layout are the ones they were. The rule itself is pinned in `sidebar::hide`; this file pins what the window does with it where a hand put the list away:
//! the edge and its 400 ms, Escape and a press in a pane, the menu and the card of a tab, the corner's row that is the pill's, the two windows that have no edge (under 480 points, the
//! tabs along the top), the window that has both reasons for a drawer, and the words a scripted run reads. The windows are GPUI's test platform; nothing is saved anywhere.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::spots;
use super::*;
use crate::config::{ChromeShows, ChromeWhenListAway, PaneStyle, SidebarSwipe, TabsHide, TabsLayout, TabsSide};
use crate::sidebar as model;
use crate::sidebar::hide::{Cause, EDGE, LEAVE};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, Modifiers, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, ScrollDelta, ScrollEvent, ScrollSource, TestAppContext,
    TouchPhase,
};
use std::time::Duration;
use crate::testkit::steps::{motion, send, settle_clock as settle};

/// The one gutter of a Mac's window (`design::GLASS_GUTTER`): the panes of a list that is put away begin this far from the window's edge, with the drawer up or not.
const GUTTER: f32 = crate::design::GLASS_GUTTER;

/// Where the pointer rests to bring the drawer (inside the edge of six points), and the places that the tests move it to: a place over the list when it is in the layout (it is
/// `model::WIDTH` wide at rest), a place in the drawer, a place over the panes, and the middle of the window's height.
const AT_THE_EDGE: f32 = 2.0;
const OVER_THE_LIST: f32 = 120.0;
const IN_THE_DRAWER: f32 = 100.0;
const OVER_THE_PANES: f32 = 600.0;
const MIDDLE: f32 = 300.0;

/// Where a hand of the swipe begins to bring the list from the left edge (the band of `sidebar::swipe`).
const SWIPE_FROM_THE_EDGE: f32 = 6.0;

/// The window lock of a test of this file, and the pin of the motion clock (as `sidebar_hide_tests::Held`): the process's flag for motion is put back when the test ends, well or not,
/// and the drawer's 400 ms are counted on the clock of the widgets, which moves only by `pass` and `settle`, so how fast the machine is changes nothing.
struct Held {
    _lock: crate::probe::WindowGuard,
    _clock: crate::widgets::TestStepClockGuard,
}

impl Drop for Held {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

type Scene = (Held, AnyWindowHandle, Entity<Workspace>);

/// Puts the look back when a test is done: in the test binary the style is a thread's own, and a thread may run more than one test.
struct Restore;

impl Drop for Restore {
    fn drop(&mut self) {
        crate::design::set_pane_style(PaneStyle::Comfortable);
    }
}

/// A window `width` points wide with two tabs, the tabs as `layout` says, the hiding as `hide` says, the top buttons as `way` says while the list is away, and the swipe on, so that a
/// test can put the list away with it. The list is in the layout until a test puts it away.
fn open(cx: &mut TestAppContext, width: f32, layout: TabsLayout, hide: TabsHide, way: ChromeWhenListAway) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let guard = Held { _lock: crate::probe::lock_window(), _clock: clock };
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = layout;
                ws.config.tabs_hide = hide;
                ws.config.chrome_when_list_away = Some(way);
                ws.config.sidebar_swipe = SidebarSwipe::Always;
                for n in 0..2u32 {
                    tab_of(&mut ws, &[100 + n], &format!("tab {n}"), window, cx);
                }
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    // The window is in front, as the edge wants it, and the front pane has the keyboard, as it has in a real window. Nothing glides unless a test asks for it (the flag is the
    // process's: this test holds the window lock).
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
    })
    .expect("the window is open");
    let scene = (guard, handle, view);
    motion(cx, false);
    settle(cx);
    scene
}

/// The window drawn once.
fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// `ms` pass (of the executor's clock and of the widgets', so that what was set to wake up wakes) and the window is drawn once, as a person's screen is while they wait.
fn pass(cx: &mut TestAppContext, handle: AnyWindowHandle, ms: u64) {
    let time = Duration::from_millis(ms);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    draw(cx, handle);
}

fn here(x: f32, y: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y))
}

/// The pointer is at (`x`, `y`) of the window with no button down.
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    send(cx, handle, vec![PlatformInput::MouseMove(MouseMoveEvent { position: here(x, y), pressed_button: None, modifiers: Modifiers::none() })]);
}

/// The pointer left the window through (`x`, `y`).
fn leave(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    send(cx, handle, vec![PlatformInput::MouseExited(MouseExitEvent { position: here(x, y), pressed_button: None, modifiers: Modifiers::none() })]);
}

/// A press and a lift of the left button at (`x`, `y`), `clicks` of them in a row (a press on a button of the head is a double one, as the other tests of the list make it: the test
/// window takes a single one for a place that drags the window).
fn press_at(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32, clicks: usize) {
    let position = here(x, y);
    send(
        cx,
        handle,
        vec![
            PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position, modifiers: Modifiers::none(), click_count: clicks, first_mouse: false }),
            PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers: Modifiers::none(), click_count: clicks }),
        ],
    );
}

/// A press on the control that a frame drew under this name.
fn press_named(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    spots(cx, handle, "");
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn; seen:\n{}", crate::probe::all()));
    press_at(cx, handle, x, y, 2);
    settle(cx);
    draw(cx, handle);
}

/// A swipe of two fingers across the trackpad, `total` points in six steps from `at`, and time for the window to be drawn again.
fn swipe(cx: &mut TestAppContext, handle: AnyWindowHandle, at: f32, total: f32) {
    let event = |phase: TouchPhase, across: f32| {
        PlatformInput::Scroll(ScrollEvent {
            position: here(at, MIDDLE),
            delta: ScrollDelta::Pixels(here(across, 0.0)),
            modifiers: Modifiers::none(),
            touch_phase: phase,
            source: ScrollSource::Pointer,
        })
    };
    draw(cx, handle);
    send(cx, handle, vec![event(TouchPhase::Started, 0.0)]);
    for _ in 0..6 {
        send(cx, handle, vec![event(TouchPhase::Moved, total / 6.0)]);
    }
    send(cx, handle, vec![event(TouchPhase::Ended, 0.0)]);
    settle(cx);
    draw(cx, handle);
}

/// The key, as a person types it, through the window's real input path.
fn type_key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    cx.run_until_parked();
    draw(cx, handle);
}

/// The window is made `width` points wide, and drawn again.
fn resize_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
    draw(cx, handle);
}

/// The window's own reading of itself, for a test: a closure over the workspace, and one that may change it.
fn read<R>(cx: &mut TestAppContext, workspace: &Entity<Workspace>, f: impl FnOnce(&Workspace) -> R) -> R {
    cx.update(|cx| f(workspace.read(cx)))
}

fn edit<R>(cx: &mut TestAppContext, workspace: &Entity<Workspace>, f: impl FnOnce(&mut Workspace, &mut Context<Workspace>) -> R) -> R {
    cx.update(|cx| workspace.update(cx, f))
}

/// Whether the drawer is up, as the window's one rule says.
fn up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.sidebar.hiding.drawer.is_up())
}

/// What brought the drawer, while it is up.
fn cause(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<Cause> {
    read(cx, workspace, |ws| ws.sidebar.hiding.drawer.cause())
}

/// Whether the list is put away, as the window remembers it.
fn away(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.sidebar.away)
}

/// Whether the rule has the pill of the top buttons up (`chrome_pill.rs`).
fn pill_is_up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.sidebar.chrome.is_up())
}

/// How wide the column is in the layout, in a window of the width the scene has.
fn column(cx: &mut TestAppContext, workspace: &Entity<Workspace>, width: f32) -> f32 {
    read(cx, workspace, |ws| ws.side_width(width))
}

/// Where the first pane begins across the window, as the last frame laid it out.
fn panes_begin(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    read(cx, workspace, |ws| ws.layout.panes.first().map(|(_, rect)| rect.x)).expect("a pane is laid out")
}

/// The names that a frame drew, for a message that says what was there.
fn names(seen: &std::collections::BTreeMap<String, [f32; 4]>) -> Vec<&str> {
    seen.keys().map(String::as_str).collect()
}

/// A command of the palette, run, and the window drawn after it.
fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.run_command(command, window, cx));
    })
    .expect("the window is open");
    settle(cx);
    draw(cx, handle);
}

/// The list put away by the first button of its head, as a person does it, and the pointer then left over the panes for long enough that nothing of the press (the pill that came for the
/// place of the button, a drawer) is left up.
fn put_away(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    // The title row of a shown list is never hidden since his A1283i, so the button is drawn at rest; the pointer goes to the top row first, where a hand finds it (and where the pill, once the
    // list is away, comes for the place of the button).
    if read(cx, workspace, |ws| ws.config.chrome_shows()) == ChromeShows::Hover {
        point_at(cx, handle, OVER_THE_LIST, 3.0);
    }
    press_named(cx, handle, "side-hide");
    assert!(away(cx, workspace), "the button of the head put the list away");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 1500);
    assert!(!up(cx, workspace), "a list that has just been put away has no drawer up");
}

#[gpui_kit::test]
fn a_list_put_away_by_its_button_comes_out_at_the_left_edge_over_panes_that_do_not_move_and_goes_when_the_pointer_has_left(cx: &mut TestAppContext) {
    assert_eq!(LEAVE, Duration::from_millis(400));
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never, ChromeWhenListAway::Always);
    // The list is in the layout, as `never` has it: it has no drawer, and nothing hears the edge.
    assert!(edit(cx, &workspace, |ws, cx| ws.hide_ears(cx).is_none()), "no listener is put up while the list is in the layout");
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(!up(cx, &workspace));
    assert_eq!(panes_begin(cx, &workspace), model::WIDTH, "the panes begin where the list ends");
    put_away(cx, handle, &workspace);
    assert!(edit(cx, &workspace, |ws, cx| ws.hide_ears(cx).is_some()), "a list that is away has its edge heard");
    let begin = panes_begin(cx, &workspace);
    assert_eq!(begin, GUTTER, "the panes have the room that the list had");
    assert_eq!(column(cx, &workspace, 860.0), 0.0, "and the layout has no column");
    let seen = spots(cx, handle, "");
    assert!(!seen.contains_key("tabs-drawer") && !seen.contains_key("side-list"), "nothing of the list is drawn before the pointer is at the edge: {:?}", names(&seen));
    assert_eq!(read(cx, &workspace, |ws| ws.list_width(860.0)), 0.0, "the list is no width on the screen");

    // The pointer goes to the edge: the list comes out over the panes, which stay where they are.
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace), "the edge brings the list");
    assert_eq!(cause(cx, &workspace), Some(Cause::Pointer), "the pointer brought it, so the pointer going away takes it");
    let seen = spots(cx, handle, "");
    assert_eq!(seen["tabs-drawer"], [0.0, 0.0, model::WIDTH, 700.0], "the drawer is as high as the window and as wide as the list is");
    for here in ["sidebar", "side-list", "new-tab", "side-tab-0", "side-tab-1"] {
        assert!(seen.contains_key(here), "the column of the list is in it: {here} in {:?}", names(&seen));
    }
    // Mended to the new fact by his A1085h (rule 8; before it, by his A1018): the drawer's first row used to have the panel sign that brings the list back (`side-show`), and before that `tabs-list`.
    // He does not want the sign there («зачем там показывать иконку сайдбара»): the head holds the search and nothing else. `tabs-list` is the bar's, for a list that hides itself, which this one does not.
    assert!(seen.contains_key("side-search"), "its first row has the search: {:?}", names(&seen));
    // `side-show` is not read here: in this window the bar draws its own door (under the drawer, which covers it), and a name is one box; the drawer's own head is read where the bar draws none, below.
    assert!(
        !seen.contains_key("tabs-list") && !seen.contains_key("tabs-layout") && !seen.contains_key("side-hide"),
        "and no menu sign, no layout button and no hide button: {:?}",
        names(&seen)
    );
    assert_eq!(panes_begin(cx, &workspace), begin, "the panes did not move for it");
    assert_eq!(column(cx, &workspace, 860.0), 0.0, "and the layout still has no column");
    assert!(away(cx, &workspace), "the list is still put away: the drawer is a look at it");
    assert_eq!(read(cx, &workspace, |ws| ws.list_width(860.0)), model::WIDTH, "the list is as wide as it is on the screen while the drawer is up");

    // It stays for as long as the pointer is at the edge or in it.
    pass(cx, handle, 1500);
    assert!(up(cx, &workspace), "the pointer rests at the edge: it stays");
    point_at(cx, handle, IN_THE_DRAWER, MIDDLE);
    pass(cx, handle, 1000);
    assert!(up(cx, &workspace), "the pointer is in it: it stays for as long as that is");

    // It goes 400 ms after the pointer has left it, and the window is as it was put away.
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 300);
    assert!(up(cx, &workspace), "300 ms after the pointer left: not yet");
    pass(cx, handle, 150);
    assert!(!up(cx, &workspace), "450 ms after: gone");
    let seen = spots(cx, handle, "");
    assert!(!seen.contains_key("tabs-drawer") && !seen.contains_key("side-list"), "{:?}", names(&seen));
    assert!(away(cx, &workspace), "the list is still put away");
    assert_eq!(panes_begin(cx, &workspace), begin, "and the panes are where they were");
    assert_eq!(column(cx, &workspace, 860.0), 0.0);
    assert_eq!(read(cx, &workspace, |ws| ws.list_width(860.0)), 0.0);
    assert_eq!(read(cx, &workspace, |ws| ws.config.tabs_hide), TabsHide::Never, "the setting is not touched");

    // A pointer that grazes the drawer on its way to a pane and comes back in time keeps it; one that goes out of the window is leaving as well.
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace));
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 300);
    assert!(up(cx, &workspace));
    point_at(cx, handle, IN_THE_DRAWER, MIDDLE);
    pass(cx, handle, 1000);
    assert!(up(cx, &workspace), "the count began again when it left again");
    leave(cx, handle, 0.0, MIDDLE + 40.0);
    pass(cx, handle, 450);
    assert!(!up(cx, &workspace), "out of the window for 400 ms");
}

/// What the column of the list holds in its head and its foot, and so what the drawer of a list that a hand put away holds in the same places (his A1018): the search, the chip of the
/// projects, the funnel, the one menu and the plus.
const OF_THE_COLUMN: [&str; 5] = ["side-search", "strip-scope-chip", "side-eye", "side-more", "new-tab"];

/// Whether a box that a frame drew is wholly inside the drawer at rest: the column is `model::WIDTH` wide and the window is 700 points high.
fn in_the_drawer(at: [f32; 4]) -> bool {
    at[0] >= 0.0 && at[1] >= 0.0 && at[0] + at[2] <= model::WIDTH && at[1] + at[3] <= 700.0
}

/// The drawer of a list that a hand put away is the list's own column floated over the panes (his A1018, «она же должна быть в футтере. т.е. при наведении открывается совсем другой
/// сайдбар»): the search and the chip of the projects in its head, the funnel, the one menu and the plus in its foot, and NO panel sign in its head (his A1085h, «зачем там показывать
/// иконку сайдбара»: it had one for the way back into the layout, and the way back is now the bar's own button, the palette, the View menu and the swipe). The three-line sign `tabs-list` is
/// the bar's, for a list that hides itself, and is not in it. While the drawer is drawn the bar and the corner draw none of these doors, and the one menu has no line for the funnel (it is in
/// the foot) and none for the Sessions (the drawer has their rows). Mended to the new fact (his A1405, rule 8): with the drawer down the menu has neither line either, for the edge brings the drawer.
#[gpui_kit::test]
fn the_drawer_of_a_list_put_away_by_hand_is_the_lists_own_column_with_no_panel_sign_in_its_head(cx: &mut TestAppContext) {
    // `Hover`: the corner draws nothing of its own at rest and the pill is not up while the pointer is at the edge, so what a frame names then is the drawer's own.
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never, ChromeWhenListAway::Hover);
    // The list's own head, in the layout, keeps the button that puts the list away (`tab_list_hide_tests` read it there); it is the drawer's head that has no sign (his A1085h).
    put_away(cx, handle, &workspace);
    let lines = |cx: &mut TestAppContext| read(cx, &workspace, |ws| ws.bar_away.borrow().clone());
    let rest = spots(cx, handle, "");
    assert!(!rest.contains_key("side-search") && !rest.contains_key("side-eye"), "nothing of the column is drawn while the drawer is down: {:?}", names(&rest));
    assert!(!lines(cx).contains(&"side-eye"), "with the drawer down the funnel has no line in the one menu, for the edge brings the foot that has it: {:?}", lines(cx));
    assert!(!lines(cx).contains(&"sessions"), "and the Sessions have none, for the edge brings the list: {:?}", lines(cx));

    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace) && !pill_is_up(cx, &workspace), "the edge brought the drawer, and the pill is not up");
    let seen = spots(cx, handle, "");
    for door in OF_THE_COLUMN {
        let at = *seen.get(door).unwrap_or_else(|| panic!("{door} is not in the drawer: {:?}", names(&seen)));
        assert!(in_the_drawer(at), "{door} is in the drawer's own column: {at:?}");
    }
    // Mended to the new fact by his A1085h (rule 8): the head had the panel sign `side-show` at its left end (his A1018); it has none now, and the search stays at the right end.
    for gone in ["side-show", "tabs-list", "tabs-layout", "side-hide"] {
        assert!(!seen.contains_key(gone), "{gone}: the drawer has no panel sign, no menu sign, no layout button and no hide button, it is away already: {:?}", names(&seen));
    }
    let (search, chip, eye, more, plus) = (seen["side-search"], seen["strip-scope-chip"], seen["side-eye"], seen["side-more"], seen["new-tab"]);
    assert!(search[1] < bar_row() && search[0] + search[2] > model::WIDTH / 2.0, "the search is the one button of the first row, at its far end: {search:?}");
    // Mended to the new fact (his A1283i, rule 8): the chip stood in the row under the search; it stands beside it now unless the column has no room for it there, and is drawn over no other button.
    assert!(chip[0] + chip[2] <= search[0] || chip[1] >= bar_row(), "the chip of the projects is drawn over no other button of the first row: {chip:?} {search:?}");
    assert!(eye[0] < more[0] && more[0] < plus[0] && eye[1] > 600.0 && more[1] > 600.0 && plus[1] > 600.0, "the foot is the list's: the funnel, the one menu, the plus: {eye:?} {more:?} {plus:?}");
    let said = lines(cx);
    // Mended to the new fact (his A1263a, rule 8): the line for the Sessions stood here with the funnel's gone, but the drawer is the list over the panes with the past rows in it (the switch
    // `Past sessions` is on), so the one menu has no line for the Sessions while it is drawn, as it has none for the funnel, which the foot has. The line was the door again with the switch off,
    // for it turned the rows on, and where the drawer was down; it is none now in either (his A1405).
    assert!(!said.contains(&"sessions") && !said.contains(&"side-eye"), "the one menu has no line for the Sessions, whose rows the drawer has, and none for the funnel while the foot has it: {said:?}");
    edit(cx, &workspace, |ws, cx| {
        ws.sidebar.past = false;
        cx.notify();
    });
    spots(cx, handle, "");
    assert!(!lines(cx).contains(&"sessions") && !lines(cx).contains(&"side-eye"), "with the switch off the Sessions have no line either: {:?}", lines(cx));
    edit(cx, &workspace, |ws, cx| {
        ws.sidebar.past = true;
        cx.notify();
    });
    spots(cx, handle, "");
    assert!(away(cx, &workspace) && column(cx, &workspace, 860.0) == 0.0, "the list is still put away: the drawer is a look at it");

    // The way back is not in the drawer: the View menu's `Show or Hide Tab List` brings the list into the layout (the bar's own `side-show` and the palette's line do the same once the drawer is down).
    cx.update_window(handle, |_, window, cx| window.dispatch_action(Box::new(ToggleTabList), cx)).expect("the window is open");
    settle(cx);
    draw(cx, handle);
    assert!(!away(cx, &workspace), "the View menu's line brought the list back");
    assert!(!up(cx, &workspace), "and the list is in its place with no drawer over it");
    assert_eq!(column(cx, &workspace, 860.0), model::WIDTH);
    assert_eq!(panes_begin(cx, &workspace), model::WIDTH);
    assert!(!lines(cx).contains(&"side-eye"), "the funnel is in the list's foot again, and not a line of a menu: {:?}", lines(cx));
}

/// His A1085g: ONE line at the edge of the list, whichever way the list is shown. A list that the pointer brings ends at the card's own line (`design::card_line`), a point wide, in the first
/// column of what is beside the drawer, which is where the card's line stands when the list is docked, and it is painted in the colour that `card_edge` gives a card. The proof is what the
/// window was given to paint; no number of the look is pinned.
#[gpui_kit::test]
fn the_drawer_ends_at_the_one_line_that_a_card_has_where_the_docked_list_ends(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never, ChromeWhenListAway::Always);
    let (card, outlined) = read(cx, &workspace, |ws| (ws.card_edge(false), ws.card_has_outline()));
    assert!(outlined, "the look of this window has the line round its cards, which is what is read here");
    put_away(cx, handle, &workspace);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace), "the edge brought the drawer");
    let seen = spots(cx, handle, "");
    let line = *seen.get("tabs-drawer-line").unwrap_or_else(|| panic!("the drawer has its line: {:?}", names(&seen)));
    assert_eq!(line, [model::WIDTH, 0.0, 1.0, 700.0], "a point wide, as high as the window, in the first column beside the drawer");
    let painted = cx
        .update_window(handle, |_, window, _| {
            let scale = window.scale_factor();
            window
                .painted_quads()
                .iter()
                .filter(|quad| (quad.bounds.origin.x.0 / scale - model::WIDTH).abs() < 0.5 && (quad.bounds.size.width.0 / scale - 1.0).abs() < 0.5 && quad.bounds.size.height.0 / scale > 600.0)
                .filter_map(|quad| quad.background.as_solid())
                .collect::<Vec<_>>()
        })
        .expect("the window is open");
    assert!(painted.contains(&card), "the line is painted in the colour of the card's own line ({card:?}): {painted:?}");
}

/// The window's menu has no line that brings a list that is out of the layout (his A1405), so the edge must: the pointer at the edge of the window brings the list that a hand put away and
/// the list that hides itself, at either side and in every setting of the top row, whether or not the row is drawn (`chrome`). `tabs_hide = hidden` is brought by a hand alone, by design.
#[gpui_kit::test]
fn the_edge_brings_a_list_that_is_out_of_the_layout_in_every_setting_of_the_top_row_at_either_side(cx: &mut TestAppContext) {
    for chrome in [ChromeShows::Always, ChromeShows::Hover, ChromeShows::Hidden] {
        for side in [TabsSide::Left, TabsSide::Right] {
            for by_hand in [true, false] {
                let hide = if by_hand { TabsHide::Never } else { TabsHide::Auto };
                let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, hide, ChromeWhenListAway::Always);
                edit(cx, &workspace, |ws, cx| {
                    ws.config.chrome = Some(chrome);
                    ws.config.tabs_side = side;
                    ws.sidebar.away = by_hand;
                    cx.notify();
                });
                draw(cx, handle);
                point_at(cx, handle, OVER_THE_PANES, MIDDLE);
                pass(cx, handle, 1500);
                assert!(!up(cx, &workspace), "{chrome:?} at {side:?}, by hand {by_hand}: the drawer is down before the pointer is at the edge");
                let at = if side == TabsSide::Left { AT_THE_EDGE } else { 860.0 - AT_THE_EDGE };
                point_at(cx, handle, at, MIDDLE);
                assert!(up(cx, &workspace), "{chrome:?} at {side:?}, by hand {by_hand}: the edge brings the list");
            }
        }
    }
}

#[gpui_kit::test]
fn the_edge_is_six_points_wide_and_begins_under_the_top_row_for_a_list_that_is_put_away_too(cx: &mut TestAppContext) {
    assert_eq!(EDGE, 6.0);
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never, ChromeWhenListAway::Always);
    put_away(cx, handle, &workspace);
    for (x, y, comes) in [
        (5.9, MIDDLE, true),
        (EDGE, MIDDLE, false),
        (0.0, MIDDLE, true),
        (3.0, BAR_HEIGHT - 1.0, false),
        (3.0, BAR_HEIGHT, true),
        (3.0, 690.0, true),
        (30.0, MIDDLE, false),
    ] {
        point_at(cx, handle, OVER_THE_PANES, MIDDLE);
        pass(cx, handle, 500);
        assert!(!up(cx, &workspace), "the drawer is down before ({x}, {y})");
        point_at(cx, handle, x, y);
        assert_eq!(up(cx, &workspace), comes, "the pointer at ({x}, {y})");
    }
}

#[gpui_kit::test]
fn a_list_that_a_swipe_put_away_has_the_same_drawer_and_the_swipe_from_the_edge_still_brings_it_into_the_layout(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never, ChromeWhenListAway::Always);
    swipe(cx, handle, OVER_THE_LIST, -150.0);
    assert!(away(cx, &workspace), "the fingers going left over the list put it away");
    assert!(!up(cx, &workspace), "and a swipe is no reason for a drawer");
    let begin = panes_begin(cx, &workspace);
    assert_eq!(begin, GUTTER);
    assert!(!spots(cx, handle, "").contains_key("tabs-drawer"));

    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace), "the edge brings the list that a swipe put away, as it brings the one that a button did");
    assert_eq!(cause(cx, &workspace), Some(Cause::Pointer));
    assert_eq!(spots(cx, handle, "")["tabs-drawer"], [0.0, 0.0, model::WIDTH, 700.0]);
    assert_eq!(panes_begin(cx, &workspace), begin, "the panes did not move for it");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 450);
    assert!(!up(cx, &workspace), "and it goes when the pointer has left");
    assert!(away(cx, &workspace), "the swipe's memory is what it was");

    // The way back is what it was: the fingers going right from the edge bring the list into the layout, and the drawer that the pointer had brought is no more.
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace));
    swipe(cx, handle, SWIPE_FROM_THE_EDGE, 150.0);
    assert!(!away(cx, &workspace), "the fingers going right from the edge bring the list back");
    assert!(!up(cx, &workspace), "the list is in its place, and there is no drawer over it");
    assert_eq!(column(cx, &workspace, 860.0), model::WIDTH);
    assert_eq!(panes_begin(cx, &workspace), model::WIDTH);
    let seen = spots(cx, handle, "");
    assert!(seen.contains_key("side-list") && !seen.contains_key("tabs-drawer"), "{:?}", names(&seen));
}

#[gpui_kit::test]
fn the_ways_back_into_the_layout_are_the_ones_they_were_and_each_takes_the_drawer_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never, ChromeWhenListAway::Always);
    // The list's own button, which stands in the first head while the drawer is down.
    put_away(cx, handle, &workspace);
    press_named(cx, handle, "side-show");
    assert!(!away(cx, &workspace), "the button of the corner brings the list back into the layout");
    assert_eq!(column(cx, &workspace, 860.0), model::WIDTH);
    assert_eq!(panes_begin(cx, &workspace), model::WIDTH);
    // The palette's command (the View menu's line is the same) while the drawer is up: the list is in the layout and the drawer is gone.
    run(cx, handle, &workspace, Command::HideTabList);
    assert!(away(cx, &workspace), "the palette puts the list away");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 500);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace), "the drawer is up");
    run(cx, handle, &workspace, Command::ShowTabList);
    assert!(!away(cx, &workspace), "the palette brings the list back");
    assert!(!up(cx, &workspace), "and the drawer is not up over a list that is in the layout");
    assert_eq!(column(cx, &workspace, 860.0), model::WIDTH);
    assert!(!spots(cx, handle, "").contains_key("tabs-drawer"));
    // With the list in the layout the edge is the list's own margin again: nothing comes of the pointer there.
    assert!(edit(cx, &workspace, |ws, cx| ws.hide_ears(cx).is_none()));
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(!up(cx, &workspace), "the list is shown: there is no drawer to bring");
}

#[gpui_kit::test]
fn escape_and_a_press_in_a_pane_put_the_drawer_of_a_put_away_list_away_at_once_and_a_press_in_the_drawer_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never, ChromeWhenListAway::Always);
    put_away(cx, handle, &workspace);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    point_at(cx, handle, IN_THE_DRAWER, MIDDLE);
    assert!(up(cx, &workspace));
    press_at(cx, handle, IN_THE_DRAWER, MIDDLE + 200.0, 1);
    assert!(up(cx, &workspace), "a press in the drawer is the drawer's own");
    type_key(cx, handle, "escape");
    assert!(!up(cx, &workspace), "Escape puts it away at once, with no time passed");
    assert!(away(cx, &workspace), "and the list is as it was put away");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace));
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    assert!(up(cx, &workspace), "400 ms have not passed");
    press_at(cx, handle, OVER_THE_PANES, MIDDLE, 1);
    assert!(!up(cx, &workspace), "a press in a pane puts it away at once");
    assert!(away(cx, &workspace));
}

#[gpui_kit::test]
fn a_drawer_put_away_under_the_pointer_does_not_spring_back_until_the_pointer_has_left_the_edge(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never, ChromeWhenListAway::Always);
    put_away(cx, handle, &workspace);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace));
    type_key(cx, handle, "escape");
    assert!(!up(cx, &workspace));
    point_at(cx, handle, 3.0, MIDDLE + 40.0);
    pass(cx, handle, 500);
    assert!(!up(cx, &workspace), "the pointer is still at the edge it was sent away from");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace), "it has left the edge once: the drawer comes again");
}

#[gpui_kit::test]
fn a_menu_of_a_tab_holds_the_drawer_of_a_put_away_list_and_escape_closes_the_menu_before_the_drawer(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never, ChromeWhenListAway::Always);
    put_away(cx, handle, &workspace);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    let tab = read(cx, &workspace, |ws| ws.tabs[1].id);
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.open_tab_menu(tab, here(120.0, 150.0), window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert!(read(cx, &workspace, |ws| ws.sidebar.menu.is_some()), "the menu of the tab is open");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 1500);
    assert!(up(cx, &workspace), "the menu belongs to the drawer: it holds it, the pointer being away");
    type_key(cx, handle, "escape");
    assert!(read(cx, &workspace, |ws| ws.sidebar.menu.is_none()), "Escape closed the menu");
    assert!(up(cx, &workspace), "and it was the menu's: the drawer is still up");
    pass(cx, handle, 100);
    assert!(up(cx, &workspace), "the 400 ms begin when the menu is gone");
    pass(cx, handle, 450);
    assert!(!up(cx, &workspace));
    assert!(away(cx, &workspace));
}

#[gpui_kit::test]
fn the_card_of_a_tab_holds_the_drawer_of_a_put_away_list_for_as_long_as_it_is_open(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never, ChromeWhenListAway::Always);
    // A tab that knows something of itself has a card for it when it is rested on (`facts_card`).
    for id in [100, 101] {
        edit(cx, &workspace, |ws, cx| {
            ws.panes[&id].terminal.update(cx, |terminal, _| {
                terminal.process = Some("claude".to_string());
                terminal.ports = vec![3000];
            });
        });
    }
    put_away(cx, handle, &workspace);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    spots(cx, handle, "");
    let (x, y) = crate::probe::centre("side-tab-0").expect("the row of the tab is in the drawer");
    point_at(cx, handle, x, y);
    pass(cx, handle, 600);
    assert!(crate::probe::drawn_of("tab-card-0").is_some(), "resting on the row shows its card");
    assert!(read(cx, &workspace, |ws| ws.sidebar.hiding.cards.get()) >= 1, "an open card is counted");
    // The pointer goes onto the card, over the panes: it is the drawer's still.
    let (card_x, card_y) = crate::probe::centre("tab-card-0").expect("the card is drawn");
    assert!(card_x > model::WIDTH, "the card is beside the drawer, over the panes: {card_x}");
    point_at(cx, handle, card_x, card_y);
    pass(cx, handle, 1500);
    assert!(up(cx, &workspace), "the card holds the drawer while the pointer is on it");
    // And it goes when the card has gone and the pointer is away.
    point_at(cx, handle, OVER_THE_PANES + 200.0, MIDDLE + 200.0);
    pass(cx, handle, 800);
    pass(cx, handle, 800);
    assert!(!up(cx, &workspace), "no card, no pointer: 400 ms later it is down");
    assert_eq!(read(cx, &workspace, |ws| ws.sidebar.hiding.cards.get()), 0, "the count of open cards is back to none");
    assert!(away(cx, &workspace));
}

#[gpui_kit::test]
fn the_row_at_the_top_left_is_the_pills_and_the_list_comes_only_below_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, TabsLayout::Vertical, TabsHide::Never, ChromeWhenListAway::Hover);
    put_away(cx, handle, &workspace);
    assert!(read(cx, &workspace, |ws| ws.sidebar.chrome.applies()), "the window hides its top buttons at rest: the strip at the corner is the pill's");
    let strip = read(cx, &workspace, |ws| ws.chrome_zone().height);
    assert_eq!(strip, BAR_HEIGHT, "the strip is the bar's row high in the comfortable look");
    assert!(!pill_is_up(cx, &workspace), "the pill is away at rest");
    // The pointer in the corner, at the very edge but in the top row: the pill comes and the list does not.
    point_at(cx, handle, 3.0, 20.0);
    assert!(pill_is_up(cx, &workspace), "the corner brings the pill");
    assert!(!up(cx, &workspace), "and not the list: the top row is the window's");
    point_at(cx, handle, 3.0, strip - 1.0);
    assert!(!up(cx, &workspace), "the last point of the strip is the pill's still");
    point_at(cx, handle, 3.0, strip);
    assert!(up(cx, &workspace), "the first point under it is the list's");
    // Mended to the new fact (his A1044a-b, rule 8): the pill has no wait now. The 12 points under the strip only keep a pill that is up, so it stays as long as the pointer rests there
    // (no timer runs) and goes the moment the pointer is past them; the drawer is where the pointer is, and the two do not take each other's place.
    pass(cx, handle, 1500);
    assert!(pill_is_up(cx, &workspace), "the pointer rests in the 12 points under the strip: the pill that is up is kept");
    point_at(cx, handle, 3.0, strip + 13.0);
    assert!(!pill_is_up(cx, &workspace), "past those 12 points the pill goes at once, with no wait");
    assert!(up(cx, &workspace), "the pointer is still at the edge: the drawer stays");
    // The pointer that goes up the edge into the corner is in the drawer's column still: the drawer stays, and the pill comes for the strip.
    point_at(cx, handle, 3.0, 20.0);
    assert!(pill_is_up(cx, &workspace) && up(cx, &workspace), "the pointer is in both: the strip and the drawer's column");
}

#[gpui_kit::test]
fn in_the_compact_look_the_pills_strip_is_the_title_row_for_its_capsules_stand_inside_it_and_the_edge_begins_under_the_strip(cx: &mut TestAppContext) {
    let _restore = Restore;
    crate::design::set_pane_style(PaneStyle::Compact);
    let (_guard, handle, workspace) = open(cx, 900.0, TabsLayout::Vertical, TabsHide::Never, ChromeWhenListAway::Hover);
    put_away(cx, handle, &workspace);
    assert!(read(cx, &workspace, |ws| ws.sidebar.chrome.applies()));
    let strip = read(cx, &workspace, |ws| ws.chrome_zone().height);
    let row = crate::design::top_row().title;
    // MENDED to the new fact: the title row is 42 in the compact look as in the comfortable one (it was 38 here), and the capsules of the pill, which stand lower in this look because the head is 32,
    // end inside the row. So the strip is the row and no more, as in the comfortable look; with the compact bar at 38 the capsules ended two points under it and the strip was 40. The pin of
    // the number they end at (40) is DELETED by the capsule-size pack (a pin of a size, rule 8: the capsule is 26 thick now and they end at 37); that they stand inside the row stays.
    let foot = read(cx, &workspace, |ws| ws.chrome_middle()) + crate::sidebar::reveal::CAPSULE / 2.0;
    assert!(foot <= row, "the capsules of the pill stand inside the title row of {row}: they end at {foot}");
    assert_eq!(strip, row, "so the pill's strip is the title row high: {strip}");
    // The pointer at the edge in the strip brings the pill and not the list, and the list comes under the strip.
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 1500);
    point_at(cx, handle, 3.0, strip - 0.5);
    assert!(pill_is_up(cx, &workspace), "the pointer at ({}) is in the strip", strip - 0.5);
    assert!(!up(cx, &workspace), "and the list does not come at the edge there: the strip is the pill's");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 1500);
    point_at(cx, handle, 3.0, strip);
    assert!(up(cx, &workspace), "the list comes under the strip");
}

#[gpui_kit::test]
fn a_window_that_keeps_its_buttons_at_rest_has_the_edge_from_the_bars_row(cx: &mut TestAppContext) {
    // With the buttons always drawn (the key says so, or the window is narrow) there is no pill and no strip to keep clear: the edge begins under the top row, as it always did.
    let (_guard, handle, workspace) = open(cx, 900.0, TabsLayout::Vertical, TabsHide::Never, ChromeWhenListAway::Always);
    put_away(cx, handle, &workspace);
    assert!(!read(cx, &workspace, |ws| ws.sidebar.chrome.applies()));
    point_at(cx, handle, 3.0, BAR_HEIGHT - 1.0);
    assert!(!up(cx, &workspace));
    point_at(cx, handle, 3.0, BAR_HEIGHT);
    assert!(up(cx, &workspace));
}

#[gpui_kit::test]
fn a_list_at_the_right_that_is_put_away_comes_out_at_the_right_edge_from_the_bars_row_and_the_left_edge_brings_nothing(cx: &mut TestAppContext) {
    let width = 900.0;
    let (_guard, handle, workspace) = open(cx, width, TabsLayout::Vertical, TabsHide::Never, ChromeWhenListAway::Hover);
    edit(cx, &workspace, |ws, cx| {
        let config = Config { tabs_side: TabsSide::Right, ..ws.config.clone() };
        ws.apply_config(&config, cx);
    });
    settle(cx);
    put_away(cx, handle, &workspace);
    let begin = panes_begin(cx, &workspace);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(!up(cx, &workspace), "the left edge is the edge of nothing: the list stands at the right");
    point_at(cx, handle, width - AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace), "the right edge brings it");
    let seen = spots(cx, handle, "");
    assert_eq!(seen["tabs-drawer"], [width - model::WIDTH, 0.0, model::WIDTH, 700.0], "the drawer is as high as the window and comes out of its right edge");
    assert_eq!(panes_begin(cx, &workspace), begin, "the panes did not move for it");
    // The strip that brings the pill is the left corner's, so the right edge does not give way to it: it begins at the bar's row.
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 1500);
    assert!(!up(cx, &workspace));
    point_at(cx, handle, width - 3.0, BAR_HEIGHT - 1.0);
    assert!(!up(cx, &workspace), "the bar's row is not the edge");
    point_at(cx, handle, width - 3.0, BAR_HEIGHT);
    assert!(up(cx, &workspace), "and under it the edge is");
}

#[gpui_kit::test]
fn a_window_under_480_points_has_the_strip_and_no_edge_and_a_wider_one_has_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never, ChromeWhenListAway::Always);
    put_away(cx, handle, &workspace);
    resize_to(cx, handle, 400.0);
    assert!(!read(cx, &workspace, |ws| ws.list_has_drawer(400.0)), "there is no list to bring where there is no room for one");
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(!up(cx, &workspace));
    let seen = spots(cx, handle, "");
    assert!(seen.contains_key("tab-strip") && !seen.contains_key("tabs-drawer"), "{:?}", names(&seen));
    // What was put away is remembered, as a swipe's is, and the window made wide again has the edge.
    resize_to(cx, handle, 860.0);
    assert!(away(cx, &workspace), "the list is still put away");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace), "wide enough: the edge brings it");
    resize_to(cx, handle, 400.0);
    assert!(!up(cx, &workspace), "a window made narrow lets the drawer go, and has the strip");
    assert!(spots(cx, handle, "").contains_key("tab-strip"));
}

#[gpui_kit::test]
fn with_the_tabs_along_the_top_there_is_no_list_to_have_a_drawer(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Horizontal, TabsHide::Never, ChromeWhenListAway::Always);
    // A window cannot be put away with its tabs along the top (the layout lets go of it), but a memory that said so must not give a drawer either.
    edit(cx, &workspace, |ws, cx| {
        ws.sidebar.away = true;
        cx.notify();
    });
    assert!(edit(cx, &workspace, |ws, cx| ws.hide_ears(cx).is_none()), "there is no listener where there is no list");
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(!up(cx, &workspace));
    let seen = spots(cx, handle, "");
    assert!(seen.contains_key("tab-strip") && !seen.contains_key("tabs-drawer"), "{:?}", names(&seen));
    assert_eq!(column(cx, &workspace, 860.0), 0.0);
}

#[gpui_kit::test]
fn a_window_that_hides_its_list_and_remembers_a_put_away_one_has_one_drawer_and_it_is_the_hiding_lists(cx: &mut TestAppContext) {
    // The two do not meet in a real window (`put_the_list_away` refuses while the list hides, and the key being changed lets go of what a hand put away); the memory is set here to
    // ask the window what it would do. There is one state and one place in the frame for the drawer, so it is one drawer, the one the setting gives, and the bar is the setting's.
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto, ChromeWhenListAway::Always);
    draw(cx, handle);
    let begin = panes_begin(cx, &workspace);
    let bar = spots(cx, handle, "");
    assert!(bar.contains_key("tabs-list"), "the hiding list's button is in the bar: {:?}", names(&bar));
    edit(cx, &workspace, |ws, cx| {
        ws.sidebar.away = true;
        cx.notify();
    });
    draw(cx, handle);
    // Mended to the new fact (his A1156a, rule 8): `list_put_away` is the one answer for a list that is not in the layout, whether a hand put it away or the setting hides it, so it is true
    // here, and it was `!list_put_away` when it meant a hand only; the window is still the setting's (it hides) and the drawer is still the one.
    assert!(read(cx, &workspace, |ws| ws.drawer_on() && ws.list_hides(860.0) && ws.list_put_away(860.0)), "the list hides: that is what the window is");
    assert_eq!(panes_begin(cx, &workspace), begin, "the panes are where the setting has them");
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace));
    assert_eq!(cause(cx, &workspace), Some(Cause::Pointer));
    let seen = spots(cx, handle, "");
    assert_eq!(seen["tabs-drawer"], [0.0, 0.0, model::WIDTH, 700.0], "one drawer, as wide as the list");
    let said = cx.update(|cx| workspace.read(cx).describe_sidebar(cx));
    assert_eq!(said.matches("hides:").count(), 1, "the window tells of one drawer: {said}");
    type_key(cx, handle, "escape");
    assert!(!up(cx, &workspace), "and one Escape puts it away");
    // The setting changed lets go of both: the list is in the layout.
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let config = Config { tabs_hide: TabsHide::Never, ..ws.config.clone() };
            ws.apply_config(&config, cx);
        });
    });
    settle(cx);
    draw(cx, handle);
    assert!(!away(cx, &workspace) && !up(cx, &workspace));
    assert_eq!(column(cx, &workspace, 860.0), model::WIDTH);
}

#[gpui_kit::test]
fn describe_says_whether_the_drawer_of_a_put_away_list_is_up_and_what_brought_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never, ChromeWhenListAway::Always);
    let said = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).describe_sidebar(cx));
    assert!(!said(cx).contains("hides:"), "a list in the layout says nothing of a drawer: {}", said(cx));
    put_away(cx, handle, &workspace);
    let sidebar = said(cx);
    assert!(sidebar.contains("  hides: drawer down\n"), "a list that is put away says it in its own lines: {sidebar}");
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(said(cx).contains("  hides: drawer up (pointer)\n"), "{}", said(cx));
    resize_to(cx, handle, 420.0);
    assert!(said(cx).contains("  hides: no room for a list\n"), "under 480 points the strip is there and no drawer is: {}", said(cx));
    resize_to(cx, handle, 860.0);
    run(cx, handle, &workspace, Command::ShowTabList);
    assert!(!said(cx).contains("hides:"), "the list is in the layout again: {}", said(cx));
}
