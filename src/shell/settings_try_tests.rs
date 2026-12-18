//! The settings pointed at a look of the rows of the theme (`SettingsEvent::TryLook`): the window in front wears the look for as long as they stay on it and goes
//! back to the look it wore when they leave, and the sheet going away with a look on it puts the window back too. What a save of the settings would write is the
//! look the window wore all the while. The shell is GPUI's test platform over a session that is closed.

use super::*;
use crate::config::{Config, State, ThemeChoice};
use crate::session::Session;
use crate::settings_ui::SettingsEvent;
use crate::theme::{Appearance, schemes};
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell, which starts in this look.
fn opened(cx: &mut TestAppContext, look: &'static crate::theme::Scheme) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            cx.new(|cx| Shell::new(look, Config::default(), session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

fn ask(cx: &mut TestAppContext, o: &Opened, what: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>)) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| what(shell, window, cx))).expect("the window is open");
}

/// The id of the look the window in front wears.
fn worn(cx: &mut TestAppContext, o: &Opened) -> &'static str {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).theme.scheme)
}

/// The id of the look a save of the settings would write for the window in front.
fn kept(cx: &mut TestAppContext, o: &Opened) -> &'static str {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).kept_look().id)
}

/// What the open settings tell the shell: they are on this look (`Some`), or on none.
fn point(cx: &mut TestAppContext, o: &Opened, look: Option<ThemeChoice>) {
    let settings = o.shell.read_with(cx, |shell, _| shell.settings_view()).expect("the settings are open");
    cx.update(|cx| settings.update(cx, |_, cx| cx.emit(SettingsEvent::TryLook(look))));
}

fn nord() -> &'static crate::theme::Scheme {
    schemes::find("nord").expect("Nord is built in")
}

#[gpui_kit::test]
fn the_window_wears_the_look_the_settings_are_on_and_goes_back_when_they_leave(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    point(cx, &o, Some(ThemeChoice::Light));
    assert_eq!(worn(cx, &o), schemes::default_for(Appearance::Light).id, "the look that the settings are on is worn");
    point(cx, &o, Some(ThemeChoice::from_word("dracula")));
    assert_eq!(worn(cx, &o), "dracula", "from one look to the next, with none put back between");
    assert_eq!(kept(cx, &o), "nord", "a save of the settings would still write the look the window wore");
    point(cx, &o, None);
    assert_eq!(worn(cx, &o), "nord", "the settings left the looks: the window is back in the one it wore");
    point(cx, &o, None);
    assert_eq!(worn(cx, &o), "nord", "told again that they left, nothing moves");
}

#[gpui_kit::test]
fn the_settings_going_away_with_a_look_on_put_the_window_back(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    point(cx, &o, Some(ThemeChoice::Light));
    assert_ne!(worn(cx, &o), "nord");
    ask(cx, &o, |shell, window, cx| {
        shell.close_settings_window(window, cx);
    });
    assert!(o.shell.read_with(cx, |shell, _| shell.settings_view().is_none()), "the settings are gone");
    assert_eq!(worn(cx, &o), "nord", "a look that was only shown does not stay on the window");
    assert_eq!(kept(cx, &o), "nord");
}

#[gpui_kit::test]
fn a_look_that_is_pointed_at_after_the_settings_were_put_away_is_not_worn(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    ask(cx, &o, |shell, window, cx| {
        shell.close_settings_window(window, cx);
    });
    assert!(o.shell.read_with(cx, |shell, _| shell.settings_view().is_none()), "the settings are gone");
    // What a pointer or a key said late is nobody's preview any more: nothing would put it back.
    ask(cx, &o, |shell, window, cx| shell.try_looks(Some(ThemeChoice::Light), window, cx));
    assert_eq!(worn(cx, &o), "nord", "a look is only tried for as long as the settings are there to try it");
}
