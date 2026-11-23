//! The shell's side of `Show app icon` (b3176, his A1065a): the dump for the scripts says where Cursio's icons are once the row and Over Full-Screen Apps are put together, a file that is
//! taken up while the window is open moves them at once, and the switch of Over Full-Screen Apps never undoes what the row has put. The shell is GPUI's test platform over a session that is
//! closed and a scripted run, so the system is touched by none of it; the rule itself is `app_icon.rs`'s, with its own tests. One shell for each test: the window is opened once, and the
//! files are taken up one after another, as a person's saves are.

use super::*;
use crate::config::{Config, State};
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell over a workspace that starts nothing, with this config.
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

fn file(text: &str) -> Config {
    Config::parse(text).expect("a file of the test")
}

/// The line of the dump that says where the icons are, or nothing while both are there. (The Settings page has a line of its own that ends the same, indented: it is not this one.)
fn the_icons_line(cx: &mut TestAppContext, o: &Opened) -> Option<String> {
    let dump = o.shell.read_with(cx, |shell, cx| shell.describe(cx));
    dump.lines().find(|line| line.starts_with("app icon:")).map(str::to_string)
}

/// The file is taken up as the window takes up a save of it.
fn take_up(cx: &mut TestAppContext, o: &Opened, text: &str) {
    let config = file(text);
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.apply_config(config, window, cx))).expect("the window is open");
}

fn over_full_screen_apps(cx: &mut TestAppContext, o: &Opened, on: bool) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.set_over_fullscreen(on, window, cx))).expect("the window is open");
}

const BOTH: &str = "";
const MENU_BAR_ONLY: &str = "[menubar]\ndock = false\n";
const DOCK_ONLY: &str = "[menubar]\nicon = false\n";

#[gpui_kit::test]
fn a_window_that_a_file_opens_with_no_dock_icon_says_so_once_it_is_away(cx: &mut TestAppContext) {
    let o = opened(cx, file(MENU_BAR_ONLY));
    // MENDED (b3492): a window that is shown has the Dock icon even with Menu bar only; the dump says no Dock icon from the moment the window is away.
    away(cx, &o);
    assert_eq!(the_icons_line(cx, &o).as_deref(), Some("app icon: menu bar only"));
}

#[gpui_kit::test]
fn the_dump_says_nothing_while_both_icons_are_there_and_follows_each_file_that_is_taken_up(cx: &mut TestAppContext) {
    let o = opened(cx, Config::default());
    assert_eq!(the_icons_line(cx, &o), None, "both icons to begin with, as Cursio has always been");
    // MENDED (b3492): the files are taken up with the window away, where `Menu bar only` has no Dock icon; shown, it has one for every file (`with_menu_bar_only_...` below).
    away(cx, &o);
    for (text, line, why) in [
        (MENU_BAR_ONLY, Some("app icon: menu bar only"), "the Dock icon goes as the file is taken up"),
        ("font_size = 15\n[menubar]\ndock = false\nicon = true\n", Some("app icon: menu bar only"), "another setting changing leaves the icons where they are"),
        (DOCK_ONLY, Some("app icon: Dock only"), "the Dock icon comes back as the menu bar one goes"),
        (BOTH, None, "both again"),
        ("[menubar]\nicon = false\ndock = false\n", Some("app icon: menu bar only"), "a file that takes both away is the menu bar alone: Cursio is never left with no icon"),
        ("[menubar]\nicon = true\ndock = true\n", None, "both, said in words"),
    ] {
        take_up(cx, &o, text);
        assert_eq!(the_icons_line(cx, &o).as_deref(), line, "{why}");
    }
}

#[gpui_kit::test]
fn over_full_screen_apps_takes_the_dock_icon_and_turning_it_off_does_not_bring_back_one_that_the_row_took(cx: &mut TestAppContext) {
    let o = opened(cx, Config::default());
    // With both icons, Over Full-Screen Apps takes the Dock one for as long as it is on, and gives it back.
    over_full_screen_apps(cx, &o, true);
    assert_eq!(the_icons_line(cx, &o).as_deref(), Some("app icon: menu bar only"), "over full-screen apps the app is of the menu bar alone");
    over_full_screen_apps(cx, &o, false);
    assert_eq!(the_icons_line(cx, &o), None, "and with it off the Dock icon is back");
    // With the row at Menu bar only, turning Over Full-Screen Apps on and off again leaves the Dock icon where the row put it: gone. MENDED (b3492): with the window away, where it is gone.
    away(cx, &o);
    take_up(cx, &o, MENU_BAR_ONLY);
    over_full_screen_apps(cx, &o, true);
    assert_eq!(the_icons_line(cx, &o).as_deref(), Some("app icon: menu bar only"));
    over_full_screen_apps(cx, &o, false);
    assert_eq!(the_icons_line(cx, &o).as_deref(), Some("app icon: menu bar only"), "the switch does not undo the row");
    // With the row at Dock only, the menu bar icon is there over full-screen apps (it is all that is left of the app to find), and the row's word is back when the switch is off.
    take_up(cx, &o, DOCK_ONLY);
    assert_eq!(the_icons_line(cx, &o).as_deref(), Some("app icon: Dock only"));
    over_full_screen_apps(cx, &o, true);
    assert_eq!(the_icons_line(cx, &o).as_deref(), Some("app icon: menu bar only"));
    over_full_screen_apps(cx, &o, false);
    assert_eq!(the_icons_line(cx, &o).as_deref(), Some("app icon: Dock only"));
}

/// The window sent away (the close button, the key that hides it), and brought back.
fn away(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.hide(window, cx))).expect("the window is open");
}

fn back(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.show(window, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn with_menu_bar_only_the_dock_icon_is_there_while_the_window_is_shown_and_goes_while_it_is_away(cx: &mut TestAppContext) {
    let o = opened(cx, file(MENU_BAR_ONLY));
    assert_eq!(the_icons_line(cx, &o), None, "a window that is shown has the Dock icon, and with it the menu bar of the app: only an app with a Dock icon has one");
    away(cx, &o);
    assert_eq!(the_icons_line(cx, &o).as_deref(), Some("app icon: menu bar only"), "the Dock icon goes with the window");
    back(cx, &o);
    assert_eq!(the_icons_line(cx, &o), None, "and comes with it");
    // The other two words do not follow the window: the Dock icon is there for both of them, shown or away.
    take_up(cx, &o, DOCK_ONLY);
    away(cx, &o);
    assert_eq!(the_icons_line(cx, &o).as_deref(), Some("app icon: Dock only"));
}
