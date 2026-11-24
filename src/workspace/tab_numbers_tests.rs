//! The numbers of the tabs while Cmd is held (`tab_numbers`, `build117` t6), in a window: on to begin with since b3335 (Rex Beta has no switch) and off with the switch, a hold of 700 ms (Rex Beta's) before they
//! come, what takes them away (Cmd let go of, a key, another modifier, the window losing the keyboard), nine numbers whatever the number of
//! tabs, the same numbers as the keys go to, in the strip and in the list at the side, and a number that covers no close button. The rules of a
//! hold as data are `tab_numbers.rs`, the numbering as a number is `tabs/numbers_tests.rs`. A window of GPUI's test platform with stand-in panes.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{drawn, spots, window};
use super::*;
use crate::actions::SelectTab;
use crate::config::TabsLayout;
use crate::tabs;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Capslock, Modifiers, ModifiersChangedEvent, PlatformInput, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9700;

/// The window is the one the person works in for the whole test (a test window has no keyboard of the system's): `window_active` is told so.
struct Active;

impl Active {
    fn new() -> Active {
        crate::notify::pretend_active(Some(true));
        Active
    }
}

impl Drop for Active {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

struct Scene {
    _active: Active,
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<Workspace>,
    _clock: crate::widgets::TestStepClockGuard,
}

/// A window `width` points wide with `count` tabs (the first in front, with the keyboard), the layout and the switch as asked.
fn open(cx: &mut TestAppContext, on: bool, count: PaneId, width: f32, layout: TabsLayout) -> Scene {
    let active = Active::new();
    let clock = crate::widgets::step_clock_in_test();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for n in 0..count {
            tab_of(&mut ws, &[FIRST + n], &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws.config.tabs = layout;
        ws.config.tab_numbers = on;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    let scene = Scene { _active: active, _guard: guard, handle, view, _clock: clock };
    pass(cx, &scene, 600);
    scene
}

/// The keyboard's modifiers become these, as the system says it.
fn mods(cx: &mut TestAppContext, scene: &Scene, modifiers: Modifiers) {
    cx.update_window(scene.handle, |_, window, cx| {
        window.dispatch_event(PlatformInput::ModifiersChanged(ModifiersChangedEvent { modifiers, capslock: Capslock::default() }), cx);
    })
    .expect("the window is open");
    pass(cx, scene, 0);
}

/// What the server says of a pane with an agent that is at work.
fn working() -> PaneStatus {
    PaneStatus {
        state: AgentState::Working,
        message: None,
        serial: 1,
        task: None,
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

fn cmd() -> Modifiers {
    Modifiers { platform: true, ..Modifiers::none() }
}

fn cmd_shift() -> Modifiers {
    Modifiers { platform: true, shift: true, ..Modifiers::none() }
}

/// Time passes (the clock of the test's tasks and the one of the window's glides) and a frame is drawn with what came of it.
fn pass(cx: &mut TestAppContext, scene: &Scene, millis: u64) {
    let time = Duration::from_millis(millis);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    for _ in 0..2 {
        spots(cx, scene.handle, "tab-number-");
    }
}

/// The numbers on the screen, by the place of their tab.
fn shown(cx: &mut TestAppContext, scene: &Scene) -> Vec<usize> {
    drawn(cx, scene.handle, "tab-number-").iter().filter_map(|name| name.strip_prefix("tab-number-")?.parse().ok()).collect()
}

/// The order in which the keys count the tabs now: down the list when it is drawn, along the strip when it is not.
fn order(ws: &Workspace, window: &Window, cx: &gpui_kit::App) -> Vec<usize> {
    ws.listed_tabs(window, cx).unwrap_or_else(|| ws.strip_key_order())
}

/// What the window would number, by the place of the tab: asked of the model, whether or not each chip is drawn at the moment.
fn map(cx: &mut TestAppContext, scene: &Scene) -> BTreeMap<usize, u8> {
    cx.update_window(scene.handle, |_, window, cx| {
        let ws = scene.view.read(cx);
        ws.tab_numbers_for(|| order(ws, window, cx), window).into_iter().collect()
    })
    .expect("the window is open")
}

fn box_of(cx: &mut TestAppContext, scene: &Scene, name: &str) -> [f32; 4] {
    let all = spots(cx, scene.handle, name);
    *all.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", all.keys().collect::<Vec<_>>()))
}

fn overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

#[gpui_kit::test]
fn the_switch_is_on_to_begin_with_and_with_it_off_cmd_held_shows_nothing(cx: &mut TestAppContext) {
    // Mended to the NEW fact (b3335): a new window shows the numbers (Rex Beta has no switch); this pin said a new window has none. The line below is the switch turned off.
    assert!(crate::config::Config::default().tab_numbers, "a new window has the numbers on its tabs");
    let scene = open(cx, false, 3, 1200.0, TabsLayout::Horizontal);
    mods(cx, &scene, cmd());
    pass(cx, &scene, 1000);
    assert!(shown(cx, &scene).is_empty(), "Cmd held for a second with the switch off: {:?}", shown(cx, &scene));
    assert!(map(cx, &scene).is_empty());
}

#[gpui_kit::test]
fn cmd_held_alone_brings_the_number_of_each_tab_after_the_hold_and_not_before(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3, 1200.0, TabsLayout::Horizontal);
    assert!(shown(cx, &scene).is_empty(), "no numbers before Cmd is held");
    mods(cx, &scene, cmd());
    pass(cx, &scene, 600);
    assert!(shown(cx, &scene).is_empty(), "600 ms is not yet a hold: {:?}", shown(cx, &scene));
    pass(cx, &scene, 150);
    // Mended to the NEW fact (b3335): the hold is Rex Beta's 0.7 s (it was 0.4 s: 300 ms, then 150 more, brought them).
    assert_eq!(shown(cx, &scene), [0, 1, 2], "the three tabs wear a number after 750 ms");
    assert_eq!(map(cx, &scene), BTreeMap::from([(0, 1), (1, 2), (2, 3)]), "the tab at place 0 is 1, and so on");
}

#[gpui_kit::test]
fn the_numbers_go_with_cmd_and_come_again_with_the_next_hold(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3, 1200.0, TabsLayout::Horizontal);
    mods(cx, &scene, cmd());
    pass(cx, &scene, 750);
    assert_eq!(shown(cx, &scene).len(), 3);
    mods(cx, &scene, Modifiers::none());
    pass(cx, &scene, 0);
    assert!(shown(cx, &scene).is_empty(), "Cmd let go of: no numbers");
    mods(cx, &scene, cmd());
    pass(cx, &scene, 750);
    assert_eq!(shown(cx, &scene).len(), 3, "the next hold brings them again");
}

#[gpui_kit::test]
fn a_cmd_let_go_of_before_the_hold_never_brings_the_numbers_when_its_timer_fires(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3, 1200.0, TabsLayout::Horizontal);
    mods(cx, &scene, cmd());
    pass(cx, &scene, 200);
    mods(cx, &scene, Modifiers::none());
    pass(cx, &scene, 100);
    assert!(shown(cx, &scene).is_empty(), "a tap of Cmd shows nothing: {:?}", shown(cx, &scene));
    // The next press begins at 300 ms; the timer of the tap fires at 700 ms, with 400 ms of the new hold behind it, and must not bring the numbers.
    mods(cx, &scene, cmd());
    pass(cx, &scene, 450);
    assert!(shown(cx, &scene).is_empty(), "and the timer of the tap does not cut the next hold short");
    pass(cx, &scene, 300);
    assert_eq!(shown(cx, &scene).len(), 3, "the next hold comes in its own time");
}

#[gpui_kit::test]
fn a_key_with_cmd_held_answers_the_numbers_and_they_stay_away_while_cmd_is_down(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3, 1200.0, TabsLayout::Horizontal);
    mods(cx, &scene, cmd());
    pass(cx, &scene, 750);
    assert_eq!(shown(cx, &scene).len(), 3);
    cx.simulate_keystrokes(scene.handle, "cmd-2");
    pass(cx, &scene, 0);
    assert_eq!(cx.update(|cx| scene.view.read(cx).active), 1, "Cmd 2 went to the second tab");
    assert!(shown(cx, &scene).is_empty(), "the numbers have done their work: {:?}", shown(cx, &scene));
    pass(cx, &scene, 1000);
    assert!(shown(cx, &scene).is_empty(), "and Cmd still down does not bring them back");
}

#[gpui_kit::test]
fn another_modifier_with_cmd_takes_the_numbers_away_and_a_chord_that_began_with_it_never_shows_them(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3, 1200.0, TabsLayout::Horizontal);
    mods(cx, &scene, cmd());
    pass(cx, &scene, 750);
    assert_eq!(shown(cx, &scene).len(), 3);
    mods(cx, &scene, cmd_shift());
    pass(cx, &scene, 0);
    assert!(shown(cx, &scene).is_empty(), "Cmd Shift is another chord");
    mods(cx, &scene, Modifiers::none());
    mods(cx, &scene, cmd_shift());
    pass(cx, &scene, 1000);
    assert!(shown(cx, &scene).is_empty(), "Cmd Shift held first shows nothing, however long: {:?}", shown(cx, &scene));
}

#[gpui_kit::test]
fn a_window_that_loses_the_keyboard_forgets_the_cmd_it_held_and_hears_the_next_one(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3, 1200.0, TabsLayout::Horizontal);
    mods(cx, &scene, cmd());
    pass(cx, &scene, 750);
    assert_eq!(shown(cx, &scene).len(), 3);
    // Another program has the keyboard: nothing is drawn, and what the window held is let go of (a key-up that is not told to this window).
    crate::notify::pretend_active(Some(false));
    pass(cx, &scene, 0);
    assert!(shown(cx, &scene).is_empty(), "a window that is not in front shows no numbers");
    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.on_tab_numbers_activation(window, cx))).expect("open");
    crate::notify::pretend_active(Some(true));
    pass(cx, &scene, 600);
    assert!(shown(cx, &scene).is_empty(), "the window is back and Cmd is not held any more: no numbers");
    mods(cx, &scene, Modifiers::none());
    mods(cx, &scene, cmd());
    pass(cx, &scene, 750);
    assert_eq!(shown(cx, &scene).len(), 3, "a new Cmd is a new hold");
}

#[gpui_kit::test]
fn twelve_tabs_have_nine_numbers_and_the_ninth_is_the_last_tab_in_the_strip_and_in_the_list(cx: &mut TestAppContext) {
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        let scene = open(cx, true, 12, 1600.0, layout);
        mods(cx, &scene, cmd());
        pass(cx, &scene, 750);
        let numbers = map(cx, &scene);
        assert_eq!(numbers.len(), 9, "{layout:?}: nine numbers for twelve tabs: {numbers:?}");
        assert_eq!(numbers.values().copied().collect::<Vec<_>>(), (1..=9).collect::<Vec<u8>>(), "{layout:?}: the numbers are one to nine");
        assert_eq!(numbers[&11], 9, "{layout:?}: the ninth key goes to the last tab");
        assert!(!numbers.contains_key(&8) && !numbers.contains_key(&9) && !numbers.contains_key(&10), "{layout:?}: the tabs between have none");
        let on_screen = shown(cx, &scene);
        assert!(on_screen.iter().all(|ix| numbers.contains_key(ix)), "{layout:?}: a number is drawn on a tab that has none: {on_screen:?}");
        assert!(on_screen.contains(&0), "{layout:?}: the first tab wears its number: {on_screen:?}");
    }
}

#[gpui_kit::test]
fn the_key_for_each_number_goes_to_the_tab_that_wears_it_in_both_layouts(cx: &mut TestAppContext) {
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        let scene = open(cx, true, 12, 1600.0, layout);
        mods(cx, &scene, cmd());
        pass(cx, &scene, 750);
        for (ix, number) in map(cx, &scene) {
            cx.update_window(scene.handle, |_, window, cx| {
                scene.view.update(cx, |ws, cx| {
                    ws.active = 0;
                    ws.on_select_tab(&SelectTab(usize::from(number) - 1), window, cx);
                    assert_eq!(ws.active, ix, "{layout:?}: Cmd {number} went to place {} and not to place {ix}, which wears {number}", ws.active);
                })
            })
            .expect("open");
        }
    }
}

#[gpui_kit::test]
fn the_number_hangs_at_the_corner_of_the_tile_and_covers_no_close_button_and_no_other_tab(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3, 1200.0, TabsLayout::Horizontal);
    mods(cx, &scene, cmd());
    pass(cx, &scene, 750);
    for ix in 0..3 {
        let chip = box_of(cx, &scene, &format!("tab-number-{ix}"));
        let tab = box_of(cx, &scene, &format!("tab-{ix}"));
        assert!(chip[0] >= tab[0] - 0.5 && chip[0] + chip[2] <= tab[0] + tab[2] + 0.5, "number {ix} is inside its tab: {chip:?} in {tab:?}");
        let closes = spots(cx, scene.handle, &format!("tab-close-{ix}"));
        for (name, close) in closes {
            assert!(!overlap(chip, close), "number {ix} covers {name}: {chip:?} over {close:?}");
        }
        if ix > 0 {
            let before = box_of(cx, &scene, &format!("tab-number-{}", ix - 1));
            assert!(!overlap(chip, before), "numbers {} and {ix} touch: {before:?} {chip:?}", ix - 1);
        }
    }
}

#[gpui_kit::test]
fn the_list_at_the_side_numbers_its_rows_inside_the_rows_as_it_lists_them(cx: &mut TestAppContext) {
    let scene = open(cx, true, 5, 1000.0, TabsLayout::Vertical);
    assert!(drawn(cx, scene.handle, "tab-strip").is_empty(), "the vertical layout has no strip");
    mods(cx, &scene, cmd());
    pass(cx, &scene, 750);
    assert_eq!(shown(cx, &scene), [0, 1, 2, 3, 4], "each row of the list wears its number");
    for ix in 0..5 {
        let chip = box_of(cx, &scene, &format!("tab-number-{ix}"));
        let row = box_of(cx, &scene, &format!("side-tab-{ix}"));
        assert!(
            chip[0] >= row[0] - 0.5 && chip[0] + chip[2] <= row[0] + row[2] + 0.5 && chip[1] >= row[1] - 5.0 && chip[1] + chip[3] <= row[1] + row[3] + 5.0,
            "number {ix} stands at its row: {chip:?} for {row:?}"
        );
    }
    mods(cx, &scene, Modifiers::none());
    pass(cx, &scene, 0);
    assert!(shown(cx, &scene).is_empty(), "and goes with Cmd");
}

#[gpui_kit::test]
fn a_list_that_lists_by_what_goes_on_is_numbered_in_the_order_it_shows_not_in_the_order_of_the_tabs(cx: &mut TestAppContext) {
    let scene = open(cx, true, 4, 1000.0, TabsLayout::Vertical);
    cx.update(|cx| {
        let terminal = scene.view.read(cx).panes[&(FIRST + 2)].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.status = Some(working()));
        scene.view.update(cx, |ws, cx| {
            ws.sidebar.activity = true;
            cx.notify();
        });
    });
    pass(cx, &scene, 600);
    mods(cx, &scene, cmd());
    pass(cx, &scene, 750);
    let listed = cx.update_window(scene.handle, |_, window, cx| order(scene.view.read(cx), window, cx)).expect("open");
    assert_ne!(listed, [0, 1, 2, 3], "this scene is only worth it if the list is not the tabs in order: {listed:?}");
    let numbers = map(cx, &scene);
    assert_eq!(numbers, tabs::key_numbers(&listed).into_iter().collect::<BTreeMap<_, _>>(), "the numbers are the keys of the list: {listed:?}");
    assert_eq!(numbers[&listed[0]], 1, "the first row of the list is 1");
}

#[gpui_kit::test]
fn a_list_scrolled_away_is_numbered_by_its_rows_and_not_by_where_the_window_cuts_it(cx: &mut TestAppContext) {
    let scene = open(cx, true, 30, 1000.0, TabsLayout::Vertical);
    mods(cx, &scene, cmd());
    pass(cx, &scene, 750);
    let before = map(cx, &scene);
    let drawn_before = shown(cx, &scene);
    let list = box_of(cx, &scene, "side-list");
    cx.update_window(scene.handle, |_, window, cx| {
        let wheel = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(gpui_kit::px(list[0] + list[2] / 2.0), gpui_kit::px(list[1] + list[3] / 2.0)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-500.0))),
            modifiers: cmd(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        window.dispatch_event(wheel, cx);
    })
    .expect("open");
    pass(cx, &scene, 600);
    assert_eq!(map(cx, &scene), before, "the numbers belong to the tabs, not to the rows that happen to be in view");
    assert_eq!(before.len(), 9);
    // The keys count the last tab as 9 (`tabs::key_numbers`), so once the list has gone down to its end the last row draws its 9 and the first rows,
    // which are out of view, draw none: a chip is drawn for each numbered tab that is in view and for no other.
    assert_eq!(before[&29], 9, "the last tab is the one that the key 9 goes to");
    let after = shown(cx, &scene);
    assert!(after.iter().all(|place| before.contains_key(place)), "every number that is drawn is one the tabs have: {after:?} of {before:?}");
    assert_ne!(after, drawn_before, "the list went down, so other rows are in view");
    assert!(after.contains(&29), "the last row, with its 9, came into view: {after:?}");
}

#[gpui_kit::test]
fn a_tab_that_closes_while_the_numbers_are_up_gives_its_number_to_the_next(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3, 1200.0, TabsLayout::Horizontal);
    mods(cx, &scene, cmd());
    pass(cx, &scene, 750);
    assert_eq!(map(cx, &scene).len(), 3);
    cx.update(|cx| {
        scene.view.update(cx, |ws, cx| {
            ws.tabs.remove(1);
            cx.notify();
        })
    });
    pass(cx, &scene, 600);
    assert_eq!(map(cx, &scene), BTreeMap::from([(0, 1), (1, 2)]), "two tabs, one and two");
    assert_eq!(shown(cx, &scene), [0, 1], "and two numbers drawn");
}

/// b900: with another computer open beside this one the rows of both wear the numbers while Cmd is held, counted down the whole list as it is drawn (this Mac's two tabs
/// have 1 and 2, the two rows of studio 3 and 4), and they are the numbers that the keys go by (`listed_stops`).
#[gpui_kit::test]
fn with_another_computer_open_its_rows_wear_the_numbers_after_the_rows_of_this_one(cx: &mut TestAppContext) {
    use super::sidebar::computers_tests::{add, told};
    use crate::machines::Status;
    use crate::rail::Look;
    let scene = open(cx, true, 2, 1000.0, TabsLayout::Vertical);
    add(cx, &scene.view, "studio", Status::Ready, vec![told("studio", 7, "api", Look::Working, None), told("studio", 9, "web", Look::Idle, None)]);
    mods(cx, &scene, cmd());
    pass(cx, &scene, 750);
    assert_eq!(
        drawn(cx, scene.handle, "tab-number-"),
        ["tab-number-0", "tab-number-1", "tab-number-far-1-7", "tab-number-far-1-9"],
        "a chip on every row of the list, the rows of the other computer too"
    );
    let numbers: Vec<u8> = cx
        .update_window(scene.handle, |_, window, cx| {
            let ws = scene.view.read(cx);
            let stops = ws.listed_stops(window, cx).expect("two computers are open");
            let numbers = ws.stop_numbers_for(|| stops.clone(), window);
            stops.iter().map(|stop| numbers[stop]).collect()
        })
        .expect("the window is open");
    assert_eq!(numbers, [1, 2, 3, 4], "counted down the list as it is drawn");
}
