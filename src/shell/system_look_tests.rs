//! The shell tells its windows that the system turned light or dark (`Command::SystemLook`, the script step `system`), and the window in
//! `auto` with a pair of looks of its own puts on the one of the side the system is on (`build104` t1), and `auto` with no side said puts on
//! Cursio's own of that side (`fix157` t2). The shell is GPUI's test platform over a session that is closed; the system of a test is light.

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

/// The system is on the side `system`, as the window of Windows says it when the system turns (`follow_the_system_look`): the platform of a test
/// is light whatever it is told, so a test that wants the dark side gives it.
fn the_system_is(cx: &mut TestAppContext, o: &Opened, system: Appearance) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.system_look_is(system, window, cx))).expect("the window is open");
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

// `build207` c2: a window of Windows is told the side by the system while it runs, and the system turns both ways; the test platform is light, so the dark
// side was never said to a window before. The reader of what the platform says is a function of its word, and both words are said to it here.
#[test]
fn what_the_platform_says_of_its_look_is_read_dark_for_both_dark_words_and_light_for_every_other() {
    use gpui_kit::WindowAppearance as Said;
    for (said, side) in [(Said::Light, Appearance::Light), (Said::VibrantLight, Appearance::Light), (Said::Dark, Appearance::Dark), (Said::VibrantDark, Appearance::Dark)] {
        assert_eq!(crate::workspace::theme_pair::appearance_of(said), side, "{said:?}");
    }
}

#[gpui_kit::test]
fn a_window_in_auto_with_a_pair_goes_to_dark_and_back_to_light_as_the_system_is_said_to_be_on_each_side(cx: &mut TestAppContext) {
    let o = opened(cx, pair("solarized-light", "nord"));
    for (system, wears) in [
        (Appearance::Light, "solarized-light"),
        (Appearance::Dark, "nord"),
        (Appearance::Dark, "nord"),
        (Appearance::Light, "solarized-light"),
        (Appearance::Dark, "nord"),
    ] {
        the_system_is(cx, &o, system);
        assert_eq!(worn(cx, &o), wears, "the system is {system:?}");
    }
}

#[gpui_kit::test]
fn a_window_in_auto_with_no_pair_goes_between_cursios_own_two_looks_as_the_system_turns_each_way(cx: &mut TestAppContext) {
    let o = opened(cx, Config::default());
    let (light, dark) = (crate::theme::schemes::default_for(Appearance::Light).id, crate::theme::schemes::default_for(Appearance::Dark).id);
    for (system, wears) in [(Appearance::Light, light), (Appearance::Dark, dark), (Appearance::Light, light), (Appearance::Dark, dark)] {
        the_system_is(cx, &o, system);
        assert_eq!(worn(cx, &o), wears, "the system is {system:?}");
    }
}

#[gpui_kit::test]
fn a_window_with_a_look_of_its_own_does_not_move_when_the_system_turns_dark_and_back(cx: &mut TestAppContext) {
    let o = opened(cx, Config { theme: ThemeChoice::from_word("gruvbox-dark"), ..pair("solarized-light", "nord") });
    for system in [Appearance::Light, Appearance::Dark, Appearance::Light] {
        the_system_is(cx, &o, system);
        assert_eq!(worn(cx, &o), crate::theme::schemes::default_for(Appearance::Dark).id, "a named theme is fixed: the system is {system:?}");
    }
}

// `fix157` t2 mended this pin to the new fact (it was `a_window_with_no_pair_is_left_as_it_is_whatever_the_shell_is_told`: build104 pinned that auto with no
// side said stays the look it opened in): the window follows the system as one with a pair does, in Cursio's own two looks.
#[gpui_kit::test]
fn a_window_with_no_pair_follows_the_system_in_cursios_own_two_looks_when_the_shell_is_told(cx: &mut TestAppContext) {
    let o = opened(cx, Config::default());
    the_system_turned(cx, &o);
    assert_eq!(worn(cx, &o), crate::theme::schemes::default_for(Appearance::Light).id, "auto with no side said follows the system (a test's is light)");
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

fn settings_open(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.open_settings(window, cx))).expect("the window is open");
}

/// The scheme the open settings sheet is drawn in.
fn sheet_wears(cx: &mut TestAppContext, o: &Opened) -> &'static str {
    o.shell.read_with(cx, |shell, cx| shell.settings.as_ref().expect("the settings are open").read(cx).wears())
}

// `fix157` t2: plain `auto` follows the Mac as the pair does, and the settings sheet that is open when it turns turns with the window.
#[gpui_kit::test]
fn plain_auto_follows_the_system_and_the_settings_sheet_that_is_open_follows_with_it(cx: &mut TestAppContext) {
    let o = opened(cx, Config::default());
    settings_open(cx, &o);
    let (light, dark) = (crate::theme::schemes::default_for(Appearance::Light).id, crate::theme::schemes::default_for(Appearance::Dark).id);
    assert_eq!(worn(cx, &o), dark, "as it was opened");
    the_system_turned(cx, &o);
    assert_eq!(worn(cx, &o), light, "the system of a test is light: the window moved to it with no pair said");
    assert_eq!(sheet_wears(cx, &o), light, "and the settings sheet that was open with it");
    the_system_turned(cx, &o);
    assert_eq!((worn(cx, &o), sheet_wears(cx, &o)), (light, light), "told again, it stays");
}
