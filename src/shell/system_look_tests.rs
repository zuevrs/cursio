//! The shell tells its windows that the system turned light or dark (`Command::SystemLook`, the script step `system`), and the window in
//! `auto` with a pair of looks of its own puts on the one of the side the system is on (`build104` t1). The shell is GPUI's test platform
//! over a session that is closed; the system of a test is light.

use super::*;
use crate::config::{Config, State, ThemeChoice};
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell, which starts in the dark look as `Shell::new` is given, with this config.
fn opened(cx: &mut TestAppContext, config: Config) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

fn pair(light: &str, dark: &str) -> Config {
    Config { theme_light: ThemeChoice::from_word(light), theme_dark: ThemeChoice::from_word(dark), ..Config::default() }
}

fn worn(cx: &mut TestAppContext, o: &Opened) -> &'static str {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).theme.scheme)
}

/// The system turned: the shell is told as the watcher tells it.
fn the_system_turned(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.system_look_changed(window, cx))).expect("the window is open");
}

fn the_file_says(cx: &mut TestAppContext, o: &Opened, config: Config) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.apply_config(config, window, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn a_window_in_auto_with_a_pair_puts_on_the_side_the_system_is_on_when_the_shell_is_told(cx: &mut TestAppContext) {
    let o = opened(cx, pair("solarized-light", "nord"));
    assert_eq!(worn(cx, &o), crate::theme::schemes::default_for(Appearance::Dark).id, "as it was opened");
    the_system_turned(cx, &o);
    assert_eq!(worn(cx, &o), "solarized-light", "the system of a test is light");
    the_system_turned(cx, &o);
    assert_eq!(worn(cx, &o), "solarized-light", "told again, it stays");
}

#[gpui_kit::test]
fn a_window_with_no_pair_is_left_as_it_is_whatever_the_shell_is_told(cx: &mut TestAppContext) {
    let o = opened(cx, Config::default());
    the_system_turned(cx, &o);
    assert_eq!(worn(cx, &o), crate::theme::schemes::default_for(Appearance::Dark).id, "auto with no side said is the look it opened in");
}

// One window at a time in a test: `opened` holds the window lock until its `Opened` is dropped.
#[gpui_kit::test]
fn a_window_with_a_named_theme_is_the_persons_word_whatever_the_pair_says(cx: &mut TestAppContext) {
    let o = opened(cx, Config { theme: ThemeChoice::from_word("gruvbox-dark"), ..pair("solarized-light", "nord") });
    the_system_turned(cx, &o);
    assert_eq!(worn(cx, &o), crate::theme::schemes::default_for(Appearance::Dark).id, "a named theme is fixed, so the pair is not read");
}

#[gpui_kit::test]
fn the_pair_edited_in_the_file_is_worn_at_once_and_auto_chosen_again_puts_the_pair_on(cx: &mut TestAppContext) {
    let o = opened(cx, pair("solarized-light", "nord"));
    the_system_turned(cx, &o);
    the_file_says(cx, &o, pair("gruvbox-light", "nord"));
    assert_eq!(worn(cx, &o), "gruvbox-light", "the side the system is on has a new look");
    the_file_says(cx, &o, Config { theme: ThemeChoice::from_word("dracula"), ..pair("gruvbox-light", "nord") });
    assert_eq!(worn(cx, &o), "dracula", "a named theme is chosen");
    the_file_says(cx, &o, pair("catppuccin-latte", "nord"));
    assert_eq!(worn(cx, &o), "catppuccin-latte", "and auto again is the pair again");
}
