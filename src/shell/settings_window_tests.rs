//! The settings as a window of their own (his A1148c, `settings_window.rs`): a second window of the program that holds the settings view, made by the key and brought forward by it,
//! never closed by a press anywhere else, put away by its own ways out with what a person kept in it, opening where it stood the last time, and gone with the first window.
//! A press in the first window that leaves the window open, Escape, the red button, `cmd-w` and the key are tested where the settings are (`settings_ui::window_tests::settings_stay_open`),
//! the keys that open and close them in `workspace::settings_toggle_tests`; here is what the shell does for the window: the one window, the keyboard, the frame, the opening place,
//! what a change in the first window does to it, and its going with the first window. The shell is GPUI's test platform over a session that is closed; nothing is started, written or asked.

use super::*;
use crate::config::{Config, State};
use crate::session::Session;
use crate::settings_ui::{self, SettingsEvent};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext, px, size};
use std::time::Duration;

pub(super) struct Opened {
    _guard: crate::probe::WindowGuard,
    pub(super) handle: AnyWindowHandle,
    pub(super) shell: Entity<Shell>,
}

/// The window's shell over a workspace that starts nothing, with the app's keys and menus.
pub(super) fn opened(cx: &mut TestAppContext) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::app::set_menus(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(crate::theme::Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, Config::default(), session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    let o = Opened { _guard: guard, handle, shell };
    settle(&mut *cx, &o);
    o
}

pub(super) fn ask(cx: &mut TestAppContext, o: &Opened, what: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>)) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| what(shell, window, cx))).expect("the window is open");
    settle(cx, o);
}

/// Both windows have a frame drawn and the clock has moved on.
pub(super) fn settle(cx: &mut TestAppContext, o: &Opened) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(o.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    if let Some(settings) = the_window(cx) {
        let _ = cx.update_window(settings, |_, window, cx| window.render_frame(cx));
    }
}

/// The window of the settings, while it is open.
pub(super) fn the_window(cx: &mut TestAppContext) -> Option<AnyWindowHandle> {
    cx.read(super::settings_window::open_handle)
}

/// How many windows the program has.
pub(super) fn windows(cx: &mut TestAppContext) -> usize {
    cx.update(|cx| cx.windows().len())
}

/// The window that is in front, which has the keyboard.
pub(super) fn in_front(cx: &mut TestAppContext) -> Option<AnyWindowHandle> {
    cx.read(|cx| cx.active_window())
}

pub(super) fn open_view(cx: &mut TestAppContext, o: &Opened) -> Option<Entity<SettingsView>> {
    o.shell.read_with(cx, |shell, _| shell.settings_view())
}

/// What the open settings tell the shell, as the view's own events do.
pub(super) fn tell(cx: &mut TestAppContext, o: &Opened, event: SettingsEvent) {
    let view = open_view(cx, o).expect("the settings are open");
    cx.update(|cx| view.update(cx, |_, cx| cx.emit(event)));
    settle(cx, o);
}

pub(super) fn open_the_settings(cx: &mut TestAppContext, o: &Opened) {
    ask(cx, o, |shell, window, cx| shell.open_settings(window, cx));
}

/// The first window comes to the front, as a click on it does.
pub(super) fn bring_the_first_window_forward(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, _| window.activate_window()).expect("the window is open");
    settle(cx, o);
}

#[gpui_kit::test]
fn the_settings_open_in_a_window_of_their_own_with_the_view_in_it_and_the_keyboard(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert_eq!(windows(cx), 1);
    assert!(the_window(&mut *cx).is_none() && open_view(cx, &o).is_none(), "nothing is open to start with");
    open_the_settings(cx, &o);
    let window = the_window(cx).expect("the settings have a window");
    assert_ne!(window, o.handle, "a second window");
    assert_eq!(windows(cx), 2);
    assert!(cx.read(|cx| super::settings_window::is_settings(window.window_id(), cx)), "the program knows it for the settings window");
    assert!(!cx.read(|cx| super::settings_window::is_settings(o.handle.window_id(), cx)), "and the first window for another");
    let view = open_view(cx, &o).expect("the settings are open");
    assert!(!cx.update(|cx| view.read(cx).is_sheet()), "the settings, with their pages, and not the sheet of Customize");
    assert_eq!(in_front(cx), Some(window), "the window is in front");
    let keyboard = cx.update_window(window, |_, window, cx| view.read(cx).has_keyboard(window, cx)).expect("the window is open");
    assert!(keyboard, "with the keyboard in the view");
}

#[gpui_kit::test]
fn asked_again_the_window_comes_forward_and_there_is_never_a_second_one(cx: &mut TestAppContext) {
    let o = opened(cx);
    open_the_settings(cx, &o);
    let first = open_view(cx, &o).expect("open").entity_id();
    let window = the_window(cx).expect("a window");
    bring_the_first_window_forward(cx, &o);
    assert_eq!(in_front(cx), Some(o.handle), "the first window is in front now");
    open_the_settings(cx, &o);
    assert_eq!(windows(cx), 2, "still two windows");
    assert_eq!(open_view(cx, &o).map(|view| view.entity_id()), Some(first), "the same view: it was not made again");
    assert_eq!(in_front(cx), Some(window), "and its window is in front");
}

#[gpui_kit::test]
fn the_view_asks_to_be_put_away_and_the_shell_does_it_with_what_was_kept_and_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let o = opened(cx);
    open_the_settings(cx, &o);
    assert!(o.shell.read_with(cx, |shell, _| shell.settings_memory.is_none()), "nothing is kept before the settings are put away");
    tell(cx, &o, SettingsEvent::Close);
    assert!(open_view(cx, &o).is_none(), "the settings are put away");
    assert_eq!(windows(cx), 1, "and the window is gone");
    assert!(the_window(cx).is_none());
    assert!(o.shell.read_with(cx, |shell, _| shell.settings_memory.is_some()), "what a person kept in them is kept for the next opening");
    assert_eq!(in_front(cx), Some(o.handle), "the first window is in front again, with the keyboard in the pane that had it");
}

#[gpui_kit::test]
fn the_settings_window_goes_with_the_first_window(cx: &mut TestAppContext) {
    let o = opened(cx);
    open_the_settings(cx, &o);
    assert_eq!(windows(cx), 2);
    // The first window is gone after this: nothing is drawn after it.
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.close_window(window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(windows(cx), 0, "closing the first window took the settings window with it: no window of Cursio is left");
    assert!(the_window(cx).is_none(), "and the program no longer knows a settings window");
}

#[gpui_kit::test]
fn where_the_window_was_put_is_where_it_opens_the_next_time(cx: &mut TestAppContext) {
    let o = opened(cx);
    open_the_settings(cx, &o);
    let window = the_window(cx).expect("a window");
    cx.simulate_window_resize(window, size(px(700.0), px(520.0)));
    settle(cx, &o);
    tell(cx, &o, SettingsEvent::Close);
    open_the_settings(cx, &o);
    let again = the_window(cx).expect("a window again");
    let now = cx.update_window(again, |_, window, _| window.window_bounds().get_bounds()).expect("the window is open");
    assert_eq!((f32::from(now.size.width), f32::from(now.size.height)), (700.0, 520.0), "it stands as big as it was left");
}

#[gpui_kit::test]
fn the_first_opening_is_in_the_middle_of_the_first_window_and_fits_the_screen(cx: &mut TestAppContext) {
    let o = opened(cx);
    open_the_settings(cx, &o);
    let window = the_window(cx).expect("a window");
    let (first, settings, room) = cx
        .update_window(o.handle, |_, first, cx| {
            let room = first.display(cx).map(|display| display.visible_bounds()).expect("the test platform has a display");
            let settings = cx.update_window(window, |_, settings, _| settings.window_bounds().get_bounds()).expect("the window is open");
            (first.bounds(), settings, room)
        })
        .expect("the window is open");
    assert!(f32::from(settings.size.width) >= settings_ui::MIN_WIDTH && f32::from(settings.size.height) >= settings_ui::MIN_HEIGHT, "not under the least the window works at");
    assert!(settings.size.width <= room.size.width && settings.size.height <= room.size.height, "not over the screen it opens on");
    let (dx, dy) = (f32::from(settings.center().x - first.center().x).abs(), f32::from(settings.center().y - first.center().y).abs());
    assert!(dx <= 1.0 && dy <= 1.0, "in the middle of the first window: {dx}, {dy}");
}

/// Mended to the new fact (rule 8): this was `the_settings_window_is_asked_for_on_the_screen_that_its_place_is_on_where_windows_has_to_be_told`, which pinned that no screen was named on
/// any system but Windows. A Mac counts the place of a new window from the corner of the screen it is told to open on and opens it on the main screen where none is named, so a Settings window
/// that was opened over a first window on another monitor, or left there, came up on the main one at a place worked out for the other. It is asked for on that screen on every system, as the
/// window of an agent is (`app::saved_place`). (The test platform has one screen, so this says what the window is asked for.)
#[gpui_kit::test]
fn the_settings_window_is_asked_for_on_the_screen_that_its_place_is_on(cx: &mut TestAppContext) {
    let o = opened(cx);
    let on = cx.update_window(o.handle, |_, first, cx| first.display(cx).map(|display| display.id())).expect("the window is open").expect("the test platform has a display");
    let wanted = Some(on);
    let asked = |cx: &mut TestAppContext| cx.update_window(o.handle, |_, first, cx| o.shell.read(cx).settings_bounds(first, cx)).expect("the window is open");
    assert_eq!(asked(cx).1, wanted, "in the middle of the first window, which is on that screen");
    let kept = WindowState { x: 300.0, y: 200.0, width: 900.0, height: 640.0, maximized: false };
    o.shell.update(cx, |shell, _| shell.settings_frame = Some(kept));
    let (bounds, screen) = asked(cx);
    assert_eq!(screen, wanted, "where it was left, which is on that screen");
    let placed = (f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height));
    assert_eq!(placed, (kept.x, kept.y, kept.width, kept.height), "and it is where it was left");
}

/// The monitor that the settings window was left on is unplugged and the system has not yet moved the first window: the window is not put at the place that the other screen gave it, which
/// this one does not show, but whole on the screen that is left, and that screen is the one the system is told.
#[gpui_kit::test]
fn the_settings_window_that_was_left_on_a_screen_that_is_gone_opens_whole_on_the_screen_that_is_left(cx: &mut TestAppContext) {
    let o = opened(cx);
    let gone = cx.update_window(o.handle, |_, first, cx| first.display(cx).map(|display| display.id())).expect("the window is open").expect("the test platform has a display");
    cx.simulate_display_added(gpui_kit::DisplayId::new(2), None);
    cx.simulate_display_removed(gone);
    // Left at a place that no screen of this size shows (the one that went was a monitor of another size and place).
    let kept = WindowState { x: 3000.0, y: 1500.0, width: 900.0, height: 640.0, maximized: false };
    o.shell.update(cx, |shell, _| shell.settings_frame = Some(kept));
    let (bounds, screen) = cx.update_window(o.handle, |_, first, cx| o.shell.read(cx).settings_bounds(first, cx)).expect("the window is open");
    let (main, room) = cx.update(|cx| cx.primary_display().map(|display| (display.id(), display.visible_bounds()))).expect("a screen is left");
    assert_ne!(main, gone, "the screen that is left is another one");
    assert_eq!(screen, Some(main), "the screen that the system is told is the one that is there");
    assert!(
        bounds.left() >= room.left() && bounds.top() >= room.top() && bounds.right() <= room.right() && bounds.bottom() <= room.bottom(),
        "whole on that screen: {bounds:?} in {room:?}"
    );
    assert_eq!((f32::from(bounds.size.width), f32::from(bounds.size.height)), (kept.width, kept.height), "at the size it had");
}

#[test]
fn the_size_it_opens_at_fits_the_screen_and_is_never_under_the_least_the_window_works_at() {
    for (wide, high) in [(3840.0, 2160.0), (1920.0, 1080.0), (1440.0, 900.0), (1280.0, 720.0), (1024.0, 600.0)] {
        let (across, down) = settings_ui::opening_size(wide, high);
        assert!(across <= wide && down <= high, "{wide} x {high}: it fits the room it opens in: {across} x {down}");
        assert!(across >= settings_ui::MIN_WIDTH && down >= settings_ui::MIN_HEIGHT, "{wide} x {high}: and is not under the least: {across} x {down}");
    }
    let (across, down) = settings_ui::opening_size(300.0, 200.0);
    assert!(across >= settings_ui::MIN_WIDTH && down >= settings_ui::MIN_HEIGHT, "a screen too small for the window still gets the least: {across} x {down}");
    let (big_across, big_down) = settings_ui::opening_size(3840.0, 2160.0);
    let (small_across, small_down) = settings_ui::opening_size(1280.0, 720.0);
    assert!(big_across >= small_across && big_down >= small_down, "a larger screen never gives a smaller window");
}

#[gpui_kit::test]
fn a_change_that_the_first_window_took_up_is_in_the_settings_window_at_once(cx: &mut TestAppContext) {
    let o = opened(cx);
    open_the_settings(cx, &o);
    let view = open_view(cx, &o).expect("the settings are open");
    let said = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).describe(cx));
    assert!(!said(cx).contains("text size: 22"), "the size the file had: {}", said(cx));
    let mut config = Config::default();
    config.font.size = 22.0;
    ask(cx, &o, |shell, window, cx| shell.apply_config(config, window, cx));
    assert!(said(cx).contains("text size: 22"), "the window was told the file's new word: {}", said(cx));
    assert!(open_view(cx, &o).is_some(), "and it stayed where it was");
}

#[gpui_kit::test]
fn the_sheet_of_customize_is_made_over_the_first_window_and_the_settings_window_beside_it_is_not_closed_by_it(cx: &mut TestAppContext) {
    let _stand = crate::settings_ui::CustomizeStand::new("window-and-sheet");
    let o = opened(cx);
    open_the_settings(cx, &o);
    ask(cx, &o, |shell, window, cx| shell.open_customize(None, None, window, cx));
    assert!(o.shell.read_with(cx, |shell, _| shell.customize_view().is_some()), "the sheet is open");
    assert!(open_view(cx, &o).is_some() && windows(cx) == 2, "and the settings window beside it, still open: the sheet is no second window");
    let sheet = o.shell.read_with(cx, |shell, _| shell.customize_view()).expect("the sheet");
    cx.update(|cx| sheet.update(cx, |_, cx| cx.emit(SettingsEvent::Close)));
    settle(cx, &o);
    assert!(o.shell.read_with(cx, |shell, _| shell.customize_view().is_none()), "its own Close puts away the sheet");
    assert!(open_view(cx, &o).is_some() && windows(cx) == 2, "and only the sheet");
}
