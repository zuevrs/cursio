//! The two doors of the pair of looks in the palette (b3360): `Change light theme...` and `Change dark theme...`, beside `Change theme...`. Each opens the picker of looks on
//! the look that its side wears now, and what is picked is written as that side of the pair (`theme_light`, `theme_dark`) and as nothing else: the `theme` key is not touched,
//! the window does not take the look as a pick of its own, and it wears what the shell makes of the pair, the look of the side that the system is on.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::palette::Show;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A window with the app's own keys and one tab of one stand-in pane.
fn open(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        crate::app::set_menus(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

/// The keys that type the name of a look: its letters and its spaces.
fn typing(name: &str) -> String {
    name.to_lowercase().chars().map(|letter| if letter == ' ' { "space".to_string() } else { letter.to_string() }).collect::<Vec<_>>().join(" ")
}

/// The name of a look of the list.
fn name_of(id: &str) -> &'static str {
    crate::theme::schemes::find(id).unwrap_or_else(|| panic!("{id} is a look of the list")).name
}

fn worn(cx: &mut TestAppContext, view: &Entity<Workspace>) -> &'static str {
    cx.update(|cx| view.read(cx).theme.scheme)
}

fn system(cx: &mut TestAppContext) -> Appearance {
    cx.update(|cx| super::theme_pair::system_appearance(cx))
}

fn note(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| view.read(cx).panes[&1].note.as_ref().map(|note| note.text.clone()))
}

/// Which side of the pair the picker that is open is for: none when it is no picker of looks, or the one of the plain `Change theme...`.
fn picker_of(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<Appearance> {
    cx.update(|cx| view.read(cx).palette.as_ref().and_then(|palette| palette.read(cx).side()))
}

fn picker_is_open(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).palette.is_some())
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
    settle(cx, handle);
}

/// What the window asks the shell to write, as picks.
fn listen(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (Rc<RefCell<Vec<Pick>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::<Pick>::new()));
    let ears = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                ears.borrow_mut().push(pick.clone());
            }
        })
    });
    (heard, listening)
}

/// What the shell does once it has written a pick of the pair and read the file: the window is told the config as it is now, and the side the system is on. Whether the
/// window changed its look.
fn shell_takes_up(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, light: ThemeChoice, dark: ThemeChoice, system: Appearance) -> bool {
    let changed = cx
        .update_window(handle, |_, window, cx| {
            view.update(cx, |ws, cx| {
                let config = Config { theme_light: light, theme_dark: dark, ..ws.config.clone() };
                ws.apply_config(&config, cx);
                ws.follow_system(system, window, cx)
            })
        })
        .expect("the window is open");
    settle(cx, handle);
    changed
}

#[gpui_kit::test]
fn the_two_commands_are_listed_after_change_theme_and_each_says_the_look_of_its_side(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx);
    let rows = cx.update(|cx| view.read(cx).palette_entries(cx));
    let at = |command: Command| rows.iter().position(|entry| entry.choice == Choice::Command(command)).unwrap_or_else(|| panic!("{command:?} is listed"));
    let (theme, light, dark) = (at(Command::ChangeTheme), at(Command::ChangeLightTheme), at(Command::ChangeDarkTheme));
    assert!(theme < light && light < dark && dark < theme + 4, "beside Change theme: {theme}, {light}, {dark}");
    assert_ne!(rows[light].title, rows[dark].title, "two doors with two names");
    assert_ne!(rows[light].title, rows[theme].title);
    // Each says the look its side has, which is Cursio's own while the pair is not said.
    let said = |at: usize| match &rows[at].show {
        Show::Value(name) => name.clone(),
        other => panic!("a row that says a look: {other:?}"),
    };
    assert_eq!(said(light), crate::theme::schemes::default_for(Appearance::Light).name);
    assert_eq!(said(dark), crate::theme::schemes::default_for(Appearance::Dark).name);
    // The pair, once it is said, is what the rows say.
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let config = Config { theme_light: ThemeChoice::Scheme("solarized-light"), theme_dark: ThemeChoice::Scheme("dracula"), ..ws.config.clone() };
            ws.apply_config(&config, cx);
        });
    });
    let rows = cx.update(|cx| view.read(cx).palette_entries(cx));
    let value = |command: Command| match &rows.iter().find(|entry| entry.choice == Choice::Command(command)).expect("listed").show {
        Show::Value(name) => name.clone(),
        other => panic!("a row that says a look: {other:?}"),
    };
    assert_eq!(value(Command::ChangeLightTheme), name_of("solarized-light"));
    assert_eq!(value(Command::ChangeDarkTheme), name_of("dracula"));
}

#[gpui_kit::test]
fn a_look_picked_for_a_side_is_written_as_that_side_only_and_the_window_wears_it_when_the_system_is_on_that_side(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    let (picks, _ears) = listen(cx, &view);
    let before = worn(cx, &view);
    let system = system(cx);
    assert!(cx.update(|cx| view.read(cx).follows_the_system()), "the premise: a window that follows the system");
    // The side the system is on first: the window is about to change by itself, so it says nothing. Then the other side: it will not change until the system does, and it says so.
    let sides = match system {
        Appearance::Light => [Appearance::Light, Appearance::Dark],
        Appearance::Dark => [Appearance::Dark, Appearance::Light],
    };
    let (mut light, mut dark) = (ThemeChoice::Auto, ThemeChoice::Auto);
    for side in sides {
        let (command, id) = match side {
            Appearance::Light => (Command::ChangeLightTheme, "solarized-light"),
            Appearance::Dark => (Command::ChangeDarkTheme, "dracula"),
        };
        picks.borrow_mut().clear();
        run(cx, handle, &view, command);
        assert_eq!(picker_of(cx, &view), Some(side), "the picker of looks is the picker of that side");
        press(cx, handle, &typing(name_of(id)));
        // The look that the keys moved to is shown while they are there.
        assert_eq!(worn(cx, &view), id, "moving to a look shows it");
        press(cx, handle, "enter");
        assert!(!picker_is_open(cx, &view), "the pick closes the picker");
        assert_eq!(worn(cx, &view), before, "the window is back in what it wore: nothing was picked for it");
        let written = picks.borrow().clone();
        match side {
            Appearance::Light => {
                assert!(matches!(written.as_slice(), [Pick::ThemeLight(ThemeChoice::Scheme("solarized-light"))]), "{written:?}");
                light = ThemeChoice::Scheme("solarized-light");
            }
            Appearance::Dark => {
                assert!(matches!(written.as_slice(), [Pick::ThemeDark(ThemeChoice::Scheme("dracula"))]), "{written:?}");
                dark = ThemeChoice::Scheme("dracula");
            }
        }
        assert!(cx.update(|cx| view.read(cx).follows_the_system()), "a side that is picked is no pick of the window's own");
        let said = note(cx, &view);
        if side == system {
            assert_eq!(said, None, "the window is about to wear it: nothing to say");
        } else {
            let said = said.expect("the window says that it keeps the look for later");
            assert!(said.contains(name_of(id)), "{said}");
        }
    }
    // The shell writes the file and tells the window: the look of the side the system is on is worn, and the other is worn when the system turns.
    let wears = |side: Appearance| if side == Appearance::Light { "solarized-light" } else { "dracula" };
    shell_takes_up(cx, handle, &view, light, dark, system);
    assert_eq!(worn(cx, &view), wears(system), "the window wears the look of the side the system is on");
    let other = if system == Appearance::Light { Appearance::Dark } else { Appearance::Light };
    assert!(shell_takes_up(cx, handle, &view, light, dark, other), "the system turns: the other look is put on");
    assert_eq!(worn(cx, &view), wears(other));
}

#[gpui_kit::test]
fn leaving_the_picker_of_a_side_without_a_pick_writes_nothing_and_puts_the_look_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    let (picks, _ears) = listen(cx, &view);
    let before = worn(cx, &view);
    run(cx, handle, &view, Command::ChangeDarkTheme);
    press(cx, handle, &typing(name_of("dracula")));
    assert_eq!(worn(cx, &view), "dracula", "moving to a look shows it");
    press(cx, handle, "escape");
    assert!(!picker_is_open(cx, &view));
    assert_eq!(worn(cx, &view), before, "Escape puts back the look that was worn");
    assert!(picks.borrow().is_empty(), "{:?}", picks.borrow());
    // The picker of the plain command is still the picker of the window itself, and not of a side.
    run(cx, handle, &view, Command::ChangeTheme);
    assert_eq!(picker_of(cx, &view), None);
    assert!(picker_is_open(cx, &view));
}

#[gpui_kit::test]
fn a_window_in_a_look_of_its_own_keeps_it_when_a_side_is_picked_and_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    let (picks, _ears) = listen(cx, &view);
    // A look picked by hand is the window's word: it does not move with the system.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.keep_scheme("nord", window, cx))).expect("the window is open");
    settle(cx, handle);
    picks.borrow_mut().clear();
    assert!(!cx.update(|cx| view.read(cx).follows_the_system()));
    run(cx, handle, &view, Command::ChangeLightTheme);
    press(cx, handle, &typing(name_of("solarized-light")));
    press(cx, handle, "enter");
    assert_eq!(worn(cx, &view), "nord", "the window keeps its own look");
    let written = picks.borrow().clone();
    assert!(matches!(written.as_slice(), [Pick::ThemeLight(ThemeChoice::Scheme("solarized-light"))]), "the side is written, and no look of the window's: {written:?}");
    let said = note(cx, &view).expect("the window says that it does not follow");
    assert!(said.contains(name_of("solarized-light")), "{said}");
    // The shell applies the pair: the window that does not follow is left where it is, whichever side the system is on.
    for side in [Appearance::Light, Appearance::Dark] {
        assert!(!shell_takes_up(cx, handle, &view, ThemeChoice::Scheme("solarized-light"), ThemeChoice::Auto, side), "{side:?}");
        assert_eq!(worn(cx, &view), "nord");
    }
}
