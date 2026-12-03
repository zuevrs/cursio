//! The tabs have ONE way to be put away and ONE way to be brought back, wherever they stand (his A1212c, `pack_tab_list_one_rule_1202`, «и вот эту настройку не понимаю. ну типа при олвейс всегда будет
//! отображаться горизонтальный и его не скрыть. вертикальный скрывается по кнопке. при ховер - горизонтальный только при наведении, вертикальный тоже, но кнопка при этом там ничего не регулирует»).
//! The facts of the logic, read in windows of GPUI's test platform with stand-in panes. With `Always` the bar along the top or the foot has the button that the list's head has (`bar-hide`); the palette's two
//! commands and the key of the View menu put it away and bring it back; the pointer at its edge brings it while it is away, with the button that lays it back (`bar-show`). With `On hover` and `Hidden` the
//! first button of the bar and of the list's drawer is the PIN (`bar-keep`, `side-keep`): it holds the tabs out whatever the pointer, Escape or a press in a pane do, writes nothing, and a second press or the
//! key lets it go (`sidebar/hide_pin_tests.rs` has the rule itself). The head of the list has the Sessions clock that the bar has. What a button looks like and where exactly it stands are the window's
//! look and are pinned by nothing here.

use super::sidebar_hide_tests::{self as list, offered, pass, point_at, press_at, press_named, read, run, settle, type_key};
use super::strip_bottom_tests::{WINDOW_HEIGHT, all_boxes, frames, set_place, strip_scene};
use super::strip_hide::TabsControl;
use super::*;
use crate::config::{StripAt, TabsHide, TabsLayout};
use crate::design::motion::Curve;
use crate::sidebar::hide::Cause;
use crate::testkit::steps;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// Across the window, and a place over the panes that is far from both edges of the bar.
const ALONG: f32 = 500.0;
const OVER_THE_PANES: f32 = 300.0;
/// How close two numbers of a curve are, for the float arithmetic of a clock that is whole milliseconds.
const NEAR: f32 = 1e-3;
/// The window's very edge, which is in the row of the bar that stands there: where the pointer rests to bring the bar at the foot, and along the top.
const AT_THE_FOOT: f32 = WINDOW_HEIGHT - 2.0;
const AT_THE_TOP: f32 = 2.0;
/// What the bar's row holds and goes with it.
const WHOLE_BAR: [&str; 3] = ["tab-strip", "palette", "bar-more"];

fn edge_of(at: StripAt) -> f32 {
    if at == StripAt::Bottom { AT_THE_FOOT } else { AT_THE_TOP }
}

fn bar_up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.strip_is_up())
}

fn bar_cause(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<Cause> {
    read(cx, workspace, |ws| ws.sidebar.hiding.strip.drawer.cause())
}

/// Whether a hand put the bar away (the window's own memory: nothing is written for it).
fn bar_away(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.sidebar.hiding.strip.away)
}

/// How much of the bar is there in the frame that was drawn last, which is its opacity and the slide that is still to come.
fn strip_out(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    read(cx, workspace, |ws| ws.strip_out())
}

fn setting(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> TabsHide {
    read(cx, workspace, |ws| ws.config.tabs_hide)
}

fn say(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| workspace.read(cx).describe_sidebar(cx))
}

/// The key of the list's button, as the View menu sends it: the action reaches the window with the front pane in focus.
fn key_of_the_list(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        let focus = workspace.read(cx).panes[&100].view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.dispatch_action(Box::new(ToggleTabList), cx);
    })
    .expect("the window is open");
    settle(cx);
    frames(cx, handle);
}

/// The pointer is brought to the bar's edge from the panes, as a hand brings it: it was over the panes first, so that a bar that was just put away under it is not the latch's any more.
fn bring_the_pointer_to_the_edge(cx: &mut TestAppContext, handle: AnyWindowHandle, at: StripAt) {
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    pass(cx, handle, 100);
    point_at(cx, handle, ALONG, edge_of(at));
    pass(cx, handle, 200);
    frames(cx, handle);
}

/// A bar that stands (`Always`) is put away by its button and the pointer at its edge brings it with the button that lays it back.
fn the_button_puts_the_bar_away_and_the_edge_brings_it_with_the_way_back(cx: &mut TestAppContext, at: StripAt) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, at, TabsHide::Never);
    let picks = list::listen(cx, &workspace);
    let seen = all_boxes(cx, handle);
    assert!(seen.contains_key("bar-hide"), "{at:?}: a bar that stands has the button that the list's head has: {:?}", list::names(&seen));
    for gone in ["bar-show", "bar-keep"] {
        assert!(!seen.contains_key(gone), "{at:?}: {gone} is for a bar that is away or that comes and goes by itself: {:?}", list::names(&seen));
    }
    assert!(!bar_away(cx, &workspace) && !say(cx, &workspace).contains("put away"), "{at:?}: nothing was put away yet");

    press_named(cx, handle, "bar-hide");
    frames(cx, handle);
    assert!(bar_away(cx, &workspace), "{at:?}: the button put the bar away");
    let seen = all_boxes(cx, handle);
    for gone in WHOLE_BAR.iter().chain(["bar-hide", "bar-show"].iter()) {
        assert!(!seen.contains_key(*gone), "{at:?}: {gone} is not drawn while the bar is away: {:?}", list::names(&seen));
    }
    assert!(say(cx, &workspace).contains("hides: strip down, put away\n"), "{at:?}: a script reads it: {}", say(cx, &workspace));
    assert_eq!(setting(cx, &workspace), TabsHide::Never, "{at:?}: the setting is not touched: what is put away is the window's own memory, as the list's");
    assert!(picks.borrow().is_empty(), "{at:?}: and nothing was asked of the shell: {:?}", picks.borrow());

    // The pointer that is still in the band where the button stood does not bring the bar back under the hand that put it away: it waits until the pointer has left the band once.
    point_at(cx, handle, ALONG, edge_of(at));
    pass(cx, handle, 300);
    frames(cx, handle);
    assert!(!bar_up(cx, &workspace), "{at:?}: the bar does not spring back under the pointer that pressed its button");

    bring_the_pointer_to_the_edge(cx, handle, at);
    assert!(bar_up(cx, &workspace), "{at:?}: the pointer at the edge brings the bar that was put away, as it brings the list that a hand put away");
    assert_eq!(bar_cause(cx, &workspace), Some(Cause::Pointer));
    let seen = all_boxes(cx, handle);
    assert!(seen.contains_key("bar-show") && !seen.contains_key("bar-hide") && !seen.contains_key("bar-keep"), "{at:?}: the way back is in it: {:?}", list::names(&seen));
    press_named(cx, handle, "bar-show");
    frames(cx, handle);
    assert!(!bar_away(cx, &workspace), "{at:?}: the button laid the bar back");
    let seen = all_boxes(cx, handle);
    assert!(seen.contains_key("bar-hide") && seen.contains_key("tab-strip") && !seen.contains_key("bar-show"), "{at:?}: it stands again, with the button that puts it away: {:?}", list::names(&seen));
    assert!(!say(cx, &workspace).contains("put away"), "{at:?}: {}", say(cx, &workspace));
    assert!(picks.borrow().is_empty(), "{at:?}: nothing was asked of the shell: {:?}", picks.borrow());
}

#[gpui_kit::test]
fn the_bar_at_the_foot_is_put_away_by_its_button_and_brought_by_the_edge_with_the_way_back(cx: &mut TestAppContext) {
    the_button_puts_the_bar_away_and_the_edge_brings_it_with_the_way_back(cx, StripAt::Bottom);
}

#[gpui_kit::test]
fn the_bar_along_the_top_is_put_away_by_its_button_and_brought_by_the_edge_with_the_way_back(cx: &mut TestAppContext) {
    the_button_puts_the_bar_away_and_the_edge_brings_it_with_the_way_back(cx, StripAt::Top);
}

#[gpui_kit::test]
fn escape_sends_down_a_bar_that_the_edge_brought_and_it_stays_put_away_until_something_lays_it_back(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Never);
    run(cx, handle, &workspace, Command::HideTabList);
    frames(cx, handle);
    bring_the_pointer_to_the_edge(cx, handle, StripAt::Bottom);
    assert!(bar_up(cx, &workspace), "the edge brought the bar that was put away");
    type_key(cx, handle, "escape");
    frames(cx, handle);
    assert!(!bar_up(cx, &workspace) && bar_away(cx, &workspace), "Escape sends it down and it is still put away: the one thing that lays it back is the button, the key or the command");
    run(cx, handle, &workspace, Command::ShowTabList);
    frames(cx, handle);
    assert!(!bar_away(cx, &workspace) && all_boxes(cx, handle).contains_key("bar-hide"), "the command lays it back");
}

/// The pin of a bar that comes and goes by itself (`On hover`) holds it out: the pointer going away, Escape and a press in a pane do not take it, it writes nothing, a second press lets it go and so does the key.
fn the_pin_holds_the_bar_out(cx: &mut TestAppContext, at: StripAt) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, at, TabsHide::Auto);
    let picks = list::listen(cx, &workspace);
    point_at(cx, handle, ALONG, edge_of(at));
    pass(cx, handle, 200);
    frames(cx, handle);
    assert_eq!(bar_cause(cx, &workspace), Some(Cause::Pointer), "{at:?}: the edge brought the bar");
    let seen = all_boxes(cx, handle);
    assert!(seen.contains_key("bar-keep") && !seen.contains_key("bar-hide") && !seen.contains_key("bar-show"), "{at:?}: its first button is the pin: {:?}", list::names(&seen));
    assert_eq!(read(cx, &workspace, |ws| ws.tabs_control_kind(true)), Some(TabsControl::Pin), "{at:?}");

    press_named(cx, handle, "bar-keep");
    frames(cx, handle);
    assert_eq!(bar_cause(cx, &workspace), Some(Cause::Pin), "{at:?}: the press holds the bar");
    assert_eq!(read(cx, &workspace, |ws| ws.tabs_control_kind(true)), Some(TabsControl::Unpin), "{at:?}: and the pin says it holds (it is the lit one)");
    assert_eq!(setting(cx, &workspace), TabsHide::Auto, "{at:?}: the pin writes nothing: the choice of the row `Tab list` is the row's alone");
    assert!(picks.borrow().is_empty(), "{at:?}: and asks the shell for nothing: {:?}", picks.borrow());
    assert!(say(cx, &workspace).contains("hides: strip up (pin)\n"), "{at:?}: a script reads it: {}", say(cx, &workspace));

    point_at(cx, handle, ALONG, OVER_THE_PANES);
    pass(cx, handle, 2000);
    frames(cx, handle);
    assert!(bar_up(cx, &workspace), "{at:?}: the pointer going away does not take it");
    type_key(cx, handle, "escape");
    assert!(bar_up(cx, &workspace), "{at:?}: nor does Escape: it goes on to the pane, as it does when no bar is up");
    press_at(cx, handle, ALONG, OVER_THE_PANES, 1);
    frames(cx, handle);
    assert!(bar_up(cx, &workspace), "{at:?}: nor does a press in a pane");

    // A second press lets it go, and it is the pointer's from there: with the pointer over the panes it goes at once.
    press_named(cx, handle, "bar-keep");
    assert_ne!(bar_cause(cx, &workspace), Some(Cause::Pin), "{at:?}: the second press let go");
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    pass(cx, handle, 200);
    frames(cx, handle);
    assert!(!bar_up(cx, &workspace), "{at:?}: the bar goes with the pointer, as it does when nothing holds it");

    // The key is the other way to let go: it puts the held bar away.
    point_at(cx, handle, ALONG, edge_of(at));
    pass(cx, handle, 200);
    press_named(cx, handle, "bar-keep");
    assert_eq!(bar_cause(cx, &workspace), Some(Cause::Pin), "{at:?}: held again");
    key_of_the_list(cx, handle, &workspace);
    assert!(!bar_up(cx, &workspace), "{at:?}: the key of the list's button lets go of the pin and puts the bar away");
    assert!(picks.borrow().is_empty(), "{at:?}: nothing was asked of the shell: {:?}", picks.borrow());
}

#[gpui_kit::test]
fn the_pin_of_the_bar_at_the_foot_holds_it_out_and_writes_nothing(cx: &mut TestAppContext) {
    the_pin_holds_the_bar_out(cx, StripAt::Bottom);
}

#[gpui_kit::test]
fn the_pin_of_the_bar_along_the_top_holds_it_out_and_writes_nothing(cx: &mut TestAppContext) {
    the_pin_holds_the_bar_out(cx, StripAt::Top);
}

/// `Hidden`: the pointer brings nothing, the key brings the bar by hand, and the pin in it holds it the same way.
fn the_pin_holds_a_hidden_bar(cx: &mut TestAppContext, at: StripAt) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, at, TabsHide::Hidden);
    point_at(cx, handle, ALONG, edge_of(at));
    pass(cx, handle, 500);
    assert!(!bar_up(cx, &workspace), "{at:?}: with `Hidden` the edge brings nothing");
    key_of_the_list(cx, handle, &workspace);
    assert_eq!(bar_cause(cx, &workspace), Some(Cause::Hand), "{at:?}: the key brought it by hand");
    assert!(all_boxes(cx, handle).contains_key("bar-keep"), "{at:?}: with the pin in it");
    press_named(cx, handle, "bar-keep");
    assert_eq!(bar_cause(cx, &workspace), Some(Cause::Pin), "{at:?}");
    type_key(cx, handle, "escape");
    assert!(bar_up(cx, &workspace), "{at:?}: Escape does not take a bar that the pin holds");
    key_of_the_list(cx, handle, &workspace);
    assert!(!bar_up(cx, &workspace), "{at:?}: the key does");
    assert_eq!(setting(cx, &workspace), TabsHide::Hidden, "{at:?}: nothing was written");
}

#[gpui_kit::test]
fn the_pin_holds_a_hidden_bar_at_the_foot_that_the_key_brought(cx: &mut TestAppContext) {
    the_pin_holds_a_hidden_bar(cx, StripAt::Bottom);
}

#[gpui_kit::test]
fn the_pin_holds_a_hidden_bar_along_the_top_that_the_key_brought(cx: &mut TestAppContext) {
    the_pin_holds_a_hidden_bar(cx, StripAt::Top);
}

#[gpui_kit::test]
fn the_palettes_two_commands_and_the_key_do_for_the_bar_what_its_button_does_and_only_where_the_bar_stands(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Never);
    let picks = list::listen(cx, &workspace);
    let (hide, show) = (Command::HideTabList, Command::ShowTabList);
    assert!(offered(cx, &workspace, hide) && !offered(cx, &workspace, show), "the bar stands: the one thing to say is hide");
    run(cx, handle, &workspace, hide);
    frames(cx, handle);
    assert!(bar_away(cx, &workspace) && !all_boxes(cx, handle).contains_key("tab-strip"), "the command puts the bar away");
    assert!(!offered(cx, &workspace, hide) && offered(cx, &workspace, show), "it is away: the one thing to say is show");
    run(cx, handle, &workspace, show);
    frames(cx, handle);
    assert!(!bar_away(cx, &workspace) && all_boxes(cx, handle).contains_key("tab-strip"), "the other lays it back");
    // The key is the same two commands in one: it puts away what stands and lays back what is away.
    key_of_the_list(cx, handle, &workspace);
    assert!(bar_away(cx, &workspace), "the key puts the bar away");
    key_of_the_list(cx, handle, &workspace);
    assert!(!bar_away(cx, &workspace), "and lays it back");
    // A bar that comes and goes by itself has the pin, the edge and the key: neither command is its.
    for word in [TabsHide::Auto, TabsHide::Hidden] {
        set_place(cx, &workspace, handle, StripAt::Bottom, word);
        assert!(!offered(cx, &workspace, hide) && !offered(cx, &workspace, show), "{word:?}: the bar hides by the setting, so neither command is offered");
        run(cx, handle, &workspace, hide);
        assert!(!bar_away(cx, &workspace), "{word:?}: and said anyway the command puts nothing away");
    }
    assert!(picks.borrow().is_empty(), "nothing was written for any of it: {:?}", picks.borrow());
}

#[gpui_kit::test]
fn a_change_of_the_setting_lets_go_of_a_bar_that_a_hand_put_away(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Never);
    run(cx, handle, &workspace, Command::HideTabList);
    assert!(bar_away(cx, &workspace));
    set_place(cx, &workspace, handle, StripAt::Bottom, TabsHide::Auto);
    set_place(cx, &workspace, handle, StripAt::Bottom, TabsHide::Never);
    assert!(!bar_away(cx, &workspace) && all_boxes(cx, handle).contains_key("bar-hide"), "`Always` again has the bar standing: what a hand put away was let go with the choice");
}

#[gpui_kit::test]
fn the_first_button_of_the_tabs_is_one_answer_of_the_state_they_are_in_at_every_place(cx: &mut TestAppContext) {
    use TabsControl::{Hide, Pin, Show};
    let (_guard, _handle, workspace) = list::open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never);
    for (layout, hide, in_drawer, want) in [
        (TabsLayout::Vertical, TabsHide::Never, false, Some(Hide)),
        (TabsLayout::Horizontal, TabsHide::Never, false, Some(Hide)),
        (TabsLayout::Vertical, TabsHide::Auto, true, Some(Pin)),
        (TabsLayout::Horizontal, TabsHide::Auto, true, Some(Pin)),
        (TabsLayout::Vertical, TabsHide::Hidden, true, Some(Pin)),
        (TabsLayout::Horizontal, TabsHide::Hidden, true, Some(Pin)),
        // A list that a hand put away has no sign in its drawer (his A1085h) and the corner lays it back; the bar has no corner, so its first button is the way back.
        (TabsLayout::Vertical, TabsHide::Never, true, None),
        (TabsLayout::Horizontal, TabsHide::Never, true, Some(Show)),
    ] {
        list::set_config(cx, &workspace, layout, hide);
        assert_eq!(read(cx, &workspace, |ws| ws.tabs_control_kind(in_drawer)), want, "{layout:?} {hide:?}, in the drawer: {in_drawer}");
    }
}

/// Whether a box that a frame drew is inside the column's own width: a press at its middle is a press in the drawer.
fn in_the_column(at: [f32; 4]) -> bool {
    at[0] >= 0.0 && at[1] >= 0.0 && at[0] + at[2] <= crate::sidebar::WIDTH
}

#[gpui_kit::test]
fn the_pin_of_the_lists_drawer_holds_it_out_and_asks_the_shell_for_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = list::open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    let picks = list::listen(cx, &workspace);
    point_at(cx, handle, list::AT_THE_EDGE, list::MIDDLE);
    assert_eq!(list::cause(cx, &workspace), Some(Cause::Pointer), "the edge brought the drawer");
    let seen = all_boxes(cx, handle);
    let pin = *seen.get("side-keep").unwrap_or_else(|| panic!("the drawer of a list that hides has the pin: {:?}", list::names(&seen)));
    assert!(in_the_column(pin), "a press at the pin's middle is a press in the drawer: {pin:?}");
    press_named(cx, handle, "side-keep");
    assert_eq!(list::cause(cx, &workspace), Some(Cause::Pin), "the press holds the drawer");
    assert_eq!(read(cx, &workspace, |ws| ws.tabs_control_kind(true)), Some(TabsControl::Unpin), "and the pin is the lit one");
    assert!(picks.borrow().is_empty(), "no word was asked of the shell: the pin changes what is on show now, and the choice of the row is the row's: {:?}", picks.borrow());
    assert_eq!(read(cx, &workspace, |ws| ws.config.tabs_hide), TabsHide::Auto);

    point_at(cx, handle, list::OVER_THE_PANES, list::MIDDLE);
    pass(cx, handle, 2000);
    assert!(list::up(cx, &workspace), "the pointer going away, far past the 400 ms, does not take it");
    type_key(cx, handle, "escape");
    assert!(list::up(cx, &workspace), "nor does Escape");
    press_at(cx, handle, list::OVER_THE_PANES, list::MIDDLE, 1);
    assert!(list::up(cx, &workspace), "nor does a press in a pane");
    assert!(read(cx, &workspace, |ws| ws.sessions_door(860.0) == super::sessions_door::Door::Drawer), "and the Sessions are where they were: the drawer's last group");

    press_named(cx, handle, "side-keep");
    assert_ne!(list::cause(cx, &workspace), Some(Cause::Pin), "a second press lets go");
    point_at(cx, handle, list::OVER_THE_PANES, list::MIDDLE);
    pass(cx, handle, 600);
    assert!(!list::up(cx, &workspace), "and the drawer goes as a drawer goes that nobody holds");
}

#[gpui_kit::test]
fn the_key_lets_go_of_the_pin_of_the_lists_drawer_and_puts_the_drawer_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = list::open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    point_at(cx, handle, list::AT_THE_EDGE, list::MIDDLE);
    press_named(cx, handle, "side-keep");
    assert_eq!(list::cause(cx, &workspace), Some(Cause::Pin));
    point_at(cx, handle, list::OVER_THE_PANES, list::MIDDLE);
    pass(cx, handle, 600);
    cx.update_window(handle, |_, window, cx| {
        let focus = workspace.read(cx).panes[&100].view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.dispatch_action(Box::new(ToggleTabList), cx);
    })
    .expect("the window is open");
    settle(cx);
    frames(cx, handle);
    assert!(!list::up(cx, &workspace), "the key of the list's button is the same key for the drawer as for the bar: it lets go and puts the tabs away");
}

#[gpui_kit::test]
fn the_head_of_the_list_and_of_its_drawer_has_the_sessions_clock_the_bar_has_and_the_one_row_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = list::open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never);
    let seen = all_boxes(cx, handle);
    let (hide, clock) = (seen["side-hide"], *seen.get("sessions").unwrap_or_else(|| panic!("the list's head has the clock: {:?}", list::names(&seen))));
    assert!(clock[0] >= hide[0] + hide[2], "after the hide button, at the left edge's head: {clock:?} {hide:?}");
    assert!(!read(cx, &workspace, |ws| ws.sessions_shown()), "the Sessions are not shown yet");
    press_named(cx, handle, "sessions");
    assert!(read(cx, &workspace, |ws| ws.sessions_shown()), "the clock shows the Sessions: the same door as the bar's, where they are rows of the list");
    press_named(cx, handle, "sessions");
    assert!(!read(cx, &workspace, |ws| ws.sessions_shown()), "and a second press puts them away");

    // The list put away is one row with no clock: its door is the list that the button brings back, ⌥⌘S and the palette.
    press_named(cx, handle, "side-hide");
    assert!(!all_boxes(cx, handle).contains_key("sessions"), "the one row has no Sessions button");
}

#[gpui_kit::test]
fn the_drawer_of_a_list_that_hides_has_the_sessions_clock_in_its_head_too(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = list::open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    point_at(cx, handle, list::AT_THE_EDGE, list::MIDDLE);
    let seen = all_boxes(cx, handle);
    let clock = *seen.get("sessions").unwrap_or_else(|| panic!("the drawer's head has the clock: {:?}", list::names(&seen)));
    assert!(in_the_column(clock), "inside the drawer's own column: {clock:?}");
    assert!(clock[0] > seen["side-keep"][0], "after the pin, where the list has it after its hide button: {clock:?} {:?}", seen["side-keep"]);
}

#[gpui_kit::test]
fn the_corner_pill_leaves_the_pin_of_the_left_drawer_to_the_drawer_and_the_door_is_back_when_the_drawer_is_gone(cx: &mut TestAppContext) {
    // `chrome_when_list_away = hover`: the window's buttons and the door of the list come as a pill over the top left corner while the pointer is in the band along the top, which is
    // where the head of the drawer has its pin. The pill took the press of the pin for the door's (his «кнопка при этом там ничего не регулирует»).
    let (_guard, handle, workspace) = list::open_with(cx, 860.0, 2, |config| {
        config.tabs = TabsLayout::Vertical;
        config.tabs_hide = TabsHide::Auto;
        config.chrome_when_list_away = Some(crate::config::ChromeWhenListAway::Hover);
    });
    point_at(cx, handle, list::AT_THE_EDGE, list::MIDDLE);
    assert_eq!(list::cause(cx, &workspace), Some(Cause::Pointer), "the edge brought the drawer");
    let pin = all_boxes(cx, handle)["side-keep"];
    point_at(cx, handle, pin[0] + pin[2] / 2.0, pin[1] + pin[3] / 2.0);
    assert!(read(cx, &workspace, |ws| ws.sidebar.chrome.is_up()), "the pointer in the band along the top has the pill up");
    let seen = all_boxes(cx, handle);
    assert!(seen.contains_key("chrome-pill"), "the pill is drawn: {:?}", list::names(&seen));
    assert!(!seen.contains_key("chrome-pill-buttons"), "its door and plus do not lie over the head of the drawer: {:?}", list::names(&seen));
    assert!(seen.contains_key("side-keep"), "the pin is where it was: {:?}", list::names(&seen));
    press_named(cx, handle, "side-keep");
    assert_eq!(list::cause(cx, &workspace), Some(Cause::Pin), "so the press at the pin holds the drawer and does not put it away");

    // A hand lets go and the pointer goes to the panes: the drawer goes, and the pill that the pointer in the band keeps up has its door and its plus again.
    press_named(cx, handle, "side-keep");
    point_at(cx, handle, list::OVER_THE_PANES, 20.0);
    pass(cx, handle, 800);
    assert!(!list::up(cx, &workspace), "the drawer is gone");
    let seen = all_boxes(cx, handle);
    assert!(seen.contains_key("chrome-pill-buttons"), "the door and the plus are back with the drawer gone: {:?}", list::names(&seen));
}

/// The bar that a hand puts away goes out the way the bar that hides goes when the pointer leaves it: it fades and slides toward its edge over the 120 ms of `design::motion::STRIP`, and is gone at the end of
/// them (`strip_frame`). It was gone in the frame of the press, with nothing to show where it went; where motion is not wanted it still is (`the_button_puts_the_bar_away_and_the_edge_brings_it_with_the_way_back`
/// draws no motion and sees the bar gone). The press is not made through `run` or `press_named`: they let 600 ms of the test's clock go by, and the way out is 120.
#[gpui_kit::test]
fn the_bar_that_a_hand_puts_away_goes_out_over_120_ms_the_way_the_bar_that_hides_does(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Never);
    assert!(list::motion(cx, true), "motion is wanted in this test");
    list::draw(cx, handle);
    steps::with(cx, handle, &workspace, |ws, window, cx| ws.run_command(Command::HideTabList, window, cx));
    list::draw(cx, handle);
    assert!(bar_away(cx, &workspace), "the command put the bar away");
    assert!((strip_out(cx, &workspace) - 1.0).abs() < NEAR, "the frame after the press has the bar as whole as the frame before drew it: the way out begins from there, not from nothing");
    assert!(all_boxes(cx, handle).contains_key("tab-strip"), "and it is still drawn");
    list::pass(cx, handle, 60);
    let half = strip_out(cx, &workspace);
    assert!((half - (1.0 - Curve::EASE_IN.at(0.5))).abs() < NEAR, "60 ms into the way out the bar is where the ease-in of the bar that hides puts it: {half}");
    assert!(half > 0.5 && half < 1.0, "the ease-in lingers: more than half of it is still there at half the time: {half}");
    assert!(all_boxes(cx, handle).contains_key("tab-strip"), "and it is drawn");
    list::pass(cx, handle, 60);
    assert!(strip_out(cx, &workspace) == 0.0 && !all_boxes(cx, handle).contains_key("tab-strip"), "gone at the end of its 120 ms");
    assert!(list::motion(cx, false));
}

/// The buttons of the drawer's head stand on the line of the first head: a list that hides is away, so its window is in one row and the heads ARE the row (`one_row.rs`), with the window's buttons on their
/// middle, as the way back of a list that a hand put away is (`tab_list_hide_tests`). They stood in a row of their own that began six points higher (his A1212c: the same button in the same place whichever
/// choice the row has). It reads that they stand on one line with the head and never how far down the line is: the drawer's left edge only, the right edge's head is built by the same lines.
#[gpui_kit::test]
fn the_buttons_of_the_drawers_head_stand_on_the_middle_of_the_first_head_which_is_the_row(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = list::open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    point_at(cx, handle, list::AT_THE_EDGE, list::MIDDLE);
    assert_eq!(list::cause(cx, &workspace), Some(Cause::Pointer), "the edge brought the drawer");
    assert!(read(cx, &workspace, |ws| ws.one_row(860.0)), "a list that hides is away: the window is in one row");
    let seen = all_boxes(cx, handle);
    let head = *seen.get("pane-head-100").unwrap_or_else(|| panic!("the first pane has its head: {:?}", list::names(&seen)));
    let middle = head[1] + head[3] / 2.0;
    for name in ["side-keep", "sessions"] {
        let button = *seen.get(name).unwrap_or_else(|| panic!("{name} is in the drawer's head: {:?}", list::names(&seen)));
        assert!((button[1] + button[3] / 2.0 - middle).abs() < 0.5, "{name} stands on the middle of the first head: {button:?} against {head:?}");
    }
}
