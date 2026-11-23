//! `Send a test` of the Notifications page (`SettingsEvent::TestNotification`): the window tells one notification of its own and plays a tone, as the banners' switch says, and tells
//! it again each time it is pressed. What is told is read off the window's notifier. The shell is GPUI's test platform over a session that is closed; the tone is the notifier's
//! seam, which plays nothing there.

use super::*;
use crate::config::{Config, State};
use crate::session::Session;
use crate::settings_ui::SettingsEvent;
use crate::theme::{Appearance, schemes};
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell, with this config, and the settings open over it.
fn opened(cx: &mut TestAppContext, config: Config) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            cx.new(|cx| Shell::new(schemes::default_for(Appearance::Dark), config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    let opened = Opened { _guard: guard, handle, shell };
    opened.handle.update(cx, |_, window, cx| opened.shell.update(cx, |shell, cx| shell.open_settings(window, cx))).expect("the window is open");
    opened
}

/// The button was pressed: the open settings ask the shell for a test.
fn press(cx: &mut TestAppContext, o: &Opened) {
    let settings = o.shell.read_with(cx, |shell, _| shell.settings_view()).expect("the settings are open");
    cx.update(|cx| settings.update(cx, |_, cx| cx.emit(SettingsEvent::TestNotification)));
}

/// How many banners the window told, and how many tones it played.
fn told(cx: &mut TestAppContext, o: &Opened) -> (usize, usize) {
    o.shell.read_with(cx, |shell, _| (shell.notifier.count(), shell.notifier.tones().0))
}

#[gpui_kit::test]
fn the_button_tells_a_banner_and_plays_a_tone_each_time_it_is_pressed(cx: &mut TestAppContext) {
    // No cell of the grid's Sound column is on (the default): the tone of a test does not wait for one.
    let o = opened(cx, Config::default());
    assert_eq!(told(cx, &o), (0, 0));
    press(cx, &o);
    assert_eq!(told(cx, &o), (1, 1), "one banner and one tone");
    press(cx, &o);
    assert_eq!(told(cx, &o), (2, 2), "pressed again at once, it is told again: no gap holds it back");
}

#[gpui_kit::test]
fn with_the_banners_off_the_tone_plays_and_no_banner_is_told(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.notifications.enabled = false;
    let o = opened(cx, config);
    press(cx, &o);
    assert_eq!(told(cx, &o), (0, 1), "no banner, and the tone");
}
